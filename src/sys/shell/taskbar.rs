//! Hides the native taskbar (restored even after a crash) and reserves the bar's screen strip.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, GetWindowRgn, NULLREGION, SetWindowRgn};
use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABN_POSCHANGED,
    ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, FindWindowExW, GetClassNameW, GetWindowThreadProcessId, IsHungAppWindow, OBJID_WINDOW,
    RegisterWindowMessageW, SW_SHOWNA, ShowWindowAsync, WINEVENT_OUTOFCONTEXT,
};
use windows::core::{PCWSTR, w};

use crate::sys::config::Edge;

// Where the native taskbar's own auto-hide state is saved until it is restored.
const KEY: PCWSTR = w!("Software\\Atelier");
const VALUE: PCWSTR = w!("TaskbarAutoHide");

pub fn hide_native_taskbar() {
    let Some(tray) = tray() else { return };
    let state = appbar_message(ABM_GETSTATE, &mut appbar_data(tray)) as u32;
    // Auto-hide is only changed once the original state is safely saved.
    if state & ABS_AUTOHIDE == 0 && (saved_state().is_some() || save_state(state)) {
        set_state(tray, state | ABS_AUTOHIDE);
    }
    // An empty window region, not SW_HIDE: Start and the Win key need the taskbar shown.
    for_each_taskbar(tray, |h| set_invisible(h, true));
}

pub fn restore_native_taskbar() {
    let Some(tray) = tray() else { return };
    for_each_taskbar(tray, |h| {
        set_invisible(h, false);
        let _ = unsafe { ShowWindowAsync(h, SW_SHOWNA) }; // older builds used SW_HIDE
    });
    // ABM_SETSTATE is a synchronous SendMessage: skipped while explorer hangs.
    if unsafe { IsHungAppWindow(tray) }.as_bool() {
        return;
    }
    if let Some(state) = saved_state() {
        set_state(tray, state);
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, VALUE) };
    }
}

// Explorer resets the region whenever it re-shows the taskbar: this empties it again at once.
pub struct TaskbarGuard([HWINEVENTHOOK; 2]);

pub fn guard_native_taskbar() -> Option<TaskbarGuard> {
    let tray = tray()?;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(tray, Some(&mut pid)) };
    // Two narrow hooks: a SHOW..LOCATIONCHANGE range also carries explorer's focus chatter.
    let hook = |event| unsafe { SetWinEventHook(event, event, None, Some(on_taskbar_event), pid, 0, WINEVENT_OUTOFCONTEXT) };
    let hooks = [hook(EVENT_OBJECT_SHOW), hook(EVENT_OBJECT_LOCATIONCHANGE)];
    if hooks.iter().any(|h| h.0.is_null()) {
        hooks.iter().filter(|h| !h.0.is_null()).for_each(|h| unsafe { _ = UnhookWinEvent(*h) });
        return None;
    }
    Some(TaskbarGuard(hooks))
}

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        for h in self.0 {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
}

unsafe extern "system" fn on_taskbar_event(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && is_taskbar(hwnd) {
        if !is_invisible(hwnd) {
            set_invisible(hwnd, true);
        }
        // Explorer's taskbar may have come back above our notification-area host.
        crate::sys::tray::raise();
    }
}

pub fn enforce_hidden() {
    let Some(tray) = tray() else { return };
    for_each_taskbar(tray, |h| {
        if !is_invisible(h) {
            set_invisible(h, true);
        }
    });
}

fn is_taskbar(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn is_invisible(hwnd: HWND) -> bool {
    unsafe {
        let probe = CreateRectRgn(0, 0, 0, 0);
        let kind = GetWindowRgn(hwnd, probe);
        let _ = DeleteObject(probe.into());
        kind == NULLREGION
    }
}

pub fn taskbar_created_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

pub fn install_crash_guard() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_native_taskbar();
        prev(info);
    }));
    unsafe { SetUnhandledExceptionFilter(Some(on_unhandled_exception)) };
}

unsafe extern "system" fn on_unhandled_exception(_: *const EXCEPTION_POINTERS) -> i32 {
    restore_native_taskbar();
    EXCEPTION_CONTINUE_SEARCH
}

// Explorer's taskbar, never the notification-area host of our own.
fn tray() -> Option<HWND> {
    crate::sys::tray::explorer_tray()
}

