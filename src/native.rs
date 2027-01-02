use crate::{
    manager::Shared,
    shell::{self, Tray},
    ui::Desktop,
};
use anyhow::{Result, anyhow};
use egui::{Context, ViewportId};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Icon, Theme, Window, WindowId, WindowLevel},
};

pub const MARK: &[u8] = include_bytes!("../assets/su.rgba");

enum View {
    Main,
    Browser,
    Mini,
}

struct WindowState {
    win: Arc<Window>,
    input: egui_winit::State,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    _display: softbuffer::Context<Arc<Window>>,
    renderer: EguiSoftwareRender,
}
fn native_error(e: impl std::fmt::Display) -> anyhow::Error {
    anyhow!(tr_format!(
        "Lỗi hiển thị Windows · {e}",
        "Windows display error · {e}"
    ))
}
impl WindowState {
    fn new(events: &ActiveEventLoop, ctx: &Context, view: View) -> Result<Self> {
        let icon = Icon::from_rgba(MARK.to_vec(), 64, 64)?;
        let attributes = Window::default_attributes()
            .with_title("Su Download Manager")
            .with_window_icon(Some(icon))
            .with_theme(Some(Theme::Dark))
            .with_visible(false);
        let attributes = match view {
            View::Mini => attributes
                .with_title(tr!("SuDM · Thu gọn", "SuDM · Compact"))
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_inner_size(LogicalSize::new(348., 92.))
                .with_resizable(false),
            View::Browser => attributes
                .with_title(tr!(
                    "SuDM · Tải xuống từ trình duyệt",
                    "SuDM · Browser download"
                ))
                .with_inner_size(LogicalSize::new(568., 490.))
                .with_resizable(false),
            View::Main => attributes
                .with_inner_size(LogicalSize::new(1160., 740.))
                .with_min_inner_size(LogicalSize::new(880., 565.)),
        };
        let win = Arc::new(events.create_window(attributes)?);
        let input = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            events,
            Some(win.scale_factor() as f32),
            win.theme(),
            None,
        );
        let display = softbuffer::Context::new(win.clone()).map_err(native_error)?;
        let surface = softbuffer::Surface::new(&display, win.clone()).map_err(native_error)?;
        Ok(Self {
            win,
            input,
            surface,
            _display: display,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(true),
        })
    }
    fn paint(&mut self, ctx: &Context, frame: impl FnMut(&mut egui::Ui)) -> Result<Duration> {
        let size = self.win.inner_size();
        let (Some(w), Some(h)) = (
            std::num::NonZeroU32::new(size.width),
            std::num::NonZeroU32::new(size.height),
        ) else {
            return Ok(Duration::from_millis(500));
        };
        let mut raw = self.input.take_egui_input(&self.win);
        egui_winit::update_viewport_info(
            raw.viewports.entry(ViewportId::ROOT).or_default(),
            ctx,
            &self.win,
            false,
        );
        let mut out = ctx.run_ui(raw, frame);
        self.input
            .handle_platform_output(&self.win, out.platform_output);
        let delay = out
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(Duration::MAX);
        let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
        self.surface.resize(w, h).map_err(native_error)?;
        let mut pixels = self.surface.buffer_mut().map_err(native_error)?;
        let mut buffer = BufferMutRef::new(
            bytemuck::cast_slice_mut(&mut pixels),
            size.width as usize,
            size.height as usize,
        );
        self.renderer.render(
            &mut buffer,
            &primitives,
            &out.textures_delta,
            out.pixels_per_point,
        );
        out.textures_delta.clear();
        pixels.present().map_err(native_error)?;
        Ok(delay.clamp(Duration::from_millis(16), Duration::from_millis(500)))
    }
}
struct BrowserDialog {
    ctx: Context,
    app: Desktop,
    window: WindowState,
    centered_at: Option<PhysicalPosition<i32>>,
}
impl BrowserDialog {
    fn new(events: &ActiveEventLoop, manager: Shared) -> Result<Self> {
        let ctx = Context::default();
        let mut app = Desktop::new(&ctx, manager, true);
        app.standalone = true;
        let window = WindowState::new(events, &ctx, View::Browser)?;
        let mut dialog = Self {
            ctx,
            app,
            window,
            centered_at: None,
        };
        dialog.paint()?;
        dialog.paint()?;
        let win = &dialog.window.win;
        win.set_visible(true);
        win.request_redraw();
        Ok(dialog)
    }
    fn paint(&mut self) -> Result<Duration> {
        if let Some(monitor) = self.window.win.current_monitor() {
            self.app.dialog_max =
                (monitor.size().height as f32 / self.window.win.scale_factor() as f32 - 100.)
                    .clamp(290., 660.);
        }
        let delay = self.window.paint(&self.ctx, |ui| self.app.frame(ui))?;
        let win = &self.window.win;
        let scale = win.scale_factor();
        let height = self.app.dialog_height.clamp(240., self.app.dialog_max) as f64;
        let resized = (win.inner_size().height as f64 - height * scale).abs() > 1.;
        let moved = self
            .centered_at
            .is_some_and(|p| win.outer_position().ok() != Some(p));
        if resized {
            let _ = win.request_inner_size(LogicalSize::new(568., height));
            win.request_redraw();
        }
        if (std::mem::take(&mut self.app.center_popup) || resized && !moved)
            && let Some(monitor) = win.current_monitor()
        {
            let origin = monitor.position();
            let screen = monitor.size();
            let size = win.outer_size();
            let center = PhysicalPosition::new(
                origin.x + screen.width.saturating_sub(size.width) as i32 / 2,
                origin.y + screen.height.saturating_sub(size.height) as i32 / 2,
            );
            win.set_outer_position(center);
            self.centered_at = Some(center);
        }
        let title = self.app.popup_title();
        if win.title() != title {
            win.set_title(title);
        }
        Ok(delay)
    }
}
struct Host {
    ctx: Context,
    app: Desktop,
    tray: Option<Tray>,
    window: Option<WindowState>,
    popup: Option<BrowserDialog>,
    mini: Option<(Context, WindowState)>,
    showing_power: bool,
    due: Instant,
    failed: Option<anyhow::Error>,
}
impl Host {
    fn show_mini(&mut self, events: &ActiveEventLoop) -> Result<()> {
        if self.mini.is_none() {
            let ctx = Context::default();
            Desktop::fonts(&ctx);
            let mut state = WindowState::new(events, &ctx, View::Mini)?;
            state.paint(&ctx, |ui| {
                self.app.mini_frame(ui);
            })?;
            self.mini = Some((ctx, state));
        }
        if let Some((_, state)) = &self.mini {
            state.win.set_visible(true);
            state.win.set_minimized(false);
            state.win.request_redraw();
            if let Some(main) = &self.window {
                main.win.set_minimized(true);
            }
        }
        Ok(())
    }

