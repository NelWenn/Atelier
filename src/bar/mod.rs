//! The taskbar: its state, entry point and window procedure.

pub(crate) mod center;
pub(crate) mod comp;
mod companion;
pub mod en;
mod folders;
mod frames;
mod input;
pub(crate) mod launcher;
mod layout;
mod paint;
mod place;
mod popups;
pub mod preview;
mod setup;
pub(crate) mod start;
mod state;
#[cfg(test)]
mod tests;

use crate::motion::{self, Spring, Ticker, Value};
use crate::sys::Icon;
use crate::sys::apps::{self, Role};
use crate::sys::audio::Audio;
use crate::sys::config::{self, Centering, Compact, Config, Edge, Item, SIZE_MAX, Visibility, Widget};
use crate::sys::drop::{self, DragEvent, DropTarget};
use crate::sys::i18n::t;
use crate::sys::media::{Command, Media, NowPlaying, Player};
use crate::sys::notify::Notifications;
use crate::sys::picture;
use crate::sys::pins::{self, FolderPin};
use crate::sys::power;
use crate::sys::quick::Quick;
use crate::sys::screens;
use crate::sys::shell::{self, AppBar, TaskbarGuard, WinKey};
use crate::sys::status::{self, Net, Zone};
use crate::sys::tasks::{self, TaskList, Tasks, Watch};
use crate::sys::tray::{self as notify_area, Tray, TrayIcon};
use crate::sys::usage::{GpuLoad, Sample, Usage};
use crate::sys::weather::Feed;
use center::Center;
use comp::{Companion, Equalizer, Gfx, Layer};
use companion::Pose;
use folders::*;
use input::*;
use layout::scene::{self, Key, Scene, Side, Spot};
use layout::*;
use paint::*;
use place::others;
use place::*;
use popups::menu::{self, Menu};
use popups::peek::{self, Peek};
use popups::shelf::{self, Shelf};
use popups::tray::TrayMenu;
use popups::window::{self as popup, Kind, Popup};
use start::Start;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, ScreenToClient, SetWindowRgn, ValidateRect};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::SystemServices::MK_LBUTTON;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetCurrentProcessId, GetCurrentThread, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetProcessInformation, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ABN_FULLSCREENAPP;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Result, w};

pub(crate) use place::clock_shift;

const WM_MEDIA: u32 = WM_APP + 1;

const WM_APPBAR: u32 = WM_APP + 2;

const WM_FRAME: u32 = WM_APP + 3;

const WM_EMPTY_TRASH: u32 = WM_APP + 4;

const WM_NOTIFIED: u32 = WM_APP + 5;

const WM_WEATHER: u32 = WM_APP + 6;

const WM_PICKED: u32 = WM_APP + 7;

const WM_SHELF: u32 = WM_APP + 8;

const WM_FOLDER_ICONS: u32 = WM_APP + 9;

const WM_BIN: u32 = WM_APP + 10;

const WM_SHELF_DRAG: u32 = WM_APP + 11;

const WM_SHELF_MENU: u32 = WM_APP + 12;

const WM_QUICK: u32 = WM_APP + 13;

const WM_TRAY: u32 = WM_APP + 14;

const WM_START: u32 = WM_APP + 15;

const WM_WINKEY: u32 = WM_APP + 16;

const WM_FILES: u32 = WM_APP + 17;

const TIMER_TICK: usize = 1;

const TIMER_FRAME: usize = 2;

const TIMER_TIP: usize = 3;

const TIMER_PEEK: usize = 4;

const TIMER_WATCH: usize = 5;

const TIMER_COLLAPSE: usize = 6;

const TIMER_CONFIG: usize = 7;

const TIMER_HIDE: usize = 8;

const TIMER_COVER: usize = 9;

const TIMER_INTENT: usize = 10;

const TIMER_ANIM: usize = 11;

const TIMER_POPUP_TIP: usize = 12;

