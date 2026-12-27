//! The notification area: Atelier hosts it as alternative shells do, and relays everything to Explorer's so Windows keeps it too.

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CopyIcon, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, FindWindowExW,
    GetWindowThreadProcessId, HICON, HWND_BROADCAST, HWND_TOPMOST, PostMessageW, RegisterClassExW, RegisterWindowMessageW,
    SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW, SendNotifyMessageW, SetWindowPos, WM_COMMAND,
    WM_CONTEXTMENU, WM_COPYDATA, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_USER, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{GUID, PCWSTR, w};

use super::Icon;

// TaskbarCreated as Atelier sends it: our own bars know it is no Explorer restart.
pub const ANNOUNCE: usize = 0x4154_4C52;

const SIGNATURE: u32 = 0x3475_3423;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 0x1;
const NIF_ICON: u32 = 0x2;
const NIF_TIP: u32 = 0x4;
const NIF_STATE: u32 = 0x8;
const NIF_GUID: u32 = 0x20;
const NIS_HIDDEN: u32 = 0x1;
const NIN_SELECT: u32 = WM_USER;
const PX: u32 = 32;

#[repr(C)]
struct CopyData {
    kind: usize,
    size: u32,
    data: *const u8,
}

// What Shell_NotifyIcon sends: handles as 32 bits, so 32- and 64-bit apps agree.
#[repr(C)]
#[derive(Clone, Copy)]
struct Message {
    signature: u32,
    message: u32,
    size: u32,
    hwnd: u32,
    id: u32,
    flags: u32,
    callback: u32,
    icon: u32,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: GUID,
    balloon_icon: u32,
}

// One icon in the notification area, as the bar shows it.
#[derive(Clone)]
pub struct TrayIcon {
    pub key: Rc<str>,
    pub hwnd: isize,
    pub id: u32,
    pub guid: Option<GUID>,
    pub tip: String,
    pub icon: Option<Rc<Icon>>,
}

struct Entry {
    shown: TrayIcon,
    callback: u32,
    version: u32,
    hidden: bool,
    hicon: Option<HICON>,
}

#[derive(Default)]
struct Host {
    hwnd: Option<HWND>,
    notify: Option<(HWND, u32)>,
    icons: Vec<Entry>,
    last_click: Option<(Rc<str>, std::time::Instant)>,
}

thread_local! {
    static HOST: RefCell<Host> = RefCell::default();
}

pub enum Click {
    Left,
    Right,
}

// Owns the host window: dropping it hands the icons back to Explorer.
pub struct Tray;

impl Tray {
    pub fn start(bar: HWND, changed: u32) -> Option<Tray> {
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let class = w!("Shell_TrayWnd");
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(host_proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                class,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            HOST.with(|h| {
                let mut h = h.borrow_mut();
                h.hwnd = Some(hwnd);
                h.notify = Some((bar, changed));
            });
        }
        raise();
        announce();
        Some(Tray)
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let hwnd = HOST.with(|h| {
            let mut h = h.borrow_mut();
            for e in h.icons.drain(..) {
                if let Some(i) = e.hicon {
                    unsafe { _ = DestroyIcon(i) };
                }
            }
            h.notify = None;
            h.hwnd.take()
        });
        if let Some(hwnd) = hwnd {
            unsafe { _ = DestroyWindow(hwnd) };
        }
        announce();
    }
}

// Running apps add their icons again on TaskbarCreated.
fn announce() {
    let msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    unsafe { _ = SendNotifyMessageW(HWND_BROADCAST, msg, WPARAM(ANNOUNCE), LPARAM(0)) };
}

// Shell_NotifyIcon finds the first "Shell_TrayWnd" in z-order: ours must stay above Explorer's.
pub fn raise() {
    if let Some(hwnd) = HOST.with(|h| h.borrow().hwnd) {
        unsafe { _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
    }
}

// Apps that look for the taskbar's rectangle find the bar's.
pub fn place(r: RECT) {
    if let Some(hwnd) = HOST.with(|h| h.borrow().hwnd) {
        unsafe { _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE) };
    }
}

pub fn icons() -> Vec<TrayIcon> {
    HOST.with(|h| h.borrow().icons.iter().filter(|e| !e.hidden).map(|e| e.shown.clone()).collect())
}

// Explorer's own taskbar: the first "Shell_TrayWnd" that is not ours.
pub fn explorer_tray() -> Option<HWND> {
    let me = std::process::id();
    let mut after = None;
    while let Ok(h) = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), PCWSTR::null()) } {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid != me {
            return Some(h);
        }
        after = Some(h);
    }
    None
}

