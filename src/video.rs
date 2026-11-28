//! Live video in the island: finds the window of the app that is playing (from the media
//! session) and shows it with a DWM thumbnail — the same mechanism as the taskbar's live
//! previews. Nothing is captured or copied: Windows composes the other window into ours.
//!
//! A DWM thumbnail is always drawn on top of its window's own content, so the video goes into a
//! separate borderless window (`Host`) that sits right *under* the island; the island stays
//! transparent there and draws its controls over the video.
//!
//! Which part of the window is the video:
//! - Chrome's Picture-in-Picture window (preferred): the whole window is the video.
//! - Player apps (Stremio, VLC, …): the whole window.
//! - A YouTube tab: Chrome doesn't expose the page to UI Automation, but it does expose the page
//!   area (below tabs and address bar), and YouTube's watch layout is fixed — the player's place
//!   is computed from the page size.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};

/// (window, part of its client area to show — physical pixels).
pub type Crop = Arc<Mutex<Option<(isize, [i32; 4])>>>;

/// Chrome's page area in UI Automation.
const PAGE_CLASSES: [&str; 2] = ["MultiContentsView", "ContentsWebView"];

pub struct Source {
    pub hwnd: isize,
    /// Picture-in-Picture window: the whole window is the video.
    pub pip: bool,
}

pub fn spawn_finder() -> (Sender<isize>, Crop) {
    let (tx, rx) = mpsc::channel::<isize>();
    let out: Crop = Arc::new(Mutex::new(None));
    let o = out.clone();
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, UIA_ClassNamePropertyId};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let uia: IUIAutomation = match unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) } {
            Ok(u) => u,
            Err(e) => {
                crate::log::log(format!("video: UI Automation unavailable ({e})"));
                return;
            }
        };
        let conds: Vec<_> = PAGE_CLASSES
            .iter()
            .filter_map(|c| unsafe { uia.CreatePropertyCondition(UIA_ClassNamePropertyId, &bstr_variant(c)).ok() })
            .collect();
        while let Ok(first) = rx.recv() {
            // Only the latest request matters.
            let hwnd = rx.try_iter().last().unwrap_or(first);
            let crop = page_rect(&uia, &conds, hwnd).map(|page| {
                // Find the player in a snapshot of the page; fall back to YouTube's layout rules.
                detect_player(hwnd, page).unwrap_or_else(|| {
                    if is_youtube_watch(&window_title(hwnd as HWND)) { youtube_player(page, dpi_scale(hwnd)) } else { page }
                })
            });
            *o.lock().unwrap() = crop.map(|r| (hwnd, r));
        }
    });
    (tx, out)
}

fn bstr_variant(s: &str) -> windows::Win32::System::Variant::VARIANT {
    use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_BSTR;
        inner.Anonymous.bstrVal = core::mem::ManuallyDrop::new(windows::core::BSTR::from(s));
    }
    v
}

/// Browser page area (without tabs / address bar), in the window's client coordinates.
fn page_rect(
    uia: &windows::Win32::UI::Accessibility::IUIAutomation,
    conds: &[windows::Win32::UI::Accessibility::IUIAutomationCondition],
    hwnd: isize,
) -> Option<[i32; 4]> {
    use windows::Win32::Foundation::HWND as WHWND;
    use windows::Win32::UI::Accessibility::TreeScope_Descendants;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    unsafe {
        let root = uia.ElementFromHandle(WHWND(hwnd as *mut core::ffi::c_void)).ok()?;
        for cond in conds {
            let Ok(el) = root.FindFirst(TreeScope_Descendants, cond) else { continue };
            let r = el.CurrentBoundingRectangle().ok()?;
            if r.right - r.left < 200 || r.bottom - r.top < 150 {
                continue;
            }
            let mut origin = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd as HWND, &mut origin);
            return Some([r.left - origin.x, r.top - origin.y, r.right - origin.x, r.bottom - origin.y]);
        }
        None
    }
}

