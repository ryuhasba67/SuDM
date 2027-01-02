use crate::manager::{Job, Shared, clean_name, on_domain, update};
mod formats;
use anyhow::{Context, Result, bail, ensure};
pub use formats::{Output, formats};
use std::{
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

pub fn bin() -> PathBuf {
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("bin");
    if dir.is_dir() {
        dir
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin")
    }
}
pub fn ready() -> bool {
    ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe", "deno.exe"]
        .iter()
        .all(|s| bin().join(s).is_file())
}
fn video_format(q: u32, prefer_unmarked: bool) -> String {
    let limit = if q == 0 {
        String::new()
    } else {
        format!("[height<={q}]")
    };
    let select = |filter: &str| format!("bv*{limit}{filter}+ba/b{limit}{filter}");
    let standard = select("");
    if prefer_unmarked {
        let playback = select("[format_note!*=?watermarked][format_id!^=download]");
        format!("{playback}/{standard}")
    } else {
        standard
    }
}
fn douyin(url: &reqwest::Url) -> bool {
    on_domain(url, "douyin.com") || on_domain(url, "iesdouyin.com")
}
fn douyin_video(url: &reqwest::Url) -> Option<String> {
    if !douyin(url) {
        return None;
    }
    let numeric = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let id = url
        .query_pairs()
        .find(|(k, v)| matches!(k.as_ref(), "modal_id" | "aweme_id") && numeric(v))
        .map(|(_, v)| v.into_owned())
        .or_else(|| {
            url.path()
                .split_once("/video/")?
                .1
                .split('/')
                .next()
                .filter(|s| numeric(s))
                .map(str::to_owned)
        })?;
    Some(format!("https://www.douyin.com/video/{id}"))
}
fn media_url(mut url: reqwest::Url, ipv4: bool) -> Result<String> {
    if url.host_str() != Some("v.douyin.com") {
        return Ok(douyin_video(&url).unwrap_or_else(|| url.to_string()));
    }
    // Stop at the first video ID, before a redirect to the web player loses it.
    let mut client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(6));
    if ipv4 {
        client = client.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    }
    let client = client.build()?;
    for _ in 0..3 {
        let response = client
            .get(url.clone())
            .send()
            .map_err(|e| e.without_url())?;
        let Some(location) = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .filter(|_| response.status().is_redirection())
        else {
            break;
        };
        url = crate::manager::parse_url(url.join(location)?.as_str())?;
        if let Some(video) = douyin_video(&url) {
            return Ok(video);
        }
        if url.host_str() != Some("v.douyin.com") {
            break;
        }
    }
    bail!(tr!(
        "Không tìm thấy video từ link ngắn Douyin. Hãy mở video và bấm nút SuDM trên trình phát.",
        "Could not find video at the Douyin short link. Open the video and click SuDM in the player."
    ))
}
fn command(
    url: &str,
    ipv4: bool,
    quality: u32,
    prefer_unmarked: bool,
    output: Output,
) -> Result<(Command, String)> {
    let bin = bin();
    ensure!(
        bin.join("yt-dlp.exe").is_file(),
        tr!(
            "Thiếu bin/yt-dlp.exe. Xem hướng dẫn cài công cụ media.",
            "Missing bin/yt-dlp.exe. See the media tools guide."
        )
    );
    let mut cmd = Command::new(bin.join("yt-dlp.exe"));
    if ipv4 {
        cmd.arg("--force-ipv4");
    }
    #[cfg(test)]
    if url.starts_with("file:") {
        // yt-dlp's native HLS downloader rejects local file fragments.
        cmd.args(["--enable-file-urls", "--downloader", "m3u8:ffmpeg"]);
    }
    let url = reqwest::Url::parse(url)?;
    let prefer_unmarked = prefer_unmarked && (on_domain(&url, "tiktok.com") || douyin(&url));
    cmd.creation_flags(0x08000000).args([
        "--ignore-config",
        "--no-playlist",
        "--no-warnings",
        "--no-color",
        "--encoding",
        "utf-8",
        "-f",
        &output.selector(quality, prefer_unmarked),
    ]);
    if bin.join("ffmpeg.exe").exists() {
        cmd.arg("--ffmpeg-location").arg(&bin);
    }
    if bin.join("deno.exe").exists() {
        cmd.arg("--js-runtimes")
            .arg(format!("deno:{}", bin.join("deno.exe").display()));
    }
    Ok((cmd, media_url(url, ipv4)?))
}
pub fn inspect(
    url: &str,
    ipv4: bool,
    quality: u32,
    prefer_unmarked: bool,
    output: Output,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<crate::preview::Info> {
    let (cmd, url) = command(url, ipv4, quality, prefer_unmarked, output)?;
    let line = probe(
        cmd,
        &url,
        "%(.{title,ext,filesize,filesize_approx,height})j",
        cancel,
    )?;
    let mut info = video_info(&line)?;
    if let Some(ext) = output.audio_extension() {
        let mut name = PathBuf::from(&info.name);
        name.set_extension(ext);
        info.name = name.to_string_lossy().into_owned();
        info.height = None;
        info.size = None;
    }
    Ok(info)
}
fn probe(
    mut cmd: Command,
    url: &str,
    template: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<String> {
    let mut child = cmd
        .args([
            "--simulate",
            "--no-cache-dir",
            "--socket-timeout",
            "6",
            "--retries",
            "0",
            "--playlist-end",
            "1",
            "--print",
            template,
            "--",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || BufReader::new(stdout).lines().next());
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                tr!("Không có thông tin video", "No video information")
            );
            break;
        }
        if start.elapsed() > Duration::from_secs(18)
            || cancel.load(std::sync::atomic::Ordering::Relaxed)
        {
            let _ = child.kill();
            let _ = child.wait();
            bail!(tr!("Đã dừng dò video", "Video lookup stopped"));
        }
        thread::sleep(Duration::from_millis(100));
    }
    let line = reader
        .join()
        .ok()
        .flatten()
        .context(tr!("Thiếu thông tin video", "Missing video information"))??;
    Ok(line)
}
fn video_info(line: &str) -> Result<crate::preview::Info> {
    let info: serde_json::Value = serde_json::from_str(line)?;
    let exact = info["filesize"].as_u64().filter(|n| *n > 0);
    let size = exact.or_else(|| info["filesize_approx"].as_u64().filter(|n| *n > 0));
    let title = info["title"]
        .as_str()
        .context(tr!("Không có tiêu đề", "Untitled"))?;
    let ext = info["ext"].as_str().unwrap_or("mp4");
    Ok(crate::preview::Info {
        name: clean_name(&format!("{title}.{ext}")),
        resumable: None,
        media: true,
        size,
        estimate: exact.is_none(),
        height: info["height"].as_u64(),
    })
}
#[test]
fn douyin_video_links() {
    for link in [
        "https://www.iesdouyin.com/share/video/123/?region=VN",
        "https://www.douyin.com/video/123",
        "https://www.douyin.com/user/demo?modal_id=123",
        "https://www.douyin.com/?aweme_id=123",
    ] {
        assert_eq!(
            douyin_video(&reqwest::Url::parse(link).unwrap()).as_deref(),
            Some("https://www.douyin.com/video/123")
        );
    }
    for link in [
        "https://www.douyin.com/",
        "https://notdouyin.com/video/123",
        "https://www.douyin.com/?modal_id=x",
    ] {
        assert_eq!(douyin_video(&reqwest::Url::parse(link).unwrap()), None);
    }
}
#[test]
fn playback_preference_keeps_quality_limit_and_fallback() {
    let standard = video_format(720, false);
    assert_eq!(standard, "bv*[height<=720]+ba/b[height<=720]");
    let preferred = video_format(720, true);
    assert!(preferred.ends_with(&standard));
    assert_eq!(
        preferred
            .matches("[height<=720][format_note!*=?watermarked]")
            .count(),
        2
    );
}
#[test]
fn video_metadata_marks_estimates() {
    let meta =
        video_info(r#"{"title":"Đà Nẵng","ext":"mkv","height":1080,"filesize_approx":55000}"#)
            .unwrap();
    assert!(meta.estimate && meta.media);
    assert_eq!(meta.size, Some(55000));
    assert_eq!(meta.height, Some(1080));
    assert_eq!(meta.name, "Đà Nẵng.mkv");
    let meta =
        video_info(r#"{"title":"Phim","ext":"webm","filesize":42,"filesize_approx":39}"#).unwrap();
    assert!(!meta.estimate);
    assert_eq!(meta.size, Some(42));
    assert_eq!(video_info(r#"{"title":"Live"}"#).unwrap().size, None);
}
pub fn download(m: &Shared, j: &Job, lanes: usize) -> Result<(PathBuf, String)> {
    let (mut cmd, url) = command(&j.url, j.ipv4, j.quality, j.prefer_unmarked, j.output)?;
    j.check()?;
    let budget = j.reserve_stream(m);
    let lanes = if budget.rate > 0 {
        cmd.arg("--limit-rate").arg(budget.rate.to_string());
        1
    } else {
        lanes
    };
    cmd.current_dir(j.work())
        .arg("--no-simulate")
        .args(["--newline", "--progress", "--windows-filenames"])
        .args(["--trim-filenames", "120", "--abort-on-unavailable-fragments"])
        .args(["--socket-timeout", "15", "--retries", "3", "--fragment-retries", "3"])
        .arg("-N")
        .arg(lanes.to_string())
        .args(["-o", "media.%(ext)s"])
        .arg("--progress-template")
        .arg("download:PROGRESS|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.fragment_index)s|%(progress.fragment_count)s")
        .args(["--print", "before_dl:TITLE|%(ext)s|%(title)j", "--print", "after_move:FILE|%(filepath)j"]);
    let mut child = cmd
        .arg("--")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context(tr!("Không chạy được yt-dlp", "Could not run yt-dlp"))?;
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let errors = thread::spawn(move || {
        BufReader::new(err)
            .lines()
            .map_while(Result::ok)
            .filter(|s| !s.is_empty())
            .last()
            .unwrap_or_default()
    });
    let manager = m.clone();
    let job = j.clone();
    let reader = thread::spawn(move || {
        let mut title = String::from("Video");
        let mut file = None;
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(s) = line.strip_prefix("TITLE|")
                && let Some((ext, s)) = s.split_once('|')
                && let Ok(name) = serde_json::from_str::<String>(s)
            {
                title = clean_name(&name);
                update(&manager, &job, |x| {
                    x.set_name(format!(
                        "{title}.{}",
                        clean_name(job.output.audio_extension().unwrap_or(ext))
                    ))
                });
            }
            if let Some(s) = line.strip_prefix("FILE|") {
                file = serde_json::from_str::<PathBuf>(s).ok()
            }
            if let Some(s) = line.strip_prefix("PROGRESS|") {
                let mut values = s
                    .split('|')
                    .map(|v| v.parse::<f64>().unwrap_or_default() as u64);
                let bytes = values.next().unwrap_or(0);
                let actual = values.next().unwrap_or_default();
                let estimate = values.next().unwrap_or_default();
                let total = if actual > 0 { actual } else { estimate };
                let fragment = values.next().unwrap_or_default();
                let count = values.next().unwrap_or_default();
                update(&manager, &job, |x| {
                    x.bytes = bytes;
                    x.total = total;
                    x.fragments = (count > 0).then_some((fragment, count));
                });
            }
        }
        (title, file)
    });
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if j.check().is_err() {
            let _ = Command::new("taskkill.exe")
                .creation_flags(0x08000000)
                .args(["/T", "/F", "/PID", &child.id().to_string()])
                .output();
            let _ = child.kill();
            break child.wait()?;
        }
        thread::sleep(Duration::from_millis(150));
    };
    let (title, file) = reader.join().unwrap_or_default();
    let err = errors.join().unwrap_or_default();
    if !status.success() {
        if url.starts_with("https://www.douyin.com/video/") && err.to_lowercase().contains("cookie")
        {
            bail!(tr!(
                "Douyin yêu cầu phiên trình duyệt. Hãy phát video và bấm nút SuDM trên video để tải từ nguồn phát.",
                "Douyin requires a browser session. Play the video and click SuDM in the player."
            ));
        }
        let detail = err
            .split_whitespace()
            .filter(|s| !s.contains("://"))
            .collect::<Vec<_>>()
            .join(" ");
        bail!(tr_format!(
            "Không tải được video. {}",
            "Could not download video. {}",
            detail.chars().take(260).collect::<String>()
        ))
    }
    let file = file.context(tr!("Không tìm thấy video đầu ra", "Video output missing"))?;
    let file = j.work().join(file).canonicalize()?;
    ensure!(
        file.parent() == Some(j.work().canonicalize()?.as_path()) && file.is_file(),
        tr!("Vị trí đầu ra không hợp lệ", "Invalid output location")
    );
    let file = if j.output.audio_extension().is_some() {
        if j.output == Output::Mp3 || j.convert != crate::convert::Target::Keep {
            update(m, j, |job| {
                job.converting = Some(0.);
                job.reset_speed();
            });
        }
        formats::extract_audio(j, &file)?
    } else {
        file
    };
    let ext = file.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
    let name = format!("{}.{ext}", title.chars().take(110).collect::<String>());
    Ok((file, name))
}
