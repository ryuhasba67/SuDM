use crate::manager::Shared;
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const REPO: &str = "ryuhasba67/SuDM";
const ARCHIVE: &str = "SuDM-Windows-x64.zip";
const PERIOD: Duration = Duration::from_secs(6 * 3600);
const TRAY_INTERVAL: Duration = Duration::from_secs(60);
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NOTES: &str = include_str!("../RELEASE.md");

pub fn local_notes() -> &'static str {
    if crate::language::english() {
        NOTES
            .split_once("## English")
            .map_or(NOTES, |(_, english)| english.trim())
    } else {
        NOTES
            .split_once("## English")
            .map_or(NOTES, |(vi, _)| vi.trim())
    }
}

#[derive(Default)]
pub struct Updates {
    pub changes: Option<(String, String)>,
    pub status: String,
    pub busy: bool,
    pub available: bool,
    pub show_dialog: bool,
    pub hide_dialog: bool,
    pub focus: bool,
    pub progress: Option<f32>,
    pub size: u64,
    pub failed: bool,
    pub restart: bool,
    ready: Option<Installer>,
    staging: bool,
    pub request: Option<bool>,
    next: Option<Instant>,
    last_tray_check: Option<Instant>,
    notified: String,
}
struct Installer {
    child: Child,
    package: Package,
    since: Instant,
}
impl Updates {
    pub fn refresh_on_restore(&mut self, now: Instant) {
        if self.busy || self.ready() || self.request.is_some() {
            return;
        }
        // Advance the automatic check without turning it into a manual install.
        if self
            .last_tray_check
            .is_none_or(|last| now.duration_since(last) >= TRAY_INTERVAL)
        {
            self.next = Some(now);
            self.last_tray_check = Some(now);
        }
    }
    pub fn ready(&self) -> bool {
        self.ready.is_some()
    }
    pub fn install(&mut self) {
        self.restart = true;
        if !self.busy && !self.ready() {
            self.request = Some(true);
        }
    }
    pub fn can_restart(&self, blocked: bool) -> bool {
        self.restart
            && !blocked
            && self
                .ready
                .as_ref()
                .is_some_and(|i| i.since.elapsed() >= Duration::from_secs(1))
    }
}
struct Package {
    dir: PathBuf,
    digest: String,
    version: String,
    manual: bool,
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    state: String,
}

struct Candidate {
    version: String,
    digest: String,
    size: u64,
    notes: String,
}
pub fn summary(notes: &str) -> String {
    let text = notes
        .lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty()
                && !line.starts_with(['#', '!', '<'])
                && !line.contains("://")
                && !line.starts_with("SHA-256")
        })
        .unwrap_or(tr!(
            "Mở SuDM để xem thông tin bản cập nhật.",
            "Open SuDM for update details."
        ))
        .trim_start_matches(['-', '*', ' ', '•'])
        .replace(['*', '`'], "");
    if text.chars().count() > 125 {
        format!("{}…", text.chars().take(122).collect::<String>())
    } else {
        text
    }
}
fn candidate(json: &[u8]) -> Result<Option<Candidate>> {
    let release: Release = serde_json::from_slice(json).context(tr!(
        "Phản hồi GitHub không hợp lệ.",
        "Invalid GitHub response."
    ))?;
    if release.prerelease || release.draft {
        return Ok(None);
    }
    let raw = release.tag_name.strip_prefix('v').context(tr!(
        "Tag cần có dạng v1.2.3.",
        "Expected a tag such as v1.2.3."
    ))?;
    let version = Version::parse(raw)?;
    if !version.pre.is_empty()
        || !version.build.is_empty()
        || version <= Version::parse(env!("CARGO_PKG_VERSION"))?
    {
        return Ok(None);
    }
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == ARCHIVE && a.state == "uploaded")
        .context(tr!(
            "Bản mới chưa có SuDM-Windows-x64.zip.",
            "SuDM-Windows-x64.zip is missing from the new release."
        ))?;
    let hash = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .context(tr!(
            "GitHub chưa cung cấp SHA-256 hợp lệ.",
            "GitHub has not provided a valid SHA-256."
        ))?;
    ensure!(
        (1..=1024 * 1024 * 1024).contains(&asset.size),
        tr!(
            "Kích thước gói cập nhật không hợp lệ.",
            "Invalid update size."
        )
    );
    let notes = release
        .body
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            tr!(
                "Bản phát hành này chưa có ghi chú thay đổi.",
                "No release notes available."
            )
            .into()
        });
    Ok(Some(Candidate {
        version: version.to_string(),
        digest: hash.to_ascii_lowercase(),
        size: asset.size,
        notes,
    }))
}

