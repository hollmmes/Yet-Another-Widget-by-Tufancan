use crate::config::{app_dir, new_id, Account, Config, Provider, Source};
use crate::i18n::{t as tr, tf};
use crate::login;
use crate::{demo, instance, tray};
use crate::update;
use crate::providers::{self, Usage};
use chrono::{DateTime, Local, Utc};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, ViewportCommand,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub mod island;

#[derive(Default, Clone)]
pub struct AccState {
    pub usage: Option<Usage>,
    pub error: Option<String>,
    pub updated: Option<DateTime<Local>>,
    pub loading: bool,
    /// Don't ask the service again before this (rate-limit backoff / Claude's minimum interval).
    pub next_try: Option<Instant>,
    /// Rate-limit errors in a row.
    pub fails: u32,
}

/// Claude's usage endpoint answers 429 when polled often; never ask more than this.
const CLAUDE_MIN_SECS: u64 = 300;
const BACKOFF_MAX_SECS: u64 = 3600;

type States = Arc<Mutex<HashMap<String, AccState>>>;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Accounts,
    Look,
    About,
}

struct PendingLogin {
    provider: Provider,
    target: Option<String>,
    cancel: Arc<AtomicBool>,
    paste: Sender<String>,
}

pub struct WidgetApp {
    hwnd: Option<isize>,
    cfg:Arc<Mutex<Config>>,
    states: States,
    tx: Sender<()>,
    login_tx: Sender<login::Outcome>,
    login_rx: Receiver<login::Outcome>,
    pending: Option<PendingLogin>,
    toast: Option<(String, bool, Instant)>,
    draft: Option<Config>,
    tab: Tab,
    autostart: bool,
    last_size: egui::Vec2,
    last_pos: Option<egui::Pos2>,
    pos_changed: Option<Instant>,
    upd: Arc<Mutex<Upd>>,
    tray: Option<tray::Tray>,
    /// Last attempt to create the tray icon (the taskbar may not be ready right after sign-in).
    tray_retry: Option<Instant>,
    tray_rx: Receiver<tray::Msg>,
    visible: bool,
    demo: bool,
    /// `--shot file.png`: (path, start time, screenshot requested)
    shot: Option<(std::path::PathBuf, Instant, bool)>,
    /// `--demo --desktop`: widget drawn on a sample desktop (README images).
    scene: Option<demo::Scene>,
    /// Identities currently signed in to the Codex CLI / Claude Code.
    cli: Arc<Mutex<CliIds>>,
    /// Island mode state (None = classic widget).
    island: Option<island::Island>,
    /// Restart requested (widget ↔ island switch).
    restart: bool,
    /// Running as the island (also when started with `--island`).
    island_mode: bool,
}

#[derive(Default, Clone)]
pub struct CliIds {
    pub codex: Option<String>,
    pub claude: Option<String>,
}

impl CliIds {
    fn is_active(&self, a: &Account) -> bool {
        let cur = match a.provider {
            Provider::Codex => &self.codex,
            Provider::Claude => &self.claude,
        };
        a.identity.is_some() && *cur == a.identity
    }
}

#[derive(Clone)]
enum Upd {
    Idle,
    Checking,
    UpToDate,
    Available(update::Release),
    Installing,
    Failed(String),
    InstallFailed(String),
}

const TEXT: Color32 = Color32::from_rgb(236, 238, 242);
const NAME: Color32 = Color32::from_rgb(205, 208, 215);
const DIM: Color32 = Color32::from_rgb(150, 154, 164);
const SETTINGS_H: f32 = 640.0;

fn provider_color(p: Provider) -> Color32 {
    match p {
        Provider::Claude => Color32::from_rgb(222, 128, 96),
        Provider::Codex => Color32::from_rgb(40, 200, 150),
    }
}

/// Bars are white like frosted glass; they only turn warm when a limit is getting close.
fn bar_color(used: f64, alert: f64) -> Color32 {
    if used >= alert {
        Color32::from_rgb(255, 110, 100)
    } else if used >= alert - 20.0 {
        Color32::from_rgb(250, 200, 110)
    } else {
        Color32::from_rgba_unmultiplied(235, 237, 242, 220)
    }
}

fn pct_color(used: f64, alert: f64) -> Color32 {
    if used >= alert - 20.0 { bar_color(used, alert) } else { TEXT }
}

fn fmt_reset(t: Option<DateTime<Utc>>) -> String {
    let Some(t) = t else { return String::new() };
    let secs = (t - Utc::now()).num_seconds();
    if secs <= 0 {
        return tr("reset_done").into();
    }
    fmt_secs(secs)
}

/// Narrow variant for the table: "3g 4sa" / "13sa" / "12dk".
fn fmt_short(secs: i64) -> String {
    if secs >= 86400 || secs < 3600 {
        fmt_secs(secs)
    } else {
        format!("{}{}", secs / 3600, tr("u_h"))
    }
}

/// "3g 4sa" / "2sa 38dk" / "12dk".
fn fmt_secs(secs: i64) -> String {
    let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
    let (ud, uh, um) = (tr("u_d"), tr("u_h"), tr("u_m"));
    if d > 0 {
        format!("{d}{ud} {h}{uh}")
    } else if h > 0 {
        format!("{h}{uh} {m}{um}")
    } else {
        format!("{}{um}", m.max(1))
    }
}

/// Local reset time, e.g. "Cum 03.12 13:42".
fn fmt_when(t: DateTime<Utc>) -> String {
    use chrono::Datelike;
    let l = t.with_timezone(&Local);
    let wd = tr("weekdays").split(',').nth(l.weekday().num_days_from_monday() as usize).unwrap_or_default().to_string();
    format!("{wd} {}", l.format("%d.%m %H:%M"))
}

/// Weekly allowance still left within a day of the reset → it would go unused.
fn wasting(w: &providers::Window) -> bool {
    let left = 100.0 - effective_used(w);
    w.resets_at.is_some_and(|t| {
        let s = (t - Utc::now()).num_seconds();
        s > 0 && s < 86400
    }) && left >= 15.0
}

/// Hover text for a weekly window: reset time + "use it" hint.
fn weekly_tip(w: &providers::Window) -> String {
    let wu = effective_used(w);
    let mut s = format!("{} · {}", tf("left_pct", format!("{:.0}", 100.0 - wu)), tf("used_pct", format!("{wu:.0}")));
    if let Some(t) = w.resets_at.filter(|t| *t > Utc::now()) {
        s += &format!("\n{}", tf("resets_on", format!("{} ({})", fmt_when(t), fmt_reset(Some(t)))));
    }
    if wasting(w) {
        s += &format!("\n{}", tf("use_it", format!("{:.0}", 100.0 - wu)));
    }
    s
}

/// "⚠ … · last data 12 min ago · retrying in 8 min".
fn stale_tip(st: &AccState) -> String {
    let mut s = providers::err_text(st.error.as_deref().unwrap_or_default()).to_string();
    if let Some(u) = st.updated {
        s += &format!("\n{}", tf("stale", fmt_secs((Local::now() - u).num_seconds().max(60))));
    }
    if let Some(t) = st.next_try.filter(|t| *t > Instant::now()) {
        s += &format!("\n{}", tf("retry_in", fmt_secs((t - Instant::now()).as_secs() as i64)));
    }
    s
}

fn effective_used(w: &providers::Window) -> f64 {
    match w.resets_at {
        Some(t) if t <= Utc::now() => 0.0,
        _ => w.used,
    }
}

fn is_weekly(w: &providers::Window) -> bool {
    w.is_weekly()
}

/// (session window, main weekly window)
fn split_windows(u: &Usage) -> (Option<&providers::Window>, Option<&providers::Window>) {
    let session = u.windows.iter().find(|w| !is_weekly(w));
    let weekly = u.windows.iter().find(|w| w.kind == providers::Kind::Weekly).or(u.windows.iter().find(|w| is_weekly(w)));
    (session.or(weekly), if session.is_some() { weekly } else { None })
}

fn is_auth_err(e: &str) -> bool {
    providers::is_auth_err(e)
}

fn can_login(_p: Provider) -> bool {
    true
}

