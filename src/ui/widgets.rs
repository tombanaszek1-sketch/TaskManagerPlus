//! Small painted building blocks shared by every page.

use super::theme::{self, Palette};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

pub const CARD_RADIUS: u8 = 14;
pub const CARD_PAD: i8 = 20;

pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card)
        .stroke(p.line())
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin::same(CARD_PAD))
}

/// A card that fills the given width.
pub fn card<R>(ui: &mut Ui, p: &Palette, width: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        card_frame(p)
            .show(ui, |ui| {
                ui.set_width(width - CARD_PAD as f32 * 2.0 - 2.0);
                add(ui)
            })
            .inner
    })
}

pub fn glyph(ui: &Ui, center: Pos2, icon: char, size: f32, color: Color32) {
    ui.painter().text(center, Align2::CENTER_CENTER, icon, theme::icon(size), color);
}

/// "Label" above a big figure and an optional quiet line below it.
pub fn stat(ui: &mut Ui, p: &Palette, label: &str, value: &str, sub: Option<&str>, value_color: Option<Color32>) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(egui::RichText::new(label).font(theme::body(13.0)).color(p.text2));
        ui.label(egui::RichText::new(value).font(theme::strong(26.0)).color(value_color.unwrap_or(p.text)));
        if let Some(s) = sub {
            ui.label(egui::RichText::new(s).font(theme::mono(12.0)).color(p.muted));
        }
    });
}

pub fn section_title(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(egui::RichText::new(text).font(theme::strong(15.0)).color(p.text));
}

pub fn quiet(ui: &mut Ui, p: &Palette, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).font(theme::body(13.0)).color(p.text2))
}

pub fn meta(ui: &mut Ui, p: &Palette, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).font(theme::mono(12.0)).color(p.muted))
}

/// Thin horizontal meter.
pub fn meter(ui: &mut Ui, p: &Palette, frac: f32, color: Color32, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
    paint_meter(ui, p, rect, frac, color);
    resp
}

pub fn paint_meter(ui: &Ui, p: &Palette, rect: Rect, frac: f32, color: Color32) {
    let painter = ui.painter();
    painter.rect_filled(rect, 2, p.raised);
    let w = rect.width() * frac.clamp(0.0, 1.0);
    if w > 0.5 {
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(w.max(2.0), rect.height())), 2, color);
    }
}

pub struct Line<'a> {
    pub values: &'a [f32],
    pub color: Color32,
    /// The leading series gets the area fill; others are drawn as a plain line.
    pub lead: bool,
}

/// Live chart: newest sample on the right, `capacity` samples across, muted grid, one leading series.
pub fn chart(ui: &mut Ui, p: &Palette, size: Vec2, lines: &[Line], max: f32, capacity: usize, y_label: &dyn Fn(f32) -> String) -> Response {
    chart_with(ui, p, size, lines, max, capacity, y_label, (&format!("{capacity} s"), "now"))
}

/// Like `chart`, with custom labels under the left and right edge.
#[allow(clippy::too_many_arguments)]
pub fn chart_with(
    ui: &mut Ui,
    p: &Palette,
    size: Vec2,
    lines: &[Line],
    max: f32,
    capacity: usize,
    y_label: &dyn Fn(f32) -> String,
    x_labels: (&str, &str),
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect.expand(1.0));
    let plot = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 8.0), pos2(rect.max.x - 56.0, rect.max.y - 18.0));

    // Grid: four bands, labels on the right in mono.
    for i in 0..=4 {
        let t = i as f32 / 4.0;
        let y = plot.bottom() - plot.height() * t;
        let stroke = if i == 0 { Stroke::new(1.0, p.text.gamma_multiply(0.14)) } else { Stroke::new(1.0, p.hairline) };
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], stroke);
        if i > 0 {
            painter.text(pos2(rect.right(), y), Align2::RIGHT_CENTER, y_label(max * t), theme::mono(11.0), p.muted);
        }
    }
    painter.text(pos2(plot.left(), rect.bottom()), Align2::LEFT_BOTTOM, x_labels.0, theme::mono(11.0), p.muted);
    painter.text(pos2(plot.right(), rect.bottom()), Align2::RIGHT_BOTTOM, x_labels.1, theme::mono(11.0), p.muted);

    for line in lines.iter().rev() {
        trace(&painter, p, plot, line, max, capacity, true);
    }
    resp
}

