use crate::{manager::Job, ui::bytes};
use anyhow::{Context, Result, ensure};
use std::{os::windows::ffi::OsStrExt, path::Path};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumePathNameW};

struct Disk {
    root: String,
    available: u64,
}

fn disk(path: &Path) -> Result<Disk> {
    let dir = path.ancestors().find(|p| p.is_dir()).context(tr!(
        "Không tìm thấy ổ đĩa. Chọn lại thư mục.",
        "Drive not found. Select another folder."
    ))?;
    let wide: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0;
    let mut root = vec![0; 32768];
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) != 0
            && GetVolumePathNameW(wide.as_ptr(), root.as_mut_ptr(), root.len() as u32) != 0
    };
    ensure!(
        ok,
        tr_format!(
            "Không kiểm tra được dung lượng tại {}",
            "Could not check free space at {}",
            dir.display()
        )
    );
    let end = root.iter().position(|c| *c == 0).unwrap_or(root.len());
    Ok(Disk {
        root: String::from_utf16_lossy(&root[..end]),
        available,
    })
}

impl Disk {
    fn need(&self, size: u64, label: &str) -> Result<()> {
        ensure!(
            self.available >= size,
            tr_format!(
                "{label} {} còn {}. Thiếu {}. Hãy giải phóng dung lượng hoặc chọn ổ khác.",
                "{label} {} has {} free. Need {} more. Free up space or choose another drive.",
                self.root,
                bytes(self.available),
                bytes(size.saturating_sub(self.available))
            )
        );
        Ok(())
    }
}

pub fn require(folder: &Path, size: u64, label: &str) -> Result<()> {
    disk(folder)?.need(size, label)
}
pub fn available(folder: &Path) -> Result<u64> {
    Ok(disk(folder)?.available)
}
fn validate(temp: &Disk, dest: &Disk, size: u64, saved: u64) -> Result<()> {
    temp.need(size.saturating_sub(saved), tr!("Ổ tạm", "Temporary drive"))?;
    if !temp.root.eq_ignore_ascii_case(&dest.root) {
        dest.need(size, tr!("Ổ lưu", "Destination drive"))?;
    }
    Ok(())
}

pub fn check(j: &Job, name: &str, size: u64, saved: u64) -> Result<()> {
    let mut target = j.clone();
    target.set_name(name.to_owned());
    let temp = disk(&j.work())?;
    let dest = disk(&target.folder)?;
    validate(&temp, &dest, size, saved)
}

#[test]
fn same_volume_resume_and_cross_volume_copy() {
    let temp = Disk {
        root: "D:\\".into(),
        available: 20,
    };
    let other = Disk {
        root: "E:\\".into(),
        available: 99,
    };
    assert!(validate(&temp, &temp, 100, 80).is_ok());
    assert!(
        validate(&temp, &temp, 100, 79)
            .unwrap_err()
            .to_string()
            .contains(tr!("Ổ tạm", "Temporary drive"))
    );
    assert!(
        validate(&temp, &other, 100, 80)
            .unwrap_err()
            .to_string()
            .contains(tr!("Ổ lưu", "Destination drive"))
    );
    assert!(validate(&temp, &other, 99, 80).is_ok());
    let actual = disk(&std::env::temp_dir().join("sudm-directory-not-yet-created")).unwrap();
    assert!(!actual.root.is_empty() && actual.available > 0);
}
