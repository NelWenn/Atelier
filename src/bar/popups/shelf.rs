//! A pinned folder's popup: its items in a fan or a grid.

use super::*;
use windows::Foundation::Numerics::Vector2;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

use crate::motion::{Spring, Value};
use crate::sys::config::Edge;
use crate::sys::pins::FolderItem;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Stack,
    Grid,
}

pub const ROW: f32 = 46.0;
pub const STACK_W: f32 = 360.0;
pub const SIDE_W: f32 = 250.0;
pub const CELL: f32 = 84.0;
pub const TITLE_H: f32 = 34.0;
pub const FOOT_H: f32 = 40.0;
pub const GRID_PAD: f32 = 10.0;
pub const ICON: f32 = 36.0;

pub struct Placed {
    pub c: Vector2,
    pub k: f32,
    pub scale: f32,
    pub lean: f32,
    pub label_left: bool,
}

pub struct Shelf {
    pub lnk: String,
    pub name: String,
    pub mode: Mode,
    pub edge: Edge,
    pub items: Vec<FolderItem>,
    pub bitmaps: Vec<Option<ID2D1Bitmap>>,
    pub open: Value,
    pub hover: Option<usize>,
}

impl Shelf {
    pub fn new(lnk: String, name: String, mode: Mode, edge: Edge, items: Vec<FolderItem>) -> Shelf {
        let mut open = Value::new(0.0, Spring::LAYOUT);
        open.set(1.0);
        Shelf { lnk, name, mode, edge, bitmaps: Vec::new(), items, open, hover: None }
    }

    fn columns(&self) -> usize {
        self.items.len().clamp(1, 5)
    }

    fn sideways(&self) -> bool {
        self.edge.vertical()
    }

    pub fn size(&self) -> (f32, f32) {
        match self.mode {
            Mode::Stack => (if self.sideways() { SIDE_W } else { STACK_W }, (self.items.len() + 1) as f32 * ROW + 8.0),
            Mode::Grid => {
                let rows = self.items.len().div_ceil(self.columns()).max(1);
                (self.columns().max(3) as f32 * CELL + 2.0 * GRID_PAD, TITLE_H + rows as f32 * CELL + FOOT_H + GRID_PAD)
            }
        }
    }

    pub fn rects(&self) -> Vec<D2D_RECT_F> {
        let (w, h) = self.size();
        let n = self.items.len();
        let rect = |l: f32, t: f32, w: f32, h: f32| D2D_RECT_F { left: l, top: t, right: l + w, bottom: t + h };
        match self.mode {
            Mode::Stack => {
                let down = self.edge != Edge::Bottom;
                (0..=n)
                    .map(|i| if down { rect(0.0, 4.0 + i as f32 * ROW, w, ROW) } else { rect(0.0, h - 4.0 - (i + 1) as f32 * ROW, w, ROW) })
                    .collect()
            }
            Mode::Grid => {
                let (cols, x0) = (self.columns(), (w - self.columns() as f32 * CELL) / 2.0);
                let mut out: Vec<D2D_RECT_F> =
                    (0..n).map(|i| rect(x0 + (i % cols) as f32 * CELL, TITLE_H + (i / cols) as f32 * CELL, CELL, CELL)).collect();
                out.push(rect(GRID_PAD, h - FOOT_H - GRID_PAD / 2.0, w - 2.0 * GRID_PAD, FOOT_H - 4.0));
                out
            }
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let inside = |r: &D2D_RECT_F| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        match self.mode {
            Mode::Grid => self.rects().iter().position(inside),
            Mode::Stack => (0..=self.items.len()).find(|&i| {
                let p = self.place(i);
                p.k > 0.5 && inside(&D2D_RECT_F { left: 0.0, top: p.c.y - ROW / 2.0, right: self.size().0, bottom: p.c.y + ROW / 2.0 })
            }),
        }
    }

    pub fn place(&self, i: usize) -> Placed {
        let (w, h) = self.size();
        let n = (self.items.len() + 1) as f32;
        let k = self.reveal(i);
        let ease = 1.0 - (1.0 - k) * (1.0 - k);
        let f = i as f32 / n;
        let r = self.rects().get(i).copied().unwrap_or_default();
        let cy = (r.top + r.bottom) / 2.0;
        let scale = 0.6 + 0.4 * ease;
        match self.edge {
            Edge::Bottom | Edge::Top => {
                let from = if self.edge == Edge::Top { 0.0 } else { h };
                Placed {
                    c: Vector2::new(w / 2.0 + 14.0 * f * f * ease, from + (cy - from) * ease),
                    k,
                    scale,
                    lean: -5.0 * f * ease,
                    label_left: true,
                }
            }
            Edge::Left | Edge::Right => {
                let left = self.edge == Edge::Left;
                let (from, rest) = if left { (0.0, ICON / 2.0 + 12.0) } else { (w, w - ICON / 2.0 - 12.0) };
                Placed { c: Vector2::new(from + (rest - from) * ease, cy), k, scale, lean: 0.0, label_left: !left }
            }
        }
    }

    pub fn reveal(&self, i: usize) -> f32 {
        let n = (self.items.len() + 1) as f32;
        (self.open.get() * 1.5 - 0.5 * i as f32 / n).clamp(0.0, 1.0)
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.open.step(dt)
    }
}

impl Bar {
    pub(in crate::bar) fn open_shelf(&mut self, lnk: String, name: String, mode: shelf::Mode) {
        let open = self.shelf.as_ref().map(|s| s.lnk.as_str()).or(self.shelf_wanted.as_ref().map(|w| w.0.as_str()));
        if open == Some(lnk.as_str()) {
            self.close_menu();
            return;
        }
        self.close_menu();
        self.close_panels();
        self.hide_tip();
        self.close_peek();
        self.read_shelf(lnk, name, mode);
    }

