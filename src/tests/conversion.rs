use super::*;
use crate::convert::{Group, Target::*};

#[test]
fn formats_and_history_survive_restart() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    for (ext, g) in [
        ("png jpg jpeg webp heic bmp ico", Group::Image),
        ("mp4 mkv mov avi webm", Group::Video),
        ("mp3 wav m4a flac ogg", Group::Audio),
        ("pdf", Group::Pdf),
        ("docx xlsx pptx", Group::Office),
    ] {
        for e in ext.split_whitespace() {
            assert_eq!(
                input(&format!("https://example.org/p.{e}")).group(),
                Some(g)
            );
        }
    }
    assert!(!Jpg.needed("a.JPEG") && !Jpg.needed("b.JPG") && Jpg.needed("c.webp"));
    assert!(!Docx.needed("b.Docx") && Docx.needed("b.pdf"));
    assert_eq!(Compress.name("a", "audio.opus"), "a.mp3");
    let remote: Input = serde_json::from_str(
        r#"{"url":"https://example.org/item.webp","local_file":"private","convert":"jpg"}"#,
    )?;
    assert!(remote.local_file.is_none() && remote.convert == Keep);
    for n in 0..12 {
        q.add(Input {
            custom_folder: Some(tmp.0.join(n.to_string())),
            convert: Pdf,
            ..input(&format!("https://example.org/{n}.png"))
        })?;
    }
    q.add(Input {
        custom_folder: Some(tmp.0.join("4")),
        convert: Mp3,
        ..input("https://example.org/song.mp4")
    })?;
    assert_eq!(q.jobs[0].name, "song.mp3");
    drop(q);
    let saved = tmp.queue();
    let mut q = saved.lock().unwrap();
    assert_eq!(q.jobs[0].convert, Mp3);
    assert_eq!(q.recent_folders.len(), 10);
    assert_eq!(&q.recent_folders[..2], &[tmp.0.join("4"), tmp.0.join("11")]);
    assert_eq!(
        q.recent_folders
            .iter()
            .filter(|x| **x == tmp.0.join("4"))
            .count(),
        1
    );
    q.clear_folders()?;
    assert!(tmp.queue().lock().unwrap().recent_folders.is_empty());
    assert_eq!(q.jobs.len(), 13);
    Ok(())
}

fn local(path: PathBuf, convert: crate::convert::Target) -> Input {
    Input {
        filename: path.file_name().unwrap().to_string_lossy().into_owned(),
        local_file: Some(path),
        convert,
        ..Default::default()
    }
}

#[test]
fn merged_sources_remain_reserved_after_reload() -> Result<()> {
    let tmp = Sandbox::new();
    let second = tmp.0.join("second.png");
    let url = "https://example.org/third.png";
    let m = tmp.queue();
    let items = vec![
        local(tmp.0.join("first.png"), Merge),
        local(second.clone(), Merge),
        Input {
            convert: Merge,
            ..input(url)
        },
    ];
    assert!(m.lock().unwrap().add_batch(items, None)?.is_empty());
    let saved = tmp.queue();
    let mut q = saved.lock().unwrap();
    assert!(q.add(local(second.clone(), Jpg)).is_err());
    assert!(q.add(local(tmp.0.join("SECOND.PNG"), Jpg)).is_err());
    assert!(q.add(input(url)).is_err());
    assert!(q.prompt(vec![input(url)]).is_err());
    q.add(Input {
        hold: true,
        ..input("https://example.org/other.png")
    })?;
    let id = q.jobs[0].id.clone();
    assert!(q.recover(&id, Some(url), None).is_err());
    assert_eq!(q.jobs[0].status, Status::Paused);
    let group = q.jobs[1].id.clone();
    q.remove(&group, false)?;
    q.add(local(second, Jpg))?;
    q.add(input(url))?;
    Ok(())
}

