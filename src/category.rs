use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Category {
    pub name: String,
    pub extensions: String,
    pub addresses: String,
    pub names: String,
    pub all: bool,
    pub color: [u8; 3],
    // A relative destination follows the download folder. Absolute destinations are fixed.
    pub folder: PathBuf,
}
// Keep persisted category keys stable when switching languages.
pub fn display_name(name: &str) -> &str {
    if !crate::language::english() {
        return name;
    }
    match name {
        "Tài liệu" => "Documents",
        "Tệp nén" => "Archives",
        "Âm thanh" => "Audio",
        "Chương trình" => "Programs",
        "Hình ảnh" => "Images",
        _ => name,
    }
}
pub fn defaults() -> Vec<Category> {
    [
        ("Tài liệu", "Documents", "pdf, doc, docx, xls, xlsx, ppt, pptx, csv, txt, epub, md, rtf, odt", [126, 197, 160]),
        ("Tệp nén", "Compressed", "zip, rar, 7z, gz, tar, tgz, bz, bz2, xz, zst", [133, 171, 237]),
        ("Âm thanh", "Music", "mp3, wav, flac, m4a, ogg, opus, aac, wma, aiff, mka", [230, 185, 122]),
        ("Video", "Video", "mp4, webm, mkv, avi, mov, m4v, flv, ts, mpg, mpeg, wmv, ogv, m3u8, mpd", [188, 159, 239]),
        ("Chương trình", "Programs", "exe, msi, msix, appx, apk, dmg, deb, rpm, iso, pkg", [94, 201, 195]),
        (
            "Hình ảnh",
            "Pictures",
            "jpg, jpeg, png, webp, gif, svg, bmp, avif, tif, tiff, heif, heic, ico, psd, raw, dng, jxl",
            [117, 197, 226],
        ),
    ]
    .into_iter()
    .map(|(name, dir, ext, color)| Category {
        name: name.into(),
        folder: dir.into(),
        extensions: ext.into(),
        color,
        ..Default::default()
    })
    .collect()
}
pub fn split(s: &str) -> impl Iterator<Item = &str> {
    s.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|v| !v.is_empty())
}
fn matches_pattern(pattern: &str, value: &str) -> bool {
    let p = pattern.to_lowercase();
    if !p.contains('*') {
        return value.contains(&p);
    }
    let mut rest = value;
    let mut parts = p.split('*').peekable();
    if !p.starts_with('*') {
        let Some(v) = rest.strip_prefix(parts.next().unwrap()) else {
            return false;
        };
        rest = v;
    }
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return rest.ends_with(part);
        }
        if let Some((_, v)) = rest.split_once(part) {
            rest = v
        } else {
            return false;
        }
    }
    true
}
impl Category {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty() && self.name.chars().count() <= 50,
            tr!(
                "Tên danh mục cần từ 1 đến 50 ký tự.",
                "Category names must be 1–50 characters long."
            )
        );
        ensure!(
            !self.folder.as_os_str().is_empty()
                && (self.folder.is_absolute()
                    || self
                        .folder
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))),
            tr!(
                "Chọn thư mục đầy đủ hoặc tên thư mục con hợp lệ.",
                "Select an absolute path or a valid subfolder name."
            )
        );
        ensure!(
            [&self.extensions, &self.addresses, &self.names]
                .iter()
                .any(|s| split(s).next().is_some()),
            tr!("Nhập ít nhất một quy tắc.", "Enter at least one rule.")
        );
        Ok(())
    }
    pub fn matches(&self, url: &str, name: &str) -> bool {
        let name = name.to_lowercase();
        let url = url.to_lowercase();
        let mut found = false;
        for (rules, field, ext) in [
            (&self.extensions, &name, true),
            (&self.addresses, &url, false),
            (&self.names, &name, false),
        ] {
            if split(rules).next().is_none() {
                continue;
            }
            let hit = split(rules).any(|p| {
                if ext {
                    let suffix = p.trim_start_matches("*.").trim_start_matches('.');
                    !suffix.is_empty() && field.ends_with(&format!(".{}", suffix.to_lowercase()))
                } else {
                    matches_pattern(p, field)
                }
            });
            if self.all && !hit {
                return false;
            }
            if hit {
                found = true;
                if !self.all {
                    return true;
                }
            }
        }
        found
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Route {
    pub base: PathBuf,
    #[serde(default)]
    pub fixed_folder: bool,
    pub rules: Vec<Category>,
}
impl Route {
    pub fn resolve(&self, url: &str, name: &str) -> (PathBuf, String) {
        if let Some(rule) = self.rules.iter().find(|rule| rule.matches(url, name)) {
            let folder = if self.fixed_folder {
                self.base.clone()
            } else {
                self.base.join(&rule.folder)
            };
            (folder, rule.name.clone())
        } else {
            (self.base.clone(), String::new())
        }
    }
}
