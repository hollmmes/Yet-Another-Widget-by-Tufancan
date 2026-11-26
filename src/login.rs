//! In-app browser login (OAuth + PKCE with a localhost callback), the same flow the
//! Claude Code and Codex CLIs use. Tokens are written in the CLI's own file format into
//! a per-account folder, so the folder also works with `CLAUDE_CONFIG_DIR` / `CODEX_HOME`.

use crate::config::{app_dir, Provider};
use crate::i18n::{t, tf};

/// Error value returned when the user cancels a login.
pub const CANCELLED: &str = "\u{2}cancelled";
use crate::providers::{agent, call, describe, jwt_claims, write_json, HttpErr};
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Outcome {
    pub provider: Provider,
    /// Account to update; None = create a new one.
    pub target: Option<String>,
    pub result: Result<Done, String>,
}

/// A finished login: where it was saved, who it is, and the account's identity
/// ("user|workspace" for ChatGPT, "account|organization" for Claude).
pub struct Done {
    pub dir: String,
    pub email: String,
    pub identity: Option<String>,
}

// ChatGPT / Codex
const OAI_AUTH: &str = "https://auth.openai.com/oauth/authorize";
const OAI_TOKEN: &str = "https://auth.openai.com/oauth/token";
const OAI_CLIENT: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const OAI_REDIRECT: &str = "http://localhost:1455/auth/callback";

// Claude (claude.ai subscription login, as used by Claude Code)
const CL_AUTH: &str = "https://claude.com/cai/oauth/authorize";
const CL_TOKEN: &str = "https://platform.claude.com/v1/oauth/token";
const CL_CLIENT: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const CL_SCOPES: &str =
    "org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload";

pub fn new_account_dir(p: Provider) -> PathBuf {
    let slug = match p {
        Provider::Claude => "claude",
        Provider::Codex => "chatgpt",    };
    app_dir().join("accounts").join(format!("{slug}-{}", crate::config::new_id()))
}

/// Things the login thread waits on: cancel flag + a URL the user may paste from the
/// browser's address bar if the localhost redirect didn't reach us.
pub struct Wait {
    pub cancel: Arc<AtomicBool>,
    pub pasted: std::sync::mpsc::Receiver<String>,
}

pub fn run(provider: Provider, dir: PathBuf, w: Wait) -> Result<Done, String> {
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", t("lg_folder")))?;
    let (email, identity) = match provider {
        Provider::Codex => codex(&dir, &w)?,
        Provider::Claude => claude(&dir, &w)?,
    };
    Ok(Done { dir: dir.display().to_string(), email, identity })
}

/// Listens on 127.0.0.1 and, when possible, on [::1] with the same port ("localhost" may
/// resolve to either).
fn listeners(port: u16) -> Result<Vec<TcpListener>, String> {
    let v4 = TcpListener::bind(("127.0.0.1", port)).map_err(|_| {
        if port == 1455 {
            t("lg_port_busy").to_string()
        } else {
            t("lg_port").to_string()
        }
    })?;
    let port = v4.local_addr().map_err(|e| e.to_string())?.port();
    let mut v = vec![v4];
    if let Ok(v6) = TcpListener::bind(("::1", port)) {
        v.push(v6);
    }
    Ok(v)
}

