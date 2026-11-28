//! Now playing: reads the system media session (YouTube Music in a browser, Spotify, …) through
//! WinRT `GlobalSystemMediaTransportControlsSessionManager` — the same source as the Windows
//! media flyout — and sends play/pause/next/previous to it.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Art {
    pub rgba: Vec<u8>,
    pub size: [usize; 2],
    /// Changes whenever the picture changes (title-based).
    pub key: u64,
}

#[derive(Clone)]
pub struct Now {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Seconds, as of `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub art: Option<Art>,
    /// App the session belongs to (AUMID or exe name, e.g. "Chrome", "chrome.exe").
    pub app: String,
    /// The player says it is a video (not music).
    pub is_video: bool,
}

impl Now {
    /// Position extrapolated to now while playing.
    pub fn pos_now(&self) -> f64 {
        let p = if self.playing { self.position + self.at.elapsed().as_secs_f64() } else { self.position };
        if self.duration > 0.0 { p.min(self.duration) } else { p }
    }
}

#[derive(Clone, Copy)]
pub enum Cmd {
    PlayPause,
    Next,
    Prev,
}

pub type Shared = Arc<Mutex<Option<Now>>>;

pub fn spawn(ctx: eframe::egui::Context) -> (Shared, Sender<Cmd>) {
    let shared: Shared = Arc::new(Mutex::new(None));
    let (tx, rx) = mpsc::channel();
    let s = shared.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        run(s, rx, ctx);
    });
    (shared, tx)
}

fn run(shared: Shared, rx: Receiver<Cmd>, ctx: eframe::egui::Context) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    let manager = loop {
        match Manager::RequestAsync().and_then(|op| op.get()) {
            Ok(m) => break m,
            Err(e) => {
                crate::log::log(format!("media: session manager unavailable ({e}); retrying"));
                std::thread::sleep(Duration::from_secs(30));
            }
        }
    };
    let mut last_key = String::new();
    let mut last_art: Option<Art> = None;
    let exec = |cmd: Cmd| {
        if let Ok(s) = manager.GetCurrentSession() {
            let _ = match cmd {
                Cmd::PlayPause => s.TryTogglePlayPauseAsync().and_then(|o| o.get()),
                Cmd::Next => s.TrySkipNextAsync().and_then(|o| o.get()),
                Cmd::Prev => s.TrySkipPreviousAsync().and_then(|o| o.get()),
            };
        }
    };
    loop {
        let now = read(&manager, &mut last_key, &mut last_art);
        let changed = {
            let mut g = shared.lock().unwrap();
            let changed = match (&*g, &now) {
                (Some(a), Some(b)) => a.title != b.title || a.playing != b.playing || a.artist != b.artist
                    || (a.pos_now() - b.position).abs() > 2.0,
                (None, None) => false,
                _ => true,
            };
            *g = now;
            changed
        };
        if changed {
            ctx.request_repaint();
        }
        // Wait up to 1 s, but wake up at once for a command.
        match rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(cmd) => {
                exec(cmd);
                for c in rx.try_iter() {
                    exec(c);
                }
                // Give the player a moment before reading the new state.
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn read(
    manager: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager,
    last_key: &mut String,
    last_art: &mut Option<Art>,
) -> Option<Now> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    let s = manager.GetCurrentSession().ok()?;
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    if title.trim().is_empty() {
        return None;
    }
    let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
    let info = s.GetPlaybackInfo().ok();
    let playing = info.as_ref().and_then(|i| i.PlaybackStatus().ok()).map(|st| st == Status::Playing).unwrap_or(false);
    let is_video = info
        .as_ref()
        .and_then(|i| i.PlaybackType().ok())
        .and_then(|t| t.Value().ok())
        .is_some_and(|t| t == windows::Media::MediaPlaybackType::Video)
        || props.PlaybackType().ok().and_then(|t| t.Value().ok()).is_some_and(|t| t == windows::Media::MediaPlaybackType::Video);
    let app = s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
    let (mut position, mut duration) = (0.0, 0.0);
    if let Ok(t) = s.GetTimelineProperties() {
        let secs = |ts: windows::Foundation::TimeSpan| ts.Duration as f64 / 10_000_000.0;
        let start = t.StartTime().map(secs).unwrap_or(0.0);
        duration = (t.EndTime().map(secs).unwrap_or(0.0) - start).max(0.0);
        position = (t.Position().map(secs).unwrap_or(0.0) - start).max(0.0);
        // The position is only updated now and then; move it forward to "now".
        if playing {
            if let Ok(upd) = t.LastUpdatedTime() {
                let now_ft = windows_now_filetime();
                let age = (now_ft - upd.UniversalTime) as f64 / 10_000_000.0;
                if (0.0..3600.0).contains(&age) {
                    position += age;
                }
            }
        }
    }
    // The cover only changes with the track: fetch it once per title.
    let key = format!("{title}\u{1}{artist}");
    if *last_key != key {
        *last_key = key.clone();
        *last_art = props.Thumbnail().ok().and_then(|r| thumbnail(&r, hash(&key)));
    } else if last_art.is_none() {
        // Browsers sometimes publish the cover a moment after the title.
        *last_art = props.Thumbnail().ok().and_then(|r| thumbnail(&r, hash(&key)));
    }
    Some(Now { title, artist, playing, position, duration, at: Instant::now(), art: last_art.clone(), app, is_video })
}

/// `--media`: print what is playing right now (debugging).
pub fn probe() {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let m = match Manager::RequestAsync().and_then(|op| op.get()) {
        Ok(m) => m,
        Err(e) => return println!("session manager: {e}"),
    };
    if let Ok(list) = m.GetSessions() {
        for s in list {
            println!("session: {}", s.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default());
        }
    }
    let (mut k, mut a) = (String::new(), None);
    match read(&m, &mut k, &mut a) {
        Some(n) => println!(
            "current: {:?} — {:?} app={:?} video={} playing={} {:.0}/{:.0}s art={}",
            n.title,
            n.artist,
            n.app,
            n.is_video,
            n.playing,
            n.position,
            n.duration,
            n.art.as_ref().map(|a| format!("{}x{}", a.size[0], a.size[1])).unwrap_or("none".into())
        ),
        None => println!("current: nothing"),
    }
}

fn windows_now_filetime() -> i64 {
    // 100 ns ticks since 1601-01-01 (what WinRT DateTime uses).
    const EPOCH_DIFF: i64 = 116_444_736_000_000_000;
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    EPOCH_DIFF + (unix.as_nanos() / 100) as i64
}

fn hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn thumbnail(r: &windows::Storage::Streams::IRandomAccessStreamReference, key: u64) -> Option<Art> {
    use windows::Storage::Streams::{DataReader, IInputStream};
    use windows::core::Interface;
    let stream = r.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8_000_000 {
        return None;
    }
    let input: IInputStream = stream.cast().ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let img = image::load_from_memory(&buf).ok()?;
    // Square crop (YouTube thumbnails are 16:9 with the cover in the middle), 128 px.
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let img = img.crop_imm((w - side) / 2, (h - side) / 2, side, side).resize_exact(128, 128, image::imageops::FilterType::Triangle);
    let rgba = img.to_rgba8();
    Some(Art { rgba: rgba.into_raw(), size: [128, 128], key })
}
