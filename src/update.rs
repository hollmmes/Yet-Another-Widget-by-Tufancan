//! Self-update from GitHub Releases.
//!
//! The release workflow uploads `yet-another-widget.exe` + `.sha256` (and the same file under
//! the 0.x name `ai-kullanim-takip.exe`, which older versions look for).
//! Updating: download → verify SHA-256 → rename the running exe to `.old` → put the new one
//! in its place → start it → exit. The `.old` file is deleted on the next start.

use serde_json::Value;
use std::io::Read;
use std::time::Duration;

pub const REPO: &str = "hollmmes/Yet-Another-Widget-by-Tufancan";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const ASSET: &str = "yet-another-widget.exe";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub exe_url: String,
    pub sha_url: Option<String>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .redirects(5) // asset downloads redirect to GitHub's CDN
        .user_agent(concat!("yet-another-widget/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split(['.', '-']).map(|p| p.parse().unwrap_or(0)).take(3).collect()
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    parse(remote) > parse(local)
}

/// Returns the latest release if it is newer than this build.
pub fn check() -> Result<Option<Release>, String> {
    let v: Value = agent()
        .get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
    if !is_newer(&tag, VERSION) {
        return Ok(None);
    }
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let url = |name: &str| {
        assets
            .iter()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(String::from)
    };
    let Some(exe_url) = url(ASSET) else { return Ok(None) };
    Ok(Some(Release { version: tag.trim_start_matches('v').to_string(), exe_url, sha_url: url(&format!("{ASSET}.sha256")) }))
}

fn download(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let r = agent().get(url).call().map_err(|e| format!("İndirilemedi: {e}"))?;
    let mut buf = Vec::new();
    r.into_reader().take(limit).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// Downloads, verifies and swaps in the new exe, then starts it. The caller should exit.
pub fn install(rel: &Release) -> Result<(), String> {
    let bytes = download(&rel.exe_url, 200 * 1024 * 1024)?;
    if bytes.len() < 512 * 1024 || !bytes.starts_with(b"MZ") {
        return Err("İndirilen dosya geçerli bir program değil".into());
    }
    if let Some(sha_url) = &rel.sha_url {
        let expected = String::from_utf8_lossy(&download(sha_url, 1024)?)
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let got: String = ring::digest::digest(&ring::digest::SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if expected != got {
            return Err("Doğrulama başarısız (SHA-256 tutmadı), güncelleme iptal".into());
        }
    } else {
        return Err("Sürümde SHA-256 dosyası yok, güncelleme iptal".into());
    }

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = exe.with_extension("new.exe");
    let old = exe.with_extension("old.exe");
    std::fs::write(&new, &bytes).map_err(|e| format!("Yazılamadı: {e}"))?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("Eski sürüm taşınamadı: {e}"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("Yeni sürüm yerleştirilemedi: {e}"));
    }
    std::process::Command::new(&exe)
        .arg("--updated")
        .spawn()
        .map_err(|e| format!("Yeni sürüm başlatılamadı: {e}"))?;
    Ok(())
}

/// Removes the previous exe left behind by an update.
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension("old.exe");
        for _ in 0..10 {
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}
