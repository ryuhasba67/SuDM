use super::*;
use crate::convert::{Group, Target, extension};

pub(super) fn picker(
    ui: &mut Ui,
    g: Group,
    target: &mut Target,
    single: Option<&Input>,
    c: Palette,
) {
    // The final container of a web stream is known only after download.
    let source = single.map(|f| {
        if crate::manager::parse_url(&f.url).is_ok_and(|u| f.media(&u)) {
            String::new()
        } else {
            f.source_name()
        }
    });
    let allowed = |t: Target| {
        t == Target::Keep
            || source
                .as_deref()
                .is_none_or(|s| t != Target::Merge && t.needed(s))
    };
    if !allowed(*target) || !g.choices().contains(target) {
        *target = Target::Keep;
    }
    ui.scope(|ui| {
        if *target != Target::Keep {
            let v = ui.visuals_mut();
            v.widgets.inactive.weak_bg_fill = c.tint;
            v.widgets.inactive.bg_stroke = Stroke::new(1_f32, c.gold.gamma_multiply(0.6));
            v.override_text_color = Some(c.gold);
        }
        ComboBox::from_id_salt(("convert", g as usize))
            .width(ui.available_width())
            .selected_text(RichText::new(target.label()).font(bold(13.)))
            .show_ui(ui, |ui| {
                ui.visuals_mut().override_text_color = Some(c.fg);
                for &choice in g.choices().iter().filter(|&&t| allowed(t)) {
                    ui.selectable_value(target, choice, choice.label());
                }
            });
    });
}

