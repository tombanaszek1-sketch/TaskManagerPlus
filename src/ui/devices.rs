use super::theme::{self, Palette};
use super::widgets::{self, Line};
use super::{App, fmt, icons, logos, page_header};
use crate::engine::{Command, HISTORY, SensorState, Snapshot};
use crate::sys::hw::Vendor;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};

#[derive(Default)]
pub struct State {
    cpu_chart: usize,
}

const GAP: f32 = 16.0;

/// A row of stat blocks inside one card, divided by hairlines.
fn stat_strip(ui: &mut Ui, p: &Palette, stats: &[(&str, String, Option<String>)]) {
    let w = ui.available_width();
    widgets::card(ui, p, w, |ui| {
        let inner = ui.available_width();
        let n = stats.len().max(1) as f32;
        let cell = (inner - (n - 1.0) * 24.0) / n;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            for (i, (label, value, sub)) in stats.iter().enumerate() {
                ui.allocate_ui(vec2(cell, 0.0), |ui| {
                    ui.set_width(cell);
                    widgets::stat(ui, p, label, value, sub.as_deref(), None);
                });
                if i + 1 < stats.len() {
                    let x = ui.cursor().left() - 12.0;
                    let top = ui.min_rect().top();
                    ui.painter().line_segment([pos2(x, top), pos2(x, top + 64.0)], p.line());
                }
            }
        });
    });
    ui.add_space(GAP);
}

fn chart_card(ui: &mut Ui, p: &Palette, title: &str, right: impl FnOnce(&mut Ui), lines: &[Line], max: f32, label: &dyn Fn(f32) -> String) {
    let w = ui.available_width();
    widgets::card(ui, p, w, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(ui, p, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
        });
        ui.add_space(12.0);
        let width = ui.available_width();
        widgets::chart(ui, p, vec2(width, 300.0), lines, max, HISTORY, label);
    });
    ui.add_space(GAP);
}

fn two_columns(ui: &mut Ui, left: impl FnOnce(&mut Ui, f32), right: impl FnOnce(&mut Ui, f32)) {
    let w = ui.available_width();
    let lw = ((w - GAP) * 0.5).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        left(ui, lw);
        right(ui, w - GAP - lw);
    });
}

fn kv(ui: &mut Ui, p: &Palette, key: &str, value: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, key, theme::body(13.5), p.text2);
    widgets::text_fit(
        ui,
        pos2(rect.right() - ui.painter().layout_no_wrap(value.to_string(), theme::mono(12.5), p.text).size().x.min(rect.width() - 140.0), rect.center().y),
        value,
        theme::mono(12.5),
        p.text,
        rect.width() - 140.0,
    );
    ui.painter().line_segment([pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())], p.line());
}

fn meter_row(ui: &mut Ui, p: &Palette, label: &str, frac: f32, value: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, label, theme::body(13.0), p.text2);
    ui.painter().text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, value, theme::mono(12.5), p.text);
    let bar = Rect::from_min_max(pos2(rect.left() + 92.0, rect.center().y - 2.0), pos2(rect.right() - 64.0, rect.center().y + 2.0));
    widgets::paint_meter(ui, p, bar, frac, color);
}

pub fn sensor_callout(app: &mut App, ui: &mut Ui, p: &Palette, state: &SensorState) {
    let (text, action): (String, bool) = match state {
        SensorState::Active => return,
        SensorState::Installing => ("Installing the sensor driver".into(), false),
        SensorState::NotInstalled if crate::sys::driver::bundled() && crate::sys::ffi::is_elevated() => {
            ("CPU temperature needs the small signed PawnIO driver. It ships inside Task Manager+.".into(), true)
        }
        SensorState::NotInstalled => ("CPU temperature needs the PawnIO driver. Start Task Manager+ as administrator to install it.".into(), false),
        SensorState::NeedsAdmin => ("CPU temperature needs administrator rights. Start Task Manager+ as administrator.".into(), false),
        SensorState::Unsupported => ("This processor has no supported temperature sensor yet.".into(), false),
        SensorState::Failed(e) => (format!("The sensor driver could not be installed: {e}"), true),
    };
    let w = ui.available_width();
    egui::Frame::new().fill(p.raised).stroke(p.line()).corner_radius(10).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(w - 34.0);
        ui.horizontal(|ui| {
            widgets::glyph(ui, ui.cursor().left_center() + vec2(8.0, 0.0), icons::THERMOMETER, 16.0, p.text2);
            ui.add_space(24.0);
            ui.add(egui::Label::new(egui::RichText::new(text).font(theme::body(13.5)).color(p.text2)).wrap());
            if action {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, p, None, "Enable", true).clicked() {
                        app.engine.send(Command::InstallDriver);
                    }
                });
            }
        });
    });
    ui.add_space(GAP);
}

