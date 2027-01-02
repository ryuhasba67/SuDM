#[cfg(test)]
mod bench;
mod ranges;
mod recovery;
pub(crate) use recovery::quick_retry;
pub(crate) use recovery::{relocate, retry_delay};
mod transfer;
use crate::manager::{Job, Shared, clean_name, filename, parse_url, update};
use anyhow::{Context, Result, ensure};
use ranges::Ranges;
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    header::*,
};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Read, path::PathBuf, thread, time::Duration};
use transfer::{MAX_PARTS, part_count};

fn header(headers: &HeaderMap, key: HeaderName) -> &str {
    headers
        .get(key)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}
fn name(r: &Response, j: &Job) -> String {
    response_name(r, j.suggested_name.clone())
}
fn response_name(r: &Response, suggested: Option<String>) -> String {
    let disposition = r
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|value| std::str::from_utf8(value.as_bytes()).ok())
        .unwrap_or_default();
    let n = disposition_name(disposition)
        .or(suggested)
        .unwrap_or_else(|| filename(r.url()));
    with_extension(n, header(r.headers(), CONTENT_TYPE))
}
fn disposition_name(disposition: &str) -> Option<String> {
    let mut n = None;
    let mut quoted = false;
    let mut escaped = false;
    for field in disposition
        .split(|ch| {
            if escaped {
                escaped = false;
            } else if quoted && ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = !quoted;
            } else if ch == ';' && !quoted {
                return true;
            }
            false
        })
        .skip(1)
    {
        if let Some((key, value)) = field.trim().split_once('=') {
            let key = key.trim();
            let value = value.trim().trim_matches('"');
            if key.eq_ignore_ascii_case("filename*")
                && let Some((charset, rest)) = value.split_once('\'')
                && charset.eq_ignore_ascii_case("utf-8")
                && let Some((_, encoded)) = rest.split_once('\'')
                && !encoded.is_empty()
                && let Ok(name) = percent_encoding::percent_decode_str(encoded).decode_utf8()
            {
                return Some(clean_name(
                    name.rsplit(['/', '\\']).next().unwrap_or_default(),
                ));
            }
            if key.eq_ignore_ascii_case("filename") && !value.is_empty() {
                n = Some(clean_name(
                    value.rsplit(['/', '\\']).next().unwrap_or_default(),
                ))
            }
        }
    }
    n
}
pub fn with_extension(n: String, mime: &str) -> String {
    let suffix = std::path::Path::new(&n)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(
        suffix.as_str(),
        "" | "php" | "aspx" | "ashx" | "bin" | "download"
    ) {
        return n;
    }
    let ext = match mime
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "video/x-matroska" | "video/matroska" => "mkv",
        "video/x-msvideo" => "avi",
        "video/mpeg" => "mpeg",
        "video/x-ms-wmv" => "wmv",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/heic" | "image/heif" => "heic",
        "image/bmp" | "image/x-ms-bmp" => "bmp",
        "image/x-icon" | "image/vnd.microsoft.icon" => "ico",
        "image/gif" => "gif",
        "image/avif" => "avif",
        "audio/mpeg" => "mp3",
        "audio/mp4" => "m4a",
        "audio/ogg" => "ogg",
        "audio/wav" => "wav",
        "audio/flac" => "flac",
        "audio/aac" => "aac",
        "application/pdf" => "pdf",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => "pptx",
        "application/zip" => "zip",
        "application/x-7z-compressed" => "7z",
        "application/vnd.rar" | "application/x-rar-compressed" => "rar",
        _ => return n,
    };
    let base = if suffix.is_empty() {
        &n
    } else {
        &n[..n.len() - suffix.len() - 1]
    };
    format!("{base}.{ext}")
}
fn validator(h: &HeaderMap) -> String {
    let tag = header(h, ETAG);
    if let Some(value) = tag.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        && value
            .bytes()
            .all(|b| b == b'!' || (b'#'..=b'~').contains(&b))
        && h.get_all(ETAG).iter().count() == 1
    {
        return tag.to_owned();
    }
    let date = header(h, LAST_MODIFIED);
    if httpdate::parse_http_date(date).is_ok() && h.get_all(LAST_MODIFIED).iter().count() == 1 {
        return date.to_owned();
    }
    String::new()
}
fn valid_range(h: &HeaderMap, first: u64, end: u64, total: u64) -> bool {
    end > first
        && end <= total
        && h.get_all(CONTENT_RANGE).iter().count() == 1
        && header(h, CONTENT_RANGE) == format!("bytes {first}-{}/{total}", end - 1)
}
fn probe_size(h: &HeaderMap) -> Option<u64> {
    let (_, total) = header(h, CONTENT_RANGE).split_once('/')?;
    let size = total.parse::<u64>().ok()?;
    valid_range(h, 0, size.min(2), size).then_some(size)
}
#[derive(Debug)]
pub struct MediaPage;
impl std::fmt::Display for MediaPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(tr!("Máy chủ trả về trang web hoặc danh sách phát. Nếu cần đăng nhập, bật “Tải tệp cần đăng nhập” trong tiện ích rồi bấm tải lại trên trang.", "The server returned a web page or playlist. If sign-in is required, enable authenticated downloads in the extension and try again on the page."))
    }
}
impl std::error::Error for MediaPage {}

