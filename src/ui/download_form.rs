use super::*;
use crate::manager::parse_url;

fn caption(ui: &mut Ui, icon: &str, label: &str, c: Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 18.;
        ui.label(RichText::new(glyph(icon)).font(sym(15.)).color(c.gold));
        ui.label(RichText::new(label).font(bold(13.5)));
    });
}

impl Desktop {
    fn source(&mut self, ui: &mut Ui, c: Palette) {
        let preview = &self.preview;
        let info = &preview.info;
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
        let p = ui.painter();
        let icon = rect(a.left(), a.top() + 1., 44., 44.);
        p.rect_filled(icon, 11., c.tint);
        let kind = file_kind(&info.name, info.media);
        mark(p, icon.center(), MENU[kind].0, 23., c.gold);
        let host = parse_url(self.url.trim())
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let origin = rect(a.left() + 57., a.top(), a.width() - 245., 23.);
        clipped(p, origin, &host, bold(16.), c.fg);
        let subtitle = match info.height {
            Some(height) => format!("Video  ·  {height}p"),
            None if kind == 12 => "Tệp tải xuống".into(),
            None => MENU[kind].1.into(),
        };
        text(
            p,
            pos2(origin.left(), a.top() + 34.),
            subtitle,
            font(13.),
            c.sub,
        );
        let end = a.right() - 48.;
        p.text(
            pos2(end, a.top() + 10.),
            Align2::RIGHT_CENTER,
            "Dung lượng",
            font(12.5),
            c.sub,
        );
        let size = match info.size {
            Some(n) if info.estimate => format!("≈ {}", bytes(n)),
            Some(n) => bytes(n),
            None if preview.pending() => "Đang kiểm tra…".into(),
            None => "Chưa xác định".into(),
        };
        p.text(
            pos2(end, a.top() + 33.),
            Align2::RIGHT_CENTER,
            size,
            bold(15.),
            if info.size.is_some() { c.gold } else { c.fg },
        );
        let tip = match info.size {
            Some(n) if !info.estimate => format!("{n} byte"),
            Some(_) => "Ước tính từ nguồn video. Kích thước sau khi ghép có thể khác.".into(),
            _ => "Một số nguồn chỉ cho biết dung lượng trong lúc tải.".into(),
        };
        ui.interact(
            rect(end - 128., a.top(), 128., a.height()),
            ui.id().with("size"),
            Sense::hover(),
        )
        .on_hover_text(tip);
        if tool(
            ui,
            rect(a.right() - 34., a.top() + 6., 34., 34.),
            "link",
            "Xem hoặc sửa địa chỉ tải",
            c,
        ) {
            self.show_url = !self.show_url;
        }
        ui.add_space(3.);
    }

