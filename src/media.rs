use crate::manager::{Job, Shared, clean_name, update};
use anyhow::{Context, Result, bail, ensure};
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
fn video_format(q: u32) -> String {
    if q == 0 {
        "bv*+ba/b".into()
    } else {
        format!("bv*[height<={q}]+ba/b[height<={q}]")
    }
}
fn command(url: &str, ipv4: bool, quality: u32) -> Result<Command> {
    let bin = bin();
    ensure!(
        bin.join("yt-dlp.exe").is_file(),
        "Thiếu bin/yt-dlp.exe. Xem hướng dẫn cài công cụ media."
    );
    let mut cmd = Command::new(bin.join("yt-dlp.exe"));
    if ipv4 {
        cmd.arg("--force-ipv4");
    }
    #[cfg(test)]
    if url.starts_with("file:") {
        cmd.arg("--enable-file-urls");
    }
    let _ = url;
    cmd.creation_flags(0x08000000).args([
        "--ignore-config",
        "--no-playlist",
        "--no-warnings",
        "--no-color",
        "--encoding",
        "utf-8",
        "-f",
        &video_format(quality),
    ]);
    if bin.join("ffmpeg.exe").exists() {
        cmd.arg("--ffmpeg-location").arg(&bin);
    }
    if bin.join("deno.exe").exists() {
        cmd.arg("--js-runtimes")
            .arg(format!("deno:{}", bin.join("deno.exe").display()));
    }
    Ok(cmd)
}
pub fn inspect(
    url: &str,
    ipv4: bool,
    quality: u32,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<crate::preview::Info> {
    let mut child = command(url, ipv4, quality)?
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
            "%(.{title,ext,filesize,filesize_approx,height})j",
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
            ensure!(status.success(), "Không có thông tin video");
            break;
        }
        if start.elapsed() > Duration::from_secs(18)
            || cancel.load(std::sync::atomic::Ordering::Relaxed)
        {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Đã dừng dò video");
        }
        thread::sleep(Duration::from_millis(100));
    }
    let line = reader
        .join()
        .ok()
        .flatten()
        .context("Thiếu thông tin video")??;
    video_info(&line)
}
fn video_info(line: &str) -> Result<crate::preview::Info> {
    let info: serde_json::Value = serde_json::from_str(line)?;
    let exact = info["filesize"].as_u64().filter(|n| *n > 0);
    let size = exact.or_else(|| info["filesize_approx"].as_u64().filter(|n| *n > 0));
    let title = info["title"].as_str().context("Không có tiêu đề")?;
    let ext = info["ext"].as_str().unwrap_or("mp4");
    Ok(crate::preview::Info {
        name: clean_name(&format!("{title}.{ext}")),
        media: true,
        size,
        estimate: exact.is_none(),
        height: info["height"].as_u64(),
    })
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
    let mut cmd = command(&j.url, j.ipv4, j.quality)?;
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
        .arg(&j.url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Không chạy được yt-dlp")?;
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
                    x.set_name(format!("{title}.{}", clean_name(ext)))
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
        let detail = err
            .split_whitespace()
            .filter(|s| !s.contains("://"))
            .collect::<Vec<_>>()
            .join(" ");
        bail!(
            "Không tải được video. {}",
            detail.chars().take(260).collect::<String>()
        )
    }
    let file = file.context("Không tìm thấy video đầu ra")?;
    let file = j.work().join(file).canonicalize()?;
    ensure!(
        file.parent() == Some(j.work().canonicalize()?.as_path()) && file.is_file(),
        "Vị trí đầu ra không hợp lệ"
    );
    let ext = file.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
    let name = format!("{}.{ext}", title.chars().take(110).collect::<String>());
    Ok((file, name))
}
