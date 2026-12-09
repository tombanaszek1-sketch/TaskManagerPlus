use super::theme::{self, Palette, Scheme};
use super::{App, icons, page_header, widgets};
use crate::engine::{Command, SensorState, Snapshot};
use crate::settings::ThemeChoice;
use crate::sys::{autostart, driver, ffi};
use eframe::egui::{self, Align2, Color32, Rect, Sense, StrokeKind, Ui, pos2, vec2};

const ROW: f32 = 68.0;

/// One setting: icon tile, title with a hint below, the control on the right, hairline under it.
fn row(ui: &mut Ui, p: &Palette, icon: char, title: &str, hint: &str, last: bool, control: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
    let tile = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(36.0, 36.0));
    ui.painter().rect(tile, 9, p.raised, p.line(), StrokeKind::Inside);
    widgets::glyph(ui, tile.center(), icon, 17.0, p.text2);
    let tx = tile.right() + 16.0;
    ui.painter().text(pos2(tx, rect.center().y - 10.0), Align2::LEFT_CENTER, title, theme::body(14.5), p.text);
    widgets::text_fit(ui, pos2(tx, rect.center().y + 11.0), hint, theme::body(13.0), p.text2, rect.width() * 0.55);
    let control_rect = Rect::from_min_max(pos2(rect.center().x, rect.top()), rect.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(control_rect).layout(egui::Layout::right_to_left(egui::Align::Center)), control);
    if !last {
        ui.painter().line_segment([pos2(tx, rect.bottom()), pos2(rect.right(), rect.bottom())], p.line());
    }
}

fn section(ui: &mut Ui, p: &Palette, w: f32, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.label(egui::RichText::new(title).font(theme::strong(15.0)).color(p.text));
    ui.add_space(10.0);
    egui::Frame::new().fill(p.card).stroke(p.line()).corner_radius(widgets::CARD_RADIUS).inner_margin(egui::Margin::symmetric(20, 4)).show(ui, |ui| {
        ui.set_width(w - 42.0);
        add(ui);
    });
    ui.add_space(28.0);
}