impl WidgetApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.spacing.item_spacing = egui::vec2(6.0, 3.0);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(18);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(36);
        cc.egui_ctx.set_global_style(style);

        let args: Vec<String> = std::env::args().collect();
        let demo = args.iter().any(|a| a == "--demo");
        let mut config = if demo { demo::config(args.iter().any(|a| a == "--detailed")) } else { Config::load() };
        if demo {
            config.settings.lang = crate::i18n::current_code().into();
        }
        let island_mode = config.settings.island || args.iter().any(|a| a == "--island");
        if !demo && !island_mode {
            std::thread::spawn(fix_autostart_path);
            apply_glass(cc, config.settings.opacity);
        }
        let hwnd = hwnd_of(cc);
        if let (true, Some(h)) = (island_mode, hwnd) {
            island::prepare_window(h);
        }
        let want_tray = config.settings.tray && !demo;
        let cfg = Arc::new(Mutex::new(config));
        let states: States = Arc::new(Mutex::new(if demo { demo::states() } else { HashMap::new() }));
        let (tx, rx) = mpsc::channel::<()>();
        let cli = Arc::new(Mutex::new(if demo {
            CliIds { codex: Some("demo|2".into()), claude: Some("demo|0".into()) }
        } else {
            CliIds::default()
        }));
        if !demo {
            spawn_worker(cc.egui_ctx.clone(), cfg.clone(), states.clone(), cli.clone(), rx);
        }
        let (tray_tx, tray_rx) = mpsc::channel();
        tray::init(tray_tx, cc.egui_ctx.clone());
        if !demo {
            instance::listen(|| tray::send(tray::Msg::Show));
        }
        let tray = if want_tray { tray::Tray::new() } else { None };
        if want_tray && tray.is_none() {
            crate::log::log("tray icon could not be created yet; will retry");
        }
        let shot = args
            .iter()
            .position(|a| a == "--shot")
            .and_then(|i| args.get(i + 1))
            .map(|p| (std::path::PathBuf::from(p), Instant::now(), false));
        let upd = Arc::new(Mutex::new(Upd::Idle));
        if !demo {
            // Check for updates shortly after start, then every 6 hours.
            let (upd, ctx) = (upd.clone(), cc.egui_ctx.clone());
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                check_update(&upd, &ctx);
                std::thread::sleep(Duration::from_secs(6 * 3600));
            });
        }
        let (login_tx, login_rx) = mpsc::channel();

        let mut app = WidgetApp {
            hwnd,
            cfg,
            states,
            tx,
            login_tx,
            login_rx,
            pending: None,
            upd,
            toast: None,
            draft: None,
            tab: Tab::Accounts,
            autostart: autostart_enabled(),
            last_size: egui::Vec2::ZERO,
            last_pos: None,
            pos_changed: None,
            tray,
            tray_retry: Some(Instant::now()),
            tray_rx,
            visible: true,
            demo,
            shot,
            scene: (demo && args.iter().any(|a| a == "--desktop")).then(|| demo::Scene::new(&cc.egui_ctx)),
            cli,
            island: island_mode.then(|| island::Island::new(&cc.egui_ctx, args.iter().any(|a| a == "--expanded"), demo)),
            restart: false,
            island_mode,
        };
        // `--settings [hesaplar|gorunum|hakkinda]` opens the settings page right away.
        if let Some(i) = args.iter().position(|a| a == "--settings") {
            app.toggle_settings();
            app.tab = match args.get(i + 1).map(String::as_str) {
                Some("gorunum") => Tab::Look,
                Some("hakkinda") => Tab::About,
                _ => Tab::Accounts,
            };
        }
        app
    }

    fn refresh(&self) {
        let _ = self.tx.send(());
    }

    // ---------------------------------------------------------------- tray / window

    fn set_visible(&mut self, ctx: &egui::Context, v: bool) {
        self.visible = v;
        ctx.send_viewport_cmd(ViewportCommand::Visible(v));
        if v {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    /// With a tray icon: hide to the tray. Otherwise: minimize to the taskbar button.
    fn minimize(&mut self, ctx: &egui::Context) {
        if self.tray.is_some() {
            self.set_visible(ctx, false);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.tray_rx.try_recv() {
            match m {
                tray::Msg::Toggle => {
                    let v = !self.visible;
                    self.set_visible(ctx, v);
                }
                tray::Msg::Show => self.set_visible(ctx, true),
                tray::Msg::Refresh => self.refresh(),
                tray::Msg::Settings => {
                    self.set_visible(ctx, true);
                    if self.draft.is_none() {
                        self.toggle_settings();
                    }
                }
                tray::Msg::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        if self.tray.is_none() && !self.demo && self.cfg.lock().unwrap().settings.tray {
            if self.tray_retry.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
                self.tray_retry = Some(Instant::now());
                self.tray = tray::Tray::new();
                if self.tray.is_some() {
                    crate::log::log("tray icon created");
                }
            }
            ctx.request_repaint_after(Duration::from_secs(10));
        }
        if self.tray.is_none() {
            return;
        }
        // Ring = busiest account's 5-hour usage; tooltip = one line per account.
        let (max, alert, tip) = {
            let cfg = self.cfg.lock().unwrap();
            let states = self.states.lock().unwrap();
            let mut max: Option<f64> = None;
            let mut lines = vec![tr("app_name").to_string()];
            for a in cfg.accounts.iter().filter(|a| a.enabled) {
                let Some(u) = states.get(&a.id).and_then(|s| s.usage.as_ref()) else { continue };
                let (sess, wk) = split_windows(u);
                let Some(sess) = sess else { continue };
                let v = effective_used(sess);
                max = Some(max.map_or(v, |m| m.max(v)));
                let week = wk
                    .map(|w| format!(" · {}", tf("left_pct", format!("{:.0}", 100.0 - effective_used(w)))))
                    .unwrap_or_default();
                lines.push(format!("{} {v:.0}%{week}", a.name));
            }
            (max, cfg.settings.alert_pct, lines.join("\n"))
        };
        if let Some(t) = &mut self.tray {
            t.update(max, alert, &tip);
        }
    }

    /// Sample desktop: wallpaper, taskbar with clock and tray ring, and the widget in the
    /// top-right corner on frosted glass (blurred wallpaper + tint).
    fn desktop_ui(&mut self, ui: &mut egui::Ui) {
        use egui::epaint::RectShape;
        let Some(sc) = &self.scene else { return };
        let (wall, blur, ring) = (sc.wall.id(), sc.blur.id(), sc.ring.id());
        let full = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(demo::SCENE_W as f32, demo::SCENE_H as f32));
        let uv = |r: egui::Rect| {
            egui::Rect::from_min_max(
                egui::pos2(r.min.x / full.width(), r.min.y / full.height()),
                egui::pos2(r.max.x / full.width(), r.max.y / full.height()),
            )
        };
        let one = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        let p = ui.painter().clone();
        p.image(wall, full, one, Color32::WHITE);

        // Taskbar (frosted too).
        let tb = egui::Rect::from_min_max(egui::pos2(0.0, full.bottom() - 48.0), full.max);
        p.add(RectShape::filled(tb, 0, Color32::WHITE).with_texture(blur, uv(tb)));
        p.rect_filled(tb, 0, Color32::from_rgba_unmultiplied(18, 18, 26, 175));
        p.hline(tb.x_range(), tb.top(), Stroke::new(1.0, Color32::from_white_alpha(22)));
        let icons = [
            Color32::from_rgb(90, 140, 240),
            Color32::from_rgb(240, 180, 70),
            Color32::from_rgb(70, 190, 140),
            Color32::from_rgb(220, 95, 110),
            Color32::from_rgb(150, 110, 230),
            Color32::from_rgb(200, 200, 210),
        ];
        let start = full.center().x - (icons.len() as f32 * 40.0) / 2.0;
        for (i, c) in icons.iter().enumerate() {
            let r = egui::Rect::from_center_size(egui::pos2(start + 20.0 + i as f32 * 40.0, tb.center().y), egui::vec2(26.0, 26.0));
            p.rect_filled(r, 6, *c);
        }
        let now = Local::now();
        p.text(egui::pos2(tb.right() - 16.0, tb.center().y - 8.0), egui::Align2::RIGHT_CENTER, now.format("%H:%M").to_string(), egui::FontId::proportional(12.0), TEXT);
        p.text(egui::pos2(tb.right() - 16.0, tb.center().y + 8.0), egui::Align2::RIGHT_CENTER, now.format("%d.%m.%Y").to_string(), egui::FontId::proportional(12.0), TEXT);
        let rr = egui::Rect::from_center_size(egui::pos2(tb.right() - 104.0, tb.center().y), egui::vec2(20.0, 20.0));
        p.image(ring, rr, one, Color32::WHITE);
        p.text(egui::pos2(tb.right() - 132.0, tb.center().y), egui::Align2::CENTER_CENTER, "⌃", egui::FontId::proportional(13.0), DIM);

        // The widget.
        let w = 340.0;
        let min = egui::pos2(full.right() - w - 28.0, 28.0);
        let bg = p.add(egui::Shape::Noop);
        let inner = egui::Rect::from_min_size(min + egui::vec2(14.0, 12.0), egui::vec2(w - 28.0, 1000.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
        child.set_width(w - 28.0);
        self.accounts_view(&mut child);
        let wr = egui::Rect::from_min_max(min, egui::pos2(min.x + w, child.min_rect().bottom() + 12.0));
        p.set(
            bg,
            egui::Shape::Vec(vec![
                RectShape::filled(wr, 10, Color32::WHITE).with_texture(blur, uv(wr)).into(),
                RectShape::filled(wr, 10, Color32::from_rgba_unmultiplied(16, 16, 22, 150)).into(),
                RectShape::stroke(wr, 10, Stroke::new(1.0, Color32::from_white_alpha(30)), egui::StrokeKind::Inside).into(),
            ]),
        );
    }

    /// `--shot`: capture the window once it has settled, save it and quit.
    fn handle_shot(&mut self, ctx: &egui::Context) {
        let Some((path, start, requested)) = &mut self.shot else { return };
        if !*requested && start.elapsed() > Duration::from_millis(1500) {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            *requested = true;
        }
        let img = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = img {
            let r = if self.island_mode { demo::save_png_island(&img, path) } else { demo::save_png(&img, path) };
            if let Err(e) = r {
                eprintln!("screenshot failed: {e}");
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    // ---------------------------------------------------------------- login

    fn start_login(&mut self, ctx: &egui::Context, provider: Provider, target: Option<String>) {
        if let Some(p) = self.pending.take() {
            p.cancel.store(true, Ordering::Relaxed);
        }
        let dir = target
            .as_ref()
            .and_then(|id| {
                let c = self.cfg.lock().unwrap();
                c.accounts.iter().find(|a| &a.id == id).and_then(|a| match &a.source {
                    Source::Dir { path } => Some(std::path::PathBuf::from(path)),
                    _ => None,
                })
            })
            .unwrap_or_else(|| login::new_account_dir(provider));
        let cancel = Arc::new(AtomicBool::new(false));
        let (paste, pasted) = mpsc::channel();
        self.pending = Some(PendingLogin { provider, target: target.clone(), cancel: cancel.clone(), paste });
        let wait = login::Wait { cancel, pasted };
        let (tx, ctx) = (self.login_tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = login::run(provider, dir, wait);
            let _ = tx.send(login::Outcome { provider, target, result });
            ctx.request_repaint();
        });
    }

    fn poll_logins(&mut self) {
        while let Ok(o) = self.login_rx.try_recv() {
            self.pending = None;
            match o.result {
                Ok(done) => {
                    let (dir, email) = (done.dir.clone(), done.email.clone());
                    let mut c = self.cfg.lock().unwrap();
                    apply_login(&mut c.accounts, o.provider, o.target.as_deref(), &done);
                    c.save();
                    if let Some(d) = &mut self.draft {
                        apply_login(&mut d.accounts, o.provider, o.target.as_deref(), &done);
                    }
                    let _ = &dir;
                    drop(c);
                    self.toast = Some((tf("connected", &email), false, Instant::now()));
                    self.refresh();
                }
                Err(e) if e == login::CANCELLED => {}
                Err(e) => self.toast = Some((e, true, Instant::now())),
            }
        }
    }

    fn login_pill(&mut self, ui: &mut egui::Ui, provider: Provider, target: Option<String>) {
        let waiting = self.pending.as_ref().is_some_and(|p| p.target == target && p.provider == provider);
        if waiting {
            ui.add(egui::Spinner::new().size(11.0)).on_hover_text(tr("waiting_browser"));
        } else if ui.add(pill(tr("sign_in"))).on_hover_text(tr("sign_in_tip")).clicked() {
            self.start_login(ui.ctx(), provider, target);
        }
    }

    // ---------------------------------------------------------------- update

    /// Always-visible "update available" pill (and install progress).
    fn update_badge(&mut self, ui: &mut egui::Ui) {
        let state = self.upd.lock().unwrap().clone();
        match state {
            Upd::Available(rel) => {
                let b = egui::Button::new(RichText::new(tf("update_btn", &rel.version)).size(11.0).color(Color32::WHITE))
                    .fill(Color32::from_rgba_unmultiplied(40, 200, 150, 90))
                    .corner_radius(8);
                if ui.add(b).on_hover_text(tr("update_tip")).clicked() {
                    *self.upd.lock().unwrap() = Upd::Installing;
                    let (upd, ctx) = (self.upd.clone(), ui.ctx().clone());
                    std::thread::spawn(move || match update::install(&rel) {
                        Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                        Err(e) => {
                            *upd.lock().unwrap() = Upd::InstallFailed(e);
                            ctx.request_repaint();
                        }
                    });
                }
            }
            Upd::Installing => {
                ui.add(egui::Spinner::new().size(10.0));
                ui.label(RichText::new(tr("updating")).size(10.5).color(DIM));
            }
            // A failed background *check* stays quiet (shown in settings); a failed *install* is shown.
            Upd::InstallFailed(e) => {
                if ui.add(pill(tr("update_failed"))).on_hover_text(format!("{e}\n{}", tr("retry_tip"))).clicked() {
                    let (upd, ctx) = (self.upd.clone(), ui.ctx().clone());
                    std::thread::spawn(move || check_update(&upd, &ctx));
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- widget

    fn top_bar(&mut self, ui: &mut egui::Ui, hovered: bool) {
        let editing = self.draft.is_some();
        ui.horizontal(|ui| {
            ui.set_height(16.0);
            if editing {
                ui.label(RichText::new(tr("settings")).size(13.0).color(TEXT));
            }
            self.update_badge(ui);
            if !(hovered || editing) {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_btn(ui, "✖", tr("close")).clicked() {
                    if editing {
                        self.draft = None;
                    } else {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                if !editing && (self.tray.is_some() || self.cfg.lock().unwrap().settings.taskbar)
                    && icon_btn(ui, "—", tr("minimize")).clicked()
                {
                    self.minimize(ui.ctx());
                }
                if icon_btn(ui, "⚙", tr("settings")).clicked() {
                    self.toggle_settings();
                }
                if icon_btn(ui, "🔄", tr("refresh_now")).clicked() {
                    self.refresh();
                }
                let r = icon_btn(ui, "➕", tr("add_account"));
                egui::Popup::menu(&r).show(|ui| self.add_menu(ui));
            });
        });
    }

    fn add_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button(tr("add_chatgpt")).clicked() {
            self.start_login(ui.ctx(), Provider::Codex, None);
            ui.close();
        }
        if ui.button(tr("add_claude")).clicked() {
            self.start_login(ui.ctx(), Provider::Claude, None);
            ui.close();
        }
    }

    fn context_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(format!("➕  {}", tr("add_account")), |ui| self.add_menu(ui));
        if ui.button(format!("🔄  {}", tr("refresh"))).clicked() {
            self.refresh();
            ui.close();
        }
        if ui.button(format!("⚙  {}", tr("settings"))).clicked() {
            self.toggle_settings();
            ui.close();
        }
        let mut c = self.cfg.lock().unwrap();
        let mut changed = ui.checkbox(&mut c.settings.detailed, tr("detailed_view")).changed();
        if ui.checkbox(&mut c.settings.always_on_top, tr("always_on_top")).changed() {
            set_on_top(ui.ctx(), c.settings.always_on_top);
            changed = true;
        }
        if changed {
            c.save();
        }
        drop(c);
        ui.separator();
        if ui.button(tr("quit")).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn toggle_settings(&mut self) {
        if self.draft.is_some() {
            self.draft = None;
        } else {
            self.draft = Some(self.cfg.lock().unwrap().clone());
            self.tab = Tab::Accounts;
            self.autostart = autostart_enabled();
        }
    }

    fn accounts_view(&mut self, ui: &mut egui::Ui) {
        let cfg = self.cfg.lock().unwrap().clone();
        let states = self.states.lock().unwrap().clone();
        let alert = cfg.settings.alert_pct;
        let accounts: Vec<Account> = cfg.accounts.into_iter().filter(|a| a.enabled).collect();

        if accounts.is_empty() {
            ui.label(RichText::new(tr("no_accounts")).color(DIM));
            ui.horizontal(|ui| {
                self.login_pill_new(ui, Provider::Codex, tr("add_chatgpt_short"));
                self.login_pill_new(ui, Provider::Claude, tr("add_claude_short"));
            });
        }
        if cfg.settings.detailed {
            for (i, acc) in accounts.iter().enumerate() {
                if i > 0 {
                    ui.add_space(5.0);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, Color32::from_white_alpha(18)));
                    ui.add_space(5.0);
                }
                let st = states.get(&acc.id).cloned().unwrap_or_default();
                self.account_card(ui, acc, &st, alert);
            }
        } else if !accounts.is_empty() {
            self.table_view(ui, &accounts, &states, alert, cfg.settings.sort_by_usage);
        }
        if self.pending.is_some() {
            ui.add_space(6.0);
            self.pending_row(ui);
        }
    }

    /// "Waiting for browser login" row with paste-URL fallback and cancel.
    fn pending_row(&mut self, ui: &mut egui::Ui) {
        let Some(provider) = self.pending.as_ref().map(|p| p.provider) else { return };
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(11.0));
            ui.label(RichText::new(tf("login_waiting_for", provider.label())).size(11.0).color(DIM));
        });
        ui.horizontal(|ui| {
            if ui
                .add(pill(tr("paste_url")))
                .on_hover_text(tr("paste_url_tip"))
                .clicked()
            {
                let text = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
                if text.contains("code=") || text.contains("error=") {
                    if let Some(p) = &self.pending {
                        let _ = p.paste.send(text);
                    }
                } else {
                    self.toast = Some((tr("no_url_clip").into(), true, Instant::now()));
                }
            }
            if ui.add(pill(tr("cancel"))).clicked() {
                if let Some(p) = self.pending.take() {
                    p.cancel.store(true, Ordering::Relaxed);
                }
            }
        });
    }

    fn login_pill_new(&mut self, ui: &mut egui::Ui, p: Provider, label: &str) {
        if ui.add(pill(label)).clicked() {
            self.start_login(ui.ctx(), p, None);
        }
    }

    /// `width` is the max width; with `fixed` it is also the min (keeps compact bars aligned).
    fn name_label(ui: &mut egui::Ui, acc: &Account, size: f32, width: f32, fixed: bool) -> egui::Response {
        let (r, _) = ui.allocate_exact_size(egui::vec2(7.0, size), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.0, provider_color(acc.provider));
        ui.allocate_ui_with_layout(egui::vec2(width, size + 4.0), Layout::left_to_right(Align::Center), |ui| {
            if fixed {
                ui.set_min_width(width);
            }
            ui.add(egui::Label::new(RichText::new(&acc.name).size(size).color(NAME)).truncate())
        })
        .inner
    }

    fn account_card(&mut self, ui: &mut egui::Ui, acc: &Account, st: &AccState, alert: f64) {
        let usage = st.usage.as_ref();
        let (session, weekly) = usage.map(split_windows).unwrap_or((None, None));
        let needs_login = st.error.as_deref().is_some_and(is_auth_err) && can_login(acc.provider);

        // Header: ● name  PLAN ............ (updated time | login | ⚠)
        ui.horizontal(|ui| {
            let name_w = (ui.available_width() - 150.0).max(60.0);
            Self::name_label(ui, acc, 14.0, name_w, false).on_hover_text(acc.provider.label());
            if let Some(p) = usage.and_then(|u| u.plan.as_ref()) {
                let c = provider_color(acc.provider);
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 45))
                    .corner_radius(4)
                    .inner_margin(Margin::symmetric(5, 0))
                    .show(ui, |ui| ui.label(RichText::new(p).size(10.0).strong().color(c)));
            }
            if self.cli.lock().unwrap().is_active(acc) {
                cli_badge(ui, acc.provider);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if needs_login {
                    self.login_pill(ui, acc.provider, Some(acc.id.clone()));
                } else if st.loading {
                    ui.add(egui::Spinner::new().size(10.0));
                } else if let Some(t) = st.updated {
                    ui.label(RichText::new(t.format("%H:%M").to_string()).size(10.5).color(DIM))
                        .on_hover_text(tr("last_update"));
                }
                if st.error.is_some() && usage.is_some() {
                    ui.label(RichText::new("⚠").size(12.0).color(Color32::from_rgb(250, 190, 100)))
                        .on_hover_text(stale_tip(st));
                }
            });
        });
        // Email under the name when the account was renamed.
        if let Some(e) = usage.and_then(|u| u.email.as_ref()).filter(|e| **e != acc.name) {
            ui.label(RichText::new(e).size(10.5).color(DIM));
        }

        if let Some(w) = session {
            let u = effective_used(w);
            // Hourly: "5 saat · ↻ 2sa 38dk" .......... 22%
            ui.horizontal(|ui| {
                let r = fmt_reset(w.resets_at);
                let label = if r.is_empty() { w.label() } else { format!("{} · ↻ {r}", w.label()) };
                ui.label(RichText::new(label).size(11.5).color(DIM));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{u:.0}%")).size(15.0).strong().color(pct_color(u, alert)));
                });
            });
            bar(ui, ui.available_width(), 4.0, u, alert);

            // Weekly windows: "Haftalık · ↻ 6g 21sa" ...... kalan %97
            let extra: Vec<&providers::Window> = usage
                .map(|u| u.windows.iter().filter(|x| is_weekly(x) && weekly.is_none_or(|w| !std::ptr::eq(w, *x))).collect())
                .unwrap_or_default();
            for wk in weekly.into_iter().chain(extra) {
                let wu = effective_used(wk);
                let left = (100.0 - wu).max(0.0);
                ui.horizontal(|ui| {
                    let r = fmt_reset(wk.resets_at);
                    let label = if r.is_empty() { wk.label() } else { format!("{} · ↻ {r}", wk.label()) };
                    ui.label(RichText::new(label).size(11.5).color(if wasting(wk) { ACCENT } else { DIM }))
                        .on_hover_text(weekly_tip(wk));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(tf("left_pct", format!("{left:.0}")))
                                .size(12.0)
                                .strong()
                                .color(if wu >= alert - 20.0 { pct_color(wu, alert) } else { NAME }),
                        )
                        .on_hover_text(weekly_tip(wk));
                    });
                });
            }
        } else if let Some(e) = &st.error {
            ui.add(egui::Label::new(RichText::new(short_err(e)).size(11.0).color(DIM)).wrap());
        } else {
            ui.label(RichText::new(tr("loading")).size(11.0).color(DIM));
        }
    }

    /// One line per account, grouped by service, busiest first:
    /// `● name  [bar] 32%  2sa53dk   %22`
    fn table_view(&mut self, ui: &mut egui::Ui, accounts: &[Account], states: &HashMap<String, AccState>, alert: f64, by_usage: bool) {
        let mut first = true;
        let dups = duplicates(accounts);
        // Groups appear in the order their first account has in the settings list.
        let mut groups: Vec<Provider> = Vec::new();
        for a in accounts {
            if !groups.contains(&a.provider) {
                groups.push(a.provider);
            }
        }
        for p in groups {
            let mut rows: Vec<(&Account, AccState)> = accounts
                .iter()
                .filter(|a| a.provider == p)
                .map(|a| (a, states.get(&a.id).cloned().unwrap_or_default()))
                .collect();
            // Optional: busiest first; idle accounts sink to the bottom (then by least weekly left).
            if by_usage { rows.sort_by(|(_, a), (_, b)| {
                let key = |s: &AccState| {
                    let (sess, wk) = s.usage.as_ref().map(split_windows).unwrap_or((None, None));
                    let used = sess.map(effective_used).unwrap_or(-1.0);
                    let wk_used = wk.map(effective_used).unwrap_or(0.0);
                    (used < 0.5, -used, -wk_used)
                };
                key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
            }); }

            if !first {
                ui.add_space(6.0);
            }
            // Group header (+ column titles on the first one).
            ui.horizontal(|ui| {
                let group = match p {
                    Provider::Claude => "CLAUDE",
                    Provider::Codex => "CHATGPT",
                };
                ui.label(RichText::new(group).size(10.0).strong().color(provider_color(p).gamma_multiply(0.85)));
                if first {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ww = COL_WEEK + COL_WRESET + ui.spacing().item_spacing.x;
                        cell(ui, ww, false, RichText::new(tr("col_week")).size(9.5).color(DIM))
                            .on_hover_text(tr("col_week_tip"));
                        let w = COL_PCT + COL_RESET + ui.spacing().item_spacing.x;
                        cell(ui, w, false, RichText::new(tr("col_session")).size(9.5).color(DIM))
                            .on_hover_text(tr("col_session_tip"));
                    });
                }
            });
            first = false;
            for (acc, st) in rows {
                self.table_row(ui, acc, &st, alert, dups.get(&acc.id).map(String::as_str));
            }
        }

        // Footer: last refresh time.
        let latest = states.values().filter_map(|s| s.updated).max();
        let loading = states.values().any(|s| s.loading);
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if loading {
                    ui.add(egui::Spinner::new().size(9.0));
                } else if let Some(t) = latest {
                    ui.label(RichText::new(format!("↻ {}", t.format("%H:%M"))).size(9.5).color(DIM))
                        .on_hover_text(tr("last_update"));
                }
            });
        });
    }

    fn table_row(&mut self, ui: &mut egui::Ui, acc: &Account, st: &AccState, alert: f64, dup_of: Option<&str>) {
        let needs_login = st.error.as_deref().is_some_and(is_auth_err) && can_login(acc.provider);
        let (session, weekly) = st.usage.as_ref().map(split_windows).unwrap_or((None, None));
        let used = session.map(effective_used);
        let idle = used.is_some_and(|u| u < 0.5);
        let active = self.cli.lock().unwrap().is_active(acc);

        let row = ui.horizontal(|ui| {
            ui.set_min_height(20.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(7.0, 14.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.0, provider_color(acc.provider).gamma_multiply(if idle { 0.5 } else { 1.0 }));
            if active {
                cell(ui, COL_NAME - 28.0, false, RichText::new(&acc.name).size(13.0).color(if idle { DIM } else { NAME }));
                ui.allocate_ui_with_layout(egui::vec2(24.0, 18.0), Layout::left_to_right(Align::Center), |ui| {
                    cli_badge(ui, acc.provider);
                });
            } else {
                cell(ui, COL_NAME, false, RichText::new(&acc.name).size(13.0).color(if idle { DIM } else { NAME }));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if needs_login {
                    self.login_pill(ui, acc.provider, Some(acc.id.clone()));
                    return;
                }
                // HAFTA: weekly left + time until it resets
                match weekly {
                    Some(wk) => {
                        let waste = wasting(wk);
                        let r = match wk.resets_at {
                            Some(t) if t > Utc::now() => fmt_short((t - Utc::now()).num_seconds()),
                            _ => "—".into(),
                        };
                        cell(ui, COL_WRESET, true, RichText::new(r).size(10.5).color(if waste { ACCENT } else { DIM }))
                            .on_hover_text(weekly_tip(wk));
                        let left = (100.0 - effective_used(wk)).max(0.0);
                        let c = if left < 10.0 {
                            Color32::from_rgb(255, 110, 100)
                        } else if left < 30.0 {
                            Color32::from_rgb(250, 200, 110)
                        } else if idle {
                            DIM
                        } else {
                            NAME
                        };
                        let c = if waste { ACCENT } else { c };
                        cell(ui, COL_WEEK, true, RichText::new(tf("left_pct_short", format!("{left:.0}"))).size(12.0).color(c))
                            .on_hover_text(weekly_tip(wk));
                    }
                    None => {
                        cell(ui, COL_WRESET, true, RichText::new("").size(10.5));
                        cell(ui, COL_WEEK, true, RichText::new("—").size(12.0).color(DIM));
                    }
                }
                match (session, used) {
                    (Some(w), Some(u)) => {
                        let reset = if idle { "—".to_string() } else { fmt_reset(w.resets_at) };
                        cell(ui, COL_RESET, true, RichText::new(reset).size(11.0).color(DIM));
                        cell(
                            ui,
                            COL_PCT,
                            true,
                            RichText::new(format!("{u:.0}%")).size(13.0).strong().color(if idle { DIM } else { pct_color(u, alert) }),
                        );
                        let w = ui.available_width().max(20.0);
                        bar(ui, w, 4.0, u, alert);
                    }
                    _ => {
                        let (t, c) = match &st.error {
                            Some(e) => (format!("⚠ {}", short_err(e)), Color32::from_rgb(250, 190, 100)),
                            None => (tr("loading").into(), DIM),
                        };
                        ui.add(egui::Label::new(RichText::new(t).size(11.0).color(c)).truncate());
                    }
                }
                if st.error.is_some() && st.usage.is_some() {
                    ui.label(RichText::new("⚠").size(11.0).color(Color32::from_rgb(250, 190, 100)))
                        .on_hover_text(stale_tip(st));
                }
                if let Some(other) = dup_of {
                    ui.label(RichText::new("⧉").size(12.0).color(Color32::from_rgb(250, 190, 100)))
                        .on_hover_text(format!("{}\n{}", tf("dup_of", other), tr("dup_tip")));
                }
            });
        });

        // Details on hover.
        let mut tip = acc.name.clone();
        if let Some(u) = &st.usage {
            tip += &format!("\n{}{}", acc.provider.label(), u.plan.as_ref().map(|p| format!(" · {p}")).unwrap_or_default());
            if let Some(e) = &u.email {
                tip += &format!("\n{e}");
            }
            tip += "\n";
            for w in &u.windows {
                let wu = effective_used(w);
                if is_weekly(w) {
                    tip += &format!("\n{}: {}", w.label(), weekly_tip(w).replace('\n', "\n    "));
                } else {
                    tip += &format!("\n{}: {wu:.0}%  ↻ {}", w.label(), fmt_reset(w.resets_at));
                }
            }
            if let Some(t) = st.updated {
                tip += &format!("\n\n{}", tf("updated_at", t.format("%H:%M")));
            }
        }
        if st.error.is_some() {
            tip += &format!("\n⚠ {}", stale_tip(st).replace('\n', "\n    "));
        }
        if let Some(other) = dup_of {
            tip += &format!("\n⧉ {}", tf("dup_of", other));
        }
        row.response.on_hover_text(tip);
    }

    // ---------------------------------------------------------------- settings

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        let Some(mut draft) = self.draft.take() else { return };
        let mut close = false;

        // Segmented tabs.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, label) in [(Tab::Accounts, tr("tab_accounts")), (Tab::Look, tr("tab_look")), (Tab::About, tr("tab_about"))] {
                if ui.add(segment(label, self.tab == t)).clicked() {
                    self.tab = t;
                }
            }
        });
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .max_height(SETTINGS_H - 128.0)
            .auto_shrink([false, false])
            .show(ui, |ui| match self.tab {
                Tab::Accounts => self.accounts_tab(ui, &mut draft),
                Tab::Look => self.look_tab(ui, &mut draft),
                Tab::About => self.about_tab(ui),
            });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(primary_btn(tr("save"))).clicked() {
                set_on_top(ui.ctx(), draft.settings.always_on_top);
                set_autostart(self.autostart);
                self.commit(&mut draft);
                close = true;
            }
            if ui.add(ghost_btn(tr("discard"))).clicked() {
                close = true;
            }
        });

        if !close {
            self.draft = Some(draft);
        }
    }

    fn accounts_tab(&mut self, ui: &mut egui::Ui, draft: &mut Config) {
        let states = self.states.lock().unwrap().clone();
        ui.label(RichText::new(tr("drag_hint")).size(10.5).color(DIM));
        ui.add_space(4.0);

        let mut remove = None;
        let mut relogin = None;
        let mut moved: Option<(usize, usize)> = None;
        let dups = duplicates(&draft.accounts);
        let cli = self.cli.lock().unwrap().clone();
        let n = draft.accounts.len();
        for i in 0..n {
            let a = &mut draft.accounts[i];
            let st = states.get(&a.id);
            let resp = card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.dnd_drag_source(egui::Id::new(("acc-drag", a.id.as_str())), i, |ui| {
                        ui.label(RichText::new("⠿").size(15.0).color(DIM));
                    })
                    .response
                    .on_hover_cursor(egui::CursorIcon::Grab)
                    .on_hover_text(tr("drag"));
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, provider_color(a.provider));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(
                            egui::TextEdit::singleline(&mut a.name)
                                .frame(egui::Frame::NONE)
                                .desired_width(150.0)
                                .font(egui::FontId::proportional(13.5))
                                .text_color(if a.enabled { TEXT } else { DIM }),
                        )
                        .on_hover_text(tr("rename_tip"));
                        let mut sub = a.provider.label().to_string();
                        if let Some(u) = st.and_then(|s| s.usage.as_ref()) {
                            if let Some(p) = &u.plan {
                                sub += &format!(" · {p}");
                            }
                            if let Some(e) = &u.email {
                                sub += &format!(" · {e}");
                            }
                        }
                        ui.add(egui::Label::new(RichText::new(sub).size(10.5).color(DIM)).truncate());
                        if cli.is_active(a) {
                            ui.horizontal(|ui| cli_badge(ui, a.provider));
                        }
                        if let Some(other) = dups.get(&a.id) {
                            ui.label(RichText::new(format!("⧉ {}", tf("dup_of", other))).size(10.0).color(Color32::from_rgb(250, 190, 100)))
                                .on_hover_text(tr("dup_tip"));
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_btn(ui, "🗑", tr("remove_acc")).clicked() {
                            remove = Some(i);
                        }
                        if icon_btn(ui, "🔑", tr("relogin")).clicked() {
                            relogin = Some((a.provider, a.id.clone()));
                        }
                        toggle(ui, &mut a.enabled).on_hover_text(tr("show_in_widget"));
                    });
                });
            });
            let resp = resp.response;
            // Drop target: show an insertion line and move on release.
            if let (Some(pointer), Some(_)) = (ui.input(|inp| inp.pointer.interact_pos()), resp.dnd_hover_payload::<usize>()) {
                let above = pointer.y < resp.rect.center().y;
                let y = if above { resp.rect.top() - 2.0 } else { resp.rect.bottom() + 2.0 };
                ui.painter().hline(resp.rect.x_range(), y, Stroke::new(2.0, ACCENT));
                if let Some(from) = resp.dnd_release_payload::<usize>() {
                    moved = Some((*from, if above { i } else { i + 1 }));
                }
            }
            ui.add_space(4.0);
        }
        if let Some((from, to)) = moved {
            if from < draft.accounts.len() {
                let item = draft.accounts.remove(from);
                let to = if to > from { to - 1 } else { to };
                draft.accounts.insert(to.min(draft.accounts.len()), item);
            }
        }
        if let Some(i) = remove {
            draft.accounts.remove(i);
        }
        if let Some((p, id)) = relogin {
            // Save first so the login result lands on the right account.
            self.commit(draft);
            self.start_login(ui.ctx(), p, Some(id));
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(big_btn(tr("plus_chatgpt"), Provider::Codex)).clicked() {
                self.commit(draft);
                self.start_login(ui.ctx(), Provider::Codex, None);
            }
            if ui.add(big_btn(tr("plus_claude"), Provider::Claude)).clicked() {
                self.commit(draft);
                self.start_login(ui.ctx(), Provider::Claude, None);
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr("other_account_tip"))
                .size(10.5)
                .color(DIM),
        );
        ui.add_space(4.0);
        self.pending_row(ui);
    }

    fn look_tab(&mut self, ui: &mut egui::Ui, draft: &mut Config) {
        let s = &mut draft.settings;
        ui.spacing_mut().slider_width = 150.0;

        group_title(ui, tr("g_widget"));
        setting_row(ui, tr("island_mode"), tr("island_sub"), |ui| {
            toggle(ui, &mut s.island);
        });
        if s.island || self.island_mode {
            setting_row(ui, tr("island_position"), tr("island_position_sub"), |ui| {
                if ui.add(segment(tr("island_center"), s.island_x.is_none())).clicked() {
                    s.island_x = None;
                }
            });
            setting_row(ui, tr("island_monitor"), "", |ui| {
                let mons = island::monitors();
                let label = |i: usize, m: &island::Monitor| {
                    let (w, h) = (m.rect[2] - m.rect[0], m.rect[3] - m.rect[1]);
                    let mut s = format!("{} · {w}×{h}", tf("monitor_n", i + 1));
                    if m.primary {
                        s += &format!(" · {}", tr("monitor_primary_short"));
                    }
                    s
                };
                let current = match &s.island_monitor {
                    None => tr("monitor_primary").to_string(),
                    Some(n) => mons.iter().enumerate().find(|(_, m)| &m.name == n).map(|(i, m)| label(i, m)).unwrap_or_else(|| tr("monitor_primary").into()),
                };
                egui::ComboBox::from_id_salt("island_monitor").selected_text(current).width(190.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.island_monitor, None, tr("monitor_primary"));
                    for (i, m) in mons.iter().enumerate() {
                        ui.selectable_value(&mut s.island_monitor, Some(m.name.clone()), label(i, m));
                    }
                });
            });
        }
        setting_row(ui, tr("always_on_top"), tr("on_top_sub"), |ui| {
            toggle(ui, &mut s.always_on_top);
        });
        setting_row(ui, tr("detailed_view"), tr("detailed_sub"), |ui| {
            toggle(ui, &mut s.detailed);
        });
        setting_row(ui, tr("sorting"), "", |ui| {
            if ui.add(segment(tr("sort_usage"), s.sort_by_usage)).clicked() {
                s.sort_by_usage = true;
            }
            if ui.add(segment(tr("sort_mine"), !s.sort_by_usage)).clicked() {
                s.sort_by_usage = false;
            }
        });
        setting_row(ui, tr("autostart"), tr("autostart_sub"), |ui| {
            toggle(ui, &mut self.autostart);
        });
        setting_row(ui, tr("tray"), tr("tray_sub"), |ui| {
            toggle(ui, &mut s.tray);
        });
        setting_row(ui, tr("taskbar"), tr("taskbar_sub"), |ui| {
            toggle(ui, &mut s.taskbar);
        });
        setting_row(ui, tr("language"), "", |ui| {
            let current = if s.lang == "auto" {
                tr("lang_auto").to_string()
            } else {
                crate::i18n::LANGS.iter().find(|(c, _)| *c == s.lang).map(|(_, n)| n.to_string()).unwrap_or_default()
            };
            egui::ComboBox::from_id_salt("lang").selected_text(current).width(130.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.lang, "auto".to_string(), tr("lang_auto"));
                for (code, name) in crate::i18n::LANGS {
                    ui.selectable_value(&mut s.lang, code.to_string(), name);
                }
            });
        });

        ui.add_space(6.0);
        group_title(ui, tr("g_look"));
        setting_row(ui, tr("glass"), "", |ui| {
            ui.add(egui::Slider::new(&mut s.opacity, 0.0..=1.0).show_value(false));
        });
        setting_row(ui, tr("width"), "", |ui| {
            ui.add(egui::Slider::new(&mut s.width, 260.0..=480.0).show_value(false));
        });

        ui.add_space(6.0);
        group_title(ui, tr("g_data"));
        setting_row(ui, tr("refresh_interval"), "", |ui| {
            let mut mins = s.refresh_secs as f64 / 60.0;
            if ui.add(egui::Slider::new(&mut mins, 1.0..=15.0).step_by(1.0).fixed_decimals(0).suffix(tr("min_suffix"))).changed() {
                s.refresh_secs = (mins * 60.0) as u64;
            }
        });
        setting_row(ui, tr("alert"), tr("alert_sub"), |ui| {
            ui.add(egui::Slider::new(&mut s.alert_pct, 50.0..=100.0).step_by(5.0).fixed_decimals(0).prefix("%"));
        });
    }

    fn about_tab(&mut self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("app_name")).size(16.0).strong().color(TEXT));
            ui.label(RichText::new(tf("version", update::VERSION)).size(11.5).color(DIM));
            ui.label(RichText::new(tr("open_source")).size(11.0).color(DIM));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let st = self.upd.lock().unwrap().clone();
                match st {
                    Upd::Checking => {
                        ui.add(egui::Spinner::new().size(11.0));
                        ui.label(RichText::new(tr("checking")).size(11.0).color(DIM));
                    }
                    Upd::UpToDate => {
                        ui.label(RichText::new(tr("up_to_date")).size(11.5).color(ACCENT));
                    }
                    Upd::Available(r) => {
                        ui.label(RichText::new(tf("available", &r.version)).size(11.5).color(ACCENT));
                    }
                    Upd::Failed(e) | Upd::InstallFailed(e) => {
                        ui.label(RichText::new(tr("check_failed")).size(11.5).color(DIM)).on_hover_text(e);
                    }
                    _ => {}
                }
            });
            ui.add_space(4.0);
            if ui.add(pill(tr("check_updates"))).clicked() {
                let (upd, ctx) = (self.upd.clone(), ui.ctx().clone());
                std::thread::spawn(move || check_update(&upd, &ctx));
            }
        });
        ui.add_space(6.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.hyperlink_to(
                RichText::new(format!("github.com/{}", update::REPO)).size(11.5),
                format!("https://github.com/{}", update::REPO),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("data_folder")).size(11.5).color(NAME));
                if ui.add(pill(tr("open"))).on_hover_text(app_dir().display().to_string()).clicked() {
                    let _ = std::process::Command::new("explorer").arg(app_dir()).spawn();
                }
            });
            ui.label(
                RichText::new(tr("privacy"))
                    .size(10.5)
                    .color(DIM),
            );
        });
    }

    fn commit(&mut self, draft: &mut Config) {
        let mut c = self.cfg.lock().unwrap();
        // Switching between widget and island needs a new window → restart.
        if c.settings.island != draft.settings.island && !self.demo {
            self.restart = true;
        }
        draft.settings.pos = c.settings.pos;
        // Identities may have been bound by the worker after the draft was copied.
        for a in draft.accounts.iter_mut().filter(|a| a.identity.is_none()) {
            a.identity = c.accounts.iter().find(|b| b.id == a.id).and_then(|b| b.identity.clone());
        }
        *c = draft.clone();
        c.save();
        drop(c);
        // Frosted glass is for the widget only: on the island it would blur the whole
        // (otherwise invisible) window.
        if let (Some(h), None) = (self.hwnd, &self.island) {
            if !self.demo {
                accent(h, 4, glass_tint(draft.settings.opacity));
            }
        }
        // Language and tray changes apply immediately (the tray menu is rebuilt in the new language).
        let lang_changed = crate::i18n::current_code() != {
            crate::i18n::set_lang(&draft.settings.lang);
            crate::i18n::current_code()
        };
        if !draft.settings.tray {
            self.tray = None;
        } else if (self.tray.is_none() || lang_changed) && !self.demo {
            self.tray = None;
            self.tray = tray::Tray::new();
        }
        self.refresh();
    }
}

