use crate::category::{self, Category, Route};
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
mod collision;
#[cfg(test)]
pub(crate) use collision::ask;
mod files;
mod speed;
pub(crate) use collision::{Collision, Decision, publish};
pub(crate) use files::file_identity;

pub type Shared = Arc<Mutex<Manager>>;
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
pub struct Job {
    pub id: String,
    pub url: String,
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
    pub prefer_unmarked: bool,
    pub status: Status,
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
            return clean_name(detected);
        };
        let mut path = PathBuf::from(clean_name(name));
        if (self.media || path.extension().is_none())
            && let Some(ext) = Path::new(detected).extension()
        {
            path.set_extension(ext);
        }
        clean_name(&path.to_string_lossy())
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
        ensure!(!self.stop.load(Ordering::Relaxed), "Đã tạm dừng");
        Ok(())
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub folder: PathBuf,
    pub lanes: usize,
    pub parallel: usize,
    pub quality: u32,
    #[serde(default = "enabled")]
    pub prefer_unmarked: bool,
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
        ensure!(
            self.folder.is_absolute()
                && (self.temp.as_os_str().is_empty() || self.temp.is_absolute()),
            "Thư mục tải và thư mục tạm cần đường dẫn đầy đủ."
        );
        ensure!(
            (1..=16).contains(&self.lanes) && (1..=6).contains(&self.parallel),
            "Cấu hình tải không hợp lệ"
        );
        for (i, c) in self.categories.iter().enumerate() {
            c.validate()?;
            ensure!(
                !self.categories[..i]
                    .iter()
                    .any(|v| v.name.to_lowercase() == c.name.to_lowercase()),
                "Tên danh mục bị trùng."
            );
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
pub struct Manager {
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
    pub url: String,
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
    pub fn batch_name(&self) -> String {
        parse_url(&self.url)
            .map(|url| self.preview(&url))
            .unwrap_or_else(|_| {
                if self.filename.is_empty() {
                    "Tệp chưa có tên".into()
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
        if let Some(name) = &self.custom_name {
            return clean_name(name);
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
        "Liên kết không hợp lệ"
    );
    let mut url = Url::parse(s).context("Liên kết không hợp lệ")?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none(),
        "Chỉ hỗ trợ HTTP/HTTPS không kèm tài khoản"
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
    if s.chars().count() > 130 {
        // Keep the file type, including for long titles returned by CDNs.
        let suffix = s
            .rfind('.')
            .map(|i| &s[i..])
            .filter(|e| e.len() <= 16)
            .unwrap_or("");
        s = s
            .chars()
            .take(130 - suffix.chars().count())
            .collect::<String>()
            + suffix;
    }
    if s.is_empty() {
        return "download".into();
    }
    let stem = s.split('.').next().unwrap().trim().to_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.chars().count() == 4)
    {
        s.insert(0, '_')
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
impl Manager {
    pub fn load(path: PathBuf) -> Result<Shared> {
        let existing = path.exists();
        let mut m = if path.exists() {
            serde_json::from_slice::<Self>(&fs::read(&path)?)
                .context("Không đọc được lịch sử tải")?
        } else {
            let folder = directories::UserDirs::new()
                .and_then(|u| u.download_dir().map(Path::to_owned))
                .or_else(|| {
                    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads"))
                })
                .context("Không tìm thấy thư mục tải xuống")?;
            Self {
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
                    folder,
                    lanes: 8,
                    parallel: 3,
                    quality: 0,
                    prefer_unmarked: true,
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
        m.warning.clear();
        if existing && m.settings.check_updates && m.last_version != crate::update::VERSION {
            m.warning = format!(
                "Đã cập nhật SuDM lên {}\n{}\nTải lại tiện ích và làm mới các tab đang mở.",
                crate::update::VERSION,
                crate::update::summary(crate::update::NOTES)
            );
        }
        m.last_version = crate::update::VERSION.into();
        for j in &mut m.jobs {
            ensure!(Uuid::parse_str(&j.id).is_ok(), "ID lỗi");
            if matches!(j.status, Running | Pausing | Queued) {
                j.status = Paused
            }
            if j.status != Done && !j.media && j.route.is_some() {
                j.set_name(j.name.clone());
            }
        }
        m.save()?;
        Ok(Arc::new(Mutex::new(m)))
    }
    pub fn save(&self) -> Result<()> {
        let temp = self.path.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, &self.path)?;
        Ok(())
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
            "SuDM đang bận"
        );
        let batch = inputs.len() > 1;
        for input in &mut inputs {
            let url = match parse_url(input.url.trim()) {
                Ok(url) => url,
                Err(e) if batch => {
                    input.issue = if input.url.is_empty() {
                        "Không tìm thấy nguồn tải hợp lệ".into()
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
                .any(|j| j.url == input.url && j.media == media && j.status != Done)
                || self
                    .prompts
                    .iter()
                    .flatten()
                    .any(|p| p.url == input.url && p.media(&url) == media)
            {
                ensure!(batch, "Liên kết đã có trong SuDM");
                input.issue = "Liên kết đã có trong SuDM".into();
            }
        }
        self.prompts.push_back(inputs);
        self.foreground = true;
        Ok(())
    }
    pub fn configure(&mut self, s: Settings) -> Result<()> {
        s.validate()?;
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
        Ok(())
    }
    pub fn add_as(&mut self, input: Input, choice: Option<usize>) -> Result<()> {
        self.add_batch(vec![input], choice).map(|_| ())
    }
    pub fn add_batch(&mut self, inputs: Vec<Input>, choice: Option<usize>) -> Result<Vec<String>> {
        let count = inputs.len();
        ensure!((1..=128).contains(&count), "Chọn từ 1 đến 128 tệp");
        ensure!(!self.closing, "SuDM đang đóng");
        let before = self.jobs.len();
        let mut errors = Vec::new();
        for (i, input) in inputs.iter().enumerate() {
            if let Err(e) = self.insert_job(input, choice) {
                if count == 1 {
                    return Err(e);
                }
                errors.push(format!("{}. {} — {e}", i + 1, input.batch_name()));
            }
        }
        let added = self.jobs.len() - before;
        if added > 0
            && let Err(e) = self.save()
        {
            self.jobs.drain(..added);
            return Err(e);
        }
        if count == 1 && self.settings.dialog {
            self.pending = Some(self.jobs[0].id.clone());
        }
        Ok(errors)
    }
    fn insert_job(&mut self, input: &Input, choice: Option<usize>) -> Result<()> {
        ensure!(input.issue.is_empty(), "{}", input.issue);
        let url = parse_url(input.url.trim())?;
        let media = input.media(&url);
        ensure!(
            !self
                .jobs
                .iter()
                .any(|j| j.url == url.as_str() && j.media == media && j.status != Done),
            "Liên kết đã có trong hàng đợi"
        );
        let name = input.preview(&url);
        if let Some(custom) = &input.custom_name {
            ensure!(
                !custom.is_empty() && custom == &clean_name(custom),
                "Tên tệp không hợp lệ. Kiểm tra tên, ký tự đặc biệt và độ dài (tối đa 130 ký tự)."
            );
        }
        // None = use the preference. 0 = root. 1.. = a category selected for this job.
        let s = &self.settings;
        let base = input.custom_folder.as_ref().unwrap_or(&s.folder);
        ensure!(base.is_absolute(), "Cần chọn đường dẫn thư mục đầy đủ.");
        let route = (choice.is_none() && s.automatic).then(|| Route {
            base: base.clone(),
            fixed_folder: input.custom_folder.is_some(),
            rules: s.categories.clone(),
        });
        let (folder, category) = if let Some(route) = &route {
            route.resolve(url.as_str(), &name)
        } else if let Some(i) = choice.filter(|&i| i > 0) {
            let c = s.categories.get(i - 1).context("Danh mục đã bị xóa")?;
            (s.folder.join(&c.folder), c.name.clone())
        } else {
            (s.folder.clone(), String::new())
        };
        let scratch = (!s.temp.as_os_str().is_empty()).then(|| s.temp.clone());
        let auto_mode = input.allow_page_fallback(&url);
        self.jobs.insert(
            0,
            Job {
                id: Uuid::new_v4().to_string(),
                file_stamp: None,
                url: url.to_string(),
                name,
                suggested_name: input.suggested(&url),
                custom_name: input.custom_name.clone(),
                auto_mode,
                folder: input.custom_folder.clone().unwrap_or(folder),
                category,
                scratch,
                route,
                ipv4: s.ipv4,
                media,
                quality: self.settings.quality,
                prefer_unmarked: s.prefer_unmarked,
                status: Queued,
                completed_at: None,
                elapsed_ms: None,
                started: None,
                total: 0,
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
    pub fn active(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| matches!(j.status, Running | Pausing))
            .count()
    }
    pub fn update_blocked(&self) -> bool {
        !self.prompts.is_empty()
            || self.active() > 0
            || self.jobs.iter().any(|j| j.status == Queued)
    }
    pub fn action(&mut self, action: &str, id: &str) -> Result<()> {
        if action == "rotate" {
            self.token = Uuid::new_v4().simple().to_string()
        }
        if action == "clear" {
            self.jobs.retain(|j| j.status != Done)
        }
        for j in &mut self.jobs {
            if !id.is_empty() && j.id != id {
                continue;
            }
            match (action, &j.status) {
                ("pause", Running) => {
                    j.stop_timer(Instant::now());
                    j.reset_speed();
                    j.stop.store(true, Ordering::Relaxed);
                    j.status = Pausing
                }
                ("pause", Queued) => j.status = Paused,
                ("resume", Paused | Error) if !self.closing => {
                    j.error.clear();
                    j.status = Queued
                }
                _ => {}
            }
        }
        self.save()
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
            crate::update::tick(&shared, &mut m, &notifications);
            let default_lanes = m.settings.lanes;
            let ipv4 = m.settings.ipv4;
            m.sample_speed(Instant::now());
            while m.active() < m.settings.parallel.clamp(1, 6) {
                let Some(j) = m.jobs.iter_mut().rev().find(|j| j.status == Queued) else {
                    break;
                };
                j.stop = Default::default();
                j.status = Running;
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
                        .unwrap_or_else(|_| Err(anyhow::anyhow!("Tác vụ bị gián đoạn")));
                    let ended = Instant::now();
                    let completed_at = result.is_ok().then(Completion::now);
                    let mut m = shared.lock().unwrap();
                    let mut completed = None;
                    if let Some(job) = m.jobs.iter_mut().find(|o| o.id == j.id) {
                        job.stop_timer(ended);
                        job.reset_speed();
                        match result {
                            Ok((name, len, folder, category)) => {
                                job.folder = folder;
                                job.category = category;
                                job.scratch = None;
                                job.route = None;
                                job.name = name;
                                job.bytes = len;
                                job.total = len;
                                job.status = Done;
                                job.completed_at = completed_at;
                                job.record_file();
                                completed = Some(job.clone());
                            }
                            Err(_) if j.check().is_err() => job.status = Paused,
                            Err(e) => {
                                job.error = format!("{e:#}");
                                job.status = Error
                            }
                        }
                    }
                    if let Err(e) = m.save() {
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
                        shared.lock().unwrap().warning = "Không gửi được thông báo Windows.".into();
                    }
                });
            }
        }
    });
}
fn run(m: &Shared, j: &Job, lanes: usize) -> Result<(String, u64, PathBuf, String)> {
    let choose = |path: &Path, alt: &str, replace| collision::ask(m, j, path, alt, replace);
    fs::create_dir_all(j.work()).context("Không tạo được thư mục tải")?;
    let (file, name) = if j.media {
        crate::media::download(m, j, lanes)?
    } else {
        match crate::direct::download(m, j, lanes) {
            Err(err) if j.auto_mode && err.is::<crate::direct::MediaPage>() => {
                j.check()?;
                let mut video = j.clone();
                video.media = true;
                update(m, j, |job| job.media = true);
                let (path, name) = crate::media::download(m, &video, lanes)?;
                video.check()?;
                return finish(&video, path, &name, &choose);
            }
            other => other?,
        }
    };
    j.check()?;
    finish(j, file, &name, &choose)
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
    fs::create_dir_all(&folder).context("Không tạo được thư mục đích")?;
    let len = file.metadata()?.len();
    let name = match publish(&file, &folder, &name, choose) {
        Ok(n) => n,
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.raw_os_error() == Some(17)) =>
        {
            // ERROR_NOT_SAME_DEVICE. Never expose an incomplete file under its final name.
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
                ensure!(out.metadata()?.len() == len, "Sao chép chưa đầy đủ");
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
