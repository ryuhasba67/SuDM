use crate::{
    direct,
    manager::{Input, Settings, parse_url},
    media,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Info {
    pub name: String,
    pub resumable: Option<bool>,
    pub size: Option<u64>,
    pub estimate: bool,
    pub media: bool,
    pub height: Option<u64>,
}

#[derive(Default)]
pub struct Preview {
    url: String,
    mode: String,
    output: media::Output,
    due: Option<Instant>,
    cancel: Arc<AtomicBool>,
    result: Option<mpsc::Receiver<Info>>,
    pub info: Info,
    pub name: String,
    pub edited: bool,
}
impl Drop for Preview {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Preview {
    pub fn pending(&self) -> bool {
        self.result.is_some() || self.due.is_some()
    }
    pub fn refresh(&mut self, input: &mut Input, s: &Settings) {
        if self.url != input.url || self.mode != input.mode || self.output != input.output {
            let keep = self.edited && self.url == input.url;
            let name = if keep {
                std::mem::take(&mut self.name)
            } else {
                String::new()
            };
            *self = Self::default();
            self.url = input.url.clone();
            self.mode = input.mode.clone();
            self.output = input.output;
            let Ok(url) = parse_url(&input.url) else {
                return;
            };
            let media = input.media(&url);
            self.info.media = media;
            self.info.name = input.preview(&url);
            self.name = if keep { name } else { self.info.name.clone() };
            self.edited = keep;
            if !media && input.size > 0 {
                self.info.size = Some(input.size)
            }
            if !media && input.browser.is_some() {
                self.info.resumable = Some(false);
            } else if media || self.info.size.is_none() || input.filename.is_empty() {
                self.due = Some(Instant::now() + Duration::from_millis(400));
            }
        }
        if self.due.is_some_and(|due| Instant::now() >= due) {
            self.due = None;
            let (tx, rx) = mpsc::channel();
            self.result = Some(rx);
            let input = input.clone();
            let cancel = self.cancel.clone();
            let (ipv4, quality, media) = (s.ipv4, s.quality, self.info.media);
            let prefer_unmarked = s.prefer_unmarked;
            std::thread::spawn(move || {
                if !media {
                    match direct::inspect(&input, ipv4) {
                        Ok(info) => {
                            let _ = tx.send(info);
                            return;
                        }
                        Err(e)
                            if e.is::<direct::MediaPage>()
                                && parse_url(&input.url)
                                    .is_ok_and(|url| input.allow_page_fallback(&url)) => {}
                        _ => return,
                    }
                }
                if !cancel.load(Ordering::Relaxed)
                    && let Ok(info) = media::inspect(
                        &input.url,
                        ipv4,
                        quality,
                        prefer_unmarked,
                        input.output,
                        &cancel,
                    )
                {
                    let _ = tx.send(info);
                }
            });
        }
        if let Some(rx) = &self.result {
            match rx.try_recv() {
                Ok(mut info) => {
                    if !info.media && info.size.is_none() {
                        info.size = self.info.size;
                    }
                    if !self.edited {
                        self.name = info.name.clone();
                    }
                    self.info = info;
                    self.result = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.result = None,
                _ => {}
            }
        }
        if input.mode == "auto" && self.info.media {
            input.media_hint = Some(true);
        }
        if self.info.media {
            input.size = self.info.size.unwrap_or_default();
        }
        if !self.info.name.is_empty()
            && (self.info.media || !self.pending() && self.info.size.is_some())
        {
            input.filename = self.info.name.clone();
        }
    }
    pub fn apply_name(&self, input: &mut Input) {
        if self.edited {
            let mut name = self.name.trim().to_owned();
            if !name.is_empty()
                && !name.contains('.')
                && let Some((_, ext)) = self.info.name.rsplit_once('.')
            {
                name = format!("{name}.{ext}");
            }
            input.custom_name = Some(name);
        }
    }
}