fn codex(dir: &Path, w: &Wait) -> Result<(String, Option<String>), String> {
    let listener = listeners(1455)?;
    let (verifier, challenge) = pkce();
    let state = rand_b64(32);
    let url = format!(
        "{OAI_AUTH}?response_type=code&client_id={OAI_CLIENT}&redirect_uri={}&scope={}&code_challenge={challenge}\
         &code_challenge_method=S256&id_token_add_organizations=true&codex_cli_simplified_flow=true&state={state}&originator=codex_cli_rs",
        enc(OAI_REDIRECT),
        enc("openid profile email offline_access"),
    );
    open_browser(&url);
    let q = wait_callback(&listener, "/auth/callback", w)?;
    let code = check_callback(&q, &state)?;

    let res = agent()
        .post(OAI_TOKEN)
        .send_form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", OAI_REDIRECT),
            ("client_id", OAI_CLIENT),
            ("code_verifier", &verifier),
        ]);
    let t: Value = match res {
        Ok(r) => r.into_json().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(c, r)) => {
            return Err(format!("{} (HTTP {c}): {}", t("lg_token"), r.into_string().unwrap_or_default()))
        }
        Err(e) => return Err(tf("err_conn", e)),
    };
    let id_token = t["id_token"].as_str().unwrap_or_default();
    let claims = jwt_claims(id_token).unwrap_or(Value::Null);
    let account_id = claims["https://api.openai.com/auth"]["chatgpt_account_id"].clone();
    let email = claims["email"].as_str().unwrap_or("ChatGPT").to_string();

    let auth = json!({
        "OPENAI_API_KEY": null,
        "tokens": {
            "id_token": id_token,
            "access_token": t["access_token"],
            "refresh_token": t["refresh_token"],
            "account_id": account_id,
        },
        "last_refresh": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true),
    });
    write_json(&dir.join("auth.json"), &auth)?;
    let cfg = dir.join("config.toml");
    if !cfg.exists() {
        let _ = std::fs::write(cfg, "cli_auth_credentials_store = \"file\"\n");
    }
    Ok((email, crate::providers::codex::file_identity(&auth)))
}

fn claude(dir: &Path, w: &Wait) -> Result<(String, Option<String>), String> {
    let listener = listeners(0)?;
    let port = listener[0].local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://localhost:{port}/callback");
    let (verifier, challenge) = pkce();
    let state = rand_b64(32);
    let url = format!(
        "{CL_AUTH}?code=true&client_id={CL_CLIENT}&response_type=code&redirect_uri={}&scope={}\
         &code_challenge={challenge}&code_challenge_method=S256&state={state}",
        enc(&redirect),
        enc(CL_SCOPES),
    );
    open_browser(&url);
    let q = wait_callback(&listener, "/callback", w)?;
    let code = check_callback(&q, &state)?;
    let code = code.split('#').next().unwrap_or_default().to_string();

    let body = json!({
        "grant_type": "authorization_code",
        "code": code,
        "redirect_uri": redirect,
        "client_id": CL_CLIENT,
        "code_verifier": verifier,
        "state": state,
    });
    let t = call(agent().post(CL_TOKEN), Some(&body)).map_err(|e| match e {
        HttpErr::Status(c, m) => format!("{} (HTTP {c}): {m}", t("lg_token")),
        e => describe(e),
    })?;
    let access = t["access_token"].as_str().ok_or("Token yanıtı hatalı")?.to_string();
    let mut email = t["account"]["email_address"].as_str().unwrap_or("").to_string();
    let mut acc_uuid = t["account"]["uuid"].as_str().unwrap_or("").to_string();
    let mut org_uuid = t["organization"]["uuid"].as_str().unwrap_or("").to_string();

    // Plan + email from the profile endpoint (best effort).
    let mut sub = Value::Null;
    if let Ok(p) = call(
        agent()
            .get("https://api.anthropic.com/api/oauth/profile")
            .set("Authorization", &format!("Bearer {access}"))
            .set("anthropic-beta", "oauth-2025-04-20"),
        None,
    ) {
        if email.is_empty() {
            email = p["account"]["email"].as_str().unwrap_or("").to_string();
        }
        if acc_uuid.is_empty() {
            acc_uuid = p["account"]["uuid"].as_str().unwrap_or("").to_string();
        }
        if org_uuid.is_empty() {
            org_uuid = p["organization"]["uuid"].as_str().unwrap_or("").to_string();
        }
        sub = if p["account"]["has_claude_max"].as_bool() == Some(true) {
            json!("max")
        } else if p["account"]["has_claude_pro"].as_bool() == Some(true) {
            json!("pro")
        } else {
            p["organization"]["organization_type"].clone()
        };
    }

    let expires_at = chrono::Utc::now().timestamp_millis() + t["expires_in"].as_i64().unwrap_or(28800) * 1000;
    let path = dir.join(".credentials.json");
    let mut file = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}));
    file["claudeAiOauth"] = json!({
        "accessToken": access,
        "refreshToken": t["refresh_token"],
        "expiresAt": expires_at,
        "scopes": t["scope"].as_str().unwrap_or(CL_SCOPES).split(' ').collect::<Vec<_>>(),
        "subscriptionType": sub,
    });
    let identity = (!acc_uuid.is_empty()).then(|| format!("{acc_uuid}|{org_uuid}"));
    if identity.is_some() {
        file["aiwAccount"] = json!({ "accountUuid": acc_uuid, "organizationUuid": org_uuid });
    }
    write_json(&path, &file)?;
    Ok((if email.is_empty() { "Claude".into() } else { email }, identity))
}