pub(super) fn groups(ui: &mut Ui, items: &mut [Input], targets: &mut [Target; 5], c: Palette) {
    let groups: Vec<_> = items.iter().map(Input::group).collect();
    let present: Vec<_> = Group::ALL
        .into_iter()
        .filter(|g| groups.contains(&Some(*g)))
        .collect();
    let compact = present.len() > 1;
    for pair in present.chunks(2) {
        ui.columns(if compact { 2 } else { 1 }, |cols| {
            for (ui, &g) in cols.iter_mut().zip(pair) {
                let (icon, label) = match g {
                    Group::Image => ("image", tr!("Hình ảnh", "Images")),
                    Group::Video => ("film", "Video"),
                    Group::Audio => ("file-music", tr!("Âm thanh", "Audio")),
                    Group::Pdf => ("file-text", "PDF"),
                    Group::Office => ("file-text", "Office"),
                };
                let target = &mut targets[g as usize];
                let (a, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
                let p = ui.painter();
                p.rect_filled(a, 8., c.card);
                mark(p, a.left_center() + vec2(16., 0.), icon, 16., c.gold);
                let title = if compact {
                    label.to_owned()
                } else if g == Group::Pdf {
                    tr!("Tất cả tệp PDF", "All PDFs").into()
                } else if g == Group::Office {
                    tr!("Tất cả tài liệu Office", "All Office documents").into()
                } else {
                    tr_format!("Tất cả {}", "All {}", label.to_lowercase())
                };
                text(p, a.left_center() + vec2(32., 0.), title, bold(13.5), c.fg);
                let width = if compact { 135. } else { 162. };
                let mut right = child(
                    ui,
                    rect(a.right() - width - 5., a.top() + 4., width, 30.),
                    g as usize,
                );
                let matching = groups
                    .iter()
                    .enumerate()
                    .filter(|(_, group)| **group == Some(g));
                let mut indices = matching.clone();
                let (first, _) = indices.next().unwrap();
                let single = indices.next().is_none().then_some(&items[first]);
                picker(&mut right, g, target, single, c);
                for (i, _) in matching {
                    items[i].convert = *target;
                }
            }
        });
    }
}

pub(super) fn summary(input: &Input) -> String {
    let source = input.source_name();
    if !input.convert.needed(&source) {
        return tr!("Giữ nguyên", "Keep original").into();
    }
    if input.convert == Target::Merge {
        return tr!("Gộp PDF", "Merge PDF").into();
    }
    format!(
        "{} → {}",
        crate::convert::display_ext(&extension(&source)),
        crate::convert::display_ext(&extension(&input.destination_name()))
    )
}

pub(super) fn folder(
    ui: &mut Ui,
    manager: &Shared,
    custom: &mut Option<PathBuf>,
    default: &std::path::Path,
    mixed: bool,
    c: Palette,
) {
    let recent = manager.lock().unwrap().recent_folders.clone();
    let dest = custom.as_deref().unwrap_or(default);
    let label = if mixed && custom.is_none() {
        tr!("Theo danh mục của từng tệp", "By file category").to_owned()
    } else {
        dest.display().to_string()
    };
    let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    let area = a.with_max_x(a.right() - if custom.is_some() { 72. } else { 36. });
    let response = ui
        .interact(area, ui.id().with("save-folder"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{label}\n{}",
            if recent.is_empty() {
                tr!("Chọn thư mục lưu tệp", "Choose a download folder")
            } else {
                tr!("Chọn thư mục gần đây", "Choose a recent folder")
            }
        ));
    let p = ui.painter();
    p.rect_filled(a, 7., if response.hovered() { c.tint } else { c.raised });
    mark(p, a.left_center() + vec2(19., 0.), "folder", 16., c.gold);
    text(
        p,
        a.left_center() + vec2(36., 0.),
        tr!("Lưu vào", "Save to"),
        font(13.),
        c.sub,
    );
    clipped(
        p,
        rect(a.left() + 101., a.top(), area.width() - 140., 36.),
        &label,
        bold(13.5),
        c.fg,
    );
    if !recent.is_empty() {
        mark(
            p,
            area.right_center() - vec2(18., 0.),
            "chevron-down",
            16.,
            c.gold,
        );
    }
    focus_ring(&response, c);
    if tool(
        ui,
        rect(a.right() - 34., a.top() + 2., 32., 32.),
        "ellipsis",
        tr!("Chọn thư mục khác", "Choose another folder"),
        c,
    ) || recent.is_empty() && response.clicked()
    {
        let mut picker = rfd::FileDialog::new()
            .set_title(tr!("Chọn thư mục lưu tệp", "Choose a download folder"));
        if let Some(dir) = dest.ancestors().find(|p| p.is_dir()) {
            picker = picker.set_directory(dir);
        }
        if let Some(path) = picker.pick_folder() {
            *custom = Some(path);
        }
    }
    if custom.is_some()
        && tool(
            ui,
            rect(a.right() - 70., a.top() + 2., 32., 32.),
            "rotate-ccw",
            tr!("Dùng lại thư mục theo danh mục", "Use category folder"),
            c,
        )
    {
        *custom = None;
    }
    if !recent.is_empty() {
        Popup::from_toggle_button_response(&response)
            .width(area.width())
            .show(|ui| {
                ui.label(
                    RichText::new(tr!("Thư mục gần đây", "Recent folders"))
                        .color(c.gold)
                        .font(bold(13.)),
                );
                ScrollArea::vertical().max_height(175.).show(ui, |ui| {
                    for path in recent {
                        let name = path.display().to_string();
                        if ui
                            .add(
                                Button::selectable(custom.as_ref() == Some(&path), &name)
                                    .truncate()
                                    .min_size(vec2(ui.available_width(), 30.)),
                            )
                            .on_hover_text(&name)
                            .clicked()
                        {
                            *custom = Some(path);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if ui
                    .button(tr!("Xóa lịch sử thư mục", "Clear recent folders"))
                    .clicked()
                {
                    let mut q = manager.lock().unwrap();
                    if let Err(e) = q.clear_folders() {
                        q.warning = tr_format!(
                            "Không lưu được lịch sử thư mục · {e}",
                            "Could not save recent folders · {e}"
                        );
                    }
                    ui.close();
                }
            });
    }
    if !mixed || custom.is_some() {
        verification::free_space(ui, custom.as_deref().unwrap_or(default), c);
    }
}
pub(super) fn requirements(ui: &mut Ui, items: &[Input], c: Palette) {
    if items
        .iter()
        .any(|i| i.convert != Target::Keep && matches!(i.group(), Some(Group::Pdf | Group::Office)))
    {
        preferences::hint(
            ui,
            tr!(
                "Đổi tài liệu cần cài LibreOffice trên máy.",
                "Document conversion requires LibreOffice."
            ),
            c,
        );
    }
}
