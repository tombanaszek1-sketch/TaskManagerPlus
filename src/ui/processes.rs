use super::theme::{self, Palette};
use super::{App, fmt, icons, widgets};
use crate::engine::{AppGroup, Category, Member, Snapshot};
use crate::sys::process;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Cpu,
    Memory,
    Gpu,
    Io,
    Disk,
    Net,
}

pub struct State {
    pub search: String,
    pub filter: usize,
    pub sort: Sort,
    pub descending: bool,
    pub expanded: HashSet<u32>,
    pub selected: Option<u32>,
    pub confirm: Option<(u32, String, bool)>,
    pub notice: Option<String>,
    pub order: super::stable::StableOrder,
}

impl Default for State {
    fn default() -> Self {
        State {
            search: String::new(),
            filter: 0,
            sort: Sort::Cpu,
            descending: true,
            expanded: HashSet::new(),
            selected: None,
            confirm: None,
            notice: None,
            order: Default::default(),
        }
    }
}

const ROW: f32 = 36.0;
const COLS_IO: [(Sort, &str, f32); 4] = [(Sort::Cpu, "CPU", 84.0), (Sort::Memory, "Memory", 104.0), (Sort::Gpu, "GPU", 76.0), (Sort::Io, "I/O", 104.0)];
const COLS_TRACED: [(Sort, &str, f32); 5] =
    [(Sort::Cpu, "CPU", 84.0), (Sort::Memory, "Memory", 104.0), (Sort::Gpu, "GPU", 76.0), (Sort::Disk, "Disk", 104.0), (Sort::Net, "Network", 112.0)];

/// With the kernel trace running, disk and network are real per-process values; otherwise one I/O column.
fn cols(tracing: bool) -> &'static [(Sort, &'static str, f32)] {
    if tracing { &COLS_TRACED } else { &COLS_IO }
}

struct Vals {
    cpu: f32,
    memory: u64,
    gpu: f32,
    io: f64,
    disk: f64,
    net: f64,
}

impl Vals {
    /// Group rows show smoothed values so the numbers settle instead of flickering.
    fn of_group(g: &AppGroup, s: &super::stable::Smooth) -> Vals {
        Vals { cpu: s.cpu as f32, memory: g.memory, gpu: s.gpu as f32, io: s.io, disk: s.disk, net: s.net }
    }
    fn of_member(m: &Member) -> Vals {
        Vals { cpu: m.cpu, memory: m.memory, gpu: m.gpu, io: m.io, disk: m.disk, net: m.net }
    }
}

enum Row<'a> {
    Section(&'static str, usize),
    Group(&'a AppGroup),
    Member(&'a AppGroup, &'a Member),
}

pub fn show(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    let selected = app.procs.selected.and_then(|r| s.apps.iter().find(|a| a.root == r));
    if selected.is_none() {
        app.procs.selected = None;
    }
    if let Some(group) = selected {
        egui::Panel::right("process-detail")
            .exact_size(340.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.card).stroke(p.line()).inner_margin(egui::Margin::same(24)))
            .show(ui, |ui| detail(app, ui, p, group));
    }

    egui::CentralPanel::no_frame()
        .frame(egui::Frame::new().inner_margin(egui::Margin { left: 32, right: 24, top: 28, bottom: 0 }))
        .show(ui, |ui| list(app, ui, p, s));

    confirm_dialog(app, ui, p);
}

