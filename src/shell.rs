use anyhow::{Context, Result, ensure};
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicU8, Ordering},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{
            DefSubclassProc, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
            RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ENTRY: &str = "SuDM";
fn command() -> Result<String> {
    Ok(format!("\"{}\" --tray", std::env::current_exe()?.display()))
}
pub fn starts_with_windows() -> bool {
    let current = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(ENTRY));
    matches!((current,command()),(Ok(value),Ok(expected)) if value.eq_ignore_ascii_case(&expected))
}
pub fn startup(enabled: bool) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN)
        .context("Không mở được cài đặt khởi động của Windows")?;
    if enabled {
        key.set_value(ENTRY, &command()?)
            .context("Không bật được khởi động cùng Windows")?;
    } else if starts_with_windows() {
        key.delete_value(ENTRY)
            .context("Không tắt được khởi động cùng Windows")?;
    }
    Ok(())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn restore_existing() -> bool {
    unsafe {
        let hwnd = FindWindowW(null(), wide("Su Download Manager").as_ptr());
        if hwnd.is_null() {
            return false;
        }
        if !std::env::args_os().any(|v| v == "--tray") {
            ShowWindowAsync(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
        true
    }
}

// A shell activation can arrive while Windows has hidden the HWND independently of winit.
pub fn foreground(window: &Window) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        let hwnd = handle.hwnd.get() as HWND;
        unsafe {
            ShowWindow(
                hwnd,
                if IsIconic(hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(hwnd);
        }
    }
}

const CALLBACK: u32 = WM_APP + 615;
static REQUEST: AtomicU8 = AtomicU8::new(0);
pub enum Request {
    Open,
    Exit,
    RestartExplorer,
}
pub fn take_request() -> Option<Request> {
    match REQUEST.swap(0, Ordering::Relaxed) {
        1 => Some(Request::Open),
        2 => Some(Request::Exit),
        3 => Some(Request::RestartExplorer),
        _ => None,
    }
}
unsafe extern "system" fn on_message(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    taskbar: usize,
) -> isize {
    if taskbar != 0 && msg as usize == taskbar {
        REQUEST.store(3, Ordering::Relaxed);
    }
    if msg == CALLBACK && w == 1 {
        match l as u32 {
            WM_LBUTTONUP => REQUEST.store(1, Ordering::Relaxed),
            WM_RBUTTONUP => unsafe {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return 0;
                }
                AppendMenuW(menu, MF_STRING, 1, wide("Mở SuDM").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, 2, wide("Thoát SuDM").as_ptr());
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                SetForegroundWindow(hwnd);
                let action = TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_RETURNCMD,
                    p.x,
                    p.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                PostMessageW(hwnd, WM_NULL, 0, 0);
                if action == 1 || action == 2 {
                    REQUEST.store(action as u8, Ordering::Relaxed);
                }
            },
            _ => {}
        }
        return 0;
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

// The icon and subclass live on the event-loop thread and are removed before the window.
pub struct Tray(NOTIFYICONDATAW);
impl Tray {
    pub fn install(window: &Window) -> Result<Self> {
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            anyhow::bail!("Cần cửa sổ Windows")
        };
        let hwnd = handle.hwnd.get() as HWND;
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: CALLBACK,
            hIcon: unsafe { LoadIconW(GetModuleHandleW(null()), 1usize as *const u16) },
            ..Default::default()
        };
        for (dst, src) in icon
            .szTip
            .iter_mut()
            .zip("Su Download Manager".encode_utf16())
        {
            *dst = src;
        }
        unsafe {
            if icon.hIcon.is_null() {
                icon.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
            }
            let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            ensure!(
                SetWindowSubclass(hwnd, Some(on_message), 1, taskbar as usize) != 0,
                "Không gắn được menu khay hệ thống"
            );
            let tray = Self(icon);
            ensure!(
                Shell_NotifyIconW(NIM_ADD, &tray.0) != 0,
                "Windows không hiển thị được biểu tượng khay hệ thống"
            );
            Ok(tray)
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.0);
            RemoveWindowSubclass(self.0.hWnd, Some(on_message), 1);
        }
    }
}
