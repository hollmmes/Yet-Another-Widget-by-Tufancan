//! Google AI (Antigravity) quota. The Antigravity CLI keeps its short-lived (~1h) access
//! token in Windows Credential Manager under "gemini:antigravity".

use super::*;
use crate::config::Source;
use serde_json::json;

const LOAD_URL: &str = "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
const QUOTA_URL: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary";
const CRED_TARGET: &str = "gemini:antigravity";

pub fn fetch(src: &Source) -> Result<Usage, String> {
    let token = match src {
        Source::Token { token } => token.trim().to_string(),
        _ => read_cred_token()?,
    };

    let req = |url: &str| {
        agent()
            .post(url)
            .set("Authorization", &format!("Bearer {token}"))
            .set("User-Agent", "antigravity/1.0")
            .set("X-Goog-Api-Client", "gl-go antigravity")
    };

    let load = call(req(LOAD_URL), Some(&json!({}))).map_err(describe)?;
    let project = match &load["cloudaicompanionProject"] {
        Value::String(s) => s.clone(),
        o => o["id"].as_str().unwrap_or_default().to_string(),
    };
    let plan = load["paidTier"]["name"]
        .as_str()
        .or(load["currentTier"]["name"].as_str())
        .map(String::from);

    let q = call(req(QUOTA_URL), Some(&json!({ "project": project }))).map_err(describe)?;
    let mut windows = Vec::new();
    for g in q["groups"].as_array().into_iter().flatten() {
        for b in g["buckets"].as_array().into_iter().flatten() {
            let Some(rem) = b["remainingFraction"].as_f64() else { continue };
            let name = b["displayName"]
                .as_str()
                .or(g["displayName"].as_str())
                .unwrap_or("Kota");
            let win = b["window"].as_str().unwrap_or("");
            windows.push(Window {
                label: if win.is_empty() { name.to_string() } else { format!("{name} · {win}") },
                used: ((1.0 - rem) * 100.0).clamp(0.0, 100.0),
                resets_at: parse_time(&b["resetTime"]),
            });
        }
    }
    if windows.is_empty() {
        return Err("Kota bilgisi gelmedi".into());
    }
    Ok(Usage { windows, plan, email: None })
}

#[cfg(windows)]
fn read_cred_token() -> Result<String, String> {
    use windows_sys::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};
    let target: Vec<u16> = CRED_TARGET.encode_utf16().chain(std::iter::once(0)).collect();
    let blob = unsafe {
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 || p.is_null() {
            return Err("Antigravity girişi bulunamadı — `agy` ile giriş yap".into());
        }
        let c = &*p;
        let b = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
        CredFree(p as *const _);
        b
    };
    let text = match String::from_utf8(blob.clone()) {
        Ok(s) if !s.contains('\0') => s,
        _ => {
            let u: Vec<u16> = blob.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        }
    };
    let v: Value = serde_json::from_str(text.trim_end_matches('\0'))
        .map_err(|_| "Antigravity kimlik bilgisi okunamadı".to_string())?;
    let tok = &v["token"];
    if let Some(exp) = parse_time(&tok["expiry"]) {
        if exp < chrono::Utc::now() {
            return Err("Google token'ı süresi dolmuş — Antigravity'yi bir kez aç".into());
        }
    }
    tok["access_token"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "Antigravity token'ı bulunamadı".into())
}

#[cfg(not(windows))]
fn read_cred_token() -> Result<String, String> {
    Err("Sadece Windows'ta destekleniyor".into())
}