fn check_callback(q: &HashMap<String, String>, state: &str) -> Result<String, String> {
    if let Some(e) = q.get("error") {
        return Err(format!(
            "{}: {}",
            t("lg_denied"),
            q.get("error_description").unwrap_or(e)
        ));
    }
    if q.get("state").map(String::as_str) != Some(state) {
        return Err(t("lg_state").into());
    }
    q.get("code").cloned().ok_or_else(|| "Yetki kodu gelmedi".into())
}

fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (dec(k), dec(v)))
        .collect()
}

fn wait_callback(
    listeners: &[TcpListener],
    path: &str,
    w: &Wait,
) -> Result<HashMap<String, String>, String> {
    for l in listeners {
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
    }
    let deadline = Instant::now() + Duration::from_secs(600);
    loop {
        if w.cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        if Instant::now() > deadline {
            return Err(t("lg_timeout").into());
        }
        // URL pasted from the browser's address bar.
        if let Ok(url) = w.pasted.try_recv() {
            let query = url.trim().split_once('?').map(|(_, q)| q).unwrap_or("");
            let q = parse_query(query.split('#').next().unwrap_or(""));
            if q.contains_key("code") || q.contains_key("error") {
                return Ok(q);
            }
        }
        let mut accepted = None;
        for l in listeners {
            match l.accept() {
                Ok(c) => {
                    accepted = Some(Ok(c));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => {
                    accepted = Some(Err(e));
                    break;
                }
            }
        }
        let res = match accepted {
            Some(r) => r,
            None => Err(std::io::Error::from(std::io::ErrorKind::WouldBlock)),
        };
        match res {
            Ok((mut s, _)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let target = req.lines().next().and_then(|l| l.split(' ').nth(1)).unwrap_or("");
                let (p, query) = target.split_once('?').unwrap_or((target, ""));
                if p != path {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                }
                let q = parse_query(query);
                let ok = q.contains_key("code");
                let html = format!(
                    "<!doctype html><meta charset=utf-8><title>AI Limitleri</title>\
                     <body style=\"font-family:Segoe UI,sans-serif;background:#16171c;color:#e6e8ee;display:grid;place-items:center;height:90vh\">\
                     <div style=\"text-align:center\"><h2>{}</h2><p style=\"color:#8c91a0\">{}</p></div>",
                    if ok { t("lg_done") } else { t("lg_failed") },
                    t("lg_close_tab")
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                    html.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
                return Ok(q);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(150)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn open_browser(url: &str) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .creation_flags(0x0800_0000)
        .spawn();
}

fn rand_b64(n: usize) -> String {
    use ring::rand::SecureRandom;
    let mut b = vec![0u8; n];
    let _ = ring::rand::SystemRandom::new().fill(&mut b);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn pkce() -> (String, String) {
    let verifier = rand_b64(64);
    let hash = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
    (verifier, base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hash.as_ref()))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