fn list(app: &mut App, ui: &mut Ui, p: &Palette, s: &Snapshot) {
    let st = &mut app.procs;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Processes").font(theme::strong(28.0)).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let search = egui::TextEdit::singleline(&mut st.search)
                .hint_text(egui::RichText::new("Search").color(p.muted))
                .desired_width(220.0)
                .margin(egui::Margin { left: 32, right: 10, top: 7, bottom: 7 })
                .font(theme::body(14.0));
            let r = ui.add(search);
            widgets::glyph(ui, pos2(r.rect.left() + 16.0, r.rect.center().y), icons::SEARCH, 15.0, p.muted);
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
                r.request_focus();
            }
            ui.add_space(8.0);
            if let Some(i) = widgets::segmented(ui, p, &["All", "Apps", "Background", "Windows"], st.filter) {
                st.filter = i;
            }
        });
    });
    ui.add_space(4.0);
    let apps = s.apps.iter().filter(|a| a.category == Category::App).count();
    widgets::quiet(ui, p, format!("{} apps, {} processes, {} threads", apps, fmt::count(s.processes as u64), fmt::count(s.threads as u64)));
    ui.add_space(20.0);

    // Filter and sort
    let needle = st.search.trim().to_lowercase();
    let mut groups: Vec<&AppGroup> = s
        .apps
        .iter()
        .filter(|a| a.root != 0)
        .filter(|a| match st.filter {
            1 => a.category == Category::App,
            2 => a.category == Category::Background,
            3 => a.category == Category::Windows,
            _ => true,
        })
        .filter(|a| {
            needle.is_empty()
                || a.name.to_lowercase().contains(&needle)
                || a.exe.to_lowercase().contains(&needle)
                || a.members.iter().any(|m| m.name.to_lowercase().contains(&needle) || m.pid.to_string() == needle)
        })
        .collect();
    let (sort, desc) = (st.sort, st.descending);
    let smooth = &app.smooth;
    let key = |g: &AppGroup| -> f64 {
        let v = smooth.get(g);
        match sort {
            Sort::Name => 0.0,
            Sort::Cpu => v.cpu,
            Sort::Memory => g.memory as f64,
            Sort::Gpu => v.gpu,
            Sort::Io => v.io,
            Sort::Disk => v.disk,
            Sort::Net => v.net,
        }
    };
    if sort != Sort::Name && desc {
        // Busiest first, but rows only overtake with a clear lead and at most every 2 s.
        let reset = format!("{}|{}|{needle}", sort as u8, st.filter);
        let min_delta = match sort {
            Sort::Cpu | Sort::Gpu => 0.5,
            Sort::Memory => 32.0 * 1048576.0,
            _ => 64.0 * 1024.0,
        };
        groups = st.order.apply(groups, key, &reset, 0.25, min_delta, std::time::Duration::from_secs(2));
    } else {
        groups.sort_by(|a, b| {
            let o = if sort == Sort::Name { a.name.to_lowercase().cmp(&b.name.to_lowercase()) } else { key(a).total_cmp(&key(b)) };
            let o = if desc { o.reverse() } else { o };
            o.then_with(|| a.root.cmp(&b.root))
        });
    }

    let mut rows: Vec<Row> = Vec::with_capacity(groups.len() + 8);
    let sectioned = st.filter == 0 && needle.is_empty();
    for (cat, title) in [(Category::App, "Apps"), (Category::Background, "Background"), (Category::Windows, "Windows")] {
        let in_cat: Vec<&&AppGroup> = groups.iter().filter(|g| !sectioned || g.category == cat).collect();
        if sectioned && !in_cat.is_empty() {
            rows.push(Row::Section(title, in_cat.len()));
        }
        for g in in_cat {
            rows.push(Row::Group(g));
            if g.members.len() > 1 && (st.expanded.contains(&g.root) || !needle.is_empty()) {
                rows.extend(g.members.iter().map(|m| Row::Member(g, m)));
            }
        }
        if !sectioned {
            break;
        }
    }

    // Header
    let (hrect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let name_resp = ui.interact(Rect::from_min_max(hrect.min, pos2(hrect.left() + 200.0, hrect.bottom())), ui.id().with("h-name"), Sense::click());
    header_cell(ui, p, pos2(hrect.left() + 44.0, hrect.center().y), Align2::LEFT_CENTER, "Name", st.sort == Sort::Name, st.descending);
    if name_resp.clicked() {
        toggle_sort(st, Sort::Name);
    }
    let mut x = hrect.right() - 8.0;
    for (key, label, w) in cols(s.tracing).iter().rev() {
        let r = Rect::from_min_max(pos2(x - w, hrect.top()), pos2(x, hrect.bottom()));
        let resp = ui.interact(r, ui.id().with(("h", *label)), Sense::click());
        header_cell(ui, p, pos2(x - 4.0, hrect.center().y), Align2::RIGHT_CENTER, label, st.sort == *key, st.descending);
        if resp.clicked() {
            toggle_sort(st, *key);
        }
        x -= w;
    }
    ui.painter().line_segment([pos2(hrect.left(), hrect.bottom()), pos2(hrect.right(), hrect.bottom())], p.line());

    if rows.is_empty() {
        ui.add_space(24.0);
        widgets::quiet(ui, p, "Nothing matches the search");
        return;
    }

    let total = rows.len();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, total, |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for row in &rows[range] {
            match row {
                Row::Section(t, n) => section_row(ui, p, t, *n),
                Row::Group(g) => group_row(app, ui, p, g),
                Row::Member(g, m) => member_row(app, ui, p, g, m),
            }
        }
    });
}

