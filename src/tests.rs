use super::*;
use crate::manager::{clean_name, is_media, parse_url};
use std::path::PathBuf;
use uuid::Uuid;
struct Sandbox(PathBuf);
mod browser_session;
mod conversion;
mod review;
mod timing;

#[test]
#[ignore = "egui only, 5000 generated records, no native drawing"]
fn history_frame_time() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        q.add(input("https://example.org/test.zip"))?;
        let template = q.jobs.pop().unwrap();
        for i in 0..5000 {
            let mut j = template.clone();
            j.id = Uuid::new_v4().to_string();
            j.name = format!("Tài liệu thử nghiệm {i:04}.zip");
            j.url = format!("https://example.org/test-{i}.zip");
            j.status = Status::Done;
            j.parts = vec![crate::manager::Part::default(); 16];
            q.jobs.push(j);
        }
    }
    let ctx = egui::Context::default();
    let mut app = ui::Desktop::new(&ctx, m, true);
    let mut samples = Vec::new();
    for i in 0..45 {
        let start = std::time::Instant::now();
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1160., 740.),
                )),
                ..Default::default()
            },
            |ui| app.frame(ui),
        );
        let elapsed = start.elapsed();
        assert!(!output.shapes.is_empty());
        if i >= 5 {
            samples.push(elapsed);
        }
    }
    samples.sort();
    println!(
        "{} egui 5000 rows, n=40, median={:?} p95={:?}",
        crate::update::VERSION,
        (samples[19] + samples[20]) / 2,
        samples[37]
    );
    Ok(())
}
impl Sandbox {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("sudm-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
    fn queue(&self) -> Shared {
        let m = Manager::load(self.0.join("test.json")).unwrap();
        m.lock().unwrap().settings.folder = self.0.clone();
        m
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn input(url: &str) -> Input {
    Input {
        url: url.into(),
        mode: "auto".into(),
        ..Default::default()
    }
}

#[test]
fn activity_and_pairing_display() -> Result<()> {
    use egui::{Event, Modifiers, PointerButton, pos2};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let token = {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        q.add(input("https://example.org/film.MP4"))?;
        let job = &mut q.jobs[0];
        job.status = Status::Running;
        job.bytes = 1024;
        job.total = 62464;
        job.speed = 1024;
        q.trace.values[59] = 1024;
        q.token.clone()
    };
    let ctx = egui::Context::default();
    let mut app = ui::Desktop::new(&ctx, m.clone(), true);
    let mut frame = |events| {
        let out = ctx.run_ui(
            egui::RawInput {
                focused: true,
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1160., 740.),
                )),
                ..Default::default()
            },
            |ui| app.frame(ui),
        );
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("|")
    };
    frame(vec![]);
    let labels = frame(vec![]);
    assert!(labels.contains("Còn khoảng 00:01:00") && labels.contains("Thu gọn"));
    assert!(labels.contains("Đỉnh 60 giây · 1.0 KB/s"));
    let labels = frame(vec![Event::PointerMoved(pos2(851., 686.))]);
    assert!(labels.contains("Mẫu gần nhất · 1.0 KB/s"));
    m.lock().unwrap().jobs[0].speed = 0;
    let pos = pos2(93., 670.);
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(pos), button(true)]);
    frame(vec![button(false)]);
    let labels = frame(vec![]);
    assert!(!labels.contains("Còn khoảng"));
    assert!(labels.contains("Sao chép mã"));
    assert!(!labels.contains(&token));
    Ok(())
}
#[test]
fn priority_fifo_hold_and_queue_upgrade() -> Result<()> {
    use crate::manager::Priority::*;
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    for (n, p) in [Low, Normal, High, High, High, High]
        .into_iter()
        .enumerate()
    {
        let mut item = input(&format!("https://example.org/{n}.zip"));
        item.priority = p;
        item.hold = n == 4;
        item.limit_kib = 64;
        q.add(item)?;
    }
    let now = std::time::Instant::now();
    q.jobs[0].retry_at = Some(now + std::time::Duration::from_secs(2));
    assert_eq!(q.jobs[1].status, Status::Paused);
    for n in [2, 3, 1, 0] {
        let next = q.next_ready(now).unwrap();
        assert_eq!(next.name, format!("{n}.zip"));
        next.status = Status::Running;
    }
    assert!(q.next_ready(now).is_none());
    let id = q.jobs[1].id.clone();
    q.action("resume", &id)?;
    assert_eq!(q.next_ready(now).unwrap().id, id);
    q.tune(&id, Low, 99)?;
    let mut settings = q.settings.clone();
    settings.limit_kib = 888;
    q.configure(settings)?;
    drop(q);
    let path = tmp.0.join("test.json");
    let m = Manager::load(path.clone())?;
    let q = m.lock().unwrap();
    assert_eq!(q.settings.limit_kib, 888);
    assert_eq!((q.jobs[1].priority, q.jobs[1].limit_kib), (Low, 99));
    let mut old = serde_json::to_value(&*q)?;
    old["settings"].as_object_mut().unwrap().remove("limit_kib");
    for item in old["jobs"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("priority");
        item.as_object_mut().unwrap().remove("limit_kib");
    }
    fs::write(&path, serde_json::to_vec(&old)?)?;
    let old = Manager::load(path)?;
    let queue = old.lock().unwrap();
    assert_eq!(queue.settings.limit_kib, 0);
    assert!(
        queue
            .jobs
            .iter()
            .all(|j| j.priority == Normal && j.limit_kib == 0 && j.status == Status::Paused)
    );
    Ok(())
}

#[test]
fn bandwidth_shared_across_jobs_and_lanes() -> Result<()> {
    use std::{io::Read, time::Instant};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/a.zip"))?;
    q.add(input("https://example.org/b.zip"))?;
    let jobs = q.jobs.clone();
    let mut settings = q.settings.clone();
    for (files, global, local) in [(2, 256, 0), (1, 512, 128)] {
        settings.limit_kib = global;
        q.configure(settings.clone())?;
        q.tune(&jobs[0].id, jobs[0].priority, local)?;
        let start = Instant::now();
        thread::scope(|s| {
            for j in jobs.iter().take(files) {
                for _ in 0..4 {
                    s.spawn(move || {
                        let data = vec![73; 32 * 1024];
                        let mut out = vec![];
                        j.paced(data.as_slice()).read_to_end(&mut out).unwrap();
                        assert_eq!(out, data);
                    });
                }
            }
        });
        let seconds = start.elapsed().as_secs_f64();
        println!(
            "{files} files x 4 readers, global {global}, local {local}, measured {:.1} KiB/s",
            files as f64 * 128. / seconds
        );
        assert!((0.90..5.).contains(&seconds));
    }
    Ok(())
}

#[test]
fn bandwidth_live_edit_pause_and_media() -> Result<()> {
    use std::{io::Read, time::Duration};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let jobs = {
        let mut q = m.lock().unwrap();
        let mut settings = q.settings.clone();
        settings.limit_kib = 300;
        settings.parallel = 3;
        q.configure(settings)?;
        for n in 0..3 {
            let mut item = input(&format!("https://example.org/{n}.m3u8"));
            item.limit_kib = if n == 1 { 50 } else { 0 };
            q.add(item)?;
        }
        q.jobs.clone()
    };
    let a = jobs[0].reserve_stream(&m);
    let b = jobs[1].reserve_stream(&m);
    assert_eq!((a.rate, b.rate), (100 * 1024, 50 * 1024));
    let c = jobs[2].reserve_stream(&m);
    assert_eq!(c.rate, 150 * 1024);
    drop((b, c));
    let j = &jobs[0];
    let mut q = m.lock().unwrap();
    let mut settings = q.settings.clone();
    settings.parallel = 4;
    assert!(q.configure(settings.clone()).is_err());
    settings.parallel = 3;
    settings.limit_kib = 0;
    assert!(q.configure(settings.clone()).is_err());
    assert!(q.tune(&j.id, j.priority, 1).is_err());
    drop(q);
    drop(a);
    let mut q = m.lock().unwrap();
    q.configure(settings)?;
    for cancel in [false, true] {
        q.jobs[0].status = Status::Running;
        q.tune(&j.id, j.priority, 1)?;
        let reader = j.clone();
        let t = thread::spawn(move || reader.paced(&[0; 32768][..]).read_exact(&mut [0; 32768]));
        thread::sleep(Duration::from_millis(50));
        assert!(!t.is_finished());
        if cancel {
            q.action("pause", &j.id)?;
        } else {
            q.tune(&j.id, j.priority, 0)?;
        }
        assert_eq!(t.join().unwrap().is_err(), cancel);
    }
    Ok(())
}

