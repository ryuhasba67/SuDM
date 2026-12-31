use super::preferences::{card, heading, hint};
use super::*;

fn bottom(ui: &mut Ui, ok: &str, ic: &str, c: Palette) -> (bool, bool) {
    ui.add_space(12.);
    let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    let cancel = chip(
        ui,
        rect(a.right() - 235., a.top(), 80., 36.),
        "",
        "Hủy",
        false,
        c,
    )
    .clicked();
    let yes = chip(
        ui,
        rect(a.right() - 146., a.top(), 146., 36.),
        ic,
        ok,
        true,
        c,
    )
    .clicked();
    (cancel, yes)
}
fn field(ui: &mut Ui, title: &str, s: &mut String, hint: &str) {
    ui.label(title);
    ui.add(
        TextEdit::singleline(s)
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(9, 7))
            .hint_text(hint),
    );
}
fn editor(ui: &mut Ui, cat: &mut Category, path: &mut String, c: Palette) {
    field(ui, "Tên danh mục", &mut cat.name, "Ví dụ: Dự án");
    field(ui, "Loại tệp", &mut cat.extensions, ".zip, .rar, .7z");
    field(
        ui,
        "Địa chỉ chứa",
        &mut cat.addresses,
        "example.org, *.example.com/*",
    );
    field(
        ui,
        "Tên tệp chứa",
        &mut cat.names,
        "báo cáo, invoice*, *.backup.zip",
    );
    hint(
        ui,
        "Phân cách bằng dấu phẩy. Dùng * để khớp chuỗi bất kỳ. Bỏ trống nhóm không cần kiểm tra.",
        c,
    );
    ui.horizontal(|ui| {
        ui.label("Khớp");
        ComboBox::from_id_salt("match")
            .width(178.)
            .selected_text(if cat.all {
                "Tất cả nhóm"
            } else {
                "Bất kỳ nhóm nào"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut cat.all, false, "Bất kỳ nhóm nào");
                ui.selectable_value(&mut cat.all, true, "Tất cả nhóm");
            });
        ui.add_space(12.);
        ui.label("Màu");
        ui.color_edit_button_srgb(&mut cat.color);
    });
    ui.label("Thư mục đích");
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(path)
                .desired_width(ui.available_width() - 92.)
                .margin(Margin::symmetric(9, 7))
                .hint_text("Tên thư mục con hoặc đường dẫn đầy đủ"),
        );
        if ui.button("Chọn…").clicked()
            && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
            *path = p.display().to_string()
        }
    });
}
impl Desktop {
    fn update_dialog(&mut self, ui: &mut Ui, c: Palette) -> bool {
        let mut m = self.manager.lock().unwrap();
        let blocked = m.update_blocked();
        let u = &mut m.updates;
        let Some((version, notes)) = &u.changes else {
            return true;
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{}  →  {version}", crate::update::VERSION))
                    .font(bold(23.))
                    .color(c.gold),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                hint(ui, &format!("GitHub  ·  {}", bytes(u.size)), c);
            });
        });
        ui.add_space(4.);
        card(ui, c, |ui| {
            ui.label(RichText::new("Có gì mới?").font(bold(14.)));
            ScrollArea::vertical()
                .id_salt("release")
                .max_height(128.)
                .show(ui, |ui| {
                    for line in notes
                        .lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.starts_with('#'))
                    {
                        ui.add(Label::new(line.trim_start_matches("- ").replace("**", "")).wrap());
                    }
                });
        });
        ui.add_space(6.);
        if let Some(f) = u.progress {
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.), Sense::hover());
            bar(ui, a, f, c);
            ui.horizontal(|ui| {
                ui.label(&u.status);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}%", (f * 100.).round() as u32))
                            .font(bold(15.))
                            .color(c.gold),
                    );
                });
            });
        } else if u.failed {
            ui.colored_label(c.red, &u.status);
        } else if u.busy || u.request.is_some() {
            ui.label("Đang kiểm tra GitHub…");
        }
        hint(
            ui,
            if blocked || (u.ready() && u.restart) {
                "SuDM sẽ mở lại sau khi hoàn tất tải và đóng các hộp thoại trình duyệt."
            } else {
                "SuDM chỉ mở lại sau khi kiểm tra gói và cài xong. Sau đó hãy tải lại tiện ích."
            },
            c,
        );
        ui.horizontal(|ui| {
            let inactive = &mut ui.visuals_mut().widgets.inactive;
            inactive.bg_stroke = Stroke::new(1_f32, c.sub);
            inactive.corner_radius = 3.into();
            let mut hidden = u.hide_dialog;
            if ui
                .checkbox(&mut hidden, "Không hiển thị lại cho đến lần bật máy sau")
                .changed()
            {
                match crate::shell::set_update_dialog_hidden(hidden) {
                    Ok(()) => u.hide_dialog = hidden,
                    Err(e) => self.message = format!("Không lưu được tùy chọn nhắc cập nhật · {e}"),
                }
            }
        });
        ui.add_space(9.);
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        let later = if u.busy || u.ready() {
            "Để khi thoát"
        } else {
            "Để sau"
        };
        let close = chip(ui, rect(a.left(), a.top(), 119., 36.), "", later, false, c).clicked();
        if u.restart {
            text(
                ui.painter(),
                pos2(a.left() + 145., a.center().y),
                if u.ready() {
                    "Đang chờ để mở lại SuDM…"
                } else {
                    "Sẽ mở lại khi cập nhật xong"
                },
                bold(14.),
                c.gold,
            );
        } else if !u.busy || u.progress.is_some() {
            let label = if u.failed {
                "Thử lại"
            } else if u.ready() {
                "Cài và mở lại"
            } else {
                "Cập nhật và mở lại"
            };
            if chip(
                ui,
                rect(a.right() - 195., a.top(), 195., 36.),
                "refresh-cw",
                label,
                true,
                c,
            )
            .clicked()
            {
                u.install();
            }
        }
        close
    }
    pub(super) fn connection(&mut self, ui: &mut Ui, c: Palette) {
        let ext = self.manager.lock().unwrap().extension_version.clone();
        let (color, label) = if !self.online {
            (
                c.red,
                "Không mở được cổng 47821. Hãy kiểm tra trước khi ghép nối.",
            )
        } else if ext.as_deref() == Some(crate::update::VERSION) {
            (c.success, "Đã nhận yêu cầu từ tiện ích cùng phiên bản")
        } else {
            (c.gold, "Sẵn sàng nhận liên kết từ trình duyệt")
        };
        ui.colored_label(color, label);
        ui.add_space(7.);
        ui.label("1. Bật chế độ nhà phát triển trong trang quản lý tiện ích, chọn Tải tiện ích đã giải nén rồi chọn thư mục extension.");
        if let Ok(exe) = std::env::current_exe() {
            let path = exe.with_file_name("extension");
            let version = crate::update::VERSION;
            if let Some(ext) = ext
                && ext != version
            {
                let ext = if ext.is_empty() { "bản cũ" } else { &ext };
                ui.colored_label(c.red, format!("SuDM {version} · Tiện ích {ext}. Nếu tải lại vẫn lệch phiên bản, hãy nạp đúng thư mục bên dưới và ghép nối lại."));
            } else {
                hint(
                    ui,
                    &format!("SuDM {version} chỉ cập nhật tiện ích trong thư mục này."),
                    c,
                );
            }
            ui.add(
                Label::new(path.display().to_string())
                    .wrap()
                    .selectable(true),
            );
            ui.horizontal(|ui| {
                if ui.button("Mở thư mục extension").clicked() {
                    self.result(notice::folder(&path));
                }
                if ui.button("Sao chép đường dẫn").clicked() {
                    ui.ctx().copy_text(path.display().to_string());
                }
            });
        }
        ui.add_space(8.);
        ui.label("2. Ghim SuDM trên trình duyệt rồi dán mã ghép nối này vào tiện ích.");
        ui.horizontal(|ui| {
            if ui.button("Sao chép mã").clicked() {
                ui.ctx()
                    .copy_text(self.manager.lock().unwrap().token.clone());
                self.copied_code = Some(std::time::Instant::now());
            }
            if self
                .copied_code
                .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
            {
                ui.colored_label(c.success, "Đã sao chép mã");
            } else {
                hint(ui, "Mã ghép nối được ẩn. Không chia sẻ mã này.", c);
            }
        });
        ui.add_space(8.);
        hint(
            ui,
            "3. Tải lại trang đang xem rồi rê chuột lên video hoặc ảnh. Giữ SuDM mở trong lúc gửi liên kết.",
            c,
        );
        ui.add_space(8.);
        if ui.button("Đổi mã và ngắt các ghép nối cũ").clicked() {
            self.copied_code = None;
            self.act("rotate", "")
        }
    }
    pub(super) fn collision_dialog(
        &self,
        ctx: &Context,
        conflict: crate::manager::Collision,
        c: Palette,
    ) {
        use crate::manager::Decision;
        let mut answer = None;
        let modal = Modal::new(Id::new(("file-collision", conflict.id)))
            .frame(
                Frame::new()
                    .inner_margin(22)
                    .corner_radius(15)
                    .stroke(Stroke::new(1_f32, c.line))
                    .fill(c.side),
            )
            .backdrop_color(C::from_black_alpha(158))
            .show(ctx, |ui| {
                ui.set_width(478.);
                heading(ui, "file", "Tệp trùng tên", c);
                ui.add_space(6.);
                ui.label("Đã có tệp cùng tên tại nơi lưu. Bạn muốn lưu thế nào?");
                ScrollArea::vertical().max_height(244.).show(ui, |ui| {
                    card(ui, c, |ui| {
                        let name = conflict
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();
                        ui.add(Label::new(RichText::new(name).font(bold(15.))).wrap());
                        if let Some(folder) = conflict.path.parent() {
                            ui.add(
                                Label::new(
                                    RichText::new(folder.display().to_string()).color(c.sub),
                                )
                                .wrap(),
                            );
                        }
                        ui.separator();
                        ui.label("Tên mới nếu giữ cả hai");
                        ui.add(
                            Label::new(RichText::new(&conflict.alternative).color(c.gold)).wrap(),
                        );
                    })
                });
                if conflict.can_replace {
                    ui.colored_label(c.red, "Ghi đè sẽ thay thế tệp cũ bằng tệp vừa tải.");
                } else {
                    hint(ui, "Không thể ghi đè mục này. Hãy lưu thành tệp mới.", c);
                }
                ui.add_space(8.);
                let (a, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
                if conflict.can_replace
                    && chip(
                        ui,
                        rect(a.left(), a.top(), 118., 36.),
                        "",
                        "Ghi đè",
                        false,
                        c,
                    )
                    .clicked()
                {
                    answer = Some(Decision::Replace);
                }
                if chip(
                    ui,
                    rect(a.right() - 181., a.top(), 181., 36.),
                    "copy",
                    "Lưu thành tệp mới",
                    true,
                    c,
                )
                .clicked()
                {
                    answer = Some(Decision::KeepBoth);
                }
            });
        if modal.should_close() {
            answer = Some(Decision::KeepBoth);
        }
        if let Some(choice) = answer {
            self.manager
                .lock()
                .unwrap()
                .answer_collision(conflict.id, choice);
            ctx.request_repaint();
        }
    }
    pub(super) fn dialog(&mut self, ctx: &Context, dlg: Dialog, c: Palette, s: &Settings) {
        let selected = match &dlg {
            Dialog::Detail(id) | Dialog::Remove(id, _) if !id.is_empty() => self
                .manager
                .lock()
                .unwrap()
                .jobs
                .iter()
                .find(|j| &j.id == id)
                .cloned(),
            _ => None,
        };
        let (ic, title) = match &dlg {
            Dialog::Add if !self.browser.is_empty() => ("download", "Tải xuống từ trình duyệt"),
            Dialog::Add => ("plus", "Thêm liên kết"),
            Dialog::Bulk => ("layers", "Thêm nhiều liên kết"),
            Dialog::Bandwidth => ("gauge", "Giới hạn tốc độ chung"),
            Dialog::Schedule => ("clock-3", "Lịch tải và thao tác sau khi tải"),
            Dialog::BatchResult(..) => ("layers", "Kết quả thêm tệp"),
            Dialog::Detail(_) => (
                "download",
                if selected.as_ref().is_some_and(|j| j.status == Done) {
                    "Tải xuống hoàn tất"
                } else {
                    "Chi tiết lượt tải"
                },
            ),
            Dialog::Connect => ("puzzle", "Tiện ích trình duyệt"),
            Dialog::Update => ("refresh-cw", "Cập nhật SuDM"),
            Dialog::Category(i) => (
                "tag",
                if self.draft.as_ref().is_some_and(|d| *i < d.categories.len()) {
                    "Sửa danh mục"
                } else {
                    "Thêm danh mục"
                },
            ),
            Dialog::Remove(..) => ("trash", "Gỡ khỏi danh sách"),
            Dialog::DeleteCategory(_) => ("trash", "Xóa danh mục"),
            Dialog::Reset => ("rotate-ccw", "Khôi phục danh mục"),
        };
        let mut close = false;
        let mut next = None;
        let standalone = self.standalone;
        let content_height = if standalone {
            self.dialog_max - 45.
        } else {
            ctx.content_rect().height() - 125.
        };
        let dialog_id = Id::new(("dialog", ic));
        let area = Modal::default_area(dialog_id)
            .default_size(vec2(568., ctx.content_rect().height() - 32.));
        let response = Modal::new(dialog_id)
            .area(area)
            .frame(if standalone {
                Frame::new().inner_margin(22).fill(c.side)
            } else {
                Frame::new().inner_margin(22).corner_radius(15).stroke(Stroke::new(1_f32, c.line)).fill(c.side)
            })
            .backdrop_color(if standalone { C::TRANSPARENT } else { C::from_black_alpha(158) })
            .show(ctx, |ui| {
                ui.set_width(524.);
                if !standalone {
                    ui.horizontal(|ui| {
                        heading(ui, ic, title, c);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (a, _) = ui.allocate_exact_size(vec2(28., 28.), Sense::hover());
                            close = tool(ui, a, "x", "Đóng", c);
                        });
                    });
                    ui.add_space(7.);
                }
                if matches!(dlg, Dialog::Add) {
                    let (inputs, enter) = ScrollArea::vertical()
                        .id_salt("download-content")
                        .max_height(content_height - 62.)
                        .show(ui, |ui| {
                            let form = self.download_form(ui, s, c);
                            if !self.message.is_empty() {
                                ui.colored_label(c.red, &self.message);
                            }
                            form
                        }).inner;
                    let scheduled = s.wait_until().map(|h| format!("Tải lúc {}", crate::manager::Daily::time(h)));
                    let (cancel, yes) = bottom(ui, scheduled.as_deref().unwrap_or("Bắt đầu tải"),
                        if scheduled.is_some() { "clock-3" } else { "download" }, c);
                    close |= cancel;
                    if (yes || enter) && !self.bulk.list.invalid() {
                        let result = {
                            let mut m = self.manager.lock().unwrap();
                            let count = inputs.len();
                            m.add_batch(inputs, self.choice).map(|errors| {
                                if !errors.is_empty() {
                                    next = Some(Dialog::BatchResult(count, errors));
                                } else if standalone && count == 1 {
                                    next = m.pending.take().map(Dialog::Detail);
                                }
                            })
                        };
                        if self.result(result) {
                            self.filter = 0;
                            self.query.clear();
                            close = true;
                        }
                    }
                    return;
                }
                ScrollArea::vertical()
                    .id_salt(("details", ic))
                    .min_scrolled_height(content_height)
                    .max_height(content_height)
                    .show(ui, |ui| {
                        ui.set_width(510.);
                        match dlg {
                            Dialog::Bulk => {
                                let inputs = self.bulk.form(ui, &self.manager, &mut self.options, c);
                                let scheduled = s.wait_until().map(|h| format!("Tải lúc {}",crate::manager::Daily::time(h)));
                                let label = if self.bulk.hold { "Xếp hàng" } else { scheduled.as_deref().unwrap_or("Bắt đầu tải") };
                                let (cancel, yes) = bottom(ui, label, "layers", c);
                                close |= cancel;
                                if yes {
                                    let result = inputs.and_then(|items| {
                                        let count = items.len();
                                        let errors = self.manager.lock().unwrap().add_batch(items,None)?;
                                        if !errors.is_empty() {
                                            next = Some(Dialog::BatchResult(count,errors));
                                        }
                                        Ok(())
                                    });
                                    if self.result(result) {
                                        self.filter = 0;
                                        self.query.clear();
                                        close = true;
                                    }
                                }
                            }
                            Dialog::Schedule => {
                                self.schedule.form(ui, c);
                                let (cancel, yes) = bottom(ui, "Áp dụng", "check", c);
                                close |= cancel;
                                if yes {
                                    let result = self.schedule.apply(&self.manager);
                                    close |= self.result(result);
                                }
                            }
                            Dialog::Bandwidth => {
                                bulk::global(ui, &mut self.cap, c);
                                let (cancel, yes) = bottom(ui, "Áp dụng", "gauge", c);
                                close |= cancel;
                                if yes {
                                    let mut settings = s.clone();
                                    settings.limit_kib = self.cap;
                                    let result = self.manager.lock().unwrap().configure(settings);
                                    close |= self.result(result);
                                }
                            }
                            Dialog::Add=>unreachable!(),
                            Dialog::BatchResult(count, ref errors) => {
                                ui.heading(format!("Đã thêm {}/{count} tệp vào hàng đợi", count - errors.len()));
                                ui.label("Các tệp bị bỏ qua");
                                for error in errors {
                                    ui.colored_label(c.red, error);
                                }
                                close |= ui.button("Đóng").clicked();
                            }
                            Dialog::Connect => self.connection(ui, c),
                            Dialog::Update => close |= self.update_dialog(ui, c),
                            Dialog::Detail(_) => {
                                if let Some(j) = &selected {
                                    close |= self.detail(ui, j, c)
                                } else {
                                    close = true
                                }
                            }
                            Dialog::Category(i) => {
                                editor(ui, &mut self.edit, &mut self.edit_folder, c);
                                let (cancel, yes) = bottom(ui, "Áp dụng", "check", c);
                                close |= cancel;
                                if yes {
                                    self.edit.name = self.edit.name.trim().into();
                                    self.edit.folder = PathBuf::from(self.edit_folder.trim());
                                    if let Some(s) = &mut self.draft {
                                        let mut proposed = s.clone();
                                        if i == s.categories.len() {
                                            proposed.categories.push(self.edit.clone())
                                        } else {
                                            proposed.categories[i] = self.edit.clone()
                                        }
                                        match proposed.validate() {
                                            Ok(()) => {
                                                *s = proposed;
                                                close = true
                                            }
                                            Err(e) => self.message = e.to_string(),
                                        }
                                    }
                                }
                            }
                            Dialog::Remove(ref id, mut delete_file) => {
                                if id.is_empty() {
                                    ui.label("Gỡ tất cả lượt tải đã hoàn tất? Các tệp trên ổ đĩa vẫn được giữ.");
                                } else if let Some(j) = &selected {
                                    ui.add(Label::new(RichText::new(&j.name).font(bold(16.))).wrap());
                                    hint(ui, &j.folder.display().to_string(), c);
                                    if j.status == Done {
                                        ui.add_space(6.);
                                        if ui.checkbox(&mut delete_file, "Xóa cả tệp trên ổ đĩa").changed() {
                                            self.modal = Some(Dialog::Remove(id.clone(), delete_file));
                                            self.message.clear();
                                        }
                                        if delete_file {
                                            ui.colored_label(c.red, "Tệp sẽ bị xóa vĩnh viễn, không qua Thùng rác.");
                                            if !j.has_file_stamp() {
                                                hint(ui, "Lịch sử cũ chỉ cho phép đối chiếu tên, thư mục và dung lượng. Hãy kiểm tra tệp trước khi xóa.", c);
                                            }
                                        } else {
                                            hint(ui, "Chỉ gỡ khỏi danh sách. Tệp trên ổ đĩa vẫn được giữ.", c);
                                        }
                                    } else {
                                        ui.label("Gỡ mục này và các phần tải dở?");
                                    }
                                }
                                let (cancel, yes) = bottom(ui, if delete_file {"Gỡ và xóa tệp"} else {"Gỡ mục"}, "trash", c);
                                if yes {
                                    let result = {
                                        let mut m = self.manager.lock().unwrap();
                                        if id.is_empty() { m.action("clear", "") } else { m.remove(id, delete_file) }
                                    };
                                    close |= self.result(result);
                                }
                                close |= cancel;
                            }
                            Dialog::DeleteCategory(i) => {
                                ui.label("Xóa quy tắc của danh mục này? Thư mục và các tệp đã tải vẫn được giữ nguyên.");
                                let (cancel, yes) = bottom(ui, "Xóa danh mục", "trash", c);
                                if yes && let Some(s) = &mut self.draft {
                                    s.categories.remove(i);
                                }
                                close |= cancel || yes;
                            }
                            Dialog::Reset => {
                                ui.label("Thay tất cả quy tắc hiện tại bằng 6 danh mục mặc định?");
                                let (cancel, yes) = bottom(ui, "Khôi phục", "rotate-ccw", c);
                                if yes && let Some(s) = &mut self.draft {
                                    s.categories = category::defaults()
                                }
                                close |= cancel || yes;
                            }
                        }
                        if !self.message.is_empty() {
                            ui.colored_label(c.red, &self.message);
                        }
                    });
            });
        if standalone {
            self.dialog_height = response.response.rect.height().ceil();
        }
        if close || response.should_close() {
            if matches!(dlg, Dialog::Update) {
                self.manager.lock().unwrap().updates.restart = false;
            }
            self.browser.clear();
            self.bulk = Default::default();
            self.options = Default::default();
            self.replacement = None;
            self.preview = Default::default();
            self.modal = next;
            self.message.clear();
        } else if (response.response.rect.center().y - ctx.content_rect().center().y).abs() > 1.0 {
            // The modal anchor uses the previous frame's height. Recenter immediately
            // when the first Range response supplies the actual number of lanes.
            ctx.request_discard("Recenter resized dialog");
        }
    }
    fn recovery(&mut self, ui: &mut Ui, j: &Job, c: Palette) {
        if let Some(time) = j.retry_at {
            let seconds = time
                .saturating_duration_since(std::time::Instant::now())
                .as_secs()
                + 1;
            ui.colored_label(
                c.gold,
                format!(
                    "Kết nối bị gián đoạn · Thử lại lần {}/6 sau {seconds} giây",
                    j.retries
                ),
            );
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        if !j.media && j.local_file.is_none() {
            hint(
                ui,
                match j.resumable {
                    Some(true) => "Có thể tải tiếp nếu máy chủ xác nhận tệp chưa thay đổi.",
                    Some(false) => {
                        "Nguồn không hỗ trợ tải tiếp an toàn. Khi tiếp tục sẽ tải lại từ đầu."
                    }
                    None => "Chưa xác định được khả năng tải tiếp.",
                },
                c,
            );
        }
        if !matches!(j.status, Paused | Error) {
            return;
        }
        let mut focus_link = false;
        ui.horizontal_wrapped(|ui| {
            let source = if j.source_page.is_some() || j.media {
                "Mở trang nguồn"
            } else {
                "Mở trang chủ"
            };
            if j.local_file.is_none() && ui.button(source).clicked() {
                self.result(notice::source(j));
            }
            if !j.media
                && j.local_file.is_none()
                && j.convert != crate::convert::Target::Merge
                && ui.button("Thay liên kết").clicked()
            {
                self.replacement = Some((j.id.clone(), String::new()));
                focus_link = true;
            }
            if ui
                .button("Đổi nơi lưu")
                .on_hover_text(
                    "Chọn thư mục mới rồi tiếp tục tải. Chuyển cả các phần HTTP đã xác minh.",
                )
                .clicked()
                && let Some(folder) = rfd::FileDialog::new()
                    .set_title("Chọn nơi lưu mới và tiếp tục tải")
                    .pick_folder()
            {
                let result = self
                    .manager
                    .lock()
                    .unwrap()
                    .recover(&j.id, None, Some(folder));
                if self.result(result) {
                    self.replacement = None;
                    self.message.clear();
                }
            }
        });
        if let Some((id, url)) = &mut self.replacement
            && id == &j.id
            && !j.media
        {
            let field = ui.add(
                TextEdit::singleline(url)
                    .id_salt(("replacement", &j.id))
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .hint_text("Dán liên kết HTTP/HTTPS mới của cùng tệp"),
            );
            if focus_link {
                field.request_focus();
            }
            hint(
                ui,
                "Nếu không xác minh được tệp, SuDM giữ nguyên phần tải dở.",
                c,
            );
            let mut cancel = false;
            let mut submit = false;
            ui.horizontal(|ui| {
                submit = ui.button("Kiểm tra và tiếp tục").clicked();
                cancel = ui.button("Hủy thay đổi").clicked();
            });
            if submit {
                let result = self.manager.lock().unwrap().recover(&j.id, Some(url), None);
                cancel = self.result(result);
            }
            if cancel {
                self.replacement = None;
                self.message.clear();
            }
        }
    }
    fn detail(&mut self, ui: &mut Ui, j: &Job, c: Palette) -> bool {
        let done = j.status == Done;
        ui.label(RichText::new(&j.name).font(bold(17.)));
        hint(ui, &j.folder.display().to_string(), c);
        if !j.error.is_empty() {
            ui.colored_label(c.red, &j.error);
        }
        if !done && j.converting.is_none() {
            let waiting = self.manager.lock().unwrap().settings.wait_until();
            if j.status == Queued
                && let Some(hour) = waiting
            {
                ui.colored_label(
                    c.gold,
                    format!(
                        "Chờ đến {} theo lịch tải.",
                        crate::manager::Daily::time(hour)
                    ),
                );
            } else {
                self.recovery(ui, j, c);
            }
            self.tuning(ui, j, c);
        }
        ui.add_space(6.);
        let accent = if done { c.success } else { c.gold };
        card(ui, c, |ui| {
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
            text(
                ui.painter(),
                a.left_center(),
                match j.status {
                    Pausing => "Đang tạm dừng",
                    Running if j.relocate.is_some() => "Đang đổi nơi lưu",
                    Running if j.replacement.is_some() => "Đang xác minh liên kết mới",
                    Queued if j.retry_at.is_some() => "Chờ kết nối lại",
                    Running if j.converting.is_some() => "Đang đổi định dạng",
                    Running if j.total == j.bytes && j.total > 0 => "Đang hoàn thiện",
                    _ => MENU[status(j)].1,
                },
                bold(14.),
                accent,
            );
            ui.painter().text(
                a.right_center(),
                Align2::RIGHT_CENTER,
                if measurable(j) {
                    format!("{:.1}%", pct(j) * 100.)
                } else {
                    "—".to_string()
                },
                bold(20.),
                accent,
            );
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.), Sense::hover());
            job_bar(ui, a, j, Palette { gold: accent, ..c });
            let mut stats = vec![
                ("Đã tải", bytes(j.bytes)),
                (
                    "Dung lượng",
                    if j.total > 0 {
                        bytes(j.total)
                    } else {
                        "—".into()
                    },
                ),
            ];
            if j.converting.is_some() || done && j.convert != crate::convert::Target::Keep {
                stats = vec![
                    ("Định dạng", conversion_label(j)),
                    (if done { "Dung lượng" } else { "Đã tải" }, bytes(j.bytes)),
                    ("Thời gian", elapsed_label(j)),
                ];
                if done && let Some(at) = &j.completed_at {
                    stats.push(("Hoàn tất lúc", at.time.clone()));
                }
            } else if done {
                stats.extend([
                    ("Thời gian tải", elapsed_label(j)),
                    (
                        "Hoàn tất lúc",
                        j.completed_at
                            .as_ref()
                            .map_or_else(|| "—".into(), |at| at.time.clone()),
                    ),
                ]);
            } else {
                let eta = remaining_time(j).unwrap_or_else(|| "—".into());
                stats.extend([
                    ("Tốc độ", format!("{}/s", bytes(j.speed))),
                    ("Còn lại", eta),
                ]);
            }
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.), Sense::hover());
            for (i, (k, v)) in stats.iter().enumerate() {
                let x = a.left() + a.width() / stats.len() as f32 * i as f32;
                text(ui.painter(), pos2(x, a.top() + 15.), k, font(12.), c.sub);
                text(ui.painter(), pos2(x, a.top() + 39.), v, bold(14.), c.fg);
            }
        });
        let (a, r) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.expanded = !self.expanded
        }
        mark(
            ui.painter(),
            a.left_center() + vec2(10., 0.),
            if self.expanded {
                "chevron-up"
            } else {
                "chevron-down"
            },
            17.,
            c.gold,
        );
        let t = if j.media {
            "Chi tiết phân đoạn".into()
        } else {
            format!(
                "Chi tiết luồng  ·  {} luồng, {} phần",
                j.lanes,
                j.parts.len()
            )
        };
        text(
            ui.painter(),
            a.left_center() + vec2(28., 0.),
            t,
            bold(14.),
            c.fg,
        );
        if self.expanded {
            if let Some((n, total)) = j.fragments {
                ui.label(format!("Phân đoạn {n} / {total}"));
                let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
                bar(ui, a, n as f32 / total as f32, c)
            } else if j.media {
                hint(ui, "Nguồn này chưa cung cấp số phân đoạn riêng.", c)
            } else if j.parts.is_empty() {
                hint(ui, "Chưa có dữ liệu phân luồng.", c)
            } else {
                ScrollArea::vertical()
                    .id_salt("lanes")
                    .min_scrolled_height(if self.standalone {
                        236.
                    } else {
                        (ui.ctx().content_rect().height() - 470.).clamp(88., 236.)
                    })
                    .max_height(if self.standalone {
                        236.
                    } else {
                        (ui.ctx().content_rect().height() - 470.).clamp(88., 236.)
                    })
                    .show(ui, |ui| {
                        for (i, part) in j.parts.iter().enumerate() {
                            let (a, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width() - 10., 23.),
                                Sense::hover(),
                            );
                            let ratio = if part.size > 0 {
                                part.bytes as f32 / part.size as f32
                            } else if done {
                                1.
                            } else {
                                0.
                            };
                            let y = a.center().y;
                            text(
                                ui.painter(),
                                a.left_center(),
                                format!("Phần {:02}", i + 1),
                                font(12.5),
                                c.sub,
                            );
                            bar(
                                ui,
                                rect(a.left() + 72., y - 3., a.width() - 298., 6.),
                                ratio,
                                c,
                            );
                            text(
                                ui.painter(),
                                pos2(a.right() - 210., y),
                                format!("{:.0}%", ratio * 100.),
                                font(12.5),
                                c.gold,
                            );
                            ui.painter().text(
                                a.right_center(),
                                Align2::RIGHT_CENTER,
                                format!(
                                    "{} / {}",
                                    bytes(part.bytes),
                                    if part.size > 0 {
                                        bytes(part.size)
                                    } else {
                                        "—".into()
                                    }
                                ),
                                font(12.5),
                                c.fg,
                            );
                            if part.size > 0 {
                                resp.on_hover_text(format!(
                                    "Byte {} – {}",
                                    part.start,
                                    part.start + part.size - 1
                                ));
                            }
                        }
                    });
            }
        }
        if ui
            .collapsing("Đường dẫn nguồn", |ui| {
                ui.add(Label::new(&j.url).wrap().selectable(true));
            })
            .body_returned
            .is_some()
        {
            ui.add_space(4.)
        }
        ui.add_space(6.);
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        let hide = chip(
            ui,
            rect(a.left(), a.top(), 75., 36.),
            "",
            if done { "Đóng" } else { "Ẩn" },
            false,
            c,
        )
        .clicked();
        if chip(
            ui,
            rect(a.right() - 292., a.top(), 150., 36.),
            "folder-open",
            "Mở thư mục",
            false,
            c,
        )
        .clicked()
        {
            self.result(notice::open(j, false));
        }
        let busy = matches!(j.status, Running | Queued | Pausing);
        if !busy && !done && self.replacement.as_ref().is_some_and(|(id, _)| id == &j.id) {
            return hide;
        }
        let (icon, label) = if done {
            ("arrow-up", "Mở tệp")
        } else if busy {
            ("pause", "Tạm dừng")
        } else {
            ("play", "Tiếp tục")
        };
        if chip(
            ui,
            rect(a.right() - 133., a.top(), 133., 36.),
            icon,
            label,
            true,
            c,
        )
        .clicked()
        {
            if done {
                self.result(notice::open(j, true));
            } else {
                self.act(if busy { "pause" } else { "resume" }, &j.id)
            }
        }
        hide
    }
}
