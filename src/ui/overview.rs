use super::theme::{self, Palette};
use super::widgets;
use super::{App, Page, fmt, icons, logos, page_header};
use super::stable::Smooth;
use crate::engine::{AppGroup, HISTORY, Snapshot};
use crate::sys::hw::Vendor;
use eframe::egui::{self, Align2, Color32, Rect, Sense, StrokeKind, Ui, pos2, vec2};

#[derive(Default)]
pub struct State {
    /// One calm order per top list.
    orders: [super::stable::StableOrder; 4],
}

const GAP: f32 = 16.0;

struct Device<'a> {
    icon: char,
    label: String,
    color: Color32,
    model: String,
    value: String,
    detail: String,
    vendor: Vendor,
    series: &'a [f32],
    second: Option<(&'a [f32], Color32)>,
    max: f32,
    page: Page,
}

pub fn show(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    page_header(ui, p, "Overview", None, "Every device in this PC. Click one to see what is using it.");
    summary(ui, p, s);
    ui.add_space(GAP);

    let w = ui.available_width();
    let mut primary = vec![Device {
        icon: icons::CPU,
        label: "CPU".into(),
        color: p.cpu,
        model: s.hw.cpu.name.clone(),
        value: fmt::pct(s.cpu.load),
        detail: join([s.cpu.clock_mhz.map(fmt::clock), s.cpu.temp.map(fmt::temp), s.cpu.power.map(|w| format!("{w:.0} W"))]),
        vendor: s.hw.cpu.vendor,
        series: &s.cpu.hist.0,
        second: None,
        max: 100.0,
        page: Page::Cpu,
    }];
    let mut secondary = Vec::new();
    for (i, g) in s.gpus.iter().enumerate() {
        let d = Device {
            icon: icons::GPU,
            label: if s.gpus.len() > 1 { format!("GPU {}", i + 1) } else { "GPU".into() },
            color: p.gpu,
            model: g.info.name.clone(),
            value: fmt::pct(g.load),
            detail: join([
                Some(format!("{} / {}", fmt::bytes(g.dedicated_used), fmt::bytes(g.info.dedicated))),
                g.perf.temperature.map(fmt::temp),
            ]),
            vendor: g.info.vendor,
            series: &g.hist.0,
            second: None,
            max: 100.0,
            page: Page::Gpu(i),
        };
        if i == 0 { primary.push(d) } else { secondary.push(d) }
    }
    let module = s.hw.modules.first();
    secondary.push(Device {
        icon: icons::MEMORY,
        label: "Memory".into(),
        color: p.memory,
        model: module.map_or_else(|| fmt::bytes(s.memory.total), |m| format!("{} {} {} MT/s", fmt::bytes(s.memory.total), m.kind, m.speed)),
        value: fmt::pct(s.memory.hist.0.last().copied().unwrap_or(0.0)),
        detail: format!("{} / {}", fmt::bytes(s.memory.used), fmt::bytes(s.memory.total)),
        vendor: module.map_or(Vendor::Unknown, |m| m.vendor),
        series: &s.memory.hist.0,
        second: None,
        max: 100.0,
        page: Page::Memory,
    });
    for (i, d) in s.disks.iter().enumerate() {
        let letters: Vec<String> = d.info.volumes.iter().map(|v| format!("{}:", v.letter)).collect();
        secondary.push(Device {
            icon: icons::HARD_DRIVE,
            label: if letters.is_empty() { format!("Disk {}", d.info.index) } else { format!("Disk {}", letters.join(" ")) },
            color: p.disk,
            model: d.info.model.clone(),
            value: fmt::pct(d.active),
            detail: join([Some(format!("{} {}", if d.info.ssd { "SSD" } else { "HDD" }, d.info.bus)), d.temp.map(fmt::temp)]),
            vendor: d.info.vendor,
            series: &d.hist.0,
            second: None,
            max: 100.0,
            page: Page::Disk(i),
        });
    }

    grid(app, ui, p, &primary, w, 2, 228.0);
    grid(app, ui, p, &secondary, w, 4, 204.0);
    for (i, n) in s.nets.iter().enumerate() {
        let peak = n.rx_hist.0.iter().chain(&n.tx_hist.0).copied().fold(0.0, f32::max);
        let d = Device {
            icon: if n.wifi { icons::WIFI } else { icons::ETHERNET },
            label: if n.wifi { "Wi-Fi".into() } else { "Ethernet".into() },
            color: p.net,
            model: n.description.clone(),
            value: fmt::bits(n.rx + n.tx),
            detail: format!("down {}   up {}   {}", fmt::bits(n.rx), fmt::bits(n.tx), n.ip.as_deref().unwrap_or("")),
            vendor: n.vendor,
            series: &n.rx_hist.0,
            second: Some((&n.tx_hist.0, p.net_up)),
            max: widgets::nice_max(peak * 8.0, 1_000_000.0) / 8.0,
            page: Page::Net(i),
        };
        grid(app, ui, p, std::slice::from_ref(&d), w, 1, 188.0);
    }

    // What is using the machine right now, one list per resource.
    type Key = fn(&Smooth, &AppGroup) -> f64;
    type Label = fn(&Smooth, &AppGroup) -> String;
    let mut lists: [(&str, Color32, Key, Label); 4] = [
        ("Top CPU", p.cpu, |v, _| v.cpu, |v, _| fmt::pct1(v.cpu as f32)),
        ("Top memory", p.memory, |_, a| a.memory as f64, |_, a| fmt::bytes(a.memory)),
        ("Top GPU", p.gpu, |v, _| v.gpu, |v, _| fmt::pct1(v.gpu as f32)),
        ("Top disk and I/O", p.disk, |v, _| v.io, |v, _| fmt::rate(v.io)),
    ];
    // With the kernel trace running, network per app replaces the rough I/O list.
    if s.tracing {
        lists[3] = ("Top network", p.net, |v, _| v.net, |v, _| fmt::bits(v.net));
    }
    let cols = if w > 1100.0 { 4 } else { 2 };
    let cw = ((w - GAP * (cols as f32 - 1.0)) / cols as f32).floor();
    for (c, chunk) in lists.chunks(cols).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (j, (title, color, key, value)) in chunk.iter().enumerate() {
                widgets::card(ui, p, cw, |ui| top_list(app, ui, p, s, c * cols + j, title, *color, *key, *value));
            }
        });
        ui.add_space(GAP);
    }
}