fn apply_login(accounts: &mut Vec<Account>, provider: Provider, target: Option<&str>, done: &login::Done) {
    let source = Source::Dir { path: done.dir.clone() };
    let email = done.email.as_str();
    if let Some(a) = target.and_then(|id| accounts.iter_mut().find(|a| a.id == id)) {
        a.source = source;
        a.identity = done.identity.clone();
        if matches!(a.name.as_str(), "Claude" | "ChatGPT" | "ChatGPT / Codex") || a.name.is_empty() {
            a.name = email.to_string();
        }
        a.enabled = true;
        return;
    }
    // The exact same account (user + workspace) is already in the list → refresh its login
    // instead of adding a duplicate. (Matching by email would mix up e.g. Plus and Team
    // workspaces of the same person.)
    if let Some(a) = accounts
        .iter_mut()
        .find(|a| a.provider == provider && done.identity.is_some() && a.identity == done.identity)
    {
        a.source = source;
        a.enabled = true;
        return;
    }
    accounts.push(Account {
        id: new_id(),
        name: email.to_string(),
        provider,
        source,
        enabled: true,
        identity: done.identity.clone(),
    });
}

/// Small "CLI" badge for the account that is currently signed in to the Codex CLI / Claude Code.
fn cli_badge(ui: &mut egui::Ui, p: Provider) {
    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 40))
        .corner_radius(4)
        .inner_margin(Margin::symmetric(4, 0))
        .show(ui, |ui| ui.label(RichText::new(tr("cli_badge")).size(9.0).strong().color(ACCENT)))
        .response
        .on_hover_text(match p {
            Provider::Codex => tr("cli_active_codex"),
            Provider::Claude => tr("cli_active_claude"),
        });
}