fn gh(root: &Path) -> Result<Command> {
    let exe = root.join("bin/gh.exe");
    ensure!(
        exe.is_file(),
        tr!(
            "Thiếu bin\\gh.exe. Hãy giải nén đầy đủ bản portable.",
            "Missing bin\\gh.exe. Extract the entire portable package."
        )
    );
    let mut cmd = Command::new(exe);
    cmd.current_dir(root)
        .creation_flags(0x08000000)
        .env("GH_HOST", "github.com")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

fn verify(path: &Path, digest: &str, size: u64) -> Result<()> {
    let mut input = fs::File::open(path)?;
    ensure!(
        input.metadata()?.len() == size,
        tr!("Gói tải chưa đủ dung lượng.", "Incomplete download.")
    );
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == digest,
        tr!(
            "SHA-256 không khớp. Đã hủy cập nhật.",
            "SHA-256 mismatch. Update canceled."
        )
    );
    Ok(())
}
fn progress(package: &Package, shared: &Shared, received: u64, size: u64) -> bool {
    let mut m = shared.lock().unwrap();
    m.updates.progress = Some(0.9 * received as f32 / size as f32);
    m.updates.status = tr_format!(
        "Đang tải · {:.1} / {:.1} MB",
        "Downloading · {:.1} / {:.1} MB",
        received as f64 / 1048576.,
        size as f64 / 1048576.
    );
    m.closing
        || !(package.manual
            || m.updates.restart
            || (m.settings.check_updates && m.settings.auto_update))
}
fn client() -> Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("SuDM/", env!("CARGO_PKG_VERSION")))
        .build()?)
}
fn public_release() -> Result<Vec<u8>> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    Ok(client()?
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()?
        .error_for_status()?
        .bytes()?
        .to_vec())
}
fn fetch_public(
    zip: &Path,
    version: &str,
    size: u64,
    mut cancel: impl FnMut(u64) -> bool,
) -> Result<()> {
    let url = format!("https://github.com/{REPO}/releases/download/v{version}/{ARCHIVE}");
    let mut stream = client()?
        .get(url)
        .timeout(Duration::from_secs(1800))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.without_url())?;
    let mut out = fs::File::create_new(zip)?;
    let mut buffer = vec![0; 256 * 1024];
    let mut received = 0u64;
    loop {
        let n = stream.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        received += n as u64;
        ensure!(
            received <= size && !cancel(received),
            tr!("Đã dừng tải bản cập nhật.", "Update download stopped.")
        );
        out.write_all(&buffer[..n])?;
    }
    out.sync_all()?;
    Ok(())
}
fn fetch(root: &Path, package: &Package, size: u64, shared: &Shared, public: bool) -> Result<()> {
    let zip = package.dir.join(ARCHIVE);
    if public {
        fetch_public(&zip, &package.version, size, |n| {
            progress(package, shared, n, size)
        })?;
        return Ok(());
    }
    let mut child = gh(root)?
        .args([
            "release",
            "download",
            &format!("v{}", package.version),
            "-R",
            REPO,
            "--pattern",
            ARCHIVE,
            "--output",
        ])
        .arg(&zip)
        .stdout(Stdio::null())
        .spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                tr!(
                    "Không tải được gói cập nhật từ GitHub.",
                    "Could not download update from GitHub."
                )
            );
            break;
        }
        let received = zip.metadata().map_or(0, |v| v.len());
        let cancel = progress(package, shared, received, size);
        if cancel || received > size || start.elapsed() > Duration::from_secs(1800) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!(tr!("Đã dừng tải bản cập nhật.", "Update download stopped."));
        }
        thread::sleep(Duration::from_millis(350));
    }
    Ok(())
}
fn prepare(package: &Package, size: u64, shared: &Shared, parent: u32) -> Result<Child> {
    let lock = {
        let mut m = shared.lock().unwrap();
        m.updates.status = tr!("Đang xác minh SHA-256…", "Verifying SHA-256…").into();
        m.updates.progress = Some(0.9);
        m.lock_path()
    };
    verify(&package.dir.join(ARCHIVE), &package.digest, size)?;
    let powershell = PathBuf::from(
        std::env::var_os("SystemRoot").context(tr!("Thiếu SystemRoot", "Missing SystemRoot"))?,
    )
    .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut child = Command::new(powershell)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../tools/install-update.ps1"),
        ])
        .env("SUDM_STAGE", &package.dir)
        .env("SUDM_HASH", &package.digest)
        .env("SUDM_VERSION", &package.version)
        .env("SUDM_LOCK", lock)
        .env("SUDM_PID", parent.to_string())
        .env("SUDM_INTERACTIVE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context(tr!(
            "Không khởi động được trình cập nhật.",
            "Could not start updater."
        ))?;
    let output = BufReader::new(child.stdout.take().unwrap());
    for line in output.lines().map_while(Result::ok) {
        if line == "READY" {
            return Ok(child);
        }
        if let Some((done, total)) = line
            .strip_prefix("EXTRACT ")
            .and_then(|s| s.split_once(' '))
            && let (Ok(done), Ok(total)) = (done.parse::<u64>(), total.parse::<u64>())
            && total > 0
            && done <= total
        {
            let mut m = shared.lock().unwrap();
            m.updates.status = tr!(
                "Đang giải nén và kiểm tra ứng dụng cùng tiện ích…",
                "Extracting and verifying the app and extension…"
            )
            .into();
            m.updates.progress = Some(0.91 + 0.08 * done as f32 / total as f32);
        }
    }
    let _ = child.wait();
    anyhow::bail!(tr!(
        "Không thể chuẩn bị gói cập nhật. Kiểm tra dung lượng và phiên bản trong gói.",
        "Failed to prepare update. Check available space and package version."
    ))
}
fn check(
    shared: &Shared,
    manual: bool,
    notifications: &std::sync::mpsc::Sender<crate::notice::Notice>,
) -> Result<()> {
    let root = std::env::current_exe()?.parent().unwrap().to_owned();
    let (data, public) = if let Ok(data) = public_release() {
        (data, true)
    } else {
        let reply = gh(&root)?
            .args([
                "api",
                "--hostname",
                "github.com",
                &format!("repos/{REPO}/releases/latest"),
            ])
            .output()?;
        ensure!(
            reply.status.success(),
            tr!(
                "Chưa đọc được GitHub. Kiểm tra mạng, đăng nhập và quyền xem kho riêng tư.",
                "Could not reach GitHub. Check network, sign-in and private repository access."
            )
        );
        (reply.stdout, false)
    };
    let Some(Candidate {
        version,
        digest,
        size,
        notes,
    }) = candidate(&data)?
    else {
        let mut m = shared.lock().unwrap();
        m.updates.available = false;
        m.updates.restart = false;
        m.updates.show_dialog = false;
        m.updates.changes = None;
        m.updates.status = tr!("Bạn đang dùng phiên bản mới nhất.", "You are up to date.").into();
        return Ok(());
    };
    let short = summary(&notes);
    let (notify, download) = {
        let mut m = shared.lock().unwrap();
        if m.closing {
            return Ok(());
        }
        let download = manual || (m.settings.check_updates && m.settings.auto_update);
        let notify = m.updates.notified != version && m.settings.check_updates;
        m.updates.available = true;
        m.updates.size = size;
        m.updates.changes = Some((version.clone(), notes));
        m.updates.status = tr_format!(
            "Có SuDM v{version} · {:.1} MB",
            "SuDM v{version} available · {:.1} MB",
            size as f64 / 1048576.
        );
        if notify {
            m.updates.notified = version.clone();
            m.remind_update();
        }
        m.updates.staging = download;
        m.updates.progress = download.then_some(0.);
        (notify, download)
    };
    if notify {
        let _ = notifications.send(crate::notice::Notice::Update {
            version: version.clone(),
            changes: short,
            automatic: download,
        });
    }
    if !download {
        return Ok(());
    }
    let dir = root.join(format!(".sudm-update-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).context(tr!(
        "Không ghi được vào thư mục SuDM.",
        "Cannot write to the SuDM folder."
    ))?;
    let package = Package {
        dir,
        version,
        digest,
        manual,
    };
    let child = fetch(&root, &package, size, shared, public)
        .and_then(|()| prepare(&package, size, shared, std::process::id()))
        .inspect_err(|_| {
            let _ = fs::remove_dir_all(&package.dir);
        })?;
    let mut m = shared.lock().unwrap();
    m.updates.status = tr!(
        "Đã xác minh ứng dụng và tiện ích. Sẵn sàng cài đặt.",
        "App and extension verified. Ready to install."
    )
    .into();
    m.updates.progress = Some(1.);
    m.updates.ready = Some(Installer {
        child,
        package,
        since: Instant::now(),
    });
    Ok(())
}