#[test]
fn desktop_bulk_and_bandwidth() -> Result<()> {
    use egui::{Event, Modifiers, PointerButton};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let ctx = egui::Context::default();
    let mut app = ui::Desktop::new(&ctx, m.clone(), true);
    let mut frame = |events| {
        let out = ctx.run_ui(
            egui::RawInput {
                focused: true,
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(880., 565.),
                )),
                ..Default::default()
            },
            |ui| app.frame(ui),
        );
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5))
                }
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    macro_rules! click {
        ($label:expr) => {{
            frame(vec![]);
            let labels = frame(vec![]);
            let pos = labels[$label];
            assert!(pos.x < 880. && pos.y < 565.);
            let button = |pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), button(true)]);
            frame(vec![button(false)]);
        }};
    }
    click!("Giới hạn");
    click!("2 MiB/s");
    click!("Áp dụng");
    assert_eq!(m.lock().unwrap().settings.limit_kib, 2048);
    click!("Thêm nhiều liên kết");
    frame(vec![]);
    frame(vec![]);
    frame(vec![Event::Paste("https://example.org/a.zip\nhttps://EXAMPLE.ORG/a.zip#x\nfile:///tmp\nhttps://example.org/b.jpg".into())]);
    assert!(frame(vec![]).contains_key("2 mới  ·  1 trùng  ·  1 không hợp lệ"));
    click!("a.zip");
    frame(vec![]);
    frame(vec![Event::Paste("Bộ ảnh".into())]);
    frame(vec![Event::Key {
        key: egui::Key::Enter,
        pressed: true,
        physical_key: None,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(frame(vec![]).contains_key("Bộ ảnh.zip"));
    click!("Đánh số từ 001");
    assert!(!frame(vec![]).contains_key("Cao"));
    click!("Cài đặt nâng cao");
    for _ in 0..12 {
        frame(vec![]);
    }
    click!("16");
    click!("Cao");
    click!("Cài đặt nâng cao");
    for _ in 0..12 {
        frame(vec![]);
    }
    click!("Xếp hàng để tải sau · Chờ bấm Tiếp tục");
    click!("Xếp hàng");
    let q = m.lock().unwrap();
    assert_eq!(q.jobs.len(), 2);
    assert!(q.jobs.iter().all(|j| j.status == Status::Paused
        && j.priority == crate::manager::Priority::High
        && j.lane_limit == Some(16)));
    assert_eq!(q.jobs[1].output_name("a.zip"), "001.zip");
    assert_eq!(q.jobs[0].output_name("b.jpg"), "002.jpg");
    drop(q);
    click!("002");
    click!("Ưu tiên và tốc độ");
    click!("Thấp");
    click!("Lưu thay đổi");
    assert_eq!(
        m.lock().unwrap().jobs[0].priority,
        crate::manager::Priority::Low
    );
    Ok(())
}
#[test]
fn windows_names_stay_valid_after_shortening() {
    let long = format!("{}.zip", "🎞".repeat(130));
    let name = clean_name(&long);
    assert!(name.ends_with(".zip"));
    assert!(name.encode_utf16().count() + " (9999)".len() <= 255);
    let long = format!("{} .more_than_sixteen_chars", "a".repeat(129));
    let name = clean_name(&long);
    assert!(!name.ends_with(['.', ' ']));
    assert_eq!(clean_name(&name), name);
    let reserved = clean_name(&format!("CON.{}.txt", "z".repeat(150)));
    assert!(reserved.starts_with("_CON.") && reserved.ends_with(".txt"));
    assert_eq!(clean_name(&reserved), reserved);
    assert_eq!(clean_name("COMA.txt"), "COMA.txt");
    assert_eq!(clean_name("LPT1.txt"), "_LPT1.txt");
}

#[test]
fn modes_and_paths() {
    for u in [
        "file:///C:/test",
        "javascript:void(0)",
        "http://a:b@example.com",
        "data:text/html,hi",
    ] {
        assert!(parse_url(u).is_err())
    }
    for u in [
        "https://youtu.be/123",
        "https://www.facebook.com/reel/123",
        "https://vt.tiktok.com/a",
        "https://v.douyin.com/-Example/",
        "https://www.douyin.com/user/demo?modal_id=123",
        "https://test.org/foo.M3U8?a=1",
        "https://test.org/export/video.m3u8",
        "https://test.org/a.mpd",
    ] {
        assert!(is_media(&parse_url(u).unwrap()))
    }
    assert!(!is_media(
        &parse_url("https://notyoutube.com/file.jpg").unwrap()
    ));
    assert_eq!(clean_name("CON.txt"), "_CON.txt");
    assert_eq!(clean_name("..\\..\\a.jpg"), "_.._a.jpg");
    assert_eq!(clean_name(".."), "download");
}
#[test]
fn documents_never_fall_back_to_web_video() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    for link in [
        "https://www.facebook.com/groups/insights/export_page_insights_file/?export_run_id=1",
        "https://example.org/export?id=2",
        "https://www.facebook.com/report.XLSX",
    ] {
        q.add(input(link))?;
    }
    let mut file = input("https://www.facebook.com/download?id=3");
    file.filename = "Report.xlsx".into();
    q.add(file)?;
    let mut browser = input("https://example.org/opaque");
    browser.media_hint = Some(false);
    q.add(browser)?;
    assert!(q.jobs.iter().all(|j| !j.media && !j.auto_mode));
    q.add(input("https://example.org/player"))?;
    assert!(q.jobs[0].auto_mode);
    Ok(())
}
#[test]
fn download_time_survives_pause_and_reload() -> Result<()> {
    use std::time::{Duration, Instant};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/test.zip"))?;
    let start = Instant::now();
    let j = &mut q.jobs[0];
    assert_eq!(j.elapsed(), None);
    j.start_timer(start);
    j.stop_timer(start + Duration::from_millis(1750));
    j.stop_timer(start + Duration::from_secs(10));
    q.action("pause", "")?;
    let reloaded = tmp.queue();
    let mut q = reloaded.lock().unwrap();
    q.action("resume", "")?;
    let j = &mut q.jobs[0];
    assert!(j.completed_at.is_none());
    assert_eq!(j.elapsed(), Some(Duration::from_millis(1750)));
    let resume = start + Duration::from_secs(90);
    j.start_timer(resume);
    j.stop_timer(resume + Duration::from_millis(1250));
    j.status = Status::Done;
    j.completed_at = Some(manager::Completion {
        time: "14:08:55".into(),
        date: "29/12/2026".into(),
    });
    q.save()?;
    let finished = tmp.queue();
    let q = finished.lock().unwrap();
    let j = &q.jobs[0];
    assert_eq!(j.elapsed(), Some(Duration::from_secs(3)));
    let at = j.completed_at.as_ref().unwrap();
    assert_eq!(at.time, "14:08:55");
    assert_eq!(at.date, "29/12/2026");
    Ok(())
}

#[test]
fn download_times_in_table() -> Result<()> {
    use std::time::{Duration, Instant};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        for (name, status, seconds) in [
            ("Tai-lieu.pdf", Status::Done, None),
            ("Huong-dan.zip", Status::Paused, Some(19)),
            ("Chuyen-di.mp4", Status::Done, Some(3723)),
            ("Video-4K.mp4", Status::Running, Some(46)),
        ] {
            q.add(input(&format!("https://example.org/{name}")))?;
            let j = &mut q.jobs[0];
            j.status = status;
            j.total = 1536 << 20;
            j.bytes = if j.status == Status::Done {
                j.total
            } else {
                j.total / 3
            };
            if j.status == Status::Running {
                j.speed = 33554432;
            }
            if let Some(s) = seconds {
                let start = Instant::now();
                j.start_timer(start);
                j.stop_timer(start + Duration::from_secs(s));
                if j.status == Status::Done {
                    j.completed_at = Some(manager::Completion {
                        time: "14:08:55".into(),
                        date: "29/12/2026".into(),
                    });
                }
            }
        }
        q.pending = None;
    }
    for width in [880, 1160] {
        let ctx = egui::Context::default();
        let mut app = ui::Desktop::new(&ctx, m.clone(), true);
        let mut frame = || {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width as f32, 565.),
                    )),
                    ..Default::default()
                },
                |ui| app.frame(ui),
            )
        };
        let _ = frame();
        let output = frame();
        let labels = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>();
        for expected in ["Thời gian tải", "01:02:03", "00:00:19", "00:00:46", "—"] {
            assert!(labels.contains(&expected), "{width} {expected} {labels:?}");
        }
        for value in ["Hoàn tất lúc", "14:08:55", "29/12/2026"] {
            assert_eq!(labels.contains(&value), width >= 1000);
        }
    }
    Ok(())
}
#[test]
fn persistence_and_control() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let link = "https://example.org/ảnh.png";
    let mut q = m.lock().unwrap();
    q.add(input(link))?;
    assert!(q.add(input(link)).is_err());
    let token = q.token.clone();
    q.action("rotate", "")?;
    assert_ne!(q.token, token);
    q.action("pause", "")?;
    assert_eq!(q.jobs[0].status, Status::Paused);
    q.action("resume", "")?;
    assert_eq!(q.jobs[0].status, Status::Queued);
    let reloaded = tmp.queue();
    let mut q = reloaded.lock().unwrap();
    assert_eq!(q.jobs[0].status, Status::Paused);
    let id = q.jobs[0].id.clone();
    q.remove(&id, false)?;
    assert!(q.jobs.is_empty());
    Ok(())
}
#[test]
fn remove_one_completed_job_only_deletes_on_opt_in() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    for name in ["keep.bin", "delete.bin", "history.bin"] {
        q.add(input(&format!("https://example.org/{name}")))?;
        let job = &mut q.jobs[0];
        job.status = Status::Done;
        job.folder = tmp.0.clone();
        job.bytes = 4;
        fs::write(job.folder.join(&job.name), b"data")?;
        job.record_file();
        assert!(job.has_file_stamp());
    }
    q.save()?;
    let reloaded = tmp.queue();
    let mut q = reloaded.lock().unwrap();
    let keep = q.jobs[2].id.clone();
    let delete = q.jobs[1].id.clone();
    q.remove(&keep, false)?;
    q.remove(&delete, true)?;
    assert_eq!(fs::read(tmp.0.join("keep.bin"))?, b"data");
    assert!(!tmp.0.join("delete.bin").exists());
    assert_eq!(tmp.queue().lock().unwrap().jobs.len(), 1);
    q.action("clear", "")?;
    assert_eq!(fs::read(tmp.0.join("history.bin"))?, b"data");
    assert!(tmp.queue().lock().unwrap().jobs.is_empty());
    Ok(())
}
#[test]
fn removal_refuses_wrong_file_and_preserves_job_on_error() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/demo.bin"))?;
    let id = q.jobs[0].id.clone();
    let path = tmp.0.join("demo.bin");
    q.jobs[0].folder = tmp.0.clone();
    q.jobs[0].bytes = 4;
    fs::write(&path, b"data")?;
    assert!(q.remove(&id, true).is_err());
    q.jobs[0].status = Status::Done;
    q.jobs[0].record_file();
    q.save()?;
    fs::create_dir(tmp.0.join("test.tmp"))?;
    assert!(q.remove(&id, true).is_err());
    fs::remove_dir(tmp.0.join("test.tmp"))?;
    assert_eq!(fs::read(&path)?, b"data");
    fs::rename(&path, tmp.0.join("moved.bin"))?;
    assert!(q.remove(&id, true).is_err());
    fs::write(&path, b"fake")?;
    assert!(q.remove(&id, true).is_err());
    assert_eq!(fs::read(&path)?, b"fake");
    assert_eq!(q.jobs.len(), 1);
    assert_eq!(tmp.queue().lock().unwrap().jobs.len(), 1);
    q.jobs[0].name = "../demo.bin".into();
    assert!(q.remove(&id, true).is_err());
    q.remove(&id, false)?;
    assert_eq!(fs::read(&path)?, b"fake");
    Ok(())
}
#[test]
fn resume_does_not_start_jobs_when_save_fails() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/paused"))?;
    q.action("pause", "")?;
    q.add(input("https://example.org/failed"))?;
    q.jobs[0].status = Status::Error;
    q.jobs[0].error = "HTTP 503".into();
    q.save()?;
    fs::create_dir(tmp.0.join("test.tmp"))?;
    assert!(q.action("resume", "").is_err());
    assert!(q.next_ready(std::time::Instant::now()).is_none());
    assert_eq!(q.jobs[0].status, Status::Error);
    assert_eq!(q.jobs[0].error, "HTTP 503");
    assert_eq!(q.jobs[1].status, Status::Paused);
    fs::remove_dir(tmp.0.join("test.tmp"))?;
    q.action("resume", "")?;
    assert!(
        q.jobs
            .iter()
            .all(|j| j.status == Status::Queued && j.error.is_empty())
    );
    Ok(())
}

