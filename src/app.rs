use crate::config::{app_dir, new_id, Account, Config, Provider, Source};
use crate::login;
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

#[derive(Default, Clone)]
pub struct AccState {
    pub usage: Option<Usage>,
    pub error: Option<String>,
    pub updated: Option<DateTime<Local>>,
    pub loading: bool,
}

type States = Arc<Mutex<HashMap<String, AccState>>>;

#[derive(Clone, Copy, PartialEq)]
enum SrcKind {
    Default,
    Dir,
    Token,
}

struct AddForm {
    name: String,
    provider: Provider,
    kind: SrcKind,
    path: String,
    token: String,
}

impl Default for AddForm {
    fn default() -> Self {
        AddForm { name: String::new(), provider: Provider::Codex, kind: SrcKind::Default, path: String::new(), token: String::new() }
    }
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
    form: AddForm,
    autostart: bool,
    last_size: egui::Vec2,
    last_pos: Option<egui::Pos2>,
    pos_changed: Option<Instant>,
    upd: Arc<Mutex<Upd>>,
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
        Provider::Google => Color32::from_rgb(100, 155, 250),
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
        return "sıfırlandı".into();
    }
    let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
    if d > 0 {
        format!("{d}g {h}sa")
    } else if h > 0 {
        format!("{h}sa {m}dk")
    } else {
        format!("{}dk", m.max(1))
    }
}

fn effective_used(w: &providers::Window) -> f64 {
    match w.resets_at {
        Some(t) if t <= Utc::now() => 0.0,
        _ => w.used,
    }
}

fn is_weekly(w: &providers::Window) -> bool {
    w.label.starts_with("Haftalık")
}

/// (session window, main weekly window)
fn split_windows(u: &Usage) -> (Option<&providers::Window>, Option<&providers::Window>) {
    let session = u.windows.iter().find(|w| !is_weekly(w));
    let weekly = u.windows.iter().find(|w| w.label == "Haftalık").or(u.windows.iter().find(|w| is_weekly(w)));
    (session.or(weekly), if session.is_some() { weekly } else { None })
}

fn is_auth_err(e: &str) -> bool {
    let l = e.to_lowercase();
    l.contains("giriş") || l.contains("login") || l.contains("oturum")
}

