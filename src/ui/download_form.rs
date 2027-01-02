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
        mark(p, icon.center(), menu()[kind].0, 23., c.gold);
        let host = parse_url(self.url.trim())
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let origin = rect(a.left() + 57., a.top(), a.width() - 245., 23.);
        clipped(p, origin, &host, bold(16.), c.fg);
        let subtitle = match info.height {
            Some(height) => format!("Video  ·  {height}p"),
            None if kind == 12 => tr!("Tệp tải xuống", "Download").into(),
            None => menu()[kind].1.into(),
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
            tr!("Dung lượng", "Size"),
            font(12.5),
            c.sub,
        );
        let size = match info.size {
            Some(n) if info.estimate => format!("≈ {}", bytes(n)),
            Some(n) => bytes(n),
            None if preview.pending() => tr!("Đang kiểm tra…", "Checking…").into(),
            None => tr!("Chưa xác định", "Unknown").into(),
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
            Some(_) => tr!(
                "Ước tính từ nguồn video. Kích thước sau khi ghép có thể khác.",
                "Estimated by the source. Size may change after merging."
            )
            .into(),
            _ => tr!(
                "Một số nguồn chỉ cho biết dung lượng trong lúc tải.",
                "Some sources only report size during the download."
            )
            .into(),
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
            tr!("Xem hoặc sửa địa chỉ tải", "View or edit download URL"),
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
        // The last remaining batch item can already have a user-supplied name.
        let renamed = input.custom_name.take();
        self.preview.refresh(&mut input, s);
        if let Some(name) = renamed
            && let Some(first) = self.browser.first_mut()
        {
            self.preview.name = name;
            self.preview.edited = true;
            first.custom_name = None;
        }
        if self.preview.pending() {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        if browser {
            self.source(ui, c);
        }
        if !browser || self.show_url {
            caption(ui, "link", tr!("Địa chỉ tải", "Download URL"), c);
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
                    caption(ui, "pencil", tr!("Tên tệp", "File name"), c);
                    if !browser {
                        let size = match self.preview.info.size {
                            Some(n) if self.preview.info.estimate => format!("≈ {}", bytes(n)),
                            Some(n) => bytes(n),
                            None if self.preview.pending() => {
                                tr!("Đang kiểm tra…", "Checking…").into()
                            }
                            None => tr!("Chưa rõ dung lượng", "Size unknown").into(),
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
                        .hint_text(tr!("Dùng tên từ nguồn tải", "Use original file name")),
                );
                if resp.changed() {
                    self.preview.edited = self.preview.name != self.preview.info.name;
                }
                enter |= resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                self.preview.apply_name(&mut input);
            });
            if let Some(g) = group {
                ui.vertical(|ui| {
                    caption(ui, "refresh-cw", tr!("Đổi định dạng", "Convert to"), c);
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
                ui.label(
                    RichText::new(tr!("Sẽ lưu", "Save as"))
                        .color(c.sub)
                        .font(font(13.)),
                );
                let name = input.destination_name();
                let (area, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
                let color = if input.convert == crate::convert::Target::Keep {
                    c.fg
                } else {
                    c.gold
                };
                if filename_label(ui.painter(), area, &name, bold(13.), color) {
                    resp.on_hover_text(name);
                }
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
        let batch = self.browser.len() > 1;
        let (mut inputs, enter) = if batch {
            let mut items = self.browser.clone();
            if self.mode != 0 {
                for item in &mut items {
                    item.mode = ["auto", "direct", "media"][self.mode].into();
                    if self.mode == 1 {
                        item.output = Default::default();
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
                tr_format!("{} tệp đã chọn", "{} files selected", items.len()),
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
                tr_format!(
                    "Đổi {changed} tệp  ·  Giữ nguyên {} tệp",
                    "Convert {changed} files  ·  Keep {} originals",
                    valid - changed
                ),
                font(13.),
                c.sub,
            );
            let remove = self.bulk.list.show(ui, &mut items, true, c);
            for (saved, current) in self.browser.iter_mut().zip(&items) {
                saved.custom_name.clone_from(&current.custom_name);
            }
            if let Some(i) = remove {
                items.remove(i);
                self.browser.remove(i);
                self.url = self.browser[0].url.clone();
            }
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
            .map(|v| tr_format!("Tự động · {}", "Auto · {}", category::display_name(&v.name)))
            .unwrap_or_else(|| {
                if s.automatic {
                    tr!("Tự động phân loại", "Auto categorize").into()
                } else {
                    tr!("Thư mục mặc định", "Default folder").into()
                }
            });
        let previous = self.choice;
        let selected = match self.choice {
            None => &default,
            Some(0) => tr!("Không phân loại", "Uncategorized"),
            Some(i) => s
                .categories
                .get(i - 1)
                .map_or(default.as_str(), |v| category::display_name(&v.name)),
        };
        ui.add_space(7.);
        ui.columns(2, |cols| {
            let left = &mut cols[0];
            caption(
                left,
                "sliders-horizontal",
                tr!("Chế độ tải", "Download mode"),
                c,
            );
            let modes = [
                tr!("Tự động (đề xuất)", "Auto (recommended)"),
                tr!("Tệp trực tiếp", "Direct file"),
                tr!("Video trên web", "Web video"),
            ];
            ComboBox::from_id_salt("mode")
                .width(left.available_width())
                .selected_text(modes[self.mode])
                .show_ui(left, |ui| {
                    for (idx, title) in modes.iter().enumerate() {
                        ui.selectable_value(&mut self.mode, idx, *title);
                    }
                });
            let right = &mut cols[1];
            caption(right, "tag", tr!("Danh mục", "Category"), c);
            ComboBox::from_id_salt("choice")
                .width(right.available_width())
                .truncate()
                .selected_text(selected)
                .show_ui(right, |ui| {
                    ui.selectable_value(&mut self.choice, None, &default);
                    ui.selectable_value(
                        &mut self.choice,
                        Some(0),
                        tr!("Không phân loại", "Uncategorized"),
                    );
                    for (i, v) in s.categories.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.choice,
                            Some(i + 1),
                            category::display_name(&v.name),
                        );
                    }
                });
        });
        let quality = if s.quality == 0 {
            tr!("chất lượng tốt nhất", "best quality").into()
        } else {
            tr_format!("tối đa {}p", "up to {}p", s.quality)
        };
        let tip = match self.mode {
            _ if batch => tr!(
                "Tệp đã đúng định dạng sẽ được giữ nguyên.",
                "Files already in the target format will be kept."
            )
            .into(),
            _ if inputs[0].browser.is_some() && !self.preview.info.media => tr!(
                "Giữ trình duyệt mở · 1 luồng · Tải lại từ đầu khi tiếp tục.",
                "Keep your browser open · 1 connection · Resumes from the beginning."
            )
            .into(),
            _ if inputs[0].convert != crate::convert::Target::Keep => tr!(
                "SuDM sẽ đổi định dạng sau khi tải xong và chỉ lưu tệp kết quả.",
                "SuDM will convert the download and save only the result."
            )
            .into(),
            _ if self.preview.info.resumable == Some(true) => tr!(
                "Tệp trực tiếp · Có thể tải tiếp nếu nguồn không thay đổi.",
                "Direct file · Resumable if the source stays unchanged."
            )
            .into(),
            _ if self.preview.info.resumable == Some(false) => tr!(
                "Tệp trực tiếp · Nguồn không hỗ trợ tải tiếp an toàn.",
                "Direct file · Safe resume unavailable."
            )
            .into(),
            1 => tr!(
                "Lưu nguyên tệp ở đường dẫn này, không tìm video trong trang.",
                "Save the file at this URL without searching the page for videos."
            )
            .into(),
            _ if inputs[0].output != crate::media::Output::Auto => inputs[0].output.label(),
            2 => tr_format!(
                "Tìm video trên trang và ghép hình với âm thanh, {quality}.",
                "Find video on the page and merge with audio, {quality}."
            ),
            _ if self.preview.info.media => {
                tr_format!(
                    "Video trên web · Chọn {quality} và ghép âm thanh nếu cần.",
                    "Web video · Select {quality} and merge audio if needed."
                )
            }
            _ if self.preview.pending() || inputs[0].url.is_empty() => tr!(
                "SuDM tự nhận diện liên kết tệp hoặc trang phát video.",
                "SuDM detects direct links and video pages automatically."
            )
            .into(),
            _ => tr!(
                "Tệp trực tiếp · Giữ nguyên chất lượng và chia luồng khi có thể.",
                "Direct file · Original quality and multiple connections when available."
            )
            .into(),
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
            .on_hover_text(tr!(
                "Bấm để xem cách chọn chế độ tải",
                "How to choose a download mode"
            ));
        Popup::from_toggle_button_response(&resp).width(460.).show(|ui| {
            for (title,explanation) in [
                (tr!("Tự động", "Auto"), tr!("SuDM nhận diện liên kết và chọn một trong hai cách bên dưới.", "SuDM detects the link and selects a mode below.")),
                (tr!("Tệp trực tiếp", "Direct file"), tr!("Lưu tệp gốc, chẳng hạn ảnh, tài liệu, tệp nén hoặc video MP4. SuDM chia tệp thành nhiều phần để tải nhanh hơn nếu máy chủ cho phép.", "Save an original image, document, archive or MP4. SuDM downloads in parts when the server allows it.")),
                (tr!("Video trên web", "Web video"), tr!("Tìm video trong trang phát, HLS hoặc DASH và ghép hình với tiếng nếu cần. Chất lượng cao nhất theo giới hạn ở Cài đặt → Tải xuống.", "Find video on a page, HLS or DASH stream and merge audio if needed. Quality is limited by Settings → Downloads.")),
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
            ui.colored_label(
                c.red,
                tr!(
                    "Thiếu công cụ video trong thư mục bin.",
                    "Missing video tools in the bin folder."
                ),
            );
        }
        (inputs, enter)
    }
}