#[test]
fn clear_history_restores_order_when_save_fails() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    for i in 0..5 {
        q.add(input(&format!("https://example.org/{i}.bin")))?;
        if i % 2 == 0 {
            q.jobs[0].status = Status::Done;
        }
    }
    q.save()?;
    fs::create_dir(tmp.0.join("test.tmp"))?;
    assert!(q.action("clear", "").is_err());
    let names = |q: &Manager| q.jobs.iter().map(|j| j.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&q), ["4.bin", "3.bin", "2.bin", "1.bin", "0.bin"]);
    fs::remove_dir(tmp.0.join("test.tmp"))?;
    q.action("clear", "")?;
    assert_eq!(names(&tmp.queue().lock().unwrap()), ["3.bin", "1.bin"]);
    Ok(())
}

#[test]
fn failed_pairing_rotation_keeps_current_connection() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    let old = q.token.clone();
    q.extension_version = Some(update::VERSION.into());
    fs::create_dir(tmp.0.join("test.tmp"))?;
    assert!(q.action("rotate", "").is_err());
    assert!(q.token == old);
    assert_eq!(q.extension_version.as_deref(), Some(update::VERSION));
    fs::remove_dir(tmp.0.join("test.tmp"))?;
    q.action("rotate", "")?;
    assert!(q.token != old && q.extension_version.is_none());
    assert!(tmp.queue().lock().unwrap().token == q.token);
    Ok(())
}

#[test]
fn batch_save_failure_rolls_back_only_new_jobs() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/kept"))?;
    let id = q.jobs[0].id.clone();
    fs::create_dir(tmp.0.join("test.tmp"))?;
    assert!(
        q.add_batch(
            vec![input("https://example.org/new"), input("file:///bad")],
            None
        )
        .is_err()
    );
    assert_eq!(q.jobs.len(), 1);
    assert_eq!(q.jobs[0].id, id);
    fs::remove_dir(tmp.0.join("test.tmp"))?;
    assert_eq!(tmp.queue().lock().unwrap().jobs[0].id, id);
    Ok(())
}
#[test]
fn paired_status_tracks_extension_version() {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let token = m.lock().unwrap().token.clone();
    for (auth, version) in [
        ("bad", "0.2.7"),
        (token.as_str(), ""),
        (token.as_str(), update::VERSION),
    ] {
        let mut req = tiny_http::TestRequest::new()
            .with_method(Method::Get)
            .with_path("/status")
            .with_header(tiny_http::Header::from_bytes("host", ADDRESS).unwrap())
            .with_header(tiny_http::Header::from_bytes("x-sudm-token", auth).unwrap())
            .with_header(tiny_http::Header::from_bytes("x-sudm-version", version).unwrap())
            .into();
        let response = request(&mut req, &m);
        let mut q = m.lock().unwrap();
        if auth == "bad" {
            assert_eq!(response.0, 403);
            assert!(q.extension_version.is_none());
        } else {
            assert_eq!(response, (200, format!("SuDM {}", update::VERSION)));
            assert_eq!(q.extension_version.as_deref(), Some(version));
            assert_eq!(
                !std::mem::take(&mut q.warning).is_empty(),
                version.is_empty()
            );
        }
    }
    let mut q = m.lock().unwrap();
    q.action("rotate", "").unwrap();
    assert!(q.extension_version.is_none());
    assert!(q.token != token);
}
fn mock_update(m: &Shared) {
    let mut m = m.lock().unwrap();
    let u = &mut m.updates;
    let mut next = semver::Version::parse(update::VERSION).unwrap();
    next.patch += 1;
    u.changes = Some((next.to_string(), "- Hiện hộp thoại cập nhật khi mở SuDM từ khay hệ thống.\n- Cho phép tạm ẩn hộp thoại đến lần bật máy sau.".into()));
    u.available = true;
    u.size = 256 * 1024 * 1024;
    u.busy = true;
    u.status = "Đang tải · 128.0 / 256.0 MB".into();
    u.progress = Some(0.45);
    m.remind_update();
}
#[test]
fn tray_restore_reminds_while_downloading_and_respects_user_settings() {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    mock_update(&m);
    let mut q = m.lock().unwrap();
    q.updates.show_dialog = false;
    q.on_tray_open();
    assert!(q.updates.show_dialog);
    assert_eq!(q.updates.progress, Some(0.45));
    assert!(q.updates.request.is_none());

    q.updates.show_dialog = false;
    q.updates.hide_dialog = true;
    q.on_tray_open();
    assert!(!q.updates.show_dialog);
    q.updates.hide_dialog = false;
    q.settings.check_updates = false;
    q.on_tray_open();
    assert!(!q.updates.show_dialog);
}

