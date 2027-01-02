use super::*;
use std::{io, os::windows::ffi::OsStrExt, sync::mpsc};
use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Decision {
    KeepBoth,
    Replace,
}

#[derive(Clone)]
pub(crate) struct Collision {
    pub id: Uuid,
    pub path: PathBuf,
    pub alternative: String,
    pub can_replace: bool,
    reply: mpsc::Sender<Decision>,
}

impl Manager {
    pub fn answer_collision(&mut self, id: Uuid, decision: Decision) {
        if let Some(first) = self.collisions.front()
            && first.id == id
            && (first.can_replace || decision == Decision::KeepBoth)
        {
            let question = self.collisions.pop_front().unwrap();
            let _ = question.reply.send(decision);
        }
    }
}

pub(crate) fn ask(
    m: &Shared,
    j: &Job,
    path: &Path,
    alternative: &str,
    can_replace: bool,
) -> Result<Decision> {
    let (reply, rx) = mpsc::channel();
    let id = Uuid::new_v4();
    {
        let mut q = m.lock().unwrap();
        j.check()?;
        if let Some(job) = q.jobs.iter_mut().find(|job| job.id == j.id) {
            job.stop_timer(Instant::now());
            job.reset_speed();
        }
        q.focus_collision = true;
        q.collisions.push_back(Collision {
            id,
            path: path.to_owned(),
            alternative: alternative.to_owned(),
            can_replace,
            reply,
        });
    }
    // Leave the manager unlocked while the user decides. Pause and exit must still work.
    loop {
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(answer) => {
                let mut q = m.lock().unwrap();
                j.check()?;
                if let Some(job) = q.jobs.iter_mut().find(|job| job.id == j.id) {
                    job.start_timer(Instant::now());
                }
                return Ok(answer);
            }
            Err(mpsc::RecvTimeoutError::Timeout) if j.check().is_ok() => continue,
            _ => {
                m.lock().unwrap().collisions.retain(|c| c.id != id);
                bail!(tr!("Đã dừng lưu tệp", "Save canceled"))
            }
        }
    }
}

fn move_file(src: &Path, dest: &Path, replace: bool) -> io::Result<()> {
    // MoveFileExW needs an extended path beyond MAX_PATH. Resolve only the
    // parent so the destination can be new and the final entry is never followed.
    let wide = |p: &Path| -> io::Result<Vec<u16>> {
        let encode = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let path = encode(p);
        if path.len() > 260
            && let (Some(parent), Some(name)) = (p.parent(), p.file_name())
        {
            return Ok(encode(&parent.canonicalize()?.join(name)));
        }
        Ok(path)
    };
    let flags = if replace {
        MOVEFILE_REPLACE_EXISTING
    } else {
        0
    };
    // No COPY_ALLOWED. Stage a cross-volume copy beside the destination before publishing.
    let (src, dest) = (wide(src)?, wide(dest)?);
    if unsafe { MoveFileExW(src.as_ptr(), dest.as_ptr(), flags) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn publish(
    file: &Path,
    folder: &Path,
    name: &str,
    choose: &impl Fn(&Path, &str, bool) -> Result<Decision>,
) -> Result<String> {
    let dest = folder.join(name);
    let p = Path::new(name);
    let stem = p.file_stem().unwrap().to_string_lossy();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    'retry: loop {
        match move_file(file, &dest, false) {
            Ok(()) => return Ok(name.to_owned()),
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    || (e.kind() == io::ErrorKind::PermissionDenied
                        && dest.symlink_metadata().is_ok()) => {}
            Err(e) => return Err(e.into()),
        }
        let original = files::stamp(&dest).ok();
        let mut confirmed = false;
        for i in 1..10000 {
            let candidate = format!("{stem} ({i}){ext}");
            let next = folder.join(&candidate);
            if !confirmed {
                match next.symlink_metadata() {
                    Ok(_) => continue,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.into()),
                }
                if choose(&dest, &candidate, original.is_some())? == Decision::Replace {
                    let old = original.context(tr!(
                        "Không thể ghi đè thư mục, liên kết hoặc tệp không xác minh được.",
                        "Cannot overwrite a folder, link or unverified file."
                    ))?;
                    // Another job or program might have changed the target while the dialog was open.
                    if files::stamp(&dest).ok().as_ref() != Some(&old) {
                        continue 'retry;
                    }
                    move_file(file, &dest, true)?;
                    return Ok(name.to_owned());
                }
                confirmed = true;
            }
            match move_file(file, &next, false) {
                Ok(()) => return Ok(candidate),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        bail!(tr!(
            "Quá nhiều tệp trùng tên",
            "Too many files with the same name"
        ))
    }
}