    pub(in crate::bar) fn read_shelf(&mut self, lnk: String, name: String, mode: shelf::Mode) {
        self.shelf_wanted = Some((lnk.clone(), name, mode));
        let (sort, count) = (self.styles.folder_sort.clone(), self.styles.folder_count);
        let px = (48.0 * self.scale()).ceil() as u32;
        let (out, bar) = (self.shelf_box.clone(), self.hwnd.0 as isize);
        let _ = std::thread::Builder::new().name("shelf".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            let items = pins::folder_items(&lnk, &sort, count, px);
            if let Ok(mut b) = out.lock() {
                *b = Some((lnk, items));
            }
            unsafe { _ = PostMessageW(Some(HWND(bar as _)), WM_SHELF, WPARAM(0), LPARAM(0)) };
            if com {
                unsafe { CoUninitialize() };
            }
        });
    }

    pub(in crate::bar) fn show_shelf(&mut self) {
        let Some((lnk, items)) = self.shelf_box.lock().ok().and_then(|mut b| b.take()) else { return };
        let Some((want, name, mode)) = self.shelf_wanted.take() else { return };
        if want != lnk {
            self.shelf_wanted = Some((want, name, mode));
            return;
        }
        if let Some(sh) = self.shelf.as_mut().filter(|s| s.lnk == lnk) {
            (sh.items, sh.bitmaps, sh.hover) = (items, Vec::new(), None);
            let (w, h) = sh.size();
            let center = self.folders.iter().position(|f| f.lnk == lnk).map_or(0.0, |i| self.hit_center(Hit::Folder(i)));
            let (rect, s, glass) = (self.popup_rect(center, w, h), self.scale(), mode == shelf::Mode::Grid);
            self.menu_win.show(rect, if glass { 14.0 * s } else { 0.0 }, s, self.place.edge);
            self.draw_shelf();
            return;
        }
        let sh = Shelf::new(lnk, name, mode, self.place.edge, items);
        let center = self.folders.iter().position(|f| f.lnk == sh.lnk).map_or(0.0, |i| self.hit_center(Hit::Folder(i)));
        let (w, h) = sh.size();
        let rect = self.popup_rect(center, w, h);
        let (s, glass) = (self.scale(), sh.mode == shelf::Mode::Grid);
        self.menu_win.set_glass(glass);
        self.morph_lnk = Some(sh.lnk.clone());
        self.morph.set(1.0);
        self.shelf = Some(sh);
        self.menu_win.show(rect, if glass { 14.0 * s } else { 0.0 }, s, self.place.edge);
        self.draw_shelf();
        self.kick();
    }

    pub(in crate::bar) fn draw_shelf(&mut self) {
        let (painter, shelf) = (&mut self.painter, &mut self.shelf);
        if let Some(sh) = shelf {
            self.menu_win.draw(self.place.dpi, |ctx| painter.paint_shelf(ctx, sh));
        }
    }

    pub(in crate::bar) fn handle_shelf(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => {
                self.close_menu();
            }
            WM_MOUSEMOVE => {
                let (x, y) = self.menu_win.dips(lp);
                let (px, py) = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
                if let Some((i, x0, y0)) = self.shelf_press
                    && wp.0 & MK_LBUTTON.0 as usize != 0
                    && ((px - x0).abs() > unsafe { GetSystemMetrics(SM_CXDRAG) }
                        || (py - y0).abs() > unsafe { GetSystemMetrics(SM_CYDRAG) })
                {
                    self.shelf_press = None;
                    unsafe { _ = ReleaseCapture() };
                    self.shelf_drag = self.shelf.as_ref().and_then(|sh| sh.items.get(i)).map(|item| item.path.clone());
                    self.menu_win.hide();
                    post(WM_SHELF_DRAG);
                    return Some(LRESULT(0));
                }
                if let Some(sh) = &mut self.shelf {
                    let hover = sh.hit(x, y);
                    if hover != sh.hover {
                        sh.hover = hover;
                        self.draw_shelf();
                    }
                }
            }
            WM_LBUTTONDOWN => {
                let (x, y) = self.menu_win.dips(lp);
                if let Some(i) =
                    self.shelf.as_ref().and_then(|sh| sh.hit(x, y)).filter(|&i| self.shelf.as_ref().is_some_and(|sh| i < sh.items.len()))
                {
                    self.shelf_press = Some((i, (lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32));
                    unsafe { SetCapture(self.menu_win.hwnd) };
                }
            }
            WM_LBUTTONUP => {
                let pressed = self.shelf_press.take();
                if pressed.is_some() {
                    unsafe { _ = ReleaseCapture() };
                }
                let (x, y) = self.menu_win.dips(lp);
                let Some(sh) = &self.shelf else { return Some(LRESULT(0)) };
                match sh.hit(x, y) {
                    Some(i) if i < sh.items.len() && pressed.is_some_and(|(p, ..)| p == i) => pins::open_path(&sh.items[i].path),
                    Some(i) if i == sh.items.len() => pins::open(&sh.lnk, &self.config.file_manager),
                    _ => return Some(LRESULT(0)),
                }
                self.close_menu();
            }
            WM_RBUTTONUP => {
                let (x, y) = self.menu_win.dips(lp);
                if let Some(path) = self.shelf.as_ref().and_then(|sh| sh.items.get(sh.hit(x, y)?)).map(|item| item.path.clone()) {
                    let mut pt = POINT::default();
                    unsafe { _ = GetCursorPos(&mut pt) };
                    self.shelf_menu = Some((path, pt.x, pt.y));
                    post(WM_SHELF_MENU);
                }
            }
            WM_KEYDOWN if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE => {
                self.close_menu();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
