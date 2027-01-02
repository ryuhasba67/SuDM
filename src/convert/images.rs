use super::*;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use pdf_writer::{Content, Filter, Name, Pdf as Document, Rect, Ref};

fn read(j: &Job, path: &Path, name: &str, dir: &Path) -> Result<DynamicImage> {
    ensure!(
        Group::of(name) == Some(Group::Image),
        tr!(
            "Nguồn không phải ảnh được hỗ trợ.",
            "Unsupported image source."
        )
    );
    let decoded = dir.join("heic.png");
    let path = if extension(name) == "heic" {
        video::heic(j, path, &decoded)?;
        &decoded
    } else {
        path
    };
    let mut reader =
        ImageReader::new(std::io::BufReader::new(fs::File::open(path)?)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    const MAX_BYTES: u64 = 256 * 1024 * 1024;
    limits.max_alloc = Some(MAX_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    ensure!(
        decoder.total_bytes() <= MAX_BYTES,
        tr!(
            "Ảnh sau giải mã vượt 256 MiB.",
            "Decoded image exceeds 256 MiB."
        )
    );
    let orientation = decoder.orientation()?;
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    if path == decoded {
        fs::remove_file(path)?;
    }
    j.check()?;
    Ok(img)
}
fn jpeg(img: DynamicImage) -> Result<Vec<u8>> {
    let mut rgb = img.to_rgb8();
    if img.color().has_alpha() {
        for (pixel, alpha) in rgb.pixels_mut().zip(img.into_rgba8().pixels()) {
            for channel in &mut pixel.0 {
                *channel = 255 - ((255 - *channel) as u16 * u16::from(alpha[3]) / 255) as u8;
            }
        }
    }
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 92).encode_image(&rgb)?;
    Ok(bytes)
}
pub(super) fn convert(m: &Shared, j: &Job, files: &[(PathBuf, String)], dest: &Path) -> Result<()> {
    let dir = dest.parent().unwrap();
    if !matches!(j.convert, Pdf | Merge) {
        let (path, name) = &files[0];
        let img = read(j, path, name, dir)?;
        match j.convert {
            Jpg => fs::write(dest, jpeg(img)?)?,
            Png => img.save_with_format(dest, ImageFormat::Png)?,
            Webp => img.into_rgba8().save_with_format(dest, ImageFormat::WebP)?,
            Compress => {
                let temp = dir.join("image.png");
                img.save_with_format(&temp, ImageFormat::Png)?;
                let mut cmd = Command::new(media::bin().join("ffmpeg.exe"));
                cmd.arg("-i").arg(temp).args([
                    "-frames:v",
                    "1",
                    "-c:v",
                    "libwebp",
                    "-quality",
                    "75",
                ]);
                run_ffmpeg(&mut cmd, j, dest, None).context(tr!(
                    "Không nén được ảnh bằng bin/ffmpeg.exe",
                    "Could not compress image with bin/ffmpeg.exe"
                ))?;
            }
            _ => anyhow::bail!(tr!(
                "Không hỗ trợ định dạng ảnh này",
                "Unsupported image format"
            )),
        }
        return Ok(());
    }
    let mut pdf = Document::new();
    let pages = Ref::new(2);
    pdf.catalog(Ref::new(1)).pages(pages);
    let ids = (0..files.len() as i32).map(|i| Ref::new(3 + i * 3));
    pdf.pages(pages).kids(ids.clone()).count(files.len() as i32);
    for (i, ((path, name), id)) in files.iter().zip(ids).enumerate() {
        j.check()?;
        let img = read(j, path, name, dir).with_context(|| {
            tr_format!(
                "Không đọc được ảnh thứ {}",
                "Could not read image {}",
                i + 1
            )
        })?;
        let (w, h) = (img.width() as i32, img.height() as i32);
        let image = Ref::new(id.get() + 1);
        let content = Ref::new(id.get() + 2);
        let scale = (14400. / w.max(h) as f32).min(1.);
        let (pw, ph) = (w as f32 * scale, h as f32 * scale);
        let key = Name(b"Photo");
        pdf.page(id)
            .parent(pages)
            .media_box(Rect::new(0., 0., pw, ph))
            .contents(content)
            .resources()
            .x_objects()
            .pair(key, image);
        {
            let encoded = jpeg(img)?;
            let mut x = pdf.image_xobject(image, &encoded);
            x.filter(Filter::DctDecode);
            x.width(w)
                .height(h)
                .bits_per_component(8)
                .color_space()
                .device_rgb();
        }
        let mut stream = Content::new();
        stream.transform([pw, 0., 0., ph, 0., 0.]).x_object(key);
        pdf.stream(content, &stream.finish());
        if files.len() > 1 {
            update(m, j, |x| {
                x.converting = Some(((i + 1) as f32 / files.len() as f32).min(0.99))
            });
        }
    }
    fs::write(dest, pdf.finish())?;
    Ok(())
}