    fn single_file(&mut self, ui: &mut Ui, s: &Settings, c: Palette) -> (Input, bool) {
        let mut enter = false;
        let browser = !self.browser.is_empty();
        let mut input = self
            .browser
            .first()
            .cloned()
            .filter(|b| b.url == self.url.trim())
            .unwrap_or_default();
        input.media_hint = match input.mode.as_str() {
            "media" => Some(true),
            "direct" => Some(false),
            _ => None,
        };
        input.url = self.url.trim().into();
        input.mode = ["auto", "direct", "media"][self.mode].into();
        if self.mode == 1 {
            input.output = Default::default();
        }
        self.preview.refresh(&mut input, s);
        if self.preview.pending() {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        if browser {
            self.source(ui, c);
        }
        if !browser || self.show_url {
            caption(ui, "link", "Địa chỉ tải", c);
            let resp = ui.add(
                TextEdit::singleline(&mut self.url)
                    .id_salt("url")
                    .margin(Margin::symmetric(10, 7))
                    .desired_width(f32::INFINITY)
                    .hint_text("https://"),
            );
            if !browser && ui.memory(|m| m.focused().is_none()) && !resp.lost_focus() {
                resp.request_focus();
            }
            if resp.changed() {
                input = Input {
                    url: self.url.trim().into(),
                    mode: input.mode,
                    ..Default::default()
                };
                self.preview.refresh(&mut input, s);
            }
            enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(3.);
        }
        ui.horizontal(|ui| {
            caption(ui, "pencil", "Tên tệp", c);
            if !browser {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let size = match self.preview.info.size {
                        Some(n) if self.preview.info.estimate => format!("≈ {}", bytes(n)),
                        Some(n) => bytes(n),
                        None if self.preview.pending() => "Đang kiểm tra…".into(),
                        None => "Chưa rõ dung lượng".into(),
                    };
                    ui.label(RichText::new(size).font(bold(13.)).color(c.gold));
                });
            }
        });
        let resp = ui.add(
            TextEdit::singleline(&mut self.preview.name)
                .id_salt("save-name")
                .font(bold(15.))
                .margin(Margin::symmetric(11, 8))
                .desired_width(f32::INFINITY)
                .hint_text("Dùng tên từ nguồn tải"),
        );
        if resp.changed() {
            self.preview.edited = self.preview.name != self.preview.info.name;
        }
        enter |= resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        self.preview.apply_name(&mut input);
        (input, enter)
    }
    pub(super) fn download_form(
        &mut self,
        ui: &mut Ui,
        s: &Settings,
        c: Palette,
    ) -> (Vec<Input>, bool) {
        ui.spacing_mut().item_spacing.y = 5.;
        let batch = self.browser.len() > 1;
        let (mut inputs, enter) = if batch {
            caption(
                ui,
                "layers",
                &format!("{} tệp đã chọn", self.browser.len()),
                c,
            );
            ScrollArea::vertical()
                .id_salt("batch-files")
                .max_height(148.)
                .show(ui, |ui| {
                    for (i, file) in self.browser.iter().enumerate() {
                        if !file.issue.is_empty() {
                            ui.colored_label(
                                c.red,
                                format!("{}. {} — {}", i + 1, file.batch_name(), file.issue),
                            );
                            continue;
                        }
                        let Ok(url) = parse_url(&file.url) else {
                            continue;
                        };
                        let name = file.preview(&url);
                        let kind = file_kind(&name, file.media(&url));
                        let (a, r) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
                        let p = ui.painter();
                        mark(
                            p,
                            a.left_center() + vec2(10., 0.),
                            MENU[kind].0,
                            15.,
                            c.gold,
                        );
                        clipped(
                            p,
                            rect(a.left() + 26., a.top(), a.width() - 118., 28.),
                            &format!("{}. {name}", i + 1),
                            font(13.),
                            c.fg,
                        );
                        if file.size > 0 {
                            p.text(
                                a.right_center(),
                                Align2::RIGHT_CENTER,
                                bytes(file.size),
                                font(12.),
                                c.sub,
                            );
                        }
                        r.on_hover_text(format!("{}\n{name}", url.host_str().unwrap_or_default()));
                    }
                });
            (self.browser.clone(), false)
        } else {
            let (input, enter) = self.single_file(ui, s, c);
            (vec![input], enter)
        };
        let category = |input: &Input| {
            parse_url(&input.url).ok().and_then(|url| {
                let name = input.preview(&url);
                s.categories.iter().find(|v| v.matches(url.as_str(), &name))
            })
        };
        let auto = s.automatic.then(|| category(&inputs[0])).flatten();
        let mixed = s.automatic && inputs.iter().skip(1).any(|i| category(i) != auto);
        let auto = auto.filter(|_| !mixed);
        let default = auto
            .map(|v| format!("Tự động · {}", v.name))
            .unwrap_or_else(|| {
                if s.automatic {
                    "Tự động phân loại".into()
                } else {
                    "Thư mục mặc định".into()
                }
            });
        let previous = self.choice;
        let selected = match self.choice {
            None => &default,
            Some(0) => "Không phân loại",
            Some(i) => s
                .categories
                .get(i - 1)
                .map_or(default.as_str(), |v| &v.name),
        };
        ui.add_space(7.);
        ui.columns(2, |cols| {
            let left = &mut cols[0];
            caption(left, "sliders-horizontal", "Chế độ tải", c);
            let modes = ["Tự động (đề xuất)", "Tệp trực tiếp", "Video trên web"];
            ComboBox::from_id_salt("mode")
                .width(left.available_width())
                .selected_text(modes[self.mode])
                .show_ui(left, |ui| {
                    for (idx, title) in modes.iter().enumerate() {
                        ui.selectable_value(&mut self.mode, idx, *title);
                    }
                });
            let right = &mut cols[1];
            caption(right, "tag", "Danh mục", c);
            ComboBox::from_id_salt("choice")
                .width(right.available_width())
                .truncate()
                .selected_text(selected)
                .show_ui(right, |ui| {
                    ui.selectable_value(&mut self.choice, None, &default);
                    ui.selectable_value(&mut self.choice, Some(0), "Không phân loại");
                    for (i, v) in s.categories.iter().enumerate() {
                        ui.selectable_value(&mut self.choice, Some(i + 1), &v.name);
                    }
                });
        });
        let quality = if s.quality == 0 {
            "chất lượng tốt nhất".into()
        } else {
            format!("tối đa {}p", s.quality)
        };
        let tip = match self.mode {
            _ if batch => "Áp dụng lựa chọn cho cả nhóm. Tự động sẽ xét riêng từng tệp.".into(),
            _ if self.preview.info.resumable == Some(true) => {
                "Tệp trực tiếp · Có thể tải tiếp nếu nguồn không thay đổi.".into()
            }
            _ if self.preview.info.resumable == Some(false) => {
                "Tệp trực tiếp · Nguồn không hỗ trợ tải tiếp an toàn.".into()
            }
            1 => "Lưu nguyên tệp ở đường dẫn này, không tìm video trong trang.".into(),
            _ if inputs[0].output != crate::media::Output::Auto => inputs[0].output.label(),
            2 => format!("Tìm video trên trang và ghép hình với âm thanh, {quality}."),
            _ if self.preview.info.media => {
                format!("Video trên web · Chọn {quality} và ghép âm thanh nếu cần.")
            }
            _ if self.preview.pending() || inputs[0].url.is_empty() => {
                "SuDM tự nhận diện liên kết tệp hoặc trang phát video.".into()
            }
            _ => "Tệp trực tiếp · Giữ nguyên chất lượng và chia luồng khi có thể.".into(),
        };
        let (line, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::click());
        mark(
            ui.painter(),
            line.left_center() + vec2(8., 0.),
            "info",
            14.,
            c.gold,
        );
        clipped(
            ui.painter(),
            Rect::from_min_max(line.min + vec2(22., 0.), line.max),
            &tip,
            font(13.),
            c.sub,
        );
        let resp = resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Bấm để xem cách chọn chế độ tải");
        Popup::from_toggle_button_response(&resp).width(460.).show(|ui| {
            for (title,explanation) in [
                ("Tự động", "SuDM nhận diện liên kết và chọn một trong hai cách bên dưới."),
                ("Tệp trực tiếp", "Lưu tệp gốc, chẳng hạn ảnh, tài liệu, tệp nén hoặc video MP4. SuDM chia tệp thành nhiều phần để tải nhanh hơn nếu máy chủ cho phép."),
                ("Video trên web", "Tìm video trong trang phát, HLS hoặc DASH và ghép hình với tiếng nếu cần. Chất lượng cao nhất theo giới hạn ở Cài đặt → Tải xuống."),
            ] {
                ui.label(RichText::new(title).font(bold(14.)).color(c.gold));
                ui.label(explanation);
            }
        });
        if previous != self.choice {
            self.custom_folder = None;
        }
        let default_folder = match self.choice {
            Some(i) if i > 0 => s.categories.get(i - 1).map(|v| s.folder.join(&v.folder)),
            None => auto.map(|v| s.folder.join(&v.folder)),
            _ => None,
        }
        .unwrap_or_else(|| s.folder.clone());
        let dest = self.custom_folder.as_ref().unwrap_or(&default_folder);
        let path = if mixed && self.choice.is_none() && self.custom_folder.is_none() {
            "Theo danh mục của từng tệp".to_owned()
        } else {
            dest.display().to_string()
        };
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        let custom = self.custom_folder.is_some();
        let mut area = a;
        if custom {
            area.max.x -= 36.;
        }
        let r = ui
            .interact(area, ui.id().with("save-folder"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{path}\nBấm để đổi thư mục lưu"));
        ui.painter()
            .rect_filled(a, 7., if r.hovered() { c.tint } else { c.raised });
        mark(
            ui.painter(),
            a.left_center() + vec2(19., 0.),
            "folder",
            16.,
            c.gold,
        );
        text(
            ui.painter(),
            a.left_center() + vec2(36., 0.),
            "Lưu vào",
            font(13.),
            c.sub,
        );
        clipped(
            ui.painter(),
            rect(a.left() + 101., a.top(), a.width() - 140., 36.),
            &path,
            bold(13.5),
            c.fg,
        );
        if r.clicked() {
            let mut picker = rfd::FileDialog::new().set_title("Chọn thư mục lưu tệp");
            if let Some(dir) = dest.ancestors().find(|p| p.is_dir()) {
                picker = picker.set_directory(dir);
            }
            if let Some(folder) = picker.pick_folder() {
                self.custom_folder = Some(folder);
            }
        }
        if custom {
            if tool(
                ui,
                rect(a.right() - 34., a.top() + 2., 32., 32.),
                "rotate-ccw",
                "Dùng lại thư mục theo danh mục",
                c,
            ) {
                self.custom_folder = None;
            }
        } else {
            mark(
                ui.painter(),
                a.right_center() - vec2(18., 0.),
                "ellipsis",
                17.,
                c.sub,
            );
        }
        ui.add_space(4.);
        ui.horizontal(|ui| {
            caption(ui, "network", "Số luồng tối đa", c);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for n in [16, 8, 4] {
                    ui.selectable_value(&mut self.lane_limit, n, n.to_string());
                }
                ui.spacing_mut().slider_width = 161.;
                ui.add(Slider::new(&mut self.lane_limit, 1..=16))
                    .on_hover_text(
                        "Giới hạn cho mỗi tệp. Số luồng thực tế tùy kích thước tệp và máy chủ.",
                    );
            });
        });
        ui.add_space(4.);
        self.options.fields(ui);
        ui.separator();
        for input in &mut inputs {
            self.options.apply(input);
            if batch && self.mode != 0 {
                input.mode = ["auto", "direct", "media"][self.mode].into();
                if self.mode == 1 {
                    input.output = Default::default();
                }
            }
            input.custom_folder = self.custom_folder.clone();
            input.lane_limit = Some(self.lane_limit);
        }
        if !self.available
            && inputs
                .iter()
                .any(|i| parse_url(&i.url).is_ok_and(|u| i.media(&u)))
        {
            ui.colored_label(c.red, "Thiếu công cụ video trong thư mục bin.");
        }
        (inputs, enter)
    }
}