#[test]
fn images_and_merged_pdf_leave_inputs_intact() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let a = tmp.0.join("ảnh.webp");
    let b = tmp.0.join("b.png");
    let img = image::RgbaImage::from_pixel(23, 19, image::Rgba([20, 80, 90, 100]));
    img.save(&a)?;
    img.save(&b)?;
    let original = fs::read(&a)?;
    let mut q = m.lock().unwrap();
    q.add(local(a.clone(), Jpg))?;
    let j = q.jobs.remove(0);
    drop(q);
    let (name, len, folder, _) = manager::run(&m, &j, 1)?;
    assert_eq!(name, "ảnh.jpg");
    assert!(len > 0 && folder.ends_with("Pictures"));
    assert_eq!(image::image_dimensions(folder.join(name))?, (23, 19));
    let mut q = m.lock().unwrap();
    assert!(
        q.add_batch(
            vec![
                local(a.clone(), Merge),
                input("https://example.org/foo.zip"),
                local(b.clone(), Merge)
            ],
            None
        )?
        .is_empty()
    );
    assert_eq!(q.jobs.len(), 2);
    drop(q);
    let saved = tmp.queue();
    let j = saved.lock().unwrap().jobs[1].clone();
    let (name, _, folder, _) = manager::run(&saved, &j, 1)?;
    assert_eq!(name, "ảnh.pdf");
    assert!(folder.ends_with("Documents"));
    let pdf = fs::read(folder.join(name))?;
    assert!(pdf.starts_with(b"%PDF-") && String::from_utf8_lossy(&pdf).contains("/Count 2"));
    assert_eq!(fs::read(&a)?, original);
    assert!(b.is_file());
    for (ext, target) in [("bmp", Png), ("ico", Webp), ("jpg", Png), ("jpeg", Webp)] {
        let src = tmp.0.join(format!("{ext}.{ext}"));
        if matches!(ext, "jpeg" | "jpg") {
            image::DynamicImage::ImageRgba8(img.clone())
                .into_rgb8()
                .save(&src)?;
        } else {
            img.save(&src)?;
        }
        let mut q = m.lock().unwrap();
        q.add(local(src, target))?;
        let job = q.jobs.remove(0);
        drop(q);
        let (name, _, folder, _) = manager::run(&m, &job, 1)?;
        assert_eq!(image::image_dimensions(folder.join(name))?, (23, 19));
    }
    fs::write(&b, b"corrupt")?;
    assert!(manager::run(&saved, &j, 1).is_err());
    assert_eq!(fs::read(folder.join("ảnh.pdf"))?, pdf);
    Ok(())
}

#[test]
#[ignore = "Local HTTP server, mixed Range support and transient errors"]
fn retry_merged_pdf_uses_each_pages_checkpoint() -> Result<()> {
    use std::time::Duration;
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let server = Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?;
    let addr = server.server_addr();
    let mut image = std::io::Cursor::new(vec![]);
    image::RgbImage::new(10, 10).write_to(&mut image, image::ImageFormat::Png)?;
    let body = image.into_inner();
    let worker = thread::spawn(move || -> Result<()> {
        let mut fail = true;
        while let Some(req) = server.recv_timeout(Duration::from_secs(5))? {
            match req.url() {
                "/a.png" => req.respond(Response::from_data(body.clone()))?,
                "/b.png" => {
                    let probe = req
                        .headers()
                        .iter()
                        .any(|h| h.field.equiv("Range") && h.value.as_str() == "bytes=0-1");
                    let n = if probe { 2 } else { body.len() };
                    let range = format!("bytes 0-{}/{}", n - 1, body.len());
                    req.respond(
                        Response::from_data(body[..n].to_vec())
                            .with_status_code(206)
                            .with_header(
                                tiny_http::Header::from_bytes("Content-Range", range).unwrap(),
                            )
                            .with_header(
                                tiny_http::Header::from_bytes("ETag", "\"image\"").unwrap(),
                            ),
                    )?;
                }
                "/c.png" if fail => {
                    fail = false;
                    req.respond(Response::empty(503))?;
                }
                "/c.png" => {
                    req.respond(Response::from_data(body.clone()))?;
                    return Ok(());
                }
                _ => anyhow::bail!("Unexpected test URL"),
            }
        }
        anyhow::bail!("Missing retry")
    });
    let pages = ["a", "b", "c"].map(|n| Input {
        convert: Merge,
        ..input(&format!("http://{addr}/{n}.png"))
    });
    let mut q = m.lock().unwrap();
    assert!(q.add_batch(pages.into(), None)?.is_empty());
    let first = q.jobs[0].clone();
    drop(q);
    let err = manager::run(&m, &first, 1).unwrap_err();
    assert!(format!("{err:#}").contains("503"), "{err:#}");
    assert!(direct::retry_delay(&err, 0).is_some());
    let mut retry = m.lock().unwrap().jobs[0].clone();
    retry.retries = 1;
    let (name, _, folder, _) = manager::run(&m, &retry, 1)?;
    worker.join().unwrap()?;
    let pdf = fs::read(folder.join(name))?;
    assert!(String::from_utf8_lossy(&pdf).contains("/Count 3"));
    assert!(!first.work().exists());
    Ok(())
}