fn toggle_sort(st: &mut State, key: Sort) {
    if st.sort == key {
        st.descending = !st.descending;
    } else {
        st.sort = key;
        st.descending = key != Sort::Name;
    }
}

fn header_cell(ui: &Ui, p: &Palette, pos: egui::Pos2, align: Align2, label: &str, active: bool, desc: bool) {
    let color = if active { p.text } else { p.text2 };
    let r = ui.painter().text(pos, align, label, theme::body(13.0), color);
    if active {
        let arrow = if desc { icons::ARROW_DOWN } else { icons::ARROW_UP };
        let x = if align == Align2::RIGHT_CENTER { r.left() - 9.0 } else { r.right() + 9.0 };
        widgets::glyph(ui, pos2(x, pos.y), arrow, 12.0, p.text2);
    }
}

fn section_row(ui: &mut Ui, p: &Palette, title: &str, n: usize) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let r = ui.painter().text(pos2(rect.left() + 8.0, rect.bottom() - 10.0), Align2::LEFT_BOTTOM, title, theme::strong(13.0), p.text);
    ui.painter().text(pos2(r.right() + 8.0, rect.bottom() - 10.0), Align2::LEFT_BOTTOM, n.to_string(), theme::mono(12.0), p.muted);
}

/// Value cell with a background that deepens with load, in the column's resource hue.
fn value_cells(ui: &Ui, p: &Palette, rect: Rect, v: &Vals, total_mem: u64, tracing: bool, dim: bool) {
    let mut x = rect.right() - 8.0;
    // Only values worth a look get a tint: from a threshold up to "full" the tint deepens.
    let heat = |v: f32, from: f32, full: f32| if v < from { None } else { Some(((v - from) / (full - from)).clamp(0.0, 1.0)) };
    let mem_share = if total_mem > 0 { v.memory as f32 / total_mem as f32 } else { 0.0 };
    let mb = |b: f64| (b / 1048576.0) as f32;
    let cells: Vec<(String, Option<f32>, Color32, f32)> = cols(tracing)
        .iter()
        .map(|(key, _, w)| match key {
            Sort::Cpu => (fmt::pct1(v.cpu), heat(v.cpu, 5.0, 50.0), p.cpu, *w),
            Sort::Memory => (fmt::bytes(v.memory), heat(mem_share, 0.04, 0.25), p.memory, *w),
            Sort::Gpu => (fmt::pct1(v.gpu), heat(v.gpu, 5.0, 60.0), p.gpu, *w),
            Sort::Disk => (fmt::rate(v.disk), heat(mb(v.disk), 1.0, 100.0), p.disk, *w),
            Sort::Net => (fmt::bits(v.net), heat(mb(v.net), 0.1, 10.0), p.net, *w),
            _ => (fmt::rate(v.io), heat(mb(v.io), 1.0, 100.0), p.disk, *w),
        })
        .collect();
    for (text, heat, color, w) in cells.iter().rev() {
        let cell = Rect::from_min_max(pos2(x - w, rect.top() + 3.0), pos2(x, rect.bottom() - 3.0));
        if let Some(h) = heat {
            ui.painter().rect_filled(cell.shrink2(vec2(2.0, 0.0)), 6, color.gamma_multiply(0.10 + h * 0.28));
        }
        let ink = if dim { p.text2 } else { p.text };
        ui.painter().text(pos2(x - 10.0, rect.center().y), Align2::RIGHT_CENTER, text, theme::mono(12.5), ink);
        x -= w;
    }
}

fn values_width(tracing: bool) -> f32 {
    cols(tracing).iter().map(|c| c.2).sum::<f32>() + 8.0
}

fn tracing(app: &App) -> bool {
    app.snap.as_ref().is_some_and(|s| s.tracing)
}

