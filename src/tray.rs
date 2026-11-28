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

/// App icon (exe, Start menu, window): rounded dark tile with a green usage ring.
pub fn app_icon_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let c = s / 2.0;
    let radius = s * 0.22; // tile corner radius
    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Signed distance to the rounded square (inset by 3% so it doesn't touch the edge).
            let inset = s * 0.03;
            let half = c - inset;
            let qx = (fx - c).abs() - (half - radius);
            let qy = (fy - c).abs() - (half - radius);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
            let cov = (0.5 - outside).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            // Indigo → violet diagonal gradient.
            let t = (fx + fy) / (2.0 * s);
            let bg = [44.0 + 70.0 * t, 46.0 + 14.0 * t, 120.0 + 90.0 * t];
            let i = ((y * size + x) * 4) as usize;
            let mut col = bg;
            let mut over = |rgb: [f32; 3], a: f32| {
                for k in 0..3 {
                    col[k] = col[k] * (1.0 - a) + rgb[k] * a;
                }
            };
            // A black island capsule floating near the top, like the app itself.
            let (pcx, pcy) = (c, s * 0.36);
            let (phw, phh) = (s * 0.34, s * 0.125);
            let pill = |px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32| {
                // Signed distance to a horizontal capsule.
                let qx = ((px - cx).abs() - (hw - hh)).max(0.0);
                let qy = py - cy;
                (qx * qx + qy * qy).sqrt() - hh
            };
            let d_pill = pill(fx, fy, pcx, pcy, phw, phh);
            // Soft shadow under it.
            let sh = (1.0 - (pill(fx, fy - s * 0.03, pcx, pcy, phw, phh) / (s * 0.09)).clamp(0.0, 1.0)) * 0.35;
            over([10.0, 8.0, 30.0], sh);
            over([6.0, 6.0, 9.0], (0.5 - d_pill).clamp(0.0, 1.0));
            if d_pill < 0.5 {
                // Live activity inside: a white line (left) and a green dot (right).
                let line = pill(fx, fy, pcx - s * 0.07, pcy, s * 0.15, s * 0.028);
                over([235.0, 236.0, 242.0], (0.5 - line).clamp(0.0, 1.0));
                let (gx, gy) = (fx - (pcx + s * 0.21), fy - pcy);
                let dot = (gx * gx + gy * gy).sqrt() - s * 0.058;
                over([70.0, 225.0, 150.0], (0.5 - dot).clamp(0.0, 1.0));
            }
            // Three faint "content" bars below, hinting at the open island.
            for (k, w) in [(0.0, 0.52), (1.0, 0.40), (2.0, 0.30)] {
                let by = s * 0.60 + k * s * 0.105;
                let bar = pill(fx, fy, c - s * (0.52 - w) / 2.0, by, s * w / 2.0, s * 0.03);
                over([255.0, 255.0, 255.0], (0.5 - bar).clamp(0.0, 1.0) * (0.42 - k * 0.1));
            }
            px[i] = col[0] as u8;
            px[i + 1] = col[1] as u8;
            px[i + 2] = col[2] as u8;
            px[i + 3] = (255.0 * cov) as u8;
        }
    }
    px
}

/// Writes a multi-size .ico (PNG-compressed entries) of the app icon.
pub fn write_ico(path: &std::path::Path) -> Result<(), String> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut pngs = Vec::new();
    for &sz in &sizes {
        let mut buf = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut buf, sz, sz);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().map_err(|e| e.to_string())?;
            w.write_image_data(&app_icon_rgba(sz)).map_err(|e| e.to_string())?;
        }
        pngs.push(buf);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (sz, png) in sizes.iter().zip(&pngs) {
        let d = if *sz >= 256 { 0 } else { *sz as u8 };
        out.extend_from_slice(&[d, d, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        out.extend_from_slice(png);
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

pub fn ring_icon(size: u32, used: Option<f64>, alert: f64) -> Icon {
    Icon::from_rgba(ring_rgba(size, used, alert), size, size).expect("valid icon")
}
