//! The first-install window: its Win32 side, its input, and the install itself off the UI thread.

use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, IDC_ARROW, LoadCursorW, LoadIconW, MSG,
    PostMessageW, PostQuitMessage, RegisterClassExW, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow,
    TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETTINGCHANGE, WNDCLASSEXW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::install;
use crate::paint::{Hit, Look, Paint, W, caption};
use crate::text::text;

const DONE: u32 = WM_APP;
const WM_MOUSELEAVE: u32 = 0x02A3;

struct Setup {
    hwnd: HWND,
    dpi: u32,
    paint: Paint,
    look: Look,
    exe: PathBuf,
    image: &'static [u8],
    worker: Option<JoinHandle<io::Result<()>>>,
}

thread_local! {
    static SETUP: RefCell<Option<Setup>> = const { RefCell::new(None) };
}

pub fn run(exe: PathBuf, image: &'static [u8]) -> windows::core::Result<()> {
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("AtelierSetup");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance.into()), PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        });
        let title = HSTRING::from(text().window);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            &title,
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let paint = Paint::new()?;
        let dpi = GetDpiForWindow(hwnd);
        theme(hwnd, paint.dark);

        let px = |dips: f32| (dips * dpi as f32 / 96.0).round() as i32;
        let mut frame = RECT { right: px(W), bottom: px(paint.height), ..Default::default() };
        AdjustWindowRectExForDpi(&mut frame, style, false, WINDOW_EX_STYLE::default(), dpi)?;
        let (fw, fh) = (frame.right - frame.left, frame.bottom - frame.top);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
        let work = mi.rcWork;
        let (x, y) = (work.left + (work.right - work.left - fw) / 2, work.top + (work.bottom - work.top - fh) / 2);
        SetWindowPos(hwnd, None, x, y, fw, fh, SWP_NOZORDER | SWP_NOACTIVATE)?;

        let look = Look { startup: true, ..Default::default() };
        SETUP.with(|s| *s.borrow_mut() = Some(Setup { hwnd, dpi, paint, look, exe, image, worker: None }));
        _ = ShowWindow(hwnd, SW_SHOW);
        _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn theme(hwnd: HWND, dark: bool) {
    let (dark, colour) = (i32::from(dark), caption(dark));
    unsafe {
        _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
        _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&raw const colour).cast(), 4);
    }
}

// A message sent while the state is borrowed (from a message box, DestroyWindow, SetWindowPos) gets the default handling.
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = SETUP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut s| s.as_mut().and_then(|s| s.message(msg, wp, lp))));
    handled.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
}

impl Setup {
    fn message(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_PAINT => {
                self.paint.draw(self.hwnd, self.dpi, &self.look);
                unsafe { _ = ValidateRect(Some(self.hwnd), None) };
            }
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => {
                let hover = self.hit(lp);
                if hover != self.look.hover {
                    self.look.hover = hover;
                    self.redraw();
                }
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                unsafe { _ = TrackMouseEvent(&mut track) };
            }
            WM_MOUSELEAVE => {
                self.look.hover = None;
                self.redraw();
            }
            WM_LBUTTONDOWN => {
                self.look.pressed = self.hit(lp);
                unsafe { SetCapture(self.hwnd) };
                self.redraw();
            }
            WM_LBUTTONUP => {
                let hit = self.hit(lp);
                let pressed = self.look.pressed.take();
                unsafe { _ = ReleaseCapture() };
                if let (Some(hit), true) = (hit, hit == pressed) {
                    self.act(hit);
                }
                self.redraw();
            }
            WM_KEYDOWN if lp.0 & (1 << 30) != 0 => {} // auto-repeat
            WM_KEYDOWN => match u16::try_from(wp.0).unwrap_or(0) {
                k if k == VK_RETURN.0 => self.act(Hit::Install),
                k if k == VK_ESCAPE.0 => self.act(Hit::Cancel),
                k if k == VK_SPACE.0 => self.act(Hit::Startup),
                _ => return None,
            },
            WM_SETTINGCHANGE => {
                self.paint.retheme();
                theme(self.hwnd, self.paint.dark);
                self.redraw();
                return None;
            }
            WM_DPICHANGED => {
                self.dpi = (wp.0 & 0xFFFF) as u32;
                self.paint.set_dpi(self.dpi);
                let r = unsafe { &*(lp.0 as *const RECT) };
                unsafe {
                    _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE)
                };
                self.redraw();
            }
            DONE => self.finish(),
            WM_CLOSE if self.look.busy => {}
            WM_CLOSE => self.close(),
            WM_DESTROY => unsafe { PostQuitMessage(0) },
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn hit(&self, lp: LPARAM) -> Option<Hit> {
        let scale = self.dpi as f32 / 96.0;
        let (x, y) = ((lp.0 & 0xFFFF) as i16 as f32 / scale, ((lp.0 >> 16) & 0xFFFF) as i16 as f32 / scale);
        if self.look.busy { None } else { self.paint.hit(x, y) }
    }

    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn act(&mut self, hit: Hit) {
        if self.look.busy {
            return;
        }
        match hit {
            Hit::Startup => self.look.startup = !self.look.startup,
            Hit::Cancel => self.close(),
            Hit::Install => {
                self.look.busy = true;
                let (exe, image, startup) = (self.exe.clone(), self.image, self.look.startup);
                let hwnd = self.hwnd.0 as isize;
                self.worker = Some(thread::spawn(move || {
                    let result = install::install(&exe, image, startup);
                    unsafe { _ = PostMessageW(Some(HWND(hwnd as _)), DONE, WPARAM(0), LPARAM(0)) };
                    result
                }));
            }
        }
        self.redraw();
    }

    fn finish(&mut self) {
        let result = self.worker.take().map_or(Ok(()), |w| w.join().unwrap_or_else(|_| Err(io::Error::other("?"))));
        match result.and_then(|()| install::open(&self.exe)) {
            Ok(()) => self.close(),
            Err(e) => {
                self.look.busy = false;
                self.redraw();
                crate::fail(Some(self.hwnd), &e);
            }
        }
    }

    fn close(&self) {
        unsafe {
            _ = DestroyWindow(self.hwnd);
            PostQuitMessage(0);
        }
    }
}
