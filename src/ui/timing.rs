use super::preferences::{card, hint};
use super::*;
use crate::manager::{Daily, Finish, Power};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Schedule {
    enabled: bool,
    start: String,
    end: String,
    action: Option<Finish>,
}

fn parse(value: &str) -> anyhow::Result<u16> {
    let invalid = || {
        anyhow::anyhow!(tr!(
            "Nhập giờ theo dạng HH:MM, ví dụ 22:30.",
            "Enter time as HH:MM, e.g. 22:30."
        ))
    };
    let (h, m) = value.trim().split_once(':').ok_or_else(invalid)?;
    anyhow::ensure!(
        (1..=2).contains(&h.len())
            && m.len() == 2
            && h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()),
        invalid()
    );
    let (h, m) = (h.parse::<u16>()?, m.parse::<u16>()?);
    anyhow::ensure!(h < 24 && m < 60, invalid());
    Ok(h * 60 + m)
}

impl Schedule {
    fn daily(&self) -> anyhow::Result<Option<Daily>> {
        if !self.enabled {
            return Ok(None);
        }
        let daily = Daily {
            start: parse(&self.start)?,
            end: parse(&self.end)?,
        };
        daily.validate()?;
        Ok(Some(daily))
    }

    pub(super) fn apply(&self, manager: &Shared) -> anyhow::Result<()> {
        manager.lock().unwrap().plan(self.daily()?, self.action)
    }

    pub(super) fn form(&mut self, ui: &mut Ui, c: Palette) {
        card(ui, c, |ui| {
            ui.checkbox(
                &mut self.enabled,
                tr!(
                    "Chỉ tải trong khung giờ hằng ngày",
                    "Download only during these hours each day"
                ),
            );
            ui.add_enabled_ui(self.enabled, |ui| {
                ui.horizontal(|ui| {
                    for (label, value) in [
                        (tr!("Từ", "From"), &mut self.start),
                        (tr!("Đến", "To"), &mut self.end),
                    ] {
                        ui.label(label);
                        ui.add(
                            TextEdit::singleline(value)
                                .char_limit(5)
                                .desired_width(68.)
                                .margin(Margin::symmetric(9, 6)),
                        );
                    }
                    hint(ui, tr!("Giờ Windows · 24 giờ", "Windows time · 24-hour"), c);
                });
            });
            match self.daily() {
                Ok(Some(d)) => {
                    let state = if d.contains(Daily::now()) {
                        tr!("Đang trong giờ tải", "Within schedule")
                    } else {
                        tr!("Ngoài giờ tải", "Outside schedule")
                    };
                    ui.colored_label(
                        c.gold,
                        format!(
                            "{state}  ·  {} → {}{}",
                            Daily::time(d.start),
                            Daily::time(d.end),
                            if d.end < d.start {
                                tr!(" hôm sau", " next day")
                            } else {
                                ""
                            }
                        ),
                    );
                }
                Err(e) => {
                    ui.colored_label(c.red, e.to_string());
                }
                _ => {
                    hint(
                        ui,
                        tr!("Không giới hạn giờ tải.", "No time restrictions."),
                        c,
                    );
                }
            }
            hint(
                ui,
                tr!(
                    "Hết giờ, SuDM dừng tải và xếp hàng lại. Lượt bạn tự tạm dừng vẫn chờ. Giữ máy thức và mở SuDM để tải đúng giờ.",
                    "When the period ends, SuDM requeues active downloads. Manually paused downloads stay paused. Keep your PC awake and SuDM open."
                ),
                c,
            );
        });
        ui.add_space(4.);
        card(ui, c, |ui| {
            ui.label(
                RichText::new(tr!(
                    "Khi tất cả tệp tải thành công",
                    "After all downloads succeed"
                ))
                .font(bold(14.)),
            );
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.action, None, tr!("Không làm gì", "Do nothing"));
                for action in [Finish::Sleep, Finish::Shutdown] {
                    ui.selectable_value(&mut self.action, Some(action), action.label());
                }
            });
            hint(
                ui,
                tr!(
                    "Chỉ áp dụng một lần. Bạn có 60 giây để hủy. Thêm tệp, tạm dừng, gặp lỗi hoặc thoát SuDM sẽ hủy tùy chọn này.",
                    "Applies once. You have 60 seconds to cancel. Adding files, pausing, errors or exiting SuDM cancels the action."
                ),
                c,
            );
            if self.action == Some(Finish::Shutdown) {
                ui.colored_label(
                    c.gold,
                    tr!(
                        "Hãy lưu công việc trước khi hẹn tắt máy.",
                        "Save your work before scheduling a shutdown."
                    ),
                );
            }
        });
    }
}