/// Small chart without grid or labels, for device cards.
pub fn sparkline(ui: &Ui, p: &Palette, rect: Rect, values: &[f32], color: Color32, max: f32, capacity: usize) {
    let painter = ui.painter_at(rect.expand(2.0));
    painter.line_segment([pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())], Stroke::new(1.0, p.hairline));
    trace(&painter, p, rect, &Line { values, color, lead: true }, max, capacity, false);
}

/// Smooths a series for display: a light moving average takes the one-sample jitter out of the line
/// without hiding real changes.
fn smoothed(values: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(values.len());
    let mut ema = None;
    for &v in values {
        let e = match ema {
            Some(prev) => prev + (v - prev) * 0.55,
            None => v,
        };
        ema = Some(e);
        out.push(e);
    }
    out
}

/// Points of a monotone cubic through `pts` (no overshoot below zero or above the peak).
fn monotone(pts: &[Pos2], per_segment: usize) -> Vec<Pos2> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let d: Vec<f32> = pts.windows(2).map(|w| (w[1].y - w[0].y) / (w[1].x - w[0].x).max(1e-3)).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    // Fritsch-Carlson: limit tangents so each segment stays monotone.
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            m[i] = t * a * d[i];
            m[i + 1] = t * b * d[i];
        }
    }
    let mut out = Vec::with_capacity((n - 1) * per_segment + 1);
    for i in 0..n - 1 {
        let (p0, p1) = (pts[i], pts[i + 1]);
        let h = p1.x - p0.x;
        for k in 0..per_segment {
            let t = k as f32 / per_segment as f32;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p0.y + (t3 - 2.0 * t2 + t) * h * m[i] + (-2.0 * t3 + 3.0 * t2) * p1.y + (t3 - t2) * h * m[i + 1];
            out.push(pos2(p0.x + h * t, y));
        }
    }
    out.push(pts[n - 1]);
    out
}

fn trace(painter: &egui::Painter, p: &Palette, plot: Rect, line: &Line, max: f32, capacity: usize, dot: bool) {
    let n = line.values.len().min(capacity);
    if n < 2 {
        return;
    }
    let vals = smoothed(&line.values[line.values.len() - n..]);
    let step = plot.width() / (capacity.max(2) - 1) as f32;
    let raw: Vec<Pos2> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(plot.right() - (n - 1 - i) as f32 * step, plot.bottom() - (v / max.max(1e-6)).clamp(0.0, 1.0) * plot.height()))
        .collect();
    let pts = monotone(&raw, 4);
    if line.lead {
        // Vertical gradient: opacity depends only on y, which triangles interpolate exactly, so no bands.
        let top = if p.dark { 0.30 } else { 0.22 };
        let at = |y: f32| line.color.gamma_multiply(top * ((plot.bottom() - y) / plot.height()).clamp(0.0, 1.0));
        let mut mesh = egui::Mesh::default();
        for (i, pt) in pts.iter().enumerate() {
            mesh.colored_vertex(*pt, at(pt.y));
            mesh.colored_vertex(pos2(pt.x, plot.bottom()), Color32::TRANSPARENT);
            if i > 0 {
                let b = (i * 2) as u32;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b + 1, b);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
    painter.add(Shape::line(pts.clone(), Stroke::new(if line.lead { 1.75 } else { 1.25 }, line.color)));
    if dot
        && line.lead
        && let Some(last) = pts.last()
    {
        painter.circle_filled(*last, 3.0, line.color);
    }
}

/// Small arrow that marks a card or row as clickable; brighter on hover.
pub fn go_arrow(ui: &Ui, p: &Palette, center: Pos2, hovered: bool) {
    glyph(ui, center, super::icons::ARROW_RIGHT, 15.0, if hovered { p.text } else { p.muted });
}

/// Rounds a rate up to a readable chart ceiling.
pub fn nice_max(v: f32, floor: f32) -> f32 {
    let v = v.max(floor);
    let mag = 10f32.powf(v.log10().floor());
    for m in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if v <= m * mag {
            return m * mag;
        }
    }
    10.0 * mag
}

