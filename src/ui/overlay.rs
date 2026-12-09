//! In-game overlay as a plain Win32 layered window on its own thread, drawn with GDI once per sample.
//! An egui viewport would re-render the whole app for every overlay frame; this costs next to nothing.

use super::fmt;
use super::theme::Palette;
use crate::engine::Snapshot;
use eframe::egui::Color32;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const CORNERS: [&str; 4] = ["Top left", "Top right", "Bottom left", "Bottom right"];
const WM_REFRESH: u32 = WM_APP + 1;

type Item = (&'static str, String, Color32);

#[derive(Default)]
struct Shared {
    items: Vec<Item>,
    corner: usize,
    visible: bool,
    /// Font scale: 0.85, 1.0 or 1.25.
    scale: f32,
    alpha: u8,
}

/// What the user picked in the overlay settings.
#[derive(Clone, Copy, PartialEq)]
pub struct Config {
    pub on: bool,
    pub corner: usize,
    pub items: u32,
    pub size: usize,
    pub opacity: u32,
}

pub struct Overlay {
    shared: Arc<Mutex<Shared>>,
    hwnd: Arc<Mutex<isize>>,
    last_seq: u64,
    last_config: Option<Config>,
}

/// The values picked in `mask`, in a fixed order. Missing sensors are left out.
pub fn items(s: &Snapshot, mask: u32) -> Vec<Item> {
    use crate::settings::overlay_item as it;
    let p = Palette::DARK;
    let on = |bit: u32| mask & bit != 0;
    let mut cpu = Vec::new();
    if on(it::CPU) {
        cpu.push(fmt::pct(s.cpu.load));
    }
    if on(it::CPU_TEMP) && let Some(t) = s.cpu.temp {
        cpu.push(format!("{t:.0}°"));
    }
    if on(it::CPU_CLOCK) && let Some(m) = s.cpu.clock_mhz {
        cpu.push(fmt::clock(m));
    }
    let mut out = Vec::new();
    if !cpu.is_empty() {
        out.push(("CPU", cpu.join(" "), p.cpu));
    }
    if let Some(g) = s.gpus.first() {
        let mut gpu = Vec::new();
        if on(it::GPU) {
            gpu.push(fmt::pct(g.load));
        }
        if on(it::GPU_TEMP) && let Some(t) = g.perf.temperature {
            gpu.push(format!("{t:.0}°"));
        }
        if on(it::VRAM) {
            gpu.push(fmt::bytes(g.dedicated_used));
        }
        if !gpu.is_empty() {
            out.push(("GPU", gpu.join(" "), p.gpu));
        }
    }
    if on(it::RAM) {
        let mem = if s.memory.total > 0 { s.memory.used as f32 / s.memory.total as f32 * 100.0 } else { 0.0 };
        out.push(("RAM", fmt::pct(mem), p.memory));
    }
    if on(it::NET) {
        let (rx, tx): (f64, f64) = s.nets.iter().fold((0.0, 0.0), |a, n| (a.0 + n.rx, a.1 + n.tx));
        out.push(("NET", format!("{} / {}", fmt::bits(rx), fmt::bits(tx)), p.net));
    }
    if on(it::FPS) && let Some((_, fps)) = &s.fps {
        out.push(("FPS", format!("{fps:.0}"), p.text));
    }
    out
}

impl Overlay {
    pub fn new() -> Overlay {
        let shared: Arc<Mutex<Shared>> = Arc::default();
        let hwnd = Arc::new(Mutex::new(0isize));
        let (s, h) = (shared.clone(), hwnd.clone());
        std::thread::Builder::new().name("overlay".into()).spawn(move || run(s, h)).expect("overlay thread");
        Overlay { shared, hwnd, last_seq: 0, last_config: None }
    }

    /// Pushes new values when a new sample arrived or the settings changed; hides the window when off.
    pub fn update(&mut self, snap: Option<&Snapshot>, c: Config) {
        let changed = {
            let mut sh = self.shared.lock().unwrap();
            let scale = [0.85, 1.0, 1.25][c.size.min(2)];
            let alpha = (c.opacity.clamp(40, 100) * 255 / 100) as u8;
            let fresh = snap.is_some_and(|s| s.seq != self.last_seq) || Some(c) != self.last_config;
            let was = (sh.visible, sh.corner);
            sh.visible = c.on && snap.is_some();
            sh.corner = c.corner;
            sh.scale = scale;
            sh.alpha = alpha;
            if let (true, Some(s)) = (c.on && fresh, snap) {
                sh.items = items(s, c.items);
                self.last_seq = s.seq;
            }
            self.last_config = Some(c);
            was != (sh.visible, sh.corner) || (c.on && fresh)
        };
        let h = *self.hwnd.lock().unwrap();
        if changed && h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as _)), WM_REFRESH, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn rgb(c: Color32) -> COLORREF {
    COLORREF(c.r() as u32 | (c.g() as u32) << 8 | (c.b() as u32) << 16)
}

static STATE: Mutex<Option<Arc<Mutex<Shared>>>> = Mutex::new(None);

fn run(shared: Arc<Mutex<Shared>>, hwnd_out: Arc<Mutex<isize>>) {
    *STATE.lock().unwrap() = Some(shared);
    unsafe {
        let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: w!("TaskManagerPlusOverlay"), ..Default::default() };
        RegisterClassW(&class);
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let Ok(hwnd) = CreateWindowExW(ex, w!("TaskManagerPlusOverlay"), w!("Task Manager+ overlay"), WS_POPUP, 0, 0, 10, 10, None, None, Some(instance.into()), None)
        else {
            return;
        };
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 225, LWA_ALPHA);
        *hwnd_out.lock().unwrap() = hwnd.0 as isize;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

struct Fonts {
    label: HFONT,
    value: HFONT,
}

fn fonts(dpi: u32, user: f32) -> Fonts {
    let px = |pt: i32| -((pt as f32 * user * dpi as f32 / 72.0) as i32);
    unsafe {
        let make = |size: i32, weight: i32, face: PCWSTR| {
            CreateFontW(size, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face)
        };
        Fonts { label: make(px(9), 600, w!("Segoe UI")), value: make(px(10), 400, w!("Cascadia Mono")) }
    }
}

unsafe fn text_width(dc: HDC, font: HFONT, s: &str) -> i32 {
    let wide: Vec<u16> = s.encode_utf16().collect();
    let mut size = windows::Win32::Foundation::SIZE::default();
    unsafe {
        SelectObject(dc, font.into());
        let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
    }
    size.cx
}

/// Lays the pill out: (label x, value x) per item and the total width, all in pixels.
unsafe fn layout(dc: HDC, f: &Fonts, items: &[Item], scale: f32) -> (Vec<(i32, i32)>, i32) {
    let pad = (14.0 * scale) as i32;
    let gap = (6.0 * scale) as i32;
    let space = (18.0 * scale) as i32;
    let mut x = pad;
    let mut out = Vec::new();
    for (label, value, _) in items {
        let lw = unsafe { text_width(dc, f.label, label) };
        let vw = unsafe { text_width(dc, f.value, value) };
        out.push((x, x + lw + gap));
        x += lw + gap + vw + space;
    }
    (out, x - space + pad)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_REFRESH => {
                let Some(shared) = STATE.lock().unwrap().clone() else { return LRESULT(0) };
                let (visible, corner, items, user, alpha) = {
                    let s = shared.lock().unwrap();
                    (s.visible, s.corner, s.items.clone(), s.scale.max(0.5), s.alpha)
                };
                if !visible || items.is_empty() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    return LRESULT(0);
                }
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha.max(100), LWA_ALPHA);
                let dpi = GetDpiForWindow(hwnd).max(96);
                let scale = dpi as f32 / 96.0 * user;
                let f = fonts(dpi, user);
                let dc = GetDC(Some(hwnd));
                let (_, width) = layout(dc, &f, &items, scale);
                ReleaseDC(Some(hwnd), dc);
                let _ = DeleteObject(f.label.into());
                let _ = DeleteObject(f.value.into());
                let height = (34.0 * scale) as i32;
                let margin = (16.0 * scale) as i32;
                let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                let x = if corner % 2 == 1 { sw - width - margin } else { margin };
                let y = if corner >= 2 { sh - height - margin - (48.0 * scale) as i32 } else { margin };
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                let r = (10.0 * scale) as i32;
                let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, r * 2, r * 2);
                SetWindowRgn(hwnd, Some(region), true);
                let _ = InvalidateRect(Some(hwnd), None, true);
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let Some(shared) = STATE.lock().unwrap().clone() else {
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                };
                let (items, user) = {
                    let s = shared.lock().unwrap();
                    (s.items.clone(), s.scale.max(0.5))
                };
                let dpi = GetDpiForWindow(hwnd).max(96);
                let f = fonts(dpi, user);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let bg = CreateSolidBrush(COLORREF(0x000d0c0c));
                FillRect(dc, &rect, bg);
                let _ = DeleteObject(bg.into());
                SetBkMode(dc, TRANSPARENT);
                let (xs, _) = layout(dc, &f, &items, dpi as f32 / 96.0 * user);
                for ((label, value, color), (lx, vx)) in items.iter().zip(xs) {
                    for (font, x, s, c) in [(f.label, lx, *label, *color), (f.value, vx, value.as_str(), Palette::DARK.text)] {
                        SelectObject(dc, font.into());
                        SetTextColor(dc, rgb(c));
                        let mut wide: Vec<u16> = s.encode_utf16().collect();
                        let mut r = RECT { left: x, top: rect.top, right: rect.right, bottom: rect.bottom };
                        DrawTextW(dc, &mut wide, &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
                    }
                }
                let _ = DeleteObject(f.label.into());
                let _ = DeleteObject(f.value.into());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
