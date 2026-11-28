//! Tiny append-only log at %APPDATA%\AiUsageWidget\yet-another-widget.log (rotated at 512 KB).
//! Never logs tokens: only events, errors and file paths.

use std::io::Write;

fn path() -> std::path::PathBuf {
    crate::config::app_dir().join("yet-another-widget.log")
}

pub fn log(msg: impl AsRef<str>) {
    let p = path();
    let _ = std::fs::create_dir_all(crate::config::app_dir());
    if std::fs::metadata(&p).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&p, p.with_extension("old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(
            f,
            "{} [{}] {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            std::process::id(),
            msg.as_ref()
        );
    }
}

/// Writes panics to the log before the process dies.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log(format!("PANIC: {info}"));
        prev(info);
    }));
}