fn for_each_taskbar(tray: HWND, f: impl Fn(HWND)) {
    f(tray);
    let mut after = None;
    while let Ok(h) = unsafe { FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) } {
        f(h);
        after = Some(h);
    }
}

// SetWindowRgn waits on explorer's thread: skipped while it hangs (crash handlers call this).
fn set_invisible(hwnd: HWND, invisible: bool) {
    if unsafe { IsHungAppWindow(hwnd) }.as_bool() {
        return;
    }
    unsafe {
        if !invisible {
            SetWindowRgn(hwnd, None, true);
            return;
        }
        let rgn = CreateRectRgn(0, 0, 0, 0);
        if SetWindowRgn(hwnd, Some(rgn), true) == 0 {
            let _ = DeleteObject(rgn.into()); // on success the system owns the region
        }
    }
}

fn set_state(tray: HWND, state: u32) {
    let mut abd = appbar_data(tray);
    abd.lParam = LPARAM(state as isize);
    appbar_message(ABM_SETSTATE, &mut abd);
}

fn saved_state() -> Option<u32> {
    let mut v = 0u32;
    let mut size = size_of::<u32>() as u32;
    let data = Some(&mut v as *mut u32 as *mut c_void);
    let err = unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, VALUE, RRF_RT_REG_DWORD, None, data, Some(&mut size)) };
    err.is_ok().then_some(v)
}

fn save_state(state: u32) -> bool {
    let data = Some(&state as *const u32 as *const c_void);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, VALUE, REG_DWORD.0, data, size_of::<u32>() as u32) }.is_ok()
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

fn appbar_message(msg: u32, abd: &mut APPBARDATA) -> usize {
    unsafe { SHAppBarMessage(msg, abd) }
}

pub struct AppBar {
    hwnd: HWND,
    edge: Edge,
    monitor: RECT,
    reserve_px: i32,
}

impl AppBar {
    pub fn register(hwnd: HWND, callback_message: u32) -> Option<AppBar> {
        let mut abd = appbar_data(hwnd);
        abd.uCallbackMessage = callback_message;
        if appbar_message(ABM_NEW, &mut abd) == 0 {
            return None;
        }
        Some(AppBar { hwnd, edge: Edge::Bottom, monitor: RECT::default(), reserve_px: 0 })
    }

    pub fn set(&mut self, edge: Edge, monitor: RECT, reserve_px: i32) {
        (self.edge, self.monitor, self.reserve_px) = (edge, monitor, reserve_px);
        self.apply();
    }

    pub fn on_callback(&mut self, wparam: WPARAM) {
        if wparam.0 == ABN_POSCHANGED as usize {
            self.apply();
        }
    }

    fn apply(&self) {
        let mut abd = appbar_data(self.hwnd);
        abd.uEdge = match self.edge {
            Edge::Bottom => ABE_BOTTOM,
            Edge::Top => ABE_TOP,
            Edge::Left => ABE_LEFT,
            Edge::Right => ABE_RIGHT,
        };
        abd.rc = strip(self.monitor, self.edge, self.reserve_px);
        appbar_message(ABM_QUERYPOS, &mut abd);
        // The shell may move the rect inward (other app bars): keep the thickness from its new edge.
        abd.rc = strip(abd.rc, self.edge, self.reserve_px);
        appbar_message(ABM_SETPOS, &mut abd);
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        appbar_message(ABM_REMOVE, &mut appbar_data(self.hwnd));
    }
}

pub fn strip(rc: RECT, edge: Edge, px: i32) -> RECT {
    let px = px.max(0);
    match edge {
        Edge::Bottom => RECT { top: rc.bottom - px, ..rc },
        Edge::Top => RECT { bottom: rc.top + px, ..rc },
        Edge::Left => RECT { right: rc.left + px, ..rc },
        Edge::Right => RECT { left: rc.right - px, ..rc },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_keep_their_thickness_from_their_edge() {
        let mon = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert_eq!(strip(mon, Edge::Bottom, 48), RECT { top: 1032, ..mon });
        assert_eq!(strip(mon, Edge::Top, 48), RECT { bottom: 48, ..mon });
        assert_eq!(strip(mon, Edge::Left, 48), RECT { right: -1872, ..mon });
        assert_eq!(strip(mon, Edge::Right, 48), RECT { left: -48, ..mon });
        assert_eq!(strip(mon, Edge::Bottom, -5), RECT { top: 1080, ..mon });
    }
}
