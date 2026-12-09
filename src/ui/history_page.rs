use super::theme::{self, Palette};
use super::widgets::{self, Line};
use super::{App, fmt, icons, page_header};
use crate::history::{self, Minute, TopApp};
use eframe::egui::{self, Align2, Sense, Ui, pos2, vec2};

const RANGES: [(&str, i64); 4] = [("1 hour", 3600), ("24 hours", 86400), ("7 days", 7 * 86400), ("30 days", 30 * 86400)];

#[derive(Default)]
pub struct State {
    range: usize,
    loaded: Option<(usize, i64, Vec<Minute>, Vec<TopApp>)>,
    notice: Option<String>,
}

pub fn show(app: &mut App, ui: &mut Ui, p: &Palette) {
    let st = &mut app.history;
    let now = history::now();
    // Reload when the range changes or once a minute, never every frame.
    let stale = st.loaded.as_ref().is_none_or(|(r, at, _, _)| *r != st.range || now - at >= 60);
    if stale {
        let from = now - RANGES[st.range].1;
        st.loaded = Some((st.range, now, history::range(from, 240), history::heaviest(from, 8)));
    }
    let Some((_, _, minutes, top)) = &st.loaded else { return };

    page_header(ui, p, "History", None, "Minute averages, kept for 30 days on this PC");
    ui.horizontal(|ui| {
        if let Some(i) = widgets::segmented(ui, p, &RANGES.map(|r| r.0), st.range) {
            st.range = i;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(ui, p, Some(icons::COPY), "Export CSV", false).clicked() {
                st.notice = Some(match history::export_csv(now - RANGES[st.range].1) {
                    Ok(path) => {
                        crate::sys::process::open_location(&path.to_string_lossy());
                        format!("Saved {}", path.display())
                    }
                    Err(e) => format!("Export failed: {e}"),
                });
            }
        });
    });
    if let Some(n) = &st.notice {
        ui.add_space(8.0);
        widgets::meta(ui, p, n);
    }
    ui.add_space(16.0);

    let w = ui.available_width();
    if minutes.len() < 2 {
        widgets::card(ui, p, w, |ui| {
            widgets::quiet(ui, p, "The first minutes are being recorded. Come back in a few minutes.");
        });
        return;
    }

    let avg = |f: fn(&Minute) -> f32| minutes.iter().map(f).sum::<f32>() / minutes.len() as f32;
    let peak = |f: fn(&Minute) -> f32| minutes.iter().map(f).fold(0.0, f32::max);
    let cw = ((w - 48.0) / 4.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let temps: Vec<f32> = minutes.iter().filter_map(|m| m.cpu_temp).collect();
        let temp = temps.iter().copied().fold(f32::NAN, f32::max);
        for (label, value, sub) in [
            ("CPU average", fmt::pct(avg(|m| m.cpu)), format!("peak {}", fmt::pct(peak(|m| m.cpu)))),
            ("GPU average", fmt::pct(avg(|m| m.gpu)), format!("peak {}", fmt::pct(peak(|m| m.gpu)))),
            ("Memory average", fmt::pct(avg(|m| m.memory)), format!("peak {}", fmt::pct(peak(|m| m.memory)))),
            ("Hottest CPU", if temp.is_nan() { "n/a".into() } else { fmt::temp(temp) }, "minute average".into()),
        ] {
            widgets::card(ui, p, cw, |ui| widgets::stat(ui, p, label, &value, Some(&sub), None));
        }
    });
    ui.add_space(16.0);

    let cpu: Vec<f32> = minutes.iter().map(|m| m.cpu).collect();
    let gpu: Vec<f32> = minutes.iter().map(|m| m.gpu).collect();
    let mem: Vec<f32> = minutes.iter().map(|m| m.memory).collect();
    // Label the left edge with the oldest minute actually shown, not the requested range.
    let age = now - minutes.first().map_or(now, |m| m.ts);
    let left = if age < 3600 {
        format!("{} min ago", age / 60)
    } else if age < 2 * 86400 {
        format!("{} h ago", age / 3600)
    } else {
        format!("{} days ago", age / 86400)
    };
    widgets::card(ui, p, w, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(ui, p, "Load");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (t, c) in [("Memory", p.memory), ("GPU", p.gpu), ("CPU", p.cpu)] {
                    ui.label(egui::RichText::new(t).font(theme::body(13.0)).color(p.text2));
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    ui.painter().rect_filled(r.shrink(1.0), 2, c);
                    ui.add_space(8.0);
                }
            });
        });
        ui.add_space(12.0);
        let lines = [
            Line { values: &cpu, color: p.cpu, lead: true },
            Line { values: &gpu, color: p.gpu, lead: false },
            Line { values: &mem, color: p.memory, lead: false },
        ];
        let width = ui.available_width();
        widgets::chart_with(ui, p, vec2(width, 320.0), &lines, 100.0, cpu.len(), &|v| format!("{v:.0}%"), (&left, "now"));
    });
    ui.add_space(16.0);

    widgets::card(ui, p, w, |ui| {
        widgets::section_title(ui, p, "Apps that used the most CPU");
        ui.add_space(8.0);
        if top.is_empty() {
            widgets::quiet(ui, p, "Nothing recorded in this period");
        }
        let max = top.first().map_or(1.0, |t| t.cpu).max(0.01);
        for t in top {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            widgets::text_fit(ui, pos2(rect.left(), rect.center().y - 3.0), &t.name, theme::body(14.0), p.text, rect.width() * 0.5);
            ui.painter().text(
                pos2(rect.right(), rect.center().y - 3.0),
                Align2::RIGHT_CENTER,
                format!("{} CPU   up to {}", fmt::pct1(t.cpu), fmt::bytes(t.memory)),
                theme::mono(12.5),
                p.text2,
            );
            let bar = egui::Rect::from_min_size(pos2(rect.left(), rect.bottom() - 6.0), vec2(rect.width(), 2.0));
            widgets::paint_meter(ui, p, bar, t.cpu / max, p.cpu.gamma_multiply(0.7));
        }
    });
}
