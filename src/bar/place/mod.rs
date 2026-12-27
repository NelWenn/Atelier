//! Where the bar sits: screen, edge, size, window and visible region.

mod hide;
pub(in crate::bar) mod others;

pub(in crate::bar) use others::{Others, Parent};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::bar) struct View {
    pub(in crate::bar) origin: f32,
    pub(in crate::bar) zoom: f32,
    pub(in crate::bar) top: f32,
    pub(in crate::bar) vertical: bool,
}

impl View {
    pub(in crate::bar) fn to_window(self, x: f32, y: f32) -> (f32, f32) {
        let (along, across) = (self.origin + x * self.zoom, self.top + y * self.zoom);
        if self.vertical { (across, along) } else { (along, across) }
    }

    pub(in crate::bar) fn to_scene(self, x: f32, y: f32) -> (f32, f32) {
        let (along, across) = if self.vertical { (y, x) } else { (x, y) };
        ((along - self.origin) / self.zoom, (across - self.top) / self.zoom)
    }

    pub(in crate::bar) fn rect(self, r: D2D_RECT_F) -> D2D_RECT_F {
        let ((left, top), (right, bottom)) = (self.to_window(r.left, r.top), self.to_window(r.right, r.bottom));
        D2D_RECT_F { left, top, right, bottom }
    }
}

pub(crate) fn clock_shift(centering: Centering, length: f32, zoom: f32, (l, r): (f32, f32)) -> f32 {
    let (l, r) = (l * zoom, r * zoom);
    let room = length / 2.0 - EDGE;
    let whole = -(l + r) / 2.0;
    let want = match centering {
        Centering::Clock => 0.0,
        Centering::Bar => whole,
        Centering::Smart => whole * (((l + r).abs() / (r - l).max(1.0) - 0.15) / 0.25).clamp(0.0, 1.0),
    };
    // Not clamp: rounding can put the lower bound above the upper one, and clamp panics.
    if r - l > 2.0 * room { whole } else { want.max(-room - l).min(room - r) }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::bar) fn view_of(
    edge: Edge,
    centering: Centering,
    length: f32,
    thick: f32,
    margin: f32,
    zoom: f32,
    (l, r): (f32, f32),
    hide: f32,
    bar_h: f32,
) -> View {
    let half = length / 2.0;
    let shift = clock_shift(centering, length, zoom, (l, r));
    let bar = bar_h * zoom;
    let out = hide * (margin + bar);
    let top = match edge {
        Edge::Bottom | Edge::Right => thick - margin - bar + out,
        Edge::Top | Edge::Left => margin - out,
    };
    // Content is laid out for BAR_H, centred in the bar's real thickness.
    View { origin: half + shift, zoom, top: top + (bar_h - BAR_H) / 2.0 * zoom, vertical: edge.vertical() }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::bar) struct Place {
    pub(in crate::bar) monitor: RECT,
    pub(in crate::bar) dpi: f32,
    pub(in crate::bar) edge: Edge,
    pub(in crate::bar) size: f32,
    pub(in crate::bar) margin: f32,
    pub(in crate::bar) thick: f32,
    pub(in crate::bar) icon: f32,
}

impl Place {
    pub(in crate::bar) fn thickness(&self) -> (i32, i32) {
        let s = self.dpi / 96.0;
        let margin = (self.margin * s).round() as i32;
        (margin + (self.thick * self.size * s).ceil() as i32, margin)
    }
}

pub(in crate::bar) fn visible(v: Visibility, engaged: bool, covered: bool) -> bool {
    match v {
        Visibility::Always => true,
        Visibility::AutoHide => engaged,
        Visibility::Smart => engaged || !covered,
    }
}

pub(in crate::bar) fn icon_px(p: Place) -> u32 {
    (p.icon * p.size * p.dpi / 96.0).ceil() as u32
}

