use crate::{
    category::{self, Category},
    icons::glyph,
    manager::{Input, Job, Settings, Shared, Status},
    notice,
};
use Status::*;
use egui::*;
use std::{path::PathBuf, time::Duration};

mod batch;
mod bulk;
mod conversion;
mod dialog;
mod download_form;
mod preferences;
mod selection;
mod timing;
mod verification;
fn menu() -> [(&'static str, &'static str); 13] {
    [
        ("layers", tr!("Tất cả lượt tải", "All downloads")),
        ("download", tr!("Đang tải", "Downloading")),
        ("clock-3", tr!("Đang chờ", "Queued")),
        ("circle-pause", tr!("Tạm dừng", "Paused")),
        ("circle-check", tr!("Hoàn tất", "Completed")),
        ("circle-exclamation-point", tr!("Lỗi", "Error")),
        ("film", "Video"),
        ("file-music", tr!("Âm thanh", "Audio")),
        ("image", tr!("Hình ảnh", "Images")),
        ("file-text", tr!("Tài liệu", "Documents")),
        ("file-archive", tr!("Tệp nén", "Archives")),
        ("app-window", tr!("Chương trình", "Programs")),
        ("box", tr!("Khác", "Other")),
    ]
}
type C = Color32;
const GOLD: C = C::from_rgb(230, 185, 122);
#[derive(Clone, Copy)]
struct Palette {
    bg: C,
    side: C,
    card: C,
    raised: C,
    line: C,
    fg: C,
    sub: C,
    gold: C,
    tint: C,
    red: C,
    success: C,
}
impl Palette {
    fn new(light: bool) -> Self {
        let gray = C::from_gray;
        if light {
            Self {
                bg: gray(245),
                side: gray(255),
                card: gray(255),
                raised: gray(240),
                line: gray(224),
                fg: gray(28),
                sub: gray(94),
                gold: C::from_rgb(128, 81, 30),
                tint: C::from_rgb(252, 238, 219),
                red: C::from_rgb(175, 55, 50),
                success: C::from_rgb(18, 112, 79),
            }
        } else {
            Self {
                bg: gray(15),
                side: gray(22),
                card: gray(25),
                raised: gray(34),
                line: gray(47),
                fg: gray(242),
                sub: gray(166),
                gold: GOLD,
                tint: C::from_rgb(55, 44, 31),
                red: C::from_rgb(248, 143, 126),
                success: C::from_rgb(109, 207, 164),
            }
        }
    }
}
fn font(size: f32) -> FontId {
    FontId::proportional(size)
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
fn sym(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("lucide".into()))
}
fn mark(p: &Painter, pos: Pos2, key: &str, size: f32, col: C) {
    p.text(pos, Align2::CENTER_CENTER, glyph(key), sym(size), col);
}
fn text(p: &Painter, pos: Pos2, s: impl ToString, f: FontId, col: C) {
    p.text(pos, Align2::LEFT_CENTER, s.to_string(), f, col);
}
fn clipped(p: &Painter, r: Rect, s: &str, f: FontId, col: C) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(s.into(), f, col);
    job.wrap.max_width = r.width().max(5.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    let width = galley.size().x;
    p.galley(
        pos2(r.left(), r.center().y - galley.size().y / 2.),
        galley,
        col,
    );
    width
}
// Reserve the suffix before laying out the stem, including at high DPI.
fn split_filename(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 && (2..=16).contains(&(name.len() - i)) => name.split_at(i),
        _ => (name, ""),
    }
}

fn filename_label(p: &Painter, r: Rect, name: &str, font: FontId, color: C) -> bool {
    let full = p.layout_no_wrap(name.into(), font.clone(), color);
    if full.size().x <= r.width() {
        p.galley(r.left_center() - vec2(0., full.size().y / 2.), full, color);
        return false;
    }
    let (stem, suffix) = split_filename(name);
    let tail = p.layout_no_wrap(suffix.into(), font.clone(), color);
    if suffix.is_empty() || tail.size().x + font.size > r.width() {
        clipped(p, r, name, font, color);
    } else {
        let start = r.with_max_x(r.right() - tail.size().x);
        let x = r.left() + clipped(p, start, stem, font, color);
        p.galley(pos2(x, r.center().y - tail.size().y / 2.), tail, color);
    }
    true
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn child(ui: &mut Ui, r: Rect, id: impl std::hash::Hash) -> Ui {
    ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    )
}
fn box_bg(ui: &Ui, r: Rect, c: Palette) {
    ui.painter().rect(
        r,
        12.,
        c.card,
        Stroke::new(1_f32, c.line),
        StrokeKind::Inside,
    );
}
fn focus_ring(response: &Response, c: Palette) {
    if response.has_focus() {
        response
            .ctx
            .layer_painter(response.layer_id)
            .with_clip_rect(response.interact_rect.expand(4.))
            .rect_stroke(
                response.rect.expand(4.),
                11.,
                Stroke::new(2_f32, c.gold),
                StrokeKind::Inside,
            );
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
    }
}
fn chip(ui: &Ui, r: Rect, key: &str, title: &str, primary: bool, c: Palette) -> Response {
    let response = ui
        .interact(
            r,
            ui.id().with((key, title, r.min.x as i32, r.min.y as i32)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = response.hovered();
    let fg = if primary {
        C::from_gray(24)
    } else if hot {
        c.gold
    } else {
        c.fg
    };
    let fill = if primary {
        if hot {
            C::from_rgb(240, 204, 156)
        } else {
            GOLD
        }
    } else if hot {
        c.tint
    } else {
        c.raised
    };
    let p = ui.painter();
    if primary || !title.is_empty() || hot {
        p.rect_filled(r, 8., fill);
    }
    if title.is_empty() {
        mark(p, r.center(), key, 17., if hot { c.gold } else { c.sub })
    } else {
        let label = p.layout_no_wrap(title.into(), bold(13.), fg);
        let x = r.center().x - (label.size().x + if key.is_empty() { 0. } else { 24. }) / 2.;
        if !key.is_empty() {
            mark(
                p,
                pos2(x + 8., r.center().y),
                key,
                16.,
                if primary { fg } else { c.gold },
            );
        }
        p.galley(
            pos2(
                x + if key.is_empty() { 0. } else { 24. },
                r.center().y - label.size().y / 2.,
            ),
            label,
            fg,
        );
    }
    focus_ring(&response, c);
    response
}
fn tool(ui: &Ui, r: Rect, key: &str, tip: &str, c: Palette) -> bool {
    chip(ui, r, key, "", false, c).on_hover_text(tip).clicked()
}
fn bar(ui: &Ui, r: Rect, f: f32, c: Palette) {
    let p = ui.painter();
    p.rect_filled(r, 4., c.line);
    if f > 0. {
        p.rect_filled(
            rect(r.left(), r.top(), r.width() * f.min(1.), r.height()),
            4.,
            c.gold,
        );
    }
}
pub(crate) fn bytes(n: u64) -> String {
    let mut val = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB"] {
        if val < 1024. {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{val:.1} {unit}")
            };
        }
        val /= 1024.;
    }
    format!("{n} B")
}
fn clock_duration(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}
fn remaining_time(j: &Job) -> Option<String> {
    (j.status == Running
        && j.speed > 0
        && j.total > j.bytes
        && j.replacement.is_none()
        && j.relocate.is_none())
    .then(|| clock_duration((j.total - j.bytes).div_ceil(j.speed)))
}
fn elapsed_label(j: &Job) -> String {
    match j.elapsed() {
        Some(d) if d.as_secs() == 0 && j.status == Done => tr!("< 1 giây", "< 1 sec").into(),
        Some(d) => clock_duration(d.as_secs()),
        None => "—".into(),
    }
}

