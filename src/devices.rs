//! Battery levels of 2.4 GHz devices that report them over their dongle.
//!
//! Supported so far: ATK / Compx mouse dongles (vendor 0x373B) — the protocol hub.atk.pro uses:
//! output report 8, 16 bytes `[cmd, status, addr(2), len, data.., checksum]` with
//! `checksum = 0x55 - (8 + sum of bytes 0..15)`. Command 4 (GetBatteryLevel) answers with input
//! report 8: data[0] = level %, data[1] = charging (> 0), data[2..4] = millivolts.
//! Only this read-only query is ever sent.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Mouse,
    /// Drawn already; no headset protocol is supported yet.
    #[allow(dead_code)]
    Headset,
}

#[derive(Clone, Debug)]
pub struct Device {
    /// Stable key (vendor:product).
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// 0..=100; None when the device is asleep / out of range.
    pub level: Option<u8>,
    pub charging: bool,
}

pub type Shared = Arc<Mutex<Vec<Device>>>;

const POLL: Duration = Duration::from_secs(90);

pub fn spawn(ctx: eframe::egui::Context) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(Vec::new()));
    let s = shared.clone();
    std::thread::spawn(move || {
        let mut api = match hidapi::HidApi::new() {
            Ok(a) => a,
            Err(e) => {
                crate::log::log(format!("devices: HID unavailable ({e})"));
                return;
            }
        };
        loop {
            let _ = api.refresh_devices();
            let found = scan(&api);
            let changed = {
                let mut g = s.lock().unwrap();
                let changed = format!("{:?}", *g) != format!("{found:?}");
                *g = found;
                changed
            };
            if changed {
                ctx.request_repaint();
            }
            std::thread::sleep(POLL);
        }
    });
    shared
}

/// `--devices`: print what was found (debugging).
pub fn probe() {
    match hidapi::HidApi::new() {
        Ok(api) => {
            let found = scan(&api);
            if found.is_empty() {
                println!("no supported devices");
            }
            for d in found {
                println!("{} ({:?}) {}: level={:?} charging={}", d.name, d.kind, d.id, d.level, d.charging);
            }
        }
        Err(e) => println!("HID unavailable: {e}"),
    }
}

fn scan(api: &hidapi::HidApi) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != 0x373B || info.usage_page() < 0xFF00 {
            continue;
        }
        let id = format!("{:04x}:{:04x}", info.vendor_id(), info.product_id());
        if out.iter().any(|d| d.id == id) {
            continue;
        }
        let Ok(h) = info.open_device(api) else { continue };
        // The query goes to the vendor collection that declares report 8.
        let mut desc = [0u8; 512];
        let n = h.get_report_descriptor(&mut desc).unwrap_or(0);
        if !desc[..n].windows(2).any(|w| w == [0x85, 0x08]) {
            continue;
        }
        let name = pretty_name(info.product_string().unwrap_or_default());
        let (level, charging) = match compx_battery(&h) {
            Some((l, c)) => (Some(l), c),
            None => (None, false),
        };
        out.push(Device { id, name, kind: Kind::Mouse, level, charging });
    }
    out
}

fn compx_battery(h: &hidapi::HidDevice) -> Option<(u8, bool)> {
    let mut pkt = [0u8; 17];
    pkt[0] = 8; // report id
    pkt[1] = 4; // GetBatteryLevel
    let sum: u32 = pkt[..16].iter().map(|&b| b as u32).sum();
    pkt[16] = 0x55u8.wrapping_sub((sum & 0xFF) as u8);
    h.write(&pkt).ok()?;
    let start = Instant::now();
    let mut buf = [0u8; 64];
    while start.elapsed() < Duration::from_millis(800) {
        match h.read_timeout(&mut buf, 100) {
            Ok(n) if n >= 8 && buf[0] == 8 && buf[1] == 4 => {
                // [report, cmd, status, addr, addr, len, data0 = level, data1 = charging]
                let level = buf[6];
                // A sleeping mouse answers with zeros (and no voltage).
                let volts = u16::from_be_bytes([buf[8], buf[9]]);
                if level == 0 && volts == 0 {
                    return None;
                }
                return Some((level.min(100), buf[7] > 0));
            }
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

/// "NK mouse NANO dongle" → "NK mouse".
fn pretty_name(s: &str) -> String {
    let s = s.trim();
    let cut = ["NANO dongle", "Nano dongle", "dongle", "Dongle", "Receiver", "receiver"]
        .iter()
        .find_map(|w| s.find(w).map(|i| s[..i].trim().to_string()));
    let s = cut.filter(|c| !c.is_empty()).unwrap_or_else(|| s.to_string());
    if s.is_empty() { "Mouse".into() } else { s }
}
