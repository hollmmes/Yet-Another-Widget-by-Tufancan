#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod login;
mod providers;
mod update;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let _ = env_logger::try_init();
    update::cleanup();
    if std::env::args().any(|a| a == "--version") {
        println!("{}", update::VERSION);
        return Ok(());
    }
    // `ai-kullanim-takip --check` prints the usage of every account to the console (for debugging).
    if std::env::args().any(|a| a == "--check") {
        let cfg = config::Config::load();
        for acc in cfg.accounts.iter().filter(|a| a.enabled) {
            match providers::fetch(acc) {
                Ok(u) => {
                    println!("[OK] {} ({:?}) plan={:?} email={:?}", acc.name, acc.provider, u.plan, u.email);
                    for w in u.windows {
                        println!("     {:<20} {:>5.1}%  reset={:?}", w.label, w.used, w.resets_at);
                    }
                }
                Err(e) => println!("[--] {} ({:?}): {}", acc.name, acc.provider, e),
            }
        }
        return Ok(());
    }

    let s = config::Config::load().settings;
    let mut vp = egui::ViewportBuilder::default()
        .with_title("AI Kullanım Takip")
        .with_inner_size([s.width, 160.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false);
    if s.always_on_top {
        vp = vp.with_always_on_top();
    }
    if let Some([x, y]) = s.pos {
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
