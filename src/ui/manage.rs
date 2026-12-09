//! Services, autostart and security pages. Their data loads on a worker thread when the page opens.

use super::theme::{self, Palette};
use super::{App, Page, icons, page_header, widgets};
use crate::engine::{AppGroup, Snapshot};
use crate::sys::services::{self, Service, StartMode};
use crate::sys::startup::{self, Entry};
use crate::sys::trust::{self, SigState};
use crate::sys::process;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use std::sync::{Arc, Mutex};

/// Result slot filled by a worker thread.
pub struct Loaded<T> {
    slot: Arc<Mutex<Option<T>>>,
    busy: bool,
}

impl<T> Default for Loaded<T> {
    fn default() -> Self {
        Loaded { slot: Arc::new(Mutex::new(None)), busy: false }
    }
}

impl<T: Send + 'static> Loaded<T> {
    fn ensure(&mut self, ctx: &egui::Context, load: fn() -> T) {
        if self.busy || self.slot.lock().unwrap().is_some() {
            return;
        }
        self.reload(ctx, load);
    }

    fn reload(&mut self, ctx: &egui::Context, load: fn() -> T) {
        self.busy = true;
        let (slot, ctx) = (self.slot.clone(), ctx.clone());
        std::thread::spawn(move || {
            let v = load();
            *slot.lock().unwrap() = Some(v);
            ctx.request_repaint();
        });
    }

    fn take_done(&mut self) -> std::sync::MutexGuard<'_, Option<T>> {
        let g = self.slot.lock().unwrap();
        if g.is_some() {
            self.busy = false;
        }
        g
    }
}

#[derive(Default)]
pub struct State {
    services: Loaded<Vec<Service>>,
    entries: Loaded<Vec<Entry>>,
    search: String,
    filter: usize,
    selected: Option<String>,
    notice: Arc<Mutex<Option<String>>>,
}

fn run_action(st: &State, ctx: &egui::Context, slot: Arc<Mutex<Option<Vec<Service>>>>, f: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let (notice, ctx) = (st.notice.clone(), ctx.clone());
    *notice.lock().unwrap() = Some("Working".into());
    std::thread::spawn(move || {
        let r = f();
        *notice.lock().unwrap() = r.err();
        *slot.lock().unwrap() = Some(services::list());
        ctx.request_repaint();
    });
}

fn search_box(ui: &mut Ui, p: &Palette, text: &mut String) {
    let r = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(egui::RichText::new("Search").color(p.muted))
            .desired_width(220.0)
            .margin(egui::Margin { left: 32, right: 10, top: 7, bottom: 7 })
            .font(theme::body(14.0)),
    );
    widgets::glyph(ui, pos2(r.rect.left() + 16.0, r.rect.center().y), icons::SEARCH, 15.0, p.muted);
}

fn dot(ui: &Ui, center: egui::Pos2, color: Color32) {
    ui.painter().circle_filled(center, 4.0, color);
}

fn loading(ui: &mut Ui, p: &Palette, text: &str) {
    ui.add_space(24.0);
    widgets::quiet(ui, p, text);
}

// ---- Services ----------------------------------------------------------------------------------