fn media_type(h: &HeaderMap) -> bool {
    let mime = header(h, CONTENT_TYPE).to_ascii_lowercase();
    mime.starts_with("text/html") || mime.contains("mpegurl") || mime.contains("dash+xml")
}
pub fn inspect(input: &crate::manager::Input, ipv4: bool) -> Result<crate::preview::Info> {
    let url = parse_url(&input.url)?;
    let mut builder = Client::builder()
        .user_agent("SuDM/0.2 (Windows x64)")
        .timeout(Duration::from_secs(7));
    if ipv4 {
        builder = builder.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    }
    let client = builder.build()?;
    let r = client
        .get(url.clone())
        .header(RANGE, "bytes=0-1")
        .send()?
        .error_for_status()?;
    check_response(&r)?;
    let size = match r.status() {
        StatusCode::PARTIAL_CONTENT => probe_size(r.headers()),
        StatusCode::OK => r.content_length(),
        _ => None,
    };
    Ok(crate::preview::Info {
        name: response_name(&r, input.suggested(&url)),
        resumable: Some(
            r.status() == StatusCode::PARTIAL_CONTENT
                && !validator(r.headers()).is_empty()
                && size.is_some(),
        ),
        size,
        ..Default::default()
    })
}
fn check_response(r: &Response) -> Result<()> {
    recovery::status(r.status(), r.headers())?;
    ensure!(
        matches!(header(r.headers(), CONTENT_ENCODING), "" | "identity"),
        tr!(
            "Máy chủ trả dữ liệu nén không hỗ trợ",
            "Unsupported response compression"
        )
    );
    ensure!(!media_type(r.headers()), MediaPage);
    Ok(())
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Plan {
    size: u64,
    tag: String,
    count: usize,
}
impl Plan {
    fn bounds(&self, i: usize) -> (u64, u64) {
        let width = self.size / self.count as u64;
        (
            width * i as u64,
            if i + 1 == self.count {
                self.size
            } else {
                width * (i as u64 + 1)
            },
        )
    }
}
pub(crate) fn copy_body(
    body: impl Read,
    mut out: File,
    limit: Option<u64>,
    m: &Shared,
    j: &Job,
    index: usize,
) -> Result<()> {
    transfer::copy(
        j.paced(body),
        &mut out,
        limit,
        || j.check(),
        |n| {
            update(m, j, |x| {
                x.bytes += n;
                x.parts[index].bytes += n;
            });
        },
    )?;
    out.sync_data()?;
    Ok(())
}
fn piece(c: &Client, ranges: &Ranges, i: usize, j: &Job) -> Result<()> {
    let p = &ranges.plan;
    let (start, end) = p.bounds(i);
    for retry in 0..=2 {
        j.check()?;
        let offset = start + ranges.len(i);
        ensure!(
            offset < end,
            tr!(
                "Phần tải vượt kích thước",
                "Download part exceeds expected size"
            )
        );
        let mut req = c
            .get(&j.url)
            .header(RANGE, format!("bytes={offset}-{}", end - 1));
        if !p.tag.is_empty() {
            let condition = if p.tag.starts_with('"') {
                IF_MATCH
            } else {
                IF_UNMODIFIED_SINCE
            };
            req = req.header(condition, &p.tag)
        }
        let result = (|| -> Result<()> {
            let r = req.send().map_err(|e| e.without_url())?;
            check_response(&r)?;
            ensure!(
                r.status() == StatusCode::PARTIAL_CONTENT
                    && valid_range(r.headers(), offset, end, p.size)
                    && r.content_length().is_none_or(|len| len == end - offset),
                tr!(
                    "Máy chủ đã thay đổi tệp hoặc phạm vi tải",
                    "Server changed file or byte range"
                )
            );
            ensure!(
                p.tag.is_empty() || validator(r.headers()) == p.tag,
                tr!("Tệp đã thay đổi", "File changed")
            );
            transfer::copy(
                j.paced(r),
                ranges.writer(i)?,
                Some(end - offset),
                || j.check(),
                |n| ranges.advance(i, n),
            )
        })();
        if !result.as_ref().is_err_and(recovery::quick_retry)
            || retry == 2
            || (p.tag.is_empty() && ranges.len(i) > 0)
        {
            return result;
        }
        j.check()?;
        for _ in 0..(3 << retry) {
            thread::sleep(Duration::from_millis(100));
            j.check()?;
        }
    }
    unreachable!()
}

fn download_ranges(
    m: &Shared,
    j: &Job,
    lanes: usize,
    name: &str,
    ranges: Ranges,
    fetch: impl Fn(&Ranges, usize) -> Result<()> + Sync,
) -> Result<PathBuf> {
    let plan = &ranges.plan;
    let mut pending = Vec::new();
    let mut parts = Vec::with_capacity(plan.count);
    let mut initial = 0;
    for i in 0..plan.count {
        let (start, end) = plan.bounds(i);
        let bytes = ranges.len(i);
        if bytes < end - start {
            pending.push(i);
        }
        initial += bytes;
        parts.push(crate::manager::Part {
            start,
            size: end - start,
            bytes,
        });
    }
    let workers = lanes.clamp(1, 16).min(pending.len());
    update(m, j, |x| {
        x.set_name(name.to_owned());
        x.lanes = workers;
        x.parts = parts;
        x.total = plan.size;
        x.resumable = Some(!plan.tag.is_empty());
        x.bytes = initial;
        x.reset_speed();
    });
    let report = |lengths: &[u64], active: usize| {
        let bytes = lengths.iter().sum();
        update(m, j, |x| {
            if active > 0 {
                x.lanes = active;
            }
            x.bytes = bytes;
            for (part, &length) in x.parts.iter_mut().zip(lengths) {
                part.bytes = length;
            }
        });
    };
    let result = ranges.run(
        workers,
        pending,
        |i| fetch(&ranges, i),
        |active, lengths| {
            j.check()?;
            report(lengths, active);
            Ok(())
        },
    );
    let final_counts = ranges.snapshot();
    report(&final_counts, workers);
    if let Err(error) = result {
        ranges.checkpoint(&final_counts)?;
        return Err(error).context(tr!(
            "Không thể tải một phần tệp",
            "Could not download part of the file"
        ));
    }
    ranges.finish()
}
pub fn download(m: &Shared, j: &Job, lanes: usize) -> Result<(PathBuf, String)> {
    if let Some(session) = &j.browser
        && j.replacement.is_none()
        && j.url == session.url
    {
        return crate::browser::download(m, j, session);
    }
    let mut builder = Client::builder();
    if j.ipv4 {
        builder = builder.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    }
    let client = builder
        .user_agent("SuDM/0.2 (Windows x64)")
        .connect_timeout(Duration::from_secs(12))
        // The blocking client also applies this timeout to each stalled body read.
        .timeout(Duration::from_secs(30))
        .build()?;
    let url = parse_url(j.replacement.as_deref().unwrap_or(&j.url))?;
    let mut probe = client
        .get(url.clone())
        .header(RANGE, "bytes=0-1")
        .send()
        .map_err(|e| e.without_url())?;
    let size = probe_size(probe.headers());
    if probe.status() != StatusCode::PARTIAL_CONTENT {
        if matches!(
            probe.status(),
            StatusCode::RANGE_NOT_SATISFIABLE | StatusCode::BAD_REQUEST
        ) {
            probe = client.get(url).send().map_err(|e| e.without_url())?;
        }
        check_response(&probe)?;
        ensure!(
            probe.status() == StatusCode::OK,
            tr!(
                "Máy chủ không trả về tệp đầy đủ",
                "Server did not return a complete file"
            )
        );
        let n = name(&probe, j);
        let size = probe.content_length();
        let mut job = j.clone();
        if job.replacement.is_some() {
            recovery::validate_change(&job, None, None)?;
        }
        let checkpoint = if j.retries > 0 && j.convert == crate::convert::Target::Merge {
            Ranges::saved(&j.work())?
        } else {
            None
        };
        ensure!(
            !must_resume(j, checkpoint.as_ref()),
            tr!(
                "Máy chủ không còn hỗ trợ tải tiếp. Đã dừng thử lại và giữ phần tải dở.",
                "Server no longer supports resume. Retries stopped and partial download kept."
            )
        );
        if let Some(size) = size {
            crate::space::check(j, &n, size, 0)?;
        }
        recovery::commit_link(m, &mut job)?;
        update(m, j, |x| {
            x.resumable = Some(false);
            x.lanes = 1;
            x.parts = vec![crate::manager::Part {
                size: size.unwrap_or_default(),
                ..Default::default()
            }];
            x.total = size.unwrap_or(0);
            x.set_name(n.clone());
            x.bytes = 0;
            x.reset_speed();
        });
        let path = j.work().join("single");
        copy_body(probe, File::create(&path)?, size, m, j, 0)?;
        return Ok((path, n));
    }
    check_response(&probe)?;
    let n = name(&probe, j);
    let size = size.context(tr!(
        "Máy chủ trả phạm vi kiểm tra không hợp lệ",
        "Server returned an invalid probe range"
    ))?;
    ensure!(
        probe.content_length().is_none_or(|len| len == size.min(2)),
        tr!(
            "Phản hồi kiểm tra phạm vi không hợp lệ",
            "Invalid range probe response"
        )
    );
    let tag = validator(probe.headers());
    drop(probe);
    let mut job = j.clone();
    let saved = Ranges::saved(&j.work())?;
    if j.replacement.is_some() {
        recovery::validate_change(j, saved.as_ref(), Some((size, &tag)))?;
        if let Some(old) = &saved {
            recovery::verify_change(&client, j, old)?;
        }
    }
    let resume = must_resume(j, saved.as_ref());
    let saved = saved.filter(|s| s.plan.tag == tag && s.plan.size == size);
    ensure!(
        !resume || saved.is_some(),
        tr!(
            "Dữ liệu nguồn thay đổi. Đã dừng thử lại và giữ phần tải dở.",
            "Source changed. Retries stopped and partial download kept."
        )
    );
    let existing = saved.as_ref().map_or(0, |r| r.snapshot().iter().sum());
    crate::space::check(j, &n, size, existing)?;
    recovery::commit_link(m, &mut job)?;
    let ranges = match saved {
        Some(r) => r,
        None => Ranges::open(&j.work(), size, tag, lanes, || j.check())?,
    };
    let file = download_ranges(m, &job, lanes, &n, ranges, |ranges, i| {
        piece(&client, ranges, i, &job)
    })?;
    Ok((file, n))
}

fn must_resume(j: &Job, checkpoint: Option<&Ranges>) -> bool {
    if j.retries == 0 {
        return false;
    }
    if j.convert == crate::convert::Target::Merge {
        // The job counters describe the last page displayed, not necessarily
        // the page being retried. Each page has its own validated checkpoint.
        return checkpoint.is_some_and(|r| r.snapshot().iter().any(|&n| n > 0));
    }
    j.resumable == Some(true) && j.bytes > 0
}

#[cfg(test)]
pub fn test_resume(j: &Job, size: u64, tag: &str) -> Result<PathBuf> {
    Ranges::open(&j.work(), size, tag.into(), 8, || j.check())?.finish()
}
#[cfg(test)]
mod tests {
    #[test]
    fn download_names() {
        let header = "attachment; filename=Video.mkv; filename*=UTF-8'vi'Phim%20th%E1%BB%AD.mkv";
        assert_eq!(
            super::disposition_name(header).as_deref(),
            Some("Phim thử.mkv")
        );
        assert_eq!(
            super::disposition_name("attachment; filename=\"A; B.mkv\"").as_deref(),
            Some("A; B.mkv")
        );
    }
    use super::*;
    #[test]
    fn malformed_validators_do_not_enable_resume() {
        let mut h = HeaderMap::new();
        for tag in ["\"unfinished", "\"a\", \"b\"", "W/\"weak\"", "\"a b\""] {
            h.insert(ETAG, HeaderValue::from_static(tag));
            assert!(validator(&h).is_empty(), "{tag}");
        }
        h.insert(LAST_MODIFIED, HeaderValue::from_static("unknown"));
        assert!(validator(&h).is_empty());
        let date = "Sun, 06 Nov 1994 08:49:37 GMT";
        h.insert(LAST_MODIFIED, HeaderValue::from_static(date));
        assert_eq!(validator(&h), date);
        h.insert(ETAG, HeaderValue::from_static("\"v1\""));
        assert_eq!(validator(&h), "\"v1\"");
    }

    #[test]
    fn boundaries() {
        for size in [1, 13, 999_999, 100000001, u64::MAX] {
            for count in 1..=MAX_PARTS.min(size as usize) {
                let p = Plan {
                    size,
                    tag: String::new(),
                    count,
                };
                let mut next = 0;
                for i in 0..count {
                    let (a, b) = p.bounds(i);
                    assert_eq!(a, next);
                    assert!(b > a);
                    next = b
                }
                assert_eq!(next, size)
            }
        }
    }
    #[test]
    fn invalid_ranges() {
        let mut h = HeaderMap::new();
        for (range, expected) in [
            ("bytes 0-0/1", Some(1)),
            ("bytes 0-1/1", None),
            ("bytes 1-2/5", None),
            ("bytes 0-1/343", Some(343)),
        ] {
            h.insert(CONTENT_RANGE, HeaderValue::from_static(range));
            assert_eq!(probe_size(&h), expected);
        }
        h.insert(CONTENT_RANGE, HeaderValue::from_static("bytes 20-29/80"));
        assert!(valid_range(&h, 20, 30, 80));
        assert!(!valid_range(&h, 19, 30, 80));
        assert!(!valid_range(&h, 20, 30, 81));
        h.append(CONTENT_RANGE, HeaderValue::from_static("bytes 10-19/80"));
        assert!(!valid_range(&h, 20, 30, 80));
    }
}