#[test]
#[ignore = "Local HTTP server with generated images"]
fn download_three_webp_one_jpg() -> Result<()> {
    use std::time::{Duration, Instant};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let server = Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?;
    let addr = server.server_addr();
    let img = image::RgbImage::from_pixel(26, 18, image::Rgb([10, 20, 30]));
    let encode = |f| -> Result<Vec<u8>> {
        let mut bytes = std::io::Cursor::new(vec![]);
        img.write_to(&mut bytes, f)?;
        Ok(bytes.into_inner())
    };
    let webp = encode(image::ImageFormat::WebP)?;
    let original = encode(image::ImageFormat::Jpeg)?;
    let jpg = original.clone();
    thread::spawn(move || {
        for _ in 0..4 {
            let Some(req) = server.recv_timeout(Duration::from_secs(12)).unwrap() else {
                break;
            };
            let body = if req.url().ends_with(".jpg") {
                &jpg
            } else {
                &webp
            };
            req.respond(Response::from_data(body.clone())).unwrap();
        }
    });
    {
        let mut q = m.lock().unwrap();
        q.settings.check_updates = false;
        q.settings.notify = false;
        let files = ["a.webp", "b.webp", "c.webp", "d.jpg"].map(|file| Input {
            convert: Jpg,
            ..input(&format!("http://{addr}/{file}"))
        });
        assert!(q.add_batch(files.into(), None)?.is_empty());
    }
    manager::schedule(m.clone());
    let start = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(100));
        let mut q = m.lock().unwrap();
        if q.jobs.iter().all(|j| j.status == Status::Done)
            || start.elapsed() > Duration::from_secs(20)
        {
            q.closing = true;
            for j in &q.jobs {
                assert_eq!(j.status, Status::Done, "{}", j.error);
                assert!(j.completed_at.is_some() && j.has_file_stamp() && j.converting.is_none());
                let path = j.folder.join(&j.name);
                assert_eq!(path.extension().unwrap(), "jpg");
                assert_eq!(image::image_dimensions(&path)?, (26, 18));
                assert_eq!(path.metadata()?.len(), j.bytes);
                if j.name == "d.jpg" {
                    assert_eq!(fs::read(path)?, original);
                }
            }
            break;
        }
    }
    Ok(())
}

#[test]
#[ignore = "Local FFmpeg and FFprobe binaries"]
fn truncated_media_fixture_is_not_published() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let clip = tmp.0.join("damaged.mkv");
    assert!(
        Command::new(media::bin().join("ffmpeg.exe"))
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=128x80:r=24:d=6",
                "-c:v",
                "mpeg4"
            ])
            .arg(&clip)
            .status()?
            .success()
    );
    let original = fs::read(&clip)?;
    let cut = &original[..original.len() / 2];
    fs::write(&clip, cut)?;
    let mut q = m.lock().unwrap();
    q.add(local(clip.clone(), Mp4))?;
    let j = q.jobs[0].clone();
    drop(q);
    let dest = j.folder.join(&j.name);
    assert!(manager::run(&m, &j, 1).is_err());
    assert!(!dest.exists());
    assert_eq!(fs::read(&clip)?, cut);
    assert!(fs::read_dir(j.work())?.next().is_none());
    fs::write(&clip, original)?;
    manager::run(&m, &j, 1)?;
    assert!(dest.is_file());
    Ok(())
}

#[test]
#[ignore = "Local FFmpeg and FFprobe binaries"]
fn short_soundtrack_media_fixture() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let clip = tmp.0.join("short-audio.mp4");
    assert!(
        Command::new(media::bin().join("ffmpeg.exe"))
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=128x80:r=12:d=4",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=d=1",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac"
            ])
            .arg(&clip)
            .status()?
            .success()
    );
    let mut q = m.lock().unwrap();
    q.add(local(clip, Wav))?;
    let j = q.jobs[0].clone();
    drop(q);
    let (name, len, _, _) = manager::run(&m, &j, 1)?;
    assert_eq!(name, "short-audio.wav");
    assert!(len > 0);
    Ok(())
}

#[test]
#[ignore = "Local FFmpeg and FFprobe binaries"]
fn convert_media_fixture() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let clip = tmp.0.join("clip.mkv");
    assert!(
        Command::new(media::bin().join("ffmpeg.exe"))
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=128x80:r=12",
                "-f",
                "lavfi",
                "-i",
                "anullsrc",
                "-t",
                "1",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac"
            ])
            .arg(&clip)
            .status()?
            .success()
    );
    for target in [Mp4, Mp3, Wav, M4a, Gif, Compress] {
        let mut q = m.lock().unwrap();
        q.add(local(clip.clone(), target))?;
        let j = q.jobs.remove(0);
        drop(q);
        let (name, len, folder, _) = manager::run(&m, &j, 1).with_context(|| target.label())?;
        let file = folder.join(name);
        assert!(
            len > 0
                && Command::new(media::bin().join("ffprobe.exe"))
                    .args(["-v", "error"])
                    .arg(&file)
                    .status()?
                    .success()
        );
        if target == Mp4 {
            let mut q = m.lock().unwrap();
            q.add(local(file.clone(), Mp3))?;
            let job = q.jobs.remove(0);
            drop(q);
            let (name, len, output, _) = manager::run(&m, &job, 1)?;
            assert!(name.ends_with(".mp3") && len > 0);
            fs::remove_file(output.join(name))?;
        }
        fs::remove_file(file)?;
    }
    let src = tmp.0.join("photo.webp");
    image::RgbImage::from_pixel(32, 32, image::Rgb([150, 120, 210])).save(&src)?;
    let before = fs::read(&src)?;
    let mut q = m.lock().unwrap();
    q.add(Input {
        custom_folder: Some(tmp.0.clone()),
        ..local(src.clone(), Compress)
    })?;
    let job = q.jobs.remove(0);
    drop(q);
    let (name, _, folder, _) = manager::run(&m, &job, 1)?;
    assert_eq!(name, "photo (1).webp");
    assert_eq!(fs::read(&src)?, before);
    assert_eq!(image::image_dimensions(folder.join(name))?, (32, 32));
    Ok(())
}
