//! Tray icon with a small menu, and the global overlay shortcut (Ctrl+Shift+O).

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Open,
    ToggleOverlay,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    _hotkeys: Option<GlobalHotKeyManager>,
    overlay_item: CheckMenuItem,
    pub actions: Arc<Mutex<Vec<Action>>>,
}

impl Tray {
    pub fn new(ctx: &egui::Context, overlay_on: bool) -> Option<Tray> {
        let img = image::load_from_memory(super::APP_ICON).ok()?.resize(64, 64, image::imageops::FilterType::Lanczos3).to_rgba8();
        let icon = tray_icon::Icon::from_rgba(img.into_raw(), 64, 64).ok()?;
        let open = MenuItem::new("Open Task Manager+", true, None);
        let overlay_item = CheckMenuItem::new("Show overlay   Ctrl+Shift+O", true, overlay_on, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &overlay_item, &PredefinedMenuItem::separator(), &quit]).ok()?;
        let tray = TrayIconBuilder::new().with_icon(icon).with_tooltip("Task Manager+").with_menu(Box::new(menu)).with_menu_on_left_click(false).build().ok()?;

        let actions: Arc<Mutex<Vec<Action>>> = Arc::default();
        let (open_id, overlay_id, quit_id) = (open.id().clone(), overlay_item.id().clone(), quit.id().clone());
        {
            let (actions, ctx) = (actions.clone(), ctx.clone());
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let a = if e.id == open_id {
                    Action::Open
                } else if e.id == overlay_id {
                    Action::ToggleOverlay
                } else if e.id == quit_id {
                    Action::Quit
                } else {
                    return;
                };
                actions.lock().unwrap().push(a);
                ctx.request_repaint();
            })));
        }
        {
            let (actions, ctx) = (actions.clone(), ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } | TrayIconEvent::DoubleClick { .. } = e {
                    actions.lock().unwrap().push(Action::Open);
                    ctx.request_repaint();
                }
            }));
        }

        let hotkeys = GlobalHotKeyManager::new().ok();
        if let Some(m) = &hotkeys {
            let key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyO);
            let id = key.id();
            if m.register(key).is_ok() {
                let (actions, ctx) = (actions.clone(), ctx.clone());
                GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                    if e.id == id && e.state == HotKeyState::Pressed {
                        actions.lock().unwrap().push(Action::ToggleOverlay);
                        ctx.request_repaint();
                    }
                }));
            }
        }
        Some(Tray { _icon: tray, _hotkeys: hotkeys, overlay_item, actions })
    }

    pub fn set_overlay_checked(&self, on: bool) {
        self.overlay_item.set_checked(on);
    }

    pub fn take(&self) -> Vec<Action> {
        std::mem::take(&mut *self.actions.lock().unwrap())
    }
}
