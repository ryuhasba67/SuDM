#![cfg_attr(not(test), windows_subsystem = "windows")]
#[macro_use]
mod language;
mod browser;
mod convert;
mod direct;
mod manager;
mod media;
use anyhow::{Context, Result};
use manager::{Input, Manager, Shared};

use std::{fs, io::Read, thread};
use tiny_http::{Method, Request, Response, Server};
mod category;
mod icons;
mod native;
mod notice;
mod preview;
mod shell;
mod space;
mod ui;
mod update;

const ADDRESS: &str = "127.0.0.1:47821";
fn request(req: &mut Request, m: &Shared) -> (u16, String) {
    let get = |name: &'static str| {
        req.headers()
            .iter()
            .find(|v| v.field.equiv(name))
            .map(|v| v.value.as_str())
            .unwrap_or("")
    };
    if get("Host") != ADDRESS
        || get("X-SuDM-Token") != m.lock().unwrap().token
        || (!get("Origin").is_empty() && !get("Origin").starts_with("chrome-extension://"))
    {
        return (
            403,
            tr!("Mã ghép nối không đúng", "Incorrect pairing code").into(),
        );
    }
    let status = req.method() == &Method::Get && req.url() == "/status";
    let session = req.url() == "/browser/prompt";
    if status || req.url() == "/prompt" || session {
        let version = get("X-SuDM-Version");
        let version = semver::Version::parse(version)
            .ok()
            .filter(|v| v.pre.is_empty() && v.build.is_empty())
            .map(|v| v.to_string())
            .unwrap_or_default();
        let mut q = m.lock().unwrap();
        if q.extension_version.as_ref() != Some(&version) {
            if version != update::VERSION {
                q.warning = tr!("Tiện ích khác phiên bản hoặc quá cũ. Mở Tiện ích trình duyệt để kiểm tra thư mục.", "Extension version mismatch. Check the folder under Browser extension.").into();
            }
            q.extension_version = Some(version);
        }
    }
    if status {
        return (200, format!("SuDM {}", update::VERSION));
    }
    if req.method() == &Method::Post && req.url().starts_with("/browser/") && !session {
        return browser::receive(req, m);
    }
    let prompt = req.url() == "/prompt";
    let limit = if prompt { 128 * 20000 } else { 20000 };
    if req.method() != &Method::Post
        || !matches!(
            req.url(),
            "/add" | "/prompt" | "/formats" | "/browser/prompt"
        )
        || req.body_length().is_none_or(|s| s > limit)
    {
        return (400, tr!("Yêu cầu không hợp lệ", "Invalid request").into());
    }
    let mut body = String::new();
    if req
        .as_reader()
        .take(limit as u64 + 1)
        .read_to_string(&mut body)
        .is_err()
        || body.len() > limit
    {
        return (400, tr!("Dữ liệu không hợp lệ", "Invalid data").into());
    }
    if req.url() == "/formats" {
        let Ok(input) = serde_json::from_str::<Input>(&body) else {
            return (400, tr!("Thiếu liên kết", "Missing URL").into());
        };
        let ipv4 = m.lock().unwrap().settings.ipv4;
        return match media::formats(&input.url, ipv4) {
            Ok(list) => (200, list),
            Err(_) => (
                422,
                tr!(
                    "Chưa dò được chất lượng. Bạn vẫn có thể dùng nút tải thường.",
                    "Could not detect quality. You can still use the normal download button."
                )
                .into(),
            ),
        };
    }
    if session {
        return browser::prompt(m, &body);
    }
    if prompt {
        let items = if body.trim_start().starts_with('[') {
            serde_json::from_str::<Vec<Input>>(&body)
        } else {
            serde_json::from_str::<Input>(&body).map(|input| vec![input])
        };
        if let Ok(items) = items
            && body.len() <= items.len() * 20000
        {
            return match m.lock().unwrap().prompt(items) {
                Ok(()) => (
                    202,
                    tr!("Xác nhận tải trong SuDM", "Confirm download in SuDM").into(),
                ),
                Err(e) => (409, e.to_string()),
            };
        }
    } else if let Ok(input) = serde_json::from_str::<Input>(&body) {
        return match m.lock().unwrap().add(input) {
            Ok(()) => (200, tr!("Đã thêm vào SuDM", "Added to SuDM").into()),
            Err(e) => (400, e.to_string()),
        };
    }
    (400, tr!("Dữ liệu không hợp lệ", "Invalid data").into())
}
fn bridge(m: Shared) -> bool {
    let Ok(server) = Server::http(ADDRESS) else {
        return false;
    };
    let server = std::sync::Arc::new(server);
    for _ in 0..3 {
        let server = server.clone();
        let m = m.clone();
        thread::spawn(move || {
            for mut req in server.incoming_requests() {
                let (code, msg) = request(&mut req, &m);
                let mut response = Response::from_string(msg).with_status_code(code);
                if code == 200 && req.url() == "/status" {
                    let language = if m.lock().unwrap().settings.english {
                        "en"
                    } else {
                        "vi"
                    };
                    response.add_header(
                        tiny_http::Header::from_bytes("Content-Language", language).unwrap(),
                    );
                }
                let _ = req.respond(response);
            }
        });
    }
    true
}
fn start() -> Result<()> {
    let dir = directories::BaseDirs::new()
        .map(|d| d.data_local_dir().to_owned())
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from))
        .context(tr!("Không tìm thấy AppData", "AppData not found"))?
        .join("SuDM");
    fs::create_dir_all(&dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("app.lock"))?;
    if let Err(e) = lock.try_lock() {
        if matches!(e, std::fs::TryLockError::WouldBlock) && shell::restore_existing() {
            return Ok(());
        }
        return Err(e).context(tr!(
            "SuDM đang chạy. Hãy mở cửa sổ hiện có.",
            "SuDM is running. Open the existing window."
        ));
    }
    let m = Manager::load(dir.join("queue.json"))?;
    let failure = dir.join("update-error.txt");
    if failure.exists() {
        m.lock().unwrap().warning=tr!("Chưa cài được bản mới. Kiểm tra quyền ghi và đóng các công cụ đang chạy trước khi thử lại.", "Could not install the update. Check write permissions and close running tools before retrying.").into();
        let _ = fs::remove_file(failure);
    }
    m.lock().unwrap().settings.startup = shell::starts_with_windows();
    m.lock().unwrap().updates.hide_dialog = shell::update_dialog_hidden();
    let online = bridge(m.clone());
    manager::schedule(m.clone());
    native::run(m.clone(), online)?;
    update::on_exit(&m)
}
fn main() {
    if let Err(e) = start() {
        rfd::MessageDialog::new()
            .set_title("Su Download Manager")
            .set_description(format!("{e:#}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
use manager::Status;
#[cfg(test)]
use std::process::Command;
