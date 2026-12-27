//! The Windows key pressed alone, and the space bar with a modifier: told to a window, kept from Windows.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU16, AtomicU32, Ordering::Relaxed};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, MSG, PostMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

use super::actions::{OWN_KEYS, press};

// Unassigned: seen between the key's press and release, it keeps Windows' Start menu closed.
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

static TARGET: AtomicIsize = AtomicIsize::new(0);
static MESSAGE: AtomicU32 = AtomicU32::new(0);
static ALONE: AtomicBool = AtomicBool::new(false);
// Whether the Windows key alone is wanted, and the modifier wanted with the space bar (0: none).
static WIN: AtomicBool = AtomicBool::new(false);
static WITH_SPACE: AtomicU16 = AtomicU16::new(0);
static SPACE_HELD: AtomicBool = AtomicBool::new(false);

pub struct WinKey(u32);

impl WinKey {
    // The message's wParam: which key it was.
    pub const ALONE: usize = 0;
    pub const SPACE: usize = 1;

    // `space`: VK_LWIN, VK_MENU or VK_CONTROL.
    pub fn want(win: bool, space: Option<VIRTUAL_KEY>) {
        WIN.store(win, Relaxed);
        WITH_SPACE.store(space.map_or(0, |k| k.0), Relaxed);
    }

    // On its own thread: a busy bar must never delay the keyboard.
    pub fn watch(hwnd: HWND, msg: u32) -> Option<WinKey> {
        TARGET.store(hwnd.0 as isize, Relaxed);
        MESSAGE.store(msg, Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("windows key".into())
            .spawn(move || unsafe {
                let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) else { return };
                let _ = tx.send(GetCurrentThreadId());
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() {}
                _ = UnhookWindowsHookEx(hook);
            })
            .ok()?;
        rx.recv().ok().map(WinKey)
    }
}

impl Drop for WinKey {
    fn drop(&mut self) {
        unsafe { _ = PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn on_key(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
    if code == HC_ACTION as i32 && k.dwExtraInfo != OWN_KEYS {
        let key = VIRTUAL_KEY(k.vkCode as u16);
        let down = matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if ![VK_LWIN, VK_RWIN].contains(&key) {
            ALONE.store(ALONE.load(Relaxed) && !down, Relaxed);
            if key == VK_SPACE && on_space(down) {
                return LRESULT(1);
            }
        } else if down {
            // Not a repeat: the key was up until now.
            if !held(key) {
                ALONE.store(true, Relaxed);
            }
        } else if ALONE.swap(false, Relaxed) && WIN.load(Relaxed) {
            press(&[MASK]);
            tell(WinKey::ALONE);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

// Whether the space bar is ours, from its press to its release.
fn on_space(down: bool) -> bool {
    if !down {
        return SPACE_HELD.swap(false, Relaxed);
    }
    if SPACE_HELD.load(Relaxed) {
        return true;
    }
    let wanted = VIRTUAL_KEY(WITH_SPACE.load(Relaxed));
    let others = [VK_LWIN, VK_MENU, VK_CONTROL].into_iter().filter(|k| *k != wanted);
    let is = |k: VIRTUAL_KEY| held(k) || (k == VK_LWIN && held(VK_RWIN));
    if wanted.0 == 0 || !is(wanted) || held(VK_SHIFT) || others.into_iter().any(is) {
        return false;
    }
    SPACE_HELD.store(true, Relaxed);
    press(&[MASK]);
    tell(WinKey::SPACE);
    true
}

fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

fn tell(which: usize) {
    let hwnd = HWND(TARGET.load(Relaxed) as _);
    unsafe { _ = PostMessageW(Some(hwnd), MESSAGE.load(Relaxed), WPARAM(which), LPARAM(0)) };
}
