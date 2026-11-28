use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Codex => "ChatGPT",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    /// The CLI's default login location (~/.claude, ~/.codex, Credential Manager).
    Default,
    /// A separate config folder (CLAUDE_CONFIG_DIR / CODEX_HOME) – one per account.
    Dir { path: String },
    /// A pasted access token.
    Token { token: String },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub provider: Provider,
    pub source: Source,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// "user|workspace" seen on the first successful fetch. If the login file later belongs to
    /// someone else (e.g. the CLI switched accounts) the widget refuses to show the wrong data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    #[serde(default = "default_refresh")]
    pub refresh_secs: u64,
    #[serde(default = "yes")]
    pub always_on_top: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default)]
    /// false = one-line table (default), true = detailed cards.
    pub detailed: bool,
    #[serde(default)]
    pub pos: Option<[f32; 2]>,
    #[serde(default = "default_width")]
    pub width: f32,
    #[serde(default = "default_alert")]
    pub alert_pct: f64,
    /// false = the order set in settings, true = busiest account first.
    #[serde(default)]
    pub sort_by_usage: bool,
    /// "auto" (Windows language) or a code from `i18n::LANGS`. Configs from before 0.5 had no
    /// language setting and the app was Turkish-only, so they keep Turkish.
    #[serde(default = "legacy_lang")]
    pub lang: String,
    /// Usage ring in the notification area (system tray).
    #[serde(default = "yes")]
    pub tray: bool,
    /// Show a taskbar button (applies on next start).
    #[serde(default)]
    pub taskbar: bool,
    /// Island mode: a capsule at the top centre of the screen instead of the widget.
    #[serde(default)]
    pub island: bool,
    /// Monitor the island sits on (`\\.\DISPLAYn`); None = primary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub island_monitor: Option<String>,
    /// Horizontal position on that monitor (0..1 of its width); None = centred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub island_x: Option<f32>,
    /// Show synced lyrics on the island's media page.
    #[serde(default = "yes")]
    pub lyrics: bool,
}

fn auto() -> String {
    "auto".into()
}

fn legacy_lang() -> String {
    "tr".into()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            refresh_secs: default_refresh(),
            always_on_top: true,
            opacity: default_opacity(),
            detailed: false,
            pos: None,
            width: default_width(),
            alert_pct: default_alert(),
            sort_by_usage: false,
            lang: auto(),
            tray: true,
            taskbar: false,
            island: false,
            island_monitor: None,
            island_x: None,
            lyrics: true,
        }
    }
}

fn yes() -> bool {
    true
}
fn default_refresh() -> u64 {
    180
}
fn default_opacity() -> f32 {
    0.88
}
fn default_width() -> f32 {
    300.0
}
fn default_alert() -> f64 {
    80.0
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Config {
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub settings: Settings,
    /// Demo mode: never written to disk.
    #[serde(skip)]
    pub readonly: bool,
}

pub fn app_dir() -> PathBuf {
    // AIW_APPDIR: test override.
    if let Ok(d) = std::env::var("AIW_APPDIR") {
        return PathBuf::from(d);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AiUsageWidget")
}

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let (s, d) = (e.path(), dst.join(e.file_name()));
        if s.is_dir() {
            copy_dir(&s, &d)?;
        } else {
            std::fs::copy(&s, &d)?;
        }
    }
    Ok(())
}

