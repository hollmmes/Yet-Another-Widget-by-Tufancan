//! Island mode: a black capsule hanging from the top edge of the screen, joined to it by two
//! concave "shoulders" that stretch like goo while it moves. Collapsed it shows a live activity
//! (now playing, alerts) or the time and the busiest account's ring; hovering (or clicking)
//! springs it open into pages. Outside the capsule the window lets clicks through.

use super::*;
use crate::devices;
use crate::lyrics;
use crate::media::{self, Cmd, Now};
use crate::video;
use egui::{pos2, vec2, Align2, FontId, Pos2, Rect, Vec2};
use std::collections::HashSet;

/// The window is fixed and mostly transparent; only the capsule inside it is drawn.
pub const WIN_W: f32 = 600.0;
pub const WIN_H: f32 = 720.0;
const OPEN_W: f32 = 520.0;
const MAX_CONTENT_H: f32 = 600.0;
const PAD: f32 = 18.0;
const OPEN_RADIUS: f32 = 30.0;
const SHOULDER: f32 = 9.0;
const HOVER_OPEN: Duration = Duration::from_millis(140);
const LEAVE_CLOSE: Duration = Duration::from_millis(380);
const FILL: Color32 = Color32::from_rgb(4, 4, 6);

/// Collapsed sizes for each live activity.
const IDLE: Vec2 = Vec2 { x: 210.0, y: 34.0 };
const MUSIC: Vec2 = Vec2 { x: 270.0, y: 34.0 };
const BANNER: Vec2 = Vec2 { x: 380.0, y: 50.0 };
const BANNER_TIME: Duration = Duration::from_secs(5);

/// Initial window position (top centre of the primary monitor); `place` takes over afterwards.
pub fn top_center() -> [f32; 2] {
    use windows_sys::Win32::UI::{
        HiDpi::GetDpiForSystem,
        WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN},
    };
    let px = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32;
    let scale = (unsafe { GetDpiForSystem() } as f32 / 96.0).max(1.0);
    [((px / scale - WIN_W) / 2.0).round().max(0.0), 0.0]
}

/// Windows 11 draws a thin border and rounds the corners of every top-level window; the island
/// window is invisible apart from the capsule, so both have to go.
pub fn prepare_window(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    let none: u32 = DWMWA_COLOR_NONE;
    let corner: i32 = DWMWCP_DONOTROUND;
    unsafe {
        DwmSetWindowAttribute(hwnd as _, DWMWA_BORDER_COLOR as u32, &none as *const u32 as *const _, 4);
        DwmSetWindowAttribute(hwnd as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &corner as *const i32 as *const _, 4);
    }
}

// ------------------------------------------------------------------ monitors

pub struct Monitor {
    /// `\\.\DISPLAYn`
    pub name: String,
    /// Physical pixels: left, top, right, bottom.
    pub rect: [i32; 4],
    pub primary: bool,
}

pub fn monitors() -> Vec<Monitor> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};
    const MONITORINFOF_PRIMARY: u32 = 1;
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> windows_sys::core::BOOL {
        unsafe {
            let v = &mut *(lp as *mut Vec<Monitor>);
            let mut mi: MONITORINFOEXW = std::mem::zeroed();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut mi as *mut MONITORINFOEXW as *mut _) != 0 {
                let r = mi.monitorInfo.rcMonitor;
                let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
                v.push(Monitor {
                    name: String::from_utf16_lossy(&mi.szDevice[..n]),
                    rect: [r.left, r.top, r.right, r.bottom],
                    primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
        }
        1
    }
    let mut v: Vec<Monitor> = Vec::new();
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(cb), &mut v as *mut Vec<Monitor> as LPARAM);
    }
    v.sort_by_key(|m| (m.rect[0], m.rect[1]));
    v
}

// ------------------------------------------------------------------ animation

/// Slightly under-damped spring: a small overshoot, like the real thing.
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn new(x: f32) -> Self {
        Spring { x, v: 0.0 }
    }

    /// Returns true while still moving.
    fn step(&mut self, target: f32, dt: f32) -> bool {
        const K: f32 = 260.0;
        let c = 2.0 * K.sqrt() * 0.70;
        let n = 4;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = K * (target - self.x) - c * self.v;
            self.v += a * h;
            self.x += self.v * h;
        }
        if (target - self.x).abs() < 0.25 && self.v.abs() < 3.0 {
            self.x = target;
            self.v = 0.0;
            false
        } else {
            true
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Media,
    Ai,
    Focus,
    Notes,
}

#[derive(Clone)]
enum Banner {
    /// A new track started.
    Track,
    /// Anything that also lands in the notification list.
    Note(Note),
}

#[derive(Clone, Copy, PartialEq)]
enum NoteKind {
    /// A usage limit was renewed.
    Reset,
    /// An account is close to its limit.
    Alert,
    /// A device's battery is low.
    Battery,
    /// Pomodoro phase finished.
    Timer,
}

#[derive(Clone)]
struct Note {
    kind: NoteKind,
    title: String,
    body: String,
    color: Color32,
    at: DateTime<Local>,
}

#[derive(Clone, Copy, PartialEq)]
enum PomoMode {
    Work,
    Break,
}

/// Pomodoro: focus / break phases; stops at the end of each phase and notifies.
struct Pomo {
    mode: PomoMode,
    work_min: u64,
    break_min: u64,
    /// Set while running.
    until: Option<Instant>,
    /// Remaining time while paused.
    left: Duration,
    rounds: u32,
}

impl Pomo {
    fn new() -> Self {
        Pomo { mode: PomoMode::Work, work_min: 25, break_min: 5, until: None, left: Duration::from_secs(25 * 60), rounds: 0 }
    }
    fn total(&self) -> Duration {
        Duration::from_secs(60 * if self.mode == PomoMode::Work { self.work_min } else { self.break_min })
    }
    fn remaining(&self) -> Duration {
        match self.until {
            Some(t) => t.saturating_duration_since(Instant::now()),
            None => self.left,
        }
    }
    fn running(&self) -> bool {
        self.until.is_some()
    }
    fn toggle(&mut self) {
        match self.until {
            Some(_) => {
                self.left = self.remaining();
                self.until = None;
            }
            None => self.until = Some(Instant::now() + self.left),
        }
    }
    fn reset(&mut self) {
        self.until = None;
        self.left = self.total();
    }
    fn skip(&mut self) {
        self.mode = if self.mode == PomoMode::Work { PomoMode::Break } else { PomoMode::Work };
        self.reset();
    }
    fn preset(&mut self, work: u64, brk: u64) {
        self.work_min = work;
        self.break_min = brk;
        self.mode = PomoMode::Work;
        self.reset();
    }
    /// The phase that just ended, if one did.
    fn tick(&mut self) -> Option<PomoMode> {
        let t = self.until?;
        if Instant::now() < t {
            return None;
        }
        let done = self.mode;
        if done == PomoMode::Work {
            self.rounds += 1;
        }
        self.skip();
        Some(done)
    }
    fn progress(&self) -> f32 {
        1.0 - self.remaining().as_secs_f32() / self.total().as_secs_f32().max(1.0)
    }
    fn color(&self) -> Color32 {
        if self.mode == PomoMode::Work { Color32::from_rgb(255, 99, 82) } else { Color32::from_rgb(90, 210, 140) }
    }
}

/// Below this a device gets a "charge me" banner (once, until it is charged again).
const LOW_BATTERY: u8 = 20;

pub struct Island {
    w: Spring,
    h: Spring,
    open: bool,
    /// Opened by a click: stays open until the island loses focus or Esc.
    pinned: bool,
    had_focus: bool,
    hover_since: Option<Instant>,
    leave_since: Option<Instant>,
    page: Page,
    page_chosen: bool,
    /// Height of the open content, measured on the previous frame.
    content_h: f32,
    open_h: f32,
    /// Opacity of the open content. Closing fades it out first, then the capsule shrinks.
    content_a: f32,
    passthrough: Option<bool>,
    was_settings: bool,
    // placement: monitor + horizontal position (None = centred); `drag` while being dragged
    placed_at: Option<Instant>,
    placed_key: Option<(Option<String>, Option<i32>)>,
    drag: Option<(String, Option<f32>)>,
    // lyrics
    lyrics: lyrics::Cache,
    /// Animated (fractional) index of the line in the middle of the lyrics view.
    lyric_y: f32,
    /// Lyrics shown (from the settings); `lyrics_toggled` asks `ui` to save a change.
    lyrics_on: bool,
    lyrics_toggled: bool,
    // live video (DWM thumbnail of the player's window)
    video_on: bool,
    /// Window under the island that shows the player's window (DWM thumbnail).
    host: Option<video::Host>,
    video_lookup: Option<Instant>,
    finder: Option<(Sender<isize>, video::Crop)>,
    /// The source is a Picture-in-Picture window (all video, no crop needed).
    video_pip: bool,
    // notifications (newest first) and how many are unseen
    notes: Vec<Note>,
    unread: usize,
    /// Last seen (5-hour, weekly) usage per account, to notice renewals.
    prev_usage: HashMap<String, (f64, f64)>,
    pomo: Pomo,
    // media
    media: media::Shared,
    media_tx: Option<Sender<Cmd>>,
    art: Option<(u64, egui::TextureHandle, Color32)>,
    last_title: String,
    // live activities
    banner: Option<(Banner, Instant)>,
    alerted: HashSet<String>,
    devices: devices::Shared,
}