fn can_login(p: Provider) -> bool {
    p != Provider::Google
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

        std::thread::spawn(fix_autostart_path);
        let config = Config::load();
        apply_glass(cc, config.settings.opacity);
        let hwnd = hwnd_of(cc);
        let cfg = Arc::new(Mutex::new(config));
        let states: States = Arc::default();
        let (tx, rx) = mpsc::channel::<()>();
        spawn_worker(cc.egui_ctx.clone(), cfg.clone(), states.clone(), rx);
        let upd = Arc::new(Mutex::new(Upd::Idle));
        {
            // Check for updates shortly after start, then every 6 hours.
            let (upd, ctx) = (upd.clone(), cc.egui_ctx.clone());
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                check_update(&upd, &ctx);
                std::thread::sleep(Duration::from_secs(6 * 3600));
            });
        }
        let (login_tx, login_rx) = mpsc::channel();

        WidgetApp {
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
            form: AddForm::default(),
            autostart: autostart_enabled(),
            last_size: egui::Vec2::ZERO,
            last_pos: None,
            pos_changed: None,
        }
    }

    fn refresh(&self) {
        let _ = self.tx.send(());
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
                Ok((dir, email)) => {
                    let mut c = self.cfg.lock().unwrap();
                    apply_login(&mut c.accounts, o.provider, o.target.as_deref(), &dir, &email);
                    c.save();
                    if let Some(d) = &mut self.draft {
                        apply_login(&mut d.accounts, o.provider, o.target.as_deref(), &dir, &email);
                    }
                    drop(c);
                    self.toast = Some((format!("{email} bağlandı"), false, Instant::now()));
                    self.refresh();
                }
                Err(e) if e.contains("iptal") => {}
                Err(e) => self.toast = Some((e, true, Instant::now())),
            }
        }
    }

    fn login_pill(&mut self, ui: &mut egui::Ui, provider: Provider, target: Option<String>) {
        let waiting = self.pending.as_ref().is_some_and(|p| p.target == target && p.provider == provider);
        if waiting {
            ui.add(egui::Spinner::new().size(11.0)).on_hover_text("Tarayıcıda giriş bekleniyor");
        } else if ui.add(pill("Giriş yap")).on_hover_text("Tarayıcıda hesabına giriş yap").clicked() {
            self.start_login(ui.ctx(), provider, target);
        }
    }

    // ---------------------------------------------------------------- update

    /// Always-visible "update available" pill (and install progress).
    fn update_badge(&mut self, ui: &mut egui::Ui) {
        let state = self.upd.lock().unwrap().clone();
        match state {
            Upd::Available(rel) => {
                let b = egui::Button::new(RichText::new(format!("⬆ v{} güncelle", rel.version)).size(11.0).color(Color32::WHITE))
                    .fill(Color32::from_rgba_unmultiplied(40, 200, 150, 90))
                    .corner_radius(8);
                if ui.add(b).on_hover_text("Yeni sürümü indir, doğrula ve yeniden başlat").clicked() {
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
                ui.label(RichText::new("güncelleniyor…").size(10.5).color(DIM));
            }
            // A failed background *check* stays quiet (shown in settings); a failed *install* is shown.
            Upd::InstallFailed(e) => {
                if ui.add(pill("⚠ güncelleme")).on_hover_text(format!("{e}\nTekrar denemek için tıkla")).clicked() {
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
                ui.label(RichText::new("Ayarlar").size(13.0).color(TEXT));
            }
            self.update_badge(ui);
            if !(hovered || editing) {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_btn(ui, "✖", "Kapat").clicked() {
                    if editing {
                        self.draft = None;
                    } else {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                if icon_btn(ui, "⚙", "Ayarlar").clicked() {
                    self.toggle_settings();
                }
                if icon_btn(ui, "🔄", "Şimdi yenile").clicked() {
                    self.refresh();
                }
                let r = icon_btn(ui, "➕", "Hesap ekle");
                egui::Popup::menu(&r).show(|ui| self.add_menu(ui));
            });
        });
    }

    fn add_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("ChatGPT hesabı ekle").clicked() {
            self.start_login(ui.ctx(), Provider::Codex, None);
            ui.close();
        }
        if ui.button("Claude hesabı ekle").clicked() {
            self.start_login(ui.ctx(), Provider::Claude, None);
            ui.close();
        }
    }

    fn context_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("➕  Hesap ekle", |ui| self.add_menu(ui));
        if ui.button("🔄  Yenile").clicked() {
            self.refresh();
            ui.close();
        }
        if ui.button("⚙  Ayarlar").clicked() {
            self.toggle_settings();
            ui.close();
        }
        let mut c = self.cfg.lock().unwrap();
        let mut changed = ui.checkbox(&mut c.settings.compact, "Kompakt").changed();
        if ui.checkbox(&mut c.settings.always_on_top, "Her zaman üstte").changed() {
            set_on_top(ui.ctx(), c.settings.always_on_top);
            changed = true;
        }
        if changed {
            c.save();
        }
        drop(c);
        ui.separator();
        if ui.button("Çıkış").clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn toggle_settings(&mut self) {
        if self.draft.is_some() {
            self.draft = None;
        } else {
            self.draft = Some(self.cfg.lock().unwrap().clone());
            self.form = AddForm::default();
            self.autostart = autostart_enabled();
        }
    }

    fn accounts_view(&mut self, ui: &mut egui::Ui) {
        let cfg = self.cfg.lock().unwrap().clone();
        let states = self.states.lock().unwrap().clone();
        let alert = cfg.settings.alert_pct;
        let accounts: Vec<Account> = cfg.accounts.into_iter().filter(|a| a.enabled).collect();

        if accounts.is_empty() {
            ui.label(RichText::new("Henüz hesap yok").color(DIM));
            ui.horizontal(|ui| {
                self.login_pill_new(ui, Provider::Codex, "ChatGPT ekle");
                self.login_pill_new(ui, Provider::Claude, "Claude ekle");
            });
        }
        for (i, acc) in accounts.iter().enumerate() {
            if i > 0 {
                if cfg.settings.compact {
                    ui.add_space(3.0);
                } else {
                    ui.add_space(5.0);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, Color32::from_white_alpha(18)));
                    ui.add_space(5.0);
                }
            }
            let st = states.get(&acc.id).cloned().unwrap_or_default();
            if cfg.settings.compact {
                self.compact_row(ui, acc, &st, alert);
            } else {
                self.account_card(ui, acc, &st, alert);
            }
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
            ui.label(RichText::new(format!("{} girişi bekleniyor…", provider.label())).size(11.0).color(DIM));
        });
        ui.horizontal(|ui| {
            if ui
                .add(pill("📋 Adresi yapıştır"))
                .on_hover_text("Tarayıcı \"siteye ulaşılamıyor\" dediyse adres çubuğundaki\nlocalhost/...code=... adresini kopyala ve buna bas")
                .clicked()
            {
                let text = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
                if text.contains("code=") || text.contains("error=") {
                    if let Some(p) = &self.pending {
                        let _ = p.paste.send(text);
                    }
                } else {
                    self.toast = Some(("Panoda giriş adresi yok — önce tarayıcıdaki adresi kopyala".into(), true, Instant::now()));
                }
            }
            if ui.add(pill("iptal")).clicked() {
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
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if needs_login {
                    self.login_pill(ui, acc.provider, Some(acc.id.clone()));
                } else if st.loading {
                    ui.add(egui::Spinner::new().size(10.0));
                } else if let Some(t) = st.updated {
                    ui.label(RichText::new(t.format("%H:%M").to_string()).size(10.5).color(DIM))
                        .on_hover_text("Son güncelleme");
                }
                if st.error.is_some() && usage.is_some() {
                    ui.label(RichText::new("⚠").size(12.0).color(Color32::from_rgb(250, 190, 100)))
                        .on_hover_text(st.error.clone().unwrap_or_default());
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
                let label = if r.is_empty() { w.label.clone() } else { format!("{} · ↻ {r}", w.label) };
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
                    let label = if r.is_empty() { wk.label.clone() } else { format!("{} · ↻ {r}", wk.label) };
                    ui.label(RichText::new(label).size(11.5).color(DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("kalan %{left:.0}"))
                                .size(12.0)
                                .strong()
                                .color(if wu >= alert - 20.0 { pct_color(wu, alert) } else { NAME }),
                        )
                        .on_hover_text(format!("Kullanılan %{wu:.0}"));
                    });
                });
            }
        } else if let Some(e) = &st.error {
            ui.add(egui::Label::new(RichText::new(short_err(e)).size(11.0).color(DIM)).wrap());
        } else {
            ui.label(RichText::new("yükleniyor…").size(11.0).color(DIM));
        }
    }

    fn compact_row(&mut self, ui: &mut egui::Ui, acc: &Account, st: &AccState, alert: f64) {
        let needs_login = st.error.as_deref().is_some_and(is_auth_err) && can_login(acc.provider);
        ui.horizontal(|ui| {
            let resp = Self::name_label(ui, acc, 13.0, 84.0, true);
            let (session, weekly) = st.usage.as_ref().map(split_windows).unwrap_or((None, None));
            match session {
                Some(w) if !needs_login => {
                    let u = effective_used(w);
                    let mut tip = format!("{}: %{u:.0}  ↻ {}", w.label, fmt_reset(w.resets_at));
                    if let Some(wk) = weekly {
                        tip += &format!("\nHaftalık kalan %{:.0}  ↻ {}", 100.0 - effective_used(wk), fmt_reset(wk.resets_at));
                    }
                    resp.on_hover_text(tip);
                    let bw = (ui.available_width() - 44.0 - if weekly.is_some() { 56.0 } else { 0.0 }).max(30.0);
                    bar(ui, bw, 4.0, u, alert);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(wk) = weekly {
                            let wu = effective_used(wk);
                            ui.add_sized(
                                [50.0, 14.0],
                                egui::Label::new(
                                    RichText::new(format!("H %{:.0}", 100.0 - wu))
                                        .size(11.0)
                                        .color(if wu >= alert - 20.0 { pct_color(wu, alert) } else { DIM }),
                                ),
                            )
                            .on_hover_text("Haftalık kalan");
                        }
                        ui.label(RichText::new(format!("{u:.0}%")).size(13.0).strong().color(pct_color(u, alert)));
                    });
                }
                _ => {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if needs_login {
                            self.login_pill(ui, acc.provider, Some(acc.id.clone()));
                        } else if let Some(e) = &st.error {
                            ui.label(RichText::new("⚠").color(DIM)).on_hover_text(e);
                        } else {
                            ui.add(egui::Spinner::new().size(10.0));
                        }
                    });
                }
            }
        });
    }

    // ---------------------------------------------------------------- settings

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        let Some(mut draft) = self.draft.take() else { return };
        let mut close = false;

        egui::ScrollArea::vertical()
            .max_height(SETTINGS_H - 56.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                section(ui, "Hesaplar");
                let mut remove = None;
                let mut swap = None;
                let mut relogin = None;
                let n = draft.accounts.len();
                for (i, a) in draft.accounts.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut a.enabled, "").on_hover_text("Widget'ta göster");
                        let (r, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, provider_color(a.provider));
                        ui.add(egui::TextEdit::singleline(&mut a.name).desired_width(150.0))
                            .on_hover_text(match &a.source {
                                Source::Dir { path } => format!("{} · {path}", a.provider.label()),
                                Source::Default => format!("{} · varsayılan CLI girişi", a.provider.label()),
                                Source::Token { .. } => format!("{} · token", a.provider.label()),
                            });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_btn(ui, "🗑", "Sil").clicked() {
                                remove = Some(i);
                            }
                            if i + 1 < n && icon_btn(ui, "⏷", "Aşağı").clicked() {
                                swap = Some(i);
                            }
                            if i > 0 && icon_btn(ui, "⏶", "Yukarı").clicked() {
                                swap = Some(i - 1);
                            }
                            if can_login(a.provider) && ui.add(pill("Giriş")).on_hover_text("Bu hesaba yeniden giriş yap").clicked() {
                                relogin = Some((a.provider, a.id.clone()));
                            }
                        });
                    });
                }
                if let Some(i) = remove {
                    draft.accounts.remove(i);
                }
                if let Some(i) = swap {
                    draft.accounts.swap(i, i + 1);
                }
                if let Some((p, id)) = relogin {
                    // Save first so the login result lands on the right account.
                    self.commit(&mut draft);
                    self.start_login(ui.ctx(), p, Some(id));
                }

                ui.add_space(8.0);
                section(ui, "Hesap ekle");
                ui.label(RichText::new("Butona bas, açılan tarayıcıda giriş yap — hesap otomatik eklenir. Aynı servisten istediğin kadar hesap ekleyebilirsin.").size(11.0).color(DIM));
                ui.horizontal(|ui| {
                    if ui.add(big_btn("ChatGPT hesabı ekle", Provider::Codex)).clicked() {
                        self.commit(&mut draft);
                        self.start_login(ui.ctx(), Provider::Codex, None);
                    }
                    if ui.add(big_btn("Claude hesabı ekle", Provider::Claude)).clicked() {
                        self.commit(&mut draft);
                        self.start_login(ui.ctx(), Provider::Claude, None);
                    }
                });
                ui.label(
                    RichText::new("Başka bir hesap eklerken tarayıcıda o siteden çıkış yap ya da gizli pencere kullan; yoksa aynı hesap tekrar gelir.")
                        .size(10.5)
                        .color(DIM),
                );
                self.pending_row(ui);
                egui::CollapsingHeader::new(RichText::new("Gelişmiş: klasör / token / Google").size(12.0).color(DIM))
                    .default_open(false)
                    .show(ui, |ui| self.add_form(ui, &mut draft));

                ui.add_space(8.0);
                section(ui, "Görünüm");
                let s = &mut draft.settings;
                ui.add(egui::Slider::new(&mut s.opacity, 0.0..=1.0).text("cam koyuluğu"));
                ui.add(egui::Slider::new(&mut s.width, 220.0..=460.0).text("genişlik"));
                ui.add(egui::Slider::new(&mut s.refresh_secs, 60..=900).text("sn yenileme"));
                ui.add(egui::Slider::new(&mut s.alert_pct, 50.0..=100.0).text("% uyarı eşiği"));
                ui.checkbox(&mut s.always_on_top, "Her zaman üstte");
                ui.checkbox(&mut s.compact, "Kompakt görünüm");
                ui.checkbox(&mut self.autostart, "Windows açılışında başlat");

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(big_btn("Kaydet", Provider::Codex)).clicked() {
                        set_on_top(ui.ctx(), draft.settings.always_on_top);
                        set_autostart(self.autostart);
                        self.commit(&mut draft);
                        close = true;
                    }
                    if ui.button("Vazgeç").clicked() {
                        close = true;
                    }
                });
                ui.add_space(6.0);
                section(ui, "Sürüm");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("v{}", update::VERSION)).size(12.0).color(NAME));
                    let st = self.upd.lock().unwrap().clone();
                    match st {
                        Upd::Checking => {
                            ui.add(egui::Spinner::new().size(10.0));
                        }
                        Upd::UpToDate => {
                            ui.label(RichText::new("güncel ✓").size(11.0).color(DIM));
                        }
                        Upd::Available(r) => {
                            ui.label(RichText::new(format!("v{} mevcut — üstteki butona bas", r.version)).size(11.0).color(Color32::from_rgb(120, 220, 160)));
                        }
                        Upd::Failed(e) | Upd::InstallFailed(e) => {
                            ui.label(RichText::new("denetlenemedi").size(11.0).color(DIM)).on_hover_text(e);
                        }
                        _ => {}
                    }
                    if ui.add(pill("Güncellemeleri denetle")).clicked() {
                        let (upd, ctx) = (self.upd.clone(), ui.ctx().clone());
                        std::thread::spawn(move || check_update(&upd, &ctx));
                    }
                });
                ui.hyperlink_to(
                    RichText::new(format!("github.com/{}", update::REPO)).size(10.5),
                    format!("https://github.com/{}", update::REPO),
                );
                ui.label(RichText::new(app_dir().display().to_string()).size(10.0).color(DIM));
            });

        if !close {
            self.draft = Some(draft);
        }
    }

    fn commit(&mut self, draft: &mut Config) {
        let mut c = self.cfg.lock().unwrap();
        draft.settings.pos = c.settings.pos;
        *c = draft.clone();
        c.save();
        drop(c);
        if let Some(h) = self.hwnd {
            accent(h, 4, glass_tint(draft.settings.opacity));
        }
        self.refresh();
    }

    fn add_form(&mut self, ui: &mut egui::Ui, draft: &mut Config) {
        let f = &mut self.form;
        egui::Grid::new("addform").num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
            ui.label("Ad");
            ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(190.0));
            ui.end_row();
            ui.label("Servis");
            egui::ComboBox::from_id_salt("prov").selected_text(f.provider.label()).width(190.0).show_ui(ui, |ui| {
                for p in Provider::all() {
                    ui.selectable_value(&mut f.provider, p, p.label());
                }
            });
            ui.end_row();
            ui.label("Kaynak");
            ui.vertical(|ui| {
                ui.radio_value(&mut f.kind, SrcKind::Default, "Varsayılan CLI girişi");
                if f.provider != Provider::Google {
                    ui.radio_value(&mut f.kind, SrcKind::Dir, "Mevcut klasör");
                }
                ui.radio_value(&mut f.kind, SrcKind::Token, "Token yapıştır");
            });
            ui.end_row();
        });
        match f.kind {
            SrcKind::Dir => {
                ui.add(egui::TextEdit::singleline(&mut f.path).hint_text("CLAUDE_CONFIG_DIR / CODEX_HOME klasörü").desired_width(300.0));
            }
            SrcKind::Token => {
                ui.add(egui::TextEdit::singleline(&mut f.token).password(true).hint_text("access token").desired_width(300.0));
            }
            SrcKind::Default => {}
        }
        if ui.button("Ekle").clicked() {
            let source = match f.kind {
                SrcKind::Default => Some(Source::Default),
                SrcKind::Dir if !f.path.trim().is_empty() => Some(Source::Dir { path: f.path.trim().into() }),
                SrcKind::Token if !f.token.trim().is_empty() => Some(Source::Token { token: f.token.trim().into() }),
                _ => None,
            };
            if let Some(source) = source {
                let name = if f.name.trim().is_empty() { f.provider.label().to_string() } else { f.name.trim().to_string() };
                draft.accounts.push(Account { id: new_id(), name, provider: f.provider, source, enabled: true });
                *f = AddForm::default();
            }
        }
    }
}

