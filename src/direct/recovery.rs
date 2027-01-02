use super::*;
use anyhow::{anyhow, bail};
use std::{
    fs,
    io::{self, Seek, SeekFrom},
};

// Delayed retries return the slot to the scheduler. Never sleep through a pause.
#[derive(Debug)]
struct Temporary(StatusCode, Option<u64>);
impl std::fmt::Display for Temporary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} {}",
            tr!("Máy chủ trả về HTTP", "Server returned HTTP"),
            self.0
        )
    }
}
impl std::error::Error for Temporary {}

pub(super) fn status(code: StatusCode, headers: &HeaderMap) -> Result<()> {
    match code.as_u16() {
        200 if headers.contains_key(CONTENT_RANGE) => {
            bail!(tr!(
                "Máy chủ trả về phạm vi dữ liệu trong phản hồi tệp đầy đủ.",
                "The server returned a byte range in a full-file response."
            ))
        }
        200..=299 => Ok(()),
        401 | 403 | 410 => bail!(tr_format!(
            "HTTP {code}. Liên kết có thể đã hết hạn hoặc cần đăng nhập. Mở trang nguồn để lấy liên kết mới.",
            "HTTP {code}. Link expired or sign-in required. Open the source page to get a new link."
        )),
        408 | 425 | 429 | 500 | 502 | 503 | 504 => {
            let after = headers
                .get(RETRY_AFTER)
                .map(|_| header(headers, RETRY_AFTER).parse().unwrap_or(u64::MAX));
            Err(Temporary(code, after).into())
        }
        _ => bail!(tr_format!(
            "Máy chủ trả về HTTP {code}",
            "Server returned HTTP {code}"
        )),
    }
}

pub(crate) fn quick_retry(e: &anyhow::Error) -> bool {
    use io::ErrorKind::*;
    if let Some(e) = e.downcast_ref::<reqwest::Error>() {
        return e.is_timeout() || e.is_connect() || e.is_body();
    }
    e.downcast_ref::<io::Error>().is_some_and(|e| {
        matches!(
            e.kind(),
            TimedOut | ConnectionAborted | ConnectionReset | UnexpectedEof | BrokenPipe
        ) || e.get_ref().is_some_and(|err| err.is::<reqwest::Error>())
    })
}
pub(crate) fn retry_delay(e: &anyhow::Error, attempt: usize) -> Option<Duration> {
    let delay = *[3, 6, 12, 24, 48, 90].get(attempt)?;
    let minimum = if let Some(Temporary(_, after)) = e.downcast_ref::<Temporary>() {
        after.unwrap_or(0)
    } else if quick_retry(e) {
        0
    } else {
        return None;
    };
    // A long or unparsed Retry-After must not cause another early request.
    (minimum <= 300).then(|| Duration::from_secs(delay.max(minimum)))
}

pub(super) fn validate_change(
    j: &Job,
    saved: Option<&Ranges>,
    remote: Option<(u64, &str)>,
) -> Result<()> {
    let work = j.work();
    let partial = j.bytes > 0
        || work.join("payload.part").try_exists()?
        || work.join("parts.json").try_exists()?
        || (work.join("single").try_exists()? && work.join("single").metadata()?.len() > 0);
    if !partial {
        return Ok(());
    }
    let Some((size, tag)) = remote else {
        bail!(tr!(
            "Nguồn mới không hỗ trợ tải tiếp. Đã giữ liên kết cũ và dữ liệu tải dở.",
            "The new source cannot resume. Original link and downloaded data kept."
        ));
    };
    let saved = saved.context(tr!(
        "Không xác minh được phần đã tải. Dữ liệu cũ được giữ nguyên.",
        "Could not verify downloaded data. Existing data kept."
    ))?;
    ensure!(
        tag.len() > 2
            && tag.starts_with('"')
            && tag.ends_with('"')
            && saved.plan.size == size
            && saved.plan.tag == tag,
        tr!(
            "Nguồn mới khác dung lượng hoặc không khớp ETag mạnh. Đã giữ phần tải dở.",
            "Size or strong ETag mismatch. Partial download kept."
        )
    );
    Ok(())
}

fn compare(mut old: impl Read, mut fresh: impl Read, mut remaining: u64, j: &Job) -> Result<()> {
    let mut a = vec![0; 128 * 1024];
    let mut b = vec![0; a.len()];
    while remaining > 0 {
        j.check()?;
        let n = remaining.min(a.len() as u64) as usize;
        old.read_exact(&mut a[..n]).context(tr!(
            "Không đọc được tệp tạm",
            "Could not read temporary file"
        ))?;
        fresh.read_exact(&mut b[..n])?;
        ensure!(
            a[..n] == b[..n],
            tr!(
                "Dữ liệu từ liên kết mới không khớp. Đã giữ nguyên phần tải dở.",
                "Data mismatch at new link. Partial download kept."
            )
        );
        remaining -= n as u64;
    }
    ensure!(
        fresh.read(&mut [0])? == 0,
        tr!(
            "Nguồn mới trả thừa dữ liệu",
            "New source returned excess data"
        )
    );
    Ok(())
}

