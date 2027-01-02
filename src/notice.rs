use crate::manager::{Job, Shared, Status};
use anyhow::{Result, ensure};
use std::{ffi::OsStr, os::windows::ffi::OsStrExt, path::Path, ptr::null};
use windows_sys::Win32::{
    Foundation::RPC_E_CHANGED_MODE,
    System::Com::{CoInitialize, CoTaskMemFree, CoUninitialize},
    UI::Shell::{ILCreateFromPathW, SHOpenFolderAndSelectItems, ShellExecuteW},
};
use winrt_toast_reborn::{Action, Toast, ToastManager};
const ID: &str = "SuDM.SuDownloadManager";
pub fn folder(path: &Path) -> Result<()> {
    show_folder(path, None)
}

fn show_folder(dir: &Path, selection: Option<&Path>) -> Result<()> {
    show_folder_with(dir, selection, select_file, launch)
}

fn show_folder_with(
    dir: &Path,
    selection: Option<&Path>,
    select: impl FnOnce(&Path) -> bool,
    open: impl FnOnce(&OsStr) -> Result<()>,
) -> Result<()> {
    ensure!(
        dir.is_dir(),
        tr!("Thư mục không tồn tại.", "Folder does not exist.")
    );
    // Toast actions run on a fresh thread. The UI may already have initialized COM.
    let init = unsafe { CoInitialize(null()) };
    let selected = (init >= 0 || init == RPC_E_CHANGED_MODE)
        && selection.is_some_and(|path| path.is_file() && select(path));
    let result = if selected {
        Ok(())
    } else {
        open(dir.as_os_str())
    };
    if init >= 0 {
        unsafe { CoUninitialize() };
    }
    result
}

fn select_file(path: &Path) -> bool {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // With zero child IDs the shell opens the parent and selects this one item.
    unsafe {
        let item = ILCreateFromPathW(name.as_ptr());
        if item.is_null() {
            return false;
        }
        let result = SHOpenFolderAndSelectItems(item, 0, null(), 0);
        CoTaskMemFree(item.cast());
        result >= 0
    }
}