fn short_err(e: &str) -> String {
    if is_auth_err(e) { tr("login_needed").into() } else { providers::err_text(e).chars().take(90).collect() }
}

const COL_NAME: f32 = 106.0;
const COL_PCT: f32 = 36.0;
const COL_RESET: f32 = 54.0;
const COL_WEEK: f32 = 36.0;
const COL_WRESET: f32 = 40.0;
pub const TABLE_MIN_W: f32 = 380.0;

/// Fixed-width table cell.
fn cell(ui: &mut egui::Ui, w: f32, right: bool, t: RichText) -> egui::Response {
    let layout = if right { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(w, 18.0), layout, |ui| {
        ui.set_min_width(w);
        ui.add(egui::Label::new(t).truncate())
    })
    .inner
}

const ACCENT: Color32 = Color32::from_rgb(60, 205, 160);

/// Rounded, slightly lighter panel used for setting groups and account rows.
fn card() -> egui::Frame {
    egui::Frame::NONE
        .fill(Color32::from_white_alpha(10))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(14)))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(10, 7))
}

fn group_title(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(9.5).strong().color(DIM));
    ui.add_space(2.0);
}

/// Title (+ optional subtitle) on the left, a control on the right.
fn setting_row(ui: &mut egui::Ui, title: &str, sub: &str, add: impl FnOnce(&mut egui::Ui)) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title).size(12.5).color(TEXT));
                if !sub.is_empty() {
                    ui.label(RichText::new(sub).size(10.0).color(DIM));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), add);
        });
    });
    ui.add_space(4.0);
}

