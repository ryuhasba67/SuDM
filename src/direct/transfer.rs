use std::{
    io::{self, Read, Write},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX_LANES: usize = 16;
const MAX_ROUNDS: usize = 4;
pub(crate) const MAX_PARTS: usize = MAX_LANES * MAX_ROUNDS;

pub(crate) fn part_count(size: u64, lanes: usize) -> usize {
    let workers = lanes
        .clamp(1, MAX_LANES)
        .min(size.div_ceil(512 * 1024) as usize);
    if workers <= 1 {
        return workers;
    }
    // Keep the original split for small files. Extra requests get at least 16 MiB each.
    let rounds = size / (16 * 1024 * 1024 * workers as u64);
    workers * (rounds as usize).clamp(1, MAX_ROUNDS)
}

// Only probe above eight when there is enough work to compare sustained rates.
// Let outstanding requests finish after a reduction, without discarding any bytes.
pub(crate) struct Tuner {
    pub lanes: usize,
    limit: usize,
    baseline: Option<(usize, f64)>,
    sample: Option<(Duration, u64)>,
}
impl Tuner {
    pub fn new(limit: usize, remaining: u64) -> Self {
        let lanes = if remaining >= 256 * 1024 * 1024 {
            limit.min(8)
        } else {
            limit
        };
        Self {
            lanes,
            limit,
            baseline: None,
            sample: None,
        }
    }
    pub fn measure(&mut self, elapsed: Duration, bytes: u64) -> usize {
        if self.baseline.is_none() && self.lanes == self.limit {
            return self.lanes;
        }
        let Some((start, before)) = self.sample else {
            if elapsed >= Duration::from_secs(1) && bytes > 0 {
                self.sample = Some((elapsed, bytes));
            }
            return self.lanes;
        };
        let window = elapsed - start;
        if window < Duration::from_secs(3) {
            return self.lanes;
        }
        let speed = (bytes - before) as f64 / window.as_secs_f64();
        if let Some((previous, rate)) = self.baseline.take()
            && speed < rate * 1.08
        {
            self.lanes = previous;
            self.limit = previous;
            return previous;
        }
        self.sample = Some((elapsed, bytes));
        if self.lanes < self.limit && speed > 0. {
            self.baseline = Some((self.lanes, speed));
            self.lanes = (self.lanes + 4).min(self.limit);
        }
        self.lanes
    }
}

pub(crate) fn run<E: Send>(
    mut workers: usize,
    pending: Vec<usize>,
    download: impl Fn(usize) -> Result<(), E> + Sync,
    mut poll: impl FnMut(usize) -> Result<usize, E>,
) -> Result<(), E> {
    let (tx, rx) = mpsc::channel();
    let mut queue = pending.into_iter();
    let mut active = 0;
    let mut next = Instant::now() + Duration::from_millis(120);
    thread::scope(|scope| {
        loop {
            if Instant::now() >= next {
                workers = poll(active)?.clamp(1, MAX_LANES);
                next = Instant::now() + Duration::from_millis(120);
            }
            while active < workers {
                let Some(i) = queue.next() else { break };
                let download = &download;
                let tx = &tx;
                scope.spawn(move || {
                    let result =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| download(i)));
                    let _ = tx.send(result);
                });
                active += 1;
            }
            if active == 0 {
                return Ok(());
            }
            if let Ok(result) = rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                active -= 1;
                match result {
                    Ok(result) => result?,
                    Err(payload) => std::panic::resume_unwind(payload),
                }
            }
        }
    })
}