pub fn open(job: &Job, file: bool) -> Result<()> {
    let path = job.folder.join(&job.name);
    if !file {
        return show_folder(&job.folder, (job.status == Status::Done).then_some(&path));
    }
    ensure!(
        job.status == Status::Done && path.is_file(),
        tr!("Không tìm thấy tệp đã tải.", "Downloaded file not found.")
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
            .set_title(tr!("Mở tệp đã tải?", "Open downloaded file?"))
            .set_description(tr_format!(
                "Chỉ mở nếu bạn tin tưởng nguồn của tệp này.\n{}",
                "Only open this file if you trust the source.\n{}",
                job.name
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if yes != rfd::MessageDialogResult::Yes {
            return Ok(());
        }
    }
    launch(path.as_os_str())
}
pub fn source(job: &Job) -> Result<()> {
    let mut url = crate::manager::parse_url(job.source_page.as_deref().unwrap_or(&job.url))?;
    if job.source_page.is_none() && !job.media {
        url.set_path("/");
        url.set_query(None);
    }
    launch(OsStr::new(url.as_str()))
}
fn launch(path: &OsStr) -> Result<()> {
    let name: Vec<u16> = path.encode_wide().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            null(),
            name.as_ptr(),
            null(),
            null(),
            1,
        )
    };
    ensure!(
        result as isize > 32,
        tr!(
            "Windows không mở được mục này. Hãy kiểm tra ứng dụng mặc định.",
            "Windows could not open the item. Check your default app."
        )
    );
    Ok(())
}
fn register() -> Result<()> {
    let icon = std::env::current_exe()?
        .with_file_name("extension")
        .join("su128.png");
    winrt_toast_reborn::register(
        ID,
        "Su Download Manager",
        icon.exists().then_some(icon.as_path()),
    )?;
    Ok(())
}
pub enum Notice {
    Download(Box<Job>),
    Update {
        version: String,
        changes: String,
        automatic: bool,
    },
}
pub fn activate_update(shared: &Shared) {
    let mut m = shared.lock().unwrap();
    if !m.closing {
        m.updates.focus = true;
        m.updates.show_dialog = true;
    }
}
fn new_version(shared: Shared, version: String, changes: String, automatic: bool) -> Result<()> {
    register()?;
    let mut toast = Toast::new();
    toast
        .tag("update")
        .launch("update")
        .text1(format!("SuDM {} → {version}", crate::update::VERSION))
        .text2(changes)
        .text3(if automatic {
            tr!(
                "Đang tải bản mới. Bấm để xem tiến độ và mở lại SuDM.",
                "Downloading update. Click to see progress and restart SuDM."
            )
        } else {
            tr!(
                "Bấm để xem và tải bản mới.",
                "Click to view and download the update."
            )
        })
        .action(Action::new(
            tr!("Xem cập nhật", "View update"),
            "update",
            "",
        ));
    ToastManager::new(ID)
        .on_activated(None, move |_| activate_update(&shared))
        .show(&toast)?;
    Ok(())
}
fn show(shared: Shared, job: Job) -> Result<()> {
    register()?;
    let mut toast = Toast::new();
    toast
        .text1(if job.convert.needed(&format!("file.{}", job.source_ext)) {
            tr_format!("Hoàn tất · {}", "Completed · {}", job.convert.label())
        } else {
            tr!("Tải xuống hoàn tất", "Download complete").into()
        })
        .text2(job.name.clone())
        .action(Action::new(tr!("Mở tệp", "Open file"), "open", ""))
        .action(Action::new(tr!("Mở thư mục", "Open folder"), "folder", ""));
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
            fallback.lock().unwrap().warning = tr!(
                "Windows không hiển thị được thông báo hoàn tất.",
                "Windows could not show a completion notification."
            )
            .into()
        })
        .show(&toast)?;
    Ok(())
}
// Keep a WinRT apartment alive for activation events after a transfer thread exits.
pub fn start(m: Shared) -> std::sync::mpsc::Sender<Notice> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        #[link(name = "combase", kind = "raw-dylib")]
        unsafe extern "system" {
            fn RoInitialize(init: u32) -> i32;
            fn RoUninitialize();
        }
        let result = unsafe { RoInitialize(1) }; // RO_INIT_MULTITHREADED
        for notice in rx {
            if result < 0 {
                m.lock().unwrap().warning = tr_format!(
                    "Windows không khởi tạo được thông báo · {result:#x}",
                    "Windows could not initialize notifications · {result:#x}"
                );
                continue;
            }
            let sent = match notice {
                Notice::Download(job) => show(m.clone(), *job),
                Notice::Update {
                    version,
                    changes,
                    automatic,
                } => new_version(m.clone(), version, changes, automatic),
            };
            if let Err(e) = sent {
                m.lock().unwrap().warning = tr_format!(
                    "Không gửi được thông báo Windows · {e}",
                    "Could not send Windows notification · {e}"
                )
            }
        }
        if result >= 0 {
            unsafe { RoUninitialize() };
        }
    });
    tx
}

#[test]
fn reveal_download_or_open_only_its_folder() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("SuDM thử, {}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir)?;
    let file = dir.join("Tệp tải, 01.exe");
    std::fs::write(&file, [])?;
    let mut opened = 0;
    let mut open_dir = |path: &OsStr| {
        opened += 1;
        assert_eq!(path, dir.as_os_str());
        Ok(())
    };
    show_folder_with(
        &dir,
        Some(&file),
        |path| path == file,
        |_| panic!("Mở hai lần"),
    )?;
    show_folder_with(&dir, Some(&file), |_| false, &mut open_dir)?;
    std::fs::remove_file(&file)?;
    for selection in [Some(file.as_path()), None] {
        show_folder_with(
            &dir,
            selection,
            |_| panic!("Không có tệp để chọn"),
            &mut open_dir,
        )?;
    }
    assert_eq!(opened, 3);
    std::fs::remove_dir(&dir)?;
    assert!(folder(&dir).is_err());
    Ok(())
}
