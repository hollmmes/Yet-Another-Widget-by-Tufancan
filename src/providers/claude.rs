//! Claude subscription usage (Pro / Max) via the OAuth token Claude Code stores.
//! GET https://api.anthropic.com/api/oauth/usage  (anthropic-beta: oauth-2025-04-20)

use super::*;
use crate::config::Source;
use serde_json::json;
use std::path::PathBuf;

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const TOKEN_URLS: [&str; 2] = [
    "https://platform.claude.com/v1/oauth/token",
    "https://console.anthropic.com/v1/oauth/token",
];
const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";

fn cred_path(src: &Source) -> Option<PathBuf> {
    match src {
        Source::Default => {
            let dir = std::env::var("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home().join(".claude"));
            Some(dir.join(".credentials.json"))
        }
        Source::Dir { path } => Some(PathBuf::from(path).join(".credentials.json")),
        Source::Token { .. } => None,
    }
}

pub fn fetch(src: &Source) -> Result<Usage, String> {
    let Some(path) = cred_path(src) else {
        let Source::Token { token } = src else { unreachable!() };
        return get_usage(token.trim(), None).map_err(describe);
    };

    let mut file = read_json(&path)?;
    let oauth = file
        .get("claudeAiOauth")
        .cloned()
        .ok_or_else(|| auth_err(crate::i18n::t("err_no_login")))?;
    let mut token = oauth["accessToken"].as_str().unwrap_or_default().to_string();
    let plan = oauth["subscriptionType"].as_str().map(capitalize);
    let expires = oauth["expiresAt"].as_i64().unwrap_or(0);
    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut refreshed = false;

    if expires != 0 && expires < now_ms + 60_000 {
        token = refresh(&path, &mut file)?;
        refreshed = true;
    }

    let res = match get_usage(&token, plan.clone()) {
        Err(HttpErr::Status(401, _)) if !refreshed => {
            token = refresh(&path, &mut file)?;
            get_usage(&token, plan).map_err(describe)
        }
        r => r.map_err(describe),
    };
    let mut u = res?;
    u.identity = identity(&path, &mut file, &token);
    Ok(u)
}

fn id_of(v: &Value) -> Option<String> {
    let acc = v["accountUuid"].as_str().filter(|s| !s.is_empty())?;
    Some(format!("{acc}|{}", v["organizationUuid"].as_str().unwrap_or_default()))
}

/// "account|organization" for this login; looked up once via the profile endpoint and
/// remembered in the credentials file.
fn identity(path: &std::path::Path, file: &mut Value, token: &str) -> Option<String> {
    if let Some(id) = id_of(&file["aiwAccount"]) {
        return Some(id);
    }
    let p = call(
        agent()
            .get("https://api.anthropic.com/api/oauth/profile")
            .set("Authorization", &format!("Bearer {token}"))
            .set("anthropic-beta", "oauth-2025-04-20"),
        None,
    )
    .ok()?;
    let v = json!({
        "accountUuid": p["account"]["uuid"].as_str()?,
        "organizationUuid": p["organization"]["uuid"].as_str().unwrap_or_default(),
    });
    let id = id_of(&v);
    file["aiwAccount"] = v;
    let _ = write_json(path, file);
    id
}

/// Identity of the account currently signed in to Claude Code (from its `.claude.json`).
pub fn cli_identity() -> Option<String> {
    let candidates = match std::env::var("CLAUDE_CONFIG_DIR") {
        Ok(d) => vec![PathBuf::from(d).join(".claude.json")],
        Err(_) => vec![home().join(".claude.json"), home().join(".claude").join(".claude.json")],
    };
    for f in candidates {
        let Ok(s) = std::fs::read_to_string(&f) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&s) else { continue };
        if let Some(id) = id_of(&v["oauthAccount"]) {
            return Some(id);
        }
    }
    None
}

fn get_usage(token: &str, plan: Option<String>) -> Result<Usage, HttpErr> {
    let v = call(
        agent()
            .get(USAGE_URL)
            .set("Authorization", &format!("Bearer {token}"))
            .set("anthropic-beta", "oauth-2025-04-20")
            .set("Accept", "application/json"),
        None,
    )?;

    let mut windows = Vec::new();
    for (key, kind) in [
        ("five_hour", Kind::Session(5 * 3600)),
        ("seven_day", Kind::Weekly),
        ("seven_day_opus", Kind::WeeklyModel("Opus".into())),
        ("seven_day_sonnet", Kind::WeeklyModel("Sonnet".into())),
    ] {
        let w = &v[key];
        if let Some(u) = w["utilization"].as_f64() {
            windows.push(Window { kind, used: u.clamp(0.0, 100.0), resets_at: parse_time(&w["resets_at"]) });
        }
    }
    if windows.is_empty() {
        return Err(HttpErr::Other(crate::i18n::t("err_no_data").into()));
    }
    Ok(Usage { windows, plan, email: None, identity: None })
}

/// Refreshes the OAuth token and writes it back into the same credentials file
/// (the way Claude Code itself does), so the CLI keeps working with the new token.
fn refresh(path: &std::path::Path, file: &mut Value) -> Result<String, String> {
    let rt = file["claudeAiOauth"]["refreshToken"]
        .as_str()
        .ok_or_else(|| auth_err(crate::i18n::t("err_refresh")))?
        .to_string();
    let body = json!({ "grant_type": "refresh_token", "refresh_token": rt, "client_id": CLIENT_ID });

    let mut last = String::new();
    for url in TOKEN_URLS {
        match call(agent().post(url), Some(&body)) {
            Ok(r) => {
                let at = r["access_token"]
                    .as_str()
                    .ok_or_else(|| auth_err(crate::i18n::t("err_refresh")))?
                    .to_string();
                let o = &mut file["claudeAiOauth"];
                o["accessToken"] = json!(at);
                if let Some(nrt) = r["refresh_token"].as_str() {
                    o["refreshToken"] = json!(nrt);
                }
                if let Some(exp) = r["expires_in"].as_i64() {
                    o["expiresAt"] = json!(chrono::Utc::now().timestamp_millis() + exp * 1000);
                }
                write_json(path, file)?;
                return Ok(at);
            }
            Err(HttpErr::Status(404, _)) => continue,
            // Rejected refresh token → the user has to sign in again.
            Err(HttpErr::Status(400..=403, _)) => return Err(auth_err(crate::i18n::t("err_refresh"))),
            Err(e) => {
                last = describe(e);
                break;
            }
        }
    }
    Err(last)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