/// iOS-style on/off switch.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(32.0, 18.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let r = rect.height() / 2.0;
    let bg = if *on {
        Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), (120.0 + 100.0 * t) as u8)
    } else {
        Color32::from_white_alpha(if resp.hovered() { 50 } else { 34 })
    };
    ui.painter().rect_filled(rect, CornerRadius::same(r as u8), bg);
    let x = egui::lerp((rect.left() + r)..=(rect.right() - r), t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), r - 3.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn segment(t: &str, selected: bool) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).size(12.0).color(if selected { Color32::WHITE } else { DIM }))
        .fill(if selected { Color32::from_white_alpha(30) } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(if selected { 40 } else { 16 })))
        .corner_radius(7)
        .min_size(egui::vec2(0.0, 24.0))
}

fn primary_btn(t: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).size(12.5).strong().color(Color32::from_rgb(10, 30, 24)))
        .fill(ACCENT)
        .corner_radius(7)
        .min_size(egui::vec2(90.0, 28.0))
}

fn ghost_btn(t: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).size(12.5).color(NAME))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(30)))
        .corner_radius(7)
        .min_size(egui::vec2(80.0, 28.0))
}

fn pill(t: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).size(11.5).color(TEXT))
        .fill(Color32::from_white_alpha(28))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(40)))
        .corner_radius(10)
}