impl Island {
    pub fn new(ctx: &egui::Context, open: bool, demo: bool) -> Self {
        let (media, media_tx) = if demo {
            (Arc::new(Mutex::new(Some(demo_track()))), None)
        } else {
            let (m, tx) = media::spawn(ctx.clone());
            (m, Some(tx))
        };
        let devices = if demo {
            Arc::new(Mutex::new(vec![devices::Device {
                id: "demo:mouse".into(),
                name: "ATK X1".into(),
                kind: devices::Kind::Mouse,
                level: Some(65),
                charging: false,
            }]))
        } else {
            devices::spawn(ctx.clone())
        };
        let s = if open { vec2(OPEN_W, 200.0) } else { IDLE };
        Island {
            w: Spring::new(s.x),
            h: Spring::new(s.y),
            open,
            pinned: open,
            had_focus: false,
            hover_since: None,
            leave_since: None,
            page: if std::env::args().any(|a| a == "--ai") {
                Page::Ai
            } else if std::env::args().any(|a| a == "--focus") {
                Page::Focus
            } else {
                Page::Media
            },
            page_chosen: false,
            content_h: 160.0,
            open_h: 200.0,
            content_a: if open { 1.0 } else { 0.0 },
            passthrough: None,
            was_settings: false,
            placed_at: None,
            placed_key: None,
            drag: None,
            lyrics: {
                let c = lyrics::Cache::default();
                if demo {
                    let t = demo_track();
                    let lines = [
                        (58.0, "Şehrin ışıkları birer birer sönerken"),
                        (66.0, "Adımlarım boş sokakta yankılanıyor"),
                        (73.0, "Gece yarısı, yalnızca sen ve ben"),
                        (81.0, "Rüzgâr fısıldıyor adını"),
                        (89.0, "Sabaha daha çok var"),
                    ];
                    c.preset(&t.title, &t.artist, lines.iter().map(|(at, s)| lyrics::Line { at: *at, text: s.to_string() }).collect());
                }
                c
            },
            lyric_y: -1.0,
            lyrics_on: true,
            lyrics_toggled: false,
            video_on: false,
            host: None,
            video_pip: false,
            video_lookup: None,
            finder: None,
            notes: Vec::new(),
            unread: 0,
            prev_usage: HashMap::new(),
            pomo: if demo {
                // README screenshots: a focus session a third of the way through.
                let mut p = Pomo::new();
                p.until = Some(Instant::now() + Duration::from_secs(16 * 60 + 42));
                p.rounds = 2;
                p
            } else {
                Pomo::new()
            },
            media,
            media_tx,
            art: None,
            last_title: String::new(),
            banner: None,
            alerted: HashSet::new(),
            devices,
        }
    }

    fn close(&mut self) {
        self.open = false;
        self.pinned = false;
        self.had_focus = false;
        self.leave_since = None;
        self.hover_since = None;
    }

    fn send(&self, c: Cmd) {
        if let Some(tx) = &self.media_tx {
            let _ = tx.send(c);
        }
    }

    pub fn ui(&mut self, app: &mut WidgetApp, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.place(app);
        let settings = app.draft.is_some();
        if settings {
            self.open = true;
            self.pinned = true;
        } else if self.was_settings {
            // Settings closed: behave like a hover-opened island again.
            self.pinned = false;
        }
        self.was_settings = settings;

        // Lyrics on/off lives in the settings.
        {
            let mut c = app.cfg.lock().unwrap();
            if std::mem::take(&mut self.lyrics_toggled) {
                c.settings.lyrics = self.lyrics_on;
                c.save();
            } else {
                self.lyrics_on = c.settings.lyrics;
            }
        }
        let now_playing = self.media.lock().unwrap().clone();
        self.update_art(&ctx, now_playing.as_ref());
        self.live_events(app, now_playing.as_ref());
        if !self.page_chosen && !self.open {
            self.page = if now_playing.is_some() { Page::Media } else { Page::Ai };
        }

        // ---- target size: open (or still fading out) vs. the current live activity
        let size_open = self.open || self.content_a > 0.01;
        let collapsed = self.collapsed_size(app, now_playing.as_ref());
        // Video mode: the open island *is* the video (controls drawn over it).
        let vid = self.video_on && self.page == Page::Media && self.host.is_some() && now_playing.is_some() && !settings;
        let (tw, th) = if size_open {
            let h = if settings {
                SETTINGS_H + 24.0
            } else if vid {
                (OPEN_W * self.video_aspect()).round()
            } else {
                (self.content_h + PAD * 1.5).clamp(90.0, MAX_CONTENT_H + 2.0 * PAD)
            };
            self.open_h = h;
            (OPEN_W, h)
        } else {
            (collapsed.x, collapsed.y)
        };
        let dt = ctx.input(|i| i.stable_dt).clamp(1.0 / 240.0, 1.0 / 20.0);
        let moving = self.w.step(tw, dt) | self.h.step(th, dt);
        let size = vec2(self.w.x.max(40.0), self.h.x.max(24.0));
        let rect = Rect::from_min_size(pos2((WIN_W - size.x) / 2.0, 0.0), size);
        let progress = ((size.y - IDLE.y) / (self.open_h - IDLE.y).max(1.0)).clamp(0.0, 1.2);

        // Content fades in once the capsule is almost open, and out before it shrinks.
        let target_a = if self.open && progress > 0.8 { 1.0 } else { 0.0 };
        self.content_a = if target_a > self.content_a {
            (self.content_a + dt * 7.0).min(1.0)
        } else {
            (self.content_a - dt * 11.0).max(0.0)
        };

        // ---- hover / focus logic (the cursor is read globally: outside the capsule the
        // window is click-through and egui gets no pointer events)
        let popup = egui::Popup::is_any_open(&ctx);
        let over = cursor_local(&ctx).is_some_and(|p| rect.expand(6.0).contains(p));
        let now = Instant::now();
        let focused = ctx.input(|i| i.viewport().focused);
        if focused == Some(true) {
            self.had_focus = true;
        }
        if !self.open {
            if over {
                if now.duration_since(*self.hover_since.get_or_insert(now)) > HOVER_OPEN {
                    self.open = true;
                    self.leave_since = None;
                    self.banner = None;
                }
            } else {
                self.hover_since = None;
            }
        } else if !settings {
            // While the video is shown (paperclip on) the island stays open: only Esc or the
            // paperclip closes it.
            let keep = self.video_on && self.host.is_some();
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.video_on = false;
                self.close();
            } else if keep {
                self.leave_since = None;
            } else if self.pinned {
                // (Demo / screenshot runs stay open.)
                if self.had_focus && focused == Some(false) && !popup && !app.demo {
                    self.close();
                }
            } else if over || popup {
                self.leave_since = None;
            } else if now.duration_since(*self.leave_since.get_or_insert(now)) > LEAVE_CLOSE {
                self.close();
            }
        }