impl Desktop {
    pub(super) fn timing_controls(
        &mut self,
        ui: &mut Ui,
        x: f32,
        end: f32,
        s: &Settings,
        c: Palette,
    ) {
        let action = self.manager.lock().unwrap().power.action;
        let active = s.daily.is_some() || action.is_some();
        let hours = s
            .daily
            .map(|d| format!("{}–{}", Daily::time(d.start), Daily::time(d.end)));
        let label = match (hours, action) {
            (Some(h), Some(a)) if end - x >= 704. => format!("{h} · {}", a.label()),
            (_, Some(a)) => format!("Xong · {}", a.label()),
            (Some(h), _) => h,
            _ => tr!("Lịch tải", "Schedule").into(),
        };
        let width: f32 = if active { 200. } else { 116. };
        let wide = end - x >= 734.;
        if chip(
            ui,
            rect(x + 315., 80., width.min(end - x - 449.), 34.),
            "clock-3",
            &label,
            active,
            c,
        )
        .on_hover_text(tr!(
            "Lịch tải và tùy chọn khi hoàn tất",
            "Schedule and completion options"
        ))
        .clicked()
        {
            let daily = s.daily.unwrap_or(Daily {
                start: 22 * 60,
                end: 6 * 60,
            });
            self.schedule = Schedule {
                enabled: s.daily.is_some(),
                start: Daily::time(daily.start),
                end: Daily::time(daily.end),
                action,
            };
            self.show(Dialog::Schedule);
        }
        let mini_width = if wide { 106. } else { 34. };
        if chip(
            ui,
            rect(end - 84. - mini_width, 80., mini_width, 34.),
            "app-window",
            if wide {
                tr!("Thu gọn", "Compact")
            } else {
                ""
            },
            false,
            c,
        )
        .on_hover_text(tr!(
            "Cửa sổ thu gọn luôn nổi",
            "Always-on-top compact window"
        ))
        .clicked()
        {
            self.open_mini = true;
        }
    }

