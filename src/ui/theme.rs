//! Graphite neutrals for the chrome; color only where it carries meaning (one hue per resource).

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// Highlight for toggles, selection and the active page; off-white in the default graphite.
    pub accent: Color32,
    pub sidebar: Color32,
    pub page: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub hairline: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub muted: Color32,
    pub cpu: Color32,
    pub gpu: Color32,
    pub memory: Color32,
    pub disk: Color32,
    pub net: Color32,
    pub net_up: Color32,
    pub positive: Color32,
    pub negative: Color32,
    pub warning: Color32,
    pub on_primary: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Palette {
    pub const DARK: Palette = Palette {
        dark: true,
        accent: hex(0xededed),
        sidebar: hex(0x0f0f10),
        page: hex(0x141415),
        card: hex(0x19191b),
        raised: hex(0x232325),
        hairline: Color32::from_rgba_premultiplied(19, 19, 19, 20),
        text: hex(0xededed),
        text2: hex(0xa1a1a6),
        muted: hex(0x85858b),
        cpu: hex(0x57c1ff),
        gpu: hex(0x59d499),
        memory: hex(0xf0b43c),
        disk: hex(0xf2876a),
        net: hex(0xb8f35a),
        net_up: hex(0x6f7d5a),
        positive: hex(0x4cc38a),
        negative: hex(0xe5484d),
        warning: hex(0xf0b43c),
        on_primary: hex(0x141415),
    };

    pub const LIGHT: Palette = Palette {
        dark: false,
        accent: hex(0x171717),
        sidebar: hex(0xf4f4f5),
        page: hex(0xfafafa),
        card: hex(0xffffff),
        raised: hex(0xf0f0f1),
        hairline: Color32::from_rgba_premultiplied(1, 1, 1, 20),
        text: hex(0x171717),
        text2: hex(0x525252),
        muted: hex(0x737373),
        cpu: hex(0x0b7fc7),
        gpu: hex(0x1c9460),
        memory: hex(0xa87800),
        disk: hex(0xc4532f),
        net: hex(0x4f8a00),
        net_up: hex(0xa3ad94),
        positive: hex(0x16a34a),
        negative: hex(0xdc2626),
        warning: hex(0xa87800),
        on_primary: hex(0xffffff),
    };

    pub fn line(&self) -> Stroke {
        Stroke::new(1.0, self.hairline)
    }

    /// Area fill under a chart line: the series hue at low opacity.
    pub fn wash(c: Color32, alpha: f32) -> Color32 {
        c.gamma_multiply(alpha)
    }
}

/// Color designs. Graphite is the default; every scheme only swaps the neutral ramp and the accent,
/// the resource hues stay so charts read the same everywhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scheme {
    Graphite,
    Ink,
    Warm,
    Forest,
    Christmas,
    Custom,
}

impl Scheme {
    pub const ALL: [(Scheme, &'static str, &'static str); 6] = [
        (Scheme::Graphite, "graphite", "Graphite"),
        (Scheme::Ink, "ink", "Night blue"),
        (Scheme::Warm, "warm", "Warm"),
        (Scheme::Forest, "forest", "Forest"),
        (Scheme::Christmas, "christmas", "Christmas"),
        (Scheme::Custom, "custom", "Custom"),
    ];

    pub fn id(self) -> &'static str {
        Scheme::ALL.iter().find(|s| s.0 == self).map_or("graphite", |s| s.1)
    }

    pub fn parse(id: &str) -> Scheme {
        Scheme::ALL.iter().find(|s| s.1 == id).map_or(Scheme::Graphite, |s| s.0)
    }
}

/// sidebar, page, card, raised, text, text2, muted, accent
type Ramp = [u32; 8];