        let pass = !(over || popup);
        if self.passthrough != Some(pass) {
            self.passthrough = Some(pass);
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(pass));
        }

        // ---- capsule
        let radius = lerp(collapsed.y / 2.0, OPEN_RADIUS, progress.min(1.0)).min(size.y / 2.0);
        // Goo: the shoulders stretch with the speed of the capsule.
        let stretch = ((self.h.v.abs() * 0.035) + (self.w.v.abs() * 0.02)).min(18.0);
        let shoulder = SHOULDER + progress.min(1.0) * 4.0 + stretch;
        let painter = ui.painter().clone();
        let feather = 1.0 / ctx.pixels_per_point();
        // Over the video the body turns transparent (the video window below shows through).
        let body_a = if vid { 1.0 - self.content_a } else { 1.0 };
        draw_capsule(&painter, rect, radius, shoulder, feather, body_a);
        if vid {
            // The video stops one corner-radius above the bottom; the island draws that last strip
            // itself, so the bottom corners stay as soft as everywhere else.
            let band = Rect::from_min_max(pos2(rect.left(), rect.bottom() - radius - 1.0), rect.max);
            let r = radius.round().clamp(0.0, 255.0) as u8;
            painter.rect_filled(band, CornerRadius { nw: 0, ne: 0, sw: r, se: r }, FILL);
        }

        let bg = ui.interact(rect, ui.id().with("island"), Sense::click_and_drag());
        // Drag along the top edge (also onto another monitor); near the middle it snaps back
        // to the centre. Saved on release.
        if bg.dragged() {
            if let Some(t) = drag_target() {
                if self.drag.as_ref() != Some(&t) {
                    self.drag = Some(t);
                    self.placed_at = None;
                }
            }
        }
        if bg.drag_stopped() {
            if let Some((mon, x)) = self.drag.take() {
                let mut c = app.cfg.lock().unwrap();
                c.settings.island_monitor = Some(mon);
                c.settings.island_x = x;
                c.save();
                self.placed_at = None;
            }
        }
        if bg.clicked() {
            // Unread notifications: a click goes straight to them.
            if self.unread > 0 && !settings {
                self.open = true;
                self.pinned = true;
                self.banner = None;
                self.page = Page::Notes;
                self.page_chosen = true;
            } else if !self.open {
                self.open = true;
                self.pinned = true;
                self.banner = None;
            } else if self.pinned && !settings {
                self.close();
            } else {
                self.pinned = true;
            }
        }
        bg.context_menu(|ui| app.context_menu(ui));

        // Collapsed content only when the capsule is (nearly) closed.
        let collapsed_a = (1.0 - progress * 3.0).clamp(0.0, 1.0) * (1.0 - self.content_a);
        if collapsed_a > 0.0 {
            self.draw_collapsed(app, ui, rect, collapsed_a, now_playing.as_ref());
        }
        if self.content_a > 0.0 && vid {
            if let Some(n) = now_playing.as_ref() {
                self.video_overlay(app, ui, rect, n, radius);
            }
        } else if self.content_a > 0.0 {
            let cw = OPEN_W - 2.0 * PAD;
            let inner = Rect::from_min_size(pos2(WIN_W / 2.0 - cw / 2.0, PAD * 0.7), vec2(cw, 4000.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
            child.set_clip_rect(rect.shrink(1.0));
            child.multiply_opacity(self.content_a * self.content_a);
            child.set_width(cw);
            self.content(app, &mut child, settings, now_playing.as_ref());
            let h = child.min_rect().height();
            if !settings && (h - self.content_h).abs() > 0.5 {
                self.content_h = h;
            }
        }

        self.sync_video(app, &ctx, now_playing.as_ref(), vid, rect, radius);

        let busy = moving || (self.content_a > 0.0 && self.content_a < 1.0) || self.drag.is_some();
        let playing = now_playing.as_ref().is_some_and(|m| m.playing);
        ctx.request_repaint_after(if busy {
            Duration::ZERO
        } else if playing {
            Duration::from_millis(50) // equalizer / progress
        } else {
            Duration::from_millis(90) // cursor polling
        });
    }

    /// Keeps the window at the top centre of the chosen monitor (also after a DPI or
    /// monitor-layout change).
    fn place(&mut self, app: &WidgetApp) {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE};
        let (want, xf) = match &self.drag {
            Some((m, x)) => (Some(m.clone()), *x),
            None => {
                let c = app.cfg.lock().unwrap();
                (c.settings.island_monitor.clone(), c.settings.island_x)
            }
        };
        let key = (want.clone(), xf.map(|x| (x * 10_000.0) as i32));
        if self.placed_key.as_ref() == Some(&key) && self.placed_at.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.placed_at = Some(Instant::now());
        self.placed_key = Some(key);
        let Some(h) = app.hwnd else { return };
        let mons = monitors();
        let Some(m) = mons
            .iter()
            .find(|m| want.as_ref() == Some(&m.name))
            .or_else(|| mons.iter().find(|m| m.primary))
            .or_else(|| mons.first())
        else {
            return;
        };
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut c = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut origin = POINT { x: 0, y: 0 };
        unsafe {
            if GetWindowRect(h as _, &mut r) == 0 || GetClientRect(h as _, &mut c) == 0 || ClientToScreen(h as _, &mut origin) == 0 {
                return;
            }
            // Windows counts invisible resize borders as part of the window: line up the
            // *client* area with the top edge, or a few pixels of gap show above the island.
            let (dx, dy) = (origin.x - r.left, origin.y - r.top);
            let cw = c.right - c.left;
            let mw = m.rect[2] - m.rect[0];
            // Keep the open island (plus its shoulders) on the monitor.
            let half = ((cw as f32 * (OPEN_W + 2.0 * (SHOULDER + 8.0)) / WIN_W) / 2.0) as i32;
            let centre = match xf {
                None => m.rect[0] + mw / 2,
                Some(f) => (m.rect[0] + (f * mw as f32) as i32).clamp(m.rect[0] + half, m.rect[2] - half),
            };
            let x = centre - cw / 2 - dx;
            let y = m.rect[1] - dy;
            if r.left != x || r.top != y {
                SetWindowPos(h as _, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn update_art(&mut self, ctx: &egui::Context, now: Option<&Now>) {
        let Some(art) = now.and_then(|n| n.art.as_ref()) else {
            if now.is_none() {
                self.art = None;
            }
            return;
        };
        if self.art.as_ref().is_some_and(|(k, _, _)| *k == art.key) {
            return;
        }
        let img = egui::ColorImage::from_rgba_unmultiplied(art.size, &art.rgba);
        let tex = ctx.load_texture("now-playing", img, egui::TextureOptions::LINEAR);
        self.art = Some((art.key, tex, accent_of(&art.rgba)));
    }

    /// Adds a notification (banner too while closed); it stays counted until seen.
    fn notify(&mut self, kind: NoteKind, title: String, body: String, color: Color32) {
        let note = Note { kind, title, body, color, at: Local::now() };
        self.notes.insert(0, note.clone());
        self.notes.truncate(40);
        self.unread += 1;
        if !self.open {
            self.banner = Some((Banner::Note(note), Instant::now()));
        }
    }

    /// New track → banner. Limit renewed / near the limit, low battery, timer done → notification.
    fn live_events(&mut self, app: &WidgetApp, now: Option<&Now>) {
        if self.banner.as_ref().is_some_and(|(_, t)| t.elapsed() > BANNER_TIME) {
            self.banner = None;
        }
        if let Some(n) = now {
            if n.playing && n.title != self.last_title {
                self.last_title = n.title.clone();
                if !self.open {
                    self.banner = Some((Banner::Track, Instant::now()));
                }
            }
        }

        if let Some(done) = self.pomo.tick() {
            let (body, color) = match done {
                PomoMode::Work => (tr("pomo_work_done"), Color32::from_rgb(255, 99, 82)),
                PomoMode::Break => (tr("pomo_break_done"), Color32::from_rgb(90, 210, 140)),
            };
            self.notify(NoteKind::Timer, tr("page_focus").into(), body.into(), color);
        }

        // Low battery: once per discharge (cleared when charging or back above 30 %).
        let devs = self.devices.lock().unwrap().clone();
        for d in devs {
            let key = format!("battery:{}", d.id);
            match d.level {
                Some(l) if l <= LOW_BATTERY && !d.charging => {
                    if self.alerted.insert(key) {
                        self.notify(NoteKind::Battery, d.name.clone(), tf("battery_low", l), battery_color(l));
                    }
                }
                Some(l) if l > 30 || d.charging => {
                    self.alerted.remove(&key);
                }
                _ => {}
            }
        }

        let mut events = Vec::new();
        {
            let cfg = app.cfg.lock().unwrap();
            let states = app.states.lock().unwrap();
            let alert = cfg.settings.alert_pct;
            for a in cfg.accounts.iter().filter(|a| a.enabled) {
                let Some(u) = states.get(&a.id).and_then(|s| s.usage.as_ref()) else { continue };
                let (sess, week) = split_windows(u);
                let s_used = sess.map(effective_used).unwrap_or(0.0);
                let w_used = week.map(effective_used).unwrap_or(0.0);
                // Renewals: a clear drop from a used window down to (almost) nothing.
                if let Some(&(ps, pw)) = self.prev_usage.get(&a.id) {
                    if ps >= 10.0 && s_used < 5.0 && s_used + 10.0 < ps {
                        events.push((NoteKind::Reset, a.name.clone(), tr("reset_session_note").to_string(), Color32::from_rgb(90, 210, 140)));
                    }
                    if pw >= 10.0 && w_used + 10.0 < pw {
                        events.push((NoteKind::Reset, a.name.clone(), tr("reset_week_note").to_string(), Color32::from_rgb(90, 210, 140)));
                    }
                }
                self.prev_usage.insert(a.id.clone(), (s_used, w_used));
                if s_used >= alert {
                    if self.alerted.insert(a.id.clone()) {
                        events.push((NoteKind::Alert, a.name.clone(), tf("ai_alert", format!("{s_used:.0}")), bar_color(s_used, alert)));
                    }
                } else if s_used < alert - 5.0 {
                    self.alerted.remove(&a.id);
                }
            }
        }
        for (k, t, b, c) in events {
            self.notify(k, t, b, c);
        }
    }

    /// Accounts signed in to the Codex CLI / Claude Code right now, with their 5-hour usage.
    fn active_cli(&self, app: &WidgetApp) -> Vec<(Provider, f64, Color32)> {
        let cfg = app.cfg.lock().unwrap();
        let states = app.states.lock().unwrap();
        let cli = app.cli.lock().unwrap();
        let alert = cfg.settings.alert_pct;
        let mut out = Vec::new();
        for a in cfg.accounts.iter().filter(|a| a.enabled && cli.is_active(a)) {
            if out.iter().any(|(p, _, _)| *p == a.provider) {
                continue;
            }
            let Some(u) = states.get(&a.id).and_then(|s| s.usage.as_ref()) else { continue };
            let Some(s) = split_windows(u).0 else { continue };
            let used = effective_used(s);
            let color = if used >= alert - 20.0 { bar_color(used, alert) } else { provider_color(a.provider) };
            out.push((a.provider, used, color));
        }
        out
    }

    fn collapsed_size(&self, app: &WidgetApp, now: Option<&Now>) -> Vec2 {
        let badge = if self.unread > 0 { 30.0 } else { 0.0 };
        if self.banner.is_some() {
            BANNER
        } else if self.pomo.running() {
            vec2(236.0 + badge, IDLE.y)
        } else if now.is_some_and(|n| n.playing) {
            vec2(MUSIC.x + badge, MUSIC.y)
        } else {
            let n = self.active_cli(app).len().max(1) as f32;
            vec2(IDLE.x - 60.0 + 64.0 * n + badge, IDLE.y)
        }
    }

    fn draw_collapsed(&self, app: &WidgetApp, ui: &egui::Ui, rect: Rect, a: f32, now: Option<&Now>) {
        let p = ui.painter();
        let fade = |c: Color32| c.gamma_multiply(a);
        let cy = rect.center().y;
        let t = ui.input(|i| i.time) as f32;
        let accent = self.art.as_ref().map(|(_, _, c)| *c).unwrap_or(Color32::from_rgb(120, 220, 170));

        // Unread notifications: a "+N" badge that stays until they are looked at.
        let mut right = rect.right();
        if self.unread > 0 && !matches!(self.banner, Some((Banner::Note(_), _))) {
            let b = Rect::from_center_size(pos2(rect.right() - 24.0, cy), vec2(if self.unread > 9 { 30.0 } else { 26.0 }, 18.0));
            p.rect_filled(b, 9.0, fade(Color32::from_rgb(255, 69, 58)));
            p.text(b.center(), Align2::CENTER_CENTER, format!("+{}", self.unread.min(99)), FontId::proportional(11.5), fade(Color32::WHITE));
            right -= 30.0;
        }

        match (&self.banner, now) {
            (Some((Banner::Track, _)), Some(n)) => {
                let art = Rect::from_center_size(pos2(rect.left() + 16.0 + 16.0, cy), vec2(32.0, 32.0));
                self.paint_art(ui, art, 8.0, a);
                let x = art.right() + 10.0;
                let maxw = rect.right() - 44.0 - x;
                text1(p, pos2(x, cy - 8.0), &n.title, 13.5, fade(TEXT), maxw, true);
                text1(p, pos2(x, cy + 9.0), &n.artist, 11.5, fade(DIM), maxw, false);
                eq(p, pos2(rect.right() - 26.0, cy), t, n.playing, fade(accent));
            }
            (Some((Banner::Note(note), _)), _) => {
                let c = pos2(rect.left() + 30.0, cy);
                note_icon(p, c, note, a);
                let x = c.x + 22.0;
                let maxw = rect.right() - 20.0 - x;
                text1(p, pos2(x, cy - 8.0), &note.title, 13.5, fade(TEXT), maxw, true);
                text1(p, pos2(x, cy + 9.0), &note.body, 11.5, fade(note.color), maxw, false);
            }
            _ if self.pomo.running() => {
                let c = pos2(rect.left() + 24.0, cy);
                ring(p, c, 8.0, self.pomo.progress(), fade(self.pomo.color()));
                let label = if self.pomo.mode == PomoMode::Work { tr("pomo_work") } else { tr("pomo_break") };
                p.text(pos2(c.x + 16.0, cy), Align2::LEFT_CENTER, label, FontId::proportional(12.5), fade(NAME));
                p.text(
                    pos2(right - 18.0, cy),
                    Align2::RIGHT_CENTER,
                    mmss(self.pomo.remaining().as_secs_f64()),
                    FontId::monospace(13.5),
                    fade(self.pomo.color()),
                );
            }
            (_, Some(n)) if n.playing => {
                let art = Rect::from_center_size(pos2(rect.left() + 14.0 + 11.0, cy), vec2(22.0, 22.0));
                self.paint_art(ui, art, 6.0, a);
                let x = art.right() + 9.0;
                text1(p, pos2(x, cy), &n.title, 12.5, fade(NAME), right - 42.0 - x, false);
                eq(p, pos2(right - 22.0, cy), t, true, fade(accent));
            }
            _ => {
                p.text(
                    pos2(rect.left() + 20.0, cy),
                    Align2::LEFT_CENTER,
                    Local::now().format("%H:%M").to_string(),
                    FontId::proportional(14.0),
                    fade(TEXT),
                );
                // The accounts the CLIs are using right now (fallback: the busiest one).
                let mut items = self.active_cli(app);
                if items.is_empty() {
                    if let Some((u, c)) = busiest(app) {
                        items.push((Provider::Codex, u, c));
                    }
                }
                let mut x = right - 22.0;
                for (_, used, color) in items.iter().rev() {
                    let c = pos2(x, cy);
                    ring(p, c, 8.0, (*used / 100.0) as f32, fade(*color));
                    p.text(
                        pos2(c.x - 13.0, cy),
                        Align2::RIGHT_CENTER,
                        format!("{used:.0}%"),
                        FontId::proportional(12.5),
                        fade(if *used >= 1.0 { *color } else { DIM }),
                    );
                    x -= 64.0;
                }
            }
        }
    }

    fn paint_art(&self, ui: &egui::Ui, r: Rect, radius: f32, a: f32) {
        match &self.art {
            Some((_, tex, _)) => {
                egui::Image::new((tex.id(), r.size()))
                    .corner_radius(radius)
                    .tint(Color32::WHITE.gamma_multiply(a))
                    .paint_at(ui, r);
            }
            None => {
                ui.painter().rect_filled(r, radius, Color32::from_white_alpha((30.0 * a) as u8));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "♪", FontId::proportional(r.height() * 0.5), DIM.gamma_multiply(a));
            }
        }
    }

    fn content(&mut self, app: &mut WidgetApp, ui: &mut egui::Ui, settings: bool, now: Option<&Now>) {
        if settings {
            app.top_bar(ui, true);
            app.settings_view(ui);
            return;
        }
        self.header(app, ui, now);
        ui.add_space(12.0);
        match self.page {
            Page::Media => self.media_page(ui, now),
            Page::Focus => self.focus_page(ui),
            Page::Notes => self.notes_page(ui),
            Page::Ai => {
                egui::ScrollArea::vertical()
                    .max_height(MAX_CONTENT_H - 40.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| app.accounts_view(ui));
            }
        }
        if let Some((msg, err, t)) = &app.toast {
            if t.elapsed() < Duration::from_secs(8) {
                ui.add_space(6.0);
                ui.add(egui::Label::new(
                    RichText::new(msg).size(11.0).color(if *err { Color32::from_rgb(255, 140, 120) } else { Color32::from_rgb(120, 220, 160) }),
                ).wrap());
            } else {
                app.toast = None;
            }
        }
    }

    /// Page switcher on the left; device batteries and round icon buttons on the right.
    fn header(&mut self, app: &mut WidgetApp, ui: &mut egui::Ui, now: Option<&Now>) {
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            if let Some(p) = page_switch(ui, self.page) {
                self.page = p;
                self.page_chosen = true;
            }
            app.update_badge(ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if round_btn(ui, Glyph::Gear, tr("settings")).clicked() {
                    app.toggle_settings();
                }
                if self.page == Page::Ai {
                    if round_btn(ui, Glyph::Refresh, tr("refresh_now")).clicked() {
                        app.refresh();
                    }
                    let r = round_btn(ui, Glyph::Plus, tr("add_account"));
                    egui::Popup::menu(&r).show(|ui| app.add_menu(ui));
                }
                let _ = now;
                // Bell: notifications, with the unread count.
                let bell = round_btn_on(ui, Glyph::Bell, tr("notes_title"), self.page == Page::Notes);
                if self.unread > 0 {
                    let c = bell.rect.right_top() + vec2(-6.0, 7.0);
                    ui.painter().circle_filled(c, 7.0, Color32::from_rgb(255, 69, 58));
                    ui.painter().text(c, Align2::CENTER_CENTER, self.unread.min(9).to_string(), FontId::proportional(9.5), Color32::WHITE);
                }
                if bell.clicked() {
                    self.page = if self.page == Page::Notes { Page::Media } else { Page::Notes };
                    self.page_chosen = true;
                }
                ui.add_space(4.0);
                let devs = self.devices.lock().unwrap().clone();
                for d in devs.iter().rev() {
                    device_chip(ui, d);
                }
            });
        });
    }

    /// Cover · title · artist · progress · controls.
    fn media_page(&mut self, ui: &mut egui::Ui, now: Option<&Now>) {
        let Some(n) = now else {
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("♪").size(26.0).color(Color32::from_white_alpha(60)));
                ui.label(RichText::new(tr("no_media")).size(13.0).color(DIM));
            });
            ui.add_space(12.0);
            return;
        };
        let accent = self.art.as_ref().map(|(_, _, c)| *c).unwrap_or(Color32::WHITE);

        // Paperclip on but no player window found (e.g. minimised).
        if self.video_on {
            ui.label(RichText::new(tr("video_no_window")).size(11.5).color(DIM));
            ui.add_space(10.0);
        }

        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
            self.paint_art(ui, r, 14.0, ui.opacity());
            // Paperclip on the cover's top-left corner: turns the cover into the live video.
            self.clip_button(ui, r.left_top() + vec2(5.0, 5.0));
            ui.add_space(8.0);
            ui.vertical(|ui| {
                self.media_info(ui, n, accent, DIM, true);
            });
        });

        // Synced lyrics (the speech-bubble button next to the controls turns them off/on).
        if !self.lyrics_on {
            ui.add_space(4.0);
            return;
        }
        match self.lyrics.get(&n.title, &n.artist, n.duration, ui.ctx()) {
            lyrics::State::Ready(lines) => {
                ui.add_space(14.0);
                self.lyrics_view(ui, &lines, n.pos_now(), accent);
            }
            lyrics::State::Loading => {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(tr("lyrics_loading")).size(11.0).color(DIM)));
            }
            lyrics::State::None => {}
        }
        ui.add_space(4.0);
    }

    /// Paperclip toggle (video on/off) at `at` (top-left), on a dark disc so it reads over images.
    fn clip_button(&mut self, ui: &mut egui::Ui, at: Pos2) {
        let r = Rect::from_min_size(at, vec2(26.0, 26.0));
        ui.painter().circle_filled(r.center(), 13.0, Color32::from_black_alpha(150));
        let tip = if self.video_on { tr("video_off") } else { tr("video_on") };
        if round_btn_at(ui, r, Glyph::Clip, tip, self.video_on).clicked() {
            self.video_on = !self.video_on;
            self.video_lookup = None;
        }
    }

    /// Title, artist, progress bar with times, and the transport buttons.
    /// `lyrics_btn`: show the lyrics on/off button at the end of the controls row.
    fn media_info(&mut self, ui: &mut egui::Ui, n: &Now, accent: Color32, sub: Color32, lyrics_btn: bool) {
                let w = ui.available_width();
                ui.set_width(w);
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(&n.title).size(16.0).strong().color(TEXT)).truncate());
                ui.add(egui::Label::new(RichText::new(&n.artist).size(12.5).color(sub)).truncate());
                ui.add_space(10.0);

                // Progress
                let pos = n.pos_now();
                let (bar_r, _) = ui.allocate_exact_size(vec2(w, 6.0), Sense::hover());
                let track = Rect::from_center_size(bar_r.center(), vec2(w, 4.0));
                ui.painter().rect_filled(track, 2.0, Color32::from_white_alpha(36));
                if n.duration > 0.0 {
                    let f = (pos / n.duration).clamp(0.0, 1.0) as f32;
                    let mut fill = track;
                    fill.set_width((track.width() * f).max(4.0));
                    ui.painter().rect_filled(fill, 2.0, accent);
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(mmss(pos)).size(10.5).color(DIM));
                    if n.duration > 0.0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("-{}", mmss(n.duration - pos))).size(10.5).color(DIM));
                        });
                    }
                });

                // Controls
                let row = ui.horizontal(|ui| {
                    let total = 3.0 * 36.0 + 2.0 * 14.0;
                    ui.add_space(((w - total) / 2.0).max(0.0));
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if media_btn(ui, Icon::Prev, 36.0).clicked() {
                        self.send(Cmd::Prev);
                    }
                    if media_btn(ui, if n.playing { Icon::Pause } else { Icon::Play }, 36.0).clicked() {
                        self.send(Cmd::PlayPause);
                    }
                    if media_btn(ui, Icon::Next, 36.0).clicked() {
                        self.send(Cmd::Next);
                    }
                });
                if lyrics_btn {
                    let r = row.response.rect;
                    let b = Rect::from_center_size(pos2(r.left() + w - 14.0, r.center().y), vec2(28.0, 28.0));
                    let tip = if self.lyrics_on { tr("lyrics_hide") } else { tr("lyrics_show") };
                    if round_btn_at(ui, b, Glyph::Lyrics, tip, self.lyrics_on).clicked() {
                        self.lyrics_on = !self.lyrics_on;
                        self.lyrics_toggled = true;
                    }
                }
    }

    /// Video mode: the video fills the open island; header on top and track info + controls at
    /// the bottom are drawn over it on dark gradients.
    fn video_overlay(&mut self, app: &mut WidgetApp, ui: &mut egui::Ui, rect: Rect, n: &Now, radius: f32) {
        let a = self.content_a * self.content_a;
        let p = ui.painter().with_clip_rect(rect);
        gradient(&p, Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 78.0)), 0.62 * a, 0.0);
        // Fades into the solid rounded strip at the bottom, so there's no visible edge.
        let video_bottom = rect.bottom() - radius;
        gradient(&p, Rect::from_min_max(pos2(rect.left(), video_bottom - 150.0), pos2(rect.right(), video_bottom + 1.0)), 0.0, 0.97 * a.max(0.0));
        let accent = self.art.as_ref().map(|(_, _, c)| *c).unwrap_or(Color32::WHITE);

        let cw = rect.width() - 2.0 * PAD;
        // Paperclip stays in the top-left corner (of the video now), the header follows it.
        let clip_at = pos2(rect.left() + PAD, PAD * 0.7 + 1.0);
        let top = Rect::from_min_size(pos2(rect.left() + PAD + 34.0, PAD * 0.7), vec2(cw - 34.0, 30.0));
        let mut head = ui.new_child(egui::UiBuilder::new().max_rect(top).layout(Layout::left_to_right(Align::Center)));
        head.set_clip_rect(rect);
        head.multiply_opacity(a);
        self.header(app, &mut head, Some(n));
        let mut clip_ui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(clip_at, vec2(28.0, 28.0))));
        clip_ui.multiply_opacity(a);
        self.clip_button(&mut clip_ui, clip_at);

        // Info block: measured on the previous frame isn't needed — it has a fixed shape (~118 px).
        let info = Rect::from_min_size(pos2(rect.left() + PAD, rect.bottom() - 128.0), vec2(cw, 120.0));
        let mut bottom = ui.new_child(egui::UiBuilder::new().max_rect(info).layout(Layout::top_down(Align::Min)));
        bottom.set_clip_rect(rect);
        bottom.multiply_opacity(a);
        self.media_info(&mut bottom, n, accent, Color32::from_rgb(215, 218, 225), false);
    }

    /// Three lines around the current one; the view glides from line to line.
    fn lyrics_view(&mut self, ui: &mut egui::Ui, lines: &[lyrics::Line], pos: f64, accent: Color32) {
        const LINE_H: f32 = 26.0;
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, LINE_H * 3.2), Sense::hover());
        let cur = lyrics::current(lines, pos + 0.25).map(|i| i as f32).unwrap_or(-1.0);
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        if (cur - self.lyric_y).abs() > 6.0 {
            self.lyric_y = cur; // seek: jump
        } else {
            self.lyric_y += (cur - self.lyric_y) * (dt * 9.0).min(1.0);
        }
        if (cur - self.lyric_y).abs() > 0.002 {
            ui.ctx().request_repaint();
        }
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let base = ui.opacity();
        let first = (self.lyric_y.floor() as i64 - 2).max(0) as usize;
        for i in first..(first + 6).min(lines.len()) {
            let d = i as f32 - self.lyric_y;
            let y = r.center().y + d * LINE_H;
            if (y - r.center().y).abs() > r.height() / 2.0 + LINE_H {
                continue;
            }
            let near = (1.0 - d.abs()).clamp(0.0, 1.0);
            let size = 13.0 + 3.5 * near;
            let alpha = (1.0 - d.abs() * 0.55).clamp(0.12, 1.0) * base;
            let text = if lines[i].text.is_empty() { "♪".to_string() } else { lines[i].text.clone() };
            let color = if near > 0.5 { Color32::WHITE } else { NAME };
            let mut job = egui::text::LayoutJob::single_section(
                text,
                egui::TextFormat { font_id: FontId::proportional(size), color: color.gamma_multiply(alpha), ..Default::default() },
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(w - 8.0);
            job.halign = Align::Center;
            let g = p.layout_job(job);
            let at = pos2(r.center().x, y - g.size().y / 2.0);
            if near > 0.5 {
                // Soft glow in the cover's colour behind the current line.
                p.rect_filled(
                    Rect::from_center_size(pos2(r.center().x, y), vec2(g.size().x + 26.0, g.size().y + 6.0)),
                    12.0,
                    accent.gamma_multiply(0.10 * alpha * near),
                );
            }
            p.galley(at, g, color);
        }
    }

    /// Part of the source window that is the video (None = all of it, e.g. Picture-in-Picture).
    fn video_crop(&self) -> Option<[i32; 4]> {
        if self.video_pip {
            return None;
        }
        let src = self.host.as_ref()?.src();
        let (_, found) = self.finder.as_ref()?;
        found.lock().unwrap().filter(|(h, _)| *h == src).map(|(_, r)| r)
    }

    /// Height / width of what is shown, kept within sensible island proportions.
    fn video_aspect(&self) -> f32 {
        let a = match (self.video_crop(), self.host.as_ref()) {
            (Some([l, t, r, b]), _) => (b - t) as f32 / (r - l).max(1) as f32,
            (None, Some(h)) => {
                let (w, hh) = h.source_size();
                if w > 0 { hh as f32 / w as f32 } else { 9.0 / 16.0 }
            }
            _ => 9.0 / 16.0,
        };
        a.clamp(0.42, 0.75)
    }

    /// Pomodoro: ring with the time left, controls and presets.
    fn focus_page(&mut self, ui: &mut egui::Ui) {
        let color = self.pomo.color();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(132.0, 132.0), Sense::hover());
            let p = ui.painter();
            let c = r.center();
            p.circle_stroke(c, 58.0, Stroke::new(7.0, Color32::from_white_alpha(22)));
            let f = self.pomo.progress().clamp(0.0, 1.0);
            if f > 0.002 {
                let n = (96.0 * f).ceil().max(2.0) as usize;
                let pts: Vec<Pos2> = (0..=n)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f * i as f32 / n as f32;
                        c + vec2(a.cos(), a.sin()) * 58.0
                    })
                    .collect();
                p.add(egui::Shape::line(pts, Stroke::new(7.0, color)));
            }
            p.text(c - vec2(0.0, 6.0), Align2::CENTER_CENTER, mmss(self.pomo.remaining().as_secs_f64()), FontId::proportional(30.0), TEXT);
            let label = if self.pomo.mode == PomoMode::Work { tr("pomo_work") } else { tr("pomo_break") };
            p.text(c + vec2(0.0, 22.0), Align2::CENTER_CENTER, label, FontId::proportional(12.0), color);

            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.add_space(14.0);
                ui.label(RichText::new(tf("pomo_rounds", self.pomo.rounds)).size(12.0).color(DIM));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let start = if self.pomo.running() { tr("pomo_pause") } else { tr("pomo_start") };
                    let main = egui::Button::new(RichText::new(start).size(13.0).strong().color(Color32::BLACK))
                        .fill(color)
                        .corner_radius(14)
                        .min_size(vec2(96.0, 30.0));
                    if ui.add(main).clicked() {
                        self.pomo.toggle();
                    }
                    let soft = |t: &str| {
                        egui::Button::new(RichText::new(t).size(12.5).color(TEXT))
                            .fill(Color32::from_white_alpha(18))
                            .corner_radius(14)
                            .min_size(vec2(0.0, 30.0))
                    };
                    if ui.add(soft(tr("pomo_reset"))).clicked() {
                        self.pomo.reset();
                    }
                    if ui.add(soft(tr("pomo_skip"))).clicked() {
                        self.pomo.skip();
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    for (w, b) in [(25u64, 5u64), (50, 10), (15, 3)] {
                        let on = self.pomo.work_min == w && self.pomo.break_min == b;
                        if ui.add(segment(&format!("{w}/{b}"), on)).clicked() {
                            self.pomo.preset(w, b);
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
        if self.pomo.running() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Newest first; looking at the list marks everything as read.
    fn notes_page(&mut self, ui: &mut egui::Ui) {
        self.unread = 0;
        if self.notes.is_empty() {
            ui.add_space(6.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(tr("notes_empty")).size(13.0).color(DIM)));
            ui.add_space(10.0);
            return;
        }
        let mut clear = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("notes_title")).size(12.0).strong().color(DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new(tr("notes_clear")).size(11.5).color(DIM)).frame(false)).clicked() {
                    clear = true;
                }
            });
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical().max_height(MAX_CONTENT_H - 80.0).auto_shrink([false, true]).show(ui, |ui| {
            for n in &self.notes {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r.shrink2(vec2(0.0, 2.0)), 12.0, Color32::from_white_alpha(10));
                note_icon(p, pos2(r.left() + 22.0, r.center().y), n, 1.0);
                let x = r.left() + 44.0;
                let ago = (Local::now() - n.at).num_seconds();
                let when = if ago < 60 { tr("just_now").to_string() } else { tf("ago", fmt_secs(ago)) };
                let g = p.layout_no_wrap(when, FontId::proportional(10.5), DIM);
                let tw = g.size().x;
                p.galley(pos2(r.right() - 12.0 - tw, r.top() + 9.0), g, DIM);
                text1(p, pos2(x, r.center().y - 8.0), &n.title, 13.0, TEXT, r.right() - 24.0 - tw - x, true);
                text1(p, pos2(x, r.center().y + 9.0), &n.body, 11.5, n.color, r.right() - 16.0 - x, false);
            }
        });
        if clear {
            self.notes.clear();
        }
    }

    /// Finds the player's window and keeps the video window under the island in sync with it.
    fn sync_video(&mut self, app: &WidgetApp, ctx: &egui::Context, now: Option<&Now>, vid: bool, rect: Rect, radius: f32) {
        if !self.video_on || now.is_none() {
            self.host = None;
            return;
        }
        let (Some(n), Some(own)) = (now, app.hwnd) else { return };
        // Find (or re-find) the player's window every few seconds.
        if self.video_lookup.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.video_lookup = Some(Instant::now());
            match video::find_window(&n.app, &n.title, own) {
                Some(s) => {
                    if self.host.as_ref().map(|h| h.src()) != Some(s.hwnd) {
                        self.host = video::Host::new(s.hwnd);
                    }
                    self.video_pip = s.pip;
                    // Where the video sits inside a browser tab (page area / YouTube player).
                    if !s.pip {
                        let (tx, _) = self.finder.get_or_insert_with(video::spawn_finder);
                        let _ = tx.send(s.hwnd);
                    }
                }
                None => self.host = None,
            }
        }
        let crop = self.video_crop();
        let Some(host) = self.host.as_mut() else { return };
        if !vid || self.content_a < 0.02 {
            host.hide();
            return;
        }
        // Island rect → screen pixels.
        use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::ClientToScreen};
        let mut o = POINT { x: 0, y: 0 };
        unsafe {
            ClientToScreen(own as _, &mut o);
        }
        let ppp = ctx.pixels_per_point();
        // The video ends one corner-radius above the bottom (the island draws the rounded strip).
        let screen = [
            o.x + (rect.left() * ppp).round() as i32,
            o.y + (rect.top() * ppp).round() as i32,
            o.x + (rect.right() * ppp).round() as i32,
            o.y + ((rect.bottom() - radius) * ppp).round() as i32,
        ];
        host.show(own, screen, crop, (self.content_a.powi(2) * 255.0) as u8);
    }
}

