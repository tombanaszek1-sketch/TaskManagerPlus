#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod demo;
mod engine;
mod history;
mod settings;
mod sys;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let settings = settings::Settings::load();
    let engine = if std::env::args().any(|a| a == "--demo") {
        engine::Engine::start_demo()
    } else {
        engine::Engine::start(std::time::Duration::from_millis(settings.interval_ms), settings.auto_driver)
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Task Manager+")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([980.0, 620.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ui::APP_ICON) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Glow, ..Default::default() };
    let result = eframe::run_native("Task Manager+", options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, engine, settings)))));
    // The kernel trace session outlives the process unless it is stopped explicitly.
    sys::etw::stop_session();
    sys::fps::stop_session();
    result
}
