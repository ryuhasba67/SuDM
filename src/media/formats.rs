use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Output {
    #[default]
    Auto,
    Best,
    Height(u16),
    Original,
    Mp3,
}

impl Output {
    pub fn label(self) -> String {
        match self {
            Self::Auto => tr!("Theo cài đặt SuDM", "Use SuDM settings").into(),
            Self::Best => tr!(
                "Video · Chất lượng tốt nhất của nguồn",
                "Video · Best available quality"
            )
            .into(),
            Self::Height(h) => tr_format!(
                "Video · {h}p theo lựa chọn trong tiện ích",
                "Video · {h}p selected in the extension"
            ),
            Self::Original => tr!(
                "Chỉ âm thanh gốc · Giữ codec, đuôi tệp tùy nguồn",
                "Original audio only · Keep codec, extension depends on source"
            )
            .into(),
            Self::Mp3 => tr!(
                "Chỉ âm thanh · Chuyển sang MP3",
                "Audio only · Convert to MP3"
            )
            .into(),
        }
    }

    pub fn audio_extension(self) -> Option<&'static str> {
        match self {
            Self::Mp3 => Some("mp3"),
            Self::Original => Some("m4a"),
            _ => None,
        }
    }

    pub(super) fn selector(self, quality: u32, prefer: bool) -> String {
        match self {
            Self::Auto => video_format(quality, prefer),
            Self::Best => format!("{}/bv", video_format(0, prefer)),
            Self::Height(h) => {
                let choose = |extra: &str| {
                    format!("bv*[height={h}]{extra}+ba/b[height={h}]{extra}/bv[height={h}]{extra}")
                };
                let normal = choose("");
                if prefer {
                    format!(
                        "{}/{normal}",
                        choose("[format_note!*=?watermarked][format_id!^=download]")
                    )
                } else {
                    normal
                }
            }
            Self::Original | Self::Mp3 => "ba/b".into(),
        }
    }
}

// Keep extractor URLs, headers and internal format IDs out of the extension.
fn catalog(line: &str) -> Result<String> {
    let info: Value = serde_json::from_str(line)?;
    let list = info["formats"]
        .as_array()
        .context(tr!("Thiếu danh sách nguồn", "Missing source list"))?;
    let mut heights = BTreeMap::new();
    let mut audio = false;
    let mut separate = false;
    let mut video = false;
    let mut unknown = false;
    for f in list {
        if f["has_drm"] == true || f["protocol"] == "mhtml" {
            continue;
        }
        let sound = f["acodec"].as_str();
        let image = f["vcodec"].as_str();
        if image == Some("none") && sound == Some("none") {
            continue;
        }
        audio |= sound.is_some_and(|v| v != "none");
        unknown |= sound.is_none();
        if image == Some("none") {
            separate |= sound.is_some_and(|v| v != "none");
            continue;
        }
        video = true;
        let Some(h) = f["height"].as_u64().filter(|h| (1..=16384).contains(h)) else {
            continue;
        };
        // yt-dlp lists alternatives in increasing preference order.
        heights.insert(h, f);
    }
    let mut choices = Vec::new();
    if video {
        choices.push(json!({"output":"best", "label":tr!("Video tốt nhất", "Best video")}));
    }
    for (h, f) in heights.into_iter().rev().take(24) {
        let mut parts = vec![format!("{h}p")];
        for (key, unit) in [("fps", "fps"), ("tbr", "kb/s")] {
            if let Some(n) = f[key].as_f64().filter(|n| *n > 0. && *n < 10000000.) {
                parts.push(format!("{n:.0} {unit}"));
            }
        }
        let mux = f["acodec"] == "none" && separate;
        if !mux && let Some(n) = f["filesize"].as_u64().filter(|n| *n > 0) {
            parts.push(format!("{:.1} MB", n as f64 / 1048576.));
        }
        if mux {
            parts.push(tr!("Ghép tiếng", "Merge audio").into());
        } else if f["acodec"] == "none" {
            parts.push(tr!("Chỉ hình", "Video only").into());
        } else if f["acodec"].is_string() {
            parts.push(tr!("Có tiếng", "With audio").into());
        }
        choices.push(json!({"output":{"height":h}, "label":parts.join(" · ")}));
    }
    if audio || unknown {
        choices.push(json!({"output":"original","label":tr!("Âm thanh gốc · Giữ codec", "Original audio · Keep codec")}));
        choices.push(json!({"output":"mp3","label":tr!("Chuyển sang MP3", "Convert to MP3")}));
    }
    ensure!(
        !choices.is_empty(),
        tr!("Không có nguồn phù hợp", "No compatible source")
    );
    Ok(json!({"choices":choices, "live":info["is_live"] == true, "unknownAudio": !audio && unknown}).to_string())
}