pub fn services_page(app: &mut App, ui: &mut Ui, p: &Palette) {
    let ctx = ui.ctx().clone();
    app.manage.services.ensure(&ctx, services::list);
    let list = app.manage.services.take_done().clone();
    let Some(list) = list else {
        page_header(ui, p, "Services", None, "Reading services");
        return;
    };
    let running = list.iter().filter(|s| s.running).count();
    let third = |s: &Service| s.image.as_deref().is_some_and(|i| !trust::get(i).is_microsoft() && trust::get(i).state != SigState::Pending);

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Services").font(theme::strong(28.0)).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            search_box(ui, p, &mut app.manage.search);
            ui.add_space(8.0);
            if let Some(i) = widgets::segmented(ui, p, &["All", "Running", "Not from Microsoft"], app.manage.filter.min(2)) {
                app.manage.filter = i;
            }
        });
    });
    ui.add_space(4.0);
    widgets::quiet(ui, p, format!("{running} running of {}. Select one to start, stop or change how it starts.", list.len()));
    ui.add_space(20.0);

    let needle = app.manage.search.trim().to_lowercase();
    let shown: Vec<&Service> = list
        .iter()
        .filter(|s| match app.manage.filter {
            1 => s.running,
            2 => third(s),
            _ => true,
        })
        .filter(|s| needle.is_empty() || s.display.to_lowercase().contains(&needle) || s.name.to_lowercase().contains(&needle))
        .collect();

    let selected = app.manage.selected.clone().and_then(|n| list.iter().find(|s| s.name == n).cloned());
    let w = ui.available_width();
    let list_w = if selected.is_some() { w - 356.0 } else { w };
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(list_w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(list_w);
            egui::ScrollArea::vertical().id_salt("services").auto_shrink([false, false]).show_rows(ui, 52.0, shown.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for s in &shown[range] {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                    let is_sel = app.manage.selected.as_deref() == Some(&s.name);
                    widgets::row_surface(ui, p, rect, is_sel, resp.hovered());
                    dot(ui, pos2(rect.left() + 16.0, rect.center().y), if s.running { p.positive } else { p.raised.gamma_multiply(2.0) });
                    let right = rect.right() - 16.0;
                    let mode = ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, s.start.label(), theme::body(13.0), p.text2);
                    let state_x = mode.left() - 32.0;
                    let st = ui.painter().text(pos2(state_x, rect.center().y), Align2::RIGHT_CENTER, s.state, theme::mono(12.0), if s.running { p.text } else { p.muted });
                    let text_w = st.left() - rect.left() - 56.0;
                    widgets::text_fit(ui, pos2(rect.left() + 36.0, rect.center().y - 9.0), &s.display, theme::body(14.0), p.text, text_w);
                    let sub = if s.description.is_empty() { s.name.clone() } else { s.description.clone() };
                    widgets::text_fit(ui, pos2(rect.left() + 36.0, rect.center().y + 11.0), &sub, theme::body(12.5), p.muted, text_w);
                    if resp.clicked() {
                        app.manage.selected = if is_sel { None } else { Some(s.name.clone()) };
                    }
                }
            });
        });
        if let Some(s) = &selected {
            ui.add_space(16.0);
            widgets::card(ui, p, 340.0, |ui| service_detail(app, ui, p, s));
        }
    });
}

fn service_detail(app: &mut App, ui: &mut Ui, p: &Palette, s: &Service) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(250.0);
            ui.add(egui::Label::new(egui::RichText::new(&s.display).font(theme::strong(16.0)).color(p.text)).wrap());
            widgets::meta(ui, p, &s.name);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if widgets::icon_button(ui, p, icons::X, "Close").clicked() {
                app.manage.selected = None;
            }
        });
    });
    ui.add_space(12.0);
    if !s.description.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(&s.description).font(theme::body(13.0)).color(p.text2)).wrap());
        ui.add_space(12.0);
    }
    let sig = s.image.as_deref().map(trust::get);
    for (k, v) in [
        ("State", s.state.to_string()),
        ("Process", if s.pid > 0 { s.pid.to_string() } else { "none".into() }),
        ("Account", s.account.clone()),
        ("Signed by", sig.as_ref().map_or("unknown".into(), signer_text)),
    ] {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
        ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, k, theme::body(13.0), p.text2);
        widgets::text_fit(ui, pos2(rect.left() + 96.0, rect.center().y), &v, theme::mono(12.0), p.text, rect.width() - 96.0);
    }
    if let Some(img) = &s.image {
        ui.add(egui::Label::new(egui::RichText::new(img).font(theme::mono(11.5)).color(p.muted)).wrap());
    }
    ui.add_space(16.0);

    let slot = app.manage.services.slot.clone();
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        let name = s.name.clone();
        if s.running {
            if s.can_stop && widgets::button(ui, p, Some(icons::SQUARE_X), "Stop", false).clicked() {
                run_action(&app.manage, &ctx, slot.clone(), move || services::set_running(&name, false));
            }
            let name = s.name.clone();
            if s.can_stop && widgets::button(ui, p, Some(icons::REFRESH), "Restart", false).clicked() {
                run_action(&app.manage, &ctx, slot.clone(), move || services::set_running(&name, false).and_then(|_| services::set_running(&name, true)));
            }
        } else if s.start != StartMode::Disabled && widgets::button(ui, p, Some(icons::POWER), "Start", true).clicked() {
            run_action(&app.manage, &ctx, slot.clone(), move || services::set_running(&name, true));
        }
    });
    ui.add_space(16.0);
    ui.label(egui::RichText::new("Startup type").font(theme::body(13.0)).color(p.text2));
    ui.add_space(6.0);
    const MODES: [StartMode; 4] = [StartMode::Automatic, StartMode::Delayed, StartMode::Manual, StartMode::Disabled];
    let current = MODES.iter().position(|m| *m == s.start).unwrap_or(usize::MAX);
    if let Some(i) = widgets::segmented(ui, p, &["Auto", "Delayed", "Manual", "Off"], current) {
        let name = s.name.clone();
        run_action(&app.manage, &ctx, slot, move || services::set_start_mode(&name, MODES[i]));
    }
    if let Some(n) = app.manage.notice.lock().unwrap().as_ref() {
        ui.add_space(10.0);
        ui.label(egui::RichText::new(n).font(theme::body(13.0)).color(p.warning));
    }
}

