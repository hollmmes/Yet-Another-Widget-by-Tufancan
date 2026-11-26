//! Notification-area (system tray) icon: a ring that fills with the busiest account's
//! 5-hour usage. Left click shows/hides the widget, right click opens a menu.

use crate::i18n::t;
use eframe::egui;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy)]
pub enum Msg {
    Toggle,
    Show,
    Refresh,
    Settings,
    Quit,
}

/// Where tray/menu/instance events go (the handlers are process-global).
static SINK: OnceLock<Mutex<(Sender<Msg>, egui::Context)>> = OnceLock::new();

pub fn send(m: Msg) {
    if let Some(s) = SINK.get() {
        let s = s.lock().unwrap();
        let _ = s.0.send(m);
        s.1.request_repaint();
    }
}

/// Installs the global event handlers once.
pub fn init(tx: Sender<Msg>, ctx: egui::Context) {
    if SINK.set(Mutex::new((tx, ctx))).is_err() {
        return;
    }
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            send(Msg::Toggle);
        }
    }));
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| {
        let m = match e.id.0.as_str() {
            "show" => Msg::Toggle,
            "refresh" => Msg::Refresh,
            "settings" => Msg::Settings,
            "quit" => Msg::Quit,
            _ => return,
        };
        send(m);
    })));
}

pub struct Tray {
    icon: TrayIcon,
    key: String,
}

impl Tray {
    pub fn new() -> Option<Tray> {
        let menu = Menu::new();
        let items = [
            MenuItem::with_id("show", t("show_hide"), true, None),
            MenuItem::with_id("refresh", t("refresh"), true, None),
            MenuItem::with_id("settings", t("settings"), true, None),
        ];
        let quit = MenuItem::with_id("quit", t("quit"), true, None);
        menu.append_items(&[&items[0], &items[1], &items[2], &PredefinedMenuItem::separator(), &quit]).ok()?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(t("app_name"))
            .with_icon(ring_icon(32, None, 80.0))
            .build()
            .ok()?;
        Some(Tray { icon, key: String::new() })
    }

    /// `used` = busiest account's 5-hour usage (None = no data yet).
    pub fn update(&mut self, used: Option<f64>, alert: f64, tooltip: &str) {
        let key = format!("{:?}|{alert}|{tooltip}", used.map(|u| u.round() as i64));
        if key == self.key {
            return;
        }
        self.key = key;
        let _ = self.icon.set_icon(Some(ring_icon(32, used, alert)));
        // Windows limits tray tooltips to 127 characters.
        let tip: String = tooltip.chars().take(127).collect();
        let _ = self.icon.set_tooltip(Some(tip));
    }
}

/// RGBA ring: grey track, coloured arc from 12 o'clock clockwise.
pub fn ring_rgba(size: u32, used: Option<f64>, alert: f64) -> Vec<u8> {
    let s = size as f32;
    let c = s / 2.0;
    let (r_out, r_in) = (s * 0.47, s * 0.30);
    let frac = used.map(|u| (u / 100.0).clamp(0.0, 1.0) as f32).unwrap_or(0.0);
    let color: [u8; 3] = match used {
        Some(u) if u >= alert => [255, 105, 95],
        Some(u) if u >= alert - 20.0 => [250, 200, 100],
        Some(_) => [60, 215, 165],
        None => [150, 150, 150],
    };
    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (dx * dx + dy * dy).sqrt();
            // Anti-aliased ring coverage.
            let cov = ((r_out - d + 0.5).clamp(0.0, 1.0)) * ((d - r_in + 0.5).clamp(0.0, 1.0));
            if cov <= 0.0 {
                continue;
            }
            let ang = (dx.atan2(-dy) / std::f32::consts::TAU + 1.0) % 1.0; // 0 at top, clockwise
            let (rgb, a) = if ang <= frac { (color, 255.0) } else { ([200, 200, 205], 110.0) };
            let i = ((y * size + x) * 4) as usize;
            px[i..i + 3].copy_from_slice(&rgb);
            px[i + 3] = (a * cov) as u8;
        }
    }
    px
}

pub fn ring_icon(size: u32, used: Option<f64>, alert: f64) -> Icon {
    Icon::from_rgba(ring_rgba(size, used, alert), size, size).expect("valid icon")
}
