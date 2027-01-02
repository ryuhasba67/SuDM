use super::*;
use std::io::{self, BufRead, BufReader};

fn input(tool: &str, path: &Path) -> Command {
    let mut cmd = Command::new(media::bin().join(tool));
    cmd.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "mov,matroska,webm,avi,mp3,wav,flac,ogg,mpegts,aac,gif",
        "-i",
    ])
    .arg(path);
    cmd
}
pub(super) fn heic(j: &Job, path: &Path, out: &Path) -> Result<()> {
    let mut cmd = input("ffmpeg.exe", path);
    cmd.args(["-frames:v", "1"]);
    run_ffmpeg(&mut cmd, j, out, None).context(tr!(
        "Không đọc được ảnh HEIC bằng bin/ffmpeg.exe",
        "Could not read HEIC image with bin/ffmpeg.exe"
    ))
}

struct Timing {
    selected: Option<f64>,
    estimate: Option<f64>,
}

// A soundtrack can be much shorter than the video. Compare only the mapped
// stream, falling back to the container duration for single-stream files.
fn probe_duration(path: &Path, stream: &str) -> Result<Timing> {
    let probe = input("ffprobe.exe", path)
        .args([
            "-select_streams",
            stream,
            "-show_entries",
            "stream=duration:format=duration,nb_streams",
            "-of",
            "json",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .context(tr!(
            "Không chạy được bin/ffprobe.exe",
            "Could not run bin/ffprobe.exe"
        ))?;
    ensure!(
        probe.status.success(),
        tr!(
            "Không đọc được thông tin tệp media.",
            "Could not read media information."
        )
    );
    let info: serde_json::Value = serde_json::from_slice(&probe.stdout)?;
    let track = info["streams"].get(0).context(if stream == "a:0" {
        tr!("Tệp không có luồng âm thanh.", "File has no audio track.")
    } else {
        tr!("Tệp không có luồng hình ảnh.", "File has no video track.")
    })?;
    let seconds = |v: &serde_json::Value| {
        v.as_str()?
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n > 0.)
    };
    let track = seconds(&track["duration"]);
    let estimate = track.or_else(|| seconds(&info["format"]["duration"]));
    Ok(Timing {
        selected: if info["format"]["nb_streams"] == 1 {
            estimate
        } else {
            track
        },
        estimate,
    })
}

pub(super) fn convert(m: &Shared, j: &Job, path: &Path, out: &Path) -> Result<()> {
    let ext = out.extension().and_then(|e| e.to_str());
    let stream = if matches!(ext, Some("mp4" | "gif")) {
        "V:0"
    } else {
        "a:0"
    };
    j.check()?;
    let duration = probe_duration(path, stream)?;
    let mut cmd = input("ffmpeg.exe", path);
    cmd.args(["-threads", "2"]);
    let compress = j.convert == Compress;
    match ext {
        Some("mp4") => {
            // The portable LGPL build does not include libx264.
            cmd.args([
                "-map",
                "0:V:0",
                "-map",
                "0:a:0?",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                "-pix_fmt",
                "yuv420p",
                "-c:v",
                "mpeg4",
                "-q:v",
                if compress { "8" } else { "3" },
                "-c:a",
                "aac",
                "-movflags",
                "+faststart",
            ]);
        }
        Some("gif") => {
            cmd.args([
                "-map",
                "0:V:0",
                "-an",
                "-vf",
                "fps=12,scale=min(720\\,iw):-1:flags=lanczos",
                "-loop",
                "0",
            ]);
        }
        Some("mp3") => {
            cmd.args([
                "-map",
                "0:a:0",
                "-vn",
                "-c:a",
                "libmp3lame",
                "-b:a",
                if compress { "128k" } else { "192k" },
            ]);
        }
        Some("m4a") => {
            cmd.args(["-map", "0:a:0", "-vn", "-c:a", "aac", "-b:a", "192k"]);
        }
        Some("wav") => {
            cmd.args(["-map", "0:a:0", "-vn", "-c:a", "pcm_s16le"]);
        }
        _ => anyhow::bail!(tr!(
            "Định dạng đầu ra không hợp lệ",
            "Invalid output format"
        )),
    }
    run_ffmpeg(&mut cmd, j, out, duration.estimate.map(|s| (m, s)))?;
    let actual = probe_duration(out, stream)?;
    if let (Some(expected), Some(actual)) = (duration.selected, actual.selected) {
        // Allow for codec padding, frame rounding and imprecise timestamps.
        ensure!(
            actual + (expected * 0.02).max(0.5) >= expected,
            tr_format!(
                "Kết quả ngắn hơn nguồn ({actual:.2}/{expected:.2} giây). Hãy kiểm tra lại tệp nguồn.",
                "Output shorter than source ({actual:.2}/{expected:.2}s). Check the source."
            )
        );
    }
    Ok(())
}

pub(crate) fn run_ffmpeg(
    cmd: &mut Command,
    j: &Job,
    out: &Path,
    progress: Option<(&Shared, f64)>,
) -> Result<()> {
    j.check()?;
    cmd.args([
        "-nostdin",
        "-n",
        "-v",
        "error",
        "-abort_on",
        "empty_output_stream",
        "-nostats",
    ]);
    if progress.is_some() {
        cmd.args(["-progress", "pipe:1"]).stdout(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null());
    }
    let mut child = cmd
        .arg(out)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context(tr!(
            "Không chạy được bin/ffmpeg.exe",
            "Could not run bin/ffmpeg.exe"
        ))?;
    let mut stderr = child.stderr.take().unwrap();
    thread::scope(|scope| -> Result<()> {
        // FFmpeg can exit successfully on premature EOF. At -v error any
        // diagnostic matters. Drain concurrently without retaining private paths.
        let errors = scope.spawn(move || io::copy(&mut stderr, &mut io::sink()));
        if let (Some((m, seconds)), Some(stdout)) = (progress, child.stdout.take()) {
            scope.spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if let Some(us) = line
                        .strip_prefix("out_time_us=")
                        .and_then(|v| v.parse::<f64>().ok())
                    {
                        update(m, j, |job| {
                            job.converting =
                                Some((us / 1_000_000. / seconds).clamp(0., 0.99) as f32)
                        });
                    }
                }
            });
        }
        wait_child(child, j)?;
        let count = errors.join().map_err(|_| {
            anyhow::anyhow!(tr!(
                "Không kiểm tra được lỗi FFmpeg.",
                "Could not check FFmpeg errors."
            ))
        })??;
        ensure!(
            count == 0,
            tr!(
                "FFmpeg báo lỗi khi chuyển đổi. Tệp nguồn có thể bị hỏng hoặc thiếu dữ liệu.",
                "FFmpeg reported a conversion error. The source may be damaged or incomplete."
            )
        );
        Ok(())
    })
}