// ------------------------------------------------------------------ drawing

/// Capsule hanging from the top edge: square top, rounded bottom, and a concave shoulder on each
/// side that blends it into the screen edge.
/// `body_a`: opacity of the body (0 in video mode, where the video window shows through).
fn draw_capsule(p: &egui::Painter, rect: Rect, radius: f32, shoulder: f32, feather: f32, body_a: f32) {
    let r = radius.round().clamp(0.0, 255.0) as u8;
    let cr = CornerRadius { nw: 0, ne: 0, sw: r, se: r };
    if body_a > 0.01 {
        let shadow = egui::epaint::Shadow { offset: [0, 8], blur: 26, spread: 0, color: Color32::from_black_alpha((130.0 * body_a) as u8) };
        p.add(shadow.as_shape(rect, cr));
        // Extend a little above the window edge so no seam shows at the top.
        let body = Rect::from_min_max(pos2(rect.left(), rect.top() - 2.0), rect.max);
        p.rect_filled(body, cr, FILL.gamma_multiply(body_a));
    }
    let e = shoulder.min(rect.height() * 0.9).max(0.0);
    if e > 0.5 {
        p.add(shoulder_mesh(pos2(rect.left(), rect.top()), e, false, feather));
        p.add(shoulder_mesh(pos2(rect.right(), rect.top()), e, true, feather));
    }
}

