//! Window previews: live thumbnails of an app's windows.

use super::*;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::IsIconic;

use crate::sys::Icon;
use crate::sys::tasks::{self, AppEntry};

pub const PAD: f32 = 6.0;
pub const GAP: f32 = 4.0;
pub const CARD_W: f32 = 216.0;
pub const TITLE_H: f32 = 30.0;
pub const THUMB_W: f32 = 200.0;
pub const THUMB_H: f32 = 112.0;
const CARD_H: f32 = TITLE_H + THUMB_H + 10.0;
const MAX_CARDS: usize = 6;

pub fn fit(width: f32) -> usize {
    (((width - 2.0 * PAD + GAP) / (CARD_W + GAP)).floor() as usize).clamp(1, MAX_CARDS)
}

pub struct Card {
    pub hwnd: isize,
    pub title: String,
    pub rect: D2D_RECT_F,
    pub close: D2D_RECT_F,
    pub thumb: Option<D2D_RECT_F>,
    id: isize,
}

pub struct Peek {
    pub key: String,
    pub icon: Option<Rc<Icon>>,
    pub cards: Vec<Card>,
    pub hover: Option<usize>,
    pub close_hover: bool,
    windows: Vec<isize>,
    max: usize,
}

impl Peek {
    pub fn new(app: &AppEntry, max: usize) -> Peek {
        let max = max.clamp(1, MAX_CARDS);
        let windows: Vec<isize> = app.windows.iter().copied().take(max).collect();
        let cards = windows
            .iter()
            .enumerate()
            .map(|(i, &hwnd)| {
                let x = PAD + i as f32 * (CARD_W + GAP);
                let rect = D2D_RECT_F { left: x, top: PAD, right: x + CARD_W, bottom: PAD + CARD_H };
                let close = D2D_RECT_F { left: rect.right - 30.0, top: rect.top + 3.0, right: rect.right - 6.0, bottom: rect.top + 27.0 };
                Card { hwnd, title: tasks::window_title(hwnd), rect, close, thumb: None, id: 0 }
            })
            .collect();
        Peek { key: app.key.clone(), icon: app.icon.clone(), cards, hover: None, close_hover: false, windows, max }
    }

    pub fn matches(&self, app: &AppEntry) -> bool {
        self.key == app.key && app.windows.iter().copied().take(self.max).eq(self.windows.iter().copied())
    }

    pub fn remove(&mut self, i: usize) {
        self.detach();
        if i < self.cards.len() {
            self.cards.remove(i);
            self.windows.remove(i);
        }
        for (k, c) in self.cards.iter_mut().enumerate() {
            let x = PAD + k as f32 * (CARD_W + GAP);
            c.rect = D2D_RECT_F { left: x, top: PAD, right: x + CARD_W, bottom: PAD + CARD_H };
            c.close = D2D_RECT_F { left: c.rect.right - 30.0, top: c.rect.top + 3.0, right: c.rect.right - 6.0, bottom: c.rect.top + 27.0 };
            c.thumb = None;
        }
        self.hover = None;
    }

    pub fn size(&self) -> (f32, f32) {
        let n = self.cards.len().max(1) as f32;
        (2.0 * PAD + n * CARD_W + (n - 1.0) * GAP, 2.0 * PAD + CARD_H)
    }

