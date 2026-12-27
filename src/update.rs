use crate::manager::Shared;
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const REPO: &str = "ryuhasba67/SuDM";
const ARCHIVE: &str = "SuDM-Windows-x64.zip";
const PERIOD: Duration = Duration::from_secs(6 * 3600);
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NOTES: &str = include_str!("../RELEASE.md");

#[derive(Default)]
pub struct Updates {
    pub changes: Option<(String, String)>,
    pub status: String,
    pub busy: bool,
    pub available: bool,
    pub ready: Option<Package>,
    pub restart: bool,
    pub staging: bool,
    pub request: Option<bool>,
    next: Option<Instant>,
    notified: String,
}
pub struct Package {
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
        .unwrap_or("Xem nội dung cập nhật trong Cài đặt → Cập nhật.")
        .trim_start_matches(['-', '*', ' ', '•'])
        .replace(['*', '`'], "");
    if text.chars().count() > 125 {
        format!("{}…", text.chars().take(122).collect::<String>())
    } else {
        text
    }
}
fn candidate(json: &[u8]) -> Result<Option<Candidate>> {
    let release: Release = serde_json::from_slice(json).context("Phản hồi GitHub không hợp lệ.")?;
    if release.prerelease || release.draft {
        return Ok(None);
    }
    let raw = release
        .tag_name
        .strip_prefix('v')
        .context("Tag cần có dạng v1.2.3.")?;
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
        .context("Bản mới chưa có SuDM-Windows-x64.zip.")?;
    let hash = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .context("GitHub chưa cung cấp SHA-256 hợp lệ.")?;
    ensure!(
        (1..=1024 * 1024 * 1024).contains(&asset.size),
        "Kích thước gói cập nhật không hợp lệ."
    );
    let notes = release
        .body
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Bản phát hành này chưa có ghi chú thay đổi.".into());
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
        "Thiếu bin\\gh.exe. Hãy giải nén đầy đủ bản portable."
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

#[cfg(test)]
mod tests {
    use super::*;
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
fn verify(path: &Path, digest: &str, size: u64) -> Result<()> {
    let mut input = fs::File::open(path)?;
    ensure!(
        input.metadata()?.len() == size,
        "Gói tải chưa đủ dung lượng."
    );
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == digest,
        "SHA-256 không khớp. Đã hủy cập nhật."
    );
    Ok(())
}
fn progress(package: &Package, shared: &Shared, received: u64, size: u64) -> bool {
    let mut m = shared.lock().unwrap();
    m.updates.status = format!(
        "Đang tải v{} · {}%",
        package.version,
        received.saturating_mul(100) / size
    );
    m.closing || (!package.manual && !(m.settings.check_updates && m.settings.auto_update))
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
            "Đã dừng tải bản cập nhật."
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
        return verify(&zip, &package.digest, size);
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
            ensure!(status.success(), "Không tải được gói cập nhật từ GitHub.");
            break;
        }
        let received = zip.metadata().map_or(0, |v| v.len());
        let cancel = progress(package, shared, received, size);
        if cancel || received > size || start.elapsed() > Duration::from_secs(1800) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Đã dừng tải bản cập nhật.");
        }
        thread::sleep(Duration::from_millis(350));
    }
    verify(&zip, &package.digest, size)
}
fn check(shared: &Shared, manual: bool) -> Result<()> {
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
            "Chưa đọc được GitHub. Kiểm tra mạng, đăng nhập và quyền xem kho riêng tư."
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
        m.updates.changes = None;
        m.updates.status = "Bạn đang dùng phiên bản mới nhất.".into();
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
        m.updates.changes = Some((version.clone(), notes));
        m.updates.status = format!("Có SuDM v{version} · {:.1} MB", size as f64 / 1048576.);
        if notify {
            m.updates.notified = version.clone();
            m.warning =
                format!("SuDM {VERSION} → {version}\n{short}\nXem thêm trong Cài đặt → Cập nhật.");
        }
        (notify, download)
    };
    if notify {
        let _ = crate::notice::new_version(&version, &short, download);
    }
    if !download {
        return Ok(());
    }
    {
        let mut m = shared.lock().unwrap();
        if m.closing {
            return Ok(());
        }
        m.updates.staging = true;
    }
    let dir = root.join(format!(".sudm-update-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).context("Không ghi được vào thư mục SuDM.")?;
    let package = Package {
        dir,
        version,
        digest,
        manual,
    };
    if let Err(err) = fetch(&root, &package, size, shared, public) {
        let _ = fs::remove_dir_all(&package.dir);
        return Err(err);
    }
    let mut m = shared.lock().unwrap();
    m.updates.status = format!(
        "Đã kiểm tra v{} · Sẽ cài khi thoát hẳn SuDM.",
        package.version
    );
    m.updates.ready = Some(package);
    Ok(())
}

// Called from the queue scheduler, including while the main window is in the tray.
pub fn tick(shared: &Shared, m: &mut crate::manager::Manager) {
    let u = &mut m.updates;
    if u.busy || u.ready.is_some() {
        return;
    }
    let now = Instant::now();
    let due = u.next.get_or_insert(now + Duration::from_secs(5));
    if u.request.is_none() && (!m.settings.check_updates || now < *due) {
        return;
    }
    let manual = u.request.take().unwrap_or(false);
    u.next = Some(now + PERIOD);
    u.busy = true;
    u.status = "Đang kiểm tra GitHub…".into();
    let shared = shared.clone();
    thread::spawn(move || {
        let result = check(&shared, manual);
        let mut m = shared.lock().unwrap();
        m.updates.busy = false;
        m.updates.staging = false;
        if let Err(e) = result {
            m.updates.status = e.to_string();
        }
    });
}

pub fn on_exit(shared: &Shared, lock: &Path) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(3);
    while shared.lock().unwrap().updates.staging && Instant::now() < until {
        thread::sleep(Duration::from_millis(50));
    }
    let mut m = shared.lock().unwrap();
    let Some(pkg) = m.updates.ready.take() else {
        return Ok(());
    };
    if !pkg.manual && !(m.settings.check_updates && m.settings.auto_update) && !m.updates.restart {
        fs::remove_dir_all(pkg.dir)?;
        return Ok(());
    }
    let powershell = PathBuf::from(std::env::var_os("SystemRoot").context("Thiếu SystemRoot")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    Command::new(powershell)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../tools/install-update.ps1"),
        ])
        .env("SUDM_STAGE", &pkg.dir)
        .env("SUDM_HASH", pkg.digest)
        .env("SUDM_VERSION", pkg.version)
        .env("SUDM_LOCK", lock)
        .env("SUDM_PID", std::process::id().to_string())
        .env("SUDM_RESTART", if m.updates.restart { "1" } else { "0" })
        .spawn()
        .context("Không khởi động được trình cập nhật.")?;
    Ok(())
}