fn signer_text(s: &trust::Signature) -> String {
    match s.state {
        SigState::Valid => s.signer.clone().unwrap_or_else(|| "valid signature".into()),
        SigState::Pending => "checking".into(),
        SigState::Unsigned => "not signed".into(),
        SigState::Invalid => "invalid signature".into(),
        SigState::Missing => "file missing".into(),
    }
}

// ---- Autostart ---------------------------------------------------------------------------------

pub fn autostart_page(app: &mut App, ui: &mut Ui, p: &Palette) {
    let ctx = ui.ctx().clone();
    app.manage.entries.ensure(&ctx, startup::list);
    let list = app.manage.entries.take_done().clone();
    let Some(list) = list else {
        page_header(ui, p, "Autostart", None, "Reading startup entries");
        return;
    };
    let on = list.iter().filter(|e| e.enabled).count();
    page_header(ui, p, "Autostart", None, &format!("{on} of {} programs start with Windows. Turning one off keeps it installed.", list.len()));
    let w = ui.available_width();
    widgets::card(ui, p, w, |ui| {
        if list.is_empty() {
            widgets::quiet(ui, p, "Nothing starts with Windows");
        }
        for (i, e) in list.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
            let tex = app.icon(&ctx, e.image.as_deref());
            super::app_icon(ui, p, Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(24.0, 24.0)), tex.as_ref(), &e.name);
            let ink = if e.enabled { p.text } else { p.text2 };
            widgets::text_fit(ui, pos2(rect.left() + 44.0, rect.center().y - 9.0), &e.name, theme::body(14.0), ink, rect.width() * 0.45);
            let sub = format!("{}  {}", e.publisher.as_deref().unwrap_or("Unknown publisher"), e.source.label());
            widgets::text_fit(ui, pos2(rect.left() + 44.0, rect.center().y + 11.0), &sub, theme::body(12.5), p.muted, rect.width() * 0.6);
            let toggle_rect = Rect::from_min_size(pos2(rect.right() - 40.0, rect.center().y - 10.0), vec2(36.0, 20.0));
            let mut enabled = e.enabled;
            let t = ui.scope_builder(egui::UiBuilder::new().max_rect(toggle_rect), |ui| widgets::toggle(ui, p, &mut enabled)).inner;
            if t.changed() {
                match startup::set_enabled(e, enabled) {
                    Ok(()) => app.manage.entries.reload(&ctx, startup::list),
                    Err(err) => *app.manage.notice.lock().unwrap() = Some(format!("{}: {err}", e.name)),
                }
            }
            resp.on_hover_text(&e.command);
            if i + 1 < list.len() {
                ui.painter().line_segment([pos2(rect.left() + 44.0, rect.bottom()), pos2(rect.right(), rect.bottom())], p.line());
            }
        }
    });
    if let Some(n) = app.manage.notice.lock().unwrap().as_ref() {
        ui.add_space(12.0);
        ui.label(egui::RichText::new(n).font(theme::body(13.0)).color(p.warning));
    }
}

// ---- Security ----------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Notice,
    Warning,
}

pub struct Finding<'a> {
    pub app: &'a AppGroup,
    pub level: Level,
    pub reasons: Vec<&'static str>,
    /// Running copies of the same file.
    pub count: usize,
}

