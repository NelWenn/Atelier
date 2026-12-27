//! The background apps: a small glass grid of their notification-area icons, opened by the Contrôles chevron.

use super::*;
use crate::sys::tray::{self, Click};

pub const CELL: f32 = 40.0;
pub const PAD: f32 = 8.0;
const COLUMNS: usize = 5;

pub struct TrayMenu {
    pub hover: Option<usize>,
    pub tracking: bool,
}

pub fn columns(n: usize) -> usize {
    n.clamp(1, COLUMNS)
}

pub fn size(n: usize) -> (f32, f32) {
    let cols = columns(n);
    (cols as f32 * CELL + 2.0 * PAD, n.div_ceil(cols).max(1) as f32 * CELL + 2.0 * PAD)
}

pub fn cell(i: usize, n: usize) -> D2D_RECT_F {
    let cols = columns(n);
    let (x, y) = (PAD + (i % cols) as f32 * CELL, PAD + (i / cols) as f32 * CELL);
    D2D_RECT_F { left: x, top: y, right: x + CELL, bottom: y + CELL }
}

impl Bar {
    // Without a host or icons, Windows' own hidden icons, as before.
    pub(in crate::bar) fn open_tray_menu(&mut self) {
        if self.tray_icons.is_empty() {
            shell::open_tray_overflow();
            return;
        }
        self.close_menu();
        self.close_panels();
        self.hide_tip();
        self.close_peek();
        self.tray_menu = Some(TrayMenu { hover: None, tracking: false });
        self.menu_win.set_glass(true);
        self.show_tray_menu();
    }

    pub(in crate::bar) fn show_tray_menu(&mut self) {
        if self.tray_menu.is_none() {
            return;
        }
        if self.tray_icons.is_empty() {
            self.close_menu();
            return;
        }
        let (w, h) = size(self.tray_icons.len());
        let rect = self.popup_rect(self.hit_center(Hit::Tray), w, h);
        let s = self.scale();
        self.menu_win.show(rect, 14.0 * s, s, self.place.edge);
        self.draw_tray_menu();
    }

    pub(in crate::bar) fn draw_tray_menu(&mut self) {
        let (painter, menu, icons) = (&mut self.painter, &self.tray_menu, &self.tray_icons);
        if let Some(m) = menu {
            self.menu_win.draw(self.place.dpi, |ctx| painter.paint_tray(ctx, icons, m.hover));
        }
    }

    pub(in crate::bar) fn handle_tray_menu(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let n = self.tray_icons.len();
        let at = |x: f32, y: f32| (0..n).find(|&i| within(Some(cell(i, n)), Some((x, y))));
        match msg {
            WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => {
                self.close_menu();
            }
            WM_MOUSEMOVE => {
                let (x, y) = self.menu_win.dips(lp);
                let hover = at(x, y);
                let Some(m) = &mut self.tray_menu else { return Some(LRESULT(0)) };
                if !m.tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.menu_win.hwnd,
                        dwHoverTime: 0,
                    };
                    m.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
                }
                if hover != m.hover {
                    m.hover = hover;
                    let tip = hover.and_then(|i| {
                        let text = self.tray_icons.get(i)?.tip.clone();
                        (!text.is_empty()).then(|| (text, self.popup_cell(&self.menu_win, cell(i, n))))
                    });
                    self.want_tip(tip);
                    self.draw_tray_menu();
                }
            }
            WM_MOUSELEAVE => {
                if let Some(m) = &mut self.tray_menu {
                    (m.tracking, m.hover) = (false, None);
                }
                self.want_tip(None);
                self.draw_tray_menu();
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let (x, y) = self.menu_win.dips(lp);
                if let Some(key) = at(x, y).and_then(|i| self.tray_icons.get(i)).map(|t| t.key.clone()) {
                    let how = if msg == WM_LBUTTONUP { Click::Left } else { Click::Right };
                    self.want_tip(None);
                    tray::click(&key, how, cursor());
                }
            }
            WM_KEYDOWN if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE => {
                self.close_menu();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    // A cell of a popup, in screen pixels.
    pub(in crate::bar) fn popup_cell(&self, win: &Popup, r: D2D_RECT_F) -> RECT {
        let s = win.zoom();
        let px = |v: f32| (v * s).round() as i32;
        RECT {
            left: win.rect.left + px(r.left),
            top: win.rect.top + px(r.top),
            right: win.rect.left + px(r.right),
            bottom: win.rect.top + px(r.bottom),
        }
    }

    // A tooltip for a popup's control, after the usual hover delay (at once while tooltips are warm).
    pub(in crate::bar) fn want_tip(&mut self, tip: Option<(String, RECT)>) {
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_POPUP_TIP) };
        let Some(tip) = tip else {
            if self.pending_tip.take().is_some() || self.tip.shown {
                self.hide_tip();
            }
            return;
        };
        let warm = self.tip.shown || self.tip_left.is_some_and(|t| t.elapsed().as_millis() < TIP_WARM_MS);
        self.pending_tip = Some(tip);
        if warm {
            self.show_pending_tip();
        } else {
            unsafe { SetTimer(Some(self.hwnd), TIMER_POPUP_TIP, TIP_DELAY, None) };
        }
    }

    pub(in crate::bar) fn show_pending_tip(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_POPUP_TIP) };
        let Some((text, at)) = self.pending_tip.take() else { return };
        let s = self.scale();
        let (w, h) = (((self.painter.measure(&text, false) + 24.0).max(40.0) * s).round() as i32, (TIP_H * s).round() as i32);
        let gap = (6.0 * s) as i32;
        let m = &self.place.monitor;
        let x = ((at.left + at.right) / 2 - w / 2).clamp(m.left + gap, (m.right - gap - w).max(m.left));
        // Above the control, or below it when the bar is at the top.
        let y = if self.place.edge == Edge::Top { at.bottom + gap } else { at.top - gap - h };
        let rect = RECT { left: x, top: y, right: x + w, bottom: y + h };
        self.tip.show(rect, 8.0 * s, s, self.place.edge);
        let (painter, tw) = (&mut self.painter, w as f32 / s);
        self.tip.draw(self.place.dpi, |ctx| painter.paint_tooltip(ctx, &text, tw));
    }
}

fn cursor() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe { _ = GetCursorPos(&mut pt) };
    (pt.x, pt.y)
}