#[test]
fn update_dialog_and_toast_activation() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        q.remind_update();
        assert!(!q.updates.show_dialog);
        q.updates.available = true;
        q.settings.check_updates = false;
        q.remind_update();
        assert!(!q.updates.show_dialog);
        q.settings.check_updates = true;
    }
    mock_update(&m);
    let ctx = egui::Context::default();
    let mut app = ui::Desktop::new(&ctx, m.clone(), true);
    let mut frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(880., 565.),
                )),
                ..Default::default()
            },
            |ui| app.frame(ui),
        );
        output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5))
                }
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    frame(vec![]);
    let labels = frame(vec![]);
    assert!(labels.contains_key("45%"));
    let escape = || egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(vec![escape()]);
    assert!(!frame(vec![]).contains_key("45%"));
    m.lock().unwrap().on_tray_open();
    frame(vec![]);
    let labels = frame(vec![]);
    let toggle = "Không hiển thị lại cho đến lần bật máy sau";
    let click = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let pos = labels[toggle];
    frame(vec![egui::Event::PointerMoved(pos), click(pos, true)]);
    frame(vec![click(pos, false)]);
    assert!(shell::update_dialog_hidden());
    frame(vec![escape()]);
    m.lock().unwrap().on_tray_open();
    assert!(!frame(vec![]).contains_key("45%"));
    notice::activate_update(&m);
    assert!(std::mem::take(&mut m.lock().unwrap().updates.focus));
    frame(vec![]);
    let labels = frame(vec![]);
    assert!(labels.contains_key("45%"));
    let pos = labels[toggle];
    frame(vec![egui::Event::PointerMoved(pos), click(pos, true)]);
    frame(vec![click(pos, false)]);
    assert!(!shell::update_dialog_hidden());
    let pos = labels["Cập nhật và mở lại"];
    frame(vec![egui::Event::PointerMoved(pos), click(pos, true)]);
    frame(vec![click(pos, false)]);
    {
        let mut q = m.lock().unwrap();
        assert!(q.updates.restart && !q.updates.can_restart(false));
        assert!(q.updates.request.is_none());
        q.prompt(vec![input("https://example.org/pending")])?;
        assert!(q.update_blocked());
        q.prompts.clear();
        q.add(input("https://example.org/waiting"))?;
        assert!(q.update_blocked());
    }
    frame(vec![escape()]);
    assert!(!m.lock().unwrap().updates.restart);
    Ok(())
}
#[test]
#[ignore = "Windows preview with simulated notification activation"]
fn native_update_dialog() -> Result<()> {
    if std::env::var("SUDM_PREVIEW_UPDATE").as_deref() != Ok("1") {
        return Ok(());
    }
    let tmp = Sandbox::new();
    let m = tmp.queue();
    mock_update(&m);
    let shared = m.clone();
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_secs(3));
        notice::activate_update(&shared);
    });
    native::run(m, true)
}
#[test]
fn recovery_dialog_checks_before_replacing() -> Result<()> {
    use egui::{Event, Modifiers, PointerButton};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let old = "https://example.org/file.zip";
    let next = "https://example.org/fresh.zip";
    {
        let mut q = m.lock().unwrap();
        let mut item = input(old);
        item.source_page = Some("https://example.org/list".into());
        q.add(item)?;
        q.jobs[0].status = Status::Error;
        q.jobs[0].error = "HTTP 403".into();
        q.jobs[0].resumable = Some(true);
        q.pending = Some(q.jobs[0].id.clone());
    }
    let ctx = egui::Context::default();
    let mut app = ui::Desktop::new(&ctx, m.clone(), true);
    let mut frame = |events| {
        let raw = egui::RawInput {
            focused: true,
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(880., 565.),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(raw, |ui| app.frame(ui));
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5))
                }
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let click = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![]);
    frame(vec![]);
    let labels = frame(vec![]);
    assert!(labels.contains_key("Mở trang nguồn") && labels.contains_key("Đổi nơi lưu"));
    let pos = labels["Thay liên kết"];
    frame(vec![Event::PointerMoved(pos), click(pos, true)]);
    frame(vec![click(pos, false)]);
    frame(vec![Event::Paste(next.into())]);
    let labels = frame(vec![]);
    assert!(!labels.contains_key("Tiếp tục") && !labels.keys().any(|s| s.contains("fresh.zip")));
    let pos = labels["Kiểm tra và tiếp tục"];
    frame(vec![Event::PointerMoved(pos), click(pos, true)]);
    frame(vec![click(pos, false)]);
    let q = m.lock().unwrap();
    assert_eq!(q.jobs[0].url, old);
    assert_eq!(q.jobs[0].replacement.as_deref(), Some(next));
    assert_eq!(q.jobs[0].status, Status::Queued);
    assert!(!fs::read_to_string(tmp.0.join("test.json"))?.contains(next));
    Ok(())
}
#[test]
fn desktop_add_link_and_open_progress() -> Result<()> {
    use egui::{Context, Event, Key, Modifiers, RawInput};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let ctx = Context::default();
    let mut app = ui::Desktop::new(&ctx, m.clone(), true);
    let mut frame = |events, modifiers| {
        let raw = RawInput {
            focused: true,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1160., 740.),
            )),
            events,
            modifiers,
            ..Default::default()
        };
        ctx.run_ui(raw, |ui| app.frame(ui))
    };
    let key = |key, modifiers| Event::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
        physical_key: None,
    };
    let none = Modifiers::NONE;
    frame(vec![], none);
    frame(vec![key(Key::N, Modifiers::CTRL)], Modifiers::CTRL);
    frame(vec![], none);
    frame(
        vec![Event::Paste("https://example.org/photo.jpg".into())],
        none,
    );
    frame(vec![key(Key::Enter, none)], none);
    frame(vec![], none);
    let output = frame(vec![], none);
    let q = m.lock().unwrap();
    assert_eq!(q.jobs.len(), 1);
    assert_eq!(q.jobs[0].folder, tmp.0.join("Pictures"));
    assert_eq!(q.jobs[0].lane_limit, Some(8));
    assert!(q.pending.is_none());
    assert!(
        output.shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="Chi tiết lượt tải")
        )
    );
    Ok(())
}
#[test]
#[ignore = "Manual Windows smoke test, set SUDM_PREVIEW_DIALOG=1 to display"]
fn native_browser_dialog() -> Result<()> {
    if std::env::var("SUDM_PREVIEW_DIALOG").as_deref() != Ok("1") {
        return Ok(());
    }
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.settings.folder = PathBuf::from(r"D:\Downloads");
    if std::env::var_os("SUDM_PREVIEW_SESSION").is_some() {
        drop(q);
        let body = r#"{"url":"https://example.org/archive.zip","mode":"direct","size":44469646}"#;
        assert_eq!(browser::prompt(&m, body).0, 202);
        return native::run(m, true);
    }
    let mut demo = input("https://cdn.example.org/42");
    demo.filename = "Khám phá Đà Nẵng · 4K.mkv".into();
    demo.size = 845_509_827;
    demo.mode = "direct".into();
    if std::env::var_os("SUDM_PREVIEW_BATCH").is_some() {
        let mut items = vec![demo];
        for i in 1..=8 {
            items.push(Input {
                filename: format!(
                    "Đà Nẵng ngày trở lại · Hoàng hôn trên bán đảo Sơn Trà {i:02}.webp"
                ),
                size: 1234567,
                ..input(&format!("https://example.org/{i}.webp"))
            });
        }
        q.prompt(items)?;
    } else {
        q.prompt(vec![demo])?;
    }
    drop(q);
    native::run(m, true)
}
#[test]
fn gallery_prompts_are_bounded() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    assert!(q.prompt(vec![]).is_err());
    assert!(q.prompt(vec![input("file:///bad")]).is_err());
    assert!(q.prompts.is_empty());
    for n in 0..128 {
        q.prompt(vec![input(&format!("https://example.org/{n}.jpg"))])?;
    }
    assert!(
        q.prompt(vec![input("https://example.org/extra.jpg")])
            .is_err()
    );
    assert_eq!(q.prompts.len(), 128);
    Ok(())
}
#[test]
fn batch_keeps_valid_files_and_reports_each_rejection() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    let existing = input("https://example.org/existing.jpg");
    q.add(existing.clone())?;
    q.pending.take();
    assert!(q.prompt(vec![existing.clone()]).is_err());
    let first = input("https://example.org/first.jpg");
    let mut bad = input("file:///private");
    bad.filename = "bad.jpg".into();
    q.prompt(vec![
        first.clone(),
        bad,
        existing,
        first,
        input("https://example.org/last.pdf"),
    ])?;
    let group = q.prompts.pop_front().unwrap();
    assert!(group[1].url.is_empty());
    let errors = q.add_batch(group, None)?;
    assert_eq!(errors.len(), 3);
    for (error, name) in errors
        .iter()
        .zip(["2. bad.jpg", "3. existing.jpg", "4. first.jpg"])
    {
        assert!(error.starts_with(name) && !error.contains("file:///"));
    }
    assert!(q.pending.is_none());
    let saved = tmp.queue();
    let saved = saved.lock().unwrap();
    assert_eq!(
        saved
            .jobs
            .iter()
            .map(|j| j.name.as_str())
            .collect::<Vec<_>>(),
        ["last.pdf", "first.jpg", "existing.jpg"]
    );
    Ok(())
}
#[test]
fn browser_prompt_uses_real_name_before_queueing() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let token = m.lock().unwrap().token.clone();
    let mut check = tiny_http::TestRequest::new()
        .with_method(Method::Get)
        .with_path("/status")
        .with_header(tiny_http::Header::from_bytes("host", ADDRESS).unwrap())
        .with_header(tiny_http::Header::from_bytes("x-sudm-token", token.as_str()).unwrap())
        .with_header(tiny_http::Header::from_bytes("x-sudm-version", update::VERSION).unwrap())
        .into();
    assert_eq!(request(&mut check, &m).0, 200);
    let mut req = tiny_http::TestRequest::new().with_method(Method::Post)
        .with_path("/prompt")
        .with_header(tiny_http::Header::from_bytes("host",ADDRESS).unwrap())
        .with_header(tiny_http::Header::from_bytes("origin","chrome-extension://test").unwrap())
        .with_header(tiny_http::Header::from_bytes("x-sudm-token",token.as_str()).unwrap())
        .with_body(r#"{"url":"https://cdn.example.org/123-456","mode":"direct","filename":"Example 01.mkv","mime":"video/x-matroska","size":10485760}"#)
        .into();
    assert_eq!(request(&mut req, &m).0, 202);
    assert!(m.lock().unwrap().foreground);
    let ctx = egui::Context::default();
    let mut app = ui::Desktop::new(&ctx, m.clone(), true);
    app.standalone = true;
    let mut frame = |events| {
        ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1160., 740.),
                )),
                ..Default::default()
            },
            |ui| app.frame(ui),
        )
    };
    frame(vec![]);
    let out = frame(vec![]);
    let labels: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"Example 01.mkv"));
    assert!(labels.contains(&"10.0 MB"));
    assert!(labels.contains(&"Tự động (đề xuất)"));
    assert!(labels.contains(&"Tự động · Video"));
    assert!(labels.iter().any(|s| s.ends_with("\\Video")));
    assert!(m.lock().unwrap().jobs.is_empty());
    frame(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    frame(vec![]);
    assert!(m.lock().unwrap().jobs.is_empty());
    let mut second = input("https://example.org/recording.mkv");
    second.mode = "direct".into();
    m.lock().unwrap().prompt(vec![second])?;
    frame(vec![]);
    let mut out = frame(vec![]);
    let click = |frame: &mut dyn FnMut(Vec<egui::Event>) -> egui::FullOutput,
                 out: &egui::FullOutput,
                 label: &str| {
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing control {label}"));
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(vec![button(false)]);
        if label == "recording.mkv" {
            frame(vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Paste("Video tự chọn.mkv".into()),
            ]);
        }
        frame(vec![])
    };
    assert!(labels.contains(&"Cài đặt nâng cao") && !labels.contains(&"Số luồng tối đa"));
    click(&mut frame, &out, "Cài đặt nâng cao");
    for _ in 0..12 {
        out = frame(vec![]);
    }
    for label in ["recording.mkv", "16", "Bắt đầu tải"] {
        out = click(&mut frame, &out, label);
    }
    let q = m.lock().unwrap();
    assert_eq!(q.jobs[0].lane_limit, Some(16));
    assert_eq!(q.jobs[0].name, "Video tự chọn.mkv");
    assert_eq!(q.settings.lanes, 8);
    assert_eq!(q.jobs[0].category, "Video");
    drop(q);
    assert_eq!(tmp.queue().lock().unwrap().jobs[0].lane_limit, Some(16));
    let body = r#"[
        {"url":"https://example.org/0.webp","mode":"direct","filename":"Một bức ảnh có tên rất dài để thử việc hiển thị đuôi tệp trên màn hình nhỏ.webp","size":204800},
        {"url":"https://example.org/1.webp"},{"url":"https://example.org/2.webp"},
        {"url":"https://example.org/3.webp"},{"url":"https://example.org/4.webp"},
        {"url":"https://example.org/5.webp"},{"url":"https://example.org/6.webp"},
        {"url":"https://example.org/7.webp"},{"url":"https://example.org/8.webp"},
        {"url":"https://example.org/9.jpg"}
    ]"#;
    let mut group = tiny_http::TestRequest::new()
        .with_method(Method::Post)
        .with_path("/prompt")
        .with_header(tiny_http::Header::from_bytes("host", ADDRESS).unwrap())
        .with_header(tiny_http::Header::from_bytes("x-sudm-token", token.as_str()).unwrap())
        .with_body(body)
        .into();
    assert_eq!(request(&mut group, &m).0, 202);
    assert_eq!(m.lock().unwrap().prompts.len(), 1);
    frame(vec![]);
    let out = frame(vec![]);
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="10 tệp đã chọn"))
    );
    let has = |out: &egui::FullOutput, name: &str| {
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==name))
    };
    assert!(has(&out, "Cài đặt nâng cao") && !has(&out, "Số luồng tối đa"));
    assert!(has(&out, "3.webp") && !has(&out, "4.webp"));
    assert!(has(&out, ".webp") && !has(&out, "Kéo thả để thêm tệp"));
    let key = |key| egui::Event::Key {
        key,
        pressed: true,
        physical_key: None,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    click(&mut frame, &out, "2.webp");
    frame(vec![egui::Event::Paste("Tên/cấm".into())]);
    let out = frame(vec![]);
    let out = click(&mut frame, &out, "Bắt đầu tải");
    assert!(has(
        &out,
        "Tên tệp không hợp lệ. Kiểm tra ký tự và độ dài (tối đa 130 ký tự)."
    ));
    assert_eq!(m.lock().unwrap().jobs.len(), 1);
    frame(vec![key(egui::Key::Escape)]);
    let out = frame(vec![]);
    assert!(has(&out, "2.webp"));
    let _ = frame(vec![]);
    let out = frame(vec![]);
    click(&mut frame, &out, "Xem thêm");
    frame(vec![]);
    let out = frame(vec![]);
    assert!(has(&out, "6.webp") && has(&out, "Thu gọn"));
    click(&mut frame, &out, "5.webp");
    frame(vec![egui::Event::Paste("Kỷ niệm 02.webp".into())]);
    frame(vec![key(egui::Key::Enter)]);
    let out = frame(vec![]);
    assert!(has(&out, "Kỷ niệm 02.webp"));
    click(&mut frame, &out, "Thu gọn");
    frame(vec![]);
    let out = frame(vec![]);
    assert!(!has(&out, "4.webp"));
    click(&mut frame, &out, "Giữ nguyên");
    let out = frame(vec![]);
    let out = click(&mut frame, &out, "JPG");
    assert!(has(&out, "Đổi 9 tệp  ·  Giữ nguyên 1 tệp"));
    click(&mut frame, &out, "1.webp");
    frame(vec![egui::Event::Paste("Ảnh số 1".into())]);
    let out = frame(vec![]);
    click(&mut frame, &out, "Bắt đầu tải");
    let q = m.lock().unwrap();
    assert!(q.prompts.is_empty() && q.pending.is_none());
    assert_eq!(q.jobs.len(), 11);
    assert_eq!(q.jobs[4].name, "Kỷ niệm 02.jpg");
    assert_eq!(q.jobs[8].name, "Ảnh số 1.jpg");
    assert_eq!(q.jobs[8].source_ext, "webp");
    assert!(
        q.jobs[..10]
            .iter()
            .all(|j| j.name.ends_with(".jpg") && j.convert == crate::convert::Target::Jpg)
    );
    assert!(
        q.jobs[..10]
            .iter()
            .all(|j| j.folder == tmp.0.join("Pictures") && !j.media)
    );
    assert_eq!(tmp.queue().lock().unwrap().jobs.len(), 11);
    drop(q);
    {
        let mut q = m.lock().unwrap();
        q.action("pause", "")?;
        assert!(q.jobs.iter().all(|j| j.status == Status::Paused));
        q.action("resume", "")?;
        assert!(q.jobs.iter().all(|j| j.status == Status::Queued));
        assert_eq!(
            q.next_ready(std::time::Instant::now()).unwrap().name,
            "Video tự chọn.mkv"
        );
    }
    m.lock().unwrap().prompt(vec![
        input("https://example.org/new.jpg"),
        input("https://example.org/1.webp"),
    ])?;
    frame(vec![]);
    let out = frame(vec![]);
    click(&mut frame, &out, "Bắt đầu tải");
    let out = frame(vec![]);
    for label in ["Đã thêm 1/2 tệp", "2. 1.webp"] {
        assert!(out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().starts_with(label))
        ));
    }
    click(&mut frame, &out, "Đóng");
    assert!(!has(&frame(vec![]), "Kết quả thêm tệp"));
    assert_eq!(m.lock().unwrap().jobs.len(), 12);
    let files = ["remove", "keep"].map(|id| Input {
        filename: format!("{id}.png"),
        size: 2500,
        ..input(&format!("https://example.org/{id}.png"))
    });
    m.lock().unwrap().prompt(files.into())?;
    frame(vec![]);
    let out = frame(vec![]);
    click(&mut frame, &out, "remove.png");
    frame(vec![egui::Event::Paste("Hủy tên này".into())]);
    let out = frame(vec![]);
    let x = icons::glyph("x").to_string();
    let out = click(&mut frame, &out, &x);
    assert!(has(&out, "remove.png") && has(&out, "keep.png"));
    click(&mut frame, &out, "keep.png");
    frame(vec![egui::Event::Paste("Tên giữ lại".into())]);
    frame(vec![key(egui::Key::Enter)]);
    let out = frame(vec![]);
    click(&mut frame, &out, &x);
    frame(vec![]);
    let out = frame(vec![]);
    assert!(has(&out, "Tên giữ lại.png") && !has(&out, "remove.png"));
    click(&mut frame, &out, "Bắt đầu tải");
    assert_eq!(m.lock().unwrap().jobs[0].name, "Tên giữ lại.png");
    let body = r#"{"url":"https://example.org/archive.zip","mode":"direct","size":44469646}"#;
    assert_eq!(browser::prompt(&m, body).0, 202);
    frame(vec![]);
    let out = frame(vec![]);
    assert!(out.shapes.iter().any(|s| matches!(&s.shape,
        egui::Shape::Text(t) if t.galley.text().contains("Giữ trình duyệt mở"))));
    click(&mut frame, &out, "Bắt đầu tải");
    let q = m.lock().unwrap();
    assert!(q.jobs[0].browser.is_some());
    assert!(!q.jobs[0].media);
    assert_eq!(q.jobs[0].total, 44469646);
    Ok(())
}
#[test]
fn custom_download_name_survives_headers_reload_and_publish() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut direct = input("https://example.org/server.bin");
    direct.custom_name = Some("Bản vẽ.pdf".into());
    let mut q = m.lock().unwrap();
    q.add(direct)?;
    q.jobs[0].set_name("server.zip".into());
    assert_eq!(q.jobs[0].name, "Bản vẽ.pdf");
    q.save()?;
    drop(q);
    let reloaded = tmp.queue();
    let mut q = reloaded.lock().unwrap();
    let j = &q.jobs[0];
    assert_eq!(j.folder, tmp.0.join("Documents"));
    fs::create_dir_all(j.work())?;
    fs::create_dir_all(&j.folder)?;
    fs::write(j.folder.join("Bản vẽ.pdf"), "old")?;
    let part = j.work().join("0");
    fs::write(&part, "new")?;
    let (name, _, _, _) = manager::finish(j, part, "server.zip", &|_, _, _| {
        Ok(manager::Decision::KeepBoth)
    })?;
    assert_eq!(name, "Bản vẽ (1).pdf");
    assert_eq!(fs::read(j.folder.join("Bản vẽ.pdf"))?, b"old");
    let mut video = input("https://example.org/embed/v/test");
    video.custom_name = Some("Kỳ nghỉ.mp4".into());
    q.add(video)?;
    let job = &mut q.jobs[0];
    assert!(job.media);
    job.set_name("server.webm".into());
    assert_eq!(job.name, "Kỳ nghỉ.webm");
    let mut bad = input("https://example.org/unsafe");
    for name in [
        "",
        "..",
        "CON.pdf",
        "../unsafe",
        "C:\\file",
        "a/b",
        "bad|name",
    ] {
        bad.custom_name = Some(name.into());
        assert!(q.add(bad.clone()).is_err());
    }
    Ok(())
}
#[test]
fn updated_destination_keeps_partial_download() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/id-321"))?;
    let old = q.jobs[0].work();
    fs::create_dir_all(&old)?;
    fs::write(old.join("0"), b"partial")?;
    q.jobs[0].name = "test.mkv".into(); // 0.2.0 saved the new name with the old directory.
    q.save()?;
    drop(q);
    let reloaded = tmp.queue();
    let mut q = reloaded.lock().unwrap();
    let j = &mut q.jobs[0];
    assert_eq!(j.folder, tmp.0.join("Video"));
    assert_eq!(j.category, "Video");
    assert_eq!(j.work(), old);
    assert_eq!(fs::read(j.work().join("0"))?, b"partial");
    j.set_name("corrected.jpg".into());
    assert_eq!(j.folder, tmp.0.join("Pictures"));
    assert_eq!(j.work(), old);
    q.add_as(input("https://example.org/id-322"), Some(0))?;
    q.jobs[0].set_name("other.mkv".into());
    assert_eq!(q.jobs[0].folder, tmp.0);
    assert!(clean_name(&format!("{}.mkv", "x".repeat(170))).ends_with(".mkv"));
    assert_eq!(
        direct::with_extension("a".into(), "video/x-matroska"),
        "a.mkv"
    );
    Ok(())
}
#[test]
fn category_patterns_and_priority() -> Result<()> {
    let mut rule = category::Category {
        name: "Reports".into(),
        folder: "Reports".into(),
        extensions: "*.PDF, .tar.gz".into(),
        names: "Report-*, hoá đơn".into(),
        addresses: "https://files.example.org/*/export*".into(),
        all: true,
        ..Default::default()
    };
    rule.validate()?;
    let url = "https://files.example.org/12/export?id=3";
    assert!(rule.matches(url, "report-01.pdf"));
    assert!(rule.matches(url, "Hoá đơn 12.TAR.GZ"));
    assert!(!rule.matches(url, "report-01.jpg"));
    assert!(!rule.matches("https://example.org/", "report-01.pdf"));
    rule.all = false;
    assert!(rule.matches(url, "unknown"));
    let tmp = Sandbox::new();
    let mut rules = category::defaults();
    rules.insert(0, rule);
    let route = category::Route {
        base: tmp.0.clone(),
        fixed_folder: false,
        rules,
    };
    assert_eq!(route.resolve(url, "report-01.pdf").0, tmp.0.join("Reports"));
    Ok(())
}
#[test]
fn legacy_settings_and_manual_destinations() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.configure(serde_json::from_value(serde_json::json!({
        "folder": tmp.0, "lanes": 8, "parallel": 3, "quality": 0, "light": false
    }))?)?;
    assert!(q.settings.automatic && q.settings.notify && q.settings.dialog);
    assert!(q.settings.prefer_unmarked);
    assert_eq!(q.settings.categories.len(), 6);
    q.add_as(input("https://example.org/file.jpg"), Some(0))?;
    assert_eq!(q.pending.as_ref(), Some(&q.jobs[0].id));
    assert_eq!(q.jobs[0].folder, tmp.0);
    q.pending.take();
    q.settings.dialog = false;
    q.settings.automatic = false;
    q.add(input("https://example.org/file.zip"))?;
    assert!(q.pending.is_none());
    assert_eq!(q.jobs[0].folder, tmp.0);
    q.settings.categories[0].folder = tmp.0.join("Custom");
    q.add_as(input("https://example.org/other.jpg"), Some(1))?;
    assert_eq!(q.jobs[0].folder, tmp.0.join("Custom"));
    assert!(q.jobs[0].route.is_none());
    Ok(())
}
#[test]
fn custom_folder_survives_rename_restart_and_publish() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    let dest = tmp.0.join("Riêng");
    let mut req: Input = serde_json::from_value(serde_json::json!({
        "url": "https://example.org/file.jpg", "custom_folder": dest
    }))?;
    assert!(req.custom_folder.is_none());
    req.custom_folder = Some(dest.clone());
    q.add_as(req.clone(), Some(1))?;
    assert_eq!(q.jobs[0].folder, dest);
    assert_eq!(q.jobs[0].category, "Tài liệu");
    req.url = "https://example.org/download".into();
    q.add(req)?;
    q.jobs[0].set_name("server.pdf".into());
    assert_eq!(q.jobs[0].work().parent(), Some(dest.as_path()));
    q.save()?;
    drop(q);
    let j = tmp.queue().lock().unwrap().jobs[0].clone();
    assert_eq!(j.folder, dest);
    assert_eq!(j.category, "Tài liệu");
    fs::create_dir_all(j.work())?;
    let file = j.work().join("single");
    fs::write(&file, b"abc")?;
    let (name, _, folder, category) = manager::finish(&j, file, "final.zip", &|_, _, _| {
        Ok(manager::Decision::KeepBoth)
    })?;
    assert_eq!(folder, dest);
    assert_eq!(category, "Tệp nén");
    assert_eq!(fs::read(dest.join(name))?, b"abc");
    Ok(())
}
#[test]
fn final_name_uses_original_rules() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.settings.temp = tmp.0.join("scratch");
    q.add(input("https://example.org/download?id=3"))?;
    q.settings.categories.clear();
    q.save()?;
    drop(q);
    let j = tmp.queue().lock().unwrap().jobs[0].clone();
    assert!(j.work().starts_with(tmp.0.join("scratch")));
    assert_eq!(j.folder, tmp.0);
    fs::create_dir_all(j.work())?;
    let file = j.work().join("single");
    fs::write(&file, b"abc")?;
    let (name, len, folder, cat) = manager::finish(&j, file, "archive.ZIP", &|_, _, _| {
        Ok(manager::Decision::KeepBoth)
    })?;
    assert_eq!(folder, tmp.0.join("Compressed"));
    assert_eq!(cat, "Tệp nén");
    assert_eq!(len, 3);
    assert_eq!(fs::read(folder.join(name))?, b"abc");
    Ok(())
}
#[test]
fn speed_trace_tracks_running_jobs_without_ui_frames() -> Result<()> {
    let tmp = Sandbox::new();
    let shared = tmp.queue();
    let mut q = shared.lock().unwrap();
    q.add(input("https://example.org/a.bin"))?;
    q.add(input("https://example.org/b.bin"))?;
    for job in &mut q.jobs {
        job.status = Status::Running;
    }
    let start = std::time::Instant::now();
    for step in 0..=30 {
        let ms = step * 153;
        q.jobs[0].bytes = ms;
        q.jobs[1].bytes = ms * 2;
        q.sample_speed(start + std::time::Duration::from_millis(ms));
    }
    assert_eq!(&q.trace.values[56..], &[3000; 4]);
    q.action("pause", "")?;
    q.sample_speed(start + std::time::Duration::from_millis(5100));
    assert_eq!(q.trace.values[59], 0);
    assert!(q.jobs.iter().all(|j| j.speed == 0));
    Ok(())
}