/// Vertical black gradient (alpha at the top → alpha at the bottom) for legibility over video.
fn gradient(p: &egui::Painter, r: Rect, top: f32, bottom: f32) {
    let mut m = egui::Mesh::default();
    let c = |a: f32| Color32::from_black_alpha((a.clamp(0.0, 1.0) * 255.0) as u8);
    m.colored_vertex(r.left_top(), c(top));
    m.colored_vertex(r.right_top(), c(top));
    m.colored_vertex(r.right_bottom(), c(bottom));
    m.colored_vertex(r.left_bottom(), c(bottom));
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

/// Concave fillet between the top edge and a side of the capsule. Fan from the corner `c`, with a
/// thin transparent fringe along the curve for anti-aliasing.
fn shoulder_mesh(c: Pos2, e: f32, right: bool, feather: f32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    let dir = if right { 1.0 } else { -1.0 };
    let center = pos2(c.x + dir * e, c.y + e);
    let n = 16;
    mesh.colored_vertex(pos2(c.x, c.y - 2.0), FILL); // 0: corner (slightly above the edge)
    for i in 0..=n {
        let t = i as f32 / n as f32;
        // From the point on the capsule side (c.x, c.y + e) to the point on the top edge.
        let ang = std::f32::consts::FRAC_PI_2 * t;
        let pt = pos2(center.x - dir * e * ang.cos(), center.y - e * ang.sin());
        let towards = (center - pt).normalized();
        mesh.colored_vertex(pt, FILL);
        mesh.colored_vertex(pt + towards * feather, Color32::TRANSPARENT);
    }
    for i in 0..n {
        let (a, b) = (1 + 2 * i as u32, 1 + 2 * (i as u32 + 1));
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, b, b + 1);
        mesh.add_triangle(a, b + 1, a + 1);
    }
    egui::Shape::mesh(mesh)
}