fn big_btn(t: &str, p: Provider) -> egui::Button<'_> {
    let c = provider_color(p);
    egui::Button::new(RichText::new(t).size(12.5).color(Color32::WHITE))
        .fill(Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 70))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 140)))
        .corner_radius(6)
        .min_size(egui::vec2(0.0, 26.0))
}

fn icon_btn(ui: &mut egui::Ui, icon: &str, tip: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(icon).size(12.0).color(DIM)).frame(false)).on_hover_text(tip)
}

fn bar(ui: &mut egui::Ui, w: f32, h: f32, used: f64, alert: f64) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h + 4.0), Sense::hover());
    let rect = egui::Rect::from_center_size(rect.center(), egui::vec2(w, h));
    let r = CornerRadius::same((h / 2.0) as u8);
    ui.painter().rect_filled(rect, r, Color32::from_white_alpha(22));
    let frac = (used / 100.0).clamp(0.0, 1.0) as f32;
    if frac > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * frac).max(h * 2.0));
        ui.painter().rect_filled(fill, r, bar_color(used, alert));
    }
}

fn check_update(upd: &Arc<Mutex<Upd>>, ctx: &egui::Context) {
    if matches!(*upd.lock().unwrap(), Upd::Installing) {
        return;
    }
    *upd.lock().unwrap() = Upd::Checking;
    ctx.request_repaint();
    let next = match update::check() {
        Ok(Some(r)) => Upd::Available(r),
        Ok(None) => Upd::UpToDate,
        Err(e) => Upd::Failed(e),
    };
    *upd.lock().unwrap() = next;
    ctx.request_repaint();
}