pub(in crate::bar) fn union(a: RECT, b: RECT) -> RECT {
    if a.left >= a.right || a.top >= a.bottom {
        return b;
    }
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

pub(in crate::bar) fn px_out(r: D2D_RECT_F, s: f32) -> RECT {
    RECT {
        left: (r.left * s).floor() as i32,
        top: (r.top * s).floor() as i32,
        right: (r.right * s).ceil() as i32,
        bottom: (r.bottom * s).ceil() as i32,
    }
}

pub(in crate::bar) fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub(in crate::bar) fn within(r: Option<D2D_RECT_F>, p: Option<(f32, f32)>) -> bool {
    matches!((r, p), (Some(r), Some((x, y))) if x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

impl Bar {
    pub(in crate::bar) fn scale(&self) -> f32 {
        self.place.dpi / 96.0
    }

    pub(in crate::bar) fn vertical(&self) -> bool {
        self.place.edge.vertical()
    }

    pub(in crate::bar) fn view(&self) -> View {
        self.view_at(self.hide.get())
    }

    pub(in crate::bar) fn view_at(&self, hide: f32) -> View {
        let (thick, margin) = self.place.thickness();
        let s = self.scale();
        let zoom = self.zoom.get().clamp(0.2, SIZE_MAX);
        view_of(
            self.place.edge,
            self.config.centering,
            self.screen_len(),
            thick as f32 / s,
            margin as f32 / s,
            zoom,
            self.scene.extents(false),
            hide,
            self.place.thick,
        )
    }

    pub(in crate::bar) fn screen_len(&self) -> f32 {
        let m = &self.place.monitor;
        (if self.vertical() { m.bottom - m.top } else { m.right - m.left }) as f32 / self.scale()
    }

    pub(in crate::bar) fn bar_px(&self, view: View, target: bool) -> RECT {
        let ((l, r), (top, bottom)) = (self.scene.extents(target), self.styles.look.body());
        px_out(view.rect(D2D_RECT_F { left: l, top, right: r, bottom }), self.scale())
    }

    pub(in crate::bar) fn dips(&self, lp: LPARAM) -> (f32, f32) {
        let s = self.scale();
        self.view().to_scene((lp.0 & 0xFFFF) as i16 as f32 / s, ((lp.0 >> 16) & 0xFFFF) as i16 as f32 / s)
    }

    pub(in crate::bar) fn screen_to_scene(&self, x: i32, y: i32) -> (f32, f32) {
        let s = self.scale();
        self.view().to_scene((x - self.win.left) as f32 / s, (y - self.win.top) as f32 / s)
    }

    pub(in crate::bar) fn to_screen(&self, r: D2D_RECT_F) -> RECT {
        let (s, r) = (self.scale(), self.view().rect(r));
        let px = |v: f32| (v * s).round() as i32;
        RECT {
            left: self.win.left + px(r.left),
            top: self.win.top + px(r.top),
            right: self.win.left + px(r.right),
            bottom: self.win.top + px(r.bottom),
        }
    }

    pub(in crate::bar) fn place_window(&mut self) {
        let (thick, _) = self.place.thickness();
        self.win = shell::strip(self.place.monitor, self.place.edge, thick);
        let (w, h) = (self.win.right - self.win.left, self.win.bottom - self.win.top);
        unsafe { _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.win.left, self.win.top, w, h, SWP_NOACTIVATE) };
        if let Err(e) = self.layer.resize(w.max(1) as u32, h.max(1) as u32) {
            debug(&format!("resize: {e}"));
        }
        self.region = RECT::default();
        self.drawn = RECT { left: 0, top: 0, right: w, bottom: h };
        self.update_reserve();
        if self.tray.is_some() {
            notify_area::place(self.win);
        }
    }

    pub(in crate::bar) fn reach(&self, mut r: RECT) -> RECT {
        if self.config.visibility != Visibility::Always {
            let (w, h) = (self.win.right - self.win.left, self.win.bottom - self.win.top);
            match self.place.edge {
                Edge::Bottom => r.bottom = h,
                Edge::Top => r.top = 0,
                Edge::Left => r.left = 0,
                Edge::Right => r.right = w,
            }
        }
        r
    }

    pub(in crate::bar) fn strip_px(&self) -> RECT {
        let r = self.bar_px(self.view_at(0.0), true);
        let k = (self.scale().round() as i32).clamp(2, 3);
        let (w, h) = (self.win.right - self.win.left, self.win.bottom - self.win.top);
        match self.place.edge {
            Edge::Bottom => RECT { top: h - k, bottom: h, ..r },
            Edge::Top => RECT { top: 0, bottom: k, ..r },
            Edge::Left => RECT { left: 0, right: k, ..r },
            Edge::Right => RECT { left: w - k, right: w, ..r },
        }
    }

    pub(in crate::bar) fn ensure_region(&mut self, now: RECT) {
        let (r, now) = (self.region, self.reach(now));
        if r.left < r.right && now.left >= r.left && now.top >= r.top && now.right <= r.right && now.bottom <= r.bottom {
            return;
        }
        let rest = self.reach(self.bar_px(self.view_at(self.hide.target()), true));
        self.set_region(union(union(r, now), rest));
    }

    pub(in crate::bar) fn set_region(&mut self, r: RECT) {
        if r == self.region {
            return;
        }
        self.region = r;
        unsafe {
            let rgn = CreateRectRgn(r.left - 1, r.top - 1, r.right + 1, r.bottom + 1);
            SetWindowRgn(self.hwnd, Some(rgn), false);
        }
    }

    pub(in crate::bar) fn update_screens(&mut self) {
        let chosen = screens::chosen(&self.config.screens);
        if let Some(first) = chosen.first() {
            self.device = first.device.clone();
        }
        self.extra_screens = chosen.iter().skip(1).map(|s| s.device.clone()).collect();
        if let Some(o) = &mut self.others {
            o.update(&self.extra_screens, false);
        }
    }

    pub(in crate::bar) fn wanted_place(&self) -> Place {
        let (monitor, dpi) = screens::find(&self.device).map_or((self.place.monitor, self.place.dpi), |s| (s.rect, s.dpi.max(96) as f32));
        let look = &self.styles.look;
        Place {
            monitor,
            dpi,
            edge: self.config.edge,
            size: self.config.size,
            margin: self.config.margin,
            thick: look.thickness,
            icon: look.icon,
        }
    }

    pub(in crate::bar) fn replace(&mut self, now: bool) {
        let want = self.wanted_place();
        if want == self.place {
            if self.next.take().is_some() {
                self.update_shown(false);
            }
            return;
        }
        let live =
            !now && !self.out_of_sight() && (want.monitor, want.dpi, want.edge) == (self.place.monitor, self.place.dpi, self.place.edge);
        if now || live || self.out_of_sight() {
            self.next = None;
            self.apply_place(want, !live);
        } else {
            self.next = Some(want);
            unsafe { _ = KillTimer(Some(self.hwnd), TIMER_HIDE) };
            self.hide_armed = false;
            self.slide(true);
        }
    }

    pub(in crate::bar) fn apply_place(&mut self, p: Place, enter: bool) {
        self.close_panels();
        let icons = icon_px(p) != icon_px(self.place);
        self.place = p;
        if icons {
            self.load_folder_icons();
            self.load_start_picture();
            self.tasks.set_icon_px(icon_px(p));
            let _ = self.refresh_tasks();
            self.update_looks(false);
        }
        self.place_window();
        self.sync(false);
        if enter {
            self.hide.snap(1.0);
            self.covered = self.watch.is_some() && tasks::covered(self.cover_area(), unsafe { GetCurrentProcessId() });
            self.update_shown(false);
        }
        self.render();
        if !self.animating() && self.out_of_sight() {
            self.settle();
        }
    }
}