fn group_row(app: &mut App, ui: &mut Ui, p: &Palette, g: &AppGroup) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let selected = app.procs.selected == Some(g.root);
    widgets::row_surface(ui, p, rect, selected, resp.hovered());
    let expandable = g.members.len() > 1;
    let expanded = app.procs.expanded.contains(&g.root);
    if expandable {
        let cr = Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(20.0, 20.0));
        let chevron = if expanded { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
        widgets::glyph(ui, cr.center(), chevron, 14.0, p.muted);
        if ui.interact(cr, ui.id().with(("exp", g.root)), Sense::click()).clicked() {
            if expanded {
                app.procs.expanded.remove(&g.root);
            } else {
                app.procs.expanded.insert(g.root);
            }
        }
    }
    let ir = Rect::from_center_size(pos2(rect.left() + 44.0, rect.center().y), vec2(18.0, 18.0));
    let tex = app.icon(ui.ctx(), g.path.as_deref());
    super::app_icon(ui, p, ir, tex.as_ref(), &g.name);
    let name_w = rect.width() - values_width(tracing(app)) - 80.0;
    let name_end = {
        let galley = ui.painter().layout_no_wrap(g.name.clone(), theme::body(14.0), p.text);
        (rect.left() + 62.0 + galley.size().x.min(name_w)).min(rect.left() + 62.0 + name_w)
    };
    widgets::text_fit(ui, pos2(rect.left() + 62.0, rect.center().y), &g.name, theme::body(14.0), p.text, name_w);
    if expandable && name_end + 40.0 < rect.right() - values_width(tracing(app)) {
        ui.painter().text(pos2(name_end + 8.0, rect.center().y), Align2::LEFT_CENTER, g.members.len().to_string(), theme::mono(12.0), p.muted);
    }
    value_cells(ui, p, rect, &Vals::of_group(g, &app.smooth.get(g)), total_memory(app), tracing(app), false);

    if resp.clicked() {
        app.procs.selected = if selected { None } else { Some(g.root) };
    }
    if resp.double_clicked() && expandable {
        if expanded {
            app.procs.expanded.remove(&g.root);
        } else {
            app.procs.expanded.insert(g.root);
        }
    }
    resp.context_menu(|ui| context_menu(app, ui, p, g.root, &g.name, g.path.as_deref(), g.members.len() > 1));
}

fn member_row(app: &mut App, ui: &mut Ui, p: &Palette, g: &AppGroup, m: &Member) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    widgets::row_surface(ui, p, rect, false, resp.hovered());
    ui.painter().line_segment(
        [pos2(rect.left() + 44.0, rect.top()), pos2(rect.left() + 44.0, rect.bottom())],
        Stroke::new(1.0, p.text.gamma_multiply(0.10)),
    );
    let label = format!("{}  {}", m.name, m.pid);
    widgets::text_fit(ui, pos2(rect.left() + 62.0, rect.center().y), &label, theme::body(13.0), p.text2, rect.width() - values_width(tracing(app)) - 80.0);
    value_cells(ui, p, rect, &Vals::of_member(m), total_memory(app), tracing(app), true);
    if resp.clicked() {
        app.procs.selected = Some(g.root);
    }
    resp.context_menu(|ui| context_menu(app, ui, p, m.pid, &m.name, None, false));
}

fn total_memory(app: &App) -> u64 {
    app.snap.as_ref().map_or(0, |s| s.memory.total)
}

fn context_menu(app: &mut App, ui: &mut Ui, _p: &Palette, pid: u32, name: &str, path: Option<&str>, tree: bool) {
    if ui.button("End task").clicked() {
        app.procs.confirm = Some((pid, name.to_string(), tree));
        ui.close();
    }
    if let Some(path) = path
        && ui.button("Open file location").clicked()
    {
        process::open_location(path);
        ui.close();
    }
    if ui.button("Copy name").clicked() {
        ui.ctx().copy_text(name.to_string());
        ui.close();
    }
}