/// Button painted from the palette. Primary is the off-white fill, secondary is the raised surface.
pub fn button(ui: &mut Ui, p: &Palette, icon: Option<char>, label: &str, primary: bool) -> Response {
    let font = theme::strong(13.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::PLACEHOLDER);
    let icon_w = if icon.is_some() { 24.0 } else { 0.0 };
    let size = vec2(galley.size().x + icon_w + 28.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let rect = if pressed { rect.shrink(0.5) } else { rect };
    let (fill, ink) = if primary {
        (if hovered { p.text.gamma_multiply(0.88) } else { p.text }, p.on_primary)
    } else {
        (if hovered { p.raised.gamma_multiply(1.25) } else { p.raised }, p.text)
    };
    let painter = ui.painter();
    painter.rect(rect, 8, fill, if primary { Stroke::NONE } else { p.line() }, StrokeKind::Inside);
    let mut x = rect.left() + 14.0;
    if let Some(i) = icon {
        glyph(ui, pos2(x + 8.0, rect.center().y), i, 16.0, ink);
        x += icon_w;
    }
    painter.galley_with_override_text_color(pos2(x, rect.center().y - galley.size().y / 2.0), galley, ink);
    if resp.has_focus() {
        painter.rect_stroke(rect.expand(2.0), 10, Stroke::new(1.5, p.cpu), StrokeKind::Outside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Small square icon button.
pub fn icon_button(ui: &mut Ui, p: &Palette, icon: char, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6, p.raised);
    }
    glyph(ui, rect.center(), icon, 16.0, if resp.hovered() { p.text } else { p.text2 });
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Segmented control. Returns the new index when clicked.
pub fn segmented(ui: &mut Ui, p: &Palette, options: &[&str], selected: usize) -> Option<usize> {
    let font = theme::body(13.0);
    let widths: Vec<f32> = options.iter().map(|o| ui.painter().layout_no_wrap(o.to_string(), font.clone(), p.text).size().x + 24.0).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 32.0), Sense::hover());
    ui.painter().rect(rect, 8, p.raised, p.line(), StrokeKind::Inside);
    let mut x = rect.left() + 2.0;
    let mut clicked = None;
    for (i, (o, w)) in options.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(*w, 28.0));
        let resp = ui.interact(r, ui.id().with(("seg", i, *o)), Sense::click());
        if i == selected {
            ui.painter().rect(r, 6, p.card, Stroke::new(1.0, p.text.gamma_multiply(0.12)), StrokeKind::Inside);
        }
        let color = if i == selected || resp.hovered() { p.text } else { p.text2 };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *o, font.clone(), color);
        if resp.clicked() {
            clicked = Some(i);
        }
        x += w;
    }
    clicked
}

/// Toggle switch with label on the left.
pub fn toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.14);
    let fill = if *on { p.accent } else { p.raised };
    ui.painter().rect(rect, 10, fill, p.line(), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, if *on { p.on_accent() } else { p.text2 });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Row hover/selection surface.
pub fn row_surface(ui: &Ui, p: &Palette, rect: Rect, selected: bool, hovered: bool) {
    if selected {
        ui.painter().rect(rect, CornerRadius::same(8), p.raised, Stroke::new(1.0, p.text.gamma_multiply(0.08)), StrokeKind::Inside);
    } else if hovered {
        ui.painter().rect_filled(rect, 8, p.raised.gamma_multiply(0.7));
    }
}

/// Text truncated to fit a width, painted at a left-center anchor.
pub fn text_fit(ui: &Ui, pos: Pos2, text: &str, font: egui::FontId, color: Color32, max_w: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(8.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(pos2(pos.x, pos.y - galley.size().y / 2.0), galley, color);
}