pub fn formats(url: &str, ipv4: bool) -> Result<String> {
    let url = crate::manager::parse_url(url)?;
    // Leave bridge threads free for normal download requests.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK
        .try_lock()
        .map_err(|_| anyhow::anyhow!(tr!("Đang dò một video khác", "Checking another video")))?;
    inspect_formats(url.as_str(), ipv4)
}

fn inspect_formats(url: &str, ipv4: bool) -> Result<String> {
    let (mut cmd, url) = command(url, ipv4, 0, false, Output::Best)?;
    cmd.args(["--ignore-no-formats-error"]);
    let line = probe(cmd, &url, "%(.{formats,is_live})j", &Default::default())?;
    catalog(&line)
}

#[test]
fn format_catalog_filters_private_data_and_unknown_tracks() {
    let data = catalog(
        r#"{"is_live":true,"formats":[
      {"height":2160,"has_drm":true},
      {"height":800,"protocol":"mhtml"},
      {"height":1080,"fps":60,"vcodec":"h264","acodec":"none","url":"private","filesize":1048576},
      {"height":720,"fps":24,"acodec":"aac"},
      {"height":720,"fps":30,"tbr":1400,"filesize":1048576,"acodec":"aac"},
      {"vcodec":"none","acodec":"opus"}]}"#,
    )
    .unwrap();
    assert!(!data.contains("private"));
    let v: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(v["live"], true);
    let options = v["choices"].as_array().unwrap();
    assert_eq!(options.len(), 5);
    assert_eq!(options[1]["label"], "1080p · 60 fps · Ghép tiếng");
    assert_eq!(
        options[2]["label"],
        "720p · 30 fps · 1400 kb/s · 1.0 MB · Có tiếng"
    );
    for item in options {
        serde_json::from_value::<Output>(item["output"].clone()).unwrap();
    }
    let silent =
        catalog(r#"{"formats":[{"height":480,"acodec":"none","vcodec":"h264"}]}"#).unwrap();
    assert!(silent.contains("Chỉ hình") && !silent.contains("mp3"));
    assert!(catalog(r#"{"formats":[{"has_drm":true}]}"#).is_err());
}

#[test]
#[ignore = "Local two-quality HLS playlist"]
fn hls_media_fixture() -> Result<()> {
    let folder = std::env::temp_dir().join(format!("sudm-hls-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&folder)?;
    let result = (|| -> Result<()> {
        for h in [144, 288] {
            let status = Command::new(bin().join("ffmpeg.exe"))
                .current_dir(&folder)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("testsrc=size={}x{h}:rate=25:duration=1", h * 16 / 9),
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=1",
                    "-c:v",
                    "mpeg2video",
                    "-c:a",
                    "aac",
                    "-f",
                    "hls",
                    &format!("{h}.m3u8"),
                ])
                .status()?;
            ensure!(status.success(), "Tạo mẫu HLS");
        }
        let master = folder.join("master.m3u8");
        std::fs::write(
            &master,
            "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000,RESOLUTION=256x144\n144.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=256000,RESOLUTION=512x288\n288.m3u8\n",
        )?;
        let url = reqwest::Url::from_file_path(master).unwrap();
        let list = inspect_formats(url.as_str(), false)?;
        ensure!(
            list.contains("144p") && list.contains("288p"),
            "Không tìm thấy hai độ phân giải"
        );
        let queue = crate::manager::Manager::load(folder.join("queue.json"))?;
        for h in [144, 288] {
            let info = inspect(
                url.as_str(),
                false,
                0,
                false,
                Output::Height(h),
                &Default::default(),
            )?;
            assert_eq!(info.height, Some(h.into()));
            let mut job = {
                let mut q = queue.lock().unwrap();
                q.settings.folder = folder.clone();
                q.add(crate::manager::Input {
                    url: "https://example.org/master.m3u8".into(),
                    limit_kib: if h == 144 { 128 } else { 0 },
                    output: Output::Height(h),
                    ..Default::default()
                })?;
                q.jobs[0].clone()
            };
            job.url = url.to_string();
            std::fs::create_dir_all(job.work())?;
            let (path, _) = download(&queue, &job, 2)?;
            let check = Command::new(bin().join("ffprobe.exe"))
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=height,codec_type",
                    "-of",
                    "json",
                ])
                .arg(path)
                .output()?;
            let streams: Value = serde_json::from_slice(&check.stdout)?;
            let tracks = streams["streams"]
                .as_array()
                .context("Không đọc được luồng mẫu")?;
            ensure!(
                tracks.iter().any(|v| v["height"] == h)
                    && tracks.iter().any(|v| v["codec_type"] == "audio"),
                "Video sai độ phân giải hoặc thiếu tiếng"
            );
        }
        ensure!(
            inspect(
                url.as_str(),
                false,
                0,
                false,
                Output::Height(720),
                &Default::default()
            )
            .is_err(),
            "Không được tự đổi chất lượng"
        );
        Ok(())
    })();
    std::fs::remove_dir_all(folder)?;
    result
}