const TIMER_CAMEO: usize = 13;

const TIP_DELAY: u32 = 400;

const TIP_WARM_MS: u128 = 450;

const PEEK_DELAY: u32 = 380;

const WATCH_MS: u32 = 50;

const PEEK_LINGER: u32 = 300;

const COLLAPSE_DELAY: u32 = 380;

const CONFIG_DELAY: u32 = 30;

const HIDE_DELAY: u32 = 600;

const COVER_DELAY: u32 = 80;

const INTENT_MS: u32 = 140;

const PASSING: f32 = 0.4;

const SLIDE: Spring = Spring { response: 0.35, damping: 1.0 };

const DRAG_START: f32 = 6.0;

const MAX_BAR: f32 = 0.66;

const POPUP_GAP: f32 = 10.0;

const RESERVE_GAP: f32 = 8.0;

const EDGE: f32 = 8.0;

const HOP_EVERY: f32 = 0.72;

const HOP_FOR: f32 = 3.0;

const HOP_KICK: f32 = 175.0;

static BAR: AtomicIsize = AtomicIsize::new(0);

static COVER_DUE: AtomicBool = AtomicBool::new(false);

fn post(msg: u32) {
    let h = BAR.load(Ordering::Relaxed);
    if h != 0 {
        unsafe { _ = PostMessageW(Some(HWND(h as _)), msg, WPARAM(0), LPARAM(0)) };
    }
}

pub fn run(monitor: Option<String>) -> Result<()> {
    let main = monitor.is_none();
    let parent = if main {
        None
    } else {
        match Parent::from_env() {
            Ok(p) => p,
            Err(()) => return Ok(()),
        }
    };
    unsafe {
        let single = CreateMutexW(None, true, &others::mutex_name(monitor.as_deref()))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let wait = if main { WAIT_TIMEOUT } else { WaitForSingleObject(single, 3000) };
            if wait != WAIT_OBJECT_0 && wait != WAIT_ABANDONED {
                return Ok(());
            }
        }
        OleInitialize(None)?;
        let qos = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: 0,
        };
        _ = SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &qos as *const _ as _,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if main {
            shell::install_crash_guard();
        }
        _ = SetConsoleCtrlHandler(Some(on_console_ctrl), true);
        let _queue = comp::dispatcher_queue()?;

        let instance = GetModuleHandleW(None)?;
        for class in [w!("AtelierBar"), popup::CLASS] {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: class,
                ..Default::default()
            });
        }
        let title = monitor.as_ref().map_or(HSTRING::from("Atelier"), |d| HSTRING::from(format!("Atelier {d}")));
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let hwnd = CreateWindowExW(ex, w!("AtelierBar"), &title, WS_POPUP, 0, 0, 1, 1, None, None, Some(instance.into()), None)?;
        BAR.store(hwnd.0 as isize, Ordering::Relaxed);
        _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &1i32 as *const i32 as _, 4);

        let Some(bar) = Bar::new(hwnd, monitor, parent)? else {
            _ = DestroyWindow(hwnd);
            return Ok(());
        };
        APP.with(|c| *c.borrow_mut() = Some(bar));
        if main {
            shell::hide_native_taskbar();
        }
        with_bar(|b| {
            if main {
                b.guard = shell::guard_native_taskbar();
                b.tray = Tray::start(hwnd, WM_TRAY);
            }
            b.drop_target = drop::register(hwnd, Box::new(|e| with_bar(|b| b.on_drag(e)).unwrap_or(drop::Answer::No)));
            b.set_watch();
            b.apply_place(b.place, true);
            b.arm_tick();
            if let Some(o) = &mut b.others {
                o.update(&b.extra_screens, false);
            }
        });
        _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        with_bar(|b| b.last_t = motion::frame_time());

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|c| c.borrow_mut().take());
        if main {
            shell::restore_native_taskbar();
        }
        OleUninitialize();
    }
    Ok(())
}

