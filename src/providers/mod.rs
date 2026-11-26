pub mod claude;
pub mod codex;
pub mod google;

use crate::config::{Account, Provider};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Window {
    pub label: String,
    /// 0..=100
    pub used: f64,
    pub resets_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Default)]
pub struct Usage {
    pub windows: Vec<Window>,
    pub plan: Option<String>,
    pub email: Option<String>,
}

pub fn fetch(acc: &Account) -> Result<Usage, String> {
    match acc.provider {
        Provider::Claude => claude::fetch(&acc.source),
        Provider::Codex => codex::fetch(&acc.source),
        Provider::Google => google::fetch(&acc.source),
    }
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .redirects(0)
        .user_agent("aiusage-widget/0.1")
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
            .map_err(|e| HttpErr::Other(format!("Geçersiz yanıt: {e}"))),
        Err(ureq::Error::Status(code, r)) => {
            let txt = r.into_string().unwrap_or_default();
            Err(HttpErr::Status(code, txt.chars().take(200).collect()))
        }
        Err(ureq::Error::Transport(t)) => Err(HttpErr::Other(format!("Bağlantı hatası: {}", t.kind()))),
    }
}

pub(crate) fn describe(e: HttpErr) -> String {
    match e {
        HttpErr::Status(401, _) | HttpErr::Status(403, _) => {
            "Oturum geçersiz / süresi dolmuş — yeniden giriş yap".into()
        }
        HttpErr::Status(429, _) => "Hız sınırı (429), sonra tekrar denenecek".into(),
        HttpErr::Status(c, m) => format!("HTTP {c}: {m}"),
        HttpErr::Other(m) => m,
    }
}

pub(crate) fn read_json(path: &Path) -> Result<Value, String> {
    let s = std::fs::read_to_string(path)
        .map_err(|_| format!("Giriş dosyası bulunamadı: {}", path.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("Dosya okunamadı: {e}"))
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

pub(crate) fn window_label(secs: i64) -> String {
    match secs {
        s if s >= 6 * 86400 => "Haftalık".into(),
        s if s >= 86400 => format!("{} gün", s / 86400),
        s if s >= 3600 => format!("{} saat", s / 3600),
        s if s > 0 => format!("{} dk", s / 60),
        _ => "Limit".into(),
    }
}