fn join<const N: usize>(parts: [Option<String>; N]) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join("   ")
}

fn summary(ui: &mut Ui, p: &Palette, s: &Snapshot) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
    ui.painter().rect(rect, widgets::CARD_RADIUS, p.card, p.line(), StrokeKind::Inside);
    let mut x = rect.left() + 24.0;
    let cy = rect.center().y;
    for (k, v) in [
        ("Processes", fmt::count(s.processes as u64)),
        ("Threads", fmt::count(s.threads as u64)),
        ("Handles", fmt::count(s.handles as u64)),
        ("Uptime", fmt::uptime(s.uptime)),
    ] {
        let r = ui.painter().text(pos2(x, cy), Align2::LEFT_CENTER, k, theme::body(13.5), p.text2);
        let r2 = ui.painter().text(pos2(r.right() + 8.0, cy), Align2::LEFT_CENTER, v, theme::strong(13.5), p.text);
        x = r2.right() + 28.0;
    }
    if let Some(b) = &s.hw.board {
        let mut right = rect.right() - 24.0;
        if logos::has_mark(b.vendor) {
            right -= logos::paint_right(ui, right, cy, 22.0, b.vendor, p.text2) + 12.0;
        }
        if right - x > 120.0 {
            let text = format!("{}  {}", s.hw.os, b.product);
            let gw = ui.painter().layout_no_wrap(text.clone(), theme::body(13.5), p.text2).size().x.min(right - x);
            widgets::text_fit(ui, pos2(right - gw, cy), &text, theme::body(13.5), p.text2, right - x);
        }
    }
}

fn grid(app: &mut App, ui: &mut Ui, p: &Palette, items: &[Device], w: f32, max_cols: usize, height: f32) {
    if items.is_empty() {
        return;
    }
    let cols = items.len().clamp(1, max_cols);
    let cw = ((w - GAP * (cols as f32 - 1.0)) / cols as f32).floor();
    for chunk in items.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for d in chunk {
                if device_card(ui, p, d, cw, height).clicked() {
                    app.page = d.page;
                }
            }
        });
        ui.add_space(GAP);
    }
}