/// Snapshot of the window's client area (32-bit BGRA rows, top-down). `PrintWindow` with
/// PW_RENDERFULLCONTENT also works for GPU-drawn windows like Chrome, even when covered.
fn snapshot(hwnd: isize) -> Option<(Vec<u8>, i32, i32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
        DIB_RGB_COLORS,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    unsafe {
        let mut c = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd as HWND, &mut c);
        let (w, h) = (c.right - c.left, c.bottom - c.top);
        if w < 100 || h < 100 {
            return None;
        }
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            ..std::mem::zeroed()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let mut out = None;
        if !bmp.is_null() && !bits.is_null() {
            let old = SelectObject(dc, bmp);
            // 1 = client area only, 2 = full (DirectComposition) content.
            if PrintWindow(hwnd as HWND, dc, 1 | 2) != 0 {
                out = Some((std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec(), w, h));
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        out
    }
}

/// The video player in a page: the big block at the top-left that differs from the page's
/// background colour, bounded by background gaps (e.g. YouTube's gap before the sidebar).
fn detect_player(hwnd: isize, page: [i32; 4]) -> Option<[i32; 4]> {
    let (px, w, h) = snapshot(hwnd)?;
    let at = |x: i32, y: i32| -> [u8; 3] {
        let x = x.clamp(0, w - 1);
        let y = y.clamp(0, h - 1);
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };
    let close = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| (*x as i32 - y as i32).abs() <= 6);
    let scale = dpi_scale(hwnd);
    let [pl, pt, pr, pb] = [page[0].max(0), page[1].max(0), page[2].min(w), page[3].min(h)];
    if pr - pl < 300 || pb - pt < 200 {
        return None;
    }
    // Page background: the left margin, halfway down.
    let bg = at(pl + (6.0 * scale) as i32, pt + (pb - pt) / 2);
    let gap = (14.0 * scale) as i32; // a run of background this long ends the block
    // Horizontal extent on a row well inside where a player would be.
    let row = pt + (56.0 * scale) as i32 + (pb - pt) / 5;
    let x0 = (pl..pr).find(|&x| !close(at(x, row), bg))?;
    let mut x1 = x0;
    let mut run = 0;
    for x in x0..pr {
        if close(at(x, row), bg) {
            run += 1;
            if run > gap {
                break;
            }
        } else {
            run = 0;
            x1 = x;
        }
    }
    // Vertical extent in the middle of that block, starting below the masthead.
    let col = (x0 + x1) / 2;
    let start = pt + (56.0 * scale) as i32;
    let y0 = (start..pb).find(|&y| !close(at(col, y), bg))?;
    let mut y1 = y0;
    run = 0;
    for y in y0..pb {
        if close(at(col, y), bg) {
            run += 1;
            if run > gap {
                break;
            }
        } else {
            run = 0;
            y1 = y;
        }
    }
    let (bw, bh) = (x1 - x0, y1 - y0);
    let aspect = bh as f32 / bw.max(1) as f32;
    // Must look like a video: big enough and roughly 16:9 … 4:3.
    if bw < (320.0 * scale) as i32 || !(0.45..=0.8).contains(&aspect) {
        return None;
    }
    Some([x0, y0, x1 + 1, y1 + 1])
}

fn is_youtube_watch(title: &str) -> bool {
    let t = title.to_lowercase();
    t.contains(" - youtube") && !t.contains("youtube music")
}

fn dpi_scale(hwnd: isize) -> f32 {
    let dpi = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd as HWND) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

/// Where YouTube's player sits on a watch page (default view, 100 % zoom): the masthead is 56 px,
/// the recommendations column 402 px, gaps 24 px, and the player is limited by the window height
/// (it leaves ~136 px below for the title).
fn youtube_player(page: [i32; 4], scale: f32) -> [i32; 4] {
    let vw = (page[2] - page[0]) as f32 / scale;
    let vh = (page[3] - page[1]) as f32 / scale;
    let (left, top, pw) = if vw < 1016.0 {
        (0.0, 56.0, vw)
    } else {
        let by_height = (vh - 56.0 - 24.0 - 136.0) * 16.0 / 9.0;
        let available = vw - 24.0 * 3.0 - 402.0;
        let pw = available.min(by_height).max(480.0);
        let total = pw + 24.0 + 402.0;
        (((vw - total) / 2.0).max(24.0), 56.0 + 24.0, pw)
    };
    let ph = pw * 9.0 / 16.0;
    [
        page[0] + (left * scale) as i32,
        page[1] + (top * scale) as i32,
        page[0] + ((left + pw) * scale) as i32,
        page[1] + ((top + ph) * scale) as i32,
    ]
}

/// Picture-in-Picture window titles in the languages the app speaks (Chrome / Edge / Firefox).
const PIP_TITLES: [&str; 8] = [
    "picture in picture",
    "picture-in-picture",
    "resim içinde resim",
    "bild im bild",
    "画中画",
    "картинка в картинке",
    "imagen en imagen",
    "imagen dentro de imagen",
];

/// Top-level window that most likely shows the playing media: a Picture-in-Picture window of the
/// session's app if there is one, else a window whose title contains the track title, else the
/// largest window of that app.
pub fn find_window(app: &str, title: &str, own: isize) -> Option<Source> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, IsIconic, IsWindowVisible};
    struct Ctx {
        own: isize,
        found: Vec<(isize, String, String, i64)>,
    }
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> windows_sys::core::BOOL {
        unsafe {
            let c = &mut *(lp as *mut Ctx);
            if h as isize == c.own || IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
                return 1;
            }
            let title = window_title(h);
            if title.is_empty() {
                return 1;
            }
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(h, &mut r);
            let area = ((r.right - r.left) as i64) * ((r.bottom - r.top) as i64);
            if area < 160 * 90 {
                return 1;
            }
            c.found.push((h as isize, title, process_name(h), area));
        }
        1
    }
    let mut c = Ctx { own, found: Vec::new() };
    unsafe {
        EnumWindows(Some(cb), &mut c as *mut Ctx as LPARAM);
    }
    let app = app.to_lowercase();
    let stem = app.split(['.', '!', '_']).next().unwrap_or("~").to_string();
    let mine: Vec<_> = c
        .found
        .into_iter()
        .filter(|(_, _, exe, _)| !exe.is_empty() && (app.contains(exe.as_str()) || exe.contains(stem.as_str())))
        .collect();
    if let Some((h, ..)) = mine.iter().find(|(_, t, _, _)| {
        let t = t.to_lowercase();
        PIP_TITLES.iter().any(|p| t.contains(p))
    }) {
        return Some(Source { hwnd: *h, pip: true });
    }
    let short: String = title.to_lowercase().chars().take(24).collect();
    mine.iter()
        .find(|(_, t, _, _)| !short.is_empty() && t.to_lowercase().contains(&short))
        .or_else(|| mine.iter().max_by_key(|(_, _, _, a)| *a))
        .map(|(h, ..)| Source { hwnd: *h, pip: false })
}