#[test]
fn collision_dialog_keeps_or_replaces_only_the_chosen_file() -> Result<()> {
    use egui::{Event, Modifiers};
    for label in ["Lưu thành tệp mới", "Ghi đè", "Escape", "pause"] {
        let tmp = Sandbox::new();
        let m = tmp.queue();
        let job = {
            let mut q = m.lock().unwrap();
            q.add(input("https://example.org/demo.bin"))?;
            q.jobs[0].status = Status::Running;
            q.jobs[0].start_timer(std::time::Instant::now());
            q.jobs[0].clone()
        };
        let original = tmp.0.join("demo.bin");
        let first = tmp.0.join("demo (1).bin");
        let second = tmp.0.join("demo (2).bin");
        fs::write(&original, b"old")?;
        fs::write(&first, b"keep")?;
        fs::create_dir_all(job.work())?;
        let part = job.work().join("payload.part");
        fs::write(&part, b"new")?;
        let shared = m.clone();
        let task = thread::spawn(move || {
            manager::finish(&job, part, "demo.bin", &|path, alt, replace| {
                manager::ask(&shared, &job, path, alt, replace)
            })
        });
        let start = std::time::Instant::now();
        while m.lock().unwrap().collisions.is_empty() {
            assert!(!task.is_finished() && start.elapsed() < std::time::Duration::from_secs(5));
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(fs::read(&original)?, b"old");
        let elapsed = m.lock().unwrap().jobs[0].elapsed().unwrap();
        thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(m.lock().unwrap().jobs[0].elapsed(), Some(elapsed));
        if label == "pause" {
            m.lock().unwrap().action("pause", "")?;
            assert!(task.join().unwrap().is_err());
            assert!(m.lock().unwrap().collisions.is_empty());
            assert_eq!(fs::read(&original)?, b"old");
            continue;
        }
        let ctx = egui::Context::default();
        let mut app = ui::Desktop::new(&ctx, m.clone(), true);
        let mut frame = |events| {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(880., 565.),
                    )),
                    ..Default::default()
                },
                |ui| app.frame(ui),
            )
        };
        frame(vec![]);
        frame(vec![]);
        let output = frame(vec![]);
        let labels: std::collections::HashMap<_, _> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text(), t.pos + t.galley.size() * 0.5)),
                _ => None,
            })
            .collect();
        assert!(labels.contains_key("demo (2).bin"));
        if label == "Escape" {
            frame(vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        } else {
            let pos = labels[label];
            let click = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), click(true)]);
            frame(vec![click(false)]);
        }
        assert!(m.lock().unwrap().collisions.is_empty());
        let (saved, _, _, _) = task.join().unwrap()?;
        assert_eq!(fs::read(&first)?, b"keep");
        if label == "Ghi đè" {
            assert_eq!(saved, "demo.bin");
            assert_eq!(fs::read(original)?, b"new");
            assert!(!second.exists());
        } else {
            assert_eq!(saved, "demo (2).bin");
            assert_eq!(fs::read(original)?, b"old");
            assert_eq!(fs::read(second)?, b"new");
        }
    }
    Ok(())
}

