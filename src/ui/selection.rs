use super::*;
use crate::manager::Priority;

impl Desktop {
    pub(super) fn select_row(&mut self, ui: &Ui, a: Rect, j: &Job, selected: bool, c: Palette) {
        let area = rect(a.left() + 3., a.center().y - 16., 32., 32.);
        let response = ui
            .interact(area, ui.id().with(("select", &j.id)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if selected {
                tr!("Bỏ chọn", "Deselect")
            } else {
                tr!("Chọn lượt tải", "Select download")
            });
        let p = ui.painter();
        let square = area.shrink(7.);
        if selected {
            p.rect_filled(square, 4., GOLD);
            mark(p, square.center(), "check", 15., C::from_gray(24));
        } else {
            p.rect_stroke(
                square,
                4.,
                Stroke::new(1.5_f32, if response.hovered() { c.gold } else { c.sub }),
                StrokeKind::Inside,
            );
        }
        focus_ring(&response, c);
        if response.clicked() {
            if selected {
                self.selected.remove(&j.id);
            } else {
                self.selected.insert(j.id.clone());
            }
        }
    }

    pub(super) fn selection_controls(&mut self, ui: &Ui, x: f32, end: f32, c: Palette) {
        text(
            ui.painter(),
            pos2(x, 97.),
            tr_format!("Đã chọn {}", "Selected {}", self.selected.len()),
            bold(13.),
            c.gold,
        );
        for (offset, width, key, title, action) in [
            (104., 96., "play", tr!("Tiếp tục", "Resume"), "resume"),
            (208., 110., "pause", tr!("Tạm dừng", "Pause"), "pause"),
        ] {
            if chip(ui, rect(x + offset, 80., width, 34.), key, title, false, c).clicked() {
                let result = self
                    .manager
                    .lock()
                    .unwrap()
                    .control(action, |j| self.selected.contains(&j.id));
                self.result(result);
            }
        }
        let priority = chip(
            ui,
            rect(x + 326., 80., 98., 34.),
            "chevron-down",
            tr!("Ưu tiên", "Priority"),
            false,
            c,
        );
        Popup::from_toggle_button_response(&priority).show(|ui| {
            for (value, label) in [
                (Priority::High, tr!("Cao", "High")),
                (Priority::Normal, tr!("Bình thường", "Normal")),
                (Priority::Low, tr!("Thấp", "Low")),
            ] {
                if ui.button(label).clicked() {
                    let result = self
                        .manager
                        .lock()
                        .unwrap()
                        .prioritize(&self.selected, value);
                    self.result(result);
                    ui.close();
                }
            }
        });
        if chip(
            ui,
            rect(x + 432., 80., 90., 34.),
            "trash",
            tr!("Gỡ", "Remove"),
            false,
            c,
        )
        .clicked()
        {
            self.show(Dialog::RemoveSelected);
        }
        if chip(
            ui,
            rect(end - 86., 80., 86., 34.),
            "",
            tr!("Bỏ chọn", "Deselect"),
            false,
            c,
        )
        .clicked()
        {
            self.selected.clear();
        }
    }
}
