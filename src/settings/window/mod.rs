//! The window procedure: frame, title-row hit testing, window menu, modal dialogs.

pub(crate) mod desktop;
pub(crate) mod files;
pub(crate) mod frost;
mod messages;
mod redraw;
mod title;

use super::*;

pub(crate) fn frame_px(hwnd: HWND) -> i32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    unsafe { GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) }
}

pub(crate) fn client_point(hwnd: HWND, lp: LPARAM) -> POINT {
    let mut at = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
    unsafe { _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut at) };
    at
}

fn system_menu(hwnd: HWND, at: POINT) {
    unsafe {
        let menu = GetSystemMenu(hwnd, false);
        if menu.is_invalid() {
            return;
        }
        let zoomed = IsZoomed(hwnd).as_bool();
        for (cmd, off) in
            [(SC_RESTORE, !zoomed), (SC_MOVE, zoomed), (SC_SIZE, zoomed), (SC_MAXIMIZE, zoomed), (SC_MINIMIZE, false), (SC_CLOSE, false)]
        {
            _ = EnableMenuItem(menu, cmd, MF_BYCOMMAND | if off { MF_GRAYED } else { MF_ENABLED });
        }
        _ = SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, None, hwnd, None);
        if cmd.0 != 0 {
            _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(cmd.0 as usize), LPARAM(0));
        }
    }
}

pub(crate) extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // No caption: the client area starts at the window's top (maximized, below the screen edge).
        WM_NCCALCSIZE if wp.0 != 0 => unsafe {
            let params = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
            let top = params.rgrc[0].top;
            let r = DefWindowProcW(hwnd, msg, wp, lp);
            params.rgrc[0].top = top + if IsZoomed(hwnd).as_bool() { frame_px(hwnd) } else { 0 };
            return r;
        },
        WM_NCHITTEST => {
            let hit = unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
            if hit.0 != HTCLIENT as isize {
                return hit;
            }
            let at = client_point(hwnd, lp);
            if !unsafe { IsZoomed(hwnd) }.as_bool() && at.y < frame_px(hwnd) {
                return LRESULT(HTTOP as isize);
            }
            // The window buttons answer as Windows' own, so Snap layouts open over maximize.
            return match with_app(|app| (app.caption_at(at), app.frame_at(at))) {
                Some((Some(i), _)) => LRESULT([HTMINBUTTON, HTMAXBUTTON, HTCLOSE][i] as isize),
                Some((None, true)) => LRESULT(HTCAPTION as isize),
                _ => hit,
            };
        }
        // Without a caption, the window menu is shown here: Alt+Space, a right click on the title row.
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_KEYMENU as usize && lp.0 == ' ' as isize => {
            let k = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
            let mut at = POINT { x: (PAD * k) as i32, y: (TOP * k) as i32 };
            unsafe { _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut at) };
            system_menu(hwnd, at);
            return LRESULT(0);
        }
        WM_NCRBUTTONUP if wp.0 == HTCAPTION as usize => {
            system_menu(hwnd, POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 });
            return LRESULT(0);
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            with_app(|app| {
                app.dpi = (wp.0 & 0xFFFF) as f32;
                app.lose_gpu();
                app.icons.get_mut().clear();
                app.invalidate();
            });
            let r = unsafe { *(lp.0 as *const RECT) };
            unsafe { _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
            return LRESULT(0);
        }
        // Modal dialogs run with the app unborrowed, so the window keeps painting.
        WM_BROWSE => {
            let role = if wp.0 == Role::FileManager as usize { Role::FileManager } else { Role::TaskManager };
            if let Some(path) = files::browse(hwnd, files::APPS) {
                with_app(|app| {
                    app.choose(role, path);
                    app.changed();
                });
            }
            return LRESULT(0);
        }
        WM_IMPORT => {
            if let Some(path) = files::import_picture(hwnd) {
                with_app(|app| {
                    app.start_picture(path);
                    app.changed();
                });
            }
            return LRESULT(0);
        }
        _ => {}
    }
    with_app(|app| app.handle(msg, wp, lp)).flatten().unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
}

impl App {
    pub(crate) fn dims(&self) -> (f32, f32) {
        (self.size.0 as f32 * 96.0 / self.dpi, self.size.1 as f32 * 96.0 / self.dpi)
    }

    pub(crate) fn dips(&self, lp: LPARAM) -> (f32, f32) {
        let scale = 96.0 / self.dpi;
        ((lp.0 & 0xFFFF) as i16 as f32 * scale, ((lp.0 >> 16) & 0xFFFF) as i16 as f32 * scale)
    }

    pub(crate) fn invalidate(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) };
    }
}