/// One line of text, cut with "…" when it doesn't fit.
fn text1(p: &egui::Painter, left_center: Pos2, s: &str, size: f32, color: Color32, max_w: f32, strong: bool) {
    let mut job = egui::text::LayoutJob::single_section(
        s.to_string(),
        egui::TextFormat { font_id: FontId::proportional(size), color, ..Default::default() },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(10.0));
    let g = p.layout_job(job);
    let pos = pos2(left_center.x, left_center.y - g.size().y / 2.0);
    if strong {
        // Faux-bold: a second pass shifted by a fraction of a pixel.
        p.galley(pos + vec2(0.35, 0.0), g.clone(), color);
    }
    p.galley(pos, g, color);
}

/// Four little bars dancing to the music (flat when paused).
fn eq(p: &egui::Painter, center: Pos2, t: f32, playing: bool, color: Color32) {
    let speeds = [5.1, 7.3, 6.2, 8.4];
    let w = 2.6;
    let gap = 2.4;
    let total = 4.0 * w + 3.0 * gap;
    for (i, s) in speeds.iter().enumerate() {
        let h = if playing { 4.0 + 9.0 * ((t * s + i as f32 * 1.7).sin() * 0.5 + 0.5) } else { 3.0 };
        let x = center.x - total / 2.0 + i as f32 * (w + gap);
        let r = Rect::from_min_max(pos2(x, center.y - h / 2.0), pos2(x + w, center.y + h / 2.0));
        p.rect_filled(r, w / 2.0, color);
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Pause,
    Next,
    Prev,
}

/// Round media button with a drawn icon (font glyphs for these vary too much).
fn media_btn(ui: &mut egui::Ui, icon: Icon, size: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let p = ui.painter();
    let hover = resp.hovered();
    if hover {
        p.circle_filled(r.center(), size / 2.0, Color32::from_white_alpha(22));
    }
    let c = r.center();
    let col = if hover { Color32::WHITE } else { TEXT };
    let tri = |p: &egui::Painter, x: f32, w: f32, h: f32, left: bool| {
        let pts = if left {
            vec![pos2(x + w, c.y - h / 2.0), pos2(x + w, c.y + h / 2.0), pos2(x, c.y)]
        } else {
            vec![pos2(x, c.y - h / 2.0), pos2(x, c.y + h / 2.0), pos2(x + w, c.y)]
        };
        p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    };
    match icon {
        Icon::Play => tri(p, c.x - 5.0, 13.0, 15.0, false),
        Icon::Pause => {
            p.rect_filled(Rect::from_center_size(pos2(c.x - 4.0, c.y), vec2(4.0, 15.0)), 1.5, col);
            p.rect_filled(Rect::from_center_size(pos2(c.x + 4.0, c.y), vec2(4.0, 15.0)), 1.5, col);
        }
        Icon::Next => {
            tri(p, c.x - 9.0, 9.0, 11.0, false);
            tri(p, c.x - 1.0, 9.0, 11.0, false);
            p.rect_filled(Rect::from_center_size(pos2(c.x + 9.5, c.y), vec2(2.2, 11.0)), 1.0, col);
        }
        Icon::Prev => {
            tri(p, c.x - 8.0, 9.0, 11.0, true);
            tri(p, c.x, 9.0, 11.0, true);
            p.rect_filled(Rect::from_center_size(pos2(c.x - 9.5, c.y), vec2(2.2, 11.0)), 1.0, col);
        }
    }
    resp
}

fn battery_color(level: u8) -> Color32 {
    if level <= 15 {
        Color32::from_rgb(255, 95, 85)
    } else if level <= 30 {
        Color32::from_rgb(255, 200, 90)
    } else {
        Color32::from_rgb(100, 220, 130)
    }
}

/// Simple line drawings so the device type reads at a glance.
fn device_icon(p: &egui::Painter, c: Pos2, h: f32, kind: devices::Kind, color: Color32) {
    let s = Stroke::new((h / 12.0).max(1.2), color);
    match kind {
        devices::Kind::Mouse => {
            let body = Rect::from_center_size(c, vec2(h * 0.62, h));
            p.rect_stroke(body, h * 0.31, s, egui::StrokeKind::Middle);
            // Split between the buttons + scroll wheel.
            p.line_segment([pos2(c.x, body.top()), pos2(c.x, body.top() + h * 0.38)], s);
            p.line_segment([pos2(body.left(), body.top() + h * 0.38), pos2(body.right(), body.top() + h * 0.38)], Stroke::new(s.width * 0.7, color.gamma_multiply(0.6)));
            p.rect_filled(Rect::from_center_size(pos2(c.x, body.top() + h * 0.2), vec2(s.width * 1.4, h * 0.16)), s.width, color);
        }
        devices::Kind::Headset => {
            let r = h * 0.42;
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 20.0;
                    pos2(c.x + r * a.cos(), c.y + h * 0.05 + r * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, s));
            for dx in [-r, r] {
                p.rect_filled(Rect::from_center_size(pos2(c.x + dx, c.y + h * 0.22), vec2(h * 0.2, h * 0.36)), h * 0.06, color);
            }
        }
    }
}

