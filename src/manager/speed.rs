use super::{Duration, Instant, Manager, Running};
use std::collections::VecDeque;

#[derive(Clone, Default)]
pub(super) struct Meter(VecDeque<(Instant, u64)>);

impl Meter {
    fn sample(&mut self, now: Instant, bytes: u64) -> u64 {
        // A retry or the next media stream can reset the byte counter.
        if self.0.back().is_some_and(|&(_, last)| bytes < last) {
            self.0.clear();
        }
        self.0.push_back((now, bytes));
        const WINDOW: Duration = Duration::from_secs(3);
        while self.0.len() > 1 && now.duration_since(self.0[1].0) >= WINDOW {
            self.0.pop_front();
        }
        let (start, before) = self.0[0];
        let elapsed = now.duration_since(start);
        if elapsed < Duration::from_millis(450) {
            return 0;
        }
        // Interpolate only the interval straddling the cutoff. Scheduler jitter
        // should not add or drop an entire sample from the measured interval.
        let mut delta = (bytes - before) as f64;
        if elapsed > WINDOW {
            let (second, after) = self.0[1];
            let fraction = (elapsed - WINDOW).as_secs_f64() / (second - start).as_secs_f64();
            delta -= (after - before) as f64 * fraction;
        }
        (delta / elapsed.min(WINDOW).as_secs_f64()).round() as u64
    }
}

pub struct Trace {
    pub values: [u64; 60],
    next: Instant,
}
impl Default for Trace {
    fn default() -> Self {
        Self {
            values: [0; 60],
            next: Instant::now() + Duration::from_secs(1),
        }
    }
}

impl Manager {
    pub(crate) fn sample_speed(&mut self, now: Instant) {
        let mut total = 0_u64;
        for j in &mut self.jobs {
            if j.status == Running {
                j.speed = j.meter.sample(now, j.bytes);
                total = total.saturating_add(j.speed);
            }
        }
        // Keep the history on the scheduler clock even while the window is hidden.
        let trace = &mut self.trace;
        if now >= trace.next {
            let seconds = (now - trace.next).as_secs() + 1;
            trace.next += Duration::from_secs(seconds);
            let n = (seconds as usize).min(trace.values.len());
            trace.values.rotate_left(n);
            trace.values[60 - n..].fill(0);
            trace.values[59] = total;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bursty_writes_report_sustained_rate_and_stalls_drop_to_zero() {
        let start = Instant::now();
        let mut meter = Meter::default();
        for step in 0..=60 {
            let bytes = (step / 20) * 3000;
            let speed = meter.sample(start + Duration::from_millis(step * 150), bytes);
            if step >= 20 {
                assert_eq!(speed, 1000);
            }
        }
        assert_eq!(meter.sample(start + Duration::from_secs(12), 9000), 0);
        assert_eq!(meter.sample(start + Duration::from_secs(13), 3), 0);
        assert_eq!(meter.sample(start + Duration::from_secs(14), 103), 100);
    }
}
