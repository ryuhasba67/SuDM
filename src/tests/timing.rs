use super::*;
use crate::manager::{Daily, Finish, Status::*};
use std::time::{Duration, Instant};

const NIGHT: Daily = Daily {
    start: 1320,
    end: 360,
};

#[test]
fn boundaries_and_overnight() {
    let day = Daily {
        start: 360,
        end: 1320,
    };
    for m in 0..1440 {
        assert_eq!(day.contains(m), (360..1320).contains(&m));
        assert_ne!(day.contains(m), NIGHT.contains(m));
    }
    assert!(Daily { start: 0, end: 0 }.validate().is_err());
    assert!(
        Daily {
            start: 1440,
            end: 60
        }
        .validate()
        .is_err()
    );
    assert_eq!(Daily::time(5), "00:05");
}

#[test]
fn scheduled_stop_respects_pause_and_exit() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    for n in 0..4 {
        q.add(input(&format!("https://example.org/{n}.zip")))?;
    }
    q.plan(Some(NIGHT), Some(Finish::Sleep))?;
    q.jobs[0].status = Running;
    q.jobs[1].status = Running;
    q.jobs[2].status = Running;
    let worker = q.jobs[0].clone();
    assert!(q.apply_hours(359));
    worker.check()?;
    assert!(!q.apply_hours(360));
    assert!(worker.check().is_err());
    assert_eq!(q.active(), 3);
    q.jobs[0].stopped();
    assert_eq!(q.jobs[0].status, Queued);
    assert_eq!(q.power.action, Some(Finish::Sleep));
    let id = q.jobs[1].id.clone();
    q.action("pause", &id)?;
    q.jobs[1].stopped();
    assert_eq!(q.jobs[1].status, Paused);
    assert!(q.power.action.is_none());
    q.jobs[2].stopped();
    let id = q.jobs[2].id.clone();
    q.action("pause", &id)?;
    assert!(q.apply_hours(1320));
    assert_eq!(q.jobs[2].status, Paused);
    assert_eq!(q.jobs[3].status, Queued);
    q.close_queue();
    drop(q);
    let restored = Manager::load(tmp.0.join("test.json"))?;
    let mut q = restored.lock().unwrap();
    assert_eq!(q.settings.daily, Some(NIGHT));
    assert_eq!(
        q.jobs.iter().map(|j| j.status.clone()).collect::<Vec<_>>(),
        [Queued, Paused, Paused, Queued]
    );
    assert!(q.plan(None, Some(Finish::Shutdown)).is_err());
    assert_eq!(q.settings.daily, Some(NIGHT));
    q.plan(None, None)?;
    q.close_queue();
    drop(q);
    let restored = Manager::load(tmp.0.join("test.json"))?;
    assert!(
        restored
            .lock()
            .unwrap()
            .jobs
            .iter()
            .all(|j| j.status == Paused)
    );
    Ok(())
}

#[test]
fn finish_once_only_on_success() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let mut q = m.lock().unwrap();
    let now = Instant::now();
    let end = now + Duration::from_secs(60);
    assert!(q.plan(None, Some(Finish::Sleep)).is_err());
    q.add(input("https://example.org/a.zip"))?;
    q.add(input("https://example.org/b.zip"))?;
    q.plan(None, Some(Finish::Shutdown))?;
    assert!(q.update_blocked());
    assert!(q.take_due(end).is_none());
    let restored = Manager::load(tmp.0.join("test.json"))?;
    assert!(restored.lock().unwrap().power.action.is_none());
    q.jobs[0].status = Done;
    for s in [Error, Pausing, Running, Queued, Paused] {
        q.jobs[1].status = s;
        assert!(q.countdown(now).is_none());
    }
    q.jobs[1].status = Done;
    assert_eq!(q.countdown(now), Some((Finish::Shutdown, 60)));
    assert!(q.take_due(end - Duration::from_millis(1)).is_none());
    assert_eq!(q.take_due(end), Some(Finish::Shutdown));
    assert!(q.take_due(end).is_none());
    assert!(!q.update_blocked());
    for n in 0..3 {
        q.add(input(&format!("https://example.org/{n}.zip")))?;
        q.plan(None, Some(Finish::Sleep))?;
        q.jobs[0].status = Done;
        assert!(q.countdown(now).is_some());
        match n {
            0 => {
                assert!(q.take_due(end + Duration::from_secs(5)).is_none());
            }
            1 => {
                q.add(input("https://example.org/new.zip"))?;
                q.jobs[0].status = Done;
            }
            _ => {
                q.prompt(vec![input("https://example.org/browser.zip")])?;
            }
        }
        assert!(q.power.action.is_none());
        assert!(q.take_due(end).is_none());
    }
    Ok(())
}

#[test]
fn schedule_dialog_and_cancel() -> Result<()> {
    use egui::{Event, Modifiers, PointerButton};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        q.settings.dialog = false;
        q.add(input("https://example.org/test.zip"))?;
    }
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
    let mut click = |label: &str| {
        frame(vec![]);
        let labels = frame(vec![]);
        let pos = *labels
            .get(label)
            .unwrap_or_else(|| panic!("Missing {label}: {labels:?}"));
        assert!(pos.x < 880. && pos.y < 565.);
        let button = |pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(pos), button(true)]);
        frame(vec![button(false)]);
    };
    click("Lịch tải");
    click("Chỉ tải trong khung giờ hằng ngày");
    click("Tắt máy");
    click("Áp dụng");
    {
        let mut q = m.lock().unwrap();
        assert_eq!(q.settings.daily, Some(NIGHT));
        assert_eq!(q.power.action, Some(Finish::Shutdown));
        q.jobs[0].status = Done;
    }
    click("Hủy · Giữ máy hoạt động");
    assert!(m.lock().unwrap().power.action.is_none());
    Ok(())
}

#[test]
fn mini_displays_total_speed_and_first_active_file() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    {
        let mut q = m.lock().unwrap();
        for n in 1..=3 {
            q.add(input(&format!("https://example.org/{n}.zip")))?;
            if n < 3 {
                let j = &mut q.jobs[0];
                j.status = Running;
                j.total = 200;
                j.bytes = 50;
                j.speed = 1024;
            }
        }
    }
    let ctx = egui::Context::default();
    let app = ui::Desktop::new(&ctx, m.clone(), true);
    for light in [false, true] {
        m.lock().unwrap().settings.light = light;
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(348., 92.),
                )),
                ..Default::default()
            },
            |ui| {
                app.mini_frame(ui);
            },
        );
        let labels = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>();
        for label in ["2.0 KB/s", "2 đang tải  ·  1 chờ", "2.zip", "25.0%"] {
            assert!(labels.contains(&label), "{labels:?}");
        }
    }
    Ok(())
}
