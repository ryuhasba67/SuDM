use super::*;
use std::io::{BufRead, BufReader};

fn input(tool: &str, path: &Path) -> Command {
    let mut cmd = Command::new(media::bin().join(tool));
    cmd.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "mov,matroska,webm,avi,mp3,wav,flac,ogg,mpegts,aac",
        "-i",
    ])
    .arg(path);
    cmd
}
pub(super) fn heic(j: &Job, path: &Path, out: &Path) -> Result<()> {
    let mut cmd = input("ffmpeg.exe", path);
    cmd.args(["-nostdin", "-n", "-frames:v", "1"]).arg(out);
    wait(&mut cmd, j).context("Không đọc được ảnh HEIC bằng bin/ffmpeg.exe")
}

pub(super) fn convert(m: &Shared, j: &Job, path: &Path, out: &Path) -> Result<()> {
    let probe = input("ffprobe.exe", path)
        .args(["-show_entries", "format=duration", "-of", "csv=p=0"])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .context("Không chạy được bin/ffprobe.exe")?;
    let duration = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse::<f32>()
        .unwrap_or(0.)
        * 1_000_000.;
    let mut cmd = input("ffmpeg.exe", path);
    cmd.args([
        "-nostdin",
        "-n",
        "-nostats",
        "-progress",
        "pipe:1",
        "-threads",
        "2",
    ]);
    let compress = j.convert == Compress;
    match out.extension().and_then(|e| e.to_str()) {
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
        _ => anyhow::bail!("Định dạng đầu ra không hợp lệ"),
    }
    j.check()?;
    let mut child = cmd
        .arg(out)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Không chạy được bin/ffmpeg.exe")?;
    let stdout = child.stdout.take().unwrap();
    thread::scope(|scope| {
        scope.spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if duration > 0.
                    && let Some(us) = line
                        .strip_prefix("out_time_us=")
                        .and_then(|v| v.parse::<f32>().ok())
                {
                    update(m, j, |job| {
                        job.converting = Some((us / duration).clamp(0., 0.99))
                    });
                }
            }
        });
        wait_child(child, j)
    })
}
