use super::*;
use std::{
    io::{self, Read},
    sync::atomic::AtomicU64,
};

#[derive(Default, Clone)]
pub(super) struct Bucket(Arc<State>);

#[derive(Default)]
struct State {
    rate: AtomicU64,
    credit: Mutex<Credit>,
}

#[derive(Default)]
struct Credit {
    last: Option<Instant>,
    bytes: f64,
    rate: u64,
}
impl Bucket {
    pub(super) fn set(&self, rate: u64) {
        let mut credit = self.0.credit.lock().unwrap();
        if credit.rate != rate {
            *credit = Credit {
                last: Some(Instant::now()),
                bytes: 0.,
                rate,
            };
            self.0.rate.store(rate, Ordering::Release);
        }
    }
    fn rate(&self) -> u64 {
        self.0.rate.load(Ordering::Acquire)
    }
}
impl Credit {
    fn available(&mut self, now: Instant) -> usize {
        if self.rate == 0 {
            return usize::MAX;
        }
        let elapsed = now.duration_since(self.last.replace(now).unwrap_or(now));
        let rate = self.rate as f64;
        self.bytes = (self.bytes + elapsed.as_secs_f64() * rate).min((rate * 0.08).max(1.));
        self.bytes as usize
    }
}

struct Paced<'a, R>(&'a Job, R);
impl<R: Read> Read for Paced<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let j = self.0;
        loop {
            if j.stop.load(Ordering::Relaxed) {
                return Err(io::Error::other(tr!("Đã tạm dừng", "Paused")));
            }
            if buf.is_empty() || (j.global.rate() == 0 && j.local.rate() == 0) {
                return self.1.read(buf);
            }
            // Reserve both budgets together, never hold a lock across reads or sleeps.
            let (n, rates) = {
                let mut g = j.global.0.credit.lock().unwrap();
                let mut l = j.local.0.credit.lock().unwrap();
                let now = Instant::now();
                let n = g.available(now).min(l.available(now)).min(buf.len());
                let rates = [g.rate, l.rate];
                let slowest = rates.into_iter().filter(|&r| r > 0).min().unwrap_or(0);
                if n < buf.len().min((slowest / 100).max(1) as usize) {
                    (0, rates)
                } else {
                    if g.rate != 0 {
                        g.bytes -= n as f64;
                    }
                    if l.rate != 0 {
                        l.bytes -= n as f64;
                    }
                    (n, rates)
                }
            };
            if n == 0 {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
            let read = self.1.read(&mut buf[..n]);
            let unused = n - read.as_ref().copied().unwrap_or(0);
            if unused > 0 {
                for (bucket, rate) in [&j.global, &j.local].into_iter().zip(rates) {
                    let mut credit = bucket.0.credit.lock().unwrap();
                    if rate != 0 && rate == credit.rate {
                        credit.bytes += unused as f64;
                    }
                }
            }
            return read;
        }
    }
}

pub(crate) struct Stream<'a> {
    manager: &'a Shared,
    id: &'a str,
    pub rate: u64,
}
impl Drop for Stream<'_> {
    fn drop(&mut self) {
        let mut m = self.manager.lock().unwrap();
        m.streams.remove(self.id);
        m.refresh_limit();
    }
}
impl Job {
    pub(crate) fn paced<R: Read>(&self, body: R) -> impl Read {
        Paced(self, body)
    }
    pub(crate) fn reserve_stream<'a>(&'a self, manager: &'a Shared) -> Stream<'a> {
        let mut m = manager.lock().unwrap();
        let mut rate = self.local.rate();
        if m.settings.limit_kib != 0 {
            // yt-dlp only accepts a fixed rate at startup. Leave a share for each other slot.
            let slots = m
                .settings
                .parallel
                .clamp(1, 6)
                .max(m.active())
                .saturating_sub(m.streams.len())
                .max(1);
            let share = (m.remaining() / slots as u64).max(1);
            rate = if rate == 0 { share } else { rate.min(share) };
        }
        m.streams.insert(self.id.clone(), rate);
        m.refresh_limit();
        Stream {
            manager,
            id: &self.id,
            rate,
        }
    }
}
impl Manager {
    pub fn prioritize(
        &mut self,
        ids: &std::collections::HashSet<String>,
        priority: Priority,
    ) -> Result<()> {
        let mut previous = Vec::new();
        for (i, j) in self.jobs.iter_mut().enumerate() {
            if j.status != Done && ids.contains(&j.id) {
                previous.push((i, j.priority));
                j.priority = priority;
            }
        }
        ensure!(
            !previous.is_empty(),
            tr!(
                "Chọn ít nhất một lượt chưa hoàn tất.",
                "Select at least one unfinished download."
            )
        );
        if let Err(e) = self.save() {
            for (i, priority) in previous {
                self.jobs[i].priority = priority;
            }
            return Err(e);
        }
        Ok(())
    }
    fn remaining(&self) -> u64 {
        (u64::from(self.settings.limit_kib) * 1024).saturating_sub(self.streams.values().sum())
    }
    pub(super) fn refresh_limit(&self) {
        self.global.set(if self.settings.limit_kib == 0 {
            0
        } else {
            self.remaining().max(1)
        });
    }
    pub fn tune(&mut self, id: &str, priority: Priority, limit: u32) -> Result<()> {
        let i = self
            .jobs
            .iter()
            .position(|j| j.id == id && j.status != Done)
            .context(tr!("Lượt tải đã kết thúc", "Download ended"))?;
        let j = &mut self.jobs[i];
        ensure!(
            limit == j.limit_kib || !self.streams.contains_key(id),
            tr!(
                "Hãy tạm dừng lượt tải qua yt-dlp trước khi đổi tốc độ.",
                "Pause yt-dlp downloads before changing speed."
            )
        );
        let old = (j.priority, j.limit_kib);
        (j.priority, j.limit_kib) = (priority, limit);
        if let Err(e) = self.save() {
            let j = &mut self.jobs[i];
            (j.priority, j.limit_kib) = old;
            return Err(e);
        }
        self.jobs[i].local.set(u64::from(limit) * 1024);
        Ok(())
    }
}
