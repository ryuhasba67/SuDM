use crate::category::{self, Category, Route};
use crate::convert::{self, Group, Target};
use anyhow::{Context, Result, bail, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;
mod bandwidth;
mod collision;
#[cfg(test)]
pub(crate) use collision::ask;
mod files;
mod history;
mod timing;
pub(crate) use timing::{Daily, Finish, Power};
mod speed;
pub(crate) use collision::{Collision, Decision, publish};
pub(crate) use files::file_identity;

pub type Shared = Arc<Mutex<Manager>>;
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Running,
    Pausing,
    Paused,
    Done,
    Error,
}
use Status::*;
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Part {
    pub start: u64,
    pub size: u64,
    pub bytes: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Completion {
    pub time: String,
    pub date: String,
}
impl Completion {
    // Keep the local clock reading at delivery, even if the time zone changes later.
    fn now() -> Self {
        use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
        let mut t = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut t) };
        Self {
            time: format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond),
            date: format!("{:02}/{:02}/{:04}", t.wDay, t.wMonth, t.wYear),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Page {
    url: String,
    name: String,
    local: Option<PathBuf>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Job {
    #[serde(skip)]
    pub browser: Option<Arc<crate::browser::Session>>,
    #[serde(default)]
    pub convert: Target,
    #[serde(default)]
    pub source_ext: String,
    #[serde(skip)]
    pub converting: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pages: Vec<Page>,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub limit_kib: u32,
    #[serde(skip)]
    global: bandwidth::Bucket,
    #[serde(skip)]
    local: bandwidth::Bucket,
    pub id: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_page: Option<String>,
    #[serde(default)]
    pub resumable: Option<bool>,
    #[serde(skip)]
    pub replacement: Option<String>,
    #[serde(skip)]
    pub relocate: Option<PathBuf>,
    #[serde(skip)]
    pub retries: usize,
    #[serde(skip)]
    pub retry_at: Option<Instant>,
    #[serde(skip)]
    network_retry: bool,
    #[serde(skip)]
    pub waiting_network: bool,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file_stamp: Option<files::Stamp>,
    #[serde(default)]
    pub suggested_name: Option<String>,
    #[serde(default)]
    pub custom_name: Option<String>,
    #[serde(default)]
    pub auto_mode: bool,
    pub folder: PathBuf,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub route: Option<Route>,
    #[serde(default)]
    pub scratch: Option<PathBuf>,
    #[serde(skip)]
    pub ipv4: bool,
    pub media: bool,
    pub quality: u32,
    #[serde(default)]
    pub output: crate::media::Output,
    #[serde(default)]
    pub prefer_unmarked: bool,
    pub status: Status,
    #[serde(default)]
    timed_stop: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<Completion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elapsed_ms: Option<u64>,
    #[serde(skip)]
    started: Option<Instant>,
    pub total: u64,
    pub bytes: u64,
    pub lanes: usize,
    #[serde(default)]
    pub lane_limit: Option<usize>,
    pub error: String,
    #[serde(skip_deserializing)]
    pub speed: u64,
    #[serde(default)]
    pub parts: Vec<Part>,
    #[serde(skip)]
    pub fragments: Option<(u64, u64)>,
    #[serde(skip)]
    stop: Arc<AtomicBool>,
    #[serde(skip)]
    meter: speed::Meter,
}
impl Job {
    pub(crate) fn source_urls(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.url.as_str())
            .chain(self.replacement.as_deref())
            .chain(self.pages.iter().map(|page| page.url.as_str()))
            .filter(|url| !url.is_empty())
    }
    fn local_sources(&self) -> impl Iterator<Item = &Path> {
        self.local_file
            .as_deref()
            .into_iter()
            .chain(self.pages.iter().filter_map(|page| page.local.as_deref()))
    }
    pub fn conflicts(&self, url: &str, media: bool, output: crate::media::Output) -> bool {
        self.status != Done
            && self.media == media
            && self.output == output
            && self.source_urls().any(|u| u == url)
    }
    fn failure(&mut self, error: anyhow::Error, now: Instant) {
        self.waiting_network = false;
        self.network_retry = false;
        if !self.media
            && let Some(delay) = crate::direct::retry_delay(&error, self.retries)
        {
            self.network_retry = self.local_file.is_none()
                && self.browser.is_none()
                && crate::direct::quick_retry(&error)
                && parse_url(self.replacement.as_deref().unwrap_or(&self.url)).is_ok_and(|url| {
                    !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
                });
            self.retries += 1;
            self.retry_at = Some(now + delay);
            self.status = Queued;
        } else {
            self.replacement = None;
            self.relocate = None;
            self.retry_at = None;
            self.error = format!("{error:#}");
            self.status = Error;
        }
    }
    fn ready(&self, now: Instant) -> bool {
        self.status == Queued
            && !self.waiting_network
            && self.retry_at.is_none_or(|time| time <= now)
    }
    pub(crate) fn start_timer(&mut self, now: Instant) {
        self.started.get_or_insert(now);
        self.elapsed_ms.get_or_insert(0);
    }
    pub(crate) fn stop_timer(&mut self, now: Instant) {
        if let Some(start) = self.started.take() {
            let ms = now.saturating_duration_since(start).as_millis() as u64;
            self.elapsed_ms = Some(self.elapsed_ms.unwrap_or_default().saturating_add(ms));
        }
    }
    pub fn elapsed(&self) -> Option<Duration> {
        let previous = Duration::from_millis(self.elapsed_ms?);
        Some(previous.saturating_add(self.started.map_or(Duration::ZERO, |t| t.elapsed())))
    }
    pub fn reset_speed(&mut self) {
        self.speed = 0;
        self.meter = Default::default();
    }
    pub fn has_file_stamp(&self) -> bool {
        self.file_stamp.is_some()
    }
    pub(crate) fn record_file(&mut self) {
        self.file_stamp = files::stamp(&self.folder.join(&self.name)).ok();
    }
    pub fn output_name(&self, detected: &str) -> String {
        let Some(name) = &self.custom_name else {
            return self.convert.name(&clean_name(detected), detected);
        };
        let mut path = PathBuf::from(clean_name(name));
        if (self.media || path.extension().is_none())
            && let Some(ext) = Path::new(detected).extension()
        {
            path.set_extension(ext);
        }
        self.convert
            .name(&clean_name(&path.to_string_lossy()), detected)
    }
    pub fn set_name(&mut self, name: String) {
        self.name = self.output_name(&name);
        if let Some(route) = &self.route {
            let (folder, category) = route.resolve(&self.url, &self.name);
            // Existing parts must stay in the same work directory, even across restarts.
            if self.folder != folder && self.scratch.is_none() {
                self.scratch = Some(self.folder.clone());
            }
            self.folder = folder;
            self.category = category;
        }
    }
    pub fn work(&self) -> PathBuf {
        self.scratch
            .as_ref()
            .unwrap_or(&self.folder)
            .join(format!(".sudm-{}", self.id))
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.stop.load(Ordering::Relaxed),
            tr!("Đã tạm dừng", "Paused")
        );
        Ok(())
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    #[serde(default)]
    pub daily: Option<Daily>,
    #[serde(default)]
    pub limit_kib: u32,
    pub folder: PathBuf,
    pub lanes: usize,
    pub parallel: usize,
    pub quality: u32,
    #[serde(default = "enabled")]
    pub prefer_unmarked: bool,
    #[serde(default)]
    pub english: bool,
    pub light: bool,
    #[serde(default = "category::defaults")]
    pub categories: Vec<Category>,
    #[serde(default = "enabled")]
    pub automatic: bool,
    #[serde(default)]
    pub temp: PathBuf,
    #[serde(default)]
    pub awake: bool,
    #[serde(default = "enabled")]
    pub notify: bool,
    #[serde(default = "enabled")]
    pub dialog: bool,
    #[serde(skip)]
    pub startup: bool,
    #[serde(default)]
    pub close_to_tray: bool,
    #[serde(default)]
    pub ipv4: bool,
    #[serde(default = "enabled")]
    pub check_updates: bool,
    #[serde(default = "enabled")]
    pub auto_update: bool,
}
fn enabled() -> bool {
    true
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        if let Some(daily) = self.daily {
            daily.validate()?;
        }
        ensure!(
            self.folder.is_absolute()
                && (self.temp.as_os_str().is_empty() || self.temp.is_absolute()),
            tr!(
                "Thư mục tải và thư mục tạm cần đường dẫn đầy đủ.",
                "Use full paths for the download and temporary folders."
            )
        );
        ensure!(
            (1..=16).contains(&self.lanes) && (1..=6).contains(&self.parallel),
            tr!("Cấu hình tải không hợp lệ", "Invalid download settings")
        );
        for (i, c) in self.categories.iter().enumerate() {
            c.validate()?;
            ensure!(
                !self.categories[..i]
                    .iter()
                    .any(|v| v.name.to_lowercase() == c.name.to_lowercase()),
                tr!("Tên danh mục bị trùng.", "Duplicate category name.")
            );
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
pub struct Manager {
    #[serde(skip)]
    pub sessions: std::collections::HashMap<String, std::sync::Weak<crate::browser::Session>>,
    #[serde(default)]
    pub recent_folders: Vec<PathBuf>,
    #[serde(skip)]
    pub power: Power,
    #[serde(skip)]
    global: bandwidth::Bucket,
    #[serde(skip)]
    streams: std::collections::HashMap<String, u64>,
    #[serde(skip)]
    pub trace: speed::Trace,
    #[serde(skip)]
    pub collisions: std::collections::VecDeque<Collision>,
    #[serde(skip)]
    pub focus_collision: bool,
    #[serde(skip)]
    pub updates: crate::update::Updates,
    #[serde(skip)]
    pub extension_version: Option<String>,
    #[serde(default)]
    pub last_version: String,
    #[serde(skip)]
    pub prompts: std::collections::VecDeque<Vec<Input>>,
    #[serde(skip)]
    pub foreground: bool,
    #[serde(skip)]
    pub pending: Option<String>,
    pub jobs: Vec<Job>,
    pub settings: Settings,
    pub token: String,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    pub closing: bool,
    #[serde(skip_deserializing)]
    pub warning: String,
}
#[derive(Deserialize, Clone, Default)]
pub struct Input {
    #[serde(skip)]
    pub browser: Option<Arc<crate::browser::Session>>,
    #[serde(skip)]
    pub convert: Target,
    #[serde(skip)]
    pub local_file: Option<PathBuf>,
    #[serde(skip)]
    pub priority: Priority,
    #[serde(skip)]
    pub limit_kib: u32,
    #[serde(skip)]
    pub hold: bool,
    pub url: String,
    #[serde(default)]
    pub source_page: Option<String>,
    #[serde(default)]
    pub output: crate::media::Output,
    #[serde(skip)]
    pub issue: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub size: u64,
    #[serde(skip)]
    pub custom_name: Option<String>,
    #[serde(skip)]
    pub custom_folder: Option<PathBuf>,
    #[serde(skip)]
    pub media_hint: Option<bool>,
    #[serde(skip)]
    pub lane_limit: Option<usize>,
}
impl Input {
    pub fn source_name(&self) -> String {
        if let Ok(url) = parse_url(&self.url) {
            if self.media(&url) {
                self.source_preview(&url)
            } else {
                self.suggested(&url).unwrap_or_else(|| filename(&url))
            }
        } else {
            self.filename.clone()
        }
    }
    pub fn group(&self) -> Option<Group> {
        if !self.issue.is_empty() {
            return None;
        }
        if parse_url(&self.url).is_ok_and(|u| self.media(&u)) {
            return Some(if self.output.audio_extension().is_some() {
                Group::Audio
            } else {
                Group::Video
            });
        }
        Group::of(&self.source_name())
    }
    pub fn destination_name(&self) -> String {
        self.convert.name(&self.batch_name(), &self.source_name())
    }

    pub fn batch_name(&self) -> String {
        parse_url(&self.url)
            .map(|url| self.preview(&url))
            .unwrap_or_else(|_| {
                if self.filename.is_empty() {
                    tr!("Tệp chưa có tên", "Missing file name").into()
                } else {
                    clean_name(&self.filename)
                }
            })
    }
    pub fn allow_page_fallback(&self, url: &Url) -> bool {
        self.mode == "auto"
            && self.media_hint != Some(false)
            && !file_request(url)
            && !document_name(&self.filename)
    }
    pub fn media(&self, url: &Url) -> bool {
        if self.output != crate::media::Output::Auto {
            return true;
        }
        match self.mode.as_str() {
            "media" => true,
            "direct" => false,
            _ => self
                .media_hint
                .unwrap_or_else(|| !document_name(&self.filename) && is_media(url)),
        }
    }
    pub fn suggested(&self, url: &Url) -> Option<String> {
        let name = self
            .filename
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .trim();
        if !name.is_empty() {
            return Some(crate::direct::with_extension(clean_name(name), &self.mime));
        }
        if !self.mime.is_empty() {
            return Some(crate::direct::with_extension(filename(url), &self.mime));
        }
        None
    }
    pub fn preview(&self, url: &Url) -> String {
        self.custom_name
            .as_deref()
            .map(clean_name)
            .unwrap_or_else(|| self.source_preview(url))
    }
    fn source_preview(&self, url: &Url) -> String {
        if let Some(ext) = self.output.audio_extension() {
            let name = self.suggested(url).unwrap_or_else(|| filename(url));
            let stem = Path::new(&name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Audio");
            return clean_name(&format!("{stem}.{ext}"));
        }
        if self.media(url) {
            if let Some(name) = self.suggested(url).filter(|n| {
                !self.filename.is_empty()
                    && !matches!(
                        n.to_ascii_lowercase().rsplit('.').next(),
                        Some("m3u8" | "mpd" | "html" | "htm")
                    )
            }) {
                return name;
            }
            let name = filename(url);
            let stem = Path::new(&name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Video");
            return clean_name(&format!(
                "{} · {stem}.mp4",
                url.host_str().unwrap_or_default()
            ));
        }
        self.suggested(url).unwrap_or_else(|| filename(url))
    }
}
pub fn parse_url(s: &str) -> Result<Url> {
    ensure!(
        s.len() <= 16384 && !s.chars().any(char::is_control),
        tr!("Liên kết không hợp lệ", "Invalid link")
    );
    let mut url = Url::parse(s).context(tr!("Liên kết không hợp lệ", "Invalid link"))?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none(),
        tr!(
            "Chỉ hỗ trợ HTTP/HTTPS không kèm tài khoản",
            "Only HTTP/HTTPS links without credentials are supported"
        )
    );
    url.set_fragment(None);
    Ok(url)
}
pub fn on_domain(url: &Url, domain: &str) -> bool {
    let host = url.host_str().unwrap_or("");
    host == domain || host.strip_suffix(domain).is_some_and(|s| s.ends_with('.'))
}
fn file_request(url: &Url) -> bool {
    let path = url.path().trim_end_matches('/').to_ascii_lowercase();
    path.split(['/', '_', '-', '.'])
        .any(|s| matches!(s, "export" | "exports"))
        || url.query_pairs().any(|(k, _)| {
            k.split(['_', '-'])
                .next()
                .is_some_and(|key| key.eq_ignore_ascii_case("export"))
        })
        || document_name(&path)
}
fn document_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        "xls xlsx xlsm ods csv tsv pdf doc docx ppt pptx rtf odt zip rar 7z exe msi"
            .split_whitespace()
            .any(|s| s.eq_ignore_ascii_case(ext))
    })
}
pub fn is_media(url: &Url) -> bool {
    let path = url.path().to_ascii_lowercase();
    if path.ends_with(".m3u8") || path.ends_with(".mpd") {
        return true;
    }
    if file_request(url) {
        return false;
    }
    path.contains("/embed/")
        || [
            "tiktok.com",
            "douyin.com",
            "iesdouyin.com",
            "youtube.com",
            "youtu.be",
            "facebook.com",
            "fb.watch",
            "fb.com",
            "instagram.com",
            "vimeo.com",
            "dailymotion.com",
            "twitter.com",
            "x.com",
            "bilibili.com",
            "twitch.tv",
        ]
        .iter()
        .any(|d| on_domain(url, d))
}
pub fn clean_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_control()
                || r#"\/:*?"<>|"#.contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    s = s.trim_matches(['.', ' ']).to_string();
    if s.is_empty() {
        return "download".into();
    }
    let stem = s.split('.').next().unwrap().trim().to_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.chars().count() == 4
        && stem.ends_with([
            '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
        ])
    {
        s.insert(0, '_');
    }
    // Leave space for the largest collision suffix in a Windows path component.
    const MAX_UNITS: usize = 255 - " (9999)".len();
    if s.chars().count() > 130 || s.encode_utf16().count() > MAX_UNITS {
        // Keep the file type, including for long titles returned by CDNs.
        let suffix = s
            .rfind('.')
            .map(|i| &s[i..])
            .filter(|e| e.len() <= 16)
            .unwrap_or("");
        let mut units = suffix.encode_utf16().count();
        s = s
            .chars()
            .take(130 - suffix.chars().count())
            .take_while(|ch| {
                units += ch.len_utf16();
                units <= MAX_UNITS
            })
            .collect::<String>()
            + suffix;
        s.truncate(s.trim_end_matches(['.', ' ']).len());
    }
    s
}
pub fn filename(url: &Url) -> String {
    let raw = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or_default();
    let name = clean_name(&percent_encoding::percent_decode_str(raw).decode_utf8_lossy());
    if !name.contains('.') || matches!(name.rsplit('.').next(), Some("php" | "aspx" | "ashx")) {
        for (key, value) in url.query_pairs() {
            if matches!(
                key.to_ascii_lowercase().as_str(),
                "filename" | "file" | "name" | "download"
            ) && value.contains('.')
                && !value.contains(['/', '\\'])
            {
                return clean_name(&value);
            }
        }
    }
    name
}
fn source_page(value: &str) -> Option<String> {
    let mut page = parse_url(value).ok()?;
    page.set_query(None);
    Some(page.to_string())
}

