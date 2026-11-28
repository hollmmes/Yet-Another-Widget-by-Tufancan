//! Time-synced lyrics from LRCLIB (https://lrclib.net — free, no key). Only the track title,
//! artist and length are sent. Results (including "none found") are cached per track.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct Line {
    /// Seconds from the start of the track.
    pub at: f64,
    pub text: String,
}

#[derive(Clone)]
pub enum State {
    Loading,
    /// Synced lines (may be empty when only plain lyrics exist or the track is instrumental).
    Ready(Arc<Vec<Line>>),
    None,
}

#[derive(Clone, Default)]
pub struct Cache {
    map: Arc<Mutex<HashMap<String, State>>>,
}

impl Cache {
    /// Fixed lyrics for a track (demo / screenshots).
    pub fn preset(&self, title: &str, artist: &str, lines: Vec<Line>) {
        let (title, artist) = clean(title, artist);
        self.map.lock().unwrap().insert(format!("{title}\u{1}{artist}"), State::Ready(Arc::new(lines)));
    }

    /// Lyrics for this track; starts a lookup the first time.
    pub fn get(&self, title: &str, artist: &str, duration: f64, ctx: &eframe::egui::Context) -> State {
        let (title, artist) = clean(title, artist);
        let key = format!("{title}\u{1}{artist}");
        let mut m = self.map.lock().unwrap();
        if let Some(s) = m.get(&key) {
            return s.clone();
        }
        m.insert(key.clone(), State::Loading);
        drop(m);
        let (map, ctx) = (self.map.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = fetch(&title, &artist, duration);
            map.lock().unwrap().insert(key, match r {
                Some(lines) if !lines.is_empty() => State::Ready(Arc::new(lines)),
                _ => State::None,
            });
            ctx.request_repaint();
        });
        State::Loading
    }
}

/// Index of the line being sung at `pos` (None before the first one).
pub fn current(lines: &[Line], pos: f64) -> Option<usize> {
    let i = lines.partition_point(|l| l.at <= pos);
    i.checked_sub(1)
}

/// YouTube / YouTube Music titles carry extras: "Artist - Topic", "(Official Video)", "Artist - Title".
pub fn clean(title: &str, artist: &str) -> (String, String) {
    let mut artist = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string();
    let mut title = title.trim().to_string();
    // Drop bracketed extras: (Official Video), [Lyrics], (Audio) …
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let (Some(a), Some(b)) = (title.find(open), title.rfind(close)) {
            if b <= a {
                break;
            }
            let inner = title[a + 1..b].to_lowercase();
            let junk = ["official", "video", "audio", "lyric", "visualizer", "mv", "hd", "4k", "remaster", "live"];
            if junk.iter().any(|j| inner.contains(j)) {
                title.replace_range(a..=b, "");
                title = title.trim().to_string();
            } else {
                break;
            }
        }
    }
    // "Artist - Title" in the title (music videos uploaded by channels).
    // Split only when the left part is (or contains) the artist, or there is no artist at all.
    if let Some((a, t)) = title.clone().split_once(" - ") {
        let (a, t) = (a.trim(), t.trim());
        let same = !artist.is_empty() && a.to_lowercase().contains(&artist.to_lowercase());
        if !t.is_empty() && (artist.is_empty() || same) {
            artist = a.to_string();
            title = t.to_string();
        }
    }
    (title, artist)
}

fn fetch(title: &str, artist: &str, duration: f64) -> Option<Vec<Line>> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(concat!("yet-another-widget/", env!("CARGO_PKG_VERSION"), " (https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan)"))
        .build();
    // Exact match first (needs the length to within a couple of seconds)…
    if duration > 0.0 {
        let r = agent
            .get("https://lrclib.net/api/get")
            .query("track_name", title)
            .query("artist_name", artist)
            .query("duration", &format!("{}", duration.round() as i64))
            .call();
        if let Ok(v) = r.and_then(|r| Ok(r.into_json::<serde_json::Value>()?)) {
            if let Some(l) = v["syncedLyrics"].as_str().map(parse).filter(|l| !l.is_empty()) {
                return Some(l);
            }
        }
    }
    // …then a search, preferring the result closest in length.
    let v: serde_json::Value = agent
        .get("https://lrclib.net/api/search")
        .query("track_name", title)
        .query("artist_name", artist)
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let best = v
        .as_array()?
        .iter()
        .filter(|x| x["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty()))
        .min_by_key(|x| {
            let d = x["duration"].as_f64().unwrap_or(0.0);
            if duration > 0.0 { ((d - duration).abs() * 10.0) as i64 } else { 0 }
        })?;
    if duration > 0.0 && (best["duration"].as_f64().unwrap_or(0.0) - duration).abs() > 8.0 {
        return None; // probably another version of the song
    }
    Some(parse(best["syncedLyrics"].as_str()?))
}

/// LRC: "[mm:ss.xx] text" (several stamps per line allowed).
fn parse(lrc: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(s) = rest.strip_prefix('[') {
            let Some(end) = s.find(']') else { break };
            let tag = &s[..end];
            if let Some((m, sec)) = tag.split_once(':') {
                if let (Ok(m), Ok(sec)) = (m.parse::<f64>(), sec.parse::<f64>()) {
                    stamps.push(m * 60.0 + sec);
                }
            }
            rest = s[end + 1..].trim_start();
        }
        for at in stamps {
            out.push(Line { at, text: rest.trim().to_string() });
        }
    }
    out.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal));
    out
}