    fn check_power(&mut self) {
        let mut m = self.app.manager.lock().unwrap();
        if m.finished_action().is_none() {
            self.showing_power = false;
            return;
        }
        if !self.showing_power {
            self.showing_power = true;
            self.mini = None;
            drop(m);
            self.show();
            if let Some(main) = &self.window {
                shell::foreground(&main.win);
            }
            return;
        }
        if self
            .window
            .as_ref()
            .is_none_or(|w| w.win.is_visible() == Some(false) || w.win.is_minimized() == Some(true))
        {
            m.power = Default::default();
            return;
        }
        if let Some(action) = m.take_due(Instant::now()) {
            drop(m);
            if let Err(e) = shell::finish(action) {
                self.app.manager.lock().unwrap().warning = tr_format!(
                    "Windows không thể thực hiện «{}» · {e}",
                    "Windows could not perform “{}” · {e}",
                    action.label()
                );
            }
        }
    }

    fn render(&mut self, events: &ActiveEventLoop) {
        if let Some(state) = &mut self.window {
            match state.paint(&self.ctx, |ui| self.app.frame(ui)) {
                Ok(delay) => self.due = self.due.min(Instant::now() + delay),
                Err(e) => {
                    self.failed = Some(e);
                    events.exit()
                }
            }
        }
    }
    fn show(&self) {
        if let Some(state) = &self.window {
            state.win.set_visible(true);
            state.win.set_minimized(false);
            state.win.focus_window();
            state.win.request_redraw();
        }
    }
    fn hide(&mut self) {
        let Some(state) = &self.window else { return };
        if self.tray.is_none() {
            match Tray::install(&state.win) {
                Ok(tray) => self.tray = Some(tray),
                Err(e) => {
                    self.app.manager.lock().unwrap().warning = tr_format!(
                        "{e}. Hãy tắt tùy chọn đóng xuống khay để thoát.",
                        "{e}. Disable Close to system tray to exit."
                    );
                    self.show();
                    return;
                }
            }
        }
        self.app.on_hide_to_tray();
        state.win.set_visible(false);
    }
    fn exit(&mut self) {
        self.mini = None;
        self.popup = None;
        self.tray = None;
        self.app.close();
        self.due = Instant::now();
    }
    fn present_prompt(&mut self, events: &ActiveEventLoop) {
        if self.popup.is_none() {
            match BrowserDialog::new(events, self.app.manager.clone()) {
                Ok(dialog) => self.popup = Some(dialog),
                Err(e) => {
                    self.app.manager.lock().unwrap().warning = tr_format!(
                        "Không mở được hộp thoại tải · {e}",
                        "Could not open download dialog · {e}"
                    );
                    self.app.inline_prompts = true;
                    self.show();
                    return;
                }
            }
        }
        if let Some(dialog) = &self.popup {
            let win = &dialog.window.win;
            win.set_minimized(false);
            win.focus_window();
            if !win.has_focus() {
                win.request_user_attention(Some(winit::window::UserAttentionType::Informational));
            }
            win.request_redraw();
        }
    }
}
impl ApplicationHandler for Host {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match WindowState::new(events, &self.ctx, View::Main) {
            Ok(state) => {
                self.window = Some(state);
                self.render(events);
                if self.failed.is_none() {
                    if std::env::args_os().any(|v| v == "--tray") {
                        self.hide()
                    } else {
                        self.show()
                    }
                }
            }
            Err(e) => {
                self.failed = Some(e);
                events.exit()
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some((ctx, state)) = &mut self.mini
            && state.win.id() == id
        {
            let mut restore = false;
            match event {
                WindowEvent::CloseRequested => restore = true,
                WindowEvent::RedrawRequested => {
                    match state.paint(ctx, |ui| restore |= self.app.mini_frame(ui)) {
                        Ok(delay) => self.due = self.due.min(Instant::now() + delay),
                        Err(e) => {
                            self.app.manager.lock().unwrap().warning = e.to_string();
                            restore = true;
                        }
                    }
                }
                _ => {
                    if state.input.on_window_event(&state.win, &event).repaint {
                        state.win.request_redraw();
                    }
                }
            }
            if restore {
                self.mini = None;
                self.show();
            }
            return;
        }
        if let Some(dialog) = &mut self.popup
            && dialog.window.win.id() == id
        {
            match event {
                WindowEvent::CloseRequested => self.popup = None,
                WindowEvent::RedrawRequested => {
                    match dialog.paint() {
                        Ok(delay) => self.due = self.due.min(Instant::now() + delay),
                        Err(e) => {
                            self.app.manager.lock().unwrap().warning = e.to_string();
                            self.popup = None;
                            self.show();
                            return;
                        }
                    }
                    if !dialog.app.popup_open() {
                        self.popup = None;
                    }
                }
                _ => {
                    if dialog
                        .window
                        .input
                        .on_window_event(&dialog.window.win, &event)
                        .repaint
                    {
                        dialog.window.win.request_redraw();
                    }
                }
            }
            return;
        }
        let Some(state) = &mut self.window else {
            return;
        };
        if state.win.id() != id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                if self.showing_power {
                    self.app.manager.lock().unwrap().power = Default::default();
                }
                let tray = self.app.manager.lock().unwrap().settings.close_to_tray;
                if tray { self.hide() } else { self.exit() }
            }
            WindowEvent::RedrawRequested => self.render(events),
            _ => {
                let response = state.input.on_window_event(&state.win, &event);
                if response.repaint
                    || matches!(
                        event,
                        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
                    )
                {
                    state.win.request_redraw()
                }
            }
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if !self.app.exiting {
            if std::mem::take(&mut self.app.open_mini)
                && let Err(e) = self.show_mini(events)
            {
                self.app.manager.lock().unwrap().warning = tr_format!(
                    "Không mở được cửa sổ thu gọn · {e}",
                    "Could not open compact window · {e}"
                );
            }
            self.check_power();
            let (restart, focus) = {
                let mut m = self.app.manager.lock().unwrap();
                let blocked = self.popup.is_some() || m.update_blocked();
                let restart = m.updates.can_restart(blocked);
                if restart {
                    m.closing = true;
                }
                let collision = std::mem::take(&mut m.focus_collision) && !m.collisions.is_empty();
                (restart, std::mem::take(&mut m.updates.focus) || collision)
            };
            if restart {
                self.exit();
            } else if focus {
                self.show();
                if let Some(state) = &self.window {
                    shell::foreground(&state.win);
                }
            }
        }
        match shell::take_request() {
            Some(shell::Request::Open) => {
                self.app.manager.lock().unwrap().on_tray_open();
                self.show();
            }
            Some(shell::Request::Exit) => self.exit(),
            Some(shell::Request::RestartExplorer) => {
                self.tray = None;
                if self
                    .window
                    .as_ref()
                    .is_some_and(|w| w.win.is_visible() == Some(false))
                {
                    self.hide()
                }
            }
            None => {}
        }
        if self.app.exiting {
            if self.app.manager.lock().unwrap().active() == 0 {
                events.exit();
                return;
            }
            self.due = self.due.min(Instant::now() + Duration::from_millis(120));
        } else {
            let should_open = {
                let mut m = self.app.manager.lock().unwrap();
                let focus = std::mem::take(&mut m.foreground);
                !m.prompts.is_empty()
                    && (focus || (!self.app.inline_prompts && self.popup.is_none()))
            };
            if should_open {
                if self.app.inline_prompts {
                    self.show()
                } else {
                    self.present_prompt(events);
                }
            }
        }
        if self.due <= Instant::now() {
            if let Some(state) = &self.window
                && state.win.is_visible() != Some(false)
            {
                state.win.request_redraw()
            }
            if let Some(dialog) = &self.popup {
                dialog.window.win.request_redraw()
            }
            if let Some((_, mini)) = &self.mini {
                mini.win.request_redraw();
            }
            self.due = Instant::now() + Duration::from_millis(350);
        }
        events.set_control_flow(ControlFlow::WaitUntil(self.due));
    }
}
pub fn run(manager: Shared, online: bool) -> Result<()> {
    #[cfg(test)]
    let events = {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        EventLoop::builder().with_any_thread(true).build()?
    };
    #[cfg(not(test))]
    let events = EventLoop::new()?;
    let ctx = Context::default();
    let app = Desktop::new(&ctx, manager, online);
    let mut host = Host {
        ctx,
        app,
        tray: None,
        window: None,
        popup: None,
        mini: None,
        showing_power: false,
        due: Instant::now(),
        failed: None,
    };
    events.run_app(&mut host)?;
    if let Some(e) = host.failed {
        return Err(e);
    }
    Ok(())
}