#[test]
fn retries_yield_slots_and_respect_pause() -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("sudm-retry-{}", Uuid::new_v4()));
    fs::create_dir(&tmp)?;
    let m = Manager::load(tmp.join("test.json"))?;
    let mut q = m.lock().unwrap();
    q.add(Input {
        url: "https://example.org/a.zip".into(),
        source_page: Some("https://example.org/page?q=1#x".into()),
        ..Default::default()
    })?;
    let id = q.jobs[0].id.clone();
    let now = Instant::now();
    let timeout = || anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::TimedOut));
    assert_eq!(
        q.jobs[0].source_page.as_deref(),
        Some("https://example.org/page")
    );
    q.jobs[0].failure(timeout(), now);
    assert!(!q.jobs[0].ready(now));
    assert!(q.jobs[0].ready(now + Duration::from_secs(3)));
    q.network_changed(Some(false));
    assert!(!q.jobs[0].ready(now + Duration::from_secs(3600)));
    q.network_changed(Some(true));
    assert!(q.jobs[0].ready(now));
    q.jobs[0].failure(timeout(), now);
    q.network_changed(Some(false));
    assert_eq!(q.active(), 0);
    q.action("pause", &id)?;
    q.network_changed(Some(true));
    assert!(!q.jobs[0].ready(now + Duration::from_secs(300)));
    assert!(q.recover(&id, Some("file:///oops"), None).is_err());
    q.action("resume", &id)?;
    assert!(q.jobs[0].ready(now));
    for _ in 0..6 {
        q.jobs[0].failure(timeout(), now);
        assert_eq!(q.jobs[0].status, Queued);
    }
    q.jobs[0].failure(timeout(), now);
    assert_eq!(q.jobs[0].status, Error);
    fs::remove_dir_all(tmp)?;
    Ok(())
}

