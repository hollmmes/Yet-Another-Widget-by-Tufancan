#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod demo;
mod i18n;
mod instance;
mod login;
mod providers;
mod tray;
mod update;

use eframe::egui;

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> eframe::Result<()> {
    let _ = env_logger::try_init();
    update::cleanup();
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);

    if has("--version") {
        println!("{}", update::VERSION);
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

    // One widget at a time: a second start just brings the running one back.
    if !demo && !instance::acquire(has("--updated")) {
        instance::signal_show();
        return Ok(());
    }

    let icon = egui::IconData { rgba: tray::ring_rgba(64, Some(70.0), 80.0), width: 64, height: 64 };
    let mut vp = egui::ViewportBuilder::default()
        .with_title(i18n::t("app_name"))
        .with_icon(icon)
        .with_inner_size([s.width.max(340.0), 160.0])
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
    if let (Some([x, y]), false) = (s.pos, demo) {
        vp = vp.with_position([x, y]);
    }

    eframe::run_native(
        "AiUsageWidget",
        eframe::NativeOptions {
            viewport: vp,
            // wgpu can't do per-pixel transparency on Windows; OpenGL can.
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(app::WidgetApp::new(cc)))),
    )
}
