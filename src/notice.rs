use crate::manager::{Job, Shared, Status};
use anyhow::{Result, ensure};
use std::{os::windows::ffi::OsStrExt, path::Path, process::Command};
use winrt_toast_reborn::{Action, Toast, ToastManager};
const ID: &str = "SuDM.SuDownloadManager";
pub fn folder(path: &Path) -> Result<()> {
    ensure!(path.is_dir(), "Thư mục không tồn tại.");
    Command::new("explorer.exe").arg(path).spawn()?;
    Ok(())
}
pub fn open(job: &Job, file: bool) -> Result<()> {
    let path = job.folder.join(&job.name);
    if !file {
        if job.status == Status::Done && path.is_file() {
            Command::new("explorer.exe")
                .arg("/select,")
                .arg(&path)
                .spawn()?;
            return Ok(());
        }
        return folder(&job.folder);
    }
    ensure!(
        job.status == Status::Done && path.is_file(),
        "Không tìm thấy tệp đã tải."
    );
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if !matches!(
        ext.as_str(),
        "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "png"
            | "avif"
            | "bmp"
            | "txt"
            | "mp3"
            | "mp4"
            | "m4a"
            | "ogg"
            | "flac"
            | "mkv"
            | "mov"
            | "webm"
            | "wav"
            | "pdf"
            | "zip"
            | "7z"
            | "rar"
            | "avi"
            | "opus"
            | "aac"
    ) {
        let yes = rfd::MessageDialog::new()
            .set_title("Mở tệp đã tải?")
            .set_description(format!(
                "Chỉ mở nếu bạn tin tưởng nguồn của tệp này.\n{}",
                job.name
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if yes != rfd::MessageDialogResult::Yes {
            return Ok(());
        }
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            op: *const u16,
            path: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let none = std::ptr::null();
    let result = unsafe { ShellExecuteW(0, none, name.as_ptr(), none, none, 1) };
    ensure!(
        result > 32,
        "Windows không mở được tệp. Hãy kiểm tra ứng dụng mặc định."
    );
    Ok(())
}
fn show(shared: Shared, job: Job) -> Result<()> {
    let icon = std::env::current_exe()?
        .with_file_name("extension")
        .join("su128.png");
    winrt_toast_reborn::register(
        ID,
        "Su Download Manager",
        icon.exists().then_some(icon.as_path()),
    )?;
    let mut toast = Toast::new();
    toast
        .text1("Tải xuống hoàn tất")
        .text2(job.name.clone())
        .action(Action::new("Mở tệp", "open", ""))
        .action(Action::new("Mở thư mục", "folder", ""));
    let fallback = shared.clone();
    ToastManager::new(ID)
        .on_activated(None, move |event| {
            let file = event.is_some_and(|action| action.arg == "open");
            let job = job.clone();
            let m = shared.clone();
            std::thread::spawn(move || {
                if let Err(e) = open(&job, file) {
                    m.lock().unwrap().warning = e.to_string()
                }
            });
        })
        .on_failed(move |_| {
            fallback.lock().unwrap().warning =
                "Windows không hiển thị được thông báo hoàn tất.".into()
        })
        .show(&toast)?;
    Ok(())
}
// Keep a WinRT apartment alive for activation events after a transfer thread exits.
pub fn start(m: Shared) -> std::sync::mpsc::Sender<Job> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        #[link(name = "combase", kind = "raw-dylib")]
        unsafe extern "system" {
            fn RoInitialize(init: u32) -> i32;
            fn RoUninitialize();
        }
        let result = unsafe { RoInitialize(1) }; // RO_INIT_MULTITHREADED
        for job in rx {
            if result < 0 {
                m.lock().unwrap().warning =
                    format!("Windows không khởi tạo được thông báo · {result:#x}");
            } else if let Err(e) = show(m.clone(), job) {
                m.lock().unwrap().warning = format!("Không gửi được thông báo Windows · {e}")
            }
        }
        if result >= 0 {
            unsafe { RoUninitialize() };
        }
    });
    tx
}