fn detail(app: &mut App, ui: &mut Ui, p: &Palette, g: &AppGroup) {
    ui.horizontal(|ui| {
        if let Some(t) = app.icon(ui.ctx(), g.path.as_deref()) {
            ui.add(egui::Image::new(&t).fit_to_exact_size(vec2(32.0, 32.0)));
            ui.add_space(4.0);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(egui::RichText::new(&g.name).font(theme::strong(17.0)).color(p.text));
            widgets::meta(ui, p, &g.exe);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if widgets::icon_button(ui, p, icons::X, "Close").clicked() {
                app.procs.selected = None;
            }
        });
    });
    ui.add_space(20.0);

    let grid = |ui: &mut Ui, items: &[(&str, String)]| {
        for (k, v) in items {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, *k, theme::body(13.0), p.text2);
            ui.painter().text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, v, theme::mono(12.5), p.text);
        }
    };
    let mut rows = vec![("CPU", fmt::pct1(g.cpu)), ("Memory", fmt::bytes(g.memory)), ("GPU", fmt::pct1(g.gpu))];
    if tracing(app) {
        rows.push(("Disk", fmt::rate(g.disk)));
        rows.push(("Network", fmt::bits(g.net)));
    } else {
        rows.push(("I/O", fmt::rate(g.io)));
    }
    rows.extend([
        ("Processes", g.members.len().to_string()),
        ("Threads", fmt::count(g.threads as u64)),
        ("Handles", fmt::count(g.handles as u64)),
    ]);
    grid(ui, &rows);
    ui.add_space(16.0);
    if let Some(c) = &g.company {
        widgets::meta(ui, p, c);
    }
    if let Some(path) = &g.path {
        ui.add(egui::Label::new(egui::RichText::new(path).font(theme::mono(12.0)).color(p.muted)).wrap());
    }
    ui.add_space(20.0);

    ui.horizontal_wrapped(|ui| {
        if widgets::button(ui, p, Some(icons::SQUARE_X), "End task", true).clicked() {
            app.procs.confirm = Some((g.root, g.name.clone(), g.members.len() > 1));
        }
        if let Some(path) = &g.path
            && widgets::button(ui, p, Some(icons::FOLDER_OPEN), "Open location", false).clicked()
        {
            process::open_location(path);
        }
    });
    ui.add_space(20.0);

    // Priority applies to every process in the group.
    ui.label(egui::RichText::new("Priority").font(theme::body(13.0)).color(p.text2));
    ui.add_space(6.0);
    const CLASSES: [(u32, &str); 4] = [(0x40, "Low"), (0x20, "Normal"), (0x8000, "Above"), (0x80, "High")];
    let current = process::priority(g.root).and_then(|c| CLASSES.iter().position(|x| x.0 == c));
    let labels: Vec<&str> = CLASSES.iter().map(|c| c.1).collect();
    if let Some(i) = widgets::segmented(ui, p, &labels, current.unwrap_or(usize::MAX)) {
        let ok = g.members.iter().all(|m| process::set_priority(m.pid, CLASSES[i].0));
        app.procs.notice = (!ok).then(|| "Some processes refused the priority change".to_string());
    }
    if let Some(n) = &app.procs.notice {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(n).font(theme::body(13.0)).color(p.warning));
    }

    if g.members.len() > 1 {
        ui.add_space(24.0);
        ui.label(egui::RichText::new("Processes in this app").font(theme::body(13.0)).color(p.text2));
        ui.add_space(6.0);
        egui::ScrollArea::vertical().max_height(ui.available_height()).show(ui, |ui| {
            for m in &g.members {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                widgets::text_fit(ui, pos2(rect.left(), rect.center().y), &m.name, theme::body(13.0), p.text, rect.width() - 140.0);
                ui.painter().text(pos2(rect.right() - 70.0, rect.center().y), Align2::RIGHT_CENTER, m.pid.to_string(), theme::mono(12.0), p.muted);
                ui.painter().text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, fmt::bytes(m.memory), theme::mono(12.0), p.text2);
            }
        });
    }
}

fn confirm_dialog(app: &mut App, ui: &mut Ui, p: &Palette) {
    let Some((pid, name, tree)) = app.procs.confirm.clone() else { return };
    let group = app.snap.as_ref().and_then(|s| s.apps.iter().find(|a| a.root == pid).cloned());
    let critical = group.as_ref().is_some_and(|g| g.critical);
    let modal = egui::Modal::new(egui::Id::new("confirm-kill")).frame(widgets::card_frame(p).inner_margin(24)).show(ui.ctx(), |ui| {
        ui.set_width(380.0);
        ui.label(egui::RichText::new(format!("End {name}")).font(theme::strong(17.0)).color(p.text));
        ui.add_space(8.0);
        let body = if critical {
            "This process belongs to Windows. Ending it can log you out or restart the PC."
        } else if tree {
            "All of its processes close. Unsaved work in them is lost."
        } else {
            "The process closes right away. Unsaved work in it is lost."
        };
        ui.label(egui::RichText::new(body).font(theme::body(14.0)).color(if critical { p.warning } else { p.text2 }));
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            if widgets::button(ui, p, None, "End task", true).clicked() {
                let pids: Vec<u32> = match &group {
                    Some(g) if tree => g.members.iter().map(|m| m.pid).collect(),
                    _ => vec![pid],
                };
                let failed = pids.iter().filter(|pid| !process::kill(**pid)).count();
                app.procs.notice = (failed > 0).then(|| format!("{failed} process(es) could not be ended. Run as administrator to end protected ones."));
                app.procs.confirm = None;
                if failed == 0 {
                    app.procs.selected = None;
                }
            }
            if widgets::button(ui, p, None, "Cancel", false).clicked() {
                app.procs.confirm = None;
            }
        });
    });
    if modal.should_close() {
        app.procs.confirm = None;
    }
}