pub(super) fn verify_change(client: &Client, j: &Job, old: &Ranges) -> Result<()> {
    let url = parse_url(
        j.replacement
            .as_deref()
            .context(tr!("Thiếu địa chỉ mới", "Missing new URL"))?,
    )?;
    let previous = parse_url(&j.url)?;
    // ETags are scoped to a resource. Verify every saved byte across sites or paths.
    let same_path = previous.origin() == url.origin() && previous.path() == url.path();
    let mut local = File::open(&old.path)?;
    for (i, n) in old.snapshot().into_iter().enumerate() {
        if n == 0 {
            continue;
        }
        j.check()?;
        let start = old.plan.bounds(i).0;
        let count = if same_path { n.min(65536) } else { n };
        let end = start + count;
        let r = client
            .get(url.clone())
            .header(IF_MATCH, &old.plan.tag)
            .header(RANGE, format!("bytes={start}-{}", end - 1))
            .send()
            .map_err(|e| e.without_url())?;
        check_response(&r)?;
        ensure!(
            r.status() == StatusCode::PARTIAL_CONTENT
                && valid_range(r.headers(), start, end, old.plan.size)
                && validator(r.headers()) == old.plan.tag
                && r.content_length().is_none_or(|v| v == count),
            tr!(
                "Không xác minh được phạm vi của nguồn mới",
                "Could not verify range from new source"
            )
        );
        local.seek(SeekFrom::Start(start))?;
        compare(&mut local, j.paced(r), count, j)?;
    }
    Ok(())
}

pub(super) fn commit_link(m: &Shared, j: &mut Job) -> Result<()> {
    let Some(next) = j.replacement.take() else {
        return Ok(());
    };
    j.url = next;
    if let Some(route) = &mut j.route {
        route.base = j.folder.clone();
        route.fixed_folder = true;
    }
    m.lock().unwrap().commit_recovery(j)
}

pub(crate) fn relocate(m: &Shared, j: &mut Job, folder: PathBuf) -> Result<()> {
    j.check()?;
    let original = j.work();
    fs::create_dir_all(&folder)?;
    ensure!(
        !folder.starts_with(&original),
        tr!(
            "Không lưu bên trong thư mục tạm của lượt tải",
            "Cannot save inside the download's temporary folder"
        )
    );
    j.folder = folder;
    j.scratch = None;
    if let Some(route) = &mut j.route {
        route.base = j.folder.clone();
        route.fixed_folder = true;
    }
    let destination = j.work();
    if original == destination {
        return m.lock().unwrap().commit_recovery(j);
    }
    ensure!(
        !destination.try_exists()?,
        tr!(
            "Thư mục tạm đích đã tồn tại. Hãy chọn nơi lưu khác.",
            "The destination temporary folder already exists. Choose another location."
        )
    );
    if !original.try_exists()? {
        ensure!(
            j.bytes == 0,
            tr!(
                "Không tìm thấy phần đã tải trên ổ cũ.",
                "Downloaded data missing from original drive."
            )
        );
        return m.lock().unwrap().commit_recovery(j);
    }
    ensure!(
        !j.folder
            .canonicalize()?
            .starts_with(original.canonicalize()?),
        tr!(
            "Không lưu bên trong thư mục tạm của lượt tải",
            "Cannot save inside the download's temporary folder"
        )
    );
    // A merged PDF can have independent Range checkpoints under this directory.
    // Keep them together until the result is published or the job is removed.
    let saved = if j.media || j.convert == crate::convert::Target::Merge {
        None
    } else {
        Ranges::saved(&original)?
    };
    if saved.is_none() && fs::read_dir(&original)?.next().is_some() {
        // Keep the entire working directory at its original path.
        j.scratch = Some(
            original
                .parent()
                .ok_or_else(|| {
                    anyhow!(tr!("Thư mục tạm không hợp lệ", "Invalid temporary folder"))
                })?
                .to_owned(),
        );
        return m.lock().unwrap().commit_recovery(j);
    }
    if let Some(r) = &saved {
        crate::space::require(&j.folder, r.plan.size, tr!("Ổ mới", "New drive"))?;
    }
    fs::create_dir(&destination).context(tr!(
        "Không tạo được thư mục tạm mới",
        "Could not create temporary folder"
    ))?;
    let result = (|| {
        if let Some(r) = &saved {
            r.copy_to(&destination, j)?;
        }
        m.lock().unwrap().commit_recovery(j)
    })();
    drop(saved);
    if result.is_err() {
        let _ = fs::remove_dir_all(&destination);
    } else {
        // Remove only the two files copied from this job. Leave unknown files alone.
        for name in ["payload.part", "ranges.json"] {
            let _ = fs::remove_file(original.join(name));
        }
        let _ = fs::remove_dir(&original);
    }
    result
}
