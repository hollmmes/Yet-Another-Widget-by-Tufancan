#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod demo;
mod devices;
mod i18n;
mod install;
mod instance;
mod log;
mod login;
mod lyrics;
mod media;
mod providers;
mod tray;
mod update;
mod video;

use eframe::egui;
use log::log;

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// True if a point (in screen pixels) is on any connected monitor.
#[cfg(windows)]
fn on_screen(x: f32, y: f32) -> bool {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONULL};
    let pt = POINT { x: x as i32, y: y as i32 };
    !unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONULL) }.is_null()
}
#[cfg(not(windows))]
fn on_screen(_x: f32, _y: f32) -> bool {
    true
}

/// How many times a failed start re-launches itself (e.g. right after boot, before the GPU
/// driver or the desktop is ready).
const MAX_RETRIES: u32 = 5;

fn relaunch(args: &[String], attempt: u32) {
    let mut a: Vec<String> = args.iter().skip(1).filter(|x| !x.starts_with("--retry=")).cloned().collect();
    a.push(format!("--retry={attempt}"));
    if let Ok(exe) = std::env::current_exe() {
        log(format!("relaunching (attempt {attempt}) in 5 s"));
        std::thread::sleep(std::time::Duration::from_secs(5));
        let _ = std::process::Command::new(exe).args(a).spawn();
    }
}

fn main() -> eframe::Result<()> {
    let _ = env_logger::try_init();
    log::install_panic_hook();
    update::cleanup();
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let retry: u32 = args
        .iter()
        .find_map(|a| a.strip_prefix("--retry=").and_then(|n| n.parse().ok()))
        .unwrap_or(0);

    if has("--version") {
        println!("{}", update::VERSION);
        return Ok(());
    }
    if has("--media") {
        media::probe();
        return Ok(());
    }
    if has("--devices") {
        devices::probe();
        return Ok(());
    }
    // Developer helper: regenerate assets/app.ico.
    if let Some(path) = arg_value(&args, "--write-icon") {
        if let Err(e) = tray::write_ico(std::path::Path::new(&path)) {
            eprintln!("{e}");
        }
        return Ok(());
    }
    let demo = has("--demo");
    let s = if demo { demo::config(false).settings } else { config::Config::load().settings };
    i18n::set_lang(&arg_value(&args, "--lang").unwrap_or(s.lang.clone()));

    // `--check` prints the usage of every account to the console (for debugging).
    if has("--check") {
        let cfg = config::Config::load();
        for acc in cfg.accounts.iter().filter(|a| a.enabled) {
            match providers::fetch(acc) {
                Ok(u) => {
                    println!("[OK] {} ({:?}) plan={:?} email={:?}", acc.name, acc.provider, u.plan, u.email);
                    for w in u.windows {
                        println!("     {:<20} {:>5.1}%  reset={:?}", w.label(), w.used, w.resets_at);
                    }
                }
                Err(e) => println!("[--] {} ({:?}): {}", acc.name, acc.provider, providers::err_text(&e)),
            }
        }
        return Ok(());
    }

    if has("--uninstall") {
        install::uninstall();
        return Ok(());
    }

    if !demo {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        log(format!("start v{} from {exe} args={:?}", update::VERSION, &args[1..]));
    }

    // Always run from one place: a copy started from Downloads (or anywhere else) installs
    // itself into %LOCALAPPDATA%\Programs\AiKullanimTakip and starts from there, so there is
    // never a second, out-of-date copy. `--portable` (and debug builds) skip this.
    let portable = has("--portable") || cfg!(debug_assertions);
    if !demo && !portable && !install::running_from_install_dir() {
        // After an update the previous process may still be exiting: don't mistake it for a
        // running copy (the installed copy started below waits for it).
        if instance::is_running() && !has("--updated") {
            log("already running → showing it");
            instance::signal_show();
            return Ok(());
        }
        match install::install_self() {
            Ok(target) => {
                let rest: Vec<&String> = args.iter().skip(1).collect();
                if std::process::Command::new(&target).args(rest).spawn().is_ok() {
                    return Ok(());
                }
                log("could not start the installed copy; running from here");
            }
            Err(e) => log(format!("install failed ({e}); running from here")),
        }
    }

    // Started by Windows at sign-in: give the desktop, tray and GPU driver a moment.
    if has("--autostart") && retry == 0 {
        std::thread::sleep(std::time::Duration::from_secs(6));
    }

    // One widget at a time: a second start just brings the running one back. Restarts
    // (update / retry) wait for the previous process to exit first.
    if !demo && !instance::acquire(has("--updated") || retry > 0) {
        log("another instance is running → asking it to show");
        instance::signal_show();
        return Ok(());
    }

    if !demo && install::running_from_install_dir() {
        std::thread::spawn(install::register);
    }

    let icon = egui::IconData { rgba: tray::app_icon_rgba(64), width: 64, height: 64 };
    let mut vp = egui::ViewportBuilder::default()
        .with_title(i18n::t("app_name"))
        .with_icon(icon)
        .with_inner_size([s.width.max(app::TABLE_MIN_W), 160.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(s.taskbar && !demo);
    if demo && has("--desktop") {
        vp = vp.with_inner_size([demo::SCENE_W as f32, demo::SCENE_H as f32]).with_position([20.0, 20.0]);
    }
    if s.always_on_top && !demo {
        vp = vp.with_always_on_top();
    }
    let island = s.island || has("--island");
    if island {
        // Island: a fixed, mostly transparent, click-through window at the top centre.
        vp = vp
            .with_inner_size([app::island::WIN_W, app::island::WIN_H])
            .with_position(app::island::top_center())
            .with_always_on_top()
            .with_taskbar(false);
    } else if let (Some([x, y]), false) = (s.pos, demo) {
        // A monitor that was unplugged (or isn't up yet) would leave the widget invisible.
        if on_screen(x + 40.0, y + 20.0) {
            vp = vp.with_position([x, y]);
        } else {
            log(format!("saved position {x},{y} is off-screen → using the default position"));
        }
    }

    let res = eframe::run_native(
        "AiUsageWidget",
        eframe::NativeOptions {
            viewport: vp,
            // wgpu can't do per-pixel transparency on Windows; OpenGL can.
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(app::WidgetApp::new(cc)))),
    );
    if let Err(e) = &res {
        log(format!("window failed to start: {e}"));
        if !demo && retry < MAX_RETRIES {
            relaunch(&args, retry + 1);
        }
    } else if !demo {
        log("exit");
    }
    res
}