// Called from the queue scheduler, including while the main window is in the tray.
pub fn tick(
    shared: &Shared,
    m: &mut crate::manager::Manager,
    notifications: &std::sync::mpsc::Sender<crate::notice::Notice>,
) {
    let u = &mut m.updates;
    if u.busy || u.ready.is_some() {
        return;
    }
    let now = Instant::now();
    let due = u.next.get_or_insert(now + Duration::from_secs(1));
    if u.request.is_none() && (!m.settings.check_updates || now < *due) {
        return;
    }
    let manual = u.request.take().unwrap_or(false);
    u.next = Some(now + PERIOD);
    u.busy = true;
    u.failed = false;
    u.progress = None;
    u.status = tr!("Đang kiểm tra GitHub…", "Checking GitHub…").into();
    let shared = shared.clone();
    let notifications = notifications.clone();
    thread::spawn(move || {
        let result = check(&shared, manual, &notifications);
        let mut m = shared.lock().unwrap();
        m.updates.busy = false;
        m.updates.staging = false;
        if let Err(e) = result {
            m.updates.failed = true;
            m.updates.progress = None;
            m.updates.restart = false;
            m.updates.status = e.to_string();
        }
    });
}

pub fn on_exit(shared: &Shared) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(3);
    while shared.lock().unwrap().updates.staging && Instant::now() < until {
        thread::sleep(Duration::from_millis(50));
    }
    let mut m = shared.lock().unwrap();
    let Some(Installer {
        mut child,
        package: pkg,
        ..
    }) = m.updates.ready.take()
    else {
        return Ok(());
    };
    if !pkg.manual && !(m.settings.check_updates && m.settings.auto_update) && !m.updates.restart {
        drop(child.stdin.take());
        child.wait()?;
        fs::remove_dir_all(pkg.dir)?;
        return Ok(());
    }
    writeln!(
        child.stdin.take().unwrap(),
        "{}",
        if m.updates.restart {
            "restart"
        } else {
            "install"
        }
    )
    .context(tr!(
        "Trình cập nhật đã dừng. Hãy mở lại SuDM để thử lại.",
        "Updater stopped. Restart SuDM to try again."
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_restore_advances_the_six_hour_check() {
        let now = Instant::now();
        let mut u = Updates {
            next: Some(now + PERIOD),
            ..Default::default()
        };
        u.refresh_on_restore(now);
        assert_eq!(u.next, Some(now));
        assert!(u.request.is_none());
        u.next = Some(now + PERIOD);
        u.refresh_on_restore(now + Duration::from_secs(5));
        assert_eq!(u.next, Some(now + PERIOD));
        u.busy = true;
        u.refresh_on_restore(now + TRAY_INTERVAL);
        assert_eq!(u.next, Some(now + PERIOD));
        u.busy = false;
        u.request = Some(true);
        u.refresh_on_restore(now + TRAY_INTERVAL);
        assert_eq!(u.request, Some(true));
        u.request = None;
        u.refresh_on_restore(now + TRAY_INTERVAL);
        assert_eq!(u.next, Some(now + TRAY_INTERVAL));
    }
    #[test]
    fn only_new_stable_version_with_verified_asset() -> Result<()> {
        let mut data = serde_json::json!({"tag_name":"v999.10.0","draft":false,"prerelease":false,
            "assets":[{"name":ARCHIVE,"digest":format!("sha256:{}","a".repeat(64)),"size":500,"state":"uploaded"}]});
        let check = |v: &serde_json::Value| candidate(v.to_string().as_bytes());
        data["body"] = "## Điểm mới\n\n- **Đổi tên tệp** trước khi tải.\n- Thêm cập nhật.".into();
        let next = check(&data)?.unwrap();
        assert_eq!(next.version, "999.10.0");
        assert_eq!(summary(&next.notes), "Đổi tên tệp trước khi tải.");
        assert!(next.notes.contains("Thêm cập nhật."));
        for key in ["draft", "prerelease"] {
            data[key] = true.into();
            assert!(check(&data)?.is_none());
            data[key] = false.into();
        }
        for tag in [
            "v0.0.1",
            concat!("v", env!("CARGO_PKG_VERSION")),
            "v999.10.0-beta.1",
        ] {
            data["tag_name"] = tag.into();
            assert!(check(&data)?.is_none());
        }
        data["tag_name"] = "v999.10.0".into();
        data["assets"][0]["digest"] = "sha256:bad".into();
        assert!(check(&data).is_err());
        data["assets"] = serde_json::json!([]);
        assert!(check(&data).is_err());
        Ok(())
    }
    #[test]
    fn reject_incomplete_or_changed_archive() -> Result<()> {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::write(&path, b"fixture")?;
        let hash = format!("{:x}", Sha256::digest(b"fixture"));
        verify(&path, &hash, 7)?;
        assert!(verify(&path, &hash, 10).is_err());
        fs::write(&path, b"changed")?;
        assert!(verify(&path, &hash, 7).is_err());
        fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    #[ignore = "Requires a ZIP built locally by tools/package.ps1 -Draft"]
    fn packaged_update() -> Result<()> {
        let root = std::env::temp_dir().join(format!("sudm-qa-{}", uuid::Uuid::new_v4()));
        let dir = root.join(format!(".sudm-update-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        fs::create_dir(&dir)?;
        fs::create_dir(root.join("bin"))?;
        fs::create_dir(root.join("extension"))?;
        fs::write(root.join("SuDM.exe"), b"old")?;
        let m = crate::manager::Manager::load(root.join("queue.json"))?;
        let zip = dir.join(ARCHIVE);
        let size = fs::copy(Path::new("dist/draft").join(ARCHIVE), &zip)?;
        let mut hash = Sha256::new();
        io::copy(&mut fs::File::open(&zip)?, &mut hash)?;
        let package = Package {
            dir: dir.clone(),
            version: VERSION.into(),
            digest: format!("{:x}", hash.finalize()),
            manual: true,
        };
        let child = prepare(&package, size, &m, i32::MAX as u32)?;
        {
            let mut q = m.lock().unwrap();
            let u = &mut q.updates;
            assert!(u.progress.unwrap() >= 0.98);
            assert_eq!(fs::read(root.join("SuDM.exe"))?, b"old");
            u.ready = Some(Installer {
                child,
                package,
                since: Instant::now() - Duration::from_secs(2),
            });
            assert!(!u.can_restart(false));
            u.install();
            assert!(!u.can_restart(true));
            assert!(u.can_restart(false));
            u.restart = false; // Do not launch an app using a real Windows profile.
        }
        on_exit(&m)?;
        let start = Instant::now();
        while dir.exists() && start.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(100));
        }
        assert!(!dir.exists());
        for file in ["SuDM.exe", "extension/manifest.json", "extension/worker.js"] {
            assert_eq!(
                fs::read(root.join(file))?,
                fs::read(Path::new("dist/draft/SuDM").join(file))?
            );
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    #[ignore = "Downloads the public v0.2.7 release without installing it"]
    fn public_github_release() -> Result<()> {
        let data = public_release()?;
        let release: Release = serde_json::from_slice(&data)?;
        if release.tag_name == "v0.2.7" {
            assert!(candidate(&data)?.is_none());
        }
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let result = fetch_public(&path, "0.2.7", 206425908, |_| false).and_then(|_| {
            verify(
                &path,
                "7578d4b22141288664c8564f4b955fa4c11a1241a750cc95704c43e20ab1a6ba",
                206425908,
            )
        });
        let _ = fs::remove_file(path);
        result
    }
}