impl Manager {
    fn network_changed(&mut self, online: Option<bool>) {
        for j in &mut self.jobs {
            // Only transport failures may bypass the backoff, never Retry-After.
            if j.status == Queued && j.network_retry && j.retry_at.is_some() {
                if j.waiting_network && online == Some(true) {
                    j.retry_at = None;
                }
                j.waiting_network = online == Some(false);
            }
        }
    }
    // Only queue a proposal here. Network checks and large copies run on a worker.
    pub fn recover(&mut self, id: &str, link: Option<&str>, folder: Option<PathBuf>) -> Result<()> {
        ensure!(
            !self.closing && link.is_some() != folder.is_some(),
            tr!("Không thể sửa lượt tải", "Cannot edit this download")
        );
        let url = link
            .map(|s| parse_url(s.trim()).map(String::from))
            .transpose()?;
        if let Some(url) = &url {
            ensure!(
                !self
                    .jobs
                    .iter()
                    .any(|j| j.id != id && j.status != Done && j.source_urls().any(|u| u == url)),
                tr!("Liên kết đã có trong hàng đợi", "Link already queued")
            );
        }
        let i = self
            .jobs
            .iter()
            .position(|j| j.id == id)
            .context(tr!("Không tìm thấy lượt tải", "Download not found"))?;
        let old = self.jobs[i].clone();
        ensure!(
            matches!(old.status, Paused | Error),
            tr!("Hãy tạm dừng trước khi sửa", "Pause before editing")
        );
        ensure!(
            url.is_none() || (!old.media && old.local_file.is_none() && old.pages.is_empty()),
            tr!(
                "Chỉ thay liên kết tải tệp trực tiếp",
                "Only direct file links can be replaced"
            )
        );
        ensure!(
            folder.as_ref().is_none_or(|p| p.is_absolute()),
            tr!("Chọn thư mục đầy đủ", "Choose a full folder path")
        );
        let job = &mut self.jobs[i];
        job.replacement = url;
        job.relocate = folder;
        job.retries = 0;
        job.retry_at = None;
        job.status = Queued;
        job.error.clear();
        if let Err(e) = self.save() {
            self.jobs[i] = old;
            return Err(e);
        }
        Ok(())
    }

