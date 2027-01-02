use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2};
use std::collections::HashMap;

#[test]
fn selected_actions_preserve_files_and_rollback() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/a.zip"))?;
    q.add(input("https://example.org/b.zip"))?;
    let ids = q.jobs.iter().map(|j| j.id.clone()).collect();
    q.jobs[0].status = Status::Running;
    q.jobs[1].status = Status::Done;
    let file = tmp.0.join("a.zip");
    q.jobs[1].folder = tmp.0.clone();
    fs::write(&file, b"keep")?;
    let work = q.jobs[0].work();
    fs::create_dir_all(&work)?;
    assert!(q.remove_selected(&ids).is_err());
    assert_eq!(q.jobs.len(), 2);
    q.jobs[0].status = Status::Paused;
    fs::create_dir(tmp.0.join("test.tmp"))?;
    assert!(q.prioritize(&ids, manager::Priority::High).is_err());
    assert_eq!(q.jobs[0].priority, manager::Priority::Normal);
    assert!(q.remove_selected(&ids).is_err());
    assert!(work.exists());
    fs::remove_dir(tmp.0.join("test.tmp"))?;
    q.remove_selected(&ids)?;
    assert!(!work.exists());
    assert_eq!(fs::read(file)?, b"keep");
    assert!(tmp.queue().lock().unwrap().jobs.is_empty());
    Ok(())
}

#[test]
fn corrupted_queue_recovers_latest_without_overwriting_evidence() -> Result<()> {
    let tmp = Sandbox::new();
    let path = tmp.0.join("test.json");
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/demo.zip"))?;
    q.settings.daily = Some(manager::Daily { start: 0, end: 600 });
    q.close_queue();
    let id = q.jobs[0].id.clone();
    fs::write(&path, b"{incomplete")?;
    let restored = Manager::load(path.clone())?;
    let r = restored.lock().unwrap();
    assert_eq!(r.jobs[0].id, id);
    assert_eq!(r.jobs[0].status, Status::Paused);
    assert!(r.token != q.token);
    assert!(!r.warning.is_empty());
    assert!(
        fs::read_dir(&tmp.0)?
            .flatten()
            .any(|e| fs::read(e.path()).is_ok_and(|b| b == b"{incomplete"))
    );
    fs::remove_file(&path)?;
    assert_eq!(Manager::load(path.clone())?.lock().unwrap().jobs[0].id, id);
    fs::write(&path, "bad")?;
    fs::write(path.with_extension("bak"), "bad backup")?;
    assert!(Manager::load(path.clone()).is_err());
    assert_eq!(fs::read(path)?, b"bad");
    Ok(())
}

