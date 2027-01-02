use crate::{
    manager::{Job, Shared, clean_name, update},
    media,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};
mod images;
mod video;
pub(crate) use video::run_ffmpeg;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Image,
    Video,
    Audio,
    Pdf,
    Office,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    #[default]
    Keep,
    Jpg,
    Png,
    Webp,
    Pdf,
    Merge,
    Compress,
    Mp4,
    Mp3,
    Wav,
    M4a,
    Gif,
    Docx,
}
use Target::*;

pub fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub fn display_ext(ext: &str) -> String {
    match ext {
        "webp" => "WebP".into(),
        "webm" => "WebM".into(),
        _ => ext.to_ascii_uppercase(),
    }
}
impl Group {
    pub const ALL: [Self; 5] = [
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Pdf,
        Self::Office,
    ];
    pub fn of(name: &str) -> Option<Self> {
        Some(match extension(name).as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "heic" | "bmp" | "ico" => Self::Image,
            "mp4" | "mkv" | "mov" | "avi" | "webm" => Self::Video,
            "mp3" | "wav" | "m4a" | "flac" | "ogg" => Self::Audio,
            "pdf" => Self::Pdf,
            "docx" | "xlsx" | "pptx" => Self::Office,
            _ => return None,
        })
    }
    pub fn choices(self) -> &'static [Target] {
        match self {
            Self::Image => &[Keep, Jpg, Png, Webp, Pdf, Merge, Compress],
            Self::Video => &[Keep, Mp4, Mp3, Wav, M4a, Gif, Compress],
            Self::Audio => &[Keep, Mp3, Wav, M4a, Compress],
            Self::Pdf => &[Keep, Docx],
            Self::Office => &[Keep, Pdf],
        }
    }
}
impl Target {
    pub fn label(self) -> &'static str {
        match self {
            Keep => tr!("Giữ nguyên", "Keep original"),
            Jpg => "JPG",
            Png => "PNG",
            Webp => "WebP",
            Pdf => "PDF",
            Merge => tr!("Gộp PDF", "Merge PDF"),
            Compress => tr!("Nén nhẹ", "Compress"),
            Mp4 => "MP4",
            Mp3 => "MP3",
            Wav => "WAV",
            M4a => "M4A",
            Gif => "GIF",
            Docx => "Word (DOCX)",
        }
    }
    pub fn needed(self, source: &str) -> bool {
        match self {
            Keep => false,
            Compress | Merge => true,
            Jpg => !matches!(extension(source).as_str(), "jpg" | "jpeg"),
            Docx => extension(source) != "docx",
            _ => !extension(source).eq_ignore_ascii_case(self.label()),
        }
    }
    pub fn name(self, name: &str, source: &str) -> String {
        if self == Keep {
            return name.to_owned();
        }
        let ext = match self {
            Merge => "pdf".into(),
            Docx => "docx".into(),
            Compress => match Group::of(source) {
                Some(Group::Image) => "webp",
                Some(Group::Audio) => "mp3",
                None if matches!(extension(source).as_str(), "opus" | "mka" | "aac") => "mp3",
                _ => "mp4",
            }
            .to_owned(),
            _ if !self.needed(source) => Path::new(source)
                .extension()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            _ => self.label().to_ascii_lowercase(),
        };
        clean_name(&Path::new(name).with_extension(ext).to_string_lossy())
    }
}

fn wait(cmd: &mut Command, j: &Job) -> Result<()> {
    j.check()?;
    let child = cmd
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    wait_child(child, j)
}
fn wait_child(mut child: std::process::Child, j: &Job) -> Result<()> {
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                tr!(
                    "Công cụ chuyển đổi không đọc được nguồn hoặc không ghi được kết quả.",
                    "The converter could not read the source or write the output."
                )
            );
            return j.check();
        }
        if let Err(e) = j.check() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        thread::sleep(Duration::from_millis(80));
    }
}

fn office(j: &Job, source: &Path, ext: &str, dir: &Path) -> Result<()> {
    let exe = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|p| PathBuf::from(p).join("LibreOffice/program/soffice.com"))
        .find(|p| p.is_file())
        .context(tr!(
            "Cần cài LibreOffice để chuyển đổi tài liệu.",
            "Install LibreOffice to convert documents."
        ))?;
    let input = dir.join(format!("result.{ext}"));
    fs::copy(source, &input)?;
    let profile = reqwest::Url::from_directory_path(dir.join("profile"))
        .ok()
        .context(tr!("Đường dẫn tạm không hợp lệ", "Invalid temporary path"))?;
    let mut cmd = Command::new(exe);
    cmd.arg(format!("-env:UserInstallation={profile}")).args([
        "--headless",
        "--norestore",
        "--nodefault",
    ]);
    if ext == "pdf" {
        cmd.arg("--infilter=writer_pdf_import");
    }
    cmd.args([
        "--convert-to",
        if ext == "pdf" { "docx" } else { "pdf" },
        "--outdir",
    ])
    .arg(dir)
    .arg(input);
    wait(&mut cmd, j)
}

pub fn run(m: &Shared, j: &Job, files: &[(PathBuf, String)], dir: &Path) -> Result<PathBuf> {
    let (source, name) = &files[0];
    let group = Group::of(name)
        .or_else(|| {
            j.media.then_some(if j.output.audio_extension().is_some() {
                Group::Audio
            } else {
                Group::Video
            })
        })
        .context(tr!(
            "Định dạng nguồn không được hỗ trợ.",
            "Unsupported source format."
        ))?;
    ensure!(
        group.choices().contains(&j.convert),
        tr_format!(
            "Định dạng nguồn đã thay đổi. Không thể đổi sang {}",
            "Source format changed. Cannot convert to {}",
            j.convert.label()
        )
    );
    let dest = dir.join(j.convert.name("result", name));
    update(m, j, |x| {
        x.set_name(name.clone());
        x.source_ext = extension(name);
        x.converting = Some(0.);
        x.reset_speed();
    });
    match group {
        Group::Image => images::convert(m, j, files, &dest)?,
        Group::Audio | Group::Video => video::convert(m, j, source, &dest)?,
        Group::Office | Group::Pdf => office(j, source, &extension(name), dir)?,
    }
    j.check()?;
    ensure!(
        dest.metadata().is_ok_and(|v| v.is_file() && v.len() > 0),
        tr_format!(
            "Không tạo được tệp {}. Kiểm tra nguồn và dung lượng trống.",
            "Could not create {}. Check the source and free space.",
            j.convert.label()
        )
    );
    Ok(dest)
}
