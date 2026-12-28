use super::*;

pub(super) fn heading(ui: &mut Ui, icon: &str, title: &str, c: Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(glyph(icon)).font(sym(18.)).color(c.gold));
        ui.label(RichText::new(title).font(bold(16.)));
    });
}
pub(super) fn hint(ui: &mut Ui, s: &str, c: Palette) {
    ui.label(RichText::new(s).font(font(12.5)).color(c.sub));
}
pub(super) fn card(ui: &mut Ui, c: Palette, f: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1_f32, c.line))
        .inner_margin(15)
        .corner_radius(11)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui);
        });
}
fn toggle(ui: &mut Ui, state: &mut bool, title: &str, desc: &str, c: Palette) {
    let (a, r) = ui.allocate_exact_size(vec2(ui.available_width(), 50.), Sense::click());
    if ui.is_enabled() && r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *state = !*state
    }
    let p = ui.painter();
    text(p, a.left_center() - vec2(0., 11.), title, bold(14.), c.fg);
    clipped(
        p,
        rect(a.left(), a.center().y - 1., a.width() - 51., 24.),
        desc,
        font(12.5),
        c.sub,
    );
    let sw = Rect::from_center_size(a.right_center() - vec2(21., 0.), vec2(40., 22.));
    p.rect_filled(sw, 12., if *state { GOLD } else { c.line });
    p.circle_filled(
        sw.center() + vec2(if *state { 9. } else { -9. }, 0.),
        8.,
        if *state { C::from_gray(27) } else { c.sub },
    );
}
fn folder_row(ui: &mut Ui, title: &str, path: &mut PathBuf, optional: bool, c: Palette) {
    ui.label(RichText::new(title).font(bold(14.)));
    ui.horizontal(|ui| {
        let space = if optional { 125. } else { 86. };
        let (a, _) =
            ui.allocate_exact_size(vec2(ui.available_width() - space, 32.), Sense::hover());
        ui.painter().rect_filled(a, 6., c.bg);
        let s = if path.as_os_str().is_empty() {
            "Cùng thư mục với tệp tải".to_string()
        } else {
            path.display().to_string()
        };
        clipped(ui.painter(), a.shrink(8.), &s, font(13.), c.sub);
        let (b, _) = ui.allocate_exact_size(vec2(78., 32.), Sense::hover());
        if chip(ui, b, "folder", "Đổi", false, c).clicked()
            && let Some(dest) = rfd::FileDialog::new().pick_folder()
        {
            *path = dest
        }
        if optional
            && ui
                .button("×")
                .on_hover_text("Dùng cùng thư mục với tệp tải")
                .clicked()
        {
            *path = PathBuf::new()
        }
    });
}
impl Desktop {
    pub(super) fn settings(&mut self, ui: &mut Ui, r: Rect, c: Palette, s: &mut Settings) -> bool {
        let rail = 209.;
        let x = rail + 26.;
        let w = r.width();
        let h = r.height();
        let p = ui.painter().clone();
        p.rect_filled(rect(0., 0., rail, h), 0., c.side);
        p.vline(rail, 0.0..=h, Stroke::new(1_f32, c.line));
        mark(&p, pos2(32., 40.), "settings", 22., c.gold);
        text(&p, pos2(57., 39.), "Cài đặt", bold(22.), c.fg);
        let tabs = [
            ("folder", "Thư mục"),
            ("download", "Tải xuống"),
            ("puzzle", "Trình duyệt"),
            ("sliders-horizontal", "Nâng cao"),
            ("refresh-cw", "Cập nhật"),
        ];
        for (i, (ic, title)) in tabs.iter().enumerate() {
            let a = rect(12., 86. + i as f32 * 45., rail - 24., 40.);
            let resp = ui
                .interact(a, ui.id().with(("tab", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let sel = self.page == i;
            if sel || resp.hovered() {
                p.rect_filled(a, 8., if sel { c.tint } else { c.raised });
            }
            let color = if sel { c.gold } else { c.sub };
            mark(&p, a.left_center() + vec2(22., 0.), ic, 18., color);
            text(&p, a.left_center() + vec2(45., 0.), title, bold(14.), color);
            if resp.clicked() {
                self.page = i
            }
        }
        p.image(
            self.logo.id(),
            rect(20., h - 53., 32., 32.),
            rect(0., 0., 1., 1.),
            C::WHITE,
        );
        text(
            &p,
            pos2(64., h - 37.),
            concat!("SuDM   ·   ", env!("CARGO_PKG_VERSION")),
            font(13.),
            c.sub,
        );
        text(&p, pos2(x, 40.), tabs[self.page].1, bold(24.), c.fg);
        let mut body = child(ui, rect(x, 77., w - x - 24., h - 154.), "settings");
        ScrollArea::vertical().id_salt(("settings", self.page)).auto_shrink([false, false]).show(&mut body, |ui| {
            ui.set_width(ui.available_width() - 10.);
            ui.spacing_mut().item_spacing.y = 9.;
            match self.page {
                0 => {
                    heading(ui, "hard-drive", "Vị trí mặc định", c);
                    card(ui, c, |ui| {
                        folder_row(ui, "Thư mục tải xuống", &mut s.folder, false, c);
                        ui.separator();
                        folder_row(ui, "Thư mục tạm", &mut s.temp, true, c);
                        ui.separator();
                        toggle(ui, &mut s.automatic, "Tự động phân loại tệp", "Áp dụng cho liên kết mới từ ứng dụng và tiện ích trình duyệt.", c);
                    });
                    ui.add_space(6.);
                    heading(ui, "layers", "Danh mục tệp", c);
                    hint(ui, "Ưu tiên danh mục khớp đầu tiên, từ trên xuống. Thay đổi chỉ áp dụng cho lượt tải mới.", c);
                    let mut swap = None;
                    card(ui, c, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        for (i, cat) in s.categories.iter().enumerate() {
                            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 57.), Sense::hover());
                            let p = ui.painter();
                            if i > 0 {
                                p.hline(a.x_range(), a.top(), Stroke::new(1_f32, c.line));
                            }
                            let y = a.center().y;
                            p.rect_filled(rect(a.left() + 3., y - 6., 12., 12.), 3., C::from_rgb(cat.color[0], cat.color[1], cat.color[2]));
                            clipped(p, rect(a.left() + 30., y - 22., a.width() - 164., 23.), &cat.name, bold(14.), c.fg);
                            let desc = format!("{} loại tệp    ·    {}", category::split(&cat.extensions).count(), s.folder.join(&cat.folder).display());
                            clipped(p, rect(a.left() + 30., y + 1., a.width() - 164., 20.), &desc, font(12.5), c.sub);
                            if i > 0 && tool(ui, rect(a.right() - 128., y - 15., 30., 30.), "chevron-up", "Tăng ưu tiên", c) {
                                swap = Some((i, i - 1))
                            }
                            if i + 1 < s.categories.len() && tool(ui, rect(a.right() - 96., y - 15., 30., 30.), "chevron-down", "Giảm ưu tiên", c) {
                                swap = Some((i, i + 1))
                            }
                            let edit = ui
                                .interact(rect(a.left(), a.top(), a.width() - 142., a.height()), ui.id().with(("edit", i)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if tool(ui, rect(a.right() - 64., y - 15., 30., 30.), "pencil", "Sửa danh mục", c) || edit.clicked() {
                                self.edit = cat.clone();
                                self.edit_folder = cat.folder.display().to_string();
                                self.show(Dialog::Category(i));
                            }
                            if tool(ui, rect(a.right() - 32., y - 15., 30., 30.), "trash", "Xóa danh mục", c) {
                                self.show(Dialog::DeleteCategory(i))
                            }
                        }
                        ui.add_space(12.);
                        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 35.), Sense::hover());
                        if chip(ui, rect(a.left(), a.top(), 159., 35.), "plus", "Thêm danh mục", false, c).clicked() {
                            self.edit = Category {
                                color: [230, 185, 122],
                                ..Default::default()
                            };
                            self.edit_folder.clear();
                            self.show(Dialog::Category(s.categories.len()));
                        }
                        if chip(ui, rect(a.right() - 184., a.top(), 184., 35.), "rotate-ccw", "Khôi phục mặc định", false, c).clicked() {
                            self.show(Dialog::Reset)
                        }
                    });
                    if let Some((i, j)) = swap {
                        s.categories.swap(i, j)
                    }
                    ui.add_space(10.);
                }
                1 => {
                    heading(ui, "network", "Kết nối và chất lượng", c);
                    card(ui, c, |ui| {
                        Grid::new("options").spacing([40., 16.]).show(ui, |ui| {
                            ui.label("Số luồng tối đa mỗi tệp");
                            ui.add(Slider::new(&mut s.lanes, 1..=16));
                            ui.end_row();
                            ui.label("Số tệp tải đồng thời");
                            ui.add(Slider::new(&mut s.parallel, 1..=6));
                            ui.end_row();
                            ui.label("Độ phân giải video tối đa");
                            let quality = |q| if q == 0 { "Tốt nhất".to_string() } else { format!("{q}p") };
                            ComboBox::from_id_salt("quality").width(180.).selected_text(quality(s.quality)).show_ui(ui, |ui| {
                                for q in [0, 480, 720, 1080, 1440, 2160] {
                                    ui.selectable_value(&mut s.quality, q, quality(q));
                                }
                            });
                            ui.end_row();
                        });
                        ui.separator();
                        toggle(ui, &mut s.prefer_unmarked, "Ưu tiên video không watermark trên TikTok và Douyin", "Khi tải từ trang, dùng bản có dấu nếu không có bản khác.", c);
                    });
                    ui.add_space(8.);
                    heading(ui, "monitor", "Hiển thị", c);
                    card(ui, c, |ui| {
                        toggle(
                            ui,
                            &mut s.dialog,
                            "Mở hộp thoại khi tải",
                            "Theo dõi tốc độ và tiến độ của từng luồng. Ẩn hộp thoại vẫn tiếp tục tải.",
                            c,
                        );
                        ui.separator();
                        toggle(ui, &mut s.notify, "Thông báo Windows khi tải xong", "Hiện các nút Mở tệp và Mở thư mục khi SuDM đang chạy.", c);
                    });
                }
                2 => {
                    heading(ui, "puzzle", "Ghép nối trình duyệt", c);
                    card(ui, c, |ui| self.connection(ui, c));
                }
                4 => {
                    heading(ui, "refresh-cw", concat!("Su Download Manager  ·  ",env!("CARGO_PKG_VERSION")), c);
                    card(ui, c, |ui| {
                        let mut m = self.manager.lock().unwrap();
                        let busy_jobs = m.active()!=0 || !m.prompts.is_empty() || m.jobs.iter().any(|j| j.status == Queued);
                        let u=&mut m.updates;
                        ui.label(if u.status.is_empty() {"Chưa kiểm tra bản mới."} else {u.status.as_str()});
                        ui.add_space(4.);
                        if u.ready.is_some() {
                            if ui.add_enabled(!busy_jobs,Button::new("Cài và mở lại SuDM")).clicked() {
                                u.restart=true;
                            }
                            if busy_jobs {hint(ui,"Hãy chờ các lượt tải và yêu cầu từ trình duyệt hoàn tất.",c);}
                        } else {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(!u.busy,Button::new("Kiểm tra ngay")).clicked() {u.request=Some(false);}
                                if u.available && ui.add_enabled(!u.busy,Button::new("Tải và cài khi thoát")).clicked() {u.request=Some(true);}
                            });
                        }
                    });
                    let news=self.manager.lock().unwrap().updates.changes.clone();
                    let (version,notes)=news.as_ref().map(|(v,n)|(v.as_str(),n.as_str()))
                        .unwrap_or((crate::update::VERSION,crate::update::NOTES));
                    heading(ui,"layers",&format!("Có gì mới trong {version}?"),c);
                    card(ui,c,|ui| {
                        ui.label(crate::update::summary(notes));
                        ui.collapsing("Xem ghi chú đầy đủ",|ui| {
                            for line in notes.lines().map(str::trim).filter(|s|!s.is_empty()) {
                                if line.starts_with('#') {
                                    ui.label(RichText::new(line.trim_start_matches('#').trim()).font(bold(14.)).color(c.gold));
                                } else {
                                    ui.add(Label::new(line.replace("**","")).wrap());
                                }
                            }
                        });
                    });
                    heading(ui,"sliders-horizontal","Cập nhật tự động",c);
                    card(ui,c,|ui| {
                        toggle(ui,&mut s.check_updates,"Thông báo khi có phiên bản mới","Kiểm tra khi mở SuDM và mỗi 6 giờ, kể cả lúc chạy ở khay.",c);
                        ui.separator();
                        ui.add_enabled_ui(s.check_updates, |ui| {
                            toggle(ui,&mut s.auto_update,"Tự tải và cài khi thoát","SuDM kiểm tra SHA-256 trước khi cài. Thu xuống khay sẽ chưa cài.",c);
                        });
                    });
                    hint(ui,"Nguồn · GitHub ryuhasba67/SuDM. Sau khi cài, tải lại tiện ích trong trình duyệt.",c);
                    ui.collapsing("Khi nào cần đăng nhập GitHub?",|ui| {
                        ui.label("Bản công khai không cần đăng nhập.");
                        hint(ui,"Nếu kho chuyển sang riêng tư, đăng nhập tài khoản có quyền đọc bằng PowerShell tại thư mục SuDM.",c);
                        ui.monospace(r".\bin\gh.exe auth login --hostname github.com --web");
                    });
                }
                _ => {
                    heading(ui, "monitor", "Hệ thống", c);
                    card(ui, c, |ui| {
                        toggle(ui,&mut s.startup,"Khởi động cùng Windows","Chạy SuDM ở khay hệ thống khi bạn đăng nhập Windows.",c);
                        ui.separator();
                        toggle(ui,&mut s.close_to_tray,"Đóng xuống khay hệ thống","Nút X ẩn cửa sổ và giữ các lượt tải. Nhấp phải biểu tượng SuDM để thoát.",c);
                        ui.separator();
                        toggle(ui, &mut s.awake, "Giữ máy hoạt động trong khi tải", "Yêu cầu Windows tránh tự ngủ trong lúc SuDM đang tải.", c);
                        ui.separator();
                        toggle(ui, &mut s.ipv4, "Chỉ sử dụng IPv4", "Áp dụng cho các lượt tải mới và khi tiếp tục tải.", c);
                        ui.separator();
                        toggle(ui, &mut s.light, "Dùng giao diện sáng", "Tắt để dùng giao diện đen và vàng gold.", c);
                    });
                    heading(ui, "video", "Công cụ media", c);
                    card(ui, c, |ui| {
                        for exe in ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe", "deno.exe"] {
                            let ok = crate::media::bin().join(exe).is_file();
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(glyph(if ok { "circle-check" } else { "circle-exclamation-point" }))
                                        .font(sym(15.))
                                        .color(if ok { c.gold } else { c.red }),
                                );
                                ui.label(exe);
                            });
                        }
                        if ui.button("Mở thư mục công cụ").clicked() {
                            self.result(notice::folder(&crate::media::bin()));
                        }
                    });
                }
            }
        });
        p.hline(rail..=w, h - 68., Stroke::new(1_f32, c.line));
        let cancel = chip(ui, rect(w - 239., h - 52., 85., 35.), "", "Hủy", false, c).clicked();
        let save = chip(
            ui,
            rect(w - 143., h - 52., 114., 35.),
            "check",
            "Lưu",
            true,
            c,
        )
        .clicked();
        if self.modal.is_none() && (cancel || ui.input(|i| i.key_pressed(Key::Escape))) {
            return false;
        }
        if save {
            let result = self.manager.lock().unwrap().configure(s.clone());
            return !self.result(result);
        }
        true
    }
}
