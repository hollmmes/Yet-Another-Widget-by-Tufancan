//! Single instance: starting the app again just brings the running widget back.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    const MUTEX: &str = "Local\\AiKullanimTakip.Instance";
    const EVENT: &str = "Local\\AiKullanimTakip.Show";

    /// True if this is the only running instance. After a self-update the old process may still be
    /// closing, so `wait` retries for a few seconds.
    pub fn acquire(wait: bool) -> bool {
        let name = wide(MUTEX);
        for _ in 0..if wait { 40 } else { 1 } {
            unsafe {
                let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
                if !h.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                    return true; // keep the handle for the whole process lifetime
                }
                if !h.is_null() {
                    CloseHandle(h);
                }
            }
            if wait {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        false
    }

    /// True if another copy is running (without taking the lock).
    pub fn is_running() -> bool {
        use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
        let name = wide(MUTEX);
        unsafe {
            let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
            if h.is_null() {
                return false;
            }
            CloseHandle(h);
            true
        }
    }

    /// Asks the running instance to show its window.
    pub fn signal_show() {
        let name = wide(EVENT);
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
            if !h.is_null() {
                SetEvent(h);
                CloseHandle(h);
            }
        }
    }

    /// Calls `f` every time another instance asks us to show up.
    pub fn listen(f: impl Fn() + Send + 'static) {
        let name = wide(EVENT);
        let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if h.is_null() {
            return;
        }
        let h = h as usize;
        std::thread::spawn(move || loop {
            unsafe { WaitForSingleObject(h as _, INFINITE) };
            f();
        });
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
pub fn acquire(_wait: bool) -> bool {
    true
}
#[cfg(not(windows))]
pub fn signal_show() {}
#[cfg(not(windows))]
pub fn is_running() -> bool {
    false
}
#[cfg(not(windows))]
pub fn listen(_f: impl Fn() + Send + 'static) {}
