//! `--demo`: fake accounts for screenshots and trying the UI (no network, nothing saved).
//! `--shot file.png` renders the window into a PNG on a neutral background and exits.

use crate::app::AccState;
use crate::config::{Account, Config, Provider, Settings, Source};
use crate::providers::{Kind, Usage, Window};
use chrono::{Duration, Local, Utc};
use std::collections::HashMap;

struct Fake {
    name: &'static str,
    provider: Provider,
    plan: &'static str,
    email: &'static str,
    session: f64,
    session_left_min: i64,
    weekly: f64,
    weekly_left_h: i64,
}

const FAKES: [Fake; 5] = [
    Fake { name: "Claude Max", provider: Provider::Claude, plan: "Max", email: "me@example.com", session: 63.0, session_left_min: 82, weekly: 83.0, weekly_left_h: 43 },
    Fake { name: "Claude Pro", provider: Provider::Claude, plan: "Pro", email: "side@example.com", session: 18.0, session_left_min: 201, weekly: 35.0, weekly_left_h: 120 },
    Fake { name: "Work", provider: Provider::Codex, plan: "TEAM", email: "work@example.com", session: 41.0, session_left_min: 133, weekly: 22.0, weekly_left_h: 98 },
    Fake { name: "Personal", provider: Provider::Codex, plan: "PLUS", email: "personal@example.com", session: 0.0, session_left_min: 300, weekly: 4.0, weekly_left_h: 150 },
    Fake { name: "Side project", provider: Provider::Codex, plan: "PRO", email: "dev@example.com", session: 92.0, session_left_min: 17, weekly: 61.0, weekly_left_h: 70 },
];

pub fn config(detailed: bool) -> Config {
    Config {
        accounts: FAKES
            .iter()
            .enumerate()
            .map(|(i, f)| Account {
                id: format!("demo{i}"),
                name: f.name.into(),
                provider: f.provider,
                source: Source::Default,
                enabled: true,
            })
            .collect(),
        settings: Settings { detailed, width: 340.0, opacity: 0.5, ..Settings::default() },
        readonly: true,
    }
}

pub fn states() -> HashMap<String, AccState> {
    let now = Utc::now();
    FAKES
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let mut windows = vec![
                Window { kind: Kind::Session(5 * 3600), used: f.session, resets_at: Some(now + Duration::minutes(f.session_left_min)) },
                Window { kind: Kind::Weekly, used: f.weekly, resets_at: Some(now + Duration::hours(f.weekly_left_h)) },
            ];
            if f.provider == Provider::Claude {
                windows.push(Window {
                    kind: Kind::WeeklyModel("Opus".into()),
                    used: f.weekly * 0.6,
                    resets_at: Some(now + Duration::hours(f.weekly_left_h)),
                });
            }
            let st = AccState {
                usage: Some(Usage { windows, plan: Some(f.plan.into()), email: Some(f.email.into()) }),
                error: None,
                updated: Some(Local::now()),
                loading: false,
            };
            (format!("demo{i}"), st)
        })
        .collect()
}

/// Composites the (premultiplied) window capture over a soft gradient so the frosted panel
/// reads like it does on a desktop; pixels outside the rounded panel stay transparent.
pub fn save_png(img: &eframe::egui::ColorImage, path: &std::path::Path) -> Result<(), String> {
    let [w, h] = img.size;
    let mut out = Vec::with_capacity(w * h * 4);
    for (i, p) in img.pixels.iter().enumerate() {
        let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        // Deep blue → violet diagonal gradient.
        let t = (x * 0.6 + y * 0.4).clamp(0.0, 1.0);
        let bg = [36.0 + 40.0 * t, 44.0 + 6.0 * t, 78.0 + 30.0 * t];
        let a = p.a() as f32 / 255.0;
        if p.a() == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        let c = [p.r() as f32, p.g() as f32, p.b() as f32];
        for k in 0..3 {
            out.push((c[k] + bg[k] * (1.0 - a)).min(255.0) as u8);
        }
        out.push(255);
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(&out).map_err(|e| e.to_string())
}