#[test]
fn collision_with_separate_temp_folder_asks_only_once() -> Result<()> {
    let tmp = Sandbox::new();
    let shared = tmp.queue();
    let mut q = shared.lock().unwrap();
    q.settings.temp = std::env::current_dir()?.join("target");
    q.add_as(input("https://example.org/demo.bin"), Some(0))?;
    let job = &q.jobs[0];
    let work = Sandbox(job.work());
    fs::create_dir(&work.0)?;
    let file = work.0.join("payload.part");
    let dest = tmp.0.join("demo.bin");
    fs::write(&file, b"new")?;
    fs::write(&dest, b"old")?;
    let asked = std::cell::Cell::new(false);
    let result = manager::finish(job, file, "demo.bin", &|path, _, replace| {
        assert!(!asked.replace(true) && replace);
        assert_eq!(path, dest);
        assert_eq!(fs::read(path)?, b"old");
        Ok(manager::Decision::Replace)
    })?;
    assert!(asked.get());
    assert_eq!(result.0, "demo.bin");
    assert_eq!(fs::read(&dest)?, b"new");
    Ok(())
}

#[test]
fn publish_long_windows_path_keeps_both_files() -> Result<()> {
    let tmp = Sandbox::new();
    let part = tmp.0.join("payload.part");
    let name = clean_name(&format!("{}.zip", "🎞".repeat(130)));
    fs::write(&part, b"new")?;
    fs::write(tmp.0.join(&name), b"original")?;
    let saved = manager::publish(&part, &tmp.0, &name, &|_, _, _| {
        Ok(manager::Decision::KeepBoth)
    })?;
    assert!(saved.ends_with(" (1).zip"));
    assert_eq!(fs::read(tmp.0.join(name))?, b"original");
    assert_eq!(fs::read(tmp.0.join(saved))?, b"new");
    Ok(())
}