    pub(crate) fn commit_recovery(&mut self, changed: &Job) -> Result<()> {
        let i = self
            .jobs
            .iter()
            .position(|j| j.id == changed.id)
            .context(tr!("Lượt tải đã bị gỡ", "Download removed"))?;
        let old = self.jobs[i].clone();
        old.check()?;
        ensure!(
            old.status == Running,
            tr!("Lượt tải đã dừng", "Download stopped")
        );
        let live = &mut self.jobs[i];
        live.url.clone_from(&changed.url);
        if live.browser.as_ref().is_some_and(|s| s.url != live.url) {
            live.browser = None;
        }
        live.folder.clone_from(&changed.folder);
        live.route.clone_from(&changed.route);
        live.scratch.clone_from(&changed.scratch);
        live.replacement = None;
        live.relocate = None;
        let history = self.recent_folders.clone();
        if old.relocate.is_some() {
            self.remember_folder(&changed.folder);
        }
        if let Err(e) = self.save() {
            self.recent_folders = history;
            self.jobs[i] = old;
            return Err(e);
        }
        Ok(())
    }

    pub fn load(path: PathBuf) -> Result<Shared> {
        let history = Self::read_history(&path)?;
        let existing = history.is_some();
        let restored = history.as_ref().is_some_and(|(_, restored)| *restored);
        let mut m = if let Some((queue, _)) = history {
            queue
        } else {
            let folder = directories::UserDirs::new()
                .and_then(|u| u.download_dir().map(Path::to_owned))
                .or_else(|| {
                    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads"))
                })
                .context(tr!(
                    "Không tìm thấy thư mục tải xuống",
                    "Downloads folder not found"
                ))?;
            Self {
                recent_folders: vec![],
                sessions: Default::default(),
                power: Default::default(),
                global: Default::default(),
                streams: Default::default(),
                trace: Default::default(),
                collisions: Default::default(),
                focus_collision: false,
                updates: Default::default(),
                extension_version: None,
                last_version: String::new(),
                prompts: Default::default(),
                foreground: false,
                pending: None,
                path: path.clone(),
                token: Uuid::new_v4().simple().to_string(),
                jobs: vec![],
                closing: false,
                warning: String::new(),
                settings: Settings {
                    daily: None,
                    limit_kib: 0,
                    folder,
                    lanes: 8,
                    parallel: 3,
                    quality: 0,
                    prefer_unmarked: true,
                    english: false,
                    light: false,
                    categories: category::defaults(),
                    automatic: true,
                    temp: PathBuf::new(),
                    awake: false,
                    ipv4: false,
                    notify: true,
                    dialog: true,
                    startup: false,
                    close_to_tray: false,
                    check_updates: true,
                    auto_update: true,
                },
            }
        };
        m.path = path;
        crate::language::set(m.settings.english);
        m.warning.clear();
        if restored {
            m.warning = tr!("Đã khôi phục hàng đợi từ bản sao. Kiểm tra các lượt tạm dừng và ghép nối lại tiện ích.", "Queue restored from backup. Review paused downloads and pair the extension again.").into();
        } else if existing && m.settings.check_updates && m.last_version != crate::update::VERSION {
            m.warning = tr_format!(
                "Đã cập nhật SuDM lên {}\n{}\nTải lại tiện ích và làm mới các tab đang mở.",
                "SuDM updated to {}\n{}\nReload the extension and refresh open tabs.",
                crate::update::VERSION,
                crate::update::summary(crate::update::local_notes())
            );
        }
        m.last_version = crate::update::VERSION.into();
        m.refresh_limit();
        for j in &mut m.jobs {
            j.global = m.global.clone();
            j.local.set(u64::from(j.limit_kib) * 1024);
            if matches!(j.status, Running | Pausing | Queued) {
                j.status = if !restored && j.timed_stop && m.settings.daily.is_some() {
                    Queued
                } else {
                    Paused
                };
            }
            j.timed_stop = false;
            if j.status != Done && !j.media && j.route.is_some() && j.convert == Target::Keep {
                j.set_name(j.name.clone());
            }
        }
        m.save()?;
        Ok(Arc::new(Mutex::new(m)))
    }
    pub fn lock_path(&self) -> PathBuf {
        self.path.with_file_name("app.lock")
    }
    pub fn add(&mut self, input: Input) -> Result<()> {
        self.add_as(input, None)
    }
    pub fn prompt(&mut self, mut inputs: Vec<Input>) -> Result<()> {
        let waiting: usize = self.prompts.iter().map(Vec::len).sum();
        ensure!(
            !self.closing && !inputs.is_empty() && waiting + inputs.len() <= 128,
            tr!("SuDM đang bận", "SuDM is busy")
        );
        let batch = inputs.len() > 1;
        for input in &mut inputs {
            let url = match parse_url(input.url.trim()) {
                Ok(url) => url,
                Err(e) if batch => {
                    input.issue = if input.url.is_empty() {
                        tr!(
                            "Không tìm thấy nguồn tải hợp lệ",
                            "No valid download source"
                        )
                        .into()
                    } else {
                        e.to_string()
                    };
                    input.url.clear();
                    continue;
                }
                Err(e) => return Err(e),
            };
            input.url = url.to_string();
            let media = input.media(&url);
            if self
                .jobs
                .iter()
                .any(|j| j.conflicts(&input.url, media, input.output))
                || self.prompts.iter().flatten().any(|p| {
                    p.url == input.url && p.media(&url) == media && p.output == input.output
                })
            {
                ensure!(
                    batch,
                    tr!("Liên kết đã có trong SuDM", "Link already in SuDM")
                );
                input.issue = tr!("Liên kết đã có trong SuDM", "Link already in SuDM").into();
            }
        }
        self.cancel_power();
        self.prompts.push_back(inputs);
        self.foreground = true;
        Ok(())
    }
    pub fn configure(&mut self, s: Settings) -> Result<()> {
        s.validate()?;
        ensure!(
            self.streams.is_empty() || s.limit_kib == self.settings.limit_kib,
            tr!(
                "Hãy tạm dừng các lượt tải qua yt-dlp trước khi đổi giới hạn chung.",
                "Pause yt-dlp downloads before changing the global limit."
            )
        );
        ensure!(
            self.streams.is_empty() || s.limit_kib == 0 || s.parallel == self.settings.parallel,
            tr!(
                "Hãy tạm dừng các lượt tải qua yt-dlp trước khi chia lại băng thông cho số tệp song song mới.",
                "Pause yt-dlp downloads before redistributing bandwidth across parallel downloads."
            )
        );
        let changed = self.settings.startup != s.startup;
        if changed {
            crate::shell::startup(s.startup)?;
        }
        let old = std::mem::replace(&mut self.settings, s);
        if let Err(e) = self.save() {
            self.settings = old;
            if changed {
                crate::shell::startup(self.settings.startup)?;
            }
            return Err(e);
        }
        crate::language::set(self.settings.english);
        self.refresh_limit();
        Ok(())
    }
    fn remember_folder(&mut self, path: &Path) {
        self.recent_folders
            .retain(|old| !old.as_os_str().eq_ignore_ascii_case(path.as_os_str()));
        self.recent_folders.insert(0, path.to_owned());
        self.recent_folders.truncate(10);
    }
    pub fn clear_folders(&mut self) -> Result<()> {
        let old = std::mem::take(&mut self.recent_folders);
        if let Err(e) = self.save() {
            self.recent_folders = old;
            return Err(e);
        }
        Ok(())
    }
    pub fn add_as(&mut self, input: Input, choice: Option<usize>) -> Result<()> {
        self.add_batch(vec![input], choice).map(|_| ())
    }
    pub fn add_batch(&mut self, inputs: Vec<Input>, choice: Option<usize>) -> Result<Vec<String>> {
        let count = inputs.len();
        ensure!(
            (1..=128).contains(&count),
            tr!("Chọn từ 1 đến 128 tệp", "Select 1 to 128 files")
        );
        ensure!(!self.closing, tr!("SuDM đang đóng", "SuDM is closing"));
        let before = self.jobs.len();
        let mut errors = Vec::new();
        let history = self.recent_folders.clone();
        let mut merge: Option<usize> = None;
        for (i, input) in inputs.iter().enumerate() {
            if let Err(e) = self.insert_job(input, choice) {
                if count == 1 {
                    return Err(e);
                }
                errors.push(format!("{}. {} — {e}", i + 1, input.batch_name()));
                continue;
            }
            if let Some(path) = &input.custom_folder {
                self.remember_folder(path);
            }
            if input.convert == Target::Merge {
                if let Some(index) = merge {
                    let next = self.jobs.remove(0);
                    let first = &mut self.jobs[index];
                    first.pages.push(Page {
                        url: next.url,
                        name: input.source_name(),
                        local: next.local_file,
                    });
                } else {
                    merge = Some(0);
                }
            } else if let Some(index) = &mut merge {
                *index += 1;
            }
        }
        let added = self.jobs.len() - before;
        if added > 0
            && let Err(e) = self.save()
        {
            self.recent_folders = history;
            self.jobs.drain(..added);
            return Err(e);
        }
        if added > 0 {
            self.cancel_power();
        }
        if count == 1 && self.settings.dialog && !inputs[0].hold {
            self.pending = Some(self.jobs[0].id.clone());
        }
        Ok(errors)
    }
    fn insert_job(&mut self, input: &Input, choice: Option<usize>) -> Result<()> {
        ensure!(input.issue.is_empty(), "{}", input.issue);
        let (url, media, auto_mode) = if let Some(path) = &input.local_file {
            ensure!(
                path.is_absolute() && input.convert.needed(&input.filename),
                tr!(
                    "Tệp cục bộ phải có định dạng đích khác.",
                    "Local files require a different output format."
                )
            );
            ensure!(
                !self.jobs.iter().any(|j| j.status != Done
                    && j.local_sources()
                        .any(|p| p.as_os_str().eq_ignore_ascii_case(path.as_os_str()))),
                tr!("Tệp đã có trong hàng đợi", "File already queued")
            );
            (String::new(), false, false)
        } else {
            let url = parse_url(input.url.trim())?;
            let media = input.media(&url);
            ensure!(
                !self
                    .jobs
                    .iter()
                    .any(|j| j.conflicts(url.as_str(), media, input.output)),
                tr!("Liên kết đã có trong hàng đợi", "Link already queued")
            );
            (url.to_string(), media, input.allow_page_fallback(&url))
        };
        ensure!(
            input.convert == Target::Keep
                || input
                    .group()
                    .is_some_and(|g| g.choices().contains(&input.convert)),
            tr!(
                "Định dạng không phù hợp với nguồn",
                "Format incompatible with source"
            )
        );
        let name = input.destination_name();
        if let Some(custom) = &input.custom_name {
            ensure!(
                !custom.is_empty() && custom == &clean_name(custom),
                tr!(
                    "Tên tệp không hợp lệ. Kiểm tra tên, ký tự đặc biệt và độ dài (tối đa 130 ký tự).",
                    "Invalid file name. Check special characters and length (up to 130 characters)."
                )
            );
        }
        // None = use the preference. 0 = root. 1.. = a category selected for this job.
        let s = &self.settings;
        let base = input.custom_folder.as_ref().unwrap_or(&s.folder);
        ensure!(
            base.is_absolute(),
            tr!(
                "Cần chọn đường dẫn thư mục đầy đủ.",
                "Select an absolute folder path."
            )
        );
        let route = (choice.is_none() && s.automatic).then(|| Route {
            base: base.clone(),
            fixed_folder: input.custom_folder.is_some(),
            rules: s.categories.clone(),
        });
        let (folder, category) = if let Some(route) = &route {
            route.resolve(url.as_str(), &name)
        } else if let Some(i) = choice.filter(|&i| i > 0) {
            let c = s
                .categories
                .get(i - 1)
                .context(tr!("Danh mục đã bị xóa", "Category deleted"))?;
            (s.folder.join(&c.folder), c.name.clone())
        } else {
            (s.folder.clone(), String::new())
        };
        let scratch = (!s.temp.as_os_str().is_empty()).then(|| s.temp.clone());

        let local = bandwidth::Bucket::default();
        local.set(u64::from(input.limit_kib) * 1024);
        self.jobs.insert(
            0,
            Job {
                browser: input.browser.clone().filter(|s| !media && s.url == url),
                global: self.global.clone(),
                local,
                limit_kib: input.limit_kib,
                priority: input.priority,
                id: Uuid::new_v4().to_string(),
                file_stamp: None,
                convert: input.convert,
                converting: None,
                source_ext: convert::extension(&input.source_name()),
                local_file: input.local_file.clone(),
                pages: vec![],
                url,
                source_page: input.source_page.as_deref().and_then(source_page),
                resumable: None,
                replacement: None,
                relocate: None,
                retries: 0,
                retry_at: None,
                network_retry: false,
                waiting_network: false,
                name,
                suggested_name: parse_url(&input.url).ok().and_then(|u| input.suggested(&u)),
                custom_name: if input.convert == Target::Merge {
                    Some(input.destination_name())
                } else {
                    input.custom_name.clone()
                },
                auto_mode,
                folder: input.custom_folder.clone().unwrap_or(folder),
                category,
                scratch,
                route,
                ipv4: s.ipv4,
                media,
                quality: self.settings.quality,
                output: input.output,
                prefer_unmarked: s.prefer_unmarked,
                status: if input.hold { Paused } else { Queued },
                timed_stop: false,
                completed_at: None,
                elapsed_ms: None,
                started: None,
                total: if media || input.browser.is_some() {
                    input.size
                } else {
                    0
                },
                bytes: 0,
                lanes: 0,
                lane_limit: Some(input.lane_limit.unwrap_or(s.lanes).clamp(1, 16)),
                error: String::new(),
                speed: 0,
                parts: vec![],
                fragments: None,
                stop: Default::default(),
                meter: Default::default(),
            },
        );
        Ok(())
    }
    pub(crate) fn next_ready(&mut self, now: Instant) -> Option<&mut Job> {
        // Newest first. max_by_key returns the last equal element (FIFO).
        self.jobs
            .iter_mut()
            .filter(|j| j.ready(now))
            .max_by_key(|j| j.priority)
    }
    pub fn active(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| matches!(j.status, Running | Pausing))
            .count()
    }
    pub fn remind_update(&mut self) {
        if self.settings.check_updates && self.updates.available && !self.updates.hide_dialog {
            self.updates.show_dialog = true;
        }
    }
    pub fn on_tray_open(&mut self) {
        if self.closing || !self.settings.check_updates {
            return;
        }
        if self.updates.available {
            self.remind_update();
        } else {
            self.updates.refresh_on_restore(Instant::now());
        }
    }
    pub fn update_blocked(&self) -> bool {
        self.power.action.is_some()
            || !self.prompts.is_empty()
            || self.active() > 0
            || self.jobs.iter().any(|j| j.status == Queued)
    }
    pub fn action(&mut self, action: &str, id: &str) -> Result<()> {
        if action == "rotate" {
            let old = std::mem::replace(&mut self.token, Uuid::new_v4().simple().to_string());
            if let Err(e) = self.save() {
                self.token = old;
                return Err(e);
            }
            self.sessions.clear();
            self.extension_version = None;
            return Ok(());
        }
        if action == "clear" {
            self.detach(|j| j.status == Done)?;
            return Ok(());
        }
        self.control(action, |j| id.is_empty() || j.id == id)
    }
    pub(super) fn control(&mut self, action: &str, selected: impl Fn(&Job) -> bool) -> Result<()> {
        self.cancel_power();
        let mut resumed = Vec::new();
        for (index, j) in self.jobs.iter_mut().enumerate() {
            if !selected(j) {
                continue;
            }
            match (action, &j.status) {
                ("pause", Running | Pausing) => j.stop_download(false),
                ("pause", Queued) => {
                    j.timed_stop = false;
                    j.waiting_network = false;
                    j.network_retry = false;
                    j.retry_at = None;
                    j.replacement = None;
                    j.relocate = None;
                    j.status = Paused;
                }
                ("resume", Paused | Error) if !self.closing => {
                    resumed.push((
                        index,
                        j.status.clone(),
                        std::mem::take(&mut j.error),
                        j.retries,
                        j.retry_at,
                    ));
                    j.retries = 0;
                    j.retry_at = None;
                    j.status = Queued
                }
                _ => {}
            }
        }
        if let Err(error) = self.save() {
            // Do not let the scheduler start a resume that failed to persist.
            // A pause must still stop active workers even if the disk is full.
            for (index, status, message, retries, retry_at) in resumed {
                let job = &mut self.jobs[index];
                (job.status, job.error, job.retries, job.retry_at) =
                    (status, message, retries, retry_at);
            }
            return Err(error);
        }
        Ok(())
    }
}
pub fn update(m: &Shared, j: &Job, f: impl FnOnce(&mut Job)) {
    if let Some(job) = m.lock().unwrap().jobs.iter_mut().find(|o| o.id == j.id) {
        f(job)
    }
}
pub fn schedule(shared: Shared) {
    thread::spawn(move || {
        let notifications = crate::notice::start(shared.clone());
        let mut awake = false;
        let mut check_network = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(150));
            let mut m = shared.lock().unwrap();
            let keep = m.settings.awake && m.active() > 0;
            if keep != awake {
                #[link(name = "kernel32")]
                unsafe extern "system" {
                    fn SetThreadExecutionState(flags: u32) -> u32;
                }
                // Continuous + system required, scoped to the scheduler thread.
                awake =
                    unsafe { SetThreadExecutionState(0x80000000 | u32::from(keep)) } != 0 && keep;
            }
            if m.closing {
                break;
            }
            if Instant::now() >= check_network {
                check_network = Instant::now() + Duration::from_secs(2);
                if m.jobs
                    .iter()
                    .any(|j| j.network_retry && j.retry_at.is_some())
                {
                    drop(m);
                    let connected = crate::shell::internet_available();
                    m = shared.lock().unwrap();
                    if m.closing {
                        break;
                    }
                    m.network_changed(connected);
                }
            }
            crate::update::tick(&shared, &mut m, &notifications);
            let default_lanes = m.settings.lanes;
            let ipv4 = m.settings.ipv4;
            m.sample_speed(Instant::now());
            if !m.apply_hours(Daily::now()) {
                continue;
            }
            while m.active() < m.settings.parallel.clamp(1, 6) {
                let now = Instant::now();
                let Some(j) = m.next_ready(now) else {
                    break;
                };
                j.stop = Default::default();
                j.timed_stop = false;
                j.status = Running;
                j.network_retry = false;
                j.waiting_network = false;
                j.error.clear();
                j.retry_at = None;
                j.start_timer(Instant::now());
                j.reset_speed();
                j.lanes = 0;
                let lanes = j.lane_limit.unwrap_or(default_lanes).clamp(1, 16);
                j.ipv4 = ipv4;
                let j = j.clone();
                let shared = shared.clone();
                let notifications = notifications.clone();
                thread::spawn(move || {
                    let result = std::panic::catch_unwind(|| run(&shared, &j, lanes))
                        .unwrap_or_else(|_| {
                            Err(anyhow::anyhow!(tr!(
                                "Tác vụ bị gián đoạn",
                                "Task interrupted"
                            )))
                        });
                    let ended = Instant::now();
                    let completed_at = result.is_ok().then(Completion::now);
                    let mut m = shared.lock().unwrap();
                    let mut completed = None;
                    if let Some(job) = m.jobs.iter_mut().find(|o| o.id == j.id) {
                        job.converting = None;
                        job.stop_timer(ended);
                        job.reset_speed();
                        match result {
                            Ok((name, len, folder, category)) => {
                                job.browser = None;
                                job.folder = folder;
                                job.category = category;
                                job.scratch = None;
                                job.route = None;
                                job.name = name;
                                job.bytes = len;
                                job.total = len;
                                job.status = Done;
                                job.pages.clear();
                                job.local_file = None;
                                job.timed_stop = false;
                                job.completed_at = completed_at;
                                job.record_file();
                                completed = Some(job.clone());
                            }
                            Err(_) if j.check().is_err() => job.stopped(),
                            Err(e) => job.failure(e, ended),
                        }
                    }
                    if m.power.action.is_some()
                        && m.jobs.iter().any(|j| matches!(j.status, Error | Paused))
                    {
                        m.cancel_power();
                    }
                    if let Err(e) = m.save() {
                        m.power = Power::default();
                        m.warning = e.to_string()
                    }
                    let notify = m.settings.notify;
                    drop(m);
                    if notify
                        && let Some(job) = completed
                        && notifications
                            .send(crate::notice::Notice::Download(Box::new(job)))
                            .is_err()
                    {
                        shared.lock().unwrap().warning = tr!(
                            "Không gửi được thông báo Windows.",
                            "Could not send Windows notification."
                        )
                        .into();
                    }
                });
            }
        }
    });
}
pub(crate) fn run(m: &Shared, j: &Job, lanes: usize) -> Result<(String, u64, PathBuf, String)> {
    let mut current = j.clone();
    if let Some(folder) = current.relocate.take() {
        crate::direct::relocate(m, &mut current, folder)?;
    }
    fs::create_dir_all(current.work()).context(tr!(
        "Không tạo được thư mục tải",
        "Could not create download folder"
    ))?;
    let (file, name) = if let Some(path) = &current.local_file {
        (
            path.clone(),
            path.file_name()
                .context(tr!("Tên tệp không hợp lệ", "Invalid file name"))?
                .to_string_lossy()
                .into_owned(),
        )
    } else if current.media {
        if current.total > 0 {
            crate::space::check(&current, &current.name, current.total, 0)?;
        }
        crate::media::download(m, &current, lanes)?
    } else {
        match crate::direct::download(m, &current, lanes) {
            Err(err)
                if current.auto_mode
                    && current.replacement.is_none()
                    && current.bytes == 0
                    && err.is::<crate::direct::MediaPage>() =>
            {
                current.check()?;
                current.media = true;
                update(m, j, |job| job.media = true);
                crate::media::download(m, &current, lanes)?
            }
            other => other?,
        }
    };
    current.check()?;
    if current.replacement.is_some() {
        current = m
            .lock()
            .unwrap()
            .jobs
            .iter()
            .find(|x| x.id == j.id)
            .cloned()
            .context(tr!("Không tìm thấy lượt tải", "Download not found"))?;
    }
    let j = &current;
    let choose = |path: &Path, alt: &str, replace| {
        if let Ok(dest) = files::stamp(path)
            && j.local_sources()
                .any(|source| files::stamp(source).is_ok_and(|s| s == dest))
        {
            return Ok(Decision::KeepBoth);
        }
        collision::ask(m, j, path, alt, replace)
    };
    if !j.convert.needed(&name) {
        ensure!(
            j.local_file.is_none(),
            tr!("Tệp đã đúng định dạng.", "File already in target format.")
        );
        if j.convert != Target::Keep {
            update(m, j, |x| x.source_ext = convert::extension(&name));
        }
        return finish(j, file, &name, &choose);
    }
    let mut files = vec![(file, name.clone())];
    for (i, page) in j.pages.iter().enumerate() {
        j.check()?;
        let item = if let Some(path) = &page.local {
            (path.clone(), page.name.clone())
        } else {
            let mut part = j.clone();
            part.url = page.url.clone();
            part.suggested_name = Some(page.name.clone());
            part.scratch = Some(j.work().join(i.to_string()));
            fs::create_dir_all(part.work())?;
            crate::direct::download(m, &part, lanes).with_context(|| {
                tr_format!(
                    "Không tải được ảnh thứ {}",
                    "Could not download image {}",
                    i + 2
                )
            })?
        };
        files.push(item);
    }
    let dir = j.work().join(Uuid::new_v4().to_string());
    fs::create_dir(&dir)?;
    let result = convert::run(m, j, &files, &dir)
        .context(tr!("Không đổi được định dạng", "Conversion failed"))
        .and_then(|output| {
            j.check()?;
            finish(j, output, &name, &choose)
        });
    if result.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    result
}
pub(crate) fn finish(
    j: &Job,
    file: PathBuf,
    name: &str,
    choose: &impl Fn(&Path, &str, bool) -> Result<Decision>,
) -> Result<(String, u64, PathBuf, String)> {
    let name = j.output_name(name);
    let (folder, category) = j
        .route
        .as_ref()
        .map(|route| route.resolve(&j.url, &name))
        .unwrap_or_else(|| (j.folder.clone(), j.category.clone()));
    fs::create_dir_all(&folder).context(tr!(
        "Không tạo được thư mục đích",
        "Could not create destination folder"
    ))?;
    let len = file.metadata()?.len();
    let name = match publish(&file, &folder, &name, choose) {
        Ok(n) => n,
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.raw_os_error() == Some(17)) =>
        {
            // ERROR_NOT_SAME_DEVICE. Never expose an incomplete file under its final name.
            crate::space::require(&folder, len, tr!("Ổ lưu", "Destination drive"))?;
            let part = folder.join(format!(".sudm-{}.tmp", Uuid::new_v4()));
            let mut out = fs::File::create_new(&part)?;
            let result = (|| -> Result<String> {
                use std::io::Read;
                let mut source = fs::File::open(&file)?;
                loop {
                    j.check()?;
                    if std::io::copy(&mut (&mut source).take(1024 * 1024), &mut out)? == 0 {
                        break;
                    }
                }
                out.sync_all()?;
                ensure!(
                    out.metadata()?.len() == len,
                    tr!("Sao chép chưa đầy đủ", "Incomplete copy")
                );
                drop(out);
                publish(&part, &folder, &name, choose)
            })();
            if result.is_err() {
                let _ = fs::remove_file(&part);
            }
            result?
        }
        Err(e) => return Err(e),
    };
    let _ = fs::remove_dir_all(j.work());
    Ok((name, len, folder, category))
}