/// Binds an account to the identity of its first successful fetch and rejects data that belongs
/// to someone else afterwards (e.g. a "follow the CLI" account after the CLI switched users).
fn check_identity(cfg: &Arc<Mutex<Config>>, id: &str, u: Usage) -> Result<Usage, String> {
    let Some(seen) = u.identity.clone() else { return Ok(u) };
    let mut c = cfg.lock().unwrap();
    let Some(a) = c.accounts.iter_mut().find(|a| a.id == id) else { return Ok(u) };
    match &a.identity {
        None => {
            a.identity = Some(seen);
            c.save();
            Ok(u)
        }
        Some(expected) if *expected == seen => Ok(u),
        Some(_) => Err(providers::auth_err(tr("err_identity"))),
    }
}

/// account id → name of another enabled account with the same identity.
fn duplicates(accounts: &[Account]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for a in accounts.iter().filter(|a| a.enabled) {
        let Some(ida) = &a.identity else { continue };
        if let Some(b) = accounts.iter().find(|b| b.enabled && b.id != a.id && b.identity.as_ref() == Some(ida)) {
            out.insert(a.id.clone(), b.name.clone());
        }
    }
    out
}

fn spawn_worker(ctx: egui::Context, cfg: Arc<Mutex<Config>>, states: States, cli: Arc<Mutex<CliIds>>, rx: Receiver<()>) {
    // The first pass and manual refreshes ignore the backoff.
    let mut force = true;
    std::thread::spawn(move || loop {
        *cli.lock().unwrap() = CliIds {
            codex: providers::codex::cli_identity(),
            claude: providers::claude::cli_identity(),
        };
        let (accounts, secs) = {
            let c = cfg.lock().unwrap();
            (c.accounts.clone(), c.settings.refresh_secs.max(60))
        };
        let handles: Vec<_> = accounts
            .into_iter()
            .filter(|a| a.enabled)
            .filter(|a| {
                force || states.lock().unwrap().get(&a.id).and_then(|s| s.next_try).is_none_or(|t| Instant::now() >= t)
            })
            .map(|acc| {
                states.lock().unwrap().entry(acc.id.clone()).or_default().loading = true;
                let (states, ctx) = (states.clone(), ctx.clone());
                ctx.request_repaint();
                let cfg = cfg.clone();
                std::thread::spawn(move || {
                    let res = providers::fetch(&acc).and_then(|u| check_identity(&cfg, &acc.id, u));
                    let mut st = states.lock().unwrap();
                    let s = st.entry(acc.id.clone()).or_default();
                    s.loading = false;
                    let min = if acc.provider == Provider::Claude { CLAUDE_MIN_SECS } else { 0 };
                    s.next_try = (min > 0).then(|| Instant::now() + Duration::from_secs(min));
                    if let Some(after) = res.as_ref().err().and_then(|e| providers::rate_after(e)) {
                        // 5, 10, 20, 40, 60 min… or longer if the server asks for it.
                        s.fails += 1;
                        let back = (CLAUDE_MIN_SECS << (s.fails - 1).min(4)).min(BACKOFF_MAX_SECS);
                        s.next_try = Some(Instant::now() + Duration::from_secs(back.max(after)));
                    } else if res.is_ok() {
                        s.fails = 0;
                    }
                    match res {
                        Ok(u) => {
                            s.usage = Some(u);
                            s.error = None;
                            s.updated = Some(Local::now());
                        }
                        Err(e) => {
                            // A new login invalidates the old numbers.
                            if is_auth_err(&e) {
                                s.usage = None;
                            }
                            if s.error.as_deref() != Some(e.as_str()) {
                                crate::log::log(format!("{}: {}", acc.name, providers::err_text(&e)));
                            }
                            s.error = Some(e)
                        }
                    }
                    ctx.request_repaint();
                })
            })
            .collect();
        for h in handles {
            let _ = h.join();
        }
        match rx.recv_timeout(Duration::from_secs(secs)) {
            Ok(()) => force = true,
            Err(RecvTimeoutError::Timeout) => force = false,
            Err(RecvTimeoutError::Disconnected) => break,
        }
        while rx.try_recv().is_ok() {}
    });
}

