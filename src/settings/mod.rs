//! The settings window: its state, its modules and its entry point.

pub mod en;

mod centre;
mod controls;
mod dock;
mod draft;
mod launcher;
mod library;
mod paint;
mod seam;
mod sheets;
mod side_panel;
mod stage;
mod start;
#[cfg(test)]
mod tests;
mod window;

use crate::bar::preview::{Part, Preview};
use crate::gfx::Gpu;
use crate::motion::{self, Spring, Ticker, Value};
use crate::sys::apps::Role;
use crate::sys::config::{
    self, Centering, Compact, Config, Edge, GLASS_MAX, Item, Language, MARGIN_MAX, SIZE_MAX, SIZE_MIN, Screens, Visibility, Widget,
};
use crate::sys::i18n::{self, t};
use crate::sys::screens::{self, Screen};
use controls::looks::Look;
use controls::options::Edit;
use controls::*;
use dock::{Leaf, Tile};
use paint::*;
use sheets::app_loader::{Loader, Pic};
use sheets::control_center::{self, Cc};
use sheets::*;
use stage::{Carry, Ghost, RINGS};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use window::*;
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ValidateRect,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result, w};

const MODULES: [(&str, &str, &str); 5] = [
    ("Barre des tâches", "\u{E7C4}", ""),
    ("Centre de contrôle", "\u{E9E9}", ""),
    ("Menu Démarrer", "\u{E8A9}", ""),
    ("Ajouts Windows", "\u{E734}", ""),
    ("Fenêtres", "\u{E923}", "Coins, ombres, barres de titre et disposition des fenêtres."),
];

const CC_MODULE: usize = 1;
const START_MODULE: usize = 2;
// The modules after it are announced, not built yet.
const LAUNCHER_MODULE: usize = 3;

const PAGES: [&str; 4] = ["Disposition", "Apparence", "Applications", "Comportement"];
const WIDGETS: usize = 0;
const APPARENCE: usize = 1;
const APPLICATIONS: usize = 2;
const BARRE: usize = 3;
// The control centre's, the Start menu's and the search bar's tiles live as three more sections, out of the rail.
const CC_SECT: usize = PAGES.len();
const START_SECT: usize = PAGES.len() + 1;
const LAUNCHER_SECT: usize = PAGES.len() + 2;
const SECTS: usize = PAGES.len() + 3;

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 760.0;
const TOP: f32 = 48.0;
const CAPSULE_H: f32 = 40.0;
const PAD: f32 = 16.0;
const GAP: f32 = 12.0;
const CARD_PAD: f32 = 16.0;
const RADIUS: f32 = 12.0;
const KNOB: f32 = 10.0;
const SEG_GAP: f32 = 2.0;
const FIT_GAP: f32 = 24.0;
const MIN_SIZE: (f32, f32) = (980.0, 640.0);
const DRAG_START: f32 = 4.0;

const TOGGLE: Spring = Spring { response: 0.28, damping: 0.68 };
const PILL_LEAD: Spring = Spring { response: 0.3, damping: 0.9 };
const PAGE_OUT: Spring = Spring { response: 0.16, damping: 1.0 };
const RISE: f32 = 10.0;
const THUMB: Spring = Spring { response: 0.12, damping: 1.0 };
const SCROLL: Spring = Spring { response: 0.35, damping: 1.0 };
const SQUEEZE: f32 = 0.96;
const STRETCH: f32 = 0.2;

const WM_FRAME: u32 = WM_APP;
const WM_APPS: u32 = WM_APP + 1;
const WM_BROWSE: u32 = WM_APP + 2;
const WM_IMPORT: u32 = WM_APP + 3;
const WM_MENU: u32 = WM_APP + 4;
const TIMER_CLOCK: usize = 1;
const TIMER_CARET: usize = 3;
const TIMER_PANEL: usize = 5;
const TIMER_WRITE: usize = 6;

struct State {
    cfg: Config,
    selected: Option<Item>,
    screens: Vec<Screen>,
    others: bool,
    apps: Option<Vec<crate::sys::apps::App>>,
    suggested: [Vec<usize>; 2],
    menu: Option<(&'static str, &'static str)>,
    drives: Vec<char>,
    folders: Vec<(String, String)>,
    saved: Config,
    query: String,
    cc_open: Option<Cc>,
}

