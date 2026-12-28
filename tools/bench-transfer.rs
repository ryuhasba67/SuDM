// rustc --edition 2024 -O tools/bench-transfer.rs -o target/bench-transfer
// Simulated responses only. Excludes disk, TLS, HTTP parsing and final assembly.
#[path = "../src/direct/transfer.rs"]
mod transfer;

use std::{
    io::{self, Read, Write},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

const MIB: usize = 1024 * 1024;
const SIZE: usize = 64 * MIB;
struct Response {
    first: usize,
    pos: usize,
    len: usize,
    rate: usize,
    started: Instant,
}

impl Read for Response {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let n = (self.len - self.pos).min(dst.len()).min(16 * 1024);
        for (i, b) in dst[..n].iter_mut().enumerate() {
            *b = ((self.first + self.pos + i) % 251) as u8;
        }
        self.pos += n;
        let due = Duration::from_secs_f64(self.pos as f64 / self.rate as f64);
        thread::sleep(due.saturating_sub(self.started.elapsed()));
        Ok(n)
    }
}

fn measure(mixed: bool, new: bool) {
    let count = if new {
        transfer::part_count(SIZE as u64, 2)
    } else {
        2
    };
    assert!(count <= transfer::MAX_PARTS);
    let writes = AtomicUsize::new(0);
    let bytes = AtomicUsize::new(0);
    let next_lane = AtomicUsize::new(0);
    thread_local! { static LANE: std::cell::OnceCell<usize> = const {std::cell::OnceCell::new()}; }
    let start = Instant::now();
    let fetch = |i: usize| -> io::Result<()> {
        let lane = LANE.with(|v| *v.get_or_init(|| next_lane.fetch_add(1, Ordering::Relaxed)));
        let len = SIZE / count;
        let first = len * i;
        let mut out = Vec::with_capacity(len);
        thread::sleep(Duration::from_millis(5));
        let mut body = Response {
            first,
            pos: 0,
            len,
            started: Instant::now(),
            rate: if mixed && lane == 0 {
                16 * MIB
            } else {
                64 * MIB
            },
        };
        let report = |n| {
            writes.fetch_add(1, Ordering::Relaxed);
            bytes.fetch_add(n as usize, Ordering::Relaxed);
        };
        if new {
            transfer::copy(
                body,
                &mut out,
                Some(len as u64),
                || Ok::<_, io::Error>(()),
                report,
            )?;
        } else {
            let mut buf = vec![0; 128 * 1024];
            loop {
                let n = body.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                report(n as u64);
            }
        }
        assert_eq!(out.len(), len);
        assert!(
            out.iter()
                .enumerate()
                .all(|(k, &b)| b == ((first + k) % 251) as u8)
        );
        Ok(())
    };
    if new {
        let mut tuner = transfer::Tuner::new(2, SIZE as u64);
        transfer::run(tuner.lanes, (0..count).collect(), fetch, |_| {
            Ok(tuner.measure(start.elapsed(), bytes.load(Ordering::Relaxed) as u64))
        })
        .unwrap();
    } else {
        thread::scope(|s| {
            for i in 0..count {
                s.spawn(move || fetch(i).unwrap());
            }
        });
    }
    assert_eq!(bytes.load(Ordering::Relaxed), SIZE);
    println!(
        "mixed={mixed} new={new} time={}ms writes={}",
        start.elapsed().as_millis(),
        writes.load(Ordering::Relaxed)
    );
}

fn main() {
    for _ in 0..3 {
        for mixed in [false, true] {
            measure(mixed, false);
            measure(mixed, true);
        }
    }
}