fn apply_login(accounts: &mut Vec<Account>, provider: Provider, target: Option<&str>, dir: &str, email: &str) {
    let source = Source::Dir { path: dir.to_string() };
    if let Some(a) = target.and_then(|id| accounts.iter_mut().find(|a| a.id == id)) {
        a.source = source;
        if matches!(a.name.as_str(), "Claude" | "ChatGPT" | "ChatGPT / Codex") || a.name.is_empty() {
            a.name = email.to_string();
        }
        a.enabled = true;
        return;
    }
    // Same email already added with this provider → just point it at the new login.
    if let Some(a) = accounts.iter_mut().find(|a| a.provider == provider && a.name == email) {
        a.source = source;
        return;
    }
    accounts.push(Account { id: new_id(), name: email.to_string(), provider, source, enabled: true });
}

fn short_err(e: &str) -> String {
    if is_auth_err(e) { "Giriş gerekli".into() } else { e.chars().take(90).collect() }
}

fn section(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(13.0).strong().color(TEXT));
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

fn spawn_worker(ctx: egui::Context, cfg: Arc<Mutex<Config>>, states: States, rx: Receiver<()>) {
    std::thread::spawn(move || loop {
        let (accounts, secs) = {
            let c = cfg.lock().unwrap();
            (c.accounts.clone(), c.settings.refresh_secs.max(60))
        };
        let handles: Vec<_> = accounts
            .into_iter()
            .filter(|a| a.enabled)
            .map(|acc| {
                states.lock().unwrap().entry(acc.id.clone()).or_default().loading = true;
                let (states, ctx) = (states.clone(), ctx.clone());
                ctx.request_repaint();
                std::thread::spawn(move || {
                    let res = providers::fetch(&acc);
                    let mut st = states.lock().unwrap();
                    let s = st.entry(acc.id.clone()).or_default();
                    s.loading = false;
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
            Ok(()) | Err(RecvTimeoutError::Timeout) => while rx.try_recv().is_ok() {},
            Err(RecvTimeoutError::Disconnected) => break,
        }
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
    for (name, file) in [("segoe", "segoeui.ttf"), ("segoesym", "seguisym.ttf")] {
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
    if out.status.success() && !text.contains(&exe.display().to_string().to_lowercase()) {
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
            let v = format!("\"{}\"", exe.display());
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

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_logins();
        let settings = self.cfg.lock().unwrap().settings.clone();
        let editing = self.draft.is_some();
        let width = if editing { settings.width.max(400.0) } else { settings.width };
        // The acrylic accent provides the tint; only the settings page gets extra darkening.
        let alpha = if editing { 150 } else { 0 };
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
                    c.settings.compact = !c.settings.compact;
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
