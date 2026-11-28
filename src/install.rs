//! Self-install: the app always runs from one place, appears in the Start menu and in
//! Settings → Apps, and can be uninstalled from there.
//!
//! - Run from anywhere else (e.g. Downloads) → copies itself to
//!   `%LOCALAPPDATA%\Programs\AiKullanimTakip` and starts from there.
//! - Run from the install folder → makes sure the Start menu shortcut and the uninstall entry
//!   exist (once per version).
//! - `--uninstall` → asks, removes shortcut / startup entry / uninstall entry / program folder,
//!   and optionally the sign-ins and settings.
//!
//! The folder, registry keys and data folder keep their 0.x ("AI Kullanım Takip") names so
//! sign-ins and settings carry over; only the exe and what the user sees were renamed in 1.0.
//! A 0.x install updates its `ai-kullanim-takip.exe` in place; that copy then re-installs itself
//! as `yet-another-widget.exe` and the old file and shortcut are cleaned up.

use crate::i18n::t;
use crate::log::log;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\AiKullanimTakip";
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const EXE_NAME: &str = "yet-another-widget.exe";
/// The exe name before 1.0.
const LEGACY_EXE: &str = "ai-kullanim-takip.exe";

pub fn install_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_default().join("Programs").join("AiKullanimTakip")
}

pub fn installed_exe() -> PathBuf {
    install_dir().join(EXE_NAME)
}

fn shortcut_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_default()
        .join(r"Microsoft\Windows\Start Menu\Programs")
        .join(format!("{}.lnk", t("app_name")))
}

fn same_file(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    norm(a) == norm(b)
}

pub fn running_from_install_dir() -> bool {
    std::env::current_exe().map(|e| same_file(&e, &installed_exe())).unwrap_or(false)
}

/// Version printed by another copy of the app (`--version`).
fn version_of(exe: &Path) -> Option<String> {
    let out = Command::new(exe).arg("--version").creation_flags(NO_WINDOW).output().ok()?;
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// Copies this exe into the install folder unless a newer version is already there.
/// Returns the path to start.
pub fn install_self() -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = installed_exe();
    std::fs::create_dir_all(install_dir()).map_err(|e| e.to_string())?;
    if target.exists() {
        if let Some(v) = version_of(&target) {
            if crate::update::is_newer(&v, crate::update::VERSION) {
                log(format!("installed v{v} is newer than this copy; starting it"));
                return Ok(target);
            }
        }
        // A running exe can be renamed but not overwritten.
        let old = target.with_extension("old.exe");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(&target, &old);
    }
    std::fs::copy(&me, &target).map_err(|e| format!("copy failed: {e}"))?;
    log(format!("installed v{} from {}", crate::update::VERSION, me.display()));
    Ok(target)
}

fn reg(args: &[&str]) -> bool {
    Command::new("reg").args(args).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
}