pub(super) fn extract_audio(j: &Job, input: &Path) -> Result<PathBuf> {
    j.check()?;
    let probe = Command::new(bin().join("ffprobe.exe"))
        .creation_flags(0x08000000)
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(input)
        .output()?;
    let codec = String::from_utf8_lossy(&probe.stdout);
    ensure!(
        probe.status.success() && !codec.trim().is_empty(),
        tr!(
            "Nguồn không có âm thanh đọc được. Hãy chọn video từ trang.",
            "No readable audio. Select video from the page."
        )
    );
    let mp3 = j.output == Output::Mp3 && j.convert == crate::convert::Target::Keep;
    let ext = if mp3 {
        "mp3"
    } else {
        match codec.trim() {
            "aac" | "alac" => "m4a",
            "mp3" => "mp3",
            "flac" => "flac",
            "opus" => "opus",
            "vorbis" => "ogg",
            _ => "mka",
        }
    };
    let dest = j
        .work()
        .join(format!("audio-{}.{ext}", uuid::Uuid::new_v4()));
    let mut cmd = Command::new(bin().join("ffmpeg.exe"));
    cmd.args(["-protocol_whitelist", "file,pipe", "-i"])
        .arg(input)
        .args(["-map", "0:a:0", "-vn", "-c:a"]);
    if mp3 && codec.trim() != "mp3" {
        cmd.args(["libmp3lame", "-q:a", "0"]);
    } else {
        cmd.arg("copy");
    }
    if let Err(e) = crate::convert::run_ffmpeg(&mut cmd, j, &dest, None) {
        let _ = std::fs::remove_file(&dest);
        return Err(e).context(tr!(
            "Không tách được âm thanh từ nguồn đã chọn",
            "Cannot extract audio from this source"
        ));
    }
    if !dest.metadata().is_ok_and(|m| m.len() > 0) {
        let _ = std::fs::remove_file(&dest);
        bail!(tr!(
            "Không tách được âm thanh từ nguồn đã chọn",
            "Cannot extract audio from this source"
        ));
    }
    Ok(dest)
}