/// Small status label with a dot: green when fine, amber when something needs attention.
fn status(ui: &mut Ui, p: &Palette, ok: bool, text: &str) {
    let color = if ok { p.positive } else { p.warning };
    ui.label(egui::RichText::new(text).font(theme::body(13.5)).color(p.text));
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

fn value(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(egui::RichText::new(text).font(theme::mono(12.5)).color(p.text));
}

pub fn show(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    page_header(ui, p, "Settings", None, "Changes apply right away and are kept for the next start");
    let w = ui.available_width().min(880.0);
    let mut changed = false;
    let autostart_on = *app.autostart.get_or_insert_with(autostart::enabled);

    section(ui, p, w, "Appearance", |ui| {
        ui.add_space(16.0);
        ui.label(egui::RichText::new("Color design").font(theme::body(14.5)).color(p.text));
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Graphite is the default. Designs only change colors, never speed").font(theme::body(13.0)).color(p.text2));
        ui.add_space(12.0);
        let current = Scheme::parse(&app.settings.scheme);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for (scheme, id, label) in Scheme::ALL {
                if swatch(ui, p, scheme, label, scheme == current, app.settings.custom_base, app.settings.custom_accent).clicked() {
                    app.settings.scheme = id.to_string();
                    changed = true;
                }
            }
        });
        if current == Scheme::Custom {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                for (label, value) in [("Background", &mut app.settings.custom_base), ("Accent", &mut app.settings.custom_accent)] {
                    let mut c = Color32::from_rgb((*value >> 16) as u8, (*value >> 8) as u8, *value as u8);
                    if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
                        *value = (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32;
                        changed = true;
                    }
                    ui.label(egui::RichText::new(label).font(theme::body(13.5)).color(p.text2));
                    ui.add_space(20.0);
                }
            });
        }
        ui.add_space(16.0);
        ui.painter().line_segment([pos2(ui.min_rect().left(), ui.cursor().top()), pos2(ui.min_rect().right(), ui.cursor().top())], p.line());
        row(ui, p, icons::PALETTE, "Light or dark", "Follows Windows unless you pick one. Custom colors decide this themselves", true, |ui| {
            let current = match app.settings.theme {
                ThemeChoice::System => 0,
                ThemeChoice::Dark => 1,
                ThemeChoice::Light => 2,
            };
            if let Some(i) = widgets::segmented(ui, p, &["System", "Dark", "Light"], current) {
                app.settings.theme = [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light][i];
                changed = true;
            }
        });
    });

    section(ui, p, w, "Startup and updates", |ui| {
        let hint = if s.elevated { "Starts 15 s after you sign in, with administrator rights" } else { "Needs administrator rights to set up" };
        row(ui, p, icons::SQUARE_POWER, "Start with Windows", hint, false, |ui| {
            let mut on = autostart_on;
            let resp = ui.add_enabled_ui(s.elevated, |ui| widgets::toggle(ui, p, &mut on)).inner;
            if resp.changed() && autostart::set(on, app.settings.start_minimized) {
                app.autostart = Some(on);
            }
        });
        row(ui, p, icons::APP_WINDOW, "Start minimized", "When Windows starts the app, keep the window in the taskbar", false, |ui| {
            if widgets::toggle(ui, p, &mut app.settings.start_minimized).changed() {
                changed = true;
                if autostart_on {
                    autostart::set(true, app.settings.start_minimized);
                }
            }
        });
        row(ui, p, icons::TIMER, "Update speed", "Slower updates use less CPU. While minimized the app samples every 3 s", true, |ui| {
            let opts = [500u64, 1000, 2000];
            let current = opts.iter().position(|v| *v == app.settings.interval_ms).unwrap_or(1);
            if let Some(i) = widgets::segmented(ui, p, &["0.5 s", "1 s", "2 s"], current) {
                app.settings.interval_ms = opts[i];
                app.set_interval();
                changed = true;
            }
        });
    });

    section(ui, p, w, "Overlay and tray", |ui| {
        row(ui, p, icons::MONITOR, "Show overlay", "CPU, GPU, RAM and FPS over games. Shortcut Ctrl+Shift+O", false, |ui| {
            if widgets::toggle(ui, p, &mut app.settings.overlay).changed() {
                changed = true;
                app.set_interval();
            }
        });
        let picked = (app.settings.overlay_items.count_ones(), super::overlay::CORNERS[app.settings.overlay_corner.min(3)].to_lowercase());
        let hint = format!("{} values, {}, {} % opacity", picked.0, picked.1, app.settings.overlay_opacity);
        row(ui, p, icons::SETTINGS, "Customize overlay", &hint, false, |ui| {
            if widgets::button(ui, p, None, "Customize", false).clicked() {
                app.overlay_sheet = true;
            }
        });
        row(ui, p, icons::APP_WINDOW, "Close to tray", "The close button hides the window; quit from the tray icon", true, |ui| {
            changed |= widgets::toggle(ui, p, &mut app.settings.close_to_tray).changed();
        });
    });

    section(ui, p, w, "Sensors", |ui| {
        let (ok, text, hint) = match &s.sensors {
            SensorState::Active => (true, "Active", "CPU temperature and package power are read through PawnIO".to_string()),
            SensorState::Installing => (false, "Installing", "This takes a few seconds".into()),
            SensorState::NotInstalled => (false, "Not installed", "PawnIO is a small signed, open source driver that ships inside the app".into()),
            SensorState::NeedsAdmin => (false, "Needs administrator", "Start Task Manager+ as administrator to read CPU temperature".into()),
            SensorState::Unsupported => (false, "Not supported", "This processor has no supported temperature sensor yet".into()),
            SensorState::Failed(e) => (false, "Failed", e.clone()),
        };
        let can_install = matches!(s.sensors, SensorState::NotInstalled | SensorState::Failed(_)) && driver::bundled() && ffi::is_elevated();
        row(ui, p, icons::THERMOMETER, "CPU temperature", &hint, false, |ui| {
            if can_install && widgets::button(ui, p, None, "Install", true).clicked() {
                app.engine.send(Command::InstallDriver);
            }
            status(ui, p, ok, text);
        });
        row(ui, p, icons::SHIELD, "Install the driver automatically", "On first start, when the app runs as administrator", true, |ui| {
            changed |= widgets::toggle(ui, p, &mut app.settings.auto_driver).changed();
        });
    });

    section(ui, p, w, "About", |ui| {
        row(ui, p, icons::INFO, "Version", &s.hw.os, false, |ui| value(ui, p, &format!("Task Manager+ {}", env!("CARGO_PKG_VERSION"))));
        row(ui, p, icons::SHIELD_CHECK, "Administrator rights", "Needed for temperatures and for ending protected processes", false, |ui| {
            status(ui, p, s.elevated, if s.elevated { "Active" } else { "Not active" });
        });
        row(ui, p, icons::GAUGE, "Cost of one update", "Time the app needed to read every sensor and process", true, |ui| {
            value(ui, p, &format!("{:.1} ms", s.tick_cost.as_secs_f32() * 1000.0));
        });
    });
    ui.label(
        egui::RichText::new("Geist and Lucide are used under their open licenses. Vendor marks come from Simple Icons and belong to their owners.")
            .font(theme::body(12.5))
            .color(p.muted),
    );

    if changed {
        app.settings.save();
    }
}

/// Small preview tile of a color design: its page color, a card and the accent.
fn swatch(ui: &mut Ui, p: &Palette, scheme: Scheme, label: &str, selected: bool, base: u32, accent: u32) -> egui::Response {
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let s = Palette::build(true, scheme, rgb(base), rgb(accent));
    let (rect, resp) = ui.allocate_exact_size(vec2(112.0, 92.0), Sense::click());
    let tile = Rect::from_min_size(rect.min, vec2(rect.width(), 64.0));
    let stroke = if selected { egui::Stroke::new(2.0, p.accent) } else if resp.hovered() { egui::Stroke::new(1.0, p.text2) } else { p.line() };
    ui.painter().rect(tile, 10, s.page, stroke, StrokeKind::Outside);
    ui.painter().rect_filled(Rect::from_min_size(tile.min + vec2(8.0, 8.0), vec2(28.0, tile.height() - 16.0)), 5, s.sidebar);
    ui.painter().rect_filled(Rect::from_min_size(tile.min + vec2(42.0, 8.0), vec2(tile.width() - 50.0, 26.0)), 5, s.card);
    ui.painter().circle_filled(pos2(tile.right() - 18.0, tile.bottom() - 15.0), 6.0, s.accent);
    if scheme == Scheme::Christmas {
        widgets::glyph(ui, pos2(tile.left() + 22.0, tile.top() + 21.0), icons::SNOWFLAKE, 13.0, s.text);
    }
    ui.painter().text(pos2(rect.left() + 2.0, rect.bottom() - 10.0), Align2::LEFT_CENTER, label, theme::body(13.0), if selected { p.text } else { p.text2 });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