#[test]
fn collision_rechecks_target_and_reserves_suffix_without_overwriting() -> Result<()> {
    let tmp = Sandbox::new();
    let part = tmp.0.join("payload.part");
    fs::write(&part, b"new")?;
    let original = tmp.0.join("demo.bin");
    fs::write(&original, b"old")?;
    let calls = std::cell::Cell::new(0);
    let result = manager::publish(&part, &tmp.0, "demo.bin", &|path, alt, replace| {
        assert!(replace);
        assert_eq!(alt, "demo (1).bin");
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            fs::rename(path, tmp.0.join("moved.bin"))?;
            fs::write(path, b"changed")?;
            return Ok(manager::Decision::Replace);
        }
        fs::write(tmp.0.join(alt), b"concurrent")?;
        Ok(manager::Decision::KeepBoth)
    })?;
    assert_eq!(calls.get(), 2);
    assert_eq!(result, "demo (2).bin");
    assert_eq!(fs::read(original)?, b"changed");
    assert_eq!(fs::read(tmp.0.join("demo (1).bin"))?, b"concurrent");
    assert_eq!(fs::read(tmp.0.join(result))?, b"new");
    Ok(())
}

#[test]
fn combining_and_collision() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/file.bin"))?;
    let j = q.jobs[0].clone();
    drop(q);
    fs::create_dir_all(j.work())?;
    for (i, data) in ["abcde", "def", "ghijk"].iter().enumerate() {
        fs::write(j.work().join(i.to_string()), data)?;
    }
    fs::write(
        j.work().join("parts.json"),
        br#"{"size":11,"tag":"old","count":3}"#,
    )?;
    let path = direct::test_resume(&j, 11, "old")?;
    fs::write(tmp.0.join("file.bin"), b"existing")?;
    let name = manager::publish(&path, &tmp.0, "file.bin", &|_, _, _| {
        Ok(manager::Decision::KeepBoth)
    })?;
    assert_eq!(name, "file (1).bin");
    assert_eq!(fs::read(tmp.0.join(name))?, b"abcdefghijk");
    assert_eq!(fs::read(tmp.0.join("file.bin"))?, b"existing");
    Ok(())
}