unsafe extern "system" fn on_console_ctrl(_: u32) -> BOOL {
    post(WM_CLOSE);
    BOOL(1)
}

struct Bar {
    hwnd: HWND,
    gfx: Gfx,
    layer: Layer,
    eq: Option<Equalizer>,
    painter: Painter,
    config: Config,
    styles: Styles,
    live: Live,
    net: Net,
    gpu: GpuLoad,
    zone: Option<Zone>,
    pomodoro: Pomodoro,
    notifs: Option<Notifications>,
    weather: Option<Feed>,
    timer_run: Value,
    frosted: (f32, f32),
    shelf: Option<Shelf>,
    shelf_wanted: Option<(String, String, shelf::Mode)>,
    shelf_box: Arc<Mutex<Option<(String, Vec<pins::FolderItem>)>>>,
    morph: Value,
    morph_lnk: Option<String>,
    folder_icons: HashMap<String, Rc<Icon>>,
    icons_for: Option<(Vec<(String, Option<(String, String)>)>, u32)>,
    icons_box: Arc<Mutex<Option<IconsRead>>>,
    trash_icons: Option<(Rc<Icon>, Rc<Icon>)>,
    trash_drop: bool,
    bin_watch: u32,
    shelf_press: Option<(usize, i32, i32)>,
    shelf_drag: Option<String>,
    shelf_menu: Option<(String, i32, i32)>,
    start_pic: Option<(String, std::time::SystemTime, u32, Rc<Icon>)>,
    anim_start: Instant,
    anim_ms: Option<u32>,
    cameo: Option<Pose>,
    companion: Option<Companion>,
    pulse: Value,
    title_scroll: Value,
    place: Place,
    next: Option<Place>,
    device: String,
    others: Option<Others>,
    extra_screens: Vec<String>,
    parent: Option<Parent>,
    hide: Value,
    faded: f32,
    hide_armed: bool,
    watch: Option<Watch>,
    covered: bool,
    ticker: Option<Ticker>,
    last_t: f64,
    scene: Scene,
    targets: Vec<Spot>,
    hits: Vec<(Hit, D2D_RECT_F)>,
    hover_fx: HashMap<Hover, Value>,
    press_fx: HashMap<Hover, Value>,
    rise_fx: HashMap<Hover, Value>,
    lit: Option<Hover>,
    squeezed: Option<Hover>,
    lift: Value,
    looks: HashMap<String, paint::AppLook>,
    rings: [Value; 3],
    shown_volume: Value,
    pause: Value,
    thumbs: Value,
    zoom: Value,
    launching: Vec<(String, f32, f32)>,
    win: RECT,
    region: RECT,
    drawn: RECT,
    pointer: Option<(f32, f32)>,
    pointer_px: Option<(i32, i32)>,
    opened_at: Option<(i32, i32)>,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    dragging: bool,
    pin_drag: Option<PinDrag>,
    tracking: bool,
    music_open: bool,
    sound_open: bool,
    intent: Option<Key>,
    last_move: Option<(f32, f32, u32)>,
    speed: f32,
    collapse_armed: bool,
    room: Option<(bool, usize)>,
    dragged_in: bool,
    tip: Popup,
    tip_left: Option<Instant>,
    preview: Popup,
    peek: Option<Peek>,
    peek_out: Option<Peek>,
    peek_tracking: bool,
    outside_ms: u32,
    menu_win: Popup,
    menu: Option<Menu>,
    center_win: Popup,
    center: Option<Center>,
    quick: Option<Quick>,
    center_on: Value,
    center_shut: bool,
    start_wins: Vec<Popup>,
    start: Option<Start>,
    start_data: start::Data,
    start_sort: usize,
    start_shut: bool,
    // Opened once: its weather is wanted from then on.
    start_used: bool,
    winkey: Option<WinKey>,
    launcher: launcher::Launcher,
    tray: Option<Tray>,
    tray_icons: Vec<TrayIcon>,
    tray_menu: Option<TrayMenu>,
    tray_shut: bool,
    pending_tip: Option<(String, RECT)>,
    tasks: Tasks,
    list: TaskList,
    folders: Vec<FolderPin>,
    audio: Option<Audio>,
    level: f32,
    muted: bool,
    device_name: String,
    media: Media,
    now: Option<NowPlaying>,
    art: Option<Arc<Icon>>,
    tint: Option<[u8; 3]>,
    usage: Usage,
    sample: Sample,
    task_manager: String,
    trash_full: bool,
    ticks: u32,
    appbar: Option<AppBar>,
    reserved: Option<(Edge, RECT, i32)>,
    guard: Option<TaskbarGuard>,
    drop_target: Option<DropTarget>,
    shell_hook: u32,
    taskbar_created: u32,
    config_changed: u32,
    trace: Option<Vec<(f32, f32, f32, bool)>>,
    traced: Instant,
    kicked: bool,
}