fn device_card(ui: &mut Ui, p: &Palette, d: &Device, width: f32, height: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = resp.hovered();
    let stroke = if hovered { egui::Stroke::new(1.0, p.text.gamma_multiply(0.22)) } else { p.line() };
    ui.painter().rect(rect, widgets::CARD_RADIUS, p.card, stroke, StrokeKind::Inside);
    let inner = rect.shrink(24.0);
    let painter = ui.painter();

    // Header: colored resource label on the left, the live figure on the right.
    widgets::glyph(ui, pos2(inner.left() + 8.0, inner.top() + 10.0), d.icon, 16.0, d.color);
    painter.text(pos2(inner.left() + 26.0, inner.top() + 10.0), Align2::LEFT_CENTER, &d.label, theme::strong(13.5), d.color);
    let value = painter.text(pos2(inner.right(), inner.top() + 12.0), Align2::RIGHT_CENTER, &d.value, theme::strong(26.0), p.text);
    widgets::text_fit(ui, pos2(inner.left(), inner.top() + 40.0), &d.model, theme::body(14.5), p.text, (value.left() - inner.left() - 16.0).max(inner.width() * 0.5));

    // Chart in the middle.
    let chart = Rect::from_min_max(pos2(inner.left(), inner.top() + 64.0), pos2(inner.right(), inner.bottom() - 30.0));
    if let Some((values, color)) = d.second {
        widgets::sparkline(ui, p, chart, values, color, d.max, HISTORY);
    }
    widgets::sparkline(ui, p, chart, d.series, d.color, d.max, HISTORY);

    // Footer: details, vendor mark, arrow.
    let fy = inner.bottom() - 6.0;
    widgets::go_arrow(ui, p, pos2(inner.right() - 6.0, fy), hovered);
    let mut right = inner.right() - 24.0;
    if logos::has_mark(d.vendor) {
        right -= logos::paint_right(ui, right, fy, 24.0, d.vendor, if hovered { p.text2 } else { p.muted }) + 12.0;
    }
    widgets::text_fit(ui, pos2(inner.left(), fy), &d.detail, theme::mono(12.5), p.text2, right - inner.left() - 8.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[allow(clippy::too_many_arguments)]
fn top_list(
    app: &mut App,
    ui: &mut Ui,
    p: &Palette,
    s: &Snapshot,
    index: usize,
    title: &str,
    color: Color32,
    key: fn(&Smooth, &AppGroup) -> f64,
    value: fn(&Smooth, &AppGroup) -> String,
) {
    widgets::section_title(ui, p, title);
    ui.add_space(10.0);
    let smooth = &app.smooth;
    let k = |a: &AppGroup| key(&smooth.get(a), a);
    // Only apps that matter, ranked with the calm order so the list does not reshuffle every second.
    let candidates: Vec<&AppGroup> = s.apps.iter().filter(|a| a.root > 4 && k(a) > 0.001).collect();
    let apps = app.overview.orders[index].apply(candidates, k, title, 0.25, 0.0, std::time::Duration::from_secs(2));
    if apps.is_empty() {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0 * 40.0), Sense::hover());
        ui.painter().text(pos2(r.left(), r.top() + 16.0), Align2::LEFT_CENTER, "Nothing right now", theme::body(13.5), p.muted);
        return;
    }
    let max = apps.iter().take(5).map(|a| k(a)).fold(0.0, f64::max).max(1e-6);
    for (i, a) in apps.iter().take(5).enumerate() {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        widgets::row_surface(ui, p, rect.expand2(vec2(8.0, 0.0)), false, resp.hovered());
        let cy = rect.center().y - 3.0;
        let tex = app.icon(ui.ctx(), a.path.as_deref());
        super::app_icon(ui, p, Rect::from_center_size(pos2(rect.left() + 10.0, cy), vec2(18.0, 18.0)), tex.as_ref(), &a.name);
        let v = ui.painter().text(pos2(rect.right(), cy), Align2::RIGHT_CENTER, value(&app.smooth.get(a), a), theme::mono(12.5), p.text);
        widgets::text_fit(ui, pos2(rect.left() + 28.0, cy), &a.name, theme::body(13.5), p.text, v.left() - rect.left() - 40.0);
        let bar = Rect::from_min_size(pos2(rect.left() + 28.0, rect.bottom() - 6.0), vec2(rect.width() - 28.0, 2.0));
        widgets::paint_meter(ui, p, bar, (key(&app.smooth.get(a), a) / max) as f32, color.gamma_multiply(if i == 0 { 0.9 } else { 0.6 }));
        if resp.clicked() {
            app.procs.selected = Some(a.root);
            app.page = Page::Processes;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    for _ in apps.len().min(5)..5 {
        ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    }
}