#[test]
#[ignore = "Compares 8 and 16 lanes on a public SuDM release, 2 x 247 MiB"]
fn https_lanes() -> Result<()> {
    use sha2::{Digest, Sha256};
    for lanes in [8, 16] {
        let tmp = Sandbox::new();
        let m = tmp.queue();
        m.lock().unwrap().add(input(
            "https://github.com/ryuhasba67/SuDM/releases/download/v0.2.9/SuDM-Windows-x64.zip",
        ))?;
        let j = m.lock().unwrap().jobs[0].clone();
        fs::create_dir_all(j.work())?;
        m.lock().unwrap().jobs[0].status = Status::Running;
        let start = std::time::Instant::now();
        // Compare both estimators on the same responses and disk writes.
        let (download, elapsed) = thread::scope(|scope| {
            let task = scope.spawn(|| {
                (
                    direct::download(&m, &j, lanes),
                    start.elapsed().as_secs_f64(),
                )
            });
            let (mut last, mut before) = (start, 0);
            while !task.is_finished() {
                thread::sleep(std::time::Duration::from_millis(150));
                let mut q = m.lock().unwrap();
                let now = std::time::Instant::now();
                q.sample_speed(now);
                let elapsed = (now - last).as_secs_f64();
                if elapsed >= 1. && !task.is_finished() {
                    let job = &q.jobs[0];
                    println!(
                        "t={:.1}s interval={:.1} rolling={:.1} MiB/s",
                        (now - start).as_secs_f64(),
                        (job.bytes - before) as f64 / elapsed / 1048576.,
                        job.speed as f64 / 1048576.
                    );
                    (last, before) = (now, job.bytes);
                }
            }
            task.join().unwrap()
        });
        let (file, _) = download?;
        let q = m.lock().unwrap();
        println!(
            "limit={lanes} peak={} parts={} elapsed={elapsed:.3}s rate={:.1} MiB/s",
            q.jobs[0].lanes,
            q.jobs[0].parts.len(),
            q.jobs[0].bytes as f64 / 1048576. / elapsed
        );
        let mut hash = Sha256::new();
        std::io::copy(&mut fs::File::open(file)?, &mut hash)?;
        assert_eq!(
            format!("{:x}", hash.finalize()),
            "1e96c023647c0e76ea848663795017a11684f3b8a865c9530dfe0052f51659c3"
        );
    }
    Ok(())
}
#[test]
#[ignore = "Requires HTTPS access to static.crates.io and index.crates.io"]
fn https_download() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    for (url, lanes, expected) in [
        (
            "https://static.crates.io/crates/windows/windows-0.62.2.crate",
            8,
            "527FADEE13E0C05939A6A05D5BD6EEC6CD2E3DBD648B9F8E447C6518133D8580",
        ),
        ("https://index.crates.io/config.json", 1, ""),
    ] {
        let info = direct::inspect(&input(url), false)?;
        assert!(info.size.is_some_and(|s| s > 0));
        let mut item = input(url);
        item.limit_kib = 2048;
        m.lock().unwrap().add(item)?;
        let j = m.lock().unwrap().jobs[0].clone();
        fs::create_dir_all(j.work())?;
        println!("request {} {}", j.url, j.id);
        let start = std::time::Instant::now();
        let (path, result_name) = direct::download(&m, &j, 8)?;
        let rate = path.metadata()?.len() as f64 / 1024. / start.elapsed().as_secs_f64();
        println!("HTTPS measured {rate:.1} KiB/s");
        assert!(rate <= 2150.);
        println!("name {result_name}");
        let q = m.lock().unwrap();
        let job = &q.jobs[0];
        println!("{lanes} lanes, {} bytes", job.bytes);
        assert_eq!(job.lanes, lanes);
        assert_eq!(job.parts.len(), lanes);
        assert_eq!(job.parts.iter().map(|p| p.bytes).sum::<u64>(), job.bytes);
        assert!(job.parts.iter().all(|p| p.size == 0 || p.size == p.bytes));
        assert_eq!(job.bytes, path.metadata()?.len());
        if !expected.is_empty() {
            use sha2::{Digest, Sha256};
            assert_eq!(format!("{:X}", Sha256::digest(fs::read(&path)?)), expected);
            drop(q);
            // A pre-sized file can still have holes. Only the saved prefixes count.
            use std::io::{Seek, SeekFrom, Write};
            let state = j.work().join("ranges.json");
            let mut checkpoint: serde_json::Value = serde_json::from_slice(&fs::read(&state)?)?;
            checkpoint["lengths"][2] = 1024.into();
            fs::write(state, serde_json::to_vec(&checkpoint)?)?;
            let mut file = fs::OpenOptions::new().write(true).open(&path)?;
            file.seek(SeekFrom::Start(file.metadata()?.len() / 8 * 2 + 1024))?;
            file.write_all(&[0; 2048])?;
            drop(file);
            let (resumed, _) = direct::download(&m, &j, 4)?;
            assert_eq!(m.lock().unwrap().jobs[0].lanes, 1);
            assert_eq!(
                format!("{:X}", Sha256::digest(fs::read(resumed)?)),
                expected
            );
        } else {
            assert!(fs::read_to_string(path)?.contains("static.crates.io"))
        }
    }
    Ok(())
}
#[test]
fn authorization_and_queue() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let valid = m.lock().unwrap().token.clone();
    for (origin, token, status) in [
        ("chrome-extension://demo", "bad", 403),
        ("https://example.org", valid.as_str(), 403),
        ("chrome-extension://demo", valid.as_str(), 200),
        ("chrome-extension://demo", valid.as_str(), 400),
    ] {
        let mut req = tiny_http::TestRequest::new()
            .with_method(Method::Post)
            .with_path("/add")
            .with_header(tiny_http::Header::from_bytes("host", ADDRESS).unwrap())
            .with_header(tiny_http::Header::from_bytes("origin", origin).unwrap())
            .with_header(tiny_http::Header::from_bytes("x-sudm-token", token).unwrap())
            .with_body(r#"{"url":"https://example.org/v.m3u8","mode":"media"}"#)
            .into();
        assert_eq!(request(&mut req, &m).0, status);
    }
    let q = m.lock().unwrap();
    assert_eq!(q.jobs.len(), 1);
    assert!(q.jobs[0].media);
    Ok(())
}
#[test]
#[ignore = "Requires local ffmpeg and yt-dlp"]
fn media_fixture() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let input_file = tmp.0.join("sample.mp4");
    let result = Command::new(media::bin().join("ffmpeg.exe"))
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=256x144:rate=10:duration=2",
            "-c:v",
            "mpeg4",
            "-q:v",
            "10",
        ])
        .arg(&input_file)
        .status()?;
    assert!(result.success());
    m.lock()
        .unwrap()
        .add(input("https://example.org/sample.mp4"))?;
    let mut job = m.lock().unwrap().jobs[0].clone();
    job.url = reqwest::Url::from_file_path(&input_file)
        .unwrap()
        .to_string();
    fs::create_dir_all(job.work())?;
    let meta = media::inspect(
        &job.url,
        false,
        0,
        true,
        media::Output::Auto,
        &Default::default(),
    )?;
    assert_eq!(meta.name, "sample.mp4");
    let (path, name) = media::download(&m, &job, 8)?;
    assert_eq!(name, "sample.mp4");
    assert_eq!(fs::read(path)?, fs::read(input_file)?);
    assert!(m.lock().unwrap().jobs[0].bytes > 0);
    job.output = media::Output::Mp3;
    assert!(media::download(&m, &job, 2).is_err());
    Ok(())
}
#[test]
fn format_bridge_without_socket() {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let valid = m.lock().unwrap().token.clone();
    let call = |path: &str, token: &str, data: &'static str| {
        let mut req = tiny_http::TestRequest::new()
            .with_path(path)
            .with_method(Method::Post)
            .with_header(tiny_http::Header::from_bytes("Host", ADDRESS).unwrap())
            .with_header(
                tiny_http::Header::from_bytes("Origin", "chrome-extension://test").unwrap(),
            )
            .with_header(tiny_http::Header::from_bytes("X-SuDM-Token", token).unwrap())
            .with_body(data)
            .into();
        request(&mut req, &m).0
    };
    assert_eq!(call("/formats", "wrong", "{}"), 403);
    assert_eq!(
        call("/formats", &valid, r#"{"url":"file:///test.mp4"}"#),
        422
    );
    assert_eq!(
        call(
            "/formats",
            &valid,
            r#"{"url":"https://name:secret@example.org"}"#
        ),
        422
    );
    assert_eq!(
        call(
            "/prompt",
            &valid,
            r#"{"url":"https://example.org/movie","output":"invalid"}"#
        ),
        400
    );
    assert_eq!(
        call(
            "/prompt",
            &valid,
            r#"{"url":"https://example.org/movie","mode":"media","output":{"height":720}}"#
        ),
        202
    );
    let q = m.lock().unwrap();
    assert!(q.jobs.is_empty());
    assert_eq!(q.prompts.len(), 1);
    assert_eq!(q.prompts[0][0].output, media::Output::Height(720));
}
#[test]
fn media_choices_persist() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let url = "https://example.org/video.m3u8";
    let mut q = m.lock().unwrap();
    for (i, output) in [r#"{"height":720}"#, r#""original""#, r#""mp3""#]
        .iter()
        .enumerate()
    {
        let entry: Input = serde_json::from_value(serde_json::json!({
            "url":url, "mode":"media", "output":serde_json::from_str::<serde_json::Value>(output)?
        }))?;
        q.add(entry.clone())?;
        assert!(q.add(entry).is_err());
        assert_eq!(q.jobs.len(), i + 1);
    }
    drop(q);
    let saved = tmp.queue();
    let q = saved.lock().unwrap();
    assert_eq!(q.jobs[0].output, media::Output::Mp3);
    assert_eq!(q.jobs[1].output, media::Output::Original);
    assert_eq!(q.jobs[2].output, media::Output::Height(720));
    assert!(q.jobs[0].name.ends_with(".mp3"));
    assert!(
        serde_json::from_str::<Input>(r#"{"url":"https://example.org","output":"--invalid"}"#)
            .is_err()
    );
    assert!(media::formats("file:///test", false).is_err());
    Ok(())
}
#[test]
#[ignore = "Requires local ffmpeg and yt-dlp"]
fn audio_media_fixture() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let input_file = tmp.0.join("sound.mp4");
    assert!(
        Command::new(media::bin().join("ffmpeg.exe"))
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=256x144:rate=10:duration=2",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=2",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac"
            ])
            .arg(&input_file)
            .status()?
            .success()
    );
    for (output, codec, ext) in [
        (media::Output::Original, "aac", "m4a"),
        (media::Output::Mp3, "mp3", "mp3"),
    ] {
        let mut entry = input("https://example.org/sound.mp4");
        entry.output = output;
        m.lock().unwrap().add(entry)?;
        let mut job = m.lock().unwrap().jobs[0].clone();
        job.url = reqwest::Url::from_file_path(&input_file)
            .unwrap()
            .to_string();
        fs::create_dir_all(job.work())?;
        let (path, name) = media::download(&m, &job, 2)?;
        assert_eq!(name, format!("sound.{ext}"));
        let test = Command::new(media::bin().join("ffprobe.exe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "csv=p=0",
            ])
            .arg(path)
            .output()?;
        assert_eq!(String::from_utf8(test.stdout)?.trim(), codec);
    }
    Ok(())
}
#[test]
#[ignore = "Local HTTP server returning an incomplete file with status 200"]
fn range_probe_must_not_publish_partial_200() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let server = Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?;
    let url = format!("http://{}/archive.zip", server.server_addr());
    let task = thread::spawn(move || -> Result<()> {
        let req = server
            .recv_timeout(std::time::Duration::from_secs(5))?
            .unwrap();
        req.respond(Response::from_data(b"PK".to_vec()).with_header(
            tiny_http::Header::from_bytes("Content-Range", "bytes 0-1/4096").unwrap(),
        ))?;
        Ok(())
    });
    m.lock().unwrap().add(input(&url))?;
    let job = m.lock().unwrap().jobs[0].clone();
    let result = manager::run(&m, &job, 8);
    task.join().unwrap()?;
    assert!(result.is_err());
    assert!(!job.folder.join("archive.zip").exists());
    Ok(())
}

#[test]
#[ignore = "Requires permission to connect to localhost"]
fn paired_bridge() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let srv = Server::http("127.0.0.1:0").unwrap();
    let addr = srv.server_addr().to_string();
    let shared = m.clone();
    let task = thread::spawn(move || {
        for mut req in srv.incoming_requests().take(2) {
            let (status, msg) = request(&mut req, &shared);
            req.respond(Response::from_string(msg).with_status_code(status))
                .unwrap()
        }
    });
    let client = reqwest::blocking::Client::new();
    let valid = m.lock().unwrap().token.clone();
    for (token, status) in [("invalid".to_string(), 403), (valid, 200)] {
        let response = client
            .post(format!("http://{addr}/add"))
            .header("Host", ADDRESS)
            .header("X-SuDM-Token", token)
            .header("Origin", "chrome-extension://test")
            .body(r#"{"url":"https://example.org/demo.mp4"}"#)
            .send()?;
        assert_eq!(response.status().as_u16(), status)
    }
    task.join().unwrap();
    assert_eq!(m.lock().unwrap().jobs.len(), 1);
    Ok(())
}
