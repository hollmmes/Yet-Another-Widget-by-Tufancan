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
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AiUsageWidget")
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