#[derive(Clone, Copy)]
struct TableColumns {
    name: f32,
    status: f32,
    size: f32,
    speed: Option<f32>,
    elapsed: f32,
    completed: Option<f32>,
}
impl TableColumns {
    fn new(table: Rect) -> Self {
        let w = table.width();
        let right = table.right() - 110.;
        let completed = (w >= 820.).then(|| right - (w * 0.105).clamp(100., 116.));
        let elapsed = completed.unwrap_or(right) - (w * 0.11).clamp(86., 120.);
        let speed = (w >= 760.).then(|| elapsed - (w * 0.095).clamp(82., 110.));
        let size = speed.unwrap_or(elapsed) - (w * 0.10).clamp(83., 114.);
        Self {
            name: table.left() + 41.,
            status: size - (w * 0.155).clamp(119., 192.),
            size,
            speed,
            elapsed,
            completed,
        }
    }
}
fn job_bar(ui: &Ui, r: Rect, j: &Job, c: Palette) {
    bar(ui, r, pct(j), c);
    if j.converting == Some(0.) {
        let t = ui.input(|i| i.time) as f32;
        let x = r.left() + r.width() * 0.33 * (1. + (t * 3.).sin());
        ui.painter()
            .rect_filled(rect(x, r.top(), r.width() * 0.34, r.height()), 4., c.gold);
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}
fn measurable(j: &Job) -> bool {
    j.converting
        .map_or(j.total > 0 || j.status == Done, |v| v > 0.)
}
fn conversion_label(j: &Job) -> String {
    let source = crate::convert::display_ext(&j.source_ext);
    let dest = crate::convert::display_ext(&crate::convert::extension(&j.name));
    if j.convert == crate::convert::Target::Keep && j.output == crate::media::Output::Mp3 {
        tr!("Tách âm thanh MP3", "Extract MP3").into()
    } else if j.convert == crate::convert::Target::Compress {
        tr_format!("Nén nhẹ → {dest}", "Compress → {dest}")
    } else if j.convert == crate::convert::Target::Merge {
        tr!("Gộp PDF", "Merge PDF").into()
    } else if !j.convert.needed(&format!("file.{source}")) {
        tr_format!("Giữ nguyên {source}", "Keep {source}")
    } else if source.is_empty() {
        tr_format!("Đổi sang {dest}", "Convert to {dest}")
    } else {
        format!("{source} → {dest}")
    }
}
fn pct(j: &Job) -> f32 {
    if let Some(progress) = j.converting {
        return progress;
    }
    if j.status == Done {
        1.
    } else if j.total == 0 {
        0.
    } else {
        (j.bytes as f32 / j.total as f32).min(1.)
    }
}
fn status(j: &Job) -> usize {
    match j.status {
        Running => 1,
        Queued => 2,
        Paused | Pausing => 3,
        Done => 4,
        Error => 5,
    }
}
fn kind(j: &Job) -> usize {
    file_kind(&j.name, j.media)
}
fn file_kind(name: &str, media: bool) -> usize {
    let ext = name.rsplit('.').next().unwrap_or_default();
    let lower;
    let ext = if ext.bytes().any(|b| b.is_ascii_uppercase()) {
        lower = ext.to_ascii_lowercase();
        lower.as_str()
    } else {
        ext
    };
    match ext {
        "mp4" | "webm" | "mkv" | "avi" | "mov" | "m4v" | "flv" | "ts" | "mpg" | "mpeg" | "wmv"
        | "ogv" | "m3u8" | "mpd" => 6,
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "opus" | "aac" | "wma" | "aiff" | "mka" => 7,
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg" | "bmp" | "avif" | "tif" | "tiff"
        | "heif" | "heic" | "ico" | "psd" | "raw" | "dng" | "jxl" => 8,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "csv" | "txt" | "epub"
        | "md" | "rtf" | "odt" => 9,
        "zip" | "rar" | "7z" | "gz" | "tar" | "tgz" | "bz" | "bz2" | "xz" | "zst" => 10,
        "exe" | "msi" | "msix" | "appx" | "apk" | "dmg" | "deb" | "rpm" | "iso" | "pkg" => 11,
        _ if media => 6,
        _ => 12,
    }
}
#[derive(Clone)]
enum Dialog {
    Add,
    Bulk,
    Bandwidth,
    Schedule,
    BatchResult(usize, Vec<String>),
    Detail(String),
    Connect,
    Update,
    Remove(String, bool),
    RemoveSelected,
    Verify(String),
    Category(usize),
    DeleteCategory(usize),
    Reset,
}
pub struct Desktop {
    pub open_mini: bool,
    schedule: timing::Schedule,
    pub manager: Shared,
    pub standalone: bool,
    pub dialog_height: f32,
    pub center_popup: bool,
    pub dialog_max: f32,
    pub inline_prompts: bool,
    pub exiting: bool,
    online: bool,
    available: bool,
    logo: TextureHandle,
    light: Option<bool>,
    filter: usize,
    query: String,
    sort: u8,
    selected: std::collections::HashSet<String>,
    verify: Option<verification::Verification>,
    modal: Option<Dialog>,
    browser: Vec<Input>,
    preview: crate::preview::Preview,
    show_url: bool,
    copied_code: Option<std::time::Instant>,
    replacement: Option<(String, String)>,
    focus_replacement: bool,
    bulk: bulk::Bulk,
    options: bulk::Options,
    cap: u32,
    url: String,
    mode: usize,
    choice: Option<usize>,
    custom_folder: Option<PathBuf>,
    expanded: bool,
    draft: Option<Settings>,
    page: usize,
    edit: Category,
    edit_folder: String,
    message: String,
    trace: [u64; 60],
}
impl Desktop {
    pub fn fonts(ctx: &Context) {
        let mut defs = FontDefinitions::default();
        let fonts =
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
        for (k, file) in [
            ("normal", "segoeui.ttf"),
            ("strong", "seguisb.ttf"),
            ("symbols", "seguisym.ttf"),
        ] {
            if let Ok(b) = std::fs::read(fonts.join(file)) {
                defs.font_data
                    .insert(k.into(), FontData::from_owned(b).into());
            }
        }
        if defs.font_data.contains_key("normal") {
            defs.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "normal".into())
        }
        if defs.font_data.contains_key("symbols") {
            defs.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .push("symbols".into());
        }
        let mut strong = defs.families[&FontFamily::Proportional].clone();
        if defs.font_data.contains_key("strong") {
            strong.insert(0, "strong".into())
        }
        defs.families
            .insert(FontFamily::Name("strong".into()), strong);
        defs.font_data.insert(
            "lucide".into(),
            FontData::from_static(include_bytes!("../assets/lucide.ttf")).into(),
        );
        defs.families
            .insert(FontFamily::Name("lucide".into()), vec!["lucide".into()]);
        ctx.set_fonts(defs);
    }
    pub fn new(ctx: &Context, manager: Shared, online: bool) -> Self {
        Self::fonts(ctx);
        let logo = ctx.load_texture(
            "SuDM",
            ColorImage::from_rgba_unmultiplied([64, 64], crate::native::MARK),
            TextureOptions::LINEAR,
        );
        Self {
            open_mini: false,
            schedule: Default::default(),
            manager,
            standalone: false,
            dialog_height: 490.,
            center_popup: false,
            dialog_max: 660.,
            inline_prompts: false,
            online,
            available: crate::media::ready(),
            logo,
            light: None,
            exiting: false,
            filter: 0,
            query: String::new(),
            sort: 0,
            selected: Default::default(),
            verify: None,
            modal: None,
            browser: Vec::new(),
            preview: Default::default(),
            show_url: false,
            copied_code: None,
            replacement: None,
            focus_replacement: false,
            bulk: Default::default(),
            options: Default::default(),
            cap: 0,
            url: String::new(),
            mode: 0,
            choice: None,
            custom_folder: None,
            expanded: false,
            draft: None,
            page: 0,
            edit: Category::default(),
            edit_folder: String::new(),
            message: String::new(),
            trace: [0; 60],
        }
    }
    pub fn on_hide_to_tray(&mut self) {
        let m = self.manager.lock().unwrap();
        if matches!(self.modal, Some(Dialog::Update)) && m.updates.hide_dialog && !m.updates.restart
        {
            self.modal = None;
        }
    }
    pub fn close(&mut self) {
        self.exiting = true;
        self.modal = None;
        let mut m = self.manager.lock().unwrap();
        m.close_queue();
    }
    fn result(&mut self, r: anyhow::Result<()>) -> bool {
        match r {
            Ok(()) => true,
            Err(e) => {
                self.message = format!("{e:#}");
                false
            }
        }
    }
    fn act(&mut self, cmd: &str, id: &str) {
        let r = self.manager.lock().unwrap().action(cmd, id);
        self.result(r);
    }
    fn show(&mut self, dlg: Dialog) {
        if matches!(dlg, Dialog::Bulk | Dialog::Add) {
            self.options = Default::default();
        }
        self.modal = Some(dlg);
        self.message.clear()
    }
    fn add_dialog(&mut self) {
        self.browser.clear();
        self.preview = Default::default();
        self.show_url = false;
        self.url.clear();
        self.mode = 0;
        self.choice = None;
        self.custom_folder = None;
        self.show(Dialog::Add)
    }
    pub fn popup_open(&self) -> bool {
        self.modal.is_some()
    }
    pub fn popup_title(&self) -> &'static str {
        if !self.browser.is_empty() || matches!(self.modal, Some(Dialog::BatchResult(..))) {
            tr!("SuDM · Tải xuống từ trình duyệt", "SuDM · Browser download")
        } else {
            tr!("SuDM · Chi tiết lượt tải", "SuDM · Download details")
        }
    }
    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if (self.standalone || self.inline_prompts)
            && !self.exiting
            && matches!(self.modal, None | Some(Dialog::Detail(_)))
        {
            let prompt = self.manager.lock().unwrap().prompts.pop_front();
            if let Some(inputs) = prompt {
                self.add_dialog();
                self.url = inputs[0].url.clone();
                self.browser = inputs;
                self.center_popup = true;
            }
        }
        let (settings, warning, collision) = {
            let mut m = self.manager.lock().unwrap();
            self.trace = m.trace.values;
            if !self.standalone && self.modal.is_none() && self.draft.is_none() && !self.exiting {
                self.modal = m.pending.take().map(Dialog::Detail);
            }
            if !self.standalone
                && !self.exiting
                && self.modal.is_none()
                && m.updates.show_dialog
                && m.updates.available
            {
                self.modal = Some(Dialog::Update);
            }
            if matches!(self.modal, Some(Dialog::Update)) {
                m.updates.show_dialog = false;
            }
            (
                m.settings.clone(),
                if self.standalone {
                    String::new()
                } else {
                    std::mem::take(&mut m.warning)
                },
                m.collisions.front().cloned(),
            )
        };
        if !warning.is_empty() {
            self.message = warning;
        }
        crate::language::set(settings.english);
        let c = Palette::new(settings.light);
        if self.light != Some(settings.light) {
            self.light = Some(settings.light);
            let mut vis = if settings.light {
                Visuals::light()
            } else {
                Visuals::dark()
            };
            vis.panel_fill = c.bg;
            vis.window_fill = c.side;
            vis.extreme_bg_color = c.bg;
            vis.override_text_color = Some(c.fg);
            vis.selection.bg_fill = c.tint;
            vis.selection.stroke = Stroke::new(1_f32, c.gold);
            vis.widgets.inactive.weak_bg_fill = c.raised;
            vis.widgets.inactive.bg_fill = c.raised;
            vis.widgets.hovered.weak_bg_fill = c.tint;
            vis.widgets.hovered.bg_stroke = Stroke::new(1_f32, c.gold);
            vis.widgets.active.bg_stroke = Stroke::new(1_f32, c.gold);
            vis.window_stroke = Stroke::new(1_f32, c.line);
            vis.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, c.line);
            for w in [
                &mut vis.widgets.active,
                &mut vis.widgets.hovered,
                &mut vis.widgets.inactive,
            ] {
                w.corner_radius = 6.into();
            }
            ctx.set_visuals(vis);
            ctx.global_style_mut(|s| {
                s.spacing.interact_size.y = 30.;
                s.spacing.button_padding = vec2(10., 5.);
                s.spacing.item_spacing = vec2(8., 6.);
                s.text_styles.insert(TextStyle::Body, font(14.));
                s.text_styles.insert(TextStyle::Button, font(13.));
            });
        }
        if self.standalone {
            CentralPanel::default()
                .frame(Frame::NONE.fill(c.side))
                .show_inside(ui, |_| {});
            if let Some(dlg) = self.modal.clone() {
                self.dialog(&ctx, dlg, c, &settings);
            }
            return;
        }
        if self.power_dialog(&ctx, c) {
            return;
        }
        if collision.is_none() && self.modal.is_none() && self.draft.is_none() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::N)) {
                self.show(Dialog::Bulk)
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::N)) {
                self.add_dialog()
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)) {
                ctx.memory_mut(|m| m.request_focus(Id::new("query")))
            }
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(c.bg))
            .show_inside(ui, |ui| {
                let r = ui.max_rect();
                if let Some(mut draft) = self.draft.take() {
                    if self.settings(ui, r, c, &mut draft) {
                        self.draft = Some(draft)
                    }
                } else {
                    self.home(ui, r, c, &settings)
                }
            });
        if let Some(conflict) = collision.filter(|_| !self.exiting) {
            self.collision_dialog(&ctx, conflict, c);
        } else if let Some(dlg) = self.modal.clone() {
            self.dialog(&ctx, dlg, c, &settings)
        } else if !self.message.is_empty() || self.exiting {
            let msg = if self.exiting {
                tr!("Đang tạm dừng các lượt tải…", "Pausing downloads…")
            } else {
                &self.message
            };
            let mut dismiss = false;
            Area::new("notice".into())
                .anchor(Align2::CENTER_BOTTOM, [0., -18.])
                .order(Order::Foreground)
                .show(&ctx, |ui| {
                    Frame::new()
                        .fill(c.raised)
                        .corner_radius(10)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_max_width(620.);
                                ui.label(msg);
                                dismiss = ui.button(tr!("Đóng", "Close")).clicked();
                            });
                        });
                });
            if dismiss {
                self.message.clear()
            }
        }
    }
    fn home(&mut self, ui: &mut Ui, r: Rect, c: Palette, s: &Settings) {
        let w = r.width();
        let h = r.height();
        let rail = if w < 1000. { 200. } else { 222. };
        let x = rail + 24.;
        let end = w - 24.;
        let p = ui.painter().clone();
        p.rect_filled(rect(0., 0., rail, h), 0., c.side);
        p.vline(rail, 0.0..=h, Stroke::new(1_f32, c.line));
        p.image(
            self.logo.id(),
            rect(21., 21., 44., 44.),
            rect(0., 0., 1., 1.),
            C::WHITE,
        );
        text(&p, pos2(76., 31.), "SuDM", bold(24.), c.fg);
        text(
            &p,
            pos2(151., 33.),
            crate::update::VERSION,
            font(12.),
            c.gold,
        );
        text(&p, pos2(76., 54.), "Su Download Manager", font(11.5), c.sub);
        if chip(
            ui,
            rect(16., 85., rail - 32., 41.),
            "plus",
            tr!("Thêm liên kết", "Add link"),
            true,
            c,
        )
        .clicked()
        {
            self.add_dialog()
        }
        if chip(
            ui,
            rect(16., 133., rail - 32., 34.),
            "layers",
            tr!("Thêm nhiều liên kết", "Add multiple links"),
            false,
            c,
        )
        .on_hover_text("Ctrl + Shift + N")
        .clicked()
        {
            self.show(Dialog::Bulk);
        }
        let mut counts = [0usize; 13];
        let mut speed = 0_u64;
        let mut can_resume = false;
        let (update, extension) = {
            let m = self.manager.lock().unwrap();
            counts[0] = m.jobs.len();
            for j in &m.jobs {
                counts[status(j)] += 1;
                counts[kind(j)] += 1;
                can_resume |= matches!(j.status, Paused | Error);
                if j.status == Running {
                    speed = speed.saturating_add(j.speed);
                }
            }
            (m.updates.available, m.extension_version.clone())
        };
        let extra = if update { 40. } else { 0. };
        let mut nav = child(ui, rect(10., 179., rail - 20., h - 279. - extra), "nav");
        ScrollArea::vertical()
            .id_salt("filters")
            .show(&mut nav, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                for (i, (icon, title)) in menu().iter().enumerate() {
                    if i == 0 || i == 6 {
                        if i == 6 {
                            ui.add_space(10.)
                        }
                        let (a, _) = ui.allocate_exact_size(vec2(140., 24.), Sense::hover());
                        text(
                            ui.painter(),
                            a.left_center() + vec2(14., 0.),
                            if i == 0 {
                                tr!("QUẢN LÝ", "MANAGE")
                            } else {
                                tr!("LOẠI TỆP", "FILE TYPES")
                            },
                            bold(11.),
                            c.sub,
                        );
                    }
                    let (a, resp) = ui.allocate_exact_size(
                        vec2(rail - 25., ((h - 322.) / 13.).clamp(27., 37.)),
                        Sense::click(),
                    );
                    let sel = i == self.filter;
                    let color = if sel {
                        c.gold
                    } else if resp.hovered() {
                        c.fg
                    } else {
                        c.sub
                    };
                    if sel || resp.hovered() {
                        ui.painter()
                            .rect_filled(a, 8., if sel { c.tint } else { c.raised });
                    }
                    mark(
                        ui.painter(),
                        a.left_center() + vec2(22., 0.),
                        icon,
                        17.,
                        color,
                    );
                    text(
                        ui.painter(),
                        a.left_center() + vec2(43., 0.),
                        title,
                        if sel { bold(14.) } else { font(14.) },
                        color,
                    );
                    if counts[i] > 0 || i == 0 {
                        ui.painter().text(
                            a.right_center() - vec2(13., 0.),
                            Align2::RIGHT_CENTER,
                            counts[i],
                            font(12.),
                            color,
                        );
                    }
                    focus_ring(&resp, c);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.filter = i;
                    }
                }
            });
        p.hline(
            18.0..=rail - 18.,
            h - 96. - extra,
            Stroke::new(1_f32, c.line),
        );
        if update
            && chip(
                ui,
                rect(16., h - 128., rail - 32., 35.),
                "refresh-cw",
                tr!("Cập nhật SuDM", "Update SuDM"),
                false,
                c,
            )
            .clicked()
        {
            self.show(Dialog::Update)
        }
        for (idx, icon, name) in [
            (
                0,
                "puzzle",
                tr!("Tiện ích trình duyệt", "Browser extension"),
            ),
            (1, "settings", tr!("Cài đặt", "Settings")),
        ] {
            let a = rect(12., h - 86. + idx as f32 * 38., rail - 24., 36.);
            let resp = ui
                .interact(a, ui.id().with(icon), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                p.rect_filled(a, 7., c.raised);
            }
            mark(&p, a.left_center() + vec2(20., 0.), icon, 17., c.gold);
            text(&p, a.left_center() + vec2(42., 0.), name, font(13.5), c.fg);
            focus_ring(&resp, c);
            let resp = if idx == 0 {
                let (color, tip) = if !self.online {
                    (
                        c.red,
                        tr!(
                            "Không mở được cổng nhận liên kết",
                            "Cannot open the browser connection port"
                        ),
                    )
                } else if let Some(version) = &extension {
                    if version == crate::update::VERSION {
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
                                "Tiện ích khác phiên bản. Hãy tải lại tiện ích.",
                                "Version mismatch. Reload the extension."
                            ),
                        )
                    }
                } else {
                    (
                        c.sub,
                        tr!(
                            "Sẵn sàng ghép nối với trình duyệt",
                            "Ready to pair with your browser"
                        ),
                    )
                };
                p.circle_filled(a.right_center() - vec2(12., 0.), 3.5, color);
                resp.on_hover_text(tip)
            } else {
                resp
            };
            if resp.clicked() {
                if idx == 0 {
                    self.show(Dialog::Connect)
                } else {
                    self.page = if update { 4 } else { 0 };
                    self.draft = Some(s.clone())
                }
            }
        }
        text(&p, pos2(x, 40.), menu()[self.filter].1, bold(25.), c.fg);
        let sw = (w * 0.245).clamp(200., 320.);
        let search = rect(end - sw - 47., 22., sw, 36.);
        let switch = rect(search.left() - 83., 22., 72., 36.);
        p.rect_filled(switch, 8., c.raised);
        for (english, label, offset) in [(false, "VI", 3.), (true, "EN", 36.)] {
            let area = rect(switch.left() + offset, 25., 33., 30.);
            let selected = s.english == english;
            let response = ui
                .interact(area, ui.id().with(("language", english)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if english { "English" } else { "Tiếng Việt" });
            if selected || response.hovered() {
                p.rect_filled(area, 6., if selected { GOLD } else { c.tint });
            }
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                label,
                bold(13.),
                if selected { C::from_gray(24) } else { c.fg },
            );
            focus_ring(&response, c);
            if response.clicked() && !selected {
                let mut cfg = s.clone();
                cfg.english = english;
                let result = self.manager.lock().unwrap().configure(cfg);
                if self.result(result) {
                    ui.ctx().request_discard("Language switched");
                }
            }
        }
        p.rect_filled(search, 8., c.card);
        mark(
            &p,
            search.left_center() + vec2(17., 0.),
            "search",
            16.,
            c.sub,
        );
        ui.place(
            rect(
                search.left() + 31.,
                search.top() + 7.,
                search.width() - 68.,
                26.,
            ),
            TextEdit::singleline(&mut self.query)
                .id(Id::new("query"))
                .frame(Frame::NONE)
                .hint_text(tr!("Tìm kiếm tệp", "Search files"))
                .margin(Margin::symmetric(2, 4)),
        );
        if self.query.is_empty() {
            let shortcut = rect(search.right() - 53., search.top() + 7., 44., 22.);
            p.rect_filled(shortcut, 5., c.raised);
            p.text(
                shortcut.center(),
                Align2::CENTER_CENTER,
                "Ctrl F",
                font(11.),
                c.sub,
            );
        } else if tool(
            ui,
            rect(search.right() - 32., 25., 28., 30.),
            "x",
            tr!("Xóa tìm kiếm", "Clear search"),
            c,
        ) {
            self.query.clear();
        }
        if tool(
            ui,
            rect(end - 36., 22., 36., 36.),
            if s.light { "moon" } else { "sun" },
            tr!("Đổi giao diện", "Switch theme"),
            c,
        ) {
            let mut cfg = s.clone();
            cfg.light = !s.light;
            let result = self.manager.lock().unwrap().configure(cfg);
            self.result(result);
        }
        let query = self.query.trim().to_lowercase();
        let filter = self.filter;
        let matches_filter = |j: &Job| {
            (filter == 0 || status(j) == filter || kind(j) == filter)
                && (query.is_empty()
                    || j.name.to_lowercase().contains(&query)
                    || j.url.to_lowercase().contains(&query))
        };
        if !self.selected.is_empty() && !matches!(self.modal, Some(Dialog::RemoveSelected)) {
            let m = self.manager.lock().unwrap();
            let mut retained = 0;
            for job in &m.jobs {
                if self.selected.contains(&job.id) {
                    if matches_filter(job) {
                        retained += 1;
                    } else {
                        self.selected.remove(&job.id);
                    }
                }
            }
            if retained != self.selected.len() {
                let ids: std::collections::HashSet<_> = m.jobs.iter().map(|j| &j.id).collect();
                self.selected.retain(|id| ids.contains(id));
            }
        }
        if !self.selected.is_empty() {
            self.selection_controls(ui, x, end, c);
        } else {
            for (offset, width, icon, title, action, enabled) in [
                (
                    0.,
                    143.,
                    "play",
                    tr!("Tiếp tục tất cả", "Resume all"),
                    "resume",
                    can_resume,
                ),
                (
                    151.,
                    156.,
                    "pause",
                    tr!("Tạm dừng tất cả", "Pause all"),
                    "pause",
                    counts[1] + counts[2] > 0,
                ),
            ] {
                let area = rect(x + offset, 80., width, 34.);
                let mut button = child(ui, area, action);
                if !enabled {
                    button.disable();
                }
                if chip(&button, area, icon, title, false, c).clicked() {
                    self.act(action, "")
                }
            }
            if tool(
                ui,
                rect(end - 77., 80., 34., 34.),
                "folder-open",
                tr!("Mở thư mục tải", "Open downloads folder"),
                c,
            ) {
                self.result(notice::folder(&s.folder));
            }
            if tool(
                ui,
                rect(end - 36., 80., 34., 34.),
                "brush-cleaning",
                tr!("Xóa lịch sử hoàn tất", "Clear completed downloads"),
                c,
            ) {
                self.show(Dialog::Remove(String::new(), false))
            }
            self.timing_controls(ui, x, end, s, c);
        }
        let table = rect(x, 130., end - x, h - 252.);
        box_bg(ui, table, c);
        let cols = TableColumns::new(table);
        for (left, title) in [
            (cols.name, tr!("Tên tệp", "File name")),
            (cols.status, tr!("Trạng thái", "Status")),
            (
                cols.size,
                if cols.speed.is_some() {
                    tr!("Dung lượng", "Size")
                } else {
                    tr!("Cỡ / Tốc độ", "Size / Speed")
                },
            ),
            (cols.elapsed, tr!("Thời gian tải", "Elapsed")),
        ] {
            text(&p, pos2(left, 151.), title, bold(12.), c.sub)
        }
        if let Some(left) = cols.completed {
            text(
                &p,
                pos2(left, 151.),
                tr!("Hoàn tất lúc", "Finished at"),
                bold(12.),
                c.sub,
            );
        }
        if let Some(left) = cols.speed {
            text(
                &p,
                pos2(left, 151.),
                tr!("Tốc độ", "Speed"),
                bold(12.),
                c.sub,
            );
        }
        if tool(
            ui,
            rect(cols.name + 50., 136., 28., 30.),
            ["arrow-down-up", "arrow-up", "arrow-down"][self.sort as usize],
            [
                tr!("Sắp xếp từ A đến Z", "Sort A to Z"),
                tr!("Sắp xếp từ Z đến A", "Sort Z to A"),
                tr!("Theo thứ tự thêm", "Order added"),
            ][self.sort as usize],
            c,
        ) {
            self.sort = (self.sort + 1) % 3;
        }
        p.hline(x..=end, 172., Stroke::new(1_f32, c.line));
        let list = rect(x + 1., 173., end - x - 2., table.bottom() - 174.);
        let manager = self.manager.clone();
        let m = manager.lock().unwrap();
        // Keep indices stable only until egui tells us which rows it needs.
        let mut visible: Vec<_> = m
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| matches_filter(j))
            .map(|(i, _)| i)
            .collect();
        if !visible.is_empty() {
            let all = self.selected.len() == visible.len();
            if chip(
                ui,
                rect(end - 107., 136., 98., 30.),
                "",
                if all {
                    tr!("Bỏ chọn hết", "Clear all")
                } else {
                    tr!("Chọn tất cả", "Select all")
                },
                false,
                c,
            )
            .on_hover_text(tr!(
                "Áp dụng cho toàn bộ kết quả đang lọc",
                "Select all matching downloads"
            ))
            .clicked()
            {
                if all {
                    self.selected.clear()
                } else {
                    self.selected
                        .extend(visible.iter().map(|&i| m.jobs[i].id.clone()));
                }
            }
        }
        if self.sort > 0 {
            visible.sort_by_cached_key(|&i| m.jobs[i].name.to_lowercase());
            if self.sort == 2 {
                visible.reverse();
            }
        }
        if visible.is_empty() {
            drop(m);
            let mid = list.center();
            let filtered = self.filter != 0 || !query.is_empty();
            p.circle_filled(mid - vec2(0., 58.), 42., c.tint);
            mark(
                &p,
                mid - vec2(0., 58.),
                if filtered { "search" } else { "download" },
                39.,
                c.gold,
            );
            p.text(
                mid + vec2(0., 14.),
                Align2::CENTER_CENTER,
                if !filtered {
                    tr!("Chưa có lượt tải nào", "No downloads yet")
                } else {
                    tr!("Không tìm thấy tệp", "No files found")
                },
                bold(20.),
                c.fg,
            );
            p.text(
                mid + vec2(0., 44.),
                Align2::CENTER_CENTER,
                if filtered {
                    tr!(
                        "Thử từ khóa khác hoặc xem tất cả lượt tải.",
                        "Try another search or view all downloads."
                    )
                } else {
                    tr!(
                        "Dán liên kết hoặc chọn tệp từ tiện ích trình duyệt.",
                        "Paste a link or select files in the browser extension."
                    )
                },
                font(14.),
                c.sub,
            );
            if chip(
                ui,
                Rect::from_center_size(mid + vec2(0., 90.), vec2(164., 37.)),
                if filtered { "layers" } else { "plus" },
                if filtered {
                    tr!("Tất cả lượt tải", "All downloads")
                } else {
                    tr!("Thêm liên kết", "Add link")
                },
                false,
                c,
            )
            .clicked()
            {
                if filtered {
                    self.query.clear();
                    self.filter = 0;
                } else {
                    self.add_dialog()
                }
            }
        } else {
            let mut rows = child(ui, list, "rows");
            let waiting = s.wait_until();
            rows.spacing_mut().item_spacing.y = 0.;
            ScrollArea::vertical()
                .id_salt(("list", self.filter))
                .show_rows(&mut rows, 68., visible.len(), |ui, range| {
                    let page: Vec<_> = visible[range].iter().map(|&i| m.jobs[i].clone()).collect();
                    drop(m);
                    for job in &page {
                        let (a, _) =
                            ui.allocate_exact_size(vec2(list.width() - 6., 68.), Sense::hover());
                        self.row(ui, a, c, cols, job, waiting);
                    }
                });
        }
        box_bg(ui, rect(x, h - 105., end - x, 81.), c);
        for (xx, ic, label, val) in [
            (
                x + 20.,
                "gauge",
                tr!("Tốc độ tải xuống", "Download speed"),
                format!("{}/s", bytes(speed)),
            ),
            (
                end - 238.,
                "download",
                tr!("Đang tải", "Downloading"),
                format!("{} / {}", counts[1], s.parallel),
            ),
            (
                end - 108.,
                "circle-check",
                tr!("Hoàn tất", "Completed"),
                counts[4].to_string(),
            ),
        ] {
            mark(&p, pos2(xx + 7., h - 80.), ic, 15., c.gold);
            text(&p, pos2(xx + 23., h - 80.), label, font(12.), c.sub);
            text(&p, pos2(xx, h - 52.), val, bold(19.), c.fg);
        }
        let limit = if s.limit_kib == 0 {
            tr!("Giới hạn", "Limit").into()
        } else {
            format!("{}/s", bytes(u64::from(s.limit_kib) * 1024))
        };
        let chart = x + 180.;
        let chart_width = end - chart - 284.;
        if chip(
            ui,
            rect(chart, h - 98., chart_width.min(144.), 27.),
            "gauge",
            &limit,
            false,
            c,
        )
        .on_hover_text(tr!("Giới hạn tốc độ chung", "Global speed limit"))
        .clicked()
        {
            self.cap = s.limit_kib;
            self.show(Dialog::Bandwidth);
        }
        let peak_rate = *self.trace.iter().max().unwrap();
        let peak = peak_rate as f32;
        if chart_width >= 304. && peak_rate > 0 {
            p.text(
                pos2(chart + chart_width, h - 85.),
                Align2::RIGHT_CENTER,
                tr_format!("Đỉnh 60 giây · {}/s", "60s peak · {}/s", bytes(peak_rate)),
                font(12.),
                c.sub,
            );
        }
        for xx in [end - 260., end - 130.] {
            p.vline(xx, h - 87. ..=h - 42., Stroke::new(1_f32, c.line));
        }
        if peak == 0. {
            p.hline(chart..=end - 284., h - 47., Stroke::new(1_f32, c.line));
            return;
        }
        let points: Vec<_> = self
            .trace
            .iter()
            .enumerate()
            .map(|(i, v)| {
                pos2(
                    chart + chart_width * i as f32 / 59.,
                    h - 35. - 29. * (*v as f32 / peak),
                )
            })
            .collect();
        let chart_rect = rect(chart, h - 66., chart_width, 34.);
        if let Some(pos) = ui
            .interact(chart_rect, ui.id().with("rate_history"), Sense::hover())
            .hover_pos()
        {
            let i = (((pos.x - chart) / chart_width).clamp(0., 1.) * 59.).round() as usize;
            p.vline(points[i].x, chart_rect.y_range(), Stroke::new(1_f32, c.sub));
            p.circle_filled(points[i], 3.5, c.gold);
            let when = if i == 59 {
                tr!("Mẫu gần nhất", "Latest sample").into()
            } else {
                tr_format!("{} giây trước", "{} seconds ago", 59 - i)
            };
            ui.painter()
                .rect_filled(rect(chart, h - 99., chart_width, 30.), 6., c.raised);
            clipped(
                &p,
                rect(chart + 8., h - 99., chart_width - 12., 30.),
                &format!("{when} · {}/s", bytes(self.trace[i])),
                font(12.),
                c.gold,
            );
        }
        p.add(Shape::line(points, Stroke::new(1.6_f32, c.gold)));
    }
    fn row(
        &mut self,
        ui: &mut Ui,
        a: Rect,
        c: Palette,
        cols: TableColumns,
        j: &Job,
        waiting: Option<u16>,
    ) {
        let p = ui.painter();
        let y = a.center().y;
        let resp = ui
            .interact(
                rect(a.left() + 36., a.top(), a.width() - 146., a.height()),
                ui.id().with(&j.id),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = self.selected.contains(&j.id);
        if selected || resp.hovered() {
            p.rect_filled(a, 4., if selected { c.tint } else { c.raised });
        }
        focus_ring(&resp, c);
        self.select_row(ui, a, j, selected, c);
        if resp.clicked() {
            self.show(Dialog::Detail(j.id.clone()))
        }
        p.hline(a.x_range(), a.bottom(), Stroke::new(1_f32, c.line));
        let file_kind = kind(j);
        let accent = match file_kind {
            6 => C::from_rgb(178, 142, 238),
            7 => C::from_rgb(222, 133, 175),
            8 => C::from_rgb(82, 173, 195),
            9 => C::from_rgb(116, 157, 231),
            _ => c.gold,
        };
        let icon_size = if cols.speed.is_some() { 36. } else { 28. };
        p.rect_filled(
            rect(cols.name, y - icon_size / 2., icon_size, icon_size),
            9.,
            accent.gamma_multiply(0.14),
        );
        mark(
            p,
            pos2(cols.name + icon_size / 2., y),
            menu()[file_kind].0,
            19.,
            accent,
        );
        let left = cols.name + icon_size + if cols.speed.is_some() { 9. } else { 6. };
        let width = cols.status - left - 12.;
        let name = rect(left, y - 22., width, 24.);
        let name_font = bold(if width < 130. { 13. } else { 14. });
        if filename_label(p, name, &j.name, name_font, c.fg)
            && resp.hovered()
            && ui.rect_contains_pointer(name)
        {
            resp.on_hover_text(&j.name);
        }
        let expired = j.status == Error
            && !j.media
            && j.local_file.is_none()
            && j.convert != crate::convert::Target::Merge
            && ["HTTP 401", "HTTP 403", "HTTP 410"]
                .iter()
                .any(|code| j.error.contains(code));
        let sub = if j.status == Queued && waiting.is_none() && j.waiting_network {
            tr!("Tự tiếp tục khi có mạng", "Resumes when online").to_owned()
        } else if j.status == Queued
            && waiting.is_none()
            && let Some(time) = j.retry_at
        {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            let secs = time
                .saturating_duration_since(std::time::Instant::now())
                .as_secs_f64()
                .ceil() as u64;
            tr_format!(
                "Thử lại sau {secs} giây · Lần {}/6",
                "Retry in {secs}s · Attempt {}/6",
                j.retries
            )
        } else if expired {
            tr!("Liên kết có thể đã hết hạn", "Link may have expired").to_owned()
        } else if !j.error.is_empty() {
            j.error.clone()
        } else if j.convert != crate::convert::Target::Keep {
            conversion_label(j)
        } else if let Some(time) = remaining_time(j) {
            tr_format!("Còn khoảng {time}", "About {time} left")
        } else if let Some(start) = waiting
            && j.status == Queued
        {
            tr_format!(
                "Tải lúc {}",
                "Start at {}",
                crate::manager::Daily::time(start)
            )
        } else if !j.category.is_empty() {
            category::display_name(&j.category).to_owned()
        } else {
            crate::manager::parse_url(&j.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default()
        };
        let sub = if j.status != Done
            && j.priority != crate::manager::Priority::Normal
            && j.retry_at.is_none()
            && j.error.is_empty()
        {
            tr_format!(
                "Ưu tiên {} · {sub}",
                "{} priority · {sub}",
                if j.priority == crate::manager::Priority::High {
                    tr!("cao", "High")
                } else {
                    tr!("thấp", "Low")
                }
            )
        } else {
            sub
        };
        clipped(
            p,
            rect(left, y + 1., width, 20.),
            &sub,
            font(12.),
            if j.status == Error { c.red } else { c.sub },
        );
        if j.status == Done {
            mark(p, pos2(cols.status + 8., y), "circle-check", 16., c.success);
            text(
                p,
                pos2(cols.status + 22., y),
                tr!("Hoàn tất", "Completed"),
                bold(12.5),
                c.success,
            );
        } else {
            let color = match j.status {
                Error => c.red,
                Running => c.gold,
                _ => c.sub,
            };
            let prog = cols.size - cols.status - 12.;
            let label = match j.status {
                Pausing => tr!("Đang dừng", "Pausing"),
                Queued if waiting.is_some() => tr!("Chờ lịch tải", "Scheduled"),
                Queued if j.waiting_network => tr!("Chờ mạng", "Offline"),
                Queued if j.retry_at.is_some() => tr!("Chờ thử lại", "Retrying"),
                Running if j.replacement.is_some() || j.relocate.is_some() => {
                    tr!("Đang kiểm tra", "Checking")
                }
                Running if j.converting.is_some() => tr!("Đang đổi định dạng", "Converting"),
                Running if j.total > 0 && j.bytes >= j.total => tr!("Hoàn thiện", "Finishing"),
                _ => menu()[status(j)].1,
            };
            let reserved = if measurable(j) && (j.converting.is_none() || prog >= 150.) {
                34.
            } else {
                0.
            };
            clipped(
                p,
                rect(cols.status, y - 20., prog - reserved, 22.),
                label,
                font(12.),
                color,
            );
            if reserved > 0. {
                p.text(
                    pos2(cols.status + prog, y - 9.),
                    Align2::RIGHT_CENTER,
                    format!("{:.0}%", pct(j) * 100.),
                    font(12.),
                    c.sub,
                );
            }
            if !expired || cols.completed.is_some() {
                job_bar(
                    ui,
                    rect(cols.status, y + 7., prog, 5.),
                    j,
                    Palette { gold: color, ..c },
                );
            }
        }
        text(
            p,
            pos2(
                cols.size,
                if cols.speed.is_none() && j.speed > 0 {
                    y - 10.
                } else {
                    y
                },
            ),
            if j.total > 0 {
                bytes(j.total)
            } else {
                "—".into()
            },
            font(13.),
            c.fg,
        );
        if cols.speed.is_some() || j.speed > 0 {
            let pos = cols.speed.map_or(pos2(cols.size, y + 10.), |x| pos2(x, y));
            let speed = if j.speed > 0 {
                format!("{}/s", bytes(j.speed))
            } else {
                "—".into()
            };
            text(p, pos, speed, font(12.5), c.sub);
        }
        text(p, pos2(cols.elapsed, y), elapsed_label(j), font(13.), c.fg);
        if let Some(x) = cols.completed {
            if let Some(at) = &j.completed_at {
                text(p, pos2(x, y - 10.), &at.time, font(13.), c.fg);
                text(p, pos2(x, y + 10.), &at.date, font(12.), c.sub);
            } else if !expired {
                text(p, pos2(x, y), "—", font(13.), c.sub);
            }
        }
        let busy = matches!(j.status, Running | Queued | Pausing);
        let (ic, tip) = if busy {
            ("pause", tr!("Tạm dừng", "Pause"))
        } else if j.status == Done {
            ("external-link", tr!("Mở tệp", "Open file"))
        } else {
            ("play", tr!("Tiếp tục", "Resume"))
        };
        let mut actions = child(ui, a, &j.id);
        let ui = &mut actions;
        if expired {
            let button = match cols.completed {
                Some(x) => rect(x, y - 16., a.right() - x - 100., 32.),
                None => rect(cols.status, y + 1., cols.size - cols.status - 12., 27.),
            };
            if chip(
                ui,
                button,
                "",
                tr!("Thay liên kết", "Replace link"),
                false,
                c,
            )
            .clicked()
            {
                self.replacement = Some((j.id.clone(), String::new()));
                self.focus_replacement = true;
                self.show(Dialog::Detail(j.id.clone()));
            }
        }
        if tool(ui, rect(a.right() - 100., y - 16., 30., 32.), ic, tip, c) {
            if j.status == Done {
                self.result(notice::open(j, true));
            } else {
                self.act(if busy { "pause" } else { "resume" }, &j.id)
            }
        }
        if tool(
            ui,
            rect(a.right() - 68., y - 16., 30., 32.),
            "folder-open",
            tr!("Mở thư mục", "Open folder"),
            c,
        ) {
            self.result(notice::open(j, false));
        }
        if busy {
            if tool(
                ui,
                rect(a.right() - 36., y - 16., 30., 32.),
                "info",
                tr!("Chi tiết luồng", "Connection details"),
                c,
            ) {
                self.show(Dialog::Detail(j.id.clone()))
            }
        } else if tool(
            ui,
            rect(a.right() - 36., y - 16., 30., 32.),
            "trash",
            tr!("Gỡ khỏi danh sách", "Remove from list"),
            c,
        ) {
            self.show(Dialog::Remove(j.id.clone(), false))
        }
    }
}