/// Runs a PowerShell snippet hidden (passed as -EncodedCommand so non-ASCII paths survive).
fn powershell(script: &str) -> bool {
    use base64::Engine;
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let enc = base64::engine::general_purpose::STANDARD.encode(utf16);
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-EncodedCommand", &enc])
        .creation_flags(NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Start menu shortcut + "Apps" entry. Cheap no-op when already done for this version.
pub fn register() {
    let exe = installed_exe();
    // Left over from a 0.x install (that copy may still be exiting: retry for a bit).
    let legacy = install_dir().join(LEGACY_EXE);
    if legacy.exists() {
        std::thread::spawn(move || {
            for _ in 0..20 {
                let _ = std::fs::remove_file(legacy.with_extension("old.exe"));
                if std::fs::remove_file(&legacy).is_ok() || !legacy.exists() {
                    log("removed the 0.x exe");
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
    }
    let marker = install_dir().join(".registered");
    let stamp = format!("{}|{}", crate::update::VERSION, crate::i18n::current_code());
    if std::fs::read_to_string(&marker).ok().as_deref() == Some(stamp.as_str()) && shortcut_path().exists() {
        return;
    }

    // Start menu shortcut (remove one with an old, other-language name first).
    let programs = shortcut_path().parent().map(Path::to_path_buf).unwrap_or_default();
    if let Ok(rd) = std::fs::read_dir(&programs) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "lnk") && p != shortcut_path() {
                // Only our own shortcuts: they point at our exe. Cheap check by name list.
                let n = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                // 0.x names (all languages) and the temporary name used while saving.
                if ["AI Kullanım Takip", "AI Kullanim Takip", "AiKullanimTakip.tmp", "AI Usage Tracker", "AI 用量追踪", "Трекер лимитов ИИ", "Monitor de uso de IA", "KI-Nutzungsmonitor"]
                    .contains(&n.as_str())
                {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
    // WScript.Shell mangles non-ASCII file names (ı → i), so save under an ASCII name and rename.
    let tmp = programs.join("AiKullanimTakip.tmp.lnk");
    let ok = powershell(&format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});$s.TargetPath={};$s.WorkingDirectory={};\
         $s.IconLocation={};$s.Description={};$s.Save()",
        ps_quote(&tmp.display().to_string()),
        ps_quote(&exe.display().to_string()),
        ps_quote(&install_dir().display().to_string()),
        ps_quote(&format!("{},0", exe.display())),
        ps_quote(t("app_name")),
    ));
    let ok = ok && {
        let _ = std::fs::remove_file(shortcut_path());
        std::fs::rename(&tmp, shortcut_path()).is_ok()
    };
    log(format!("start menu shortcut {}", if ok { "created" } else { "FAILED" }));

    // Settings → Apps entry.
    let size_kb = std::fs::metadata(&exe).map(|m| m.len() / 1024).unwrap_or(0).to_string();
    let entries: [(&str, &str, String); 10] = [
        ("DisplayName", "REG_SZ", t("app_name").to_string()),
        ("DisplayVersion", "REG_SZ", crate::update::VERSION.to_string()),
        ("Publisher", "REG_SZ", "Tufancan".into()),
        ("DisplayIcon", "REG_SZ", format!("{},0", exe.display())),
        ("InstallLocation", "REG_SZ", install_dir().display().to_string()),
        ("UninstallString", "REG_SZ", format!("\"{}\" --uninstall", exe.display())),
        ("URLInfoAbout", "REG_SZ", format!("https://github.com/{}", crate::update::REPO)),
        ("EstimatedSize", "REG_DWORD", size_kb),
        ("NoModify", "REG_DWORD", "1".into()),
        ("NoRepair", "REG_DWORD", "1".into()),
    ];
    let mut all = true;
    for (name, kind, value) in &entries {
        all &= reg(&["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", value, "/f"]);
    }
    log(format!("apps entry {}", if all { "registered" } else { "FAILED" }));
    if ok && all {
        let _ = std::fs::write(&marker, stamp);
    }
}

#[cfg(windows)]
fn ask(text: &str, title: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONQUESTION, MB_YESNO};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (tx, ti) = (w(text), w(title));
    unsafe { MessageBoxW(std::ptr::null_mut(), tx.as_ptr(), ti.as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

/// `--uninstall` (from Settings → Apps).
pub fn uninstall() {
    let title = t("app_name");
    if !ask(t("un_confirm"), title) {
        return;
    }
    let delete_data = ask(t("un_data"), title);
    log(format!("uninstall (delete data: {delete_data})"));

    // Stop other running copies.
    let me = std::process::id().to_string();
    for name in [EXE_NAME, LEGACY_EXE] {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", name, "/FI", &format!("PID ne {me}")])
            .creation_flags(NO_WINDOW)
            .output();
    }

    let _ = std::fs::remove_file(shortcut_path());
    reg(&["delete", RUN_KEY, "/v", "AiUsageWidget", "/f"]);
    reg(&["delete", UNINSTALL_KEY, "/f"]);

    let mut targets = vec![install_dir()];
    if delete_data {
        targets.push(crate::config::app_dir());
    }
    // This exe lives in the install folder: delete it after we exit.
    let rm: Vec<String> = targets.iter().map(|d| format!("rmdir /s /q \"{}\"", d.display())).collect();
    let _ = Command::new("cmd")
        .args(["/C", &format!("ping 127.0.0.1 -n 3 > nul & {}", rm.join(" & "))])
        .creation_flags(NO_WINDOW)
        .spawn();
}
