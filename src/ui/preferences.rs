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
    focus_ring(&r, c);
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
            tr!("Cùng thư mục với tệp tải", "Same folder as the download").to_string()
        } else {
            path.display().to_string()
        };
        clipped(ui.painter(), a.shrink(8.), &s, font(13.), c.sub);
        let (b, _) = ui.allocate_exact_size(vec2(78., 32.), Sense::hover());
        if chip(ui, b, "folder", tr!("Đổi", "Edit"), false, c).clicked()
            && let Some(dest) = rfd::FileDialog::new().pick_folder()
        {
            *path = dest
        }
        if optional
            && ui
                .button("×")
                .on_hover_text(tr!(
                    "Dùng cùng thư mục với tệp tải",
                    "Use the download folder"
                ))
                .clicked()
        {
            *path = PathBuf::new()
        }
    });
    verification::free_space(ui, path, c);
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
        text(
            &p,
            pos2(57., 39.),
            tr!("Cài đặt", "Settings"),
            bold(22.),
            c.fg,
        );
        let tabs = [
            ("folder", tr!("Thư mục", "Folders")),
            ("download", tr!("Tải xuống", "Downloads")),
            ("puzzle", tr!("Trình duyệt", "Browser")),
            ("sliders-horizontal", tr!("Nâng cao", "Advanced")),
            ("refresh-cw", tr!("Cập nhật", "Updates")),
        ];
        for (i, (ic, title)) in tabs.iter().enumerate() {
            let a = rect(12., 86. + i as f32 * 45., rail - 24., 40.);
            let resp = ui
                .interact(a, ui.id().with(("tab", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            focus_ring(&resp, c);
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
                    heading(ui, "hard-drive", tr!("Vị trí mặc định", "Default locations"), c);
                    card(ui, c, |ui| {
                        folder_row(ui, tr!("Thư mục tải xuống", "Download folder"), &mut s.folder, false, c);
                        ui.separator();
                        folder_row(ui, tr!("Thư mục tạm", "Temporary folder"), &mut s.temp, true, c);
                        ui.separator();
                        toggle(ui, &mut s.automatic, tr!("Tự động phân loại tệp", "Automatically organize files"), tr!("Áp dụng cho liên kết mới từ ứng dụng và tiện ích trình duyệt.", "Applies to new links from SuDM and the browser extension."), c);
                    });
                    ui.add_space(6.);
                    heading(ui, "layers", tr!("Danh mục tệp", "File categories"), c);
                    hint(ui, tr!("Ưu tiên danh mục khớp đầu tiên, từ trên xuống. Thay đổi chỉ áp dụng cho lượt tải mới.", "The first matching category wins. Changes apply to new downloads only."), c);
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
                            clipped(p, rect(a.left() + 30., y - 22., a.width() - 164., 23.), category::display_name(&cat.name), bold(14.), c.fg);
                            let desc = tr_format!("{} loại tệp    ·    {}", "{} file types    ·    {}", category::split(&cat.extensions).count(), s.folder.join(&cat.folder).display());
                            clipped(p, rect(a.left() + 30., y + 1., a.width() - 164., 20.), &desc, font(12.5), c.sub);
                            if i > 0 && tool(ui, rect(a.right() - 128., y - 15., 30., 30.), "chevron-up", tr!("Tăng ưu tiên", "Move up"), c) {
                                swap = Some((i, i - 1))
                            }
                            if i + 1 < s.categories.len() && tool(ui, rect(a.right() - 96., y - 15., 30., 30.), "chevron-down", tr!("Giảm ưu tiên", "Move down"), c) {
                                swap = Some((i, i + 1))
                            }
                            let edit = ui
                                .interact(rect(a.left(), a.top(), a.width() - 142., a.height()), ui.id().with(("edit", i)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            focus_ring(&edit,c);
                            if tool(ui, rect(a.right() - 64., y - 15., 30., 30.), "pencil", tr!("Sửa danh mục", "Edit category"), c) || edit.clicked() {
                                self.edit = cat.clone();
                                self.edit_folder = cat.folder.display().to_string();
                                self.show(Dialog::Category(i));
                            }
                            if tool(ui, rect(a.right() - 32., y - 15., 30., 30.), "trash", tr!("Xóa danh mục", "Delete category"), c) {
                                self.show(Dialog::DeleteCategory(i))
                            }
                        }
                        ui.add_space(12.);
                        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 35.), Sense::hover());
                        if chip(ui, rect(a.left(), a.top(), 159., 35.), "plus", tr!("Thêm danh mục", "Add category"), false, c).clicked() {
                            self.edit = Category {
                                color: [230, 185, 122],
                                ..Default::default()
                            };
                            self.edit_folder.clear();
                            self.show(Dialog::Category(s.categories.len()));
                        }
                        if chip(ui, rect(a.right() - 184., a.top(), 184., 35.), "rotate-ccw", tr!("Khôi phục mặc định", "Restore defaults"), false, c).clicked() {
                            self.show(Dialog::Reset)
                        }
                    });
                    if let Some((i, j)) = swap {
                        s.categories.swap(i, j)
                    }
                    ui.add_space(10.);
                }
                1 => {
                    heading(ui, "network", tr!("Kết nối và chất lượng", "Connections and quality"), c);
                    card(ui, c, |ui| {
                        Grid::new("options").spacing([40., 16.]).show(ui, |ui| {
                            ui.label(tr!("Số luồng tối đa mỗi tệp", "Max connections per file"));
                            ui.add(Slider::new(&mut s.lanes, 1..=16));
                            ui.end_row();
                            ui.label(tr!("Số tệp tải đồng thời", "Simultaneous downloads"));
                            ui.add(Slider::new(&mut s.parallel, 1..=6));
                            ui.end_row();
                            ui.label(tr!("Độ phân giải video tối đa", "Maximum video resolution"));
                            let quality = |q| if q == 0 { tr!("Tốt nhất", "Best").to_string() } else { format!("{q}p") };
                            ComboBox::from_id_salt("quality").width(180.).selected_text(quality(s.quality)).show_ui(ui, |ui| {
                                for q in [0, 480, 720, 1080, 1440, 2160] {
                                    ui.selectable_value(&mut s.quality, q, quality(q));
                                }
                            });
                            ui.end_row();
                        });
                        ui.separator();
                        toggle(ui, &mut s.prefer_unmarked, tr!("Ưu tiên video không watermark trên TikTok và Douyin", "Prefer watermark-free TikTok and Douyin videos"), tr!("Khi tải từ trang, dùng bản có dấu nếu không có bản khác.", "Use the watermarked version if it is the only one available."), c);
                    });
                    ui.add_space(8.);
                    heading(ui, "monitor", tr!("Hiển thị", "Display"), c);
                    card(ui, c, |ui| {
                        toggle(
                            ui,
                            &mut s.dialog,
                            tr!("Mở hộp thoại khi tải", "Show download dialog"),
                            tr!("Theo dõi tốc độ và tiến độ của từng luồng. Ẩn hộp thoại vẫn tiếp tục tải.", "Track each connection. Hiding this dialog keeps downloads running."),
                            c,
                        );
                        ui.separator();
                        toggle(ui, &mut s.notify, tr!("Thông báo Windows khi tải xong", "Notify when downloads finish"), tr!("Hiện các nút Mở tệp và Mở thư mục khi SuDM đang chạy.", "Show Open file and Open folder actions while SuDM is running."), c);
                    });
                }
                2 => {
                    heading(ui, "puzzle", tr!("Ghép nối trình duyệt", "Pair browser"), c);
                    card(ui, c, |ui| self.connection(ui, c));
                }
                4 => {
                    heading(ui, "refresh-cw", concat!("Su Download Manager  ·  ",env!("CARGO_PKG_VERSION")), c);
                    card(ui, c, |ui| {
                        let mut m = self.manager.lock().unwrap();
                        let u=&mut m.updates;
                        ui.label(if u.status.is_empty() {tr!("Chưa kiểm tra bản mới.", "No update check yet.")} else {u.status.as_str()});
                        ui.add_space(4.);
                        if u.available {
                            if ui.button(tr!("Cập nhật SuDM", "Update SuDM")).clicked() { u.show_dialog=true; }
                        } else if ui.add_enabled(!u.busy,Button::new(tr!("Kiểm tra ngay", "Check now"))).clicked() {
                            u.request=Some(false);
                            u.show_dialog=true;
                        }
                    });
                    let news=self.manager.lock().unwrap().updates.changes.clone();
                    let (version,notes)=news.as_ref().map(|(v,n)|(v.as_str(),n.as_str()))
                        .unwrap_or((crate::update::VERSION,crate::update::local_notes()));
                    heading(ui,"layers",&tr_format!("Có gì mới trong {version}?", "What's new in {version}?"),c);
                    card(ui,c,|ui| {
                        ui.label(crate::update::summary(notes));
                        ui.collapsing(tr!("Xem ghi chú đầy đủ", "Full release notes"),|ui| {
                            for line in notes.lines().map(str::trim).filter(|s|!s.is_empty()) {
                                if line.starts_with('#') {
                                    ui.label(RichText::new(line.trim_start_matches('#').trim()).font(bold(14.)).color(c.gold));
                                } else {
                                    ui.add(Label::new(line.replace("**","")).wrap());
                                }
                            }
                        });
                    });
                    heading(ui,"sliders-horizontal",tr!("Cập nhật tự động", "Automatic updates"),c);
                    card(ui,c,|ui| {
                        toggle(ui,&mut s.check_updates,tr!("Thông báo khi có phiên bản mới", "Notify me about new versions"),tr!("Kiểm tra khi khởi động, khi mở từ khay và mỗi 6 giờ.", "Check at startup, on restore from the tray and every 6 hours."),c);
                        ui.separator();
                        ui.add_enabled_ui(s.check_updates, |ui| {
                            toggle(ui,&mut s.auto_update,tr!("Tự tải và cài khi thoát", "Download automatically and install on exit"),tr!("SuDM kiểm tra SHA-256 trước khi cài. Thu xuống khay sẽ chưa cài.", "SuDM checks SHA-256 before installation. Minimizing to the tray will not install the update."),c);
                        });
                    });
                    hint(ui,tr!("Nguồn · GitHub ryuhasba67/SuDM. Sau khi cài, tải lại tiện ích trong trình duyệt.", "Source · GitHub ryuhasba67/SuDM. Reload the browser extension after installation."),c);
                    ui.collapsing(tr!("Khi nào cần đăng nhập GitHub?", "When do I need to sign in to GitHub?"),|ui| {
                        ui.label(tr!("Bản công khai không cần đăng nhập.", "Public releases do not require sign-in."));
                        hint(ui,tr!("Nếu kho chuyển sang riêng tư, đăng nhập tài khoản có quyền đọc bằng PowerShell tại thư mục SuDM.", "If the repository becomes private, use PowerShell in the SuDM folder to sign in with an account that has read access."),c);
                        ui.monospace(r".\bin\gh.exe auth login --hostname github.com --web");
                    });
                }
                _ => {
                    heading(ui, "monitor", tr!("Hệ thống", "System"), c);
                    card(ui, c, |ui| {
                        toggle(ui,&mut s.startup,tr!("Khởi động cùng Windows", "Start with Windows"),tr!("Chạy SuDM ở khay hệ thống khi bạn đăng nhập Windows.", "Start SuDM in the system tray when you sign in to Windows."),c);
                        ui.separator();
                        toggle(ui,&mut s.close_to_tray,tr!("Đóng xuống khay hệ thống", "Close to system tray"),tr!("Nút X ẩn cửa sổ và giữ các lượt tải. Nhấp phải biểu tượng SuDM để thoát.", "Close hides the window and keeps downloading. Right-click the tray icon to exit."),c);
                        ui.separator();
                        toggle(ui, &mut s.awake, tr!("Giữ máy hoạt động trong khi tải", "Keep PC awake during downloads"), tr!("Yêu cầu Windows tránh tự ngủ trong lúc SuDM đang tải.", "Ask Windows to prevent automatic sleep during downloads."), c);
                        ui.separator();
                        toggle(ui, &mut s.ipv4, tr!("Chỉ sử dụng IPv4", "Use IPv4 only"), tr!("Áp dụng cho các lượt tải mới và khi tiếp tục tải.", "Applies to new and resumed downloads."), c);
                        ui.separator();
                        toggle(ui, &mut s.light, tr!("Dùng giao diện sáng", "Use light theme"), tr!("Tắt để dùng giao diện đen và vàng gold.", "Turn off to use the dark theme with gold accents."), c);
                    });
                    heading(ui, "video", tr!("Công cụ media", "Media tools"), c);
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
                        if ui.button(tr!("Mở thư mục công cụ", "Open tools folder")).clicked() {
                            self.result(notice::folder(&crate::media::bin()));
                        }
                    });
                }
            }
        });
        p.hline(rail..=w, h - 68., Stroke::new(1_f32, c.line));
        let cancel = chip(
            ui,
            rect(w - 239., h - 52., 85., 35.),
            "",
            tr!("Hủy", "Cancel"),
            false,
            c,
        )
        .clicked();
        let save = chip(
            ui,
            rect(w - 143., h - 52., 114., 35.),
            "check",
            tr!("Lưu", "Save"),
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
