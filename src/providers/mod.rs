pub mod claude;
pub mod codex;

use crate::config::{Account, Provider};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Rolling window of N seconds (5 h for both services).
    Session(i64),
    Weekly,
    /// Per-model weekly limit (Claude: Opus / Sonnet).
    WeeklyModel(String),
}

#[derive(Clone, Debug)]
pub struct Window {
    pub kind: Kind,
    /// 0..=100
    pub used: f64,
    pub resets_at: Option<DateTime<Utc>>,
}

impl Window {
    pub fn is_weekly(&self) -> bool {
        !matches!(self.kind, Kind::Session(_))
    }
    /// Localized label, e.g. "5 saat", "Weekly", "Haftalık · Opus".
    pub fn label(&self) -> String {
        use crate::i18n::{t, tf};
        match &self.kind {
            Kind::Session(s) if *s >= 86400 => tf("days_n", s / 86400),
            Kind::Session(s) if *s >= 3600 => tf("session_h", s / 3600),
            Kind::Session(s) if *s > 0 => tf("minutes_n", s / 60),
            Kind::Session(_) => t("limit").into(),
            Kind::Weekly => t("weekly").into(),
            Kind::WeeklyModel(m) => format!("{} · {m}", t("weekly")),
        }
    }
}

/// Errors that mean "sign in again" start with this marker (stripped for display).
pub const AUTH_MARK: char = '\u{1}';

pub fn auth_err(msg: &str) -> String {
    format!("{AUTH_MARK}{msg}")
}

pub fn is_auth_err(e: &str) -> bool {
    e.starts_with(AUTH_MARK)
}

/// Rate-limit errors look like `\u{2}<retry-after secs>\u{2}<message>`.
pub const RATE_MARK: char = '\u{2}';

pub fn rate_err(after: Option<u64>) -> String {
    format!("{RATE_MARK}{}{RATE_MARK}{}", after.unwrap_or(0), crate::i18n::t("err_429"))
}

/// `Some(retry-after secs, 0 = unknown)` when the error is a rate limit.
pub fn rate_after(e: &str) -> Option<u64> {
    let rest = e.strip_prefix(RATE_MARK)?;
    rest.split(RATE_MARK).next()?.parse().ok()
}

pub fn err_text(e: &str) -> &str {
    if let Some(rest) = e.strip_prefix(RATE_MARK) {
        return rest.split_once(RATE_MARK).map(|(_, m)| m).unwrap_or(rest);
    }
    e.trim_start_matches(AUTH_MARK)
}

#[derive(Clone, Debug, Default)]
pub struct Usage {
    pub windows: Vec<Window>,
    pub plan: Option<String>,
    pub email: Option<String>,
    /// Who this data belongs to ("user|workspace"), when the login file tells us.
    pub identity: Option<String>,
}

pub fn fetch(acc: &Account) -> Result<Usage, String> {
    match acc.provider {
        Provider::Claude => claude::fetch(&acc.source),
        Provider::Codex => codex::fetch(&acc.source),    }
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .redirects(0)
        .user_agent(concat!("yet-another-widget/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Result of an HTTP call: Ok(json) or (status, message).
pub(crate) enum HttpErr {
    Status(u16, String),
    Other(String),
}

pub(crate) fn call(req: ureq::Request, body: Option<&Value>) -> Result<Value, HttpErr> {
    let res = match body {
        Some(b) => req.send_json(b.clone()),
        None => req.call(),
    };
    match res {
        Ok(r) => r
            .into_json::<Value>()
            .map_err(|e| HttpErr::Other(format!("{}: {e}", crate::i18n::t("err_bad_resp")))),
        Err(ureq::Error::Status(429, r)) => {
            // Keep only the Retry-After value (seconds) for 429s.
            let after = r.header("retry-after").and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
            Err(HttpErr::Status(429, after.to_string()))
        }
        Err(ureq::Error::Status(code, r)) => {
            let txt = r.into_string().unwrap_or_default();
            Err(HttpErr::Status(code, txt.chars().take(200).collect()))
        }
        Err(ureq::Error::Transport(t)) => Err(HttpErr::Other(crate::i18n::tf("err_conn", t.kind()))),
    }
}

pub(crate) fn describe(e: HttpErr) -> String {
    use crate::i18n::t;
    match e {
        HttpErr::Status(401, _) | HttpErr::Status(403, _) => auth_err(t("err_auth")),
        HttpErr::Status(429, after) => rate_err(after.parse().ok().filter(|s| *s > 0)),
        HttpErr::Status(c, m) => format!("HTTP {c}: {m}"),
        HttpErr::Other(m) => m,
    }
}

/// Missing/unreadable login file → "sign in" error.
pub(crate) fn read_json(path: &Path) -> Result<Value, String> {
    let s = std::fs::read_to_string(path).map_err(|_| auth_err(crate::i18n::t("err_no_login")))?;
    serde_json::from_str(&s).map_err(|_| auth_err(crate::i18n::t("err_no_login")))
}

/// Writes JSON atomically (tmp + rename) so the CLI never sees a half-written file.
pub(crate) fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    let tmp = path.with_extension("json.aiw-tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default())
        .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub(crate) fn home() -> std::path::PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// Decodes the payload of a JWT without verifying it (only used for display: email / plan).
pub(crate) fn jwt_claims(token: &str) -> Option<Value> {
    use base64::Engine;
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub(crate) fn parse_time(v: &Value) -> Option<DateTime<Utc>> {
    match v {
        Value::String(s) => DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|d| d.with_timezone(&Utc))
            .or_else(|| s.parse::<i64>().ok().and_then(epoch_any)),
        Value::Number(n) => n.as_i64().and_then(epoch_any),
        _ => None,
    }
}

/// Accepts epoch seconds or milliseconds.
fn epoch_any(n: i64) -> Option<DateTime<Utc>> {
    if n > 100_000_000_000 {
        DateTime::from_timestamp_millis(n)
    } else {
        DateTime::from_timestamp(n, 0)
    }
}

/// Window kind from its length (≥ 6 days counts as weekly).
pub(crate) fn kind_for(secs: i64) -> Kind {
    if secs >= 6 * 86400 { Kind::Weekly } else { Kind::Session(secs) }
}