struct App {
    hwnd: HWND,
    gpu: Option<Gpu>,
    overlay: HWND,
    host: HWND,
    stage_gpu: Option<Gpu>,
    thumb: Cell<desktop::Thumb>,
    picture: RefCell<Option<Option<windows::Win32::Graphics::Imaging::IWICBitmap>>>,
    photo: RefCell<Option<(usize, ID2D1Bitmap)>>,
    taskbar_created: u32,
    fonts: Fonts,
    arch: (&'static str, &'static str),
    dpi: f32,
    size: (u32, u32),
    dark: bool,
    module_w: [f32; MODULES.len()],
    module: usize,
    page: usize,
    cat: [Option<usize>; SECTS],
    split: [Option<f32>; 2 * MODULES.len()],
    grip_off: f32,
    shown: Option<Leaf>,
    trial: Option<Config>,
    hover: Option<Hit>,
    pressed: Option<Press>,
    press_at: (f32, f32),
    carry: Option<Carry>,
    mouse: Option<(f32, f32)>,
    tracking_mouse: bool,
    s: State,
    save_failed: bool,

    ticker: Option<Ticker>,
    clock: f64,
    scroll: Value,
    length: Value,
    pages: Pages,
    pill: [Value; 2],
    nav: [Value; PAGES.len()],
    dock_scroll: Value,
    mods: [Value; MODULES.len()],
    gear: Value,
    accent: [Value; 3],
    segs: Vec<(Seg, Value, Value)>,
    areas: [Value; 8],
    thumbs: Vec<(Slide, Value)>,
    warn: Value,
    ctls: Vec<(Ctl, Anim)>,
    slots: Vec<(Key, Slot)>,
    chrome: RefCell<Vec<Chrome>>,
    preview: RefCell<Preview>,
    view: Cell<(f32, f32, f32)>,
    zoom: Value,
    focus: Value,
    rings: [Value; RINGS],
    ghost: Option<Ghost>,
    gallery_scroll: Value,
    wobbles: Vec<(Item, Value)>,
    panel_open: bool,
    panel: Value,
    panel_timer: Option<bool>,
    badge: Option<Item>,
    badge_in: Value,
    blur_wall: RefCell<Option<((usize, u32, u32), ID2D1BitmapBrush1, (f32, f32))>>,
    history: Vec<Config>,
    future: Vec<Config>,
    last: Config,
    bar_in: Value,
    dialog: bool,
    dialog_in: Value,
    quitting: bool,
    closing: bool,
    edit: Option<Edit>,
    caret: bool,
    sheet_open: bool,
    sheet: Value,
    startup: bool,
    frost: Option<frost::Frost>,
    frosted: Cell<bool>,
    tag: Value,
    mini: [Value; 4],
    upright: Value,
    loader: OnceCell<Option<Loader>>,
    listing: bool,
    icons: RefCell<HashMap<String, Pic>>,
    names: RefCell<HashMap<String, Option<String>>>,
    chosen_seen: RefCell<[String; 2]>,
    list_scroll: Value,
    laid: Option<(Leaf, Layout)>,
    gone: Option<Layout>,
    prefs_laid: Option<Layout>,
    counts: [usize; SECTS],
    pending_all: usize,
    says: (String, f32),
    reset_live: bool,
    tile_dots: Vec<bool>,
    tile_says: Vec<String>,
    moved: Vec<Item>,
    arts: RefCell<Vec<(dock::Art, u32, u32, ID2D1Bitmap)>>,
    baking: Cell<bool>,
    panel_held: bool,
    caret_ticks: u8,
    folder_icons: RefCell<HashMap<(&'static str, &'static str, u32), Option<ID2D1Bitmap>>>,
    chip: RefCell<(i32, String, f32)>,
    fx: RefCell<Option<(usize, ID2D1Effect, ID2D1Effect, f32, f32)>>,
    mask: RefCell<Option<([f32; 5], ID2D1Geometry)>>,
    caps: [Value; 3],
    caption_hot: Option<usize>,
    caption_down: Option<usize>,
    cc: [Value; 3],
    cc_shift: Vec<(&'static str, D2D_RECT_F, Value, Value)>,
    cc_sel: Option<Cc>,
    cc_drag: Option<(Cc, (f32, f32), (f32, f32))>,
    row_drag: Option<(Cc, f32)>,
    size_back: Vec<f32>,
    size_again: Vec<f32>,
    size_was: f32,
    write_due: bool,
    menu_warm: bool,
    launcher_warm: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn run() -> Result<()> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let instance = GetModuleHandleW(None)?;
        let class = w!("AtelierWindow");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance.into()), PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        });
        // Pixels come only from DirectComposition.
        let (style, ex_style) = (WS_OVERLAPPEDWINDOW, WS_EX_NOREDIRECTIONBITMAP);
        let hwnd = CreateWindowExW(
            ex_style,
            class,
            w!("Atelier"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        // No caption: DWM draws no buttons of its own; the title row draws Atelier's.
        // Cloaked until placed: DWM never shows the default-sized, captioned frame it was created with.
        _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &1i32 as *const i32 as _, 4);
        let style = WINDOW_STYLE((GetWindowLongPtrW(hwnd, GWL_STYLE) & !(WS_CAPTION.0 as isize)) as u32);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style.0 as isize);
        let dark = apps_dark();
        _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &i32::from(dark) as *const i32 as _, 4);
        _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_MAINWINDOW as *const _ as _, 4);
        _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
        _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });

        let dpi = GetDpiForWindow(hwnd);
        let px = |dips: f32| (dips * dpi as f32 / 96.0) as i32;
        let mut frame = RECT { right: px(WIDTH), bottom: px(HEIGHT), ..Default::default() };
        AdjustWindowRectExForDpi(&mut frame, style, false, ex_style, dpi)?;
        // No caption: the window's top is the client area's.
        frame.top = 0;
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
        let work = mi.rcWork;
        let fw = (frame.right - frame.left).min(work.right - work.left - px(FIT_GAP));
        let fh = (frame.bottom - frame.top).min(work.bottom - work.top - px(FIT_GAP));
        let (x, y) = (work.left + (work.right - work.left - fw) / 2, work.top + (work.bottom - work.top - fh) / 2);
        SetWindowPos(hwnd, None, x, y, fw, fh, SWP_NOZORDER | SWP_FRAMECHANGED)?;
        _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &0i32 as *const i32 as _, 4);

        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client)?;
        let cfg = config::load();
        let screens = screens::list();
        let icon_dpi = screens.iter().map(|s| s.dpi).max().unwrap_or(dpi).max(dpi);
        let icon_px = (28.0 * icon_dpi as f32 / 96.0).ceil() as u32;
        let mut preview = Preview::new(&cfg, icon_px);
        preview.set_edge(cfg.edge);
        preview.set_config(&cfg, false);
        let fonts = Fonts::new()?;
        let module_w = std::array::from_fn(|i| fonts.width(t(MODULES[i].0), &fonts.strong_sm));
        let (host, overlay) = desktop::layers(hwnd, instance.into());
        let mut app = App {
            hwnd,
            gpu: None,
            overlay,
            host,
            stage_gpu: None,
            thumb: Cell::new(Default::default()),
            picture: RefCell::new(None),
            photo: RefCell::new(None),
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            fonts,
            arch: side_panel::arch_label(),
            dpi: dpi as f32,
            size: (client.right as u32, client.bottom as u32),
            dark,
            module_w,
            module: 0,
            page: WIDGETS,
            cat: [None, Some(0), Some(0), Some(0), Some(1), Some(0), Some(0)],
            split: [None; 2 * MODULES.len()],
            grip_off: 0.0,
            shown: None,
            trial: None,
            hover: None,
            pressed: None,
            press_at: (0.0, 0.0),
            carry: None,
            mouse: None,
            tracking_mouse: false,
            last: cfg.clone(),
            s: State {
                saved: cfg.clone(),
                cfg,
                selected: None,
                screens,
                others: false,
                apps: None,
                suggested: [Vec::new(), Vec::new()],
                menu: None,
                drives: options::drives(),
                folders: items::pinned(),
                query: String::new(),
                cc_open: None,
            },
            save_failed: false,

            ticker: Ticker::new(hwnd, WM_FRAME),
            clock: 0.0,
            scroll: Value::dip(0.0, SCROLL),
            length: Value::dip(0.0, SCROLL),
            pages: Pages::new(),
            pill: [Value::dip(0.0, Spring::LAYOUT); 2],
            nav: [Value::new(0.0, Spring::FADE); PAGES.len()],
            dock_scroll: Value::dip(0.0, SCROLL),
            mods: [Value::new(0.0, Spring::FADE); MODULES.len()],
            gear: Value::new(0.0, Spring::FADE),
            accent: [Value::new(0.0, Spring::FADE); 3],
            segs: Vec::new(),
            areas: [Value::dip(0.0, Spring::LAYOUT); 8],
            thumbs: Vec::new(),
            warn: Value::new(0.0, Spring::FADE),
            ctls: Vec::new(),
            slots: Vec::new(),
            chrome: RefCell::new(Vec::new()),
            preview: RefCell::new(preview),
            view: Cell::new((0.0, 0.0, 1.0)),
            zoom: Value::precise(1.0, Spring::LAYOUT, 1e-5),
            focus: Value::dip(0.0, Spring::LAYOUT),
            rings: [Value::new(0.0, Spring::HOVER); RINGS],
            ghost: None,
            gallery_scroll: Value::dip(0.0, SCROLL),
            wobbles: Vec::new(),
            panel_open: false,
            panel: Value::new(0.0, library::SLIDE),
            panel_timer: None,
            badge: None,
            badge_in: Value::new(0.0, Spring::APPEAR),
            blur_wall: RefCell::new(None),
            history: Vec::new(),
            future: Vec::new(),
            bar_in: Value::new(0.0, Spring::APPEAR),
            dialog: false,
            quitting: false,
            dialog_in: Value::new(0.0, Spring::FADE),
            closing: false,
            edit: None,
            caret: false,
            sheet_open: false,
            sheet: Value::new(0.0, side_panel::SHEET),
            startup: side_panel::starts_with_windows(),
            frost: if overlay.is_invalid() { None } else { frost::Frost::new(overlay) },
            frosted: Cell::new(false),
            tag: Value::new(0.0, Spring::FADE),
            mini: [Value::dip(0.0, behaviour::MINI); 4],
            upright: Value::new(0.0, behaviour::MINI),
            loader: OnceCell::new(),
            listing: false,
            icons: RefCell::new(HashMap::new()),
            names: RefCell::new(HashMap::new()),
            chosen_seen: RefCell::new([String::new(), String::new()]),
            list_scroll: Value::dip(0.0, SCROLL),
            laid: None,
            gone: None,
            prefs_laid: None,
            counts: [0; SECTS],
            pending_all: 0,
            says: (String::new(), 0.0),
            reset_live: false,
            tile_dots: Vec::new(),
            tile_says: Vec::new(),
            moved: Vec::new(),
            arts: RefCell::new(Vec::new()),
            baking: Cell::new(false),
            panel_held: false,
            caret_ticks: 0,
            folder_icons: RefCell::new(HashMap::new()),
            chip: RefCell::new((-1, String::new(), 0.0)),
            fx: RefCell::new(None),
            mask: RefCell::new(None),
            caps: [Value::new(0.0, Spring::FADE); 3],
            caption_hot: None,
            caption_down: None,
            cc: [Value::dip(0.0, Spring::LAYOUT), Value::dip(0.0, Spring::LAYOUT), Value::new(1.0, Spring::LAYOUT)],
            cc_shift: Vec::new(),
            cc_sel: None,
            cc_drag: None,
            row_drag: None,
            size_back: Vec::new(),
            size_again: Vec::new(),
            size_was: 1.0,
            write_due: false,
            menu_warm: false,
            launcher_warm: false,
        };
        app.sync();
        app.land();
        app.clock_timer();
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        _ = ShowWindow(hwnd, SW_SHOW);
        with_app(|app| {
            app.place_layers();
            app.show_layers(true);
            app.invalidate();
        });

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
