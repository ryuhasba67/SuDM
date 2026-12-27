use crate::manager::{Job, Shared, clean_name, filename, parse_url, update};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    header::*,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::PathBuf,
    thread,
    time::Duration,
};

fn header<'a>(headers: &'a HeaderMap, key: HeaderName) -> &'a str {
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
        "image/gif" => "gif",
        "image/avif" => "avif",
        "audio/mpeg" => "mp3",
        "audio/mp4" => "m4a",
        "audio/ogg" => "ogg",
        "audio/wav" => "wav",
        "audio/flac" => "flac",
        "audio/aac" => "aac",
        "application/pdf" => "pdf",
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
    if tag.starts_with('"') {
        tag
    } else {
        header(h, LAST_MODIFIED)
    }
    .to_string()
}
fn valid_range(h: &HeaderMap, first: u64, end: u64, total: u64) -> bool {
    end > first
        && end <= total
        && header(h, CONTENT_RANGE) == format!("bytes {first}-{}/{total}", end - 1)
}
#[derive(Debug)]
pub struct MediaPage;
impl std::fmt::Display for MediaPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Nguồn là trang web hoặc danh sách phát. Hãy chọn Tự động hoặc Video trên web.")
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
    if media_type(r.headers()) {
        return Err(MediaPage.into());
    }
    let size = match r.status() {
        StatusCode::PARTIAL_CONTENT => header(r.headers(), CONTENT_RANGE)
            .strip_prefix("bytes 0-1/")
            .and_then(|n| n.parse().ok()),
        StatusCode::OK => r.content_length(),
        _ => None,
    };
    Ok(crate::preview::Info {
        name: response_name(&r, input.suggested(&url)),
        size,
        ..Default::default()
    })
}
fn check_response(r: &Response) -> Result<()> {
    ensure!(
        r.status().is_success(),
        "Máy chủ trả về HTTP {}",
        r.status()
    );
    ensure!(
        matches!(header(r.headers(), CONTENT_ENCODING), "" | "identity"),
        "Máy chủ trả dữ liệu nén không hỗ trợ"
    );
    ensure!(!media_type(r.headers()), MediaPage);
    Ok(())
}
#[derive(Serialize, Deserialize, PartialEq)]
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
fn copy_body(
    mut body: impl Read,
    mut out: File,
    limit: Option<u64>,
    m: &Shared,
    j: &Job,
    index: usize,
) -> Result<u64> {
    let mut buf = vec![0; 128 * 1024];
    let mut written = 0;
    loop {
        j.check()?;
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        written += n as u64;
        ensure!(
            limit.is_none_or(|len| written <= len),
            "Dữ liệu vượt phạm vi"
        );
        out.write_all(&buf[..n])?;
        update(m, j, |x| {
            x.bytes += n as u64;
            x.parts[index].bytes += n as u64;
        });
    }
    ensure!(
        limit.is_none_or(|len| written == len),
        "Kết nối đóng trước khi nhận đủ dữ liệu"
    );
    out.sync_data()?;
    Ok(written)
}
fn piece(c: &Client, p: &Plan, i: usize, m: &Shared, j: &Job) -> Result<()> {
    let (start, end) = p.bounds(i);
    let path = j.work().join(i.to_string());
    for retry in 0..=3 {
        j.check()?;
        let offset = start + path.metadata().map(|x| x.len()).unwrap_or_default();
        if offset == end {
            return Ok(());
        }
        ensure!(offset < end, "Phần tải vượt kích thước");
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
                    && valid_range(r.headers(), offset, end, p.size),
                "Máy chủ đã thay đổi tệp hoặc phạm vi tải"
            );
            ensure!(
                p.tag.is_empty() || validator(r.headers()) == p.tag,
                "Tệp đã thay đổi"
            );
            let out = OpenOptions::new().create(true).append(true).open(&path)?;
            copy_body(r, out, Some(end - offset), m, j, i)?;
            Ok(())
        })();
        if result.is_ok() || retry == 3 {
            return result;
        }
        j.check()?;
        thread::sleep(Duration::from_millis(300 << retry));
    }
    unreachable!()
}
fn combine(j: &Job, p: &Plan) -> Result<PathBuf> {
    let path = j.work().join("0");
    let mut out = OpenOptions::new().append(true).open(&path)?;
    for i in 1..p.count {
        let mut file = File::open(j.work().join(i.to_string()))?;
        loop {
            j.check()?;
            if io::copy(&mut (&mut file).take(1024 * 1024), &mut out)? == 0 {
                break;
            }
        }
    }
    out.sync_all()?;
    ensure!(
        out.metadata()?.len() == p.size,
        "Kích thước sau ghép không đúng"
    );
    Ok(path)
}
pub fn download(m: &Shared, j: &Job, lanes: usize) -> Result<(PathBuf, String)> {
    let mut builder = Client::builder();
    if j.ipv4 {
        builder = builder.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    }
    let client = builder
        .user_agent("SuDM/0.1 (Windows x64)")
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(30))
        .build()?;
    let url = parse_url(&j.url)?;
    let mut probe = client
        .get(url.clone())
        .header(RANGE, "bytes=0-1")
        .send()
        .map_err(|e| e.without_url())?;
    let size = header(probe.headers(), CONTENT_RANGE)
        .strip_prefix("bytes 0-1/")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|s| *s > 0);
    if probe.status() != StatusCode::PARTIAL_CONTENT || size.is_none() {
        if probe.status() != StatusCode::OK {
            probe = client.get(url).send().map_err(|e| e.without_url())?;
        }
        check_response(&probe)?;
        ensure!(
            probe.status() == StatusCode::OK,
            "Máy chủ không trả về tệp đầy đủ"
        );
        let n = name(&probe, j);
        let size = probe.content_length();
        update(m, j, |x| {
            x.lanes = 1;
            x.parts = vec![crate::manager::Part {
                size: size.unwrap_or_default(),
                ..Default::default()
            }];
            x.total = size.unwrap_or(0);
            x.set_name(n.clone());
            x.bytes = 0;
        });
        let path = j.work().join("single");
        copy_body(probe, File::create(&path)?, size, m, j, 0)?;
        return Ok((path, n));
    }
    check_response(&probe)?;
    let n = name(&probe, j);
    let size = size.unwrap();
    let tag = validator(probe.headers());
    drop(probe);
    let manifest = j.work().join("parts.json");
    let old = fs::read(&manifest)
        .ok()
        .and_then(|b| serde_json::from_slice::<Plan>(&b).ok());
    let mut plan = Plan {
        size,
        tag,
        count: lanes.min(size.div_ceil(512 * 1024) as usize),
    };
    let reuse = old.as_ref().is_some_and(|p| {
        !plan.tag.is_empty() && p.tag == plan.tag && p.size == size && (1..=16).contains(&p.count)
    });
    if reuse {
        plan.count = old.unwrap().count
    } else {
        for i in 0..16 {
            let path = j.work().join(i.to_string());
            if path.exists() {
                fs::remove_file(path)?
            }
        }
        fs::write(&manifest, serde_json::to_vec(&plan)?)?;
    }
    let mut bytes = 0;
    let mut parts = Vec::new();
    for i in 0..plan.count {
        let (start, end) = plan.bounds(i);
        let mut part = crate::manager::Part {
            start,
            size: end - start,
            bytes: 0,
        };
        let path = j.work().join(i.to_string());
        if path.exists() {
            let actual = path.metadata()?.len();
            let len = actual.min(end - start);
            if actual != len {
                OpenOptions::new().write(true).open(path)?.set_len(len)?;
            }
            bytes += len;
            part.bytes = len;
        }
        parts.push(part);
    }
    update(m, j, |x| {
        x.set_name(n.clone());
        x.lanes = plan.count;
        x.parts = parts;
        x.total = size;
        x.bytes = bytes;
        x.speed = 0
    });
    thread::scope(|s| -> Result<()> {
        let tasks: Vec<_> = (0..plan.count)
            .map(|i| {
                s.spawn({
                    let c = &client;
                    let p = &plan;
                    move || piece(c, p, i, m, j)
                })
            })
            .collect();
        for t in tasks {
            match t.join() {
                Ok(res) => res.context("Không thể tải một phần tệp")?,
                Err(_) => bail!("Luồng tải bị dừng"),
            }
        }
        Ok(())
    })?;
    Ok((combine(j, &plan)?, n))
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
    fn boundaries() {
        for size in [1, 13, 999_999, 100000001, u64::MAX] {
            for count in 1..=16.min(size as usize) {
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
        h.insert(CONTENT_RANGE, HeaderValue::from_static("bytes 20-29/80"));
        assert!(valid_range(&h, 20, 30, 80));
        assert!(!valid_range(&h, 19, 30, 80));
        assert!(!valid_range(&h, 20, 30, 81));
    }
}
#[cfg(test)]
pub fn test_combine(j: &Job) -> Result<()> {
    let p = Plan {
        size: 11,
        tag: String::new(),
        count: 3,
    };
    for (i, data) in ["abc", "def", "ghijk"].iter().enumerate() {
        fs::write(j.work().join(i.to_string()), data)?
    }
    combine(j, &p)?;
    Ok(())
}
