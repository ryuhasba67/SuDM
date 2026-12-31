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
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
};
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

// Wine can report the last write as the creation time. A second link keeps
// the original file ID from being recycled if payload.part is replaced.
const PIN: &str = "payload.ref";

fn identity_at(path: &Path) -> Option<(u32, u64)> {
    OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()
        .and_then(|file| crate::manager::file_identity(&file).ok())
        .filter(|&(_, index)| index != 0)
}

pub(super) fn remove_pin(path: &Path) -> Result<()> {
    let pin = path.with_file_name(PIN);
    if let Some(id) = identity_at(&pin)
        && identity_at(path) == Some(id)
    {
        fs::remove_file(pin)?;
    }
    Ok(())
}

pub(super) struct Ranges {
    pub plan: Plan,
    pub path: PathBuf,
    file: File,
    lengths: Vec<AtomicU64>,
}

// Keep forced flushes away from the hot path. The timer bounds the usual
// recovery window on slow links, the byte threshold helps on fast ones.
// A pause, failure or completion always saves separately after the writer exits.
fn checkpoint_due(elapsed: Duration, delta: u64) -> bool {
    delta > 0
        && (elapsed >= Duration::from_secs(10)
            || (elapsed >= Duration::from_secs(5) && delta >= 160 * 1024 * 1024))
}

impl Ranges {
    // Flush in the background. A slow disk must not prevent the coordinator from
    // reporting newly written bytes or observing a pause. Join before the final save.
    pub fn run(
        &self,
        workers: usize,
        pending: Vec<usize>,
        download: impl Fn(usize) -> Result<()> + Sync,
        mut report: impl FnMut(usize, &[u64]) -> Result<()>,
    ) -> Result<()> {
        use std::{sync::mpsc, thread};
        let mut saved: u64 = self.snapshot().iter().sum();
        let mut last = Instant::now();
        thread::scope(|scope| {
            let (tx, rx) = mpsc::sync_channel::<Vec<u64>>(0);
            let writer = scope.spawn(move || -> Result<()> {
                for counts in rx {
                    self.checkpoint(&counts)?;
                }
                Ok(())
            });
            let result = super::transfer::run(workers, pending, download, |active| {
                let counts = self.snapshot();
                report(active, &counts)?;
                let total: u64 = counts.iter().sum();
                let delta = total.saturating_sub(saved);
                // Skip a busy writer rather than queue stale snapshots.
                if total < self.plan.size
                    && checkpoint_due(last.elapsed(), delta)
                    && tx.try_send(counts).is_ok()
                {
                    saved = total;
                    last = Instant::now();
                }
                ensure!(!writer.is_finished(), "Không lưu được tiến độ tải");
                Ok(())
            });
            drop(tx);
            writer.join().unwrap()?;
            result
        })
    }

    // Never reset a checkpoint while inspecting a replacement URL or a new volume.
    pub fn saved(work: &Path) -> Result<Option<Self>> {
        let path = work.join("payload.part");
        let state = work.join("ranges.json");
        // Keep the path bound to this file while independent writers open handles.
        let mut options = OpenOptions::new();
        options
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        let matches = |p: &Plan| {
            !p.tag.is_empty() && (1..=MAX_PARTS).contains(&p.count) && p.count as u64 <= p.size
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
            if meta.len() == saved.plan.size
                && saved.identity == crate::manager::file_identity(&file).ok()
                && (meta.creation_time() == saved.created
                    || (meta.creation_time() == meta.last_write_time()
                        && saved.identity.is_some()
                        && identity_at(&work.join(PIN)) == saved.identity))
            {
                return Ok(Some(Self {
                    plan: saved.plan,
                    path,
                    file,
                    lengths: saved.lengths.into_iter().map(AtomicU64::new).collect(),
                }));
            }
        }
        Ok(None)
    }

    pub fn open(
        work: &Path,
        size: u64,
        tag: String,
        lanes: usize,
        check: impl Fn() -> Result<()>,
    ) -> Result<Self> {
        if let Some(saved) = Self::saved(work)?
            && saved.plan.size == size
            && saved.plan.tag == tag
        {
            return Ok(saved);
        }
        let path = work.join("payload.part");
        let state = work.join("ranges.json");
        let mut options = OpenOptions::new();
        options
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        // Import the numbered pieces from older SuDM versions only for the same resource.
        let legacy = work.join("parts.json");
        let old = if legacy.try_exists()? {
            serde_json::from_slice::<Plan>(&fs::read(&legacy)?).ok()
        } else {
            None
        };
        let import = old.as_ref().is_some_and(|p| {
            !tag.is_empty()
                && p.tag == tag
                && p.size == size
                && (1..=MAX_PARTS).contains(&p.count)
                && p.count as u64 <= size
        });
        let count = if import {
            old.as_ref().unwrap().count
        } else {
            part_count(size, lanes)
        };
        if state.try_exists()? {
            fs::remove_file(&state)?;
        }
        if path.try_exists()? {
            remove_pin(&path)?;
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

    pub fn copy_to(&self, work: &Path, job: &crate::manager::Job) -> Result<()> {
        let path = work.join("payload.part");
        let mut file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)?;
        if self.plan.count > 1 {
            sparse(&file, true);
        }
        file.set_len(self.plan.size)?;
        let mut src = File::open(&self.path)?;
        let mut buf = vec![0; 1024 * 1024];
        let counts = self.snapshot();
        for (i, &count) in counts.iter().enumerate() {
            let start = self.plan.bounds(i).0;
            src.seek(SeekFrom::Start(start))?;
            file.seek(SeekFrom::Start(start))?;
            let mut left = count;
            while left > 0 {
                job.check()?;
                let n = left.min(buf.len() as u64) as usize;
                src.read_exact(&mut buf[..n])?;
                file.write_all(&buf[..n])?;
                left -= n as u64;
            }
        }
        Self {
            path,
            file,
            plan: self.plan.clone(),
            lengths: counts.iter().copied().map(AtomicU64::new).collect(),
        }
        .checkpoint(&counts)?;
        ensure!(
            Self::saved(work)?.is_some_and(|s| s.snapshot() == counts && s.plan == self.plan),
            "Không xác minh được tiến độ trên ổ mới"
        );
        Ok(())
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
        if meta.creation_time() == meta.last_write_time()
            && saved.identity.is_some_and(|(_, index)| index != 0)
            && (1..self.plan.size).contains(&lengths.iter().sum())
        {
            // Volumes without hard links still require an exact creation time.
            let _ = fs::hard_link(&self.path, self.path.with_file_name(PIN));
        }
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
        drop(self.file);
        remove_pin(&self.path)?;
        Ok(self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_checkpoints_allow_windows_to_buffer_writes() {
        const MIB: u64 = 1024 * 1024;
        let seconds = Duration::from_secs;
        assert!(!checkpoint_due(seconds(4), 128 * MIB));
        assert!(!checkpoint_due(seconds(4), 1024 * MIB));
        assert!(!checkpoint_due(seconds(5), 159 * MIB));
        assert!(checkpoint_due(seconds(5), 160 * MIB));
        assert!(!checkpoint_due(seconds(9), 1));
        assert!(checkpoint_due(seconds(10), 1));
        assert!(!checkpoint_due(seconds(60), 0));
    }
}