fn window_title(h: HWND) -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Lower-case exe stem of the window's process ("chrome", "stremio", …).
fn process_name(h: HWND) -> String {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(p);
        if ok == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
    }
}

// ------------------------------------------------------------------ host window

/// Borderless, click-through window just under the island that holds the video thumbnail.
pub struct Host {
    hwnd: isize,
    thumb: isize,
    src: isize,
}

impl Host {
    pub fn new(src: isize) -> Option<Host> {
        use windows_sys::Win32::Graphics::Dwm::DwmRegisterThumbnail;
        use windows_sys::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, RegisterClassW, SetLayeredWindowAttributes, LWA_ALPHA, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        };
        let class: Vec<u16> = "AiwIslandVideo\0".encode_utf16().collect();
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: hinst,
                hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc); // fails harmlessly when already registered
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                16,
                16,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            // Square window: neither a region nor Windows 11's rounding clips a DWM thumbnail
            // reliably, so the island itself draws the rounded bottom below the video.
            {
                use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND};
                let pref: i32 = DWMWCP_DONOTROUND;
                DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const i32 as *const _, 4);
            }
            let mut thumb: isize = 0;
            if DwmRegisterThumbnail(hwnd, src as HWND, &mut thumb) < 0 || thumb == 0 {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
                return None;
            }
            Some(Host { hwnd: hwnd as isize, thumb, src })
        }
    }

    pub fn src(&self) -> isize {
        self.src
    }

    /// Size of the source's client area (physical pixels).
    pub fn source_size(&self) -> (i32, i32) {
        use windows_sys::Win32::Foundation::SIZE;
        let mut s = SIZE { cx: 0, cy: 0 };
        unsafe {
            windows_sys::Win32::Graphics::Dwm::DwmQueryThumbnailSourceSize(self.thumb, &mut s);
        }
        (s.cx, s.cy)
    }

    /// Shows the video at `screen` (physical pixels) right below `island` in the z-order.
    /// `crop`: part of the source to show (else all of it), filled "cover"-style so there are no
    /// black bars.
    pub fn show(&mut self, island: isize, screen: [i32; 4], crop: Option<[i32; 4]>, opacity: u8) {
        use windows_sys::Win32::Graphics::Dwm::{
            DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
            DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_SHOWWINDOW};
        // The window reaches a little above the screen edge (no seam at the top).
        let ext = 12;
        let (w, h) = ((screen[2] - screen[0]).max(1), (screen[3] - screen[1]).max(1) + ext);
        unsafe {
            SetWindowPos(self.hwnd as HWND, island as HWND, screen[0], screen[1] - ext, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        let (sx, sy) = self.source_size();
        let [l, t, r, b] = crop.unwrap_or([0, 0, sx, sy]);
        let (l, t) = (l.clamp(0, sx) as f32, t.clamp(0, sy) as f32);
        let (r, b) = (r.clamp(0, sx) as f32, b.clamp(0, sy) as f32);
        let (sw, sh) = ((r - l).max(1.0), (b - t).max(1.0));
        let (dw, dh) = (w as f32, (h - ext) as f32);
        let (cw, ch) = if sw / sh > dw / dh { (sh * dw / dh, sh) } else { (sw, sw * dh / dw) };
        let (cx, cy) = (l + (sw - cw) / 2.0, t + (sh - ch) / 2.0);
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            // The visible part only (the strip above the screen edge stays black and unseen).
            rcDestination: RECT { left: 0, top: ext, right: w, bottom: h },
            rcSource: RECT { left: cx as i32, top: cy as i32, right: (cx + cw) as i32, bottom: (cy + ch) as i32 },
            opacity,
            fVisible: 1,
            fSourceClientAreaOnly: 1,
        };
        unsafe {
            DwmUpdateThumbnailProperties(self.thumb, &props);
        }
    }

    pub fn hide(&self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        unsafe {
            ShowWindow(self.hwnd as HWND, SW_HIDE);
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Graphics::Dwm::DwmUnregisterThumbnail(self.thumb);
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.hwnd as HWND);
        }
    }
}
