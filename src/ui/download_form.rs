use super::*;
use crate::manager::parse_url;

pub(super) fn caption(ui: &mut Ui, icon: &str, label: &str, c: Palette) {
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
                self.bulk.targets = Default::default();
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
        let group = input.group();
        let width = ui.available_width();
        let left = if group.is_some() { width - 180. } else { width };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(left, 0.), Layout::top_down(Align::Min), |ui| {
                ui.horizontal(|ui| {
                    caption(ui, "pencil", "Tên tệp", c);
                    if !browser {
                        let size = match self.preview.info.size {
                            Some(n) if self.preview.info.estimate => format!("≈ {}", bytes(n)),
                            Some(n) => bytes(n),
                            None if self.preview.pending() => "Đang kiểm tra…".into(),
                            None => "Chưa rõ dung lượng".into(),
                        };
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(size).font(bold(13.)).color(c.gold))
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
            });
            if let Some(g) = group {
                ui.vertical(|ui| {
                    caption(ui, "refresh-cw", "Đổi định dạng", c);
                    ui.spacing_mut().interact_size.y = 37.;
                    let target = &mut self.bulk.targets[g as usize];
                    conversion::picker(ui, g, target, Some(&input), c);
                    input.convert = *target;
                });
            }
        });
        if group.is_some() {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 22.;
                ui.label(
                    RichText::new(glyph("arrow-down-to-line"))
                        .font(sym(14.))
                        .color(c.gold),
                );
                ui.label(RichText::new("Sẽ lưu").color(c.sub).font(font(13.)));
                ui.add(
                    Label::new(
                        RichText::new(input.destination_name())
                            .font(bold(13.))
                            .color(if input.convert == crate::convert::Target::Keep {
                                c.fg
                            } else {
                                c.gold
                            }),
                    )
                    .truncate(),
                );
            });
        }
        (input, enter)
    }
    pub(super) fn download_form(
        &mut self,
        ui: &mut Ui,
        s: &Settings,
        c: Palette,
    ) -> (Vec<Input>, bool) {
        ui.spacing_mut().item_spacing.y = 5.;
        let batch = self.browser.len() > 1 || self.browser.iter().any(|i| i.local_file.is_some());
        let (mut inputs, enter) = if batch {
            for path in ui.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            }) {
                if self.browser.len() >= 128 {
                    self.message = "Tối đa 128 tệp.".into();
                    break;
                }
                let filename = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                if crate::convert::Group::of(&filename).is_none() {
                    self.message = "Định dạng tệp kéo vào chưa được hỗ trợ.".into();
                    continue;
                }
                if !self
                    .browser
                    .iter()
                    .any(|f| f.local_file.as_ref() == Some(&path))
                {
                    self.browser.push(Input {
                        filename,
                        local_file: Some(path),
                        ..Default::default()
                    });
                }
            }
            let mut items = self.browser.clone();
            if self.mode != 0 {
                for item in &mut items {
                    if item.local_file.is_none() {
                        item.mode = ["auto", "direct", "media"][self.mode].into();
                        if self.mode == 1 {
                            item.output = Default::default();
                        }
                    }
                }
            }
            let (header, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
            mark(
                ui.painter(),
                header.left_center() + vec2(9., 0.),
                "layers",
                18.,
                c.gold,
            );
            text(
                ui.painter(),
                header.left_center() + vec2(27., 0.),
                format!("{} tệp đã chọn", items.len()),
                bold(16.),
                c.fg,
            );
            conversion::groups(ui, &mut items, &mut self.bulk.targets, c);
            let valid = items.iter().filter(|f| f.issue.is_empty()).count();
            let changed = items
                .iter()
                .filter(|f| f.convert.needed(&f.source_name()))
                .count();
            ui.painter().text(
                header.right_center(),
                Align2::RIGHT_CENTER,
                format!("Đổi {changed} tệp  ·  Giữ nguyên {} tệp", valid - changed),
                font(13.),
                c.sub,
            );
            if items.len() <= 4 {
                self.bulk.expanded = false;
            }
            let expanded = self.bulk.expanded;
            let mut remove = None;
            ScrollArea::vertical()
                .id_salt(("batch-files", expanded))
                .max_height(if expanded { 216. } else { 123. })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.;
                    for (i, file) in items
                        .iter()
                        .take(if expanded { items.len() } else { 4 })
                        .enumerate()
                    {
                        let name = file.batch_name();
                        let (a, r) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 8., 30.),
                            Sense::hover(),
                        );
                        let p = ui.painter();
                        let kind = file_kind(&name, false);
                        mark(p, a.left_center() + vec2(17., 0.), MENU[kind].0, 14., c.sub);
                        if !file.issue.is_empty() {
                            clipped(
                                p,
                                a.shrink2(vec2(36., 0.)),
                                &format!("{}. {name} — {}", i + 1, file.issue),
                                font(13.),
                                c.red,
                            );
                        } else {
                            clipped(
                                p,
                                rect(a.left() + 36., a.top(), a.width() - 299., 30.),
                                &name,
                                font(13.5),
                                c.fg,
                            );
                            if file.size > 0 {
                                p.text(
                                    a.right_center() - vec2(191., 0.),
                                    Align2::RIGHT_CENTER,
                                    bytes(file.size),
                                    font(12.),
                                    c.sub,
                                );
                            }
                            let changed = file.convert.needed(&file.source_name());
                            if !changed {
                                mark(
                                    p,
                                    a.right_center() - vec2(149., 0.),
                                    "check",
                                    15.,
                                    c.success,
                                );
                            }
                            clipped(
                                p,
                                rect(a.right() - 134., a.top(), 104., 30.),
                                &conversion::summary(file),
                                font(12.5),
                                if changed { c.gold } else { c.sub },
                            );
                        }
                        r.on_hover_text(format!("{name}  {}", file.issue));
                        if items.len() > 1
                            && tool(
                                ui,
                                rect(a.right() - 30., a.top(), 30., 30.),
                                "x",
                                "Bỏ khỏi lượt tải",
                                c,
                            )
                        {
                            remove = Some(i);
                        }
                    }
                });
            if let Some(i) = remove {
                items.remove(i);
                self.browser.remove(i);
                self.url = self.browser[0].url.clone();
            }
            let (mut a, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
            if items.len() > 4 {
                let toggle = a.with_min_x(a.right() - 144.);
                let (icon, label) = if expanded {
                    ("chevron-up", "Thu gọn")
                } else {
                    ("chevron-down", "Xem thêm")
                };
                if chip(ui, toggle, icon, label, false, c).clicked() {
                    self.bulk.expanded = !expanded;
                }
                a.max.x = toggle.left() - 8.;
            }
            ui.painter()
                .rect(a, 6., c.bg, Stroke::new(1_f32, c.line), StrokeKind::Inside);
            mark(
                ui.painter(),
                a.center() - vec2(88., 0.),
                "plus",
                14.,
                c.gold,
            );
            ui.painter().text(
                a.center(),
                Align2::CENTER_CENTER,
                "Kéo thả để thêm tệp",
                font(13.),
                c.sub,
            );
            (items, false)
        } else {
            let (input, enter) = self.single_file(ui, s, c);
            (vec![input], enter)
        };
        conversion::requirements(ui, &inputs, c);
        let category = |input: &Input| {
            let name = input.destination_name();
            s.categories.iter().find(|v| v.matches(&input.url, &name))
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
            _ if batch => "Tệp đã đúng định dạng sẽ được giữ nguyên.".into(),
            _ if inputs[0].convert != crate::convert::Target::Keep => {
                "SuDM sẽ đổi định dạng sau khi tải xong và chỉ lưu tệp kết quả.".into()
            }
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
        conversion::folder(
            ui,
            &self.manager,
            &mut self.custom_folder,
            &default_folder,
            mixed && self.choice.is_none(),
            c,
        );
        ui.add_space(4.);
        self.options.advanced(ui, s.lanes, c);
        ui.separator();
        for input in &mut inputs {
            self.options.apply(input);
            input.custom_folder = self.custom_folder.clone();
        }
        if !self.available
            && inputs
                .iter()
                .any(|i| parse_url(&i.url).is_ok_and(|u| i.media(&u)))
        {
            ui.colored_label(c.red, "Thiếu công cụ video trong thư mục bin.");
        }
        inputs.retain(|file| file.local_file.is_none() || file.convert.needed(&file.filename));
        (inputs, enter)
    }
}
