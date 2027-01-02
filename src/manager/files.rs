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
        tr!(
            "Không xóa thư mục hoặc liên kết.",
            "Cannot delete folders or links."
        )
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

fn checked_file(j: &Job, delete: bool) -> Result<fs::File> {
    ensure!(
        j.status == Done
            && j.folder.is_absolute()
            && Path::new(&j.name).file_name() == Some(j.name.as_ref())
            && !j.name.contains([':', '\0'])
            && !j.name.ends_with(['.', ' ']),
        tr!(
            "Chỉ dùng được tệp đã hoàn tất có đường dẫn hợp lệ.",
            "A completed file with a valid path is required."
        )
    );
    let mut options = fs::OpenOptions::new();
    if delete {
        options
            .access_mode(DELETE | FILE_READ_ATTRIBUTES)
            .share_mode(0);
    } else {
        options
            .read(true)
            .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let file = options
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(j.folder.join(&j.name))
        .context(tr!(
            "Không mở được tệp. Tệp có thể đã di chuyển hoặc đang được sử dụng.",
            "Cannot open the file. It may have moved or be in use."
        ))?;
    let stamp = identify(&file)?;
    ensure!(
        file.metadata()?.len() == j.bytes && j.file_stamp.as_ref().is_none_or(|s| s == &stamp),
        tr!(
            "Tệp đã thay đổi so với lúc tải xong. Hãy kiểm tra lại.",
            "The file changed after download. Check it again."
        )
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
        return Err(std::io::Error::last_os_error())
            .context(tr!("Không xóa được tệp.", "Could not delete file."));
    }
    Ok(())
}

impl Manager {
    pub(super) fn detach(&mut self, selected: impl Fn(&Job) -> bool) -> Result<Vec<Job>> {
        ensure!(
            !self
                .jobs
                .iter()
                .any(|j| selected(j) && matches!(j.status, Running | Pausing)),
            tr!(
                "Hãy tạm dừng các lượt đã chọn và đợi dừng hẳn trước khi gỡ.",
                "Pause the selected downloads and wait for them to stop before removing them."
            )
        );
        let mut removed = Vec::new();
        for (index, job) in std::mem::take(&mut self.jobs).into_iter().enumerate() {
            if selected(&job) {
                removed.push((index, job));
            } else {
                self.jobs.push(job);
            }
        }
        if let Err(e) = self.save() {
            for (index, job) in removed {
                self.jobs.insert(index, job);
            }
            return Err(e);
        }
        self.cancel_power();
        Ok(removed.into_iter().map(|(_, j)| j).collect())
    }
    pub fn remove_selected(&mut self, ids: &std::collections::HashSet<String>) -> Result<()> {
        let removed = self.detach(|j| ids.contains(&j.id))?;
        let mut failed = 0;
        for j in removed {
            if j.status != Done
                && let Err(e) = fs::remove_dir_all(j.work())
                && e.kind() != std::io::ErrorKind::NotFound
            {
                failed += 1;
            }
        }
        if failed > 0 {
            self.warning = tr_format!(
                "Đã gỡ các mục nhưng không dọn được {failed} thư mục tải dở.",
                "Items removed, but {failed} temporary folders could not be cleared."
            );
        }
        Ok(())
    }
    pub fn remove(&mut self, id: &str, delete_file: bool) -> Result<()> {
        let index = self
            .jobs
            .iter()
            .position(|j| j.id == id)
            .context(tr!("Không tìm thấy mục tải", "Download not found"))?;
        let j = &self.jobs[index];
        ensure!(
            !matches!(j.status, Running | Pausing),
            tr!("Hãy tạm dừng trước", "Pause first")
        );
        let file = delete_file.then(|| checked_file(j, true)).transpose()?;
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
            fs::remove_dir_all(removed.work()).context(tr!(
                "Không dọn được các phần tải dở.",
                "Could not clear partial files."
            ))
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

impl Job {
    pub fn sha256(&self, cancelled: &AtomicBool) -> Result<String> {
        use sha2::{Digest, Sha256};
        use std::io::Read;
        let mut file = checked_file(self, false)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0; 1024 * 1024];
        loop {
            ensure!(
                !cancelled.load(Ordering::Relaxed),
                tr!("Đã dừng tính SHA-256.", "SHA-256 calculation stopped.")
            );
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }
}