fn ramp(scheme: Scheme, dark: bool) -> Option<Ramp> {
    Some(match (scheme, dark) {
        (Scheme::Ink, true) => [0x07080d, 0x0b0d14, 0x11141c, 0x1a1e28, 0xeef0f5, 0xa3a9b8, 0x7a8296, 0x6ea8ff],
        (Scheme::Ink, false) => [0xeef1f6, 0xf5f7fa, 0xffffff, 0xe6eaf1, 0x111827, 0x4b5565, 0x6b7487, 0x2563c9],
        (Scheme::Warm, true) => [0x12110f, 0x161513, 0x1c1a18, 0x262421, 0xefe9de, 0xaaa398, 0x8a847a, 0xf0a35a],
        (Scheme::Warm, false) => [0xf1ece3, 0xf7f4ee, 0xfdfbf7, 0xebe4d8, 0x1f1b16, 0x5e554a, 0x7b7266, 0xb4641f],
        (Scheme::Forest, true) => [0x0b100d, 0x0f1511, 0x141b16, 0x1d2620, 0xe8efe9, 0xa0ada3, 0x7e8b81, 0x5fcf8f],
        (Scheme::Forest, false) => [0xeaf1ec, 0xf3f7f4, 0xffffff, 0xe1eae4, 0x111a14, 0x4a5a4f, 0x67766b, 0x1c8a52],
        (Scheme::Christmas, true) => [0x0c120e, 0x101913, 0x152119, 0x1e2f24, 0xf3efe6, 0xb6bba9, 0x8e9586, 0xe5484d],
        (Scheme::Christmas, false) => [0xf0ebe2, 0xf6f3ee, 0xfffdf9, 0xece5da, 0x1f1a16, 0x5d564c, 0x786f64, 0xc62f36],
        _ => return None,
    })
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Palette {
    /// The palette for a mode and scheme. `base` and `accent` are only used by `Scheme::Custom`,
    /// whose mode follows the brightness of `base`.
    pub fn build(dark: bool, scheme: Scheme, base: Color32, accent: Color32) -> Palette {
        if scheme == Scheme::Custom {
            let lum = 0.2126 * base.r() as f32 + 0.7152 * base.g() as f32 + 0.0722 * base.b() as f32;
            let dark = lum < 128.0;
            let mut p = if dark { Palette::DARK } else { Palette::LIGHT };
            let (toward, away) = if dark { (Color32::BLACK, Color32::WHITE) } else { (Color32::WHITE, Color32::BLACK) };
            p.page = base;
            p.sidebar = mix(base, toward, 0.25);
            p.card = mix(base, away, 0.04);
            p.raised = mix(base, away, 0.10);
            p.accent = accent;
            p.on_primary = base;
            return p;
        }
        let mut p = if dark { Palette::DARK } else { Palette::LIGHT };
        if let Some([sidebar, page, card, raised, text, text2, muted, acc]) = ramp(scheme, dark) {
            (p.sidebar, p.page, p.card, p.raised) = (hex(sidebar), hex(page), hex(card), hex(raised));
            (p.text, p.text2, p.muted, p.accent) = (hex(text), hex(text2), hex(muted), hex(acc));
            p.on_primary = if dark { hex(page) } else { hex(0xffffff) };
        }
        p
    }

    /// Text color that stays readable on top of the accent.
    pub fn on_accent(&self) -> Color32 {
        let a = self.accent;
        if 0.2126 * a.r() as f32 + 0.7152 * a.g() as f32 + 0.0722 * a.b() as f32 > 150.0 { hex(0x141415) } else { hex(0xffffff) }
    }
}

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, medium())
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn icon(size: f32) -> FontId {
    FontId::new(size, icons())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    add(&mut fonts, "geist", include_bytes!("../../assets/fonts/Geist-Regular.ttf"));
    add(&mut fonts, "geist-medium", include_bytes!("../../assets/fonts/Geist-Medium.ttf"));
    add(&mut fonts, "geist-mono", include_bytes!("../../assets/fonts/GeistMono-Regular.ttf"));
    add(&mut fonts, "lucide", include_bytes!("../../assets/fonts/lucide.ttf"));

    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| std::iter::once(first.to_string()).chain(fallback.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, with("geist"));
    fonts.families.insert(medium(), with("geist-medium"));
    fonts.families.insert(FontFamily::Monospace, with("geist-mono"));
    fonts.families.insert(icons(), vec!["lucide".into()]);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.page;
    v.window_fill = p.card;
    v.extreme_bg_color = p.raised;
    v.faint_bg_color = p.card;
    v.window_stroke = p.line();
    v.window_corner_radius = 12.into();
    v.menu_corner_radius = 10.into();
    v.window_shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if p.dark { 90 } else { 20 }) };
    v.popup_shadow = v.window_shadow;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.hyperlink_color = p.cpu;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = 8.into();
        w.fg_stroke = Stroke::new(1.0, p.text2);
        w.bg_stroke = p.line();
    }
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.weak_bg_fill = p.card;
    v.widgets.inactive.bg_fill = p.raised;
    v.widgets.inactive.weak_bg_fill = p.raised;
    v.widgets.hovered.bg_fill = p.raised;
    v.widgets.hovered.weak_bg_fill = p.raised;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.text.gamma_multiply(0.18));
    v.widgets.active.bg_fill = p.raised;
    v.widgets.active.weak_bg_fill = p.raised;
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.text_styles.insert(egui::TextStyle::Body, body(14.0));
        s.text_styles.insert(egui::TextStyle::Button, body(14.0));
        s.text_styles.insert(egui::TextStyle::Small, body(12.0));
        s.text_styles.insert(egui::TextStyle::Monospace, mono(13.0));
        s.text_styles.insert(egui::TextStyle::Heading, strong(24.0));
        s.animation_time = 0.14;
        s.interaction.tooltip_delay = 0.35;
    });
}
