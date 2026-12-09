mod devices;
mod history_page;
pub mod fmt;
mod icons;
mod logos;
mod manage;
mod overlay;
mod overlay_sheet;
mod overview;
mod processes;
mod settings_page;
mod stable;
pub mod theme;
mod tray;
mod widgets;

use crate::engine::{Command, Engine, Snapshot};
use crate::settings::{Settings, ThemeChoice};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use theme::Palette;

pub const APP_ICON: &[u8] = include_bytes!("../../assets/app-icon.png");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Overview,
    Processes,
    Cpu,
    Gpu(usize),
    Memory,
    Disk(usize),
    Net(usize),
    History,
    Services,
    Autostart,
    Security,
    Settings,
}

pub struct App {
    engine: Engine,
    settings: Settings,
    page: Page,
    snap: Option<Arc<Snapshot>>,
    /// Whether the logon task exists; looked up when the settings page first opens.
    autostart: Option<bool>,
    procs: processes::State,
    overview: overview::State,
    devices: devices::State,
    manage: manage::State,
    history: history_page::State,
    icons: HashMap<String, Option<egui::TextureHandle>>,
    icon_budget: usize,
    minimized: bool,
    /// Window hidden in the tray.
    hidden: bool,
    quitting: bool,
    tray: Option<tray::Tray>,
    applied: Option<Palette>,
    overlay_sheet: bool,
    smooth: stable::Smoother,
    overlay: overlay::Overlay,
    /// TMP_FRAMES=1 writes frames per 5 s to %TEMP%\tmp-frames.txt, to check that idle means idle.
    frame_log: Option<(u32, std::time::Instant)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, engine: Engine, settings: Settings) -> App {
        theme::install_fonts(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        engine.set_context(cc.egui_ctx.clone());
        // Started by the logon task with --minimized: go straight to the taskbar.
        if std::env::args().any(|a| a == "--minimized") {
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        // Debug builds can open on a given page for screenshots: TMP_PAGE=processes|cpu|gpu|memory|disk|net|settings
        let page = match std::env::var("TMP_PAGE").ok().filter(|_| cfg!(debug_assertions)).as_deref() {
            Some("processes") => Page::Processes,
            Some("cpu") => Page::Cpu,
            Some("gpu") => Page::Gpu(0),
            Some("memory") => Page::Memory,
            Some("disk") => Page::Disk(0),
            Some("net") => Page::Net(0),
            Some("settings") | Some("overlay") => Page::Settings,
            Some("services") => Page::Services,
            Some("history") => Page::History,
            Some("autostart") => Page::Autostart,
            Some("security") => Page::Security,
            _ => Page::Overview,
        };
        let settings_overlay = settings.overlay;
        App {
            engine,
            settings,
            page,
            snap: None,
            autostart: None,
            procs: processes::State::default(),
            overview: overview::State::default(),
            devices: devices::State::default(),
            manage: manage::State::default(),
            history: history_page::State::default(),
            icons: HashMap::new(),
            icon_budget: 0,
            minimized: false,
            hidden: false,
            quitting: false,
            tray: tray::Tray::new(&cc.egui_ctx, settings_overlay),
            applied: None,
            overlay_sheet: cfg!(debug_assertions) && std::env::var("TMP_PAGE").as_deref() == Ok("overlay"),
            smooth: stable::Smoother::default(),
            overlay: overlay::Overlay::new(),
            frame_log: std::env::var_os("TMP_FRAMES").map(|_| (0, std::time::Instant::now())),
        }
    }

    fn palette(&self, ctx: &egui::Context) -> Palette {
        let dark = match self.settings.theme {
            ThemeChoice::Dark => true,
            ThemeChoice::Light => false,
            ThemeChoice::System => ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark),
        };
        let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        Palette::build(dark, theme::Scheme::parse(&self.settings.scheme), rgb(self.settings.custom_base), rgb(self.settings.custom_accent))
    }

    /// Shell icon for an executable as a texture, loaded lazily a few per frame.
    pub fn icon(&mut self, ctx: &egui::Context, path: Option<&str>) -> Option<egui::TextureHandle> {
        let path = path?;
        let key = path.to_lowercase();
        if let Some(t) = self.icons.get(&key) {
            return t.clone();
        }
        if self.icon_budget == 0 {
            ctx.request_repaint_after(Duration::from_millis(16));
            return None;
        }
        self.icon_budget -= 1;
        let tex = crate::sys::process::icon_rgba(path).map(|(w, h, rgba)| {
            ctx.load_texture(format!("icon:{key}"), egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), egui::TextureOptions::LINEAR)
        });
        self.icons.insert(key, tex.clone());
        tex
    }

    fn set_interval(&self) {
        // Hidden or minimized, sample slower unless the overlay needs live values.
        let background = (self.minimized || self.hidden) && !self.settings.overlay;
        let ms = if background { self.settings.interval_ms.max(3000) } else { self.settings.interval_ms };
        self.engine.send(Command::Interval(Duration::from_millis(ms)));
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Sample slower while minimized; the history keeps going but costs less.
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized != self.minimized {
            self.minimized = minimized;
            self.set_interval();
        }
        let actions = self.tray.as_ref().map(|t| t.take()).unwrap_or_default();
        for a in actions {
            match a {
                tray::Action::Open => {
                    self.hidden = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.set_interval();
                }
                tray::Action::ToggleOverlay => {
                    self.settings.overlay = !self.settings.overlay;
                    self.settings.save();
                    if let Some(t) = &self.tray {
                        t.set_overlay_checked(self.settings.overlay);
                    }
                    self.set_interval();
                }
                tray::Action::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // logic also runs while the window is hidden, so the overlay keeps updating from the tray.
        let snap = self.engine.latest();
        let s = &self.settings;
        let config = overlay::Config { on: s.overlay, corner: s.overlay_corner, items: s.overlay_items, size: s.overlay_size, opacity: s.overlay_opacity };
        self.overlay.update(snap.as_deref(), config);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.palette(&ctx);
        // Setting the style is itself a change egui repaints for, so only do it when the theme flips.
        if self.applied != Some(p) {
            theme::apply(&ctx, &p);
            self.applied = Some(p);
        }
        if let Some(log) = &mut self.frame_log {
            log.0 += 1;
            if log.1.elapsed().as_secs() >= 5 {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("tmp-frames.txt")) {
                    let causes = ctx.repaint_causes().iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" | ");
                    let _ = writeln!(f, "{} frames in 5 s; last causes: {causes}", log.0);
                }
                *log = (0, std::time::Instant::now());
            }
        }
        self.snap = self.engine.latest().or(self.snap.take());
        if let Some(s) = &self.snap {
            self.smooth.update(s);
        }
        self.icon_budget = 6;

        // The first snapshot lands about half a second after start; until then only the background shows.
        // Closing hides the window into the tray, unless the user picked Quit.
        if ctx.input(|i| i.viewport().close_requested()) && self.settings.close_to_tray && self.tray.is_some() && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
            self.set_interval();
        }

        let Some(snap) = self.snap.clone() else {
            ui.painter().rect_filled(ctx.content_rect(), 0, p.page);
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        };

        egui::Panel::left("sidebar")
            .exact_size(248.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin { left: 12, right: 12, top: 16, bottom: 12 }))
            .show(ui, |ui| self.sidebar(ui, &p, &snap));

        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(p.page)).show(ui, |ui| match self.page {
            Page::Processes => processes::show(self, ui, &p, &snap),
            Page::Services => {
                egui::Frame::new().inner_margin(egui::Margin { left: 32, right: 32, top: 28, bottom: 0 }).show(ui, |ui| manage::services_page(self, ui, &p));
            }
            page => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(egui::Margin { left: 32, right: 32, top: 28, bottom: 32 }).show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(1440.0));
                        match page {
                            Page::Overview => overview::show(self, ui, &p, &snap),
                            Page::Cpu => devices::cpu(self, ui, &p, &snap),
                            Page::Gpu(i) => devices::gpu(self, ui, &p, &snap, i),
                            Page::Memory => devices::memory(self, ui, &p, &snap),
                            Page::Disk(i) => devices::disk(self, ui, &p, &snap, i),
                            Page::Net(i) => devices::net(self, ui, &p, &snap, i),
                            Page::Settings => settings_page::show(self, ui, &p, &snap),
                            Page::Autostart => manage::autostart_page(self, ui, &p),
                            Page::History => history_page::show(self, ui, &p),
                            Page::Security => manage::security_page(self, ui, &p, &snap),
                            Page::Processes | Page::Services => {}
                        }
                    });
                });
            }
        });

        if overlay_sheet::show(self, &ctx, &p, &snap) {
            self.settings.save();
        }
    }
}