/// Battery outline with a coloured fill (and a bolt while charging).
fn battery_glyph(p: &egui::Painter, c: Pos2, level: u8, charging: bool, a: f32) {
    let body = Rect::from_center_size(c, vec2(24.0, 12.0));
    p.rect_stroke(body, 3.0, Stroke::new(1.2, Color32::from_white_alpha((150.0 * a) as u8)), egui::StrokeKind::Middle);
    p.rect_filled(
        Rect::from_center_size(pos2(body.right() + 2.2, c.y), vec2(2.0, 5.0)),
        1.0,
        Color32::from_white_alpha((150.0 * a) as u8),
    );
    let mut fill = body.shrink(2.2);
    fill.set_width((fill.width() * level as f32 / 100.0).max(2.0));
    p.rect_filled(fill, 1.5, battery_color(level).gamma_multiply(a));
    if charging {
        let pts = vec![
            pos2(c.x + 1.5, c.y - 6.0),
            pos2(c.x - 3.5, c.y + 1.0),
            pos2(c.x - 0.2, c.y + 1.0),
            pos2(c.x - 1.5, c.y + 6.0),
            pos2(c.x + 3.5, c.y - 1.0),
            pos2(c.x + 0.2, c.y - 1.0),
        ];
        p.add(egui::Shape::closed_line(pts, Stroke::new(1.3, Color32::WHITE.gamma_multiply(a))));
    }
}

/// Header chip: device icon · battery · %, laid out from measured widths; name on hover.
fn device_chip(ui: &mut egui::Ui, d: &devices::Device) {
    let label = match d.level {
        Some(l) => format!("{l}%"),
        None => tr("device_asleep").to_string(),
    };
    let color = d.level.map(battery_color).unwrap_or(DIM);
    let g = ui.painter().layout_no_wrap(label, FontId::proportional(11.5), color);
    let battery_w = if d.level.is_some() { 24.0 + 3.0 + 6.0 } else { 0.0 };
    let w = 10.0 + 11.0 + 7.0 + battery_w + g.size().x + 10.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 13.0, Color32::from_white_alpha(if resp.hovered() { 22 } else { 13 }));
    let cy = r.center().y;
    let mut x = r.left() + 10.0;
    device_icon(p, pos2(x + 5.5, cy), 13.0, d.kind, NAME);
    x += 11.0 + 7.0;
    if let Some(l) = d.level {
        battery_glyph(p, pos2(x + 12.0, cy), l, d.charging, 1.0);
        x += battery_w;
    }
    p.galley(pos2(x, cy - g.size().y / 2.0), g, color);
    let tip = match d.level {
        Some(l) if d.charging => format!("{}\n{}", d.name, tf("battery_charging", l)),
        Some(l) => format!("{}\n{}", d.name, tf("battery_pct", l)),
        None => format!("{}\n{}", d.name, tr("device_asleep_tip")),
    };
    resp.on_hover_text(tip);
}

/// Segmented control: a pill track with a lighter pill under the selected page.
fn page_switch(ui: &mut egui::Ui, current: Page) -> Option<Page> {
    let items = [(Page::Media, tr("page_media")), (Page::Ai, tr("page_ai")), (Page::Focus, tr("page_focus"))];
    let font = FontId::proportional(12.5);
    let galleys: Vec<_> = items.iter().map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), TEXT)).collect();
    let seg_w: Vec<f32> = galleys.iter().map(|g| g.size().x + 30.0).collect();
    let (track, _) = ui.allocate_exact_size(vec2(seg_w.iter().sum::<f32>() + 6.0, 28.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(track, 14.0, Color32::from_white_alpha(12));
    let mut x = track.left() + 3.0;
    let mut picked = None;
    for (i, (page, _)) in items.iter().enumerate() {
        let seg = Rect::from_min_size(pos2(x, track.top() + 3.0), vec2(seg_w[i], track.height() - 6.0));
        let resp = ui.interact(seg, ui.id().with(("page", i)), Sense::click());
        let on = *page == current;
        if on {
            p.rect_filled(seg, 11.0, Color32::from_white_alpha(38));
        } else if resp.hovered() {
            p.rect_filled(seg, 11.0, Color32::from_white_alpha(14));
        }
        // Small glyph before the label: a note for media, a ring for AI.
        let gc = pos2(seg.left() + 13.0, seg.center().y);
        let col = if on { Color32::WHITE } else { DIM };
        match page {
            Page::Media => {
                p.circle_filled(gc + vec2(-1.5, 3.0), 2.6, col);
                p.line_segment([gc + vec2(1.0, 3.0), gc + vec2(1.0, -5.0)], Stroke::new(1.4, col));
                p.line_segment([gc + vec2(1.0, -5.0), gc + vec2(4.5, -3.5)], Stroke::new(1.4, col));
            }
            Page::Ai => {
                p.circle_stroke(gc, 4.5, Stroke::new(1.6, col.gamma_multiply(0.45)));
                ring(&p, gc, 4.5, 0.65, col);
            }
            Page::Focus | Page::Notes => {
                // Stopwatch: ring + crown + hand.
                p.circle_stroke(gc + vec2(0.0, 1.0), 4.6, Stroke::new(1.5, col));
                p.line_segment([gc + vec2(0.0, -5.5), gc + vec2(0.0, -4.0)], Stroke::new(1.5, col));
                p.line_segment([gc + vec2(0.0, 1.0), gc + vec2(2.2, -1.2)], Stroke::new(1.4, col));
            }
        }
        let g = galleys[i].clone();
        p.galley_with_override_text_color(pos2(seg.left() + 22.0, seg.center().y - g.size().y / 2.0), g, col);
        if resp.clicked() && !on {
            picked = Some(*page);
        }
        x += seg_w[i];
    }
    picked
}

#[derive(Clone, Copy)]
enum Glyph {
    Gear,
    Refresh,
    Plus,
    Clip,
    Bell,
    /// Speech bubble with lines: lyrics.
    Lyrics,
}

/// Round coloured icon for a notification.
fn note_icon(p: &egui::Painter, c: Pos2, n: &Note, a: f32) {
    let col = n.color.gamma_multiply(a);
    p.circle_filled(c, 13.0, n.color.gamma_multiply(0.18 * a));
    match n.kind {
        NoteKind::Reset => {
            // Full ring + check-like tick: "renewed".
            p.circle_stroke(c, 6.5, Stroke::new(2.0, col));
            p.line_segment([c + vec2(-3.0, 0.2), c + vec2(-0.8, 2.6)], Stroke::new(2.0, col));
            p.line_segment([c + vec2(-0.8, 2.6), c + vec2(3.4, -2.4)], Stroke::new(2.0, col));
        }
        NoteKind::Alert => {
            p.text(c, Align2::CENTER_CENTER, "!", FontId::proportional(15.0), col);
        }
        NoteKind::Battery => device_icon(p, c, 14.0, devices::Kind::Mouse, col),
        NoteKind::Timer => {
            p.circle_stroke(c + vec2(0.0, 1.0), 6.0, Stroke::new(1.8, col));
            p.line_segment([c + vec2(0.0, 1.0), c + vec2(0.0, -2.5)], Stroke::new(1.8, col));
            p.line_segment([c + vec2(0.0, -6.5), c + vec2(0.0, -5.0)], Stroke::new(1.8, col));
        }
    }
}

fn round_btn(ui: &mut egui::Ui, g: Glyph, tip: &str) -> egui::Response {
    round_btn_on(ui, g, tip, false)
}

/// 28 px round button with a drawn glyph; `on` keeps it highlighted (toggle).
fn round_btn_on(ui: &mut egui::Ui, g: Glyph, tip: &str, on: bool) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    round_btn_at(ui, r, g, tip, on)
}