// What Windows sends an icon's app on a click, by the version it asked for. `at` is the screen point.
pub fn click(key: &str, how: Click, at: (i32, i32)) {
    let target = HOST.with(|h| {
        let mut h = h.borrow_mut();
        let double = matches!(how, Click::Left)
            && h.last_click
                .as_ref()
                .is_some_and(|(k, t)| &**k == key && t.elapsed().as_millis() < u128::from(unsafe { GetDoubleClickTime() }));
        let e = h.icons.iter().find(|e| &*e.shown.key == key)?;
        let target = (e.shown.hwnd, e.shown.id, e.callback, e.version, double);
        h.last_click = (!double).then(|| (e.shown.key.clone(), std::time::Instant::now()));
        Some(target)
    });
    let Some((hwnd, id, callback, version, double)) = target else { return };
    let hwnd = HWND(hwnd as _);
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        _ = AllowSetForegroundWindow(pid);
    }
    let send = |msg: u32| {
        let (wp, lp) = if version >= 4 {
            (((at.1 as u16 as usize) << 16) | at.0 as u16 as usize, ((id as usize & 0xFFFF) << 16) | msg as usize)
        } else {
            (id as usize, msg as usize)
        };
        unsafe { _ = SendNotifyMessageW(hwnd, callback, WPARAM(wp), LPARAM(lp as isize)) };
    };
    match how {
        Click::Left if double => send(WM_LBUTTONDBLCLK),
        Click::Left => {
            send(WM_LBUTTONDOWN);
            send(WM_LBUTTONUP);
            if version >= 4 {
                send(NIN_SELECT);
            }
        }
        Click::Right => {
            send(WM_RBUTTONDOWN);
            send(WM_RBUTTONUP);
            if version >= 4 {
                send(WM_CONTEXTMENU);
            }
        }
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA {
        let data = unsafe { (lp.0 as *const CopyData).as_ref() };
        if let Some(d) = data.filter(|d| d.kind == 1 && !d.data.is_null()) {
            let mut m: Message = unsafe { std::mem::zeroed() };
            let n = (d.size as usize).min(size_of::<Message>());
            unsafe { std::ptr::copy_nonoverlapping(d.data, (&raw mut m).cast::<u8>(), n) };
            forward(msg, wp, lp);
            return LRESULT(isize::from(m.signature == SIGNATURE && update(&m)));
        }
        // Appbars and icon rectangles: Explorer's business, as before.
        return forward(msg, wp, lp);
    }
    if msg == WM_COMMAND || (WM_USER..0xC000).contains(&msg) {
        return forward(msg, wp, lp);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn forward(msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(explorer) = explorer_tray() else { return LRESULT(0) };
    let mut result = 0usize;
    unsafe { SendMessageTimeoutW(explorer, msg, wp, lp, SMTO_ABORTIFHUNG, 2000, Some(&mut result)) };
    LRESULT(result as isize)
}

fn update(m: &Message) -> bool {
    let guid = (m.flags & NIF_GUID != 0).then_some(m.guid);
    // 32-bit handles widen with their sign, as Windows does.
    let (hwnd, id) = (m.hwnd as i32 as isize, m.id);
    let done = HOST.with(|h| {
        let mut h = h.borrow_mut();
        let at = h.icons.iter().position(|e| match guid {
            Some(g) => e.shown.guid == Some(g),
            None => e.shown.hwnd == hwnd && e.shown.id == id,
        });
        let known = match (m.message, at) {
            (NIM_ADD, None) => {
                let key: Rc<str> = Rc::from(format!("tray:{hwnd}:{id}:{guid:?}"));
                let shown = TrayIcon { key, hwnd, id, guid, tip: String::new(), icon: None };
                let mut e = Entry { shown, callback: 0, version: 0, hidden: false, hicon: None };
                apply(&mut e, m);
                h.icons.push(e);
                true
            }
            (NIM_ADD | NIM_MODIFY, Some(i)) => {
                apply(&mut h.icons[i], m);
                true
            }
            (NIM_SETVERSION, Some(i)) => {
                h.icons[i].version = m.version;
                true
            }
            (NIM_DELETE, Some(i)) => {
                if let Some(icon) = h.icons.remove(i).hicon {
                    unsafe { _ = DestroyIcon(icon) };
                }
                true
            }
            (_, Some(_)) => true,
            (_, None) => false,
        };
        (known, h.notify)
    });
    if let (true, Some((bar, msg))) = done {
        unsafe { _ = PostMessageW(Some(bar), msg, WPARAM(0), LPARAM(0)) };
    }
    done.0
}

fn apply(e: &mut Entry, m: &Message) {
    if m.flags & NIF_MESSAGE != 0 {
        e.callback = m.callback;
    }
    if m.flags & NIF_TIP != 0 {
        let end = m.tip.iter().position(|&c| c == 0).unwrap_or(m.tip.len());
        e.shown.tip = String::from_utf16_lossy(&m.tip[..end]);
    }
    if m.flags & NIF_STATE != 0 && m.state_mask & NIS_HIDDEN != 0 {
        e.hidden = m.state & NIS_HIDDEN != 0;
    }
    if m.flags & NIF_ICON != 0 {
        if let Some(old) = e.hicon.take() {
            unsafe { _ = DestroyIcon(old) };
        }
        // The app may destroy its icon at any time: ours is a copy, decoded once.
        e.hicon = unsafe { CopyIcon(HICON(m.icon as i32 as isize as _)) }.ok();
        e.shown.icon = e.hicon.and_then(|i| super::shell::icon_pixels(i, PX)).map(Rc::new);
    }
}