impl App {
    fn sidebar(&mut self, ui: &mut Ui, p: &Palette, snap: &Snapshot) {
        ui.spacing_mut().item_spacing.y = 2.0;
        // Wordmark
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        let mark = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(24.0, 24.0));
        egui::Image::from_bytes("bytes://app-icon.png", APP_ICON).fit_to_exact_size(mark.size()).paint_at(ui, mark);
        let word = ui.painter().text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, "Task Manager+", theme::strong(15.5), p.text);
        if theme::Scheme::parse(&self.settings.scheme) == theme::Scheme::Christmas {
            widgets::glyph(ui, pos2(word.right() + 14.0, rect.center().y), icons::SNOWFLAKE, 14.0, p.accent);
        }
        ui.add_space(20.0);

        let procs = fmt::count(snap.processes as u64);
        self.nav(ui, p, icons::LAYOUT_GRID, None, "Overview", None, Page::Overview);
        self.nav(ui, p, icons::LIST_TREE, None, "Processes", Some((procs, p.muted)), Page::Processes);
        self.nav(ui, p, icons::HISTORY, None, "History", None, Page::History);

        nav_label(ui, p, "Hardware");
        self.nav(ui, p, icons::CPU, Some(p.cpu), "CPU", Some((fmt::pct(snap.cpu.load), p.text2)), Page::Cpu);
        for (i, g) in snap.gpus.iter().enumerate() {
            let label = if snap.gpus.len() > 1 { format!("GPU {}", i + 1) } else { "GPU".into() };
            self.nav(ui, p, icons::GPU, Some(p.gpu), &label, Some((fmt::pct(g.load), p.text2)), Page::Gpu(i));
        }
        let mem = if snap.memory.total > 0 { snap.memory.used as f32 / snap.memory.total as f32 * 100.0 } else { 0.0 };
        self.nav(ui, p, icons::MEMORY, Some(p.memory), "Memory", Some((fmt::pct(mem), p.text2)), Page::Memory);
        for (i, d) in snap.disks.iter().enumerate() {
            let letters: String = d.info.volumes.iter().map(|v| format!("{}:", v.letter)).collect::<Vec<_>>().join(" ");
            let label = if letters.is_empty() { format!("Disk {}", d.info.index) } else { format!("Disk {letters}") };
            self.nav(ui, p, icons::HARD_DRIVE, Some(p.disk), &label, Some((fmt::pct(d.active), p.text2)), Page::Disk(i));
        }
        for (i, n) in snap.nets.iter().enumerate() {
            let icon = if n.wifi { icons::WIFI } else { icons::ETHERNET };
            let label = if n.wifi { "Wi-Fi" } else { "Ethernet" };
            self.nav(ui, p, icon, Some(p.net), label, Some((fmt::bits(n.rx + n.tx), p.text2)), Page::Net(i));
        }

        nav_label(ui, p, "Manage");
        self.nav(ui, p, icons::POWER, None, "Autostart", None, Page::Autostart);
        self.nav(ui, p, icons::WRENCH, None, "Services", None, Page::Services);
        let warnings = manage::assess(snap).0.iter().filter(|f| f.level == manage::Level::Warning).count();
        let badge = (warnings > 0).then(|| (warnings.to_string(), p.negative));
        self.nav(ui, p, icons::SHIELD_CHECK, None, "Security", badge, Page::Security);

        // Settings sits at the bottom of the sidebar.
        let remaining = ui.available_height() - 40.0;
        if remaining > 0.0 {
            ui.add_space(remaining);
        }
        self.nav(ui, p, icons::SETTINGS, None, "Settings", None, Page::Settings);
    }

    #[allow(clippy::too_many_arguments)]
    fn nav(&mut self, ui: &mut Ui, p: &Palette, icon: char, tint: Option<Color32>, label: &str, trailing: Option<(String, Color32)>, page: Page) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        let active = self.page == page;
        widgets::row_surface(ui, p, rect, active, resp.hovered());
        let ink = if active { p.text } else { p.text2 };
        let icon_color = tint.unwrap_or(if active { p.text } else { p.muted });
        if active {
            // Thin accent mark at the left edge of the current page.
            ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.top() + 9.0), vec2(3.0, rect.height() - 18.0)), 2, p.accent);
        }
        widgets::glyph(ui, pos2(rect.left() + 20.0, rect.center().y), icon, 16.0, icon_color);
        ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, theme::body(14.0), ink);
        if let Some((t, c)) = trailing {
            ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, t, theme::mono(12.0), c);
        }
        if resp.clicked() {
            self.page = page;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

fn nav_label(ui: &mut Ui, p: &Palette, text: &str) {
    ui.add_space(22.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, text, theme::body(12.5), p.muted);
    ui.add_space(6.0);
}

/// Shell icon of an app, or a neutral window glyph when the executable has none.
pub(crate) fn app_icon(ui: &Ui, p: &Palette, rect: Rect, tex: Option<&egui::TextureHandle>, _name: &str) {
    match tex {
        Some(t) => {
            ui.painter().image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            ui.painter().rect_filled(rect, 5, p.raised);
            widgets::glyph(ui, rect.center(), icons::APP_WINDOW, rect.height() * 0.66, p.muted);
        }
    }
}

/// Page title with an optional vendor mark and a quiet line underneath.
pub(crate) fn page_header(ui: &mut Ui, p: &Palette, title: &str, vendor: Option<crate::sys::hw::Vendor>, sub: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).font(theme::strong(28.0)).color(p.text));
        if let Some(v) = vendor.filter(|v| logos::has_mark(*v)) {
            ui.add_space(12.0);
            let (rect, _) = ui.allocate_exact_size(vec2(logos::width(ui, v, 30.0), 30.0), Sense::hover());
            logos::paint_right(ui, rect.right(), rect.center().y, 30.0, v, p.text2);
        }
    });
    ui.add_space(4.0);
    ui.label(egui::RichText::new(sub).font(theme::body(14.0)).color(p.text2));
    ui.add_space(24.0);
}
