//! "Customize overlay" sheet: rises from the bottom, live preview on a mock screen, one chip per value.

use super::theme::{self, Palette};
use super::{App, icons, overlay, widgets};
use crate::engine::Snapshot;
use crate::settings::overlay_item as it;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

const ITEMS: [(u32, &str); 9] = [
    (it::CPU, "CPU load"),
    (it::CPU_TEMP, "CPU temperature"),
    (it::CPU_CLOCK, "CPU clock"),
    (it::GPU, "GPU load"),
    (it::GPU_TEMP, "GPU temperature"),
    (it::VRAM, "Video memory"),
    (it::RAM, "Memory"),
    (it::FPS, "FPS"),
    (it::NET, "Network"),
];

/// Draws the sheet while `app.overlay_sheet` is set. Returns true when a setting changed.
pub fn show(app: &mut App, ctx: &egui::Context, p: &Palette, s: &Snapshot) -> bool {
    let id = egui::Id::new("overlay-sheet");
    let t = ctx.animate_bool_with_time(id, app.overlay_sheet, 0.22);
    if t <= 0.0 {
        return false;
    }
    let ease = 1.0 - (1.0 - t).powi(3);
    let screen = ctx.content_rect();
    let mut changed = false;

    // Dim the app behind; a click there closes the sheet.
    egui::Area::new(id.with("backdrop")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let r = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, 0, Color32::from_black_alpha((110.0 * ease) as u8));
        if r.clicked() {
            app.overlay_sheet = false;
        }
    });

    let width = (screen.width() - 64.0).min(760.0);
    let rise = (1.0 - ease) * 48.0;
    egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0 + rise))
        .show(ctx, |ui| {
            ui.multiply_opacity(ease);
            egui::Frame::new().fill(p.card).stroke(p.line()).corner_radius(18).inner_margin(egui::Margin::same(24)).show(ui, |ui| {
                ui.set_width(width - 48.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Customize overlay").font(theme::strong(18.0)).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::icon_button(ui, p, icons::X, "Close").clicked() {
                            app.overlay_sheet = false;
                        }
                    });
                });
                ui.add_space(4.0);
                widgets::quiet(ui, p, "Pick what to see while you play. Click a corner of the preview to move it.");
                ui.add_space(16.0);

                changed |= preview(app, ui, p, s);
                ui.add_space(20.0);

                ui.label(egui::RichText::new("Values").font(theme::strong(14.0)).color(p.text));
                ui.add_space(8.0);
                let cols = 3;
                let cw = ((ui.available_width() - 16.0 * (cols as f32 - 1.0)) / cols as f32).floor();
                for row in ITEMS.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        for (bit, label) in row {
                            if chip(ui, p, label, app.settings.overlay_items & bit != 0, cw).clicked() {
                                app.settings.overlay_items ^= bit;
                                changed = true;
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(12.0);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Size").font(theme::strong(14.0)).color(p.text));
                        ui.add_space(8.0);
                        if let Some(i) = widgets::segmented(ui, p, &["Small", "Normal", "Large"], app.settings.overlay_size) {
                            app.settings.overlay_size = i;
                            changed = true;
                        }
                    });
                    ui.add_space(32.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(format!("Opacity  {}%", app.settings.overlay_opacity)).font(theme::strong(14.0)).color(p.text));
                        ui.add_space(8.0);
                        ui.spacing_mut().slider_width = 220.0;
                        let r = ui.add(egui::Slider::new(&mut app.settings.overlay_opacity, 40..=100).show_value(false));
                        changed |= r.changed();
                    });
                });
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    for key in ["Ctrl", "Shift", "O"] {
                        keycap(ui, p, key);
                    }
                    ui.label(egui::RichText::new("shows or hides the overlay anywhere").font(theme::body(13.0)).color(p.text2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::button(ui, p, None, "Done", true).clicked() {
                            app.overlay_sheet = false;
                        }
                    });
                });
            });
        });
    if ui_escape(ctx) {
        app.overlay_sheet = false;
    }
    changed
}

