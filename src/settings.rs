//! Settings in a small key=value file under %APPDATA%\TaskManagerPlus.

use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    System,
    Dark,
    Light,
}

/// Values the overlay can show, as bits of `Settings::overlay_items`.
pub mod overlay_item {
    pub const CPU: u32 = 1;
    pub const CPU_TEMP: u32 = 1 << 1;
    pub const CPU_CLOCK: u32 = 1 << 2;
    pub const GPU: u32 = 1 << 3;
    pub const GPU_TEMP: u32 = 1 << 4;
    pub const VRAM: u32 = 1 << 5;
    pub const RAM: u32 = 1 << 6;
    pub const FPS: u32 = 1 << 7;
    pub const NET: u32 = 1 << 8;
    pub const DEFAULT: u32 = CPU | CPU_TEMP | GPU | GPU_TEMP | RAM | FPS;
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub interval_ms: u64,
    pub auto_driver: bool,
    pub start_minimized: bool,
    pub overlay: bool,
    pub overlay_corner: usize,
    pub overlay_items: u32,
    /// 0 small, 1 normal, 2 large.
    pub overlay_size: usize,
    /// Percent, 40 to 100.
    pub overlay_opacity: u32,
    pub close_to_tray: bool,
    /// Color design id (see `theme::Scheme`); graphite by default.
    pub scheme: String,
    /// Background and accent of the custom design, as 0xRRGGBB.
    pub custom_base: u32,
    pub custom_accent: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeChoice::System,
            interval_ms: 1000,
            auto_driver: true,
            start_minimized: true,
            overlay: false,
            overlay_corner: 0,
            overlay_items: overlay_item::DEFAULT,
            overlay_size: 1,
            overlay_opacity: 88,
            close_to_tray: true,
            scheme: "graphite".into(),
            custom_base: 0x141415,
            custom_accent: 0x57c1ff,
        }
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("TaskManagerPlus").join("settings-v2.ini"))
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return s };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            let hex = |old: u32| u32::from_str_radix(v, 16).unwrap_or(old);
            match k.trim() {
                "theme" => {
                    s.theme = match v {
                        "dark" => ThemeChoice::Dark,
                        "light" => ThemeChoice::Light,
                        _ => ThemeChoice::System,
                    }
                }
                "interval_ms" => s.interval_ms = v.parse::<u64>().unwrap_or(1000).clamp(250, 5000),
                "auto_driver" => s.auto_driver = v != "false",
                "start_minimized" => s.start_minimized = v != "false",
                "overlay" => s.overlay = v == "true",
                "overlay_corner" => s.overlay_corner = v.parse::<usize>().unwrap_or(0).min(3),
                "overlay_items" => s.overlay_items = hex(s.overlay_items),
                "overlay_size" => s.overlay_size = v.parse::<usize>().unwrap_or(1).min(2),
                "overlay_opacity" => s.overlay_opacity = v.parse::<u32>().unwrap_or(88).clamp(40, 100),
                "close_to_tray" => s.close_to_tray = v != "false",
                "scheme" => s.scheme = v.to_string(),
                "custom_base" => s.custom_base = hex(s.custom_base),
                "custom_accent" => s.custom_accent = hex(s.custom_accent),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        let theme = match self.theme {
            ThemeChoice::System => "system",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Light => "light",
        };
        let pairs = [
            ("theme", theme.to_string()),
            ("interval_ms", self.interval_ms.to_string()),
            ("auto_driver", self.auto_driver.to_string()),
            ("start_minimized", self.start_minimized.to_string()),
            ("overlay", self.overlay.to_string()),
            ("overlay_corner", self.overlay_corner.to_string()),
            ("overlay_items", format!("{:x}", self.overlay_items)),
            ("overlay_size", self.overlay_size.to_string()),
            ("overlay_opacity", self.overlay_opacity.to_string()),
            ("close_to_tray", self.close_to_tray.to_string()),
            ("scheme", self.scheme.clone()),
            ("custom_base", format!("{:06x}", self.custom_base)),
            ("custom_accent", format!("{:06x}", self.custom_accent)),
        ];
        let text: String = pairs.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Settings are a convenience; a failed write only means defaults next start.
        let _ = std::fs::write(p, text);
    }
}
