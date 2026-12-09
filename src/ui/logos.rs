//! Vendor marks (simple-icons, CC0; the marks remain trademarks of their owners), drawn in one ink color.

use crate::sys::hw::Vendor;
use eframe::egui::{self, Color32, Rect, Ui, pos2, vec2};

macro_rules! logo {
    ($file:literal) => {
        (concat!("bytes://logo/", $file), include_str!(concat!("../../assets/logos/", $file)))
    };
}

fn source(v: Vendor) -> Option<(&'static str, &'static str)> {
    Some(match v {
        Vendor::Nvidia => logo!("nvidia.svg"),
        Vendor::Intel => logo!("intel.svg"),
        Vendor::Amd => logo!("amd.svg"),
        Vendor::Samsung => logo!("samsung.svg"),
        Vendor::Kingston => logo!("kingstontechnology.svg"),
        Vendor::Corsair => logo!("corsair.svg"),
        Vendor::Seagate => logo!("seagate.svg"),
        Vendor::Toshiba => logo!("toshiba.svg"),
        Vendor::Asus => logo!("asus.svg"),
        Vendor::Rog => logo!("republicofgamers.svg"),
        Vendor::Msi => logo!("msi.svg"),
        Vendor::TpLink => logo!("tplink.svg"),
        Vendor::Qualcomm => logo!("qualcomm.svg"),
        Vendor::MediaTek => logo!("mediatek.svg"),
        Vendor::Broadcom => logo!("broadcom.svg"),
        Vendor::Razer => logo!("razer.svg"),
        Vendor::Dell => logo!("dell.svg"),
        Vendor::Hp => logo!("hp.svg"),
        Vendor::Lenovo => logo!("lenovo.svg"),
        Vendor::Acer => logo!("acer.svg"),
        Vendor::Named(_) | Vendor::Unknown => return None,
    })
}

pub fn has_mark(v: Vendor) -> bool {
    source(v).is_some() || matches!(v, Vendor::Named(_))
}

pub fn width(ui: &Ui, vendor: Vendor, size: f32) -> f32 {
    match vendor {
        Vendor::Named(name) => {
            ui.painter().layout_no_wrap(name.to_string(), super::theme::strong((size * 0.55).clamp(11.0, 14.0)), Color32::WHITE).size().x
        }
        v if source(v).is_some() => size,
        _ => 0.0,
    }
}

/// Paints the vendor mark with its right edge at `right`, vertically centered on `cy`.
/// Marks are square (simple-icons draw every mark in a 24x24 box); vendors without a bundled mark show their name.
/// Returns the width used.
pub fn paint_right(ui: &Ui, right: f32, cy: f32, size: f32, vendor: Vendor, color: Color32) -> f32 {
    if let Some((uri, svg)) = source(vendor) {
        // simple-icons paths have no fill; draw them white so the tint decides the final color.
        static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<&'static str, egui::load::Bytes>>> =
            std::sync::OnceLock::new();
        let bytes = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .entry(uri)
            .or_insert_with(|| egui::load::Bytes::Shared(svg.replacen("<svg ", "<svg fill=\"#ffffff\" ", 1).into_bytes().into()))
            .clone();
        let rect = Rect::from_min_size(pos2(right - size, cy - size / 2.0), vec2(size, size));
        egui::Image::from_bytes(uri, bytes).tint(color).fit_to_exact_size(rect.size()).paint_at(ui, rect);
        size
    } else if let Vendor::Named(name) = vendor {
        let font = super::theme::strong((size * 0.55).clamp(11.0, 14.0));
        let r = ui.painter().text(pos2(right, cy), egui::Align2::RIGHT_CENTER, name, font, color);
        r.width()
    } else {
        0.0
    }
}