fn ui_escape(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

/// Mock game screen with the overlay where it will appear; the four corners are click targets.
fn preview(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) -> bool {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, (w * 0.34).min(240.0)), Sense::hover());
    let painter = ui.painter();
    // A calm dusk "scene": two tone bands, so the pill reads as it would over a game.
    painter.rect_filled(rect, 12, Color32::from_rgb(28, 34, 44));
    let ground = Rect::from_min_max(pos2(rect.left(), rect.top() + rect.height() * 0.62), rect.max);
    painter.rect_filled(ground, egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, Color32::from_rgb(22, 26, 24));
    painter.rect_stroke(rect, 12, p.line(), StrokeKind::Inside);

    let mut changed = false;
    let corner = app.settings.overlay_corner;
    for c in 0..4 {
        let zone = Rect::from_min_size(
            pos2(if c % 2 == 1 { rect.center().x } else { rect.left() }, if c >= 2 { rect.center().y } else { rect.top() }),
            rect.size() * 0.5,
        );
        let r = ui.interact(zone, ui.id().with(("corner", c)), Sense::click());
        if r.hovered() && c != corner {
            ui.painter().rect_stroke(zone.shrink(6.0), 8, Stroke::new(1.0, Color32::from_white_alpha(40)), StrokeKind::Inside);
        }
        if r.clicked() {
            app.settings.overlay_corner = c;
            changed = true;
        }
        r.on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    let items = overlay::items(s, app.settings.overlay_items);
    if items.is_empty() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Nothing selected", theme::body(13.0), Color32::from_white_alpha(150));
        return changed;
    }
    let scale = [0.85, 1.0, 1.25][app.settings.overlay_size.min(2)] * 0.8;
    let label_font = theme::strong(12.0 * scale);
    let value_font = theme::mono(13.0 * scale);
    let widths: Vec<(f32, f32)> = items
        .iter()
        .map(|(l, v, _)| {
            let lw = ui.painter().layout_no_wrap(l.to_string(), label_font.clone(), Color32::WHITE).size().x;
            let vw = ui.painter().layout_no_wrap(v.clone(), value_font.clone(), Color32::WHITE).size().x;
            (lw, vw)
        })
        .collect();
    let pad = 12.0 * scale;
    let pill_w = widths.iter().map(|(l, v)| l + 5.0 * scale + v).sum::<f32>() + 16.0 * scale * (items.len() as f32 - 1.0) + pad * 2.0;
    let pill_h = 28.0 * scale;
    let margin = 12.0;
    let x = if corner % 2 == 1 { rect.right() - margin - pill_w } else { rect.left() + margin };
    let y = if corner >= 2 { rect.bottom() - margin - pill_h } else { rect.top() + margin };
    let pill = Rect::from_min_size(pos2(x, y), vec2(pill_w, pill_h));
    let alpha = app.settings.overlay_opacity as f32 / 100.0;
    ui.painter().rect_filled(pill, 8.0 * scale, Color32::from_rgba_unmultiplied(12, 12, 13, (255.0 * alpha) as u8));
    let mut cx = pill.left() + pad;
    for ((label, value, color), (lw, vw)) in items.iter().zip(&widths) {
        ui.painter().text(pos2(cx, pill.center().y), Align2::LEFT_CENTER, *label, label_font.clone(), color.gamma_multiply(alpha.max(0.6)));
        cx += lw + 5.0 * scale;
        ui.painter().text(pos2(cx, pill.center().y), Align2::LEFT_CENTER, value, value_font.clone(), Palette::DARK.text.gamma_multiply(alpha.max(0.6)));
        cx += vw + 16.0 * scale;
    }
    changed
}

fn chip(ui: &mut Ui, p: &Palette, label: &str, on: bool, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    let fill = if on { p.raised } else if resp.hovered() { p.raised.gamma_multiply(0.7) } else { p.card };
    let stroke = if on { Stroke::new(1.0, p.accent.gamma_multiply(0.7)) } else { p.line() };
    ui.painter().rect(rect, 10, fill, stroke, StrokeKind::Inside);
    let check = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(16.0, 16.0));
    if on {
        ui.painter().rect_filled(check, 4, p.accent);
        widgets::glyph(ui, check.center(), icons::CHECK, 12.0, p.on_accent());
    } else {
        ui.painter().rect_stroke(check, 4, Stroke::new(1.0, p.text2.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, theme::body(13.5), if on { p.text } else { p.text2 });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn keycap(ui: &mut Ui, p: &Palette, key: &str) {
    let galley = ui.painter().layout_no_wrap(key.to_string(), theme::mono(12.0), p.text);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 24.0), Sense::hover());
    ui.painter().rect(rect, 5, p.raised, p.line(), StrokeKind::Inside);
    ui.painter().line_segment([pos2(rect.left() + 3.0, rect.bottom() - 1.0), pos2(rect.right() - 3.0, rect.bottom() - 1.0)], Stroke::new(1.0, p.text.gamma_multiply(0.15)));
    ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
}
