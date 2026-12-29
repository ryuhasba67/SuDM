use super::*;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FileDispositionInfo,
    GetFileInformationByHandle, SetFileInformationByHandle,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Stamp {
    volume: u32,
    index: u64,
    modified: u64,
}

fn identify(file: &fs::File) -> Result<Stamp> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    ensure!(
        info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) == 0,
        "Không xóa thư mục hoặc liên kết."
    );
    let pair = |hi: u32, lo: u32| (u64::from(hi) << 32) | u64::from(lo);
    Ok(Stamp {
        volume: info.dwVolumeSerialNumber,
        index: pair(info.nFileIndexHigh, info.nFileIndexLow),
        modified: pair(
            info.ftLastWriteTime.dwHighDateTime,
            info.ftLastWriteTime.dwLowDateTime,
        ),
    })
}

// A download keeps changing its last-write time while its file ID stays stable.
pub(crate) fn file_identity(file: &fs::File) -> Result<(u32, u64)> {
    let stamp = identify(file)?;
    Ok((stamp.volume, stamp.index))
}

pub(super) fn stamp(path: &Path) -> Result<Stamp> {
    let file = fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    identify(&file)
}

fn checked_file(j: &Job) -> Result<fs::File> {
    ensure!(
        j.status == Done
            && j.folder.is_absolute()
            && Path::new(&j.name).file_name() == Some(j.name.as_ref())
            && !j.name.contains([':', '\0'])
            && !j.name.ends_with(['.', ' ']),
        "Chỉ xóa được tệp đã tải hoàn tất có đường dẫn hợp lệ."
    );
    let file = fs::OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(0)
        .open(j.folder.join(&j.name))
        .context("Không mở được tệp để xóa. Tệp có thể đã di chuyển hoặc đang được sử dụng.")?;
    let stamp = identify(&file)?;
    ensure!(
        file.metadata()?.len() == j.bytes && j.file_stamp.as_ref().is_none_or(|s| s == &stamp),
        "Tệp đã thay đổi. Hãy kiểm tra lại hoặc chỉ gỡ khỏi danh sách."
    );
    Ok(file)
}

// Delete through the same handle we checked. Never resolve the path again after confirmation.
fn delete(file: fs::File) -> Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_ref(&info).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error()).context("Không xóa được tệp.");
    }
    Ok(())
}

impl Manager {
    pub fn remove(&mut self, id: &str, delete_file: bool) -> Result<()> {
        let index = self
            .jobs
            .iter()
            .position(|j| j.id == id)
            .context("Không tìm thấy mục tải")?;
        let j = &self.jobs[index];
        ensure!(!matches!(j.status, Running | Pausing), "Hãy tạm dừng trước");
        let file = delete_file.then(|| checked_file(j)).transpose()?;
        let removed = self.jobs.remove(index);
        if removed.status != Done {
            self.cancel_power();
        }
        if let Err(error) = self.save() {
            self.jobs.insert(index, removed);
            return Err(error);
        }
        let result = if let Some(file) = file {
            delete(file)
        } else if removed.status != Done && removed.work().exists() {
            fs::remove_dir_all(removed.work()).context("Không dọn được các phần tải dở.")
        } else {
            Ok(())
        };
        if let Err(error) = result {
            self.jobs.insert(index, removed);
            self.save()?;
            return Err(error);
        }
        Ok(())
    }
}