/// Windows 11 acrylic ("frosted glass") backdrop + rounded corners.
/// Acrylic tint (AABBGGRR): darker as the "opacity" setting goes up.
fn glass_tint(opacity: f32) -> u32 {
    let a = (0x10 as f32 + opacity.clamp(0.0, 1.0) * 0xA0 as f32) as u32;
    (a << 24) | 0x00_16_12_12
}

fn apply_glass(cc: &eframe::CreationContext<'_>, opacity: f32) {
    // Win10-style acrylic accent: real blur that also stays on when the widget isn't focused
    // (Win11 DWM backdrops turn solid grey on inactive windows).
    if let Some(h) = hwnd_of(cc) {
        accent(h, 4, glass_tint(opacity));
    }
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
        if let Ok(h) = cc.window_handle() {
            if let RawWindowHandle::Win32(w) = h.as_raw() {
                let pref: i32 = DWMWCP_ROUND;
                unsafe {
                    DwmSetWindowAttribute(
                        w.hwnd.get() as _,
                        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                        &pref as *const i32 as *const _,
                        4,
                    );
                }
            }
        }
    }
}

fn hwnd_of(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    }
}

/// SetWindowCompositionAttribute accent (3 = blur, 4 = acrylic). `color` is AABBGGRR.
fn accent(h: isize, state: i32, color: u32) {
    #[repr(C)]
    struct AccentPolicy {
        state: i32,
        flags: i32,
        color: u32,
        anim: i32,
    }
    #[repr(C)]
    struct WinCompAttrData {
        attrib: i32,
        data: *mut std::ffi::c_void,
        size: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> isize;
        fn GetProcAddress(m: isize, name: *const u8) -> *const std::ffi::c_void;
    }
    type SetWca = unsafe extern "system" fn(isize, *mut WinCompAttrData) -> i32;
    let mut p = AccentPolicy { state, flags: 2, color, anim: 0 };
    let mut d = WinCompAttrData { attrib: 19, data: &mut p as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
    unsafe {
        let m = LoadLibraryA(c"user32.dll".as_ptr() as *const u8);
        let f = GetProcAddress(m, c"SetWindowCompositionAttribute".as_ptr() as *const u8);
        if !f.is_null() {
            let f: SetWca = std::mem::transmute(f);
            f(h, &mut d);
        }
    }
}

fn set_on_top(ctx: &egui::Context, on: bool) {
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    // Segoe UI (Latin, Cyrillic) + symbol fallback + Microsoft YaHei for Chinese.
    for (name, file) in [("segoe", "segoeui.ttf"), ("segoesym", "seguisym.ttf"), ("yahei", "msyh.ttc")] {
        if let Ok(bytes) = std::fs::read(format!("{windir}\\Fonts\\{file}")) {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            let fam = fonts.families.entry(egui::FontFamily::Proportional).or_default();
            if name == "segoe" {
                fam.insert(0, name.into());
            } else {
                fam.push(name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "AiUsageWidget";

fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn autostart_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", RUN_NAME])
}

/// If start-with-Windows is on but points at another exe (the app was moved or renamed),
/// point it at this one.
pub fn fix_autostart_path() {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let Ok(out) = std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", RUN_NAME])
        .creation_flags(0x0800_0000)
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let current = text.contains(&exe.display().to_string().to_lowercase()) && text.contains("--autostart");
    if out.status.success() && !current {
        set_autostart_force(true);
    }
}

fn set_autostart(on: bool) {
    if on == autostart_enabled() {
        return;
    }
    set_autostart_force(on);
}

fn set_autostart_force(on: bool) {
    if on {
        if let Ok(exe) = std::env::current_exe() {
            // --autostart: start a little later at sign-in, when the desktop is ready.
            let v = format!("\"{}\" --autostart", exe.display());
            reg(&["add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &v, "/f"]);
        }
    } else {
        reg(&["delete", RUN_KEY, "/v", RUN_NAME, "/f"]);
    }
}

impl eframe::App for WidgetApp {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    /// Runs even while the window is hidden in the tray.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray(ctx);
        self.poll_logins();
        if std::mem::take(&mut self.restart) {
            // The new process waits for this one to exit (--updated), then takes over.
            if let Ok(exe) = std::env::current_exe() {
                let mut cmd = std::process::Command::new(exe);
                cmd.arg("--updated");
                if std::env::args().any(|a| a == "--portable") {
                    cmd.arg("--portable");
                }
                if cmd.spawn().is_ok() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shot(&ctx);
        if self.scene.is_some() {
            self.desktop_ui(ui);
            return;
        }
        if let Some(mut isl) = self.island.take() {
            isl.ui(self, ui);
            self.island = Some(isl);
            return;
        }
        let settings = self.cfg.lock().unwrap().settings.clone();
        let editing = self.draft.is_some();
        let width = if editing {
            settings.width.max(400.0)
        } else if settings.detailed {
            settings.width
        } else {
            settings.width.max(TABLE_MIN_W) // the table needs room for its columns
        };
        // The acrylic accent provides the tint; only the settings page gets extra darkening.
        let alpha = if editing { 150 } else if self.demo { 120 } else { 0 };
        let hovered = ctx.input(|i| i.pointer.has_pointer());

        let resp = egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(16, 16, 20, alpha))
            .corner_radius(8)
            .stroke(Stroke::new(1.0, Color32::from_white_alpha(20)))
            .inner_margin(Margin { left: 14, right: 14, top: 6, bottom: 12 })
            .show(ui, |ui| {
                ui.set_width(width - 28.0);
                // Background: drag to move, right-click for the menu.
                let bg = ui.interact(ui.max_rect().expand(14.0), ui.id().with("bg"), Sense::click_and_drag());
                if bg.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if bg.double_clicked() && !editing {
                    let mut c = self.cfg.lock().unwrap();
                    c.settings.detailed = !c.settings.detailed;
                    c.save();
                }
                bg.context_menu(|ui| self.context_menu(ui));

                self.top_bar(ui, hovered);
                if editing {
                    self.settings_view(ui);
                } else {
                    self.accounts_view(ui);
                }
                if let Some((msg, err, t)) = &self.toast {
                    if t.elapsed() < Duration::from_secs(8) {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(
                            RichText::new(msg).size(11.0).color(if *err { Color32::from_rgb(255, 140, 120) } else { Color32::from_rgb(120, 220, 160) }),
                        ).wrap());
                    } else {
                        self.toast = None;
                    }
                }
            });

        let h = if self.draft.is_some() { SETTINGS_H } else { resp.response.rect.height().ceil() + 4.0 };
        let want = egui::vec2(width, h);
        if (want - self.last_size).length() > 1.0 {
            self.last_size = want;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(want));
        }

        if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
            if self.last_pos.is_some_and(|p| (p - r.min).length() > 0.5) {
                self.pos_changed = Some(Instant::now());
            }
            self.last_pos = Some(r.min);
        }
        if self.pos_changed.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            self.pos_changed = None;
            if let Some(p) = self.last_pos {
                let mut c = self.cfg.lock().unwrap();
                c.settings.pos = Some([p.x, p.y]);
                c.save();
            }
        }

        let fast = self.pos_changed.is_some() || self.pending.is_some() || self.toast.is_some();
        ctx.request_repaint_after(Duration::from_secs(if fast { 1 } else { 30 }));
    }
}
