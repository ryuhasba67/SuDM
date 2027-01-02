use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Daily {
    // Minutes since local midnight. The end is exclusive.
    pub start: u16,
    pub end: u16,
}

impl Daily {
    pub fn now() -> u16 {
        use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
        let mut time = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut time) };
        time.wHour * 60 + time.wMinute
    }

    pub fn validate(self) -> Result<()> {
        ensure!(
            self.start < 1440 && self.end < 1440 && self.start != self.end,
            tr!(
                "Chọn hai giờ khác nhau từ 00:00 đến 23:59.",
                "Choose two different times between 00:00 and 23:59."
            )
        );
        Ok(())
    }

    pub fn contains(self, minute: u16) -> bool {
        if self.start < self.end {
            (self.start..self.end).contains(&minute)
        } else {
            minute >= self.start || minute < self.end
        }
    }

    pub fn time(minute: u16) -> String {
        format!("{:02}:{:02}", minute / 60, minute % 60)
    }
}

impl Settings {
    pub fn wait_until(&self) -> Option<u16> {
        self.daily
            .filter(|d| !d.contains(Daily::now()))
            .map(|d| d.start)
    }
}

impl Job {
    pub(super) fn stop_download(&mut self, timed: bool) {
        self.stop_timer(Instant::now());
        self.reset_speed();
        self.timed_stop = timed;
        self.stop.store(true, Ordering::Relaxed);
        self.status = Pausing;
    }

    pub(crate) fn stopped(&mut self) {
        if self.timed_stop {
            self.status = Queued;
            // Preserve the marker until save on exit. A new worker clears it.
        } else {
            self.replacement = None;
            self.relocate = None;
            self.status = Paused;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Sleep,
    Shutdown,
}

impl Finish {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sleep => tr!("Ngủ", "Sleep"),
            Self::Shutdown => tr!("Tắt máy", "Shut down"),
        }
    }
}

#[derive(Default)]
pub struct Power {
    pub action: Option<Finish>,
    pub deadline: Option<Instant>,
}

impl Manager {
    pub(crate) fn apply_hours(&mut self, minute: u16) -> bool {
        if self.settings.daily.is_none_or(|d| d.contains(minute)) {
            return true;
        }
        for job in &mut self.jobs {
            if job.status == Running {
                job.stop_download(true);
            }
        }
        false
    }

    pub fn close_queue(&mut self) {
        self.closing = true;
        self.power = Power::default();
        for j in &mut self.jobs {
            // Replacement URLs and destination proposals are deliberately never persisted.
            let scheduled =
                self.settings.daily.is_some() && j.replacement.is_none() && j.relocate.is_none();
            match j.status {
                Running => j.stop_download(scheduled),
                Pausing => j.timed_stop &= scheduled,
                Queued => {
                    j.timed_stop = scheduled;
                    if !scheduled {
                        j.status = Paused;
                    }
                }
                _ => {}
            }
        }
        let _ = self.save();
    }

    pub fn plan(&mut self, daily: Option<Daily>, action: Option<Finish>) -> Result<()> {
        if action.is_some() {
            ensure!(
                !self.closing
                    && self.prompts.is_empty()
                    && self
                        .jobs
                        .iter()
                        .any(|j| matches!(j.status, Running | Queued))
                    && self
                        .jobs
                        .iter()
                        .all(|j| matches!(j.status, Done | Running | Queued)
                            || (j.status == Pausing && j.timed_stop)),
                tr!(
                    "Cần có lượt đang tải hoặc đang chờ. Hãy xử lý các lượt lỗi hoặc tạm dừng trước.",
                    "An active or queued download is required. Resolve errors and paused downloads first."
                )
            );
        }
        let mut settings = self.settings.clone();
        settings.daily = daily;
        self.configure(settings)?;
        self.power = Power {
            action,
            deadline: None,
        };
        Ok(())
    }

    pub fn cancel_power(&mut self) {
        if let Some(action) = self.power.action {
            self.warning = tr_format!(
                "Đã hủy tùy chọn «{}» do hàng đợi thay đổi.",
                "Canceled \"{}\" because the queue changed.",
                action.label()
            );
            self.power = Power::default();
        }
    }

    pub fn finished_action(&self) -> Option<Finish> {
        let action = self.power.action?;
        (!self.closing
            && !self.jobs.is_empty()
            && self.jobs.iter().all(|j| j.status == Done)
            && self.prompts.is_empty()
            && self.collisions.is_empty())
        .then_some(action)
    }

    // Called only by the main window. No timer runs in a background worker.
    pub fn countdown(&mut self, now: Instant) -> Option<(Finish, u64)> {
        let action = self.finished_action()?;
        let deadline = self
            .power
            .deadline
            .get_or_insert(now + Duration::from_secs(60));
        Some((
            action,
            deadline
                .saturating_duration_since(now)
                .as_millis()
                .div_ceil(1000) as u64,
        ))
    }

    pub fn take_due(&mut self, now: Instant) -> Option<Finish> {
        let action = self.finished_action()?;
        let end = self.power.deadline?;
        if now < end {
            return None;
        }
        self.power = Power::default();
        // A blocked UI or a suspended PC must not trigger a stale command on return.
        (now - end < Duration::from_secs(2)).then_some(action)
    }
}