/// The round button drawn into a given rect (also used on top of images).
fn round_btn_at(ui: &mut egui::Ui, r: Rect, g: Glyph, tip: &str, on: bool) -> egui::Response {
    let resp = ui.interact(r, ui.id().with(("round_btn", r.min.x as i32, r.min.y as i32)), Sense::click());
    let p = ui.painter();
    let c = r.center();
    let rad = r.width() / 2.0;
    if on {
        p.circle_filled(c, rad, Color32::from_white_alpha(46));
    } else if resp.hovered() {
        p.circle_filled(c, rad, Color32::from_white_alpha(20));
    }
    let col = if on || resp.hovered() { Color32::WHITE } else { NAME };
    let s = Stroke::new(1.6, col);
    match g {
        Glyph::Plus => {
            p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
            p.line_segment([c + vec2(0.0, -5.0), c + vec2(0.0, 5.0)], s);
        }
        Glyph::Refresh => {
            let r0 = 5.5;
            let (a0, a1) = (-0.4f32, 4.6f32);
            let pts: Vec<Pos2> = (0..=24).map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / 24.0;
                c + vec2(a.cos(), a.sin()) * r0
            }).collect();
            p.add(egui::Shape::line(pts, s));
            // Arrow head at the start of the arc, pointing clockwise.
            let tip_pt = c + vec2(a0.cos(), a0.sin()) * r0;
            p.add(egui::Shape::convex_polygon(
                vec![tip_pt + vec2(-3.2, -2.6), tip_pt + vec2(3.0, -2.2), tip_pt + vec2(0.2, 2.6)],
                col,
                Stroke::NONE,
            ));
        }
        Glyph::Gear => {
            for i in 0..8 {
                let a = std::f32::consts::TAU * i as f32 / 8.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 4.5, c + d * 7.2], Stroke::new(2.3, col));
            }
            p.circle_stroke(c, 4.8, Stroke::new(1.8, col));
            p.circle_filled(c, 1.6, col);
        }
        Glyph::Lyrics => {
            let b = Rect::from_center_size(c + vec2(0.0, -1.0), vec2(14.0, 10.5));
            p.rect_stroke(b, 3.5, s, egui::StrokeKind::Middle);
            // Tail at the bottom-left.
            p.line_segment([pos2(b.left() + 3.5, b.bottom()), pos2(b.left() + 2.0, b.bottom() + 3.5)], s);
            p.line_segment([pos2(b.left() + 2.0, b.bottom() + 3.5), pos2(b.left() + 6.5, b.bottom())], s);
            for (dy, w) in [(-2.0, 8.0), (1.2, 5.5)] {
                p.line_segment([pos2(b.center().x - 4.0, b.center().y + dy), pos2(b.center().x - 4.0 + w, b.center().y + dy)], Stroke::new(1.3, col));
            }
        }
        Glyph::Bell => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 16.0;
                    c + vec2(4.6 * a.cos(), -1.0 + 4.6 * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, s));
            p.line_segment([c + vec2(-4.6, -1.0), c + vec2(-5.6, 3.8)], s);
            p.line_segment([c + vec2(4.6, -1.0), c + vec2(5.6, 3.8)], s);
            p.line_segment([c + vec2(-6.4, 3.8), c + vec2(6.4, 3.8)], s);
            p.circle_filled(c + vec2(0.0, 6.2), 1.5, col);
        }
        Glyph::Clip => {
            // Paperclip: two nested rounded loops, tilted by drawing them as polylines.
            let rot = |v: Vec2| {
                let (s, co) = (0.6f32.sin(), 0.6f32.cos());
                c + vec2(v.x * co - v.y * s, v.x * s + v.y * co)
            };
            let loop_pts = |w: f32, top: f32, bottom: f32, dx: f32| -> Vec<Pos2> {
                let mut v = Vec::new();
                v.push(rot(vec2(dx - w, bottom)));
                v.push(rot(vec2(dx - w, top)));
                for i in 0..=10 {
                    let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 10.0;
                    v.push(rot(vec2(dx + w * a.cos(), top + w * a.sin())));
                }
                v.push(rot(vec2(dx + w, bottom)));
                v
            };
            p.add(egui::Shape::line(loop_pts(3.4, -3.5, 5.5, 0.0), s));
            p.add(egui::Shape::line(loop_pts(1.7, -1.5, 3.5, 0.0), s));
        }
    }
    resp.on_hover_text(tip)
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A lively colour from the cover: the average of its more saturated pixels, brightened.
fn accent_of(rgba: &[u8]) -> Color32 {
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for px in rgba.chunks_exact(4).step_by(7) {
        let (pr, pg, pb) = (px[0] as i32, px[1] as i32, px[2] as i32);
        let max = pr.max(pg).max(pb);
        let min = pr.min(pg).min(pb);
        if max - min > 40 && max > 60 {
            r += pr as u64;
            g += pg as u64;
            b += pb as u64;
            n += 1;
        }
    }
    if n == 0 {
        return Color32::from_rgb(235, 235, 240);
    }
    let (r, g, b) = ((r / n) as f32, (g / n) as f32, (b / n) as f32);
    let max = r.max(g).max(b).max(1.0);
    let k = 235.0 / max;
    Color32::from_rgb((r * k) as u8, (g * k) as u8, (b * k) as u8)
}

/// Where a drag would put the island: the monitor under the cursor and the cursor's position
/// across it (None = snapped to the centre).
fn drag_target() -> Option<(String, Option<f32>)> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } == 0 {
        return None;
    }
    let mons = monitors();
    let m = mons.iter().find(|m| p.x >= m.rect[0] && p.x < m.rect[2] && p.y >= m.rect[1] && p.y < m.rect[3])?;
    let mw = (m.rect[2] - m.rect[0]).max(1);
    let snap = (mw / 30).max(50); // ±3 % of the width snaps to the centre
    if (p.x - (m.rect[0] + mw / 2)).abs() <= snap {
        return Some((m.name.clone(), None));
    }
    Some((m.name.clone(), Some((p.x - m.rect[0]) as f32 / mw as f32)))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Cursor position in this window's coordinates (points).
fn cursor_local(ctx: &egui::Context) -> Option<Pos2> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } == 0 {
        return None;
    }
    let inner = ctx.input(|i| i.viewport().inner_rect)?;
    let ppp = ctx.pixels_per_point();
    Some(pos2(p.x as f32 / ppp, p.y as f32 / ppp) - inner.min.to_vec2())
}

/// Busiest enabled account's 5-hour usage and its colour.
fn busiest(app: &WidgetApp) -> Option<(f64, Color32)> {
    let cfg = app.cfg.lock().unwrap();
    let states = app.states.lock().unwrap();
    let alert = cfg.settings.alert_pct;
    cfg.accounts
        .iter()
        .filter(|a| a.enabled)
        .filter_map(|a| {
            let u = states.get(&a.id)?.usage.as_ref()?;
            let (s, _) = split_windows(u);
            Some((effective_used(s?), a.provider))
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(u, p)| (u, if u >= alert - 20.0 { bar_color(u, alert) } else { provider_color(p) }))
}

fn ring(p: &egui::Painter, c: Pos2, r: f32, frac: f32, color: Color32) {
    p.circle_stroke(c, r, Stroke::new(2.5, Color32::from_white_alpha(28)));
    let frac = frac.clamp(0.0, 1.0);
    if frac <= 0.005 {
        return;
    }
    let n = (48.0 * frac).ceil().max(2.0) as usize;
    let start = -std::f32::consts::FRAC_PI_2;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = start + std::f32::consts::TAU * frac * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.5, color)));
}

/// Fake track for `--demo` screenshots, with a generated gradient cover.
fn demo_track() -> Now {
    let mut rgba = Vec::with_capacity(128 * 128 * 4);
    for y in 0..128u32 {
        for x in 0..128u32 {
            let t = (x + y) as f32 / 254.0;
            rgba.extend_from_slice(&[(250.0 - 120.0 * t) as u8, (90.0 + 40.0 * t) as u8, (60.0 + 170.0 * t) as u8, 255]);
        }
    }
    Now {
        title: "Gece Yarısı Şehri".into(),
        artist: "Demo Sanatçı".into(),
        playing: true,
        position: 74.0,
        duration: 243.0,
        at: Instant::now(),
        art: Some(media::Art { rgba, size: [128, 128], key: 1 }),
        app: String::new(),
        is_video: false,
    }
}