pub fn cpu(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    let c = &s.cpu;
    page_header(ui, p, "CPU", Some(s.hw.cpu.vendor), &format!("{}, {} cores, {} threads", s.hw.cpu.name, s.hw.cpu.cores, s.hw.cpu.logical));
    sensor_callout(app, ui, p, &s.sensors);
    stat_strip(
        ui,
        p,
        &[
            ("Load", fmt::pct(c.load), Some(format!("{} processes", fmt::count(s.processes as u64)))),
            ("Clock", c.clock_mhz.map_or("n/a".into(), fmt::clock), Some(format!("base {}", fmt::clock(s.hw.cpu.base_mhz)))),
            ("Temperature", c.temp.map_or("n/a".into(), fmt::temp), c.temp_hist.0.iter().copied().reduce(f32::max).map(|m| format!("peak {}", fmt::temp(m)))),
            ("Package power", c.power.map_or("n/a".into(), |w| format!("{w:.0} W")), None),
        ],
    );

    let has_temp = !c.temp_hist.0.is_empty();
    let pick = app.devices.cpu_chart.min(if has_temp { 1 } else { 0 });
    let next = std::cell::Cell::new(pick);
    let right = |ui: &mut Ui| {
        if has_temp && let Some(i) = widgets::segmented(ui, p, &["Load", "Temperature"], pick) {
            next.set(i);
        }
    };
    if pick == 1 {
        let max = widgets::nice_max(c.temp_hist.0.iter().copied().fold(0.0, f32::max) + 5.0, 60.0);
        chart_card(ui, p, "Temperature", right, &[Line { values: &c.temp_hist.0, color: p.warning, lead: true }], max, &|v| format!("{v:.0}°"));
    } else {
        chart_card(ui, p, "Load", right, &[Line { values: &c.hist.0, color: p.cpu, lead: true }], 100.0, &|v| format!("{v:.0}%"));
    }
    app.devices.cpu_chart = next.get();

    two_columns(
        ui,
        |ui, w| {
            widgets::card(ui, p, w, |ui| {
                widgets::section_title(ui, p, "Threads");
                ui.add_space(12.0);
                // Compact grid of per-thread meters, never a second chart.
                let cols = if c.cores.len() > 16 { 4 } else { 2 };
                let col_w = (ui.available_width() - (cols as f32 - 1.0) * 16.0) / cols as f32;
                for chunk in c.cores.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        for (j, v) in chunk.iter().enumerate() {
                            let idx = c.cores.iter().position(|x| std::ptr::eq(x, v)).unwrap_or(j);
                            let (rect, _) = ui.allocate_exact_size(vec2(col_w, 24.0), Sense::hover());
                            ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, format!("{}", idx + 1), theme::mono(11.5), p.muted);
                            ui.painter().text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, fmt::pct(*v), theme::mono(11.5), p.text2);
                            let bar = Rect::from_min_max(pos2(rect.left() + 24.0, rect.center().y - 2.0), pos2(rect.right() - 40.0, rect.center().y + 2.0));
                            widgets::paint_meter(ui, p, bar, v / 100.0, p.cpu);
                        }
                    });
                }
            });
        },
        |ui, w| {
            widgets::card(ui, p, w, |ui| {
                widgets::section_title(ui, p, "Sensors");
                ui.add_space(12.0);
                if c.temp.is_none() && c.temps.is_empty() {
                    widgets::quiet(ui, p, "No temperature readings yet");
                }
                if let Some(t) = c.temp {
                    meter_row(ui, p, "Package", t / 100.0, &fmt::temp(t), p.warning);
                }
                for (name, t) in &c.temps {
                    meter_row(ui, p, name, t / 100.0, &fmt::temp(*t), p.warning);
                }
                ui.add_space(16.0);
                kv(ui, p, "Threads", &fmt::count(s.threads as u64));
                kv(ui, p, "Handles", &fmt::count(s.handles as u64));
                kv(ui, p, "Uptime", &fmt::uptime(s.uptime));
            });
        },
    );
}

