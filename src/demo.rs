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
    Fake { name: "Work", provider: Provider::Codex, plan: "TEAM", email: "work@example.com", session: 41.0, session_left_min: 133, weekly: 22.0, weekly_left_h: 14 },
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
                identity: Some(format!("demo|{i}")),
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
                usage: Some(Usage { windows, plan: Some(f.plan.into()), email: Some(f.email.into()), identity: None }),
                error: None,
                updated: Some(Local::now()),
                ..Default::default()
            };
            (format!("demo{i}"), st)
        })
        .collect()
}

// ------------------------------------------------------------------ sample desktop scene

pub const SCENE_W: usize = 1280;
pub const SCENE_H: usize = 720;

/// Textures for `--desktop`: a procedural sunset wallpaper, its blurred copy (what the
/// frosted glass shows) and the tray ring.
pub struct Scene {
    pub wall: eframe::egui::TextureHandle,
    pub blur: eframe::egui::TextureHandle,
    pub ring: eframe::egui::TextureHandle,
}

impl Scene {
    pub fn new(ctx: &eframe::egui::Context) -> Scene {
        use eframe::egui::{ColorImage, TextureOptions};
        let wall = wallpaper(SCENE_W, SCENE_H);
        let blurred = blur(&wall, SCENE_W, SCENE_H, 22);
        let to_img = |px: &[[f32; 3]]| {
            let bytes: Vec<u8> = px.iter().flat_map(|p| [p[0] as u8, p[1] as u8, p[2] as u8, 255]).collect();
            ColorImage::from_rgba_unmultiplied([SCENE_W, SCENE_H], &bytes)
        };
        let ring = crate::tray::ring_rgba(48, Some(92.0), 80.0);
        Scene {
            wall: ctx.load_texture("wall", to_img(&wall), TextureOptions::LINEAR),
            blur: ctx.load_texture("blur", to_img(&blurred), TextureOptions::LINEAR),
            ring: ctx.load_texture("ring", ColorImage::from_rgba_unmultiplied([48, 48], &ring), TextureOptions::LINEAR),
        }
    }
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Sunset sky with a sun and three mountain ridges.
fn wallpaper(w: usize, h: usize) -> Vec<[f32; 3]> {
    let (wf, hf) = (w as f32, h as f32);
    let ridge = |x: f32, base: f32, amp: f32, seed: f32| {
        base - amp * (0.55 * (x * 0.0047 + seed).sin() + 0.3 * (x * 0.0113 + seed * 2.1).sin() + 0.15 * (x * 0.031 + seed * 3.7).sin())
    };
    let layers = [
        (0.60 * hf, 60.0, 1.3, [150.0, 92.0, 140.0]),
        (0.71 * hf, 70.0, 4.1, [92.0, 58.0, 112.0]),
        (0.83 * hf, 55.0, 7.9, [40.0, 30.0, 66.0]),
    ];
    let (sx, sy) = (0.30 * wf, 0.56 * hf);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f32, y as f32);
            let t = yf / hf;
            let mut c = if t < 0.45 {
                lerp3([22.0, 30.0, 78.0], [128.0, 76.0, 146.0], t / 0.45)
            } else {
                lerp3([128.0, 76.0, 146.0], [250.0, 160.0, 105.0], (t - 0.45) / 0.18)
            };
            let d = ((xf - sx).powi(2) + (yf - sy).powi(2)).sqrt();
            let glow = (-(d * d) / (2.0 * 110.0 * 110.0)).exp() * 0.75;
            c = lerp3(c, [255.0, 205.0, 150.0], glow);
            if d < 48.0 {
                c = lerp3(c, [255.0, 232.0, 190.0], ((48.0 - d) / 2.0).clamp(0.0, 1.0));
            }
            for (base, amp, seed, col) in layers {
                let r = ridge(xf, base, amp, seed);
                if yf > r {
                    let shade = ((yf - r) / 260.0).clamp(0.0, 1.0);
                    c = lerp3(col, [col[0] * 0.55, col[1] * 0.55, col[2] * 0.6], shade);
                }
            }
            px.push(c);
        }
    }
    px
}

/// Three box-blur passes ≈ gaussian.
fn blur(src: &[[f32; 3]], w: usize, h: usize, r: usize) -> Vec<[f32; 3]> {
    let mut a = src.to_vec();
    let mut b = vec![[0.0f32; 3]; w * h];
    for _ in 0..3 {
        for (horizontal, len, lines) in [(true, w, h), (false, h, w)] {
            for line in 0..lines {
                let idx = |i: usize| if horizontal { line * w + i } else { i * w + line };
                let mut acc = [0.0f32; 3];
                let n = (2 * r + 1) as f32;
                for i in 0..=2 * r {
                    let p = a[idx(i.saturating_sub(r).min(len - 1))];
                    for k in 0..3 {
                        acc[k] += p[k];
                    }
                }
                for i in 0..len {
                    b[idx(i)] = [acc[0] / n, acc[1] / n, acc[2] / n];
                    let add = a[idx((i + r + 1).min(len - 1))];
                    let sub = a[idx(i.saturating_sub(r))];
                    for k in 0..3 {
                        acc[k] += add[k] - sub[k];
                    }
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
    }
    a
}

/// Composites the (premultiplied) window capture over a soft gradient so the frosted panel
/// reads like it does on a desktop; pixels outside the rounded panel stay transparent.
/// Island screenshots: the whole frame on a dark "desktop" gradient, cropped to the island
/// (plus a margin) so README images show it hanging from the top edge.
pub fn save_png_island(img: &eframe::egui::ColorImage, path: &std::path::Path) -> Result<(), String> {
    let [w, h] = img.size;
    let (mut x0, mut x1, mut y1) = (w, 0, 0);
    for (i, p) in img.pixels.iter().enumerate() {
        if p.a() > 40 {
            let (x, y) = (i % w, i / w);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 <= x0 {
        return save_png(img, path);
    }
    let pad = 48;
    let (cx0, cx1) = (x0.saturating_sub(pad), (x1 + pad).min(w - 1));
    let cy1 = (y1 + pad).min(h - 1);
    let (cw, ch) = (cx1 - cx0 + 1, cy1 + 1);
    let mut out = Vec::with_capacity(cw * ch * 4);
    for y in 0..ch {
        for x in cx0..=cx1 {
            let p = img.pixels[y * w + x];
            let (fx, fy) = ((x - cx0) as f32 / cw as f32, y as f32 / ch as f32);
            let t = (fx * 0.7 + fy * 0.3).clamp(0.0, 1.0);
            let bg = [52.0 + 70.0 * t, 58.0 + 18.0 * t, 98.0 + 58.0 * t];
            let a = p.a() as f32 / 255.0;
            let c = [p.r() as f32, p.g() as f32, p.b() as f32];
            for k in 0..3 {
                out.push((c[k] + bg[k] * (1.0 - a)).min(255.0) as u8);
            }
            out.push(255);
        }
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), cw as u32, ch as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(&out).map_err(|e| e.to_string())
}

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