const WRITABLE: [&str; 6] = [r"\appdata\local\temp\", r"\windows\temp\", r"\downloads\", r"\users\public\", r"\$recycle.bin\", r"\programdata\"];

/// Same rules as v1: a Windows name outside Windows, a missing file, a broken signature, or no signature
/// (worse in folders anyone can write to).
pub fn assess(s: &Snapshot) -> (Vec<Finding<'_>>, usize, usize) {
    let mut out: Vec<Finding> = Vec::new();
    let (mut checked, mut total) = (0, 0);
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for a in &s.apps {
        let Some(path) = a.path.as_deref() else { continue };
        // Store apps are signed through their package, not through the file itself.
        if a.critical || path.to_lowercase().contains(r"\program files\windowsapps\") {
            continue;
        }
        // One finding per file, however many copies run.
        if let Some(&i) = seen.get(&path.to_lowercase()) {
            if i != usize::MAX {
                out[i].count += 1;
            }
            continue;
        }
        total += 1;
        let sig = trust::get(path);
        if sig.state == SigState::Pending {
            continue;
        }
        checked += 1;
        seen.insert(path.to_lowercase(), usize::MAX);
        let mut reasons = Vec::new();
        let mut level = None;
        let mut raise = |l: Level, r: &'static str| {
            reasons.push(r);
            level = level.max(Some(l));
        };
        let lower = path.to_lowercase();
        if process::is_critical(1, &a.exe, None) && !process::is_windows(1, &a.exe, Some(path)) && !sig.is_microsoft() {
            raise(Level::Warning, "Uses the name of a Windows process but runs from another folder");
        }
        match sig.state {
            SigState::Missing => raise(Level::Warning, "Its file no longer exists on disk"),
            SigState::Invalid => raise(Level::Warning, "The digital signature is broken or not trusted"),
            SigState::Unsigned if WRITABLE.iter().any(|m| lower.contains(m)) => {
                raise(Level::Warning, "Not signed and runs from a folder any program can write to")
            }
            SigState::Unsigned => raise(Level::Notice, "Not signed by its publisher"),
            _ => {}
        }
        if let Some(level) = level {
            seen.insert(path.to_lowercase(), out.len());
            out.push(Finding { app: a, level, reasons, count: 1 });
        }
    }
    out.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| a.app.name.to_lowercase().cmp(&b.app.name.to_lowercase())));
    (out, checked, total)
}

pub fn security_page(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    let (findings, checked, total) = assess(s);
    if checked < total {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
    let warnings = findings.iter().filter(|f| f.level == Level::Warning).count();
    let sub = if checked < total {
        format!("Checking signatures, {checked} of {total} programs done")
    } else {
        format!("Checked the signature of all {total} running programs")
    };
    page_header(ui, p, "Security", None, &sub);

    let w = ui.available_width();
    let cw = ((w - 32.0) / 3.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        for (label, value, color) in [
            ("Warnings", warnings.to_string(), if warnings > 0 { p.negative } else { p.text }),
            ("Notices", (findings.len() - warnings).to_string(), p.text),
            ("Signed and trusted", checked.saturating_sub(findings.len()).to_string(), p.text),
        ] {
            widgets::card(ui, p, cw, |ui| widgets::stat(ui, p, label, &value, None, Some(color)));
        }
    });
    ui.add_space(16.0);

    widgets::card(ui, p, w, |ui| {
        widgets::section_title(ui, p, "Findings");
        ui.add_space(8.0);
        if findings.is_empty() {
            widgets::quiet(ui, p, if checked < total { "Nothing so far" } else { "Every running program is signed and in its usual place" });
        }
        for (i, f) in findings.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
            widgets::row_surface(ui, p, rect.expand2(vec2(8.0, 0.0)), false, resp.hovered());
            let tex = app.icon(ui.ctx(), f.app.path.as_deref());
            super::app_icon(ui, p, Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(24.0, 24.0)), tex.as_ref(), &f.app.name);
            let (icon, color) = if f.level == Level::Warning { (icons::TRIANGLE_ALERT, p.negative) } else { (icons::CIRCLE_ALERT, p.warning) };
            widgets::glyph(ui, pos2(rect.right() - 36.0, rect.center().y), icon, 16.0, color);
            widgets::go_arrow(ui, p, pos2(rect.right() - 8.0, rect.center().y), resp.hovered());
            let title = if f.count > 1 { format!("{}  ({} running)", f.app.name, f.count) } else { f.app.name.clone() };
            widgets::text_fit(ui, pos2(rect.left() + 44.0, rect.center().y - 12.0), &title, theme::body(14.0), p.text, rect.width() - 120.0);
            widgets::text_fit(ui, pos2(rect.left() + 44.0, rect.center().y + 8.0), &f.reasons.join(". "), theme::body(12.5), p.text2, rect.width() - 120.0);
            widgets::text_fit(ui, pos2(rect.left() + 44.0, rect.center().y + 25.0), f.app.path.as_deref().unwrap_or(""), theme::mono(11.0), p.muted, rect.width() - 120.0);
            if resp.clicked() {
                app.procs.selected = Some(f.app.root);
                app.page = Page::Processes;
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if i + 1 < findings.len() {
                ui.painter().line_segment([pos2(rect.left() + 44.0, rect.bottom()), pos2(rect.right(), rect.bottom())], p.line());
            }
        }
    });
}