pub fn gpu(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot, i: usize) {
    let Some(g) = s.gpus.get(i) else { return };
    page_header(ui, p, "GPU", Some(g.info.vendor), &g.info.name);
    let vram = if g.info.dedicated > 0 { Some(format!("of {}", fmt::bytes(g.info.dedicated))) } else { None };
    stat_strip(
        ui,
        p,
        &[
            ("Load", fmt::pct(g.load), g.engines.first().map(|e| format!("{} engine", e.0))),
            ("Temperature", g.perf.temperature.map_or("n/a".into(), fmt::temp), g.perf.fan_rpm.map(|f| format!("fan {f} rpm"))),
            ("Video memory", fmt::bytes(g.dedicated_used), vram),
            ("Power", g.perf.power_percent.map_or("n/a".into(), |w| format!("{w:.0}%")), Some("of board limit".into())),
        ],
    );
    chart_card(ui, p, "Load", |_| {}, &[Line { values: &g.hist.0, color: p.gpu, lead: true }], 100.0, &|v| format!("{v:.0}%"));
    two_columns(
        ui,
        |ui, w| {
            widgets::card(ui, p, w, |ui| {
                widgets::section_title(ui, p, "Engines");
                ui.add_space(12.0);
                // The main engines always, the rest only while they work.
                const MAIN: [&str; 4] = ["3D", "Copy", "VideoDecode", "VideoEncode"];
                let shown: Vec<&(String, f32)> = g.engines.iter().filter(|(n, v)| MAIN.contains(&n.as_str()) || *v >= 0.5).take(8).collect();
                if shown.is_empty() {
                    widgets::quiet(ui, p, "No engine counters for this adapter");
                }
                for (name, v) in shown {
                    meter_row(ui, p, name, v / 100.0, &fmt::pct(*v), p.gpu);
                }
            });
        },
        |ui, w| {
            widgets::card(ui, p, w, |ui| {
                widgets::section_title(ui, p, "Details");
                ui.add_space(12.0);
                kv(ui, p, "Dedicated memory", &format!("{} / {}", fmt::bytes(g.dedicated_used), fmt::bytes(g.info.dedicated)));
                kv(ui, p, "Shared memory", &format!("{} / {}", fmt::bytes(g.shared_used), fmt::bytes(g.info.shared)));
                if let Some(m) = g.perf.clock_mhz {
                    kv(ui, p, "Core clock", &fmt::clock(m));
                }
                if let Some(m) = g.perf.memory_clock_mhz {
                    kv(ui, p, "Memory clock", &fmt::clock(m));
                }
                if let Some(f) = g.perf.fan_rpm {
                    kv(ui, p, "Fan", &format!("{f} rpm"));
                }
            });
        },
    );
}

pub fn memory(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    let m = &s.memory;
    let kind = s.hw.modules.first().map(|x| format!(" {} {} MT/s", x.kind, x.speed)).unwrap_or_default();
    let vendor = s.hw.modules.first().map(|x| x.vendor);
    page_header(ui, p, "Memory", vendor, &format!("{}{}", fmt::bytes(m.total), kind));
    let pct = if m.total > 0 { m.used as f32 / m.total as f32 * 100.0 } else { 0.0 };
    stat_strip(
        ui,
        p,
        &[
            ("In use", fmt::bytes(m.used), Some(fmt::pct(pct))),
            ("Available", fmt::bytes(m.available), None),
            ("Committed", fmt::bytes(m.commit), Some(format!("of {}", fmt::bytes(m.commit_limit)))),
            ("Cached", fmt::bytes(m.cached), None),
        ],
    );
    chart_card(ui, p, "Usage", |_| {}, &[Line { values: &m.hist.0, color: p.memory, lead: true }], 100.0, &|v| format!("{v:.0}%"));

    let w = ui.available_width();
    widgets::card(ui, p, w, |ui| {
        widgets::section_title(ui, p, "Modules");
        ui.add_space(12.0);
        if s.hw.modules.is_empty() {
            widgets::quiet(ui, p, "The firmware lists no memory modules");
        }
        for module in &s.hw.modules {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            let painter = ui.painter();
            logos::paint_right(ui, rect.left() + 56.0, rect.center().y, 26.0, module.vendor, p.text2);
            painter.text(pos2(rect.left() + 76.0, rect.center().y), Align2::LEFT_CENTER, &module.part, theme::body(14.0), p.text);
            painter.text(pos2(rect.left() + 300.0, rect.center().y), Align2::LEFT_CENTER, &module.slot, theme::mono(12.0), p.muted);
            painter.text(
                pos2(rect.right(), rect.center().y),
                Align2::RIGHT_CENTER,
                format!("{}  {}  {} MT/s", fmt::bytes(module.size), module.kind, module.speed),
                theme::mono(12.5),
                p.text,
            );
            painter.line_segment([pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())], p.line());
        }
    });
}