// Coalesce short HTTP reads without delaying progress reports on slow connections.
pub(crate) fn copy<E: From<io::Error>>(
    mut body: impl Read,
    mut out: impl Write,
    limit: Option<u64>,
    check: impl Fn() -> Result<(), E>,
    mut progress: impl FnMut(u64),
) -> Result<(), E> {
    let mut buf = vec![
        0;
        if limit.is_some_and(|n| n >= 16 * 1024 * 1024) {
            1024 * 1024
        } else {
            128 * 1024
        }
    ];
    let mut written = 0;
    let mut used = 0;
    let mut last = Instant::now();
    loop {
        let read = check().and_then(|()| body.read(&mut buf[used..]).map_err(E::from));
        if let Ok(n) = read {
            used += n;
            if limit.is_some_and(|len| used as u64 > len - written) {
                return Err(
                    io::Error::new(io::ErrorKind::InvalidData, "Dữ liệu vượt phạm vi").into(),
                );
            }
            // Do not mark a range complete until the response has really ended.
            if n > 0 && limit == Some(written + used as u64) {
                if body.read(&mut [0])? != 0 {
                    return Err(
                        io::Error::new(io::ErrorKind::InvalidData, "Dữ liệu vượt phạm vi").into(),
                    );
                }
                out.write_all(&buf[..used])?;
                progress(used as u64);
                return Ok(());
            }
            if n > 0 && used < buf.len() && last.elapsed() < Duration::from_millis(100) {
                continue;
            }
        }
        // Persist the valid prefix even if the next read failed or the job was paused.
        if used > 0 {
            out.write_all(&buf[..used])?;
            written += used as u64;
            progress(used as u64);
            used = 0;
            last = Instant::now();
        }
        if read? == 0 {
            break;
        }
    }
    if limit.is_some_and(|len| written != len) {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Kết nối đóng trước khi nhận đủ dữ liệu",
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn large_download_only_keeps_useful_parallelism() {
        let at = Duration::from_secs;
        let mut slower = Tuner::new(16, 6_900_000_000);
        assert_eq!(slower.lanes, 8);
        assert_eq!(slower.measure(at(1), 100), 8);
        assert_eq!(slower.measure(at(4), 400), 12);
        assert_eq!(slower.measure(at(7), 640), 8);
        assert_eq!(slower.measure(at(12), 1440), 8);
        let mut faster = Tuner::new(16, 6_900_000_000);
        faster.measure(at(1), 100);
        assert_eq!(faster.measure(at(4), 400), 12);
        assert_eq!(faster.measure(at(7), 850), 16);
        assert_eq!(faster.measure(at(10), 1310), 12);
        let mut limited = Tuner::new(6, 6_900_000_000);
        assert_eq!(limited.measure(at(5), 100), 6);
        assert_eq!(Tuner::new(16, 100_000_000).lanes, 16);
    }

    #[test]
    fn limits_requests_by_size_and_lane_limit() {
        const MIB: u64 = 1024 * 1024;
        assert_eq!(part_count(1, 8), 1);
        assert_eq!(part_count(9 * MIB, 8), 8);
        assert_eq!(part_count(256 * MIB - 1, 8), 8);
        assert_eq!(part_count(256 * MIB, 8), 16);
        assert_eq!(part_count(u64::MAX, 1), 1);
        assert_eq!(part_count(u64::MAX, 16), MAX_PARTS);
    }

    #[test]
    fn pause_preserves_buffered_prefix_for_resume() {
        let mut out = Vec::new();
        let mut reported = 0;
        let checks = std::cell::Cell::new(0);
        let data = [37; 8000];
        let err = copy(
            ShortReads(&data),
            &mut out,
            Some(8000),
            || {
                if checks.replace(1) == 0 {
                    Ok(())
                } else {
                    Err(io::Error::from(io::ErrorKind::Interrupted))
                }
            },
            |n| reported += n,
        )
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert_eq!(reported, 4096);
        assert_eq!(out, data[..4096]);
        copy(
            &data[4096..],
            &mut out,
            Some(3904),
            || Ok::<_, io::Error>(()),
            |n| reported += n,
        )
        .unwrap();
        assert_eq!(reported, 8000);
        assert_eq!(out, data);
    }

    #[test]
    fn free_worker_takes_next_unfinished_part() {
        let (tx, rx) = mpsc::channel();
        let rx = Mutex::new(rx);
        let seen = Mutex::new(Vec::new());
        run(
            2,
            vec![1, 4, 5, 8],
            |i| {
                if i == 1 {
                    rx.lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(3))
                        .unwrap();
                }
                seen.lock().unwrap().push(i);
                if i == 8 {
                    tx.send(()).unwrap();
                }
                Ok::<_, ()>(())
            },
            |_| Ok(2),
        )
        .unwrap();
        assert_eq!(seen.into_inner().unwrap(), [4, 5, 8, 1]);
    }

    #[test]
    fn worker_error_stops_queue() {
        let result = run(
            1,
            vec![3, 4, 5],
            |i| {
                assert_eq!(i, 3);
                Err(i)
            },
            |_| Ok(1),
        );
        assert_eq!(result, Err(3));
    }

    struct ShortReads<'a>(&'a [u8]);
    impl Read for ShortReads<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(4096);
            self.0.read(&mut buf[..n])
        }
    }

    #[test]
    fn coalesces_reads_and_preserves_final_bytes() {
        let data: Vec<u8> = (0..262_157).map(|i| (i % 251) as u8).collect();
        for limit in [Some(data.len() as u64), None] {
            let mut output = Vec::new();
            let mut reports = Vec::new();
            copy(
                ShortReads(&data),
                &mut output,
                limit,
                || Ok::<_, io::Error>(()),
                |n| reports.push(n),
            )
            .unwrap();
            assert_eq!(output, data);
            assert_eq!(reports.iter().sum::<u64>(), data.len() as u64);
            assert!(reports.len() < data.len() / 4096);
        }
    }

    #[test]
    fn overrun_never_marks_a_full_range_complete() {
        let len = 128 * 1024;
        let data = vec![7; len + 1];
        let mut out = Vec::new();
        let mut count = 0;
        let result = copy(
            &data[..],
            &mut out,
            Some(len as u64),
            || Ok::<_, io::Error>(()),
            |n| count += n,
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(count, 0);
        assert!(out.is_empty());
    }

    #[test]
    fn detects_invalid_lengths_and_pause() {
        for (size, error) in [
            (2, io::ErrorKind::InvalidData),
            (4, io::ErrorKind::UnexpectedEof),
        ] {
            let mut out = Vec::new();
            let result = copy(
                &b"abc"[..],
                &mut out,
                Some(size),
                || Ok::<_, io::Error>(()),
                |_| {},
            );
            assert_eq!(result.unwrap_err().kind(), error);
            assert!(out.len() as u64 <= size);
        }
        let result = copy(
            &b"abc"[..],
            io::sink(),
            None,
            || Err(io::Error::from(io::ErrorKind::Interrupted)),
            |_| panic!(),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}