struct Screen {
    ctx: egui::Context,
    app: ui::Desktop,
}
impl Screen {
    fn new(m: &Shared) -> Self {
        let ctx = egui::Context::default();
        let app = ui::Desktop::new(&ctx, m.clone(), true);
        Self { ctx, app }
    }
    fn frame(&mut self, events: Vec<Event>) -> HashMap<String, Pos2> {
        self.ctx
            .run_ui(
                egui::RawInput {
                    focused: true,
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(1160., 740.),
                    )),
                    ..Default::default()
                },
                |ui| self.app.frame(ui),
            )
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5))
                }
                _ => None,
            })
            .collect()
    }
    fn click(&mut self, label: &str) {
        self.frame(vec![]);
        let labels = self.frame(vec![]);
        let pos = *labels
            .get(label)
            .unwrap_or_else(|| panic!("Missing {label}"));
        self.click_at(pos);
    }
    fn click_at(&mut self, pos: Pos2) {
        let down = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos), down(true)]);
        self.frame(vec![down(false)]);
    }
}
#[test]
fn select_visible_jobs_and_change_the_queue() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        for name in ["one.zip", "two.zip", "other.jpg"] {
            q.add(input(&format!("https://example.org/{name}")))?;
            // Keep sidebar labels distinct from the row subtitles in this click test.
            q.jobs[0].category.clear();
        }
    }
    let mut s = Screen::new(&m);
    s.click("Tệp nén");
    s.click("Chọn tất cả");
    assert!(s.frame(vec![]).contains_key("Đã chọn 2"));
    s.click("Tạm dừng");
    {
        let q = m.lock().unwrap();
        assert_eq!(q.jobs[0].status, Status::Queued);
        assert!(q.jobs[1..].iter().all(|j| j.status == Status::Paused));
    }
    s.click("Ưu tiên");
    s.click("Cao");
    assert!(
        m.lock().unwrap().jobs[1..]
            .iter()
            .all(|j| j.priority == manager::Priority::High)
    );
    s.click("Tiếp tục");
    assert!(
        m.lock()
            .unwrap()
            .jobs
            .iter()
            .all(|j| j.status == Status::Queued)
    );
    s.click("Gỡ");
    s.click("Gỡ mục");
    assert_eq!(tmp.queue().lock().unwrap().jobs.len(), 1);
    Ok(())
}
#[test]
fn completed_file_can_be_verified_and_link_error_has_shortcut() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        q.add(input("https://example.org/a.bin"))?;
        let j = &mut q.jobs[0];
        j.status = Status::Done;
        j.folder = tmp.0.clone();
        j.bytes = 3;
        fs::write(j.folder.join(&j.name), b"abc")?;
        j.record_file();
        q.add(input("https://example.org/b.bin"))?;
        q.jobs[0].status = Status::Error;
        q.jobs[0].error = "HTTP 410 Gone".into();
    }
    let mut s = Screen::new(&m);
    s.click("Thay liên kết");
    s.frame(vec![]);
    assert!(s.frame(vec![]).contains_key("Kiểm tra và tiếp tục"));
    let fresh = "https://example.org/fresh.bin";
    s.frame(vec![Event::Paste(fresh.into())]);
    s.click("Kiểm tra và tiếp tục");
    assert_eq!(
        m.lock().unwrap().jobs[0].replacement.as_deref(),
        Some(fresh)
    );
    let job = m.lock().unwrap().jobs[1].clone();
    assert_eq!(
        job.sha256(&false.into())?,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(job.sha256(&true.into()).is_err());
    let mut s = Screen::new(&m);
    s.click("a.bin");
    s.click("Kiểm tra SHA-256");
    for _ in 0..15 {
        s.frame(vec![]);
    }
    s.click("Dán mã SHA-256 để đối chiếu (tùy chọn)");
    s.frame(vec![Event::Paste(
        job.sha256(&false.into())?.to_uppercase(),
    )]);
    s.click("Tính SHA-256");
    for _ in 0..50 {
        if s.frame(vec![]).contains_key("Sao chép") {
            let labels = s.frame(vec![]);
            assert!(labels.contains_key("Mã SHA-256 khớp."), "{labels:?}");
            fs::write(tmp.0.join("a.bin"), b"modified")?;
            assert!(job.sha256(&false.into()).is_err());
            return Ok(());
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    anyhow::bail!("Không nhận được kết quả SHA-256")
}

#[test]
fn add_dialog_shows_free_space() {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut screen = Screen::new(&m);
    screen.click("Thêm liên kết");
    for _ in 0..50 {
        if screen
            .frame(vec![])
            .keys()
            .any(|s| s.starts_with("Còn trống "))
        {
            return;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("Không có thông tin ổ lưu");
}

#[test]
fn backup_write_failure_preserves_primary_and_warns_once() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    fs::create_dir(tmp.0.join("test.bak.tmp"))?;
    let mut q = m.lock().unwrap();
    q.add(input("https://example.org/archive.zip"))?;
    q.save()?;
    assert_eq!(q.warning.matches("bản sao dự phòng").count(), 1);
    assert_eq!(tmp.queue().lock().unwrap().jobs[0].id, q.jobs[0].id);
    Ok(())
}

#[test]
fn filtering_drops_hidden_selections_before_a_group_action() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        q.add(input("https://example.org/one.zip"))?;
        q.add(input("https://example.org/two.zip"))?;
        q.jobs[0].status = Status::Paused;
    }
    let mut screen = Screen::new(&m);
    screen.click("Chọn tất cả");
    assert!(screen.frame(vec![]).contains_key("Đã chọn 2"));
    screen.click("Tìm kiếm tệp");
    screen.frame(vec![Event::Paste("one.zip".into())]);
    assert!(screen.frame(vec![]).contains_key("Đã chọn 1"));
    screen.click("Gỡ");
    screen.click("Gỡ mục");
    let q = m.lock().unwrap();
    assert_eq!(q.jobs.len(), 1);
    assert_eq!(q.jobs[0].name, "two.zip");
    Ok(())
}

#[test]
fn language_toggle_persists_and_keeps_user_data() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let filename = "Kỷ niệm.zip";
    {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        q.add(input("https://example.org/test.zip"))?;
        q.jobs[0].name = filename.into();
        q.settings.categories[0].name = "Dự án riêng".into();
        q.save()?;
    }
    let mut screen = Screen::new(&m);
    screen.click("EN");
    let labels = screen.frame(vec![]);
    for text in [
        "All downloads",
        "Add link",
        "Select all",
        "Settings",
        "Archives",
        filename,
    ] {
        assert!(labels.contains_key(text), "Missing {text}");
    }
    screen.click("Select all");
    screen.click("Pause");
    let restored = tmp.queue();
    {
        let q = restored.lock().unwrap();
        assert!(q.settings.english);
        assert_eq!(q.jobs[0].status, Status::Paused);
        assert_eq!(q.settings.categories[0].name, "Dự án riêng");
    }
    let mut screen = Screen::new(&restored);
    screen.click("Add link");
    assert!(screen.frame(vec![]).contains_key("Start download"));
    screen.click("Cancel");
    screen.click("VI");
    assert!(screen.frame(vec![]).contains_key("Tất cả lượt tải"));
    assert!(!tmp.queue().lock().unwrap().settings.english);
    Ok(())
}