pub fn disk(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot, i: usize) {
    let Some(d) = s.disks.get(i) else { return };
    let kind = if d.info.ssd { "SSD" } else { "HDD" };
    page_header(ui, p, "Disk", Some(d.info.vendor), &format!("{}, {} {}, {}", d.info.model, d.info.bus, kind, fmt::bytes(d.info.size)));
    stat_strip(
        ui,
        p,
        &[
            ("Active time", fmt::pct(d.active), Some(format!("{:.1} ms response", d.latency_ms))),
            ("Read", fmt::rate(d.read), None),
            ("Write", fmt::rate(d.write), None),
            ("Temperature", d.temp.map_or("n/a".into(), fmt::temp), None),
        ],
    );
    chart_card(ui, p, "Active time", |_| {}, &[Line { values: &d.hist.0, color: p.disk, lead: true }], 100.0, &|v| format!("{v:.0}%"));
    let w = ui.available_width();
    widgets::card(ui, p, w, |ui| {
        widgets::section_title(ui, p, "Volumes");
        ui.add_space(12.0);
        if d.info.volumes.is_empty() {
            widgets::quiet(ui, p, "No drive letters on this disk");
        }
        for v in &d.info.volumes {
            let used = v.total.saturating_sub(v.free);
            let frac = if v.total > 0 { used as f32 / v.total as f32 } else { 0.0 };
            let label = if v.label.is_empty() { format!("{}:", v.letter) } else { format!("{}:  {}", v.letter, v.label) };
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            ui.painter().text(pos2(rect.left(), rect.top() + 14.0), Align2::LEFT_CENTER, label, theme::body(14.0), p.text);
            ui.painter().text(
                pos2(rect.right(), rect.top() + 14.0),
                Align2::RIGHT_CENTER,
                format!("{} free of {}", fmt::bytes(v.free), fmt::bytes(v.total)),
                theme::mono(12.5),
                p.text2,
            );
            let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 32.0), vec2(rect.width(), 6.0));
            let color = if frac > 0.9 { p.negative } else { p.disk };
            widgets::paint_meter(ui, p, bar, frac, color);
        }
    });
}

pub fn net(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot, i: usize) {
    let Some(n) = s.nets.get(i) else { return };
    let title = if n.wifi { "Wi-Fi" } else { "Ethernet" };
    let vendor = match n.vendor {
        Vendor::Unknown => None,
        v => Some(v),
    };
    page_header(ui, p, title, vendor, &n.description);
    stat_strip(
        ui,
        p,
        &[
            ("Download", fmt::bits(n.rx), None),
            ("Upload", fmt::bits(n.tx), None),
            ("Link speed", fmt::link(n.link_bps), None),
            ("IPv4", n.ip.clone().unwrap_or_else(|| "n/a".into()), Some(n.name.clone())),
        ],
    );
    let peak = n.rx_hist.0.iter().chain(&n.tx_hist.0).copied().fold(0.0, f32::max);
    let max = widgets::nice_max(peak * 8.0, 1_000_000.0) / 8.0;
    chart_card(
        ui,
        p,
        "Throughput",
        |ui| {
            legend(ui, p, "Upload", p.net_up);
            legend(ui, p, "Download", p.net);
        },
        &[Line { values: &n.rx_hist.0, color: p.net, lead: true }, Line { values: &n.tx_hist.0, color: p.net_up, lead: false }],
        max,
        &|v| fmt::bits(v as f64),
    );
}

fn legend(ui: &mut Ui, p: &Palette, text: &str, color: Color32) {
    ui.label(egui::RichText::new(text).font(theme::body(13.0)).color(p.text2));
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().rect_filled(r.shrink(1.0), 2, color);
    ui.add_space(8.0);
}