/// Widget data written by a copy that was started from inside an MSIX-packaged app (e.g. a
/// developer tool's terminal) lands in that package's private
/// `%LOCALAPPDATA%\Packages\<pkg>\LocalCache\Roaming\AiUsageWidget` instead of the real
/// %APPDATA%. A normally started copy can't see it, so it looks like all sign-ins vanished.
/// On first start outside such a package, bring those accounts (and settings, if we have
/// none) over. Runs once; never duplicates accounts.
fn import_package_cache() {
    let dest = app_dir();
    let marker = dest.join(".package-import-done");
    if marker.exists() {
        return;
    }
    let root = std::env::var("AIW_PACKAGES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| dirs::data_local_dir().unwrap_or_default().join("Packages"));
    let Ok(pkgs) = std::fs::read_dir(&root) else { return };
    // Newest cached config wins.
    let mut caches: Vec<(std::time::SystemTime, PathBuf)> = pkgs
        .flatten()
        .map(|p| p.path().join(r"LocalCache\Roaming\AiUsageWidget"))
        .filter_map(|d| {
            let m = std::fs::metadata(d.join("config.json")).and_then(|m| m.modified()).ok()?;
            Some((m, d))
        })
        .collect();
    caches.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, cache)) = caches.into_iter().next() else { return };

    let cached_raw = std::fs::read(cache.join("config.json")).unwrap_or_default();
    let own_raw = std::fs::read(config_path()).unwrap_or_default();
    let _ = std::fs::create_dir_all(&dest);
    // Running inside that very package we see the same files through virtualization.
    if cached_raw == own_raw {
        let _ = std::fs::write(&marker, "same");
        return;
    }
    let Ok(cached) = serde_json::from_slice::<Config>(strip_bom(&cached_raw)) else { return };
    let mut own: Config = serde_json::from_slice(strip_bom(&own_raw)).unwrap_or_default();
    let fresh = own.accounts.is_empty();

    let mut added = 0;
    for mut a in cached.accounts {
        let dup = own
            .accounts
            .iter()
            .any(|b| b.id == a.id || (a.identity.is_some() && b.identity == a.identity && b.provider == a.provider));
        if dup {
            continue;
        }
        if let Source::Dir { path } = &a.source {
            let name = PathBuf::from(path).file_name().map(|n| n.to_os_string()).unwrap_or_default();
            let (src, dst) = (cache.join("accounts").join(&name), dest.join("accounts").join(&name));
            if src.exists() && copy_dir(&src, &dst).is_err() {
                continue;
            }
            a.source = Source::Dir { path: dst.display().to_string() };
        }
        own.accounts.push(a);
        added += 1;
    }
    if fresh {
        own.settings = cached.settings;
    }
    own.readonly = false;
    own.save();
    let _ = std::fs::write(&marker, format!("imported {added} from {}", cache.display()));
    crate::log::log(format!("imported {added} account(s) from {}", cache.display()));
}

fn strip_bom(b: &[u8]) -> &[u8] {
    b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)
}

fn config_path() -> PathBuf {
    app_dir().join("config.json")
}

pub fn new_id() -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("a{:x}", n)
}

impl Config {
    pub fn load() -> Config {
        import_package_cache();
        if let Ok(s) = std::fs::read_to_string(config_path()) {
            // Editors (and PowerShell) like to add a UTF-8 BOM.
            if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(s.trim_start_matches('\u{feff}')) {
                // Drop accounts of providers this version no longer supports (e.g. old "google").
                if let Some(arr) = v.get_mut("accounts").and_then(|a| a.as_array_mut()) {
                    arr.retain(|a| matches!(a["provider"].as_str(), Some("claude" | "codex")));
                }
                if let Ok(mut c) = serde_json::from_value::<Config>(v) {
                    // Accounts used to be able to follow the CLI's sign-in ("default" source), which
                    // silently switched users. Now every account has its own login: turn old ones
                    // into an empty folder so they ask to sign in.
                    let mut changed = false;
                    for a in c.accounts.iter_mut().filter(|a| matches!(a.source, Source::Default)) {
                        let slug = if a.provider == Provider::Claude { "claude" } else { "chatgpt" };
                        let dir = app_dir().join("accounts").join(format!("{slug}-{}", new_id()));
                        a.source = Source::Dir { path: dir.display().to_string() };
                        a.identity = None;
                        changed = true;
                    }
                    if changed {
                        c.save();
                    }
                    return c;
                }
            }
            // Never silently overwrite a config we couldn't read: keep a copy.
            let _ = std::fs::copy(config_path(), config_path().with_extension("bad.json"));
        }
        // First run: no accounts yet — the widget offers "Add ChatGPT / Add Claude".
        let c = Config {
            accounts: Vec::new(),
            settings: Settings::default(),
            readonly: false,
        };
        c.save();
        c
    }

    pub fn save(&self) {
        if self.readonly {
            return;
        }
        let _ = std::fs::create_dir_all(app_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = config_path().with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, config_path());
            }
        }
    }
}
