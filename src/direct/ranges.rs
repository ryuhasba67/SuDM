use super::{MAX_PARTS, Plan, part_count};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows_sys::Win32::System::{
    IO::DeviceIoControl,
    Ioctl::{FILE_SET_SPARSE_BUFFER, FSCTL_SET_SPARSE},
};

// Sparse allocation avoids zero-filling gaps before the first high-offset write.
// A volume that does not support it can still use the same bounded writes.
fn sparse(file: &File, enable: bool) {
    let flag = FILE_SET_SPARSE_BUFFER { SetSparse: enable };
    let mut returned = 0;
    unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_SPARSE,
            std::ptr::from_ref(&flag).cast(),
            size_of::<FILE_SET_SPARSE_BUFFER>() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        );
    }
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    plan: Plan,
    created: u64,
    identity: Option<(u32, u64)>,
    lengths: Vec<u64>,
}

pub(super) struct Ranges {
    pub plan: Plan,
    pub path: PathBuf,
    file: File,
    lengths: Vec<AtomicU64>,
}

pub(super) struct SavePoint {
    time: Instant,
    bytes: u64,
}
impl SavePoint {
    pub fn new(bytes: u64) -> Self {
        Self {
            time: Instant::now(),
            bytes,
        }
    }
    pub fn flush_if_due(&mut self, ranges: &Ranges, counts: &[u64], total: u64) -> Result<()> {
        let elapsed = self.time.elapsed();
        let delta = total - self.bytes;
        if delta > 0
            && (elapsed >= Duration::from_secs(4)
                || (delta >= 96 * 1024 * 1024 && elapsed >= Duration::from_secs(1)))
        {
            ranges.checkpoint(counts)?;
            *self = Self::new(total);
        }
        Ok(())
    }
}

impl Ranges {
    pub fn open(
        work: &Path,
        size: u64,
        tag: String,
        lanes: usize,
        check: impl Fn() -> Result<()>,
    ) -> Result<Self> {
        let path = work.join("payload.part");
        let state = work.join("ranges.json");
        // Keep the path bound to this file while independent writers open handles.
        let mut options = OpenOptions::new();
        options
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        let matches = |p: &Plan| {
            !tag.is_empty()
                && p.tag == tag
                && p.size == size
                && (1..=MAX_PARTS).contains(&p.count)
                && p.count as u64 <= size
        };
        let read = |path: &Path| -> Result<Option<Vec<u8>>> {
            Ok(if path.try_exists()? {
                Some(fs::read(path)?)
            } else {
                None
            })
        };
        if let Some(saved) =
            read(&state)?.and_then(|data| serde_json::from_slice::<Checkpoint>(&data).ok())
            && matches(&saved.plan)
            && saved.lengths.len() == saved.plan.count
            && saved.lengths.iter().enumerate().all(|(i, n)| {
                let (start, end) = saved.plan.bounds(i);
                *n <= end - start
            })
            && path.try_exists()?
            && path.symlink_metadata()?.is_file()
        {
            let file = options.open(&path)?;
            let meta = file.metadata()?;
            if meta.len() == size
                && meta.creation_time() == saved.created
                && saved.identity == crate::manager::file_identity(&file).ok()
            {
                return Ok(Self {
                    plan: saved.plan,
                    path,
                    file,
                    lengths: saved.lengths.into_iter().map(AtomicU64::new).collect(),
                });
            }
        }
        // Import the numbered pieces from older SuDM versions only for the same resource.
        let legacy = work.join("parts.json");
        let old = read(&legacy)?.and_then(|data| serde_json::from_slice::<Plan>(&data).ok());
        let import = old.as_ref().is_some_and(matches);
        let count = if import {
            old.as_ref().unwrap().count
        } else {
            part_count(size, lanes)
        };
        if state.try_exists()? {
            fs::remove_file(&state)?;
        }
        if path.try_exists()? {
            fs::remove_file(&path)?;
        }
        let file = options.create_new(true).open(&path)?;
        if count > 1 {
            sparse(&file, true);
        }
        file.set_len(size)
            .context("Không thể tạo tệp tạm đủ dung lượng")?;
        let out = Self {
            plan: Plan { size, tag, count },
            path,
            file,
            lengths: (0..count).map(|_| AtomicU64::new(0)).collect(),
        };
        if import {
            let mut buf = vec![0; 1024 * 1024];
            for i in 0..count {
                let part = work.join(i.to_string());
                if !part.try_exists()? {
                    continue;
                }
                let (start, end) = out.plan.bounds(i);
                // Old interrupted assembly may have already appended data to piece zero.
                let mut input = File::open(part)?.take(end - start);
                let mut dest = out.writer(i)?;
                loop {
                    check()?;
                    let n = input.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    dest.write_all(&buf[..n])?;
                    out.advance(i, n as u64);
                }
            }
        }
        out.checkpoint(&out.snapshot())?;
        if let Some(old) = old {
            fs::remove_file(legacy)?;
            for i in 0..old.count.min(MAX_PARTS) {
                let _ = fs::remove_file(work.join(i.to_string()));
            }
        }
        Ok(out)
    }

    pub fn len(&self, i: usize) -> u64 {
        self.lengths[i].load(Ordering::Acquire)
    }
    pub fn advance(&self, i: usize, n: u64) {
        self.lengths[i].fetch_add(n, Ordering::Release);
    }
    pub fn snapshot(&self) -> Vec<u64> {
        (0..self.plan.count).map(|i| self.len(i)).collect()
    }
    pub fn writer(&self, i: usize) -> Result<File> {
        let (start, end) = self.plan.bounds(i);
        let len = self.len(i);
        ensure!(len < end - start, "Phần tải đã đầy");
        // An independent handle has its own cursor. try_clone would share it.
        let mut file = OpenOptions::new().write(true).open(&self.path)?;
        file.seek(SeekFrom::Start(start + len))?;
        Ok(file)
    }

    pub fn checkpoint(&self, lengths: &[u64]) -> Result<()> {
        // Sample counters BEFORE flushing. Bytes written while flushing may safely
        // be requested again, but must not be assumed durable after a crash.
        self.file.sync_data()?;
        let meta = self.file.metadata()?;
        ensure!(
            meta.len() == self.plan.size,
            "Tệp tạm đã thay đổi kích thước"
        );
        if self.plan.tag.is_empty() {
            return Ok(());
        }
        let state = self.path.with_file_name("ranges.json");
        let temp = state.with_extension("tmp");
        let saved = Checkpoint {
            plan: self.plan.clone(),
            created: meta.creation_time(),
            identity: crate::manager::file_identity(&self.file).ok(),
            lengths: lengths.to_vec(),
        };
        let mut file = File::create(&temp)?;
        file.write_all(&serde_json::to_vec(&saved)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, state)?;
        Ok(())
    }

    pub fn finish(self) -> Result<PathBuf> {
        for i in 0..self.plan.count {
            let (start, end) = self.plan.bounds(i);
            ensure!(self.len(i) == end - start, "Phần tải chưa đầy đủ");
        }
        if self.plan.count > 1 {
            sparse(&self.file, false);
        }
        self.checkpoint(&self.snapshot())?;
        Ok(self.path)
    }
}