    pub(super) fn power_dialog(&mut self, ctx: &Context, c: Palette) -> bool {
        let state = self.manager.lock().unwrap().countdown(Instant::now());
        let Some((action, seconds)) = state else {
            return false;
        };
        ctx.layer_painter(LayerId::background())
            .rect_filled(ctx.content_rect(), 0., c.bg);
        let response = Modal::new(Id::new("power-countdown")).show(ctx, |ui| {
            ui.set_width(360.);
            ui.add_space(8.);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr!("Đã tải xong tất cả tệp", "All downloads complete"))
                        .font(bold(17.)),
                );
                ui.label(
                    RichText::new(tr_format!(
                        "{} sau {seconds} giây",
                        "{} in {seconds}s",
                        action.label()
                    ))
                    .font(bold(25.))
                    .color(c.gold),
                );
                ui.add_space(8.);
                let (r, _) = ui.allocate_exact_size(vec2(330., 7.), Sense::hover());
                bar(ui, r, seconds as f32 / 60., c);
                ui.add_space(8.);
                ui.add_sized(
                    [240., 38.],
                    Button::new(tr!("Hủy · Giữ máy hoạt động", "Cancel · Keep PC awake")),
                )
                .clicked()
            })
            .inner
        });
        if response.inner || response.should_close() {
            self.manager.lock().unwrap().power = Power::default();
        }
        true
    }

    pub fn mini_frame(&self, ui: &mut Ui) -> bool {
        let m = self.manager.lock().unwrap();
        let c = Palette::new(m.settings.light);
        let mut speed = 0_u64;
        let mut running = 0;
        let mut queued = 0;
        let mut first = None;
        for j in &m.jobs {
            if j.status == Running {
                running += 1;
                speed = speed.saturating_add(j.speed);
                first.get_or_insert(j);
            } else if j.status == Queued {
                queued += 1;
            }
        }
        let waiting = m.settings.daily.filter(|d| !d.contains(Daily::now()));
        let state = if first.is_some_and(|j| j.converting.is_some()) {
            tr!("Đang đổi định dạng", "Converting").into()
        } else if running > 0 {
            tr_format!(
                "{running} đang tải  ·  {queued} chờ",
                "{running} active  ·  {queued} queued"
            )
        } else if queued > 0
            && let Some(d) = waiting
        {
            tr_format!(
                "{queued} chờ đến {}",
                "{queued} waiting until {}",
                Daily::time(d.start)
            )
        } else if queued > 0 {
            tr_format!("{queued} đang chờ", "{queued} queued")
        } else if m.jobs.iter().any(|j| j.status == Error) {
            tr!("Có lượt tải lỗi", "Some downloads failed").into()
        } else if m.jobs.iter().any(|j| j.status != Done) {
            tr!("Tạm dừng", "Paused").into()
        } else if !m.jobs.is_empty() {
            tr!("Đã tải xong", "Complete").into()
        } else {
            tr!("Hàng đợi trống", "Queue empty").into()
        };
        let job = first
            .or_else(|| m.jobs.iter().find(|j| j.status == Queued))
            .or_else(|| m.jobs.iter().find(|j| j.status != Done))
            .or_else(|| m.jobs.first());
        CentralPanel::default()
            .frame(Frame::NONE.fill(c.side))
            .show_inside(ui, |ui| {
                let p = ui.painter();
                let right = ui.max_rect().right() - 14.;
                mark(p, pos2(22., 23.), "download", 17., c.gold);
                text(
                    p,
                    pos2(40., 22.),
                    format!("{}/s", bytes(speed)),
                    bold(17.),
                    c.gold,
                );
                p.text(
                    pos2(right - 38., 22.),
                    Align2::RIGHT_CENTER,
                    state,
                    font(12.),
                    c.sub,
                );
                if let Some(j) = job {
                    let progress = if j.converting == Some(0.) {
                        "…".to_string()
                    } else if measurable(j) {
                        format!("{:.1}%", 100. * pct(j))
                    } else {
                        bytes(j.bytes)
                    };
                    filename_label(
                        p,
                        rect(14., 40., right - 105., 23.),
                        &j.name,
                        bold(13.),
                        c.fg,
                    );
                    p.text(
                        pos2(right, 51.),
                        Align2::RIGHT_CENTER,
                        progress,
                        font(12.),
                        c.fg,
                    );
                    job_bar(ui, rect(14., 72., right - 14., 6.), j, c);
                } else {
                    text(
                        p,
                        pos2(14., 55.),
                        tr!("Mở SuDM để thêm liên kết", "Open SuDM to add links"),
                        font(13.),
                        c.sub,
                    );
                }
                tool(
                    ui,
                    rect(right - 30., 7., 30., 30.),
                    "external-link",
                    tr!("Mở cửa sổ chính", "Open main window"),
                    c,
                )
            })
            .inner
    }
}

#[test]
fn local_time_input() {
    assert_eq!(parse("0:00").unwrap(), 0);
    assert_eq!(parse("23:59").unwrap(), 1439);
    for invalid in ["12:60", "24:00", "-1:30", "8:1", "123:4", "", "1:00:"] {
        assert!(parse(invalid).is_err());
    }
}