    pub fn attach(&mut self, dest: HWND, scale: f32, opacity: f32) {
        for c in &mut self.cards {
            let Ok(id) = (unsafe { DwmRegisterThumbnail(dest, HWND(c.hwnd as _)) }) else { continue };
            c.id = id;
            let source = unsafe { DwmQueryThumbnailSourceSize(id) }.unwrap_or_default();
            let minimized = unsafe { IsIconic(HWND(c.hwnd as _)) }.as_bool();
            if source.cx <= 0 || source.cy <= 0 || (minimized && source.cx < 200) {
                continue;
            }
            let fit = (THUMB_W / source.cx as f32).min(THUMB_H / source.cy as f32);
            let (w, h) = (source.cx as f32 * fit, source.cy as f32 * fit);
            let x = c.rect.left + (CARD_W - w) / 2.0;
            let y = c.rect.top + TITLE_H + (THUMB_H - h) / 2.0;
            let r = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
            let px = |v: f32| (v * scale).round() as i32;
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: px(r.left), top: px(r.top), right: px(r.right), bottom: px(r.bottom) },
                opacity: alpha(opacity),
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            if unsafe { DwmUpdateThumbnailProperties(id, &props) }.is_ok() {
                c.thumb = Some(r);
            }
        }
    }

    pub fn set_opacity(&self, opacity: f32) {
        let props = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: alpha(opacity), ..Default::default() };
        for c in self.cards.iter().filter(|c| c.thumb.is_some()) {
            let _ = unsafe { DwmUpdateThumbnailProperties(c.id, &props) };
        }
    }

    pub fn detach(&mut self) {
        for c in &mut self.cards {
            if c.id != 0 {
                let _ = unsafe { DwmUnregisterThumbnail(c.id) };
                c.id = 0;
            }
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<(usize, bool)> {
        let inside = |r: &D2D_RECT_F| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        self.cards.iter().position(|c| inside(&c.rect)).map(|i| (i, inside(&self.cards[i].close)))
    }
}

fn alpha(opacity: f32) -> u8 {
    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Drop for Peek {
    fn drop(&mut self) {
        self.detach();
    }
}

impl Bar {
    pub(in crate::bar) fn open_peek(&mut self, i: usize) {
        let Some(app) = self.list.apps.get(i) else { return };
        if app.windows.is_empty() || self.menu.is_some() || self.center.is_some() || self.start.is_some() || self.pin_drag.is_some() {
            return;
        }
        if self.peek.as_ref().is_some_and(|p| p.matches(app)) {
            return;
        }
        let fit = peek::fit(self.popup_room());
        let mut p = Peek::new(app, fit);
        self.hide_tip();
        let (w, h) = p.size();
        let rect = self.popup_rect(self.hit_center(Hit::App(i)), w, h);
        let s = self.scale();
        let warm = self.peek.is_some();
        self.peek = None;
        self.peek_out = None;
        self.preview.show(rect, 14.0 * s, s, self.place.edge);
        if warm {
            self.thumbs.snap(1.0);
        } else {
            self.thumbs.snap(0.0);
            self.thumbs.set(1.0);
            self.kick();
        }
        p.attach(self.preview.hwnd, s, self.thumbs.get());
        self.peek = Some(p);
        self.draw_peek();
        self.outside_ms = 0;
        unsafe { SetTimer(Some(self.hwnd), TIMER_WATCH, WATCH_MS, None) };
    }

    pub(in crate::bar) fn draw_peek(&mut self) {
        let (painter, peek) = (&mut self.painter, &self.peek);
        if let Some(p) = peek {
            self.preview.draw(self.place.dpi, |ctx| painter.paint_preview(ctx, p));
        }
    }

    pub(in crate::bar) fn close_peek(&mut self) {
        unsafe {
            _ = KillTimer(Some(self.hwnd), TIMER_WATCH);
            _ = KillTimer(Some(self.hwnd), TIMER_PEEK);
        }
        if let Some(p) = self.peek.take() {
            self.peek_out = Some(p);
            self.thumbs.set(0.0);
            self.kick();
            self.update_shown(true);
        }
        self.preview.hide();
    }

    pub(in crate::bar) fn watch(&mut self) {
        let mut pt = POINT::default();
        unsafe { _ = GetCursorPos(&mut pt) };
        let key = self.peek.as_ref().map(|p| p.key.clone());
        let icon = key.and_then(|k| self.list.apps.iter().position(|a| a.key == k)).and_then(|i| self.hit_rect(Hit::App(i))).map(|r| {
            let (mut r, p) = (self.to_screen(r), self.preview.rect);
            match self.place.edge {
                Edge::Bottom => r.top = p.bottom,
                Edge::Top => r.bottom = p.top,
                Edge::Left => r.right = p.left,
                Edge::Right => r.left = p.right,
            }
            r
        });
        let over = self.preview.contains(pt.x, pt.y) || icon.is_some_and(|r| inside(&r, pt.x, pt.y));
        self.outside_ms = if over { 0 } else { self.outside_ms + WATCH_MS };
        if self.outside_ms >= PEEK_LINGER {
            self.close_peek();
        }
    }

    pub(in crate::bar) fn handle_preview(&mut self, msg: u32, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
                if !self.peek_tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.preview.hwnd,
                        dwHoverTime: 0,
                    };
                    self.peek_tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
                }
                let (x, y) = self.preview.dips(lp);
                let Some(p) = &mut self.peek else { return Some(LRESULT(0)) };
                let (hover, close) = p.hit(x, y).map_or((None, false), |(i, c)| (Some(i), c));
                if (hover, close) != (p.hover, p.close_hover) {
                    (p.hover, p.close_hover) = (hover, close);
                    self.draw_peek();
                }
            }
            WM_MOUSELEAVE => {
                self.peek_tracking = false;
                if let Some(p) = &mut self.peek {
                    p.hover = None;
                    p.close_hover = false;
                    self.draw_peek();
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = self.preview.dips(lp);
                let Some(p) = &mut self.peek else { return Some(LRESULT(0)) };
                let Some((i, close)) = p.hit(x, y) else { return Some(LRESULT(0)) };
                let hwnd = p.cards[i].hwnd;
                if close {
                    tasks::close_window(hwnd);
                    p.remove(i);
                    if p.cards.is_empty() {
                        self.close_peek();
                    } else {
                        let (w, h) = p.size();
                        let key = p.key.clone();
                        let center = self.list.apps.iter().position(|a| a.key == key).map_or(0.0, |i| self.hit_center(Hit::App(i)));
                        let rect = self.popup_rect(center, w, h);
                        let s = self.scale();
                        self.preview.show(rect, 14.0 * s, s, self.place.edge);
                        let a = self.thumbs.get();
                        if let Some(p) = &mut self.peek {
                            p.attach(self.preview.hwnd, s, a);
                        }
                        self.draw_peek();
                    }
                } else {
                    self.close_peek();
                    tasks::focus_window(hwnd);
                }
            }
            WM_RBUTTONUP => {
                self.close_peek();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