fn accent(c: [u8; 3]) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0] as f32 / 255.0, g: c[1] as f32 / 255.0, b: c[2] as f32 / 255.0, a: 1.0 }
}

pub(crate) fn clock_strings(styles: &Styles) -> (String, String, String) {
    styles.clock_text(&unsafe { GetLocalTime() })
}

fn debug(s: &str) {
    if cfg!(debug_assertions) {
        eprintln!("[atelier] {s}");
    }
}

thread_local! {
    static APP: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

unsafe extern "system" fn on_window_event(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || (!root.is_invalid() && root != hwnd) {
        return;
    }
    if !COVER_DUE.swap(true, Ordering::Relaxed) {
        let bar = HWND(BAR.load(Ordering::Relaxed) as _);
        unsafe { SetTimer(Some(bar), TIMER_COVER, COVER_DELAY, None) };
    }
}

// None while the bar is already borrowed: a re-entrant message or a modal loop.
fn with_bar<R>(f: impl FnOnce(&mut Bar) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let bar = hwnd.0 as isize == BAR.load(Ordering::Relaxed);
    if msg == WM_DESTROY && bar {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    if let Some(r) = shell::menu_message(msg, wp, lp) {
        return r;
    }
    // The shell's drag and menu run their own message loops: outside the bar's borrow.
    if msg == WM_SHELF_DRAG && bar {
        if let Some(path) = with_bar(|b| b.shelf_drag.take()).flatten() {
            shell::drag_out(&path);
            with_bar(|b| {
                b.close_menu();
            });
        }
        return LRESULT(0);
    }
    if msg == WM_SHELF_MENU && bar {
        if let Some((owner, path, x, y)) = with_bar(|b| b.shelf_menu.take().map(|(p, x, y)| (b.menu_win.hwnd, p, x, y))).flatten() {
            shell::context_menu(owner, &path, x, y);
            with_bar(|b| {
                if let Some(sh) = &b.shelf {
                    let (lnk, name, mode) = (sh.lnk.clone(), sh.name.clone(), sh.mode);
                    b.read_shelf(lnk, name, mode);
                }
            });
        }
        return LRESULT(0);
    }
    // Its confirmation is modal: outside the bar's borrow too.
    if msg == WM_EMPTY_TRASH && bar {
        shell::empty_recycle_bin(hwnd);
        with_bar(|b| {
            b.trash_full = shell::recycle_bin_items() > 0;
            b.redraw();
        });
        return LRESULT(0);
    }
    match with_bar(|b| b.handle(hwnd, msg, wp, lp)) {
        Some(Some(r)) => r,
        // A frame that came while the bar was busy: kept, or the frames would stop.
        None if msg == WM_FRAME && bar => {
            unsafe { _ = PostMessageW(Some(hwnd), msg, wp, lp) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
