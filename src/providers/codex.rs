//! ChatGPT subscription usage via the Codex CLI login (~/.codex/auth.json).
//! GET https://chatgpt.com/backend-api/wham/usage

use super::*;
use crate::config::Source;
use serde_json::json;
use std::path::PathBuf;

const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const DEFAULT_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";

fn auth_path(src: &Source) -> Option<PathBuf> {
    match src {
        Source::Default => {
            let dir = std::env::var("CODEX_HOME")
                .ok()
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home().join(".codex"));
            Some(dir.join("auth.json"))
        }
        Source::Dir { path } => Some(PathBuf::from(path).join("auth.json")),
        Source::Token { .. } => None,
    }
}

pub fn fetch(src: &Source) -> Result<Usage, String> {
    let Some(path) = auth_path(src) else {
        let Source::Token { token } = src else { unreachable!() };
        return get_usage(token.trim(), None, Usage::default()).map_err(describe);
    };

    let mut file = read_json(&path)?;
    let t = &file["tokens"];
    let token = t["access_token"]
        .as_str()
        .ok_or_else(|| auth_err(crate::i18n::t("err_no_login")))?
        .to_string();
    let account_id = t["account_id"].as_str().map(String::from);
    let base = identity(&file);

    match get_usage(&token, account_id.as_deref(), base.clone()) {
        Err(HttpErr::Status(401, _)) => {
            let nt = refresh(&path, &mut file)?;
            get_usage(&nt, account_id.as_deref(), identity(&file)).map_err(describe)
        }
        r => r.map_err(describe),
    }
}

/// "user|workspace" of an auth.json (ours or the Codex CLI's).
pub fn file_identity(file: &Value) -> Option<String> {
    let c = jwt_claims(file["tokens"]["id_token"].as_str()?)?;
    let auth = &c["https://api.openai.com/auth"];
    let user = auth["chatgpt_user_id"].as_str().or(auth["user_id"].as_str())?;
    let ws = file["tokens"]["account_id"].as_str().or(auth["chatgpt_account_id"].as_str()).unwrap_or_default();
    Some(format!("{user}|{ws}"))
}

/// Identity of the account currently signed in to the Codex CLI.
pub fn cli_identity() -> Option<String> {
    let dir = std::env::var("CODEX_HOME")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".codex"));
    let s = std::fs::read_to_string(dir.join("auth.json")).ok()?;
    file_identity(&serde_json::from_str(&s).ok()?)
}

/// Email + plan from the id_token claims.
fn identity(file: &Value) -> Usage {
    let mut u = Usage::default();
    if let Some(c) = file["tokens"]["id_token"].as_str().and_then(jwt_claims) {
        u.email = c["email"].as_str().map(String::from);
        let auth = &c["https://api.openai.com/auth"];
        let user = auth["chatgpt_user_id"].as_str().or(auth["user_id"].as_str()).unwrap_or_default();
        let ws = file["tokens"]["account_id"].as_str().or(auth["chatgpt_account_id"].as_str()).unwrap_or_default();
        if !user.is_empty() {
            u.identity = Some(format!("{user}|{ws}"));
        }
        u.plan = c["https://api.openai.com/auth"]["chatgpt_plan_type"]
            .as_str()
            .map(|s| s.to_uppercase());
    }
    u
}

fn get_usage(token: &str, account_id: Option<&str>, mut base: Usage) -> Result<Usage, HttpErr> {
    let mut req = agent()
        .get(USAGE_URL)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/json");
    if let Some(id) = account_id {
        req = req.set("ChatGPT-Account-Id", id);
    }
    let v = call(req, None)?;

    if base.plan.is_none() {
        base.plan = v["plan_type"].as_str().map(|s| s.to_uppercase());
    }
    let rl = &v["rate_limit"];
    for (key, fallback) in [("primary_window", Kind::Session(5 * 3600)), ("secondary_window", Kind::Weekly)] {
        let w = &rl[key];
        let Some(used) = w["used_percent"].as_f64() else { continue };
        let secs = w["limit_window_seconds"].as_i64().unwrap_or(0);
        base.windows.push(Window {
            kind: if secs > 0 { kind_for(secs) } else { fallback },
            used: used.clamp(0.0, 100.0),
            resets_at: parse_time(&w["reset_at"]).or_else(|| {
                w["reset_after_seconds"]
                    .as_i64()
                    .map(|s| chrono::Utc::now() + chrono::Duration::seconds(s))
            }),
        });
    }
    if base.windows.is_empty() {
        return Err(HttpErr::Other(crate::i18n::t("err_no_data").into()));
    }
    Ok(base)
}

/// Refreshes the ChatGPT OAuth token and writes it back to auth.json (like the Codex CLI does).
fn refresh(path: &std::path::Path, file: &mut Value) -> Result<String, String> {
    let t = &file["tokens"];
    let rt = t["refresh_token"]
        .as_str()
        .ok_or_else(|| auth_err(crate::i18n::t("err_refresh")))?
        .to_string();
    let client_id = t["oauth_provenance"]["client_id"]
        .as_str()
        .unwrap_or(DEFAULT_CLIENT_ID)
        .to_string();
    let body = json!({
        "client_id": client_id,
        "grant_type": "refresh_token",
        "refresh_token": rt,
        "scope": "openid profile email",
    });
    let r = call(agent().post(TOKEN_URL), Some(&body)).map_err(|e| match e {
        // Rejected refresh token → the user has to sign in again.
        HttpErr::Status(400..=403, _) => auth_err(crate::i18n::t("err_refresh")),
        e => describe(e),
    })?;
    let at = r["access_token"]
        .as_str()
        .ok_or_else(|| auth_err(crate::i18n::t("err_refresh")))?
        .to_string();
    let tk = &mut file["tokens"];
    tk["access_token"] = json!(at);
    for k in ["refresh_token", "id_token"] {
        if let Some(s) = r[k].as_str() {
            tk[k] = json!(s);
        }
    }
    file["last_refresh"] = json!(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true));
    write_json(path, file)?;
    Ok(at)
}
