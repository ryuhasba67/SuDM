use super::preferences::{card, heading, hint};
use super::*;

fn bottom(ui: &mut Ui, ok: &str, ic: &str, c: Palette) -> (bool, bool) {
    ui.add_space(12.);
    let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    let cancel = chip(
        ui,
        rect(a.right() - 235., a.top(), 80., 36.),
        "",
        tr!("Hủy", "Cancel"),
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
    field(
        ui,
        tr!("Tên danh mục", "Category name"),
        &mut cat.name,
        tr!("Ví dụ: Dự án", "e.g. Projects"),
    );
    field(
        ui,
        tr!("Loại tệp", "File type"),
        &mut cat.extensions,
        ".zip, .rar, .7z",
    );
    field(
        ui,
        tr!("Địa chỉ chứa", "URL contains"),
        &mut cat.addresses,
        "example.org, *.example.com/*",
    );
    field(
        ui,
        tr!("Tên tệp chứa", "File name contains"),
        &mut cat.names,
        tr!(
            "báo cáo, invoice*, *.backup.zip",
            "report, invoice*, *.backup.zip"
        ),
    );
    hint(
        ui,
        tr!(
            "Phân cách bằng dấu phẩy. Dùng * để khớp chuỗi bất kỳ. Bỏ trống nhóm không cần kiểm tra.",
            "Separate entries with commas. Use * as a wildcard. Leave unused groups blank."
        ),
        c,
    );
    ui.horizontal(|ui| {
        ui.label(tr!("Khớp", "Match"));
        ComboBox::from_id_salt("match")
            .width(178.)
            .selected_text(if cat.all {
                tr!("Tất cả nhóm", "All groups")
            } else {
                tr!("Bất kỳ nhóm nào", "Any group")
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut cat.all, false, tr!("Bất kỳ nhóm nào", "Any group"));
                ui.selectable_value(&mut cat.all, true, tr!("Tất cả nhóm", "All groups"));
            });
        ui.add_space(12.);
        ui.label(tr!("Màu", "Color"));
        ui.color_edit_button_srgb(&mut cat.color);
    });
    ui.label(tr!("Thư mục đích", "Destination folder"));
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(path)
                .desired_width(ui.available_width() - 92.)
                .margin(Margin::symmetric(9, 7))
                .hint_text(tr!(
                    "Tên thư mục con hoặc đường dẫn đầy đủ",
                    "Subfolder name or full path"
                )),
        );
        if ui.button(tr!("Chọn…", "Browse…")).clicked()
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
            ui.label(RichText::new(tr!("Có gì mới?", "What's new?")).font(bold(14.)));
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
            ui.label(tr!("Đang kiểm tra GitHub…", "Checking GitHub…"));
        }
        hint(
            ui,
            if blocked || (u.ready() && u.restart) {
                tr!(
                    "SuDM sẽ mở lại sau khi hoàn tất tải và đóng các hộp thoại trình duyệt.",
                    "SuDM will restart after downloads finish and browser dialogs close."
                )
            } else {
                tr!(
                    "SuDM chỉ mở lại sau khi kiểm tra gói và cài xong. Sau đó hãy tải lại tiện ích.",
                    "SuDM will restart after verifying and installing the update. Then reload the extension."
                )
            },
            c,
        );
        ui.horizontal(|ui| {
            let inactive = &mut ui.visuals_mut().widgets.inactive;
            inactive.bg_stroke = Stroke::new(1_f32, c.sub);
            inactive.corner_radius = 3.into();
            let mut hidden = u.hide_dialog;
            if ui
                .checkbox(
                    &mut hidden,
                    tr!(
                        "Không hiển thị lại cho đến lần bật máy sau",
                        "Hide until the next system startup"
                    ),
                )
                .changed()
            {
                match crate::shell::set_update_dialog_hidden(hidden) {
                    Ok(()) => u.hide_dialog = hidden,
                    Err(e) => {
                        self.message = tr_format!(
                            "Không lưu được tùy chọn nhắc cập nhật · {e}",
                            "Could not save update reminder preference · {e}"
                        )
                    }
                }
            }
        });
        ui.add_space(9.);
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        let later = if u.busy || u.ready() {
            tr!("Để khi thoát", "On exit")
        } else {
            tr!("Để sau", "Later")
        };
        let close = chip(ui, rect(a.left(), a.top(), 119., 36.), "", later, false, c).clicked();
        if u.restart {
            text(
                ui.painter(),
                pos2(a.left() + 145., a.center().y),
                if u.ready() {
                    tr!("Đang chờ để mở lại SuDM…", "Waiting to restart SuDM…")
                } else {
                    tr!("Sẽ mở lại khi cập nhật xong", "Will restart after updating")
                },
                bold(14.),
                c.gold,
            );
        } else if !u.busy || u.progress.is_some() {
            let label = if u.failed {
                tr!("Thử lại", "Retry")
            } else if u.ready() {
                tr!("Cài và mở lại", "Install and restart")
            } else {
                tr!("Cập nhật và mở lại", "Update and restart")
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
                tr!(
                    "Không mở được cổng 47821. Hãy kiểm tra trước khi ghép nối.",
                    "Cannot open port 47821. Check the port before pairing."
                ),
            )
        } else if ext.as_deref() == Some(crate::update::VERSION) {
            (
                c.success,
                tr!(
                    "Đã nhận yêu cầu từ tiện ích cùng phiên bản",
                    "Connected to a matching extension version"
                ),
            )
        } else {
            (
                c.gold,
                tr!(
                    "Sẵn sàng nhận liên kết từ trình duyệt",
                    "Ready to receive links from your browser"
                ),
            )
        };
        ui.colored_label(color, label);
        ui.add_space(7.);
        ui.label(tr!("1. Bật chế độ nhà phát triển trong trang quản lý tiện ích, chọn Tải tiện ích đã giải nén rồi chọn thư mục extension.", "1. Enable Developer mode on the extensions page, click Load unpacked and select the extension folder."));
        if let Ok(exe) = std::env::current_exe() {
            let path = exe.with_file_name("extension");
            let version = crate::update::VERSION;
            if let Some(ext) = ext
                && ext != version
            {
                let ext = if ext.is_empty() {
                    tr!("bản cũ", "older version")
                } else {
                    &ext
                };
                ui.colored_label(c.red, tr_format!("SuDM {version} · Tiện ích {ext}. Nếu tải lại vẫn lệch phiên bản, hãy nạp đúng thư mục bên dưới và ghép nối lại.", "SuDM {version} · Extension {ext}. If reloading does not fix the mismatch, load the folder below and pair again."));
            } else {
                hint(
                    ui,
                    &tr_format!(
                        "SuDM {version} chỉ cập nhật tiện ích trong thư mục này.",
                        "SuDM {version} only updates the extension in this folder."
                    ),
                    c,
                );
            }
            ui.add(
                Label::new(path.display().to_string())
                    .wrap()
                    .selectable(true),
            );
            ui.horizontal(|ui| {
                if ui
                    .button(tr!("Mở thư mục extension", "Open extension folder"))
                    .clicked()
                {
                    self.result(notice::folder(&path));
                }
                if ui.button(tr!("Sao chép đường dẫn", "Copy path")).clicked() {
                    ui.ctx().copy_text(path.display().to_string());
                }
            });
        }
        ui.add_space(8.);
        ui.label(tr!(
            "2. Ghim SuDM trên trình duyệt rồi dán mã ghép nối này vào tiện ích.",
            "2. Pin SuDM in your browser and paste this pairing code into the extension."
        ));
        ui.horizontal(|ui| {
            if ui.button(tr!("Sao chép mã", "Copy code")).clicked() {
                ui.ctx()
                    .copy_text(self.manager.lock().unwrap().token.clone());
                self.copied_code = Some(std::time::Instant::now());
            }
            if self
                .copied_code
                .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
            {
                ui.colored_label(c.success, tr!("Đã sao chép mã", "Code copied"));
            } else {
                hint(
                    ui,
                    tr!(
                        "Mã ghép nối được ẩn. Không chia sẻ mã này.",
                        "Pairing code hidden. Keep this code private."
                    ),
                    c,
                );
            }
        });
        ui.add_space(8.);
        hint(
            ui,
            tr!(
                "3. Tải lại trang đang xem rồi rê chuột lên video hoặc ảnh. Giữ SuDM mở trong lúc gửi liên kết.",
                "3. Reload the page and hover over a video or image. Keep SuDM open while sending links."
            ),
            c,
        );
        ui.add_space(8.);
        if ui
            .button(tr!(
                "Đổi mã và ngắt các ghép nối cũ",
                "Change code and disconnect existing pairings"
            ))
            .clicked()
        {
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
                heading(ui, "file", tr!("Tệp trùng tên", "File already exists"), c);
                ui.add_space(6.);
                ui.label(tr!(
                    "Đã có tệp cùng tên tại nơi lưu. Bạn muốn lưu thế nào?",
                    "A file with this name already exists. How would you like to save it?"
                ));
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
                        ui.label(tr!("Tên mới nếu giữ cả hai", "New name if you keep both"));
                        ui.add(
                            Label::new(RichText::new(&conflict.alternative).color(c.gold)).wrap(),
                        );
                    })
                });
                if conflict.can_replace {
                    ui.colored_label(
                        c.red,
                        tr!(
                            "Ghi đè sẽ thay thế tệp cũ bằng tệp vừa tải.",
                            "Overwriting will replace the existing file with the download."
                        ),
                    );
                } else {
                    hint(
                        ui,
                        tr!(
                            "Không thể ghi đè mục này. Hãy lưu thành tệp mới.",
                            "This item cannot be overwritten. Save a new file instead."
                        ),
                        c,
                    );
                }
                ui.add_space(8.);
                let (a, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
                if conflict.can_replace
                    && chip(
                        ui,
                        rect(a.left(), a.top(), 118., 36.),
                        "",
                        tr!("Ghi đè", "Overwrite"),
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
                    tr!("Lưu thành tệp mới", "Save as new file"),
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
            Dialog::Detail(id) | Dialog::Verify(id) | Dialog::Remove(id, _) if !id.is_empty() => {
                self.manager
                    .lock()
                    .unwrap()
                    .jobs
                    .iter()
                    .find(|j| &j.id == id)
                    .cloned()
            }
            _ => None,
        };
        let (ic, title) = match &dlg {
            Dialog::Add if !self.browser.is_empty() => (
                "download",
                tr!("Tải xuống từ trình duyệt", "Browser download"),
            ),
            Dialog::Add => ("plus", tr!("Thêm liên kết", "Add link")),
            Dialog::Bulk => ("layers", tr!("Thêm nhiều liên kết", "Add multiple links")),
            Dialog::Bandwidth => ("gauge", tr!("Giới hạn tốc độ chung", "Global speed limit")),
            Dialog::Schedule => (
                "clock-3",
                tr!(
                    "Lịch tải và thao tác sau khi tải",
                    "Schedule and completion actions"
                ),
            ),
            Dialog::BatchResult(..) => ("layers", tr!("Kết quả thêm tệp", "Files added")),
            Dialog::Detail(_) => (
                "download",
                if selected.as_ref().is_some_and(|j| j.status == Done) {
                    tr!("Tải xuống hoàn tất", "Download complete")
                } else {
                    tr!("Chi tiết lượt tải", "Download details")
                },
            ),
            Dialog::Connect => ("puzzle", tr!("Tiện ích trình duyệt", "Browser extension")),
            Dialog::Update => ("refresh-cw", tr!("Cập nhật SuDM", "Update SuDM")),
            Dialog::Category(i) => (
                "tag",
                if self.draft.as_ref().is_some_and(|d| *i < d.categories.len()) {
                    tr!("Sửa danh mục", "Edit category")
                } else {
                    tr!("Thêm danh mục", "Add category")
                },
            ),
            Dialog::Verify(_) => ("circle-check", tr!("Kiểm tra SHA-256", "Verify SHA-256")),
            Dialog::RemoveSelected | Dialog::Remove(..) => {
                ("trash", tr!("Gỡ khỏi danh sách", "Remove from list"))
            }
            Dialog::DeleteCategory(_) => ("trash", tr!("Xóa danh mục", "Delete category")),
            Dialog::Reset => ("rotate-ccw", tr!("Khôi phục danh mục", "Reset categories")),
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
                            close = tool(ui, a, "x", tr!("Đóng", "Close"), c);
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
                    let scheduled = s.wait_until().map(|h| tr_format!("Tải lúc {}", "Start at {}", crate::manager::Daily::time(h)));
                    let (cancel, yes) = bottom(ui, scheduled.as_deref().unwrap_or(tr!("Bắt đầu tải", "Start download")),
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
                                let scheduled = s.wait_until().map(|h| tr_format!("Tải lúc {}", "Start at {}",crate::manager::Daily::time(h)));
                                let label = if self.bulk.hold { tr!("Xếp hàng", "Queue") } else { scheduled.as_deref().unwrap_or(tr!("Bắt đầu tải", "Start download")) };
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
                                let (cancel, yes) = bottom(ui, tr!("Áp dụng", "Apply"), "check", c);
                                close |= cancel;
                                if yes {
                                    let result = self.schedule.apply(&self.manager);
                                    close |= self.result(result);
                                }
                            }
                            Dialog::Bandwidth => {
                                bulk::global(ui, &mut self.cap, c);
                                let (cancel, yes) = bottom(ui, tr!("Áp dụng", "Apply"), "gauge", c);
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
                                ui.heading(tr_format!("Đã thêm {}/{count} tệp vào hàng đợi", "Added {}/{count} files to the queue", count - errors.len()));
                                ui.label(tr!("Các tệp bị bỏ qua", "Skipped files"));
                                for error in errors {
                                    ui.colored_label(c.red, error);
                                }
                                close |= ui.button(tr!("Đóng", "Close")).clicked();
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
                                let (cancel, yes) = bottom(ui, tr!("Áp dụng", "Apply"), "check", c);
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
                            Dialog::Verify(_) => {
                                if let Some(j) = &selected {
                                    self.verify.get_or_insert_default().form(ui, j, c);
                                } else {
                                    close = true;
                                }
                            }
                            Dialog::RemoveSelected => {
                                ui.label(tr_format!("Gỡ {} lượt đã chọn khỏi danh sách?", "Remove {} selected downloads from the list?", self.selected.len()));
                                hint(ui, tr!("Giữ nguyên các tệp hoàn tất. Các phần tải dở của những lượt này sẽ bị xóa.", "Completed files will be kept. Partial files for these downloads will be deleted."), c);
                                let (cancel, yes) = bottom(ui, tr!("Gỡ mục", "Remove"), "trash", c);
                                close |= cancel;
                                if yes {
                                    let result = self.manager.lock().unwrap().remove_selected(&self.selected);
                                    if self.result(result) {
                                        self.selected.clear();
                                        close = true;
                                    }
                                }
                            }
                            Dialog::Remove(ref id, mut delete_file) => {
                                if id.is_empty() {
                                    ui.label(tr!("Gỡ tất cả lượt tải đã hoàn tất? Các tệp trên ổ đĩa vẫn được giữ.", "Clear all completed downloads? Files on disk will be kept."));
                                } else if let Some(j) = &selected {
                                    ui.add(Label::new(RichText::new(&j.name).font(bold(16.))).wrap());
                                    hint(ui, &j.folder.display().to_string(), c);
                                    if j.status == Done {
                                        ui.add_space(6.);
                                        if ui.checkbox(&mut delete_file, tr!("Xóa cả tệp trên ổ đĩa", "Also delete the file from disk")).changed() {
                                            self.modal = Some(Dialog::Remove(id.clone(), delete_file));
                                            self.message.clear();
                                        }
                                        if delete_file {
                                            ui.colored_label(c.red, tr!("Tệp sẽ bị xóa vĩnh viễn, không qua Thùng rác.", "This permanently deletes the file without using the Recycle Bin."));
                                            if !j.has_file_stamp() {
                                                hint(ui, tr!("Lịch sử cũ chỉ cho phép đối chiếu tên, thư mục và dung lượng. Hãy kiểm tra tệp trước khi xóa.", "Older records only verify the name, folder and size. Check the file before deleting it."), c);
                                            }
                                        } else {
                                            hint(ui, tr!("Chỉ gỡ khỏi danh sách. Tệp trên ổ đĩa vẫn được giữ.", "Remove from the list only. The file stays on disk."), c);
                                        }
                                    } else {
                                        ui.label(tr!("Gỡ mục này và các phần tải dở?", "Remove this item and its partial files?"));
                                    }
                                }
                                let (cancel, yes) = bottom(ui, if delete_file {tr!("Gỡ và xóa tệp", "Delete file")} else {tr!("Gỡ mục", "Remove")}, "trash", c);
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
                                ui.label(tr!("Xóa quy tắc của danh mục này? Thư mục và các tệp đã tải vẫn được giữ nguyên.", "Delete this category rule? Folders and downloaded files will be kept."));
                                let (cancel, yes) = bottom(ui, tr!("Xóa danh mục", "Delete category"), "trash", c);
                                if yes && let Some(s) = &mut self.draft {
                                    s.categories.remove(i);
                                }
                                close |= cancel || yes;
                            }
                            Dialog::Reset => {
                                ui.label(tr!("Thay tất cả quy tắc hiện tại bằng 6 danh mục mặc định?", "Replace all current rules with the six default categories?"));
                                let (cancel, yes) = bottom(ui, tr!("Khôi phục", "Reset"), "rotate-ccw", c);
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
            self.verify = None;
            self.browser.clear();
            self.bulk = Default::default();
            self.options = Default::default();
            self.replacement = None;
            self.focus_replacement = false;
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
        if j.waiting_network {
            ui.colored_label(
                c.gold,
                tr!(
                    "Chờ mạng · SuDM sẽ tự tiếp tục khi có kết nối.",
                    "Offline · SuDM will resume when you reconnect."
                ),
            );
        } else if let Some(time) = j.retry_at {
            let seconds = time
                .saturating_duration_since(std::time::Instant::now())
                .as_secs_f64()
                .ceil() as u64;
            ui.colored_label(
                c.gold,
                tr_format!(
                    "Kết nối bị gián đoạn · Thử lại lần {}/6 sau {seconds} giây",
                    "Connection interrupted · Retry {}/6 in {seconds}s",
                    j.retries
                ),
            );
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        if !j.media && j.local_file.is_none() {
            hint(
                ui,
                match j.resumable {
                    Some(true) => tr!(
                        "Có thể tải tiếp nếu máy chủ xác nhận tệp chưa thay đổi.",
                        "Can resume if the server confirms the file is unchanged."
                    ),
                    Some(false) => {
                        tr!(
                            "Nguồn không hỗ trợ tải tiếp an toàn. Khi tiếp tục sẽ tải lại từ đầu.",
                            "This source does not support safe resume. Downloads restart from the beginning."
                        )
                    }
                    None => tr!(
                        "Chưa xác định được khả năng tải tiếp.",
                        "Resume support unknown."
                    ),
                },
                c,
            );
        }
        if !matches!(j.status, Paused | Error) {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let source = if j.source_page.is_some() || j.media {
                tr!("Mở trang nguồn", "Open source page")
            } else {
                tr!("Mở trang chủ", "Open website")
            };
            if j.local_file.is_none() && ui.button(source).clicked() {
                self.result(notice::source(j));
            }
            if !j.media
                && j.local_file.is_none()
                && j.convert != crate::convert::Target::Merge
                && ui.button(tr!("Thay liên kết", "Replace link")).clicked()
            {
                self.replacement = Some((j.id.clone(), String::new()));
                self.focus_replacement = true;
            }
            if ui
                .button(tr!("Đổi nơi lưu", "Move download"))
                .on_hover_text(tr!(
                    "Chọn thư mục mới rồi tiếp tục tải. Chuyển cả các phần HTTP đã xác minh.",
                    "Select a folder and resume. Verified HTTP data moves with the download."
                ))
                .clicked()
                && let Some(folder) = rfd::FileDialog::new()
                    .set_title(tr!(
                        "Chọn nơi lưu mới và tiếp tục tải",
                        "Select a new location and resume"
                    ))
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
                    .hint_text(tr!(
                        "Dán liên kết HTTP/HTTPS mới của cùng tệp",
                        "Paste a new HTTP/HTTPS link for the same file"
                    )),
            );
            if std::mem::take(&mut self.focus_replacement) {
                field.request_focus();
            }
            hint(
                ui,
                tr!(
                    "Nếu không xác minh được tệp, SuDM giữ nguyên phần tải dở.",
                    "If verification fails, SuDM keeps your partial download."
                ),
                c,
            );
            let mut cancel = false;
            let mut submit = false;
            ui.horizontal(|ui| {
                submit = ui
                    .button(tr!("Kiểm tra và tiếp tục", "Verify and resume"))
                    .clicked();
                cancel = ui.button(tr!("Hủy thay đổi", "Cancel changes")).clicked();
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
        if done && let Some(at) = &j.completed_at {
            hint(
                ui,
                &tr_format!("Hoàn tất ngày {}", "Completed on {}", at.date),
                c,
            );
        }
        if done
            && ui
                .button(tr!("Kiểm tra SHA-256", "Verify SHA-256"))
                .clicked()
        {
            self.show(Dialog::Verify(j.id.clone()));
        }
        if !done && j.converting.is_none() {
            let waiting = self.manager.lock().unwrap().settings.wait_until();
            if j.status == Queued
                && let Some(hour) = waiting
            {
                ui.colored_label(
                    c.gold,
                    tr_format!(
                        "Chờ đến {} theo lịch tải.",
                        "Scheduled for {}.",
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
                    Pausing => tr!("Đang tạm dừng", "Pausing"),
                    Running if j.relocate.is_some() => tr!("Đang đổi nơi lưu", "Moving download"),
                    Running if j.replacement.is_some() => {
                        tr!("Đang xác minh liên kết mới", "Checking new link")
                    }
                    Queued if j.retry_at.is_some() => {
                        tr!("Chờ kết nối lại", "Waiting to reconnect")
                    }
                    Running if j.converting.is_some() => tr!("Đang đổi định dạng", "Converting"),
                    Running if j.total == j.bytes && j.total > 0 => {
                        tr!("Đang hoàn thiện", "Finishing")
                    }
                    _ => menu()[status(j)].1,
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
                (tr!("Đã tải", "Downloaded"), bytes(j.bytes)),
                (
                    tr!("Dung lượng", "Size"),
                    if j.total > 0 {
                        bytes(j.total)
                    } else {
                        "—".into()
                    },
                ),
            ];
            if j.converting.is_some() || done && j.convert != crate::convert::Target::Keep {
                stats = vec![
                    (tr!("Định dạng", "Format"), conversion_label(j)),
                    (
                        if done {
                            tr!("Dung lượng", "Size")
                        } else {
                            tr!("Đã tải", "Downloaded")
                        },
                        bytes(j.bytes),
                    ),
                    (tr!("Thời gian", "Time"), elapsed_label(j)),
                ];
                if done && let Some(at) = &j.completed_at {
                    stats.push((tr!("Hoàn tất lúc", "Finished at"), at.time.clone()));
                }
            } else if done {
                stats.extend([
                    (tr!("Thời gian tải", "Elapsed"), elapsed_label(j)),
                    (
                        tr!("Hoàn tất lúc", "Finished at"),
                        j.completed_at
                            .as_ref()
                            .map_or_else(|| "—".into(), |at| at.time.clone()),
                    ),
                ]);
            } else {
                let eta = remaining_time(j).unwrap_or_else(|| "—".into());
                stats.extend([
                    (tr!("Tốc độ", "Speed"), format!("{}/s", bytes(j.speed))),
                    (tr!("Còn lại", "Remaining"), eta),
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
        focus_ring(&r, c);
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
            tr!("Chi tiết phân đoạn", "Segment details").into()
        } else {
            tr_format!(
                "Chi tiết luồng  ·  {} luồng, {} phần",
                "Details  ·  {} connections, {} parts",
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
                ui.label(tr_format!(
                    "Phân đoạn {n} / {total}",
                    "Segment {n} / {total}"
                ));
                let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
                bar(ui, a, n as f32 / total as f32, c)
            } else if j.media {
                hint(
                    ui,
                    tr!(
                        "Nguồn này chưa cung cấp số phân đoạn riêng.",
                        "This source does not provide a segment count."
                    ),
                    c,
                )
            } else if j.parts.is_empty() {
                hint(
                    ui,
                    tr!("Chưa có dữ liệu phân luồng.", "No connection data yet."),
                    c,
                )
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
                                tr_format!("Phần {:02}", "Part {:02}", i + 1),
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
            .collapsing(tr!("Đường dẫn nguồn", "Source URL"), |ui| {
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
            if done {
                tr!("Đóng", "Close")
            } else {
                tr!("Ẩn", "Hide")
            },
            false,
            c,
        )
        .clicked();
        if chip(
            ui,
            rect(a.right() - 292., a.top(), 150., 36.),
            "folder-open",
            tr!("Mở thư mục", "Open folder"),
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
            ("arrow-up", tr!("Mở tệp", "Open file"))
        } else if busy {
            ("pause", tr!("Tạm dừng", "Pause"))
        } else {
            ("play", tr!("Tiếp tục", "Resume"))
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
