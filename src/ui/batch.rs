use super::*;
use crate::{convert::Target, manager::clean_name};
use egui::text::{CCursor, CCursorRange};

#[derive(Default)]
pub(super) struct List {
    expanded: bool,
    editing: Option<Edit>,
}

struct Edit {
    index: usize,
    stem: String,
    focus: bool,
    invalid: bool,
}

impl Edit {
    fn show(&mut self, ui: &mut Ui, a: Rect, file: &mut Input, c: Palette) -> bool {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            return true;
        }
        let name = file.batch_name();
        let (original, suffix) = split_filename(&name);
        let dest = file.destination_name();
        let (_, ext) = split_filename(&dest);
        let right = a.right() - 68.;
        let label = ui.painter().layout_no_wrap(ext.into(), bold(13.), c.gold);
        let x = right - label.size().x;
        ui.painter()
            .galley(pos2(x, a.center().y - label.size().y / 2.), label, c.gold);
        let mut field = child(
            ui,
            a.with_min_x(a.left() + 30.).with_max_x(x - 6.),
            ("rename", self.index),
        );
        let mut output = TextEdit::singleline(&mut self.stem)
            .desired_width(f32::INFINITY)
            .font(font(13.5))
            .margin(Margin::symmetric(7, 4))
            .hint_text(tr!("Nhập tên tệp", "Enter a file name"))
            .show(&mut field);
        let resp = output.response;
        if std::mem::take(&mut self.focus) {
            resp.request_focus();
            output.state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(self.stem.chars().count()),
            )));
            output.state.store(ui.ctx(), resp.id);
        }
        let save = tool(
            ui,
            rect(a.right() - 60., a.top(), 30., 30.),
            "check",
            tr!("Lưu tên (Enter)", "Save name (Enter)"),
            c,
        );
        if tool(
            ui,
            rect(a.right() - 30., a.top(), 30., 30.),
            "x",
            tr!("Hủy đổi tên (Esc)", "Cancel rename (Esc)"),
            c,
        ) {
            return true;
        }
        if !save && !resp.lost_focus() && !self.invalid {
            return false;
        }
        let stem = self.stem.trim();
        // Pasting a complete filename should not double its suffix.
        let (base, pasted) = split_filename(stem);
        let stem = if stem != original
            && (pasted.eq_ignore_ascii_case(suffix) || pasted.eq_ignore_ascii_case(ext))
        {
            base
        } else {
            stem
        };
        let new_name = format!("{stem}{suffix}");
        self.invalid = stem.is_empty() || clean_name(&new_name) != new_name;
        if save || resp.lost_focus() {
            if self.invalid {
                resp.request_focus();
            } else {
                if name != new_name {
                    file.custom_name = Some(new_name);
                }
                return true;
            }
        }
        false
    }
}

impl List {
    pub(super) fn invalid(&self) -> bool {
        self.editing.as_ref().is_some_and(|e| e.invalid)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        items: &mut [Input],
        removable: bool,
        c: Palette,
    ) -> Option<usize> {
        let count = items.len();
        self.expanded &= count > 4;
        let mut remove = None;
        let mut start = None;
        let first_pdf = items.iter().position(|f| f.convert == Target::Merge);
        ScrollArea::vertical()
            .id_salt(("batch-files", self.expanded))
            .max_height(if self.expanded { 216. } else { 123. })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                for (i, file) in items
                    .iter_mut()
                    .take(if self.expanded { count } else { 4 })
                    .enumerate()
                {
                    let (a, _) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 8., 30.), Sense::hover());
                    let name = file.batch_name();
                    mark(
                        ui.painter(),
                        a.left_center() + vec2(13., 0.),
                        menu()[file_kind(&name, false)].0,
                        15.,
                        c.sub,
                    );
                    if let Some(edit) = &mut self.editing
                        && edit.index == i
                    {
                        if edit.show(ui, a, file, c) {
                            self.editing = None;
                        }
                        continue;
                    }
                    let right = a.right() - if removable { 30. } else { 0. };
                    let left = a.left() + 30.;
                    if !file.issue.is_empty() {
                        let message = format!("{}. {name} — {}", i + 1, file.issue);
                        let area = a.with_min_x(left).with_max_x(right);
                        clipped(ui.painter(), area, &message, font(13.), c.red);
                        ui.interact(area, ui.id().with(("issue", i)), Sense::hover())
                            .on_hover_text(message);
                    } else {
                        let editable = file.convert != Target::Merge || first_pdf == Some(i);
                        let end = right - 143.;
                        let area = a
                            .with_min_x(left)
                            .with_max_x(end - if file.size > 0 { 76. } else { 4. });
                        let r = ui.interact(
                            area,
                            ui.id().with(("name", i)),
                            if editable {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let color = if editable && r.hovered() {
                            c.gold
                        } else {
                            c.fg
                        };
                        filename_label(ui.painter(), area, &name, font(13.5), color);
                        if editable {
                            if r.on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(tr_format!("Đổi tên · {name}", "Rename · {name}"))
                                .clicked()
                                || tool(
                                    ui,
                                    rect(right - 30., a.top(), 30., 30.),
                                    "pencil",
                                    tr!("Đổi tên tệp", "Rename file"),
                                    c,
                                )
                            {
                                start = Some(Edit {
                                    index: i,
                                    stem: split_filename(&name).0.into(),
                                    focus: true,
                                    invalid: false,
                                });
                            }
                        } else {
                            r.on_hover_text(tr_format!(
                                "{name}\nĐổi tên PDF ở ảnh đầu tiên.",
                                "{name}\nRename the PDF on the first image."
                            ));
                        }
                        let p = ui.painter();
                        if file.size > 0 {
                            p.text(
                                pos2(end - 8., a.center().y),
                                Align2::RIGHT_CENTER,
                                bytes(file.size),
                                font(12.),
                                c.sub,
                            );
                        }
                        let changed = file.convert.needed(&file.source_name());
                        if !changed {
                            mark(p, pos2(end + 9., a.center().y), "check", 14., c.success);
                        }
                        clipped(
                            p,
                            rect(end + 21., a.top(), 92., 30.),
                            &conversion::summary(file),
                            font(12.5),
                            if changed { c.gold } else { c.sub },
                        );
                    }
                    if removable
                        && tool(
                            ui,
                            rect(right, a.top(), 30., 30.),
                            "x",
                            tr!("Bỏ khỏi lượt tải", "Remove from download"),
                            c,
                        )
                    {
                        remove = Some(i);
                    }
                }
            });
        if self.invalid() {
            ui.colored_label(
                c.red,
                tr!(
                    "Tên tệp không hợp lệ. Kiểm tra ký tự và độ dài (tối đa 130 ký tự).",
                    "Invalid file name. Check the characters and length (up to 130 characters)."
                ),
            );
        } else if start.is_some() {
            self.editing = start;
            ui.ctx().request_repaint();
        }
        if count > 4 {
            let (a, r) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
            let r = r.on_hover_cursor(CursorIcon::PointingHand);
            let (icon, label) = if self.expanded {
                ("chevron-up", tr!("Thu gọn", "Compact"))
            } else {
                ("chevron-down", tr!("Xem thêm", "Show more"))
            };
            let p = ui.painter();
            p.rect_filled(a, 7., if r.hovered() { c.tint } else { c.raised });
            let title = p.text(a.center(), Align2::CENTER_CENTER, label, bold(13.), c.fg);
            mark(p, title.right_center() + vec2(15., 0.), icon, 15., c.gold);
            if r.clicked() && !self.invalid() {
                self.expanded = !self.expanded;
            }
        }
        if self.invalid() { None } else { remove }
    }
}
