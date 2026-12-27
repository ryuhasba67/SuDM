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
    pub(super) fn connection(&mut self, ui: &mut Ui, c: Palette) {
        hint(
            ui,
            if self.online {
                "SuDM đang nhận liên kết qua 127.0.0.1:47821."
            } else {
                "Không mở được cổng 47821. Hãy kiểm tra cổng trước khi ghép nối."
            },
            c,
        );
        ui.add_space(7.);
        ui.label("1. Bật chế độ nhà phát triển trong trang quản lý tiện ích, chọn Tải tiện ích đã giải nén rồi chọn thư mục extension.");
        if ui.button("Mở thư mục extension").clicked() {
            let path = std::env::current_exe().unwrap().with_file_name("extension");
            self.result(notice::folder(if path.is_dir() {
                &path
            } else {
                std::path::Path::new("extension")
            }));
        }
        ui.add_space(8.);
        ui.label("2. Ghim SuDM trên trình duyệt rồi dán mã ghép nối này vào tiện ích.");
        let token = self.manager.lock().unwrap().token.clone();
        ui.horizontal(|ui| {
            ui.monospace(&token);
            if ui.button("Sao chép mã").clicked() {
                ui.ctx().copy_text(token);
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
            self.act("rotate", "")
        }
    }
    pub(super) fn dialog(
        &mut self,
        ctx: &Context,
        dlg: Dialog,
        c: Palette,
        s: &Settings,
        jobs: &[Job],
    ) {
        let (ic, title) = match &dlg {
            Dialog::Add if self.browser.is_some() => ("download", "Tải xuống từ trình duyệt"),
            Dialog::Add => ("plus", "Thêm liên kết"),
            Dialog::Detail(id) => (
                "download",
                if jobs.iter().any(|j| j.id == *id && j.status == Done) {
                    "Tải xuống hoàn tất"
                } else {
                    "Chi tiết lượt tải"
                },
            ),
            Dialog::Connect => ("puzzle", "Tiện ích trình duyệt"),
            Dialog::Category(i) => (
                "tag",
                if self.draft.as_ref().is_some_and(|d| *i < d.categories.len()) {
                    "Sửa danh mục"
                } else {
                    "Thêm danh mục"
                },
            ),
            Dialog::Remove(_) => ("trash", "Gỡ khỏi danh sách"),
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
                ScrollArea::vertical()
                    .id_salt(("details", ic))
                    .min_scrolled_height(content_height)
                    .max_height(content_height)
                    .show(ui, |ui| {
                        ui.set_width(510.);
                        match dlg {
                            Dialog::Add => {
                                if let Some(input) = &self.browser
                                    && let Ok(url) = crate::manager::parse_url(&input.url)
                                {
                                    ui.add(Label::new(RichText::new(input.preview(&url)).font(bold(16.)).color(c.gold)).wrap());
                                    hint(ui, url.host_str().unwrap_or_default(), c);
                                }
                                ui.label("Địa chỉ tải xuống");
                                let resp = ui.add(
                                    TextEdit::singleline(&mut self.url)
                                        .margin(Margin::symmetric(9, 8))
                                        .desired_width(f32::INFINITY)
                                        .hint_text("https://"),
                                );
                                if self.browser.is_none() && ui.memory(|m| m.focused().is_none()) && !resp.lost_focus() {
                                    resp.request_focus();
                                }
                                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                                let modes = ["Tự động nhận diện", "Tệp trực tiếp", "Video từ trang web / HLS / DASH"];
                                ui.add_space(6.);
                                ui.label("Chế độ tải");
                                ComboBox::from_id_salt("mode").width(506.).selected_text(modes[self.mode]).show_ui(ui, |ui| {
                                    for (idx, title) in modes.iter().enumerate() {
                                        ui.selectable_value(&mut self.mode, idx, *title);
                                    }
                                });
                                ui.add_space(6.);
                                ui.label("Danh mục");
                                let mut input = self.browser.clone().filter(|b| b.url == self.url.trim()).unwrap_or_default();
                                input.url = self.url.clone();
                                input.mode = ["auto", "direct", "media"][self.mode].into();
                                let auto = if s.automatic {
                                    crate::manager::parse_url(self.url.trim()).ok().and_then(|url| {
                                        let name = input.preview(&url);
                                        s.categories.iter().find(|v| v.matches(url.as_str(), &name))
                                    })
                                } else {
                                    None
                                };
                                let auto_label = auto.map(|v| format!("Tự động · {}", v.name));
                                let default = auto_label.as_deref().unwrap_or(if s.automatic { "Tự động theo quy tắc" } else { "Thư mục mặc định" });
                                let selected = match self.choice {
                                    None => default,
                                    Some(0) => "Không phân loại",
                                    Some(i) => s.categories.get(i - 1).map_or(default, |x| x.name.as_str()),
                                };
                                ComboBox::from_id_salt("choice").width(506.).selected_text(selected).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.choice, None, default);
                                    ui.selectable_value(&mut self.choice, Some(0), "Không phân loại");
                                    for (i, v) in s.categories.iter().enumerate() {
                                        ui.selectable_value(&mut self.choice, Some(i + 1), &v.name);
                                    }
                                });
                                let dest = match self.choice {
                                    Some(i) if i > 0 => s.categories.get(i - 1).map(|v| s.folder.join(&v.folder)),
                                    None => auto.map(|v| s.folder.join(&v.folder)),
                                    _ => None,
                                }
                                .unwrap_or_else(|| s.folder.clone());
                                hint(ui, &format!("Nơi lưu dự kiến · {}", dest.display()), c);
                                ui.add_space(5.);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(glyph("network")).font(sym(16.)).color(c.gold));
                                    ui.label("Số luồng cho tệp này");
                                    ui.spacing_mut().slider_width = 138.;
                                    ui.add(Slider::new(&mut self.lane_limit, 1..=16));
                                    for n in [4, 8, 16] {
                                        ui.selectable_value(&mut self.lane_limit, n, n.to_string());
                                    }
                                });
                                hint(ui, "Số luồng thực tế tùy kích thước tệp và khả năng chia phần của máy chủ.", c);
                                input.lane_limit = Some(self.lane_limit);
                                if !self.available {
                                    hint(ui, "Thiếu công cụ media trong thư mục bin.", c)
                                }
                                let (cancel, yes) = bottom(ui, "Bắt đầu tải", "download", c);
                                close |= cancel;
                                if yes || enter {
                                    let result = {
                                        let mut m = self.manager.lock().unwrap();
                                        let result = m.add_as(input, self.choice);
                                        if standalone && result.is_ok() {
                                            next = m.pending.take().map(Dialog::Detail);
                                        }
                                        result
                                    };
                                    if self.result(result) {
                                        self.filter = 0;
                                        self.query.clear();
                                        close = true;
                                    }
                                }
                            }
                            Dialog::Connect => self.connection(ui, c),
                            Dialog::Detail(ref id) => {
                                if let Some(j) = jobs.iter().find(|j| &j.id == id) {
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
                            Dialog::Remove(ref id) => {
                                ui.label(if id.is_empty() {
                                    "Gỡ tất cả lượt tải đã hoàn tất? Các tệp trên ổ đĩa vẫn được giữ."
                                } else {
                                    "Gỡ mục này và các phần tải dở? Tệp đã hoàn tất vẫn được giữ."
                                });
                                let (cancel, yes) = bottom(ui, "Gỡ mục", "trash", c);
                                if yes {
                                    self.act(if id.is_empty() { "clear" } else { "remove" }, id)
                                }
                                close |= cancel || yes;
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
            self.browser = None;
            self.modal = next;
            self.message.clear();
        } else if (response.response.rect.center().y - ctx.content_rect().center().y).abs() > 1.0 {
            // The modal anchor uses the previous frame's height. Recenter immediately
            // when the first Range response supplies the actual number of lanes.
            ctx.request_discard("Recenter resized dialog");
        }
    }
    fn detail(&mut self, ui: &mut Ui, j: &Job, c: Palette) -> bool {
        let done = j.status == Done;
        ui.label(RichText::new(&j.name).font(bold(17.)));
        hint(ui, &j.folder.display().to_string(), c);
        if !j.error.is_empty() {
            ui.colored_label(c.red, &j.error);
        }
        ui.add_space(6.);
        card(ui, c, |ui| {
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
            text(
                ui.painter(),
                a.left_center(),
                match j.status {
                    Pausing => "Đang tạm dừng",
                    Running if j.total == j.bytes && j.total > 0 => "Đang hoàn thiện",
                    _ => MENU[status(j)].1,
                },
                bold(14.),
                c.gold,
            );
            ui.painter().text(
                a.right_center(),
                Align2::RIGHT_CENTER,
                if j.total > 0 || done {
                    format!("{:.1}%", pct(j) * 100.)
                } else {
                    "—".to_string()
                },
                bold(20.),
                c.gold,
            );
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.), Sense::hover());
            bar(ui, a, pct(j), c);
            let mut stats = vec![
                ("Đã tải", bytes(j.bytes)),
                (
                    "Kích thước",
                    if j.total > 0 {
                        bytes(j.total)
                    } else {
                        "—".into()
                    },
                ),
            ];
            if !done {
                let eta = if j.speed > 0 {
                    let secs = j.total.saturating_sub(j.bytes).div_ceil(j.speed);
                    if j.total > 0 {
                        format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
                    } else {
                        "—".into()
                    }
                } else {
                    "—".into()
                };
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
            format!("Chi tiết luồng  ·  {}", j.parts.len())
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
                                format!("Luồng {:02}", i + 1),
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
