//! The stage: the live bar on its screen, its zoom, and choices tried on hover.

mod callouts;
mod capsule;
mod drag;
mod marks;

use super::*;
use crate::sys::config::SWATCHES;
pub(crate) use drag::{Carry, Ghost};

pub(crate) const RINGS: usize = Widget::ALL.len() + 3;

fn items() -> impl Iterator<Item = Item> {
    (0..RINGS).map(ring_item)
}

fn ring_item(k: usize) -> Item {
    Widget::ALL.get(k).map_or_else(|| [Item::Start, Item::Apps, Item::Clock][(k - Widget::ALL.len()).min(2)], |&w| Item::Widget(w))
}

pub(crate) fn item(p: Part) -> Item {
    p.item()
}

fn part(i: Item) -> Option<Part> {
    Some(Part::of(i))
}

const SCREEN_PAD: f32 = 16.0;
const PANEL_W_ROOM: f32 = library::PANEL_W + 2.0 * library::INSET;
const TAG_ROOM: f32 = 56.0;
const PIN: (f32, f32) = (24.0, 24.0);
const HOVER_RING: f32 = 0.35;
pub(crate) const GLASS_TINT: D2D1_COLOR_F = rgba(0.0706, 0.0471, 0.0706, 0.2);

fn fit(edge: Edge, c: D2D_RECT_F, (l, r): (f32, f32), focus: f32, most: f32, (margin, thick, size): (f32, f32, f32)) -> f32 {
    let (along, across) = if edge.vertical() { (c.bottom - c.top, c.right - c.left) } else { (c.right - c.left, c.bottom - c.top) };
    let long = (along / 2.0 - SCREEN_PAD) / (focus - l).max(r - focus).max(1.0);
    let across = (across - TAG_ROOM) / (thick + margin / size.max(0.01));
    most.min(long).min(across).max(0.15)
}

fn facing(edge: Edge, r: D2D_RECT_F, f: f32) -> Vector2 {
    match edge {
        Edge::Bottom => Vector2::new(r.left + f * (r.right - r.left), r.top),
        Edge::Top => Vector2::new(r.left + f * (r.right - r.left), r.bottom),
        Edge::Left => Vector2::new(r.right, r.top + f * (r.bottom - r.top)),
        Edge::Right => Vector2::new(r.left, r.top + f * (r.bottom - r.top)),
    }
}

fn whole(edge: Edge, c: D2D_RECT_F, aspect: f32) -> D2D_RECT_F {
    let (w, h) = (c.right - c.left, c.bottom - c.top);
    match edge {
        Edge::Bottom => rect(c.left, c.bottom - (w / aspect).max(h), c.right, c.bottom),
        Edge::Top => rect(c.left, c.top, c.right, c.top + (w / aspect).max(h)),
        Edge::Left => rect(c.left, c.top, c.left + (h * aspect).max(w), c.bottom),
        Edge::Right => rect(c.right - (h * aspect).max(w), c.top, c.right, c.bottom),
    }
}

pub(crate) fn band(edge: Edge, c: D2D_RECT_F, zoom: f32, focus: f32, (sw, sh): (f32, f32)) -> [f32; 4] {
    let (w, h) = ((c.right - c.left) / zoom.max(0.01), (c.bottom - c.top) / zoom.max(0.01));
    let k = (w / sw).max(h / sh).max(1.0);
    let (w, h) = (w / k, h / k);
    let around = |centre: f32, len: f32, of: f32| (centre - len / 2.0).clamp(0.0, (of - len).max(0.0));
    let (x, y) = match edge {
        Edge::Bottom => (around(sw / 2.0 + focus, w, sw), sh - h),
        Edge::Top => (around(sw / 2.0 + focus, w, sw), 0.0),
        Edge::Left => (0.0, around(sh / 2.0 + focus, h, sh)),
        Edge::Right => (sw - w, around(sh / 2.0 + focus, h, sh)),
    };
    [x / sw, y / sh, (x + w) / sw, (y + h) / sh]
}

pub(crate) fn bar_clock(edge: Edge, c: D2D_RECT_F, zoom: f32, (margin, thick, size): (f32, f32, f32), focus: f32) -> (f32, f32) {
    let off = margin * zoom / size.max(0.01) + thick / 2.0 * zoom;
    let (cx, cy) = ((mid(c).0 - focus * zoom).round(), (mid(c).1 - focus * zoom).round());
    match edge {
        Edge::Bottom => (cx, c.bottom - off),
        Edge::Top => (cx, c.top + off),
        Edge::Left => (c.left + off, cy),
        Edge::Right => (c.right - off, cy),
    }
}

impl App {
    pub(crate) fn clock_timer(&self) {
        unsafe {
            if self.module == 0 && !IsIconic(self.hwnd).as_bool() {
                let now = GetLocalTime();
                let ms = u32::from(now.wMilliseconds).min(999);
                let wait = if self.look().clock_seconds { 1000 - ms } else { (60 - u32::from(now.wSecond.min(59))) * 1000 - ms };
                SetTimer(Some(self.hwnd), TIMER_CLOCK, wait + 10, None);
            } else {
                _ = KillTimer(Some(self.hwnd), TIMER_CLOCK);
            }
        }
    }

    pub(crate) fn tick_clock(&mut self) {
        self.clock_timer();
        let running = self.ticker.as_ref().is_some_and(Ticker::running);
        if self.preview.get_mut().refresh_clock() {
            self.drop_ticking_arts();
            if !running {
                self.paint_parts(self.overlay.is_invalid(), true);
            }
        }
    }

    pub(crate) fn applied(&self, c: Ctl) -> Option<Config> {
        let mut cfg = self.s.cfg.clone();
        match c {
            Ctl::Look(look) if look.seen() => {
                if !looks::apply(&mut cfg, look, &self.s.folders) {
                    return None;
                }
            }
            Ctl::Swatch(i) => (cfg.accent, cfg.accent2) = config::accent_of(SWATCHES.get(i)?.2),
            Ctl::Choose("launcher", key, i) => cfg.set_opt("launcher", key, options::values("launcher", key).get(i)?.0),
            _ => return None,
        }
        (cfg != self.s.cfg).then_some(cfg)
    }

    pub(crate) fn trial_now(&self) -> Option<Config> {
        match (self.hover, self.carry) {
            (Some(Hit::Ctl(c)), None) if self.pressed.is_none_or(|p| p == Press::Ctl(c)) => self.applied(c),
            _ => None,
        }
    }

    pub(crate) fn try_hover(&mut self) {
        let trial = self.trial_now();
        if trial != self.trial {
            self.trial = trial;
            self.arts.get_mut().retain(|(k, ..)| matches!(k, dock::Art::Look(_) | dock::Art::Screen(_) | dock::Art::Fader(_)));
            let shown = self.trial.as_ref().unwrap_or(&self.s.cfg).clone();
            self.preview.get_mut().set_config(&shown, true);
        }
    }

    pub(crate) fn look(&self) -> &Config {
        self.trial.as_ref().unwrap_or(&self.s.cfg)
    }

    pub(crate) fn sync_editor(&mut self) {
        let edge = self.s.cfg.edge;
        let c = self.geo().stage;
        let (l, r) = self.preview.get_mut().extents();
        let held = self.carry.is_some();
        let thick = self.preview.get_mut().thickness();
        let cfg = &self.s.cfg;
        let side = PANEL_W_ROOM * f32::from(u8::from(self.panel_open && !edge.vertical()));
        let room = rect(c.left + side, c.top, c.right, c.bottom);
        let want = fit(edge, room, (l, r), (l + r) / 2.0, cfg.size, (cfg.margin, thick, cfg.size));
        let focus = (l + r) / 2.0 - side / 2.0 / want.max(0.01);
        if !held {
            self.focus.set(focus);
        }
        self.zoom.set(if held { want.min(self.zoom.target()) } else { want });
        let edit = self.page == WIDGETS;
        let hovered = match self.hover {
            Some(Hit::Part(p)) if !held => Some(item(p)),
            _ => None,
        };
        for (v, i) in self.rings.iter_mut().zip(items()) {
            v.set(if edit && self.s.selected == Some(i) {
                1.0
            } else if hovered == Some(i) {
                HOVER_RING
            } else {
                0.0
            });
        }
        self.tag.set(lit(edit && !held && self.s.selected.is_some()));
    }

    pub(crate) fn stage_hit(&self, x: f32, y: f32) -> Option<Hit> {
        if let Some(hit) = self.badge_hit(x, y) {
            return Some(hit);
        }
        Some(self.preview.borrow().part_at(x, y).map_or(Hit::Stage, Hit::Part))
    }

    pub(crate) fn draw_stage(&self, p: &Paint) {
        let cfg = self.look();
        let edge = self.s.cfg.edge;
        let c = self.geo_now().stage;
        let (zoom, focus) = (self.zoom.get(), self.focus.get());
        let size = cfg.size.max(0.01);
        let clock = bar_clock(edge, c, zoom, (cfg.margin, self.preview.borrow().thickness(), size), focus);
        self.view.set((clock.0, clock.1, zoom));
        p.transform(Matrix3x2::identity());
        p.clip(c);
        let screen = self.real_screen();
        let backdrop = self.desktop(p, c, self.screen_band(c), whole(edge, c, screen.0 / screen.1), 0.0);
        let frosted = matches!(backdrop, desktop::Backdrop::Live | desktop::Backdrop::Picture(true));
        self.frosted.set(frosted);
        let marks: [(Part, f32); RINGS] = std::array::from_fn(|k| (Part::of(ring_item(k)), self.rings[k].get()));
        {
            let mut preview = self.preview.borrow_mut();
            seam::set_frosted(&mut preview, frosted);
            if self.page == WIDGETS && self.wobbles.iter().any(|(_, v)| v.moving()) {
                let tilts: Vec<(Part, f32)> = self.wobbles.iter().filter_map(|(i, v)| seam::part(*i).map(|p| (p, v.get()))).collect();
                seam::tilt(&mut preview, &tilts);
            } else {
                seam::tilt(&mut preview, &[]);
            }
            preview.paint(p.ctx, clock, zoom, &marks);
        }
        self.frost_bar(c, backdrop == desktop::Backdrop::Live);
        self.draw_callouts(p, c);
        self.draw_chip(p, c);
        self.draw_tag(p);
        self.draw_edit_marks(p);
        p.transform(Matrix3x2::identity());
        p.unclip();
    }

    fn screen_band(&self, c: D2D_RECT_F) -> [f32; 4] {
        let (cfg, edge) = (self.look(), self.s.cfg.edge);
        let size = cfg.size.max(0.01);
        let screen = self.real_screen();
        let along = if edge.vertical() { screen.1 } else { screen.0 };
        let shift = crate::bar::clock_shift(cfg.centering, along, size, self.preview.borrow().extents());
        band(edge, c, self.zoom.get() / size, shift + self.focus.get() * size, screen)
    }

    fn draw_chip(&self, p: &Paint, c: D2D_RECT_F) {
        let f = &self.fonts;
        let k = ((self.zoom.get() / self.s.cfg.size.max(0.01)) * 100.0).round() as i32;
        let mut chip = self.chip.borrow_mut();
        if chip.0 != k {
            let scale = if k == 100 { "1:1".to_owned() } else { format!("{k} %") };
            let text = format!("{} · {} {scale}", t("Aperçu en direct"), t("échelle"));
            let w = (f.width(&text, &f.detail) + 36.0).round();
            *chip = (k, text, w);
        }
        let (text, w) = (&chip.1, chip.2);
        let (x, y) = match self.s.cfg.edge {
            Edge::Bottom => (c.left + PAD, c.top + PAD),
            Edge::Top => (c.left + PAD, c.bottom - PAD - 28.0),
            Edge::Left => (c.right - PAD - w, c.bottom - PAD - 28.0),
            Edge::Right => (c.left + PAD, c.bottom - PAD - 28.0),
        };
        let r = rect(x, y, x + w, y + 28.0);
        p.fill(r, 14.0, rgba(0.03, 0.06, 0.07, 0.55));
        p.outline(r, 14.0, rgba(1.0, 1.0, 1.0, 0.12));
        p.circle(r.left + 15.0, y + 14.0, 3.5, rgba(0.29, 0.87, 0.5, 1.0), 0.0);
        p.text(text, &f.detail, rect(r.left + 26.0, r.top, r.right - 10.0, r.bottom), rgba(1.0, 1.0, 1.0, 0.86));
    }

    fn frost_bar(&self, c: D2D_RECT_F, live: bool) {
        let Some(frost) = &self.frost else { return };
        let cfg = self.look();
        let tint = D2D1_COLOR_F { a: cfg.glass, ..GLASS_TINT };
        let scale = self.zoom.target() / cfg.size.max(0.01) * self.dpi / self.screen_dpi();
        let glass = if live { seam::glass(&self.preview.borrow()) } else { None };
        let Some((g, radius)) = glass else { return frost.bar(rect(0.0, 0.0, 0.0, 0.0), 0.0, tint, cfg, scale, false) };
        let g = rect(g.left.max(c.left), g.top.max(c.top), g.right.min(c.right), g.bottom.min(c.bottom));
        let k = self.dpi / 96.0;
        frost.bar(
            rect(g.left * k, g.top * k, g.right * k, g.bottom * k),
            radius * k,
            tint,
            cfg,
            scale,
            g.right > g.left && g.bottom > g.top,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR_H: f32 = 62.0;

    #[test]
    fn anything_moves_anywhere() {
        use Item::*;
        let start = Config::default();
        let sound = Widget(crate::sys::config::Widget::Sound);
        let moved_left = drag::moved(&start, sound, 2).expect("moved");
        assert_eq!(moved_left.layout[..5], [Start, Widget(crate::sys::config::Widget::Music), sound, Apps, Clock]);
        assert_eq!(drag::moved(&moved_left, sound, 5), Some(start.clone()));
        assert_eq!(drag::moved(&start, sound, 5), None);
        assert_eq!(drag::moved(&start, Start, 7).map(|c| c.layout.last().copied()), Some(Some(Start)));
        assert_eq!(drag::moved(&start, Clock, 0).map(|c| c.layout[0]), Some(Clock));
    }

    #[test]
    fn the_gallery_marks_what_is_on_the_bar() {
        use Widget::*;
        let mut cfg = Config::default();
        assert!(library::on_bar(&cfg, Item::Widget(Music)) && !library::on_bar(&cfg, Item::Widget(Battery)));
        assert!(!library::on_bar(&cfg, library::NEW_SEPARATOR));
        cfg.hide(Music);
        assert!(!library::on_bar(&cfg, Item::Widget(Music)));
        cfg.place_item(Item::Widget(Folders), 0);
        assert_eq!(cfg.layout[0], Item::Widget(Folders));
        let (a, b) = (cfg.add_separator(1), cfg.add_separator(1));
        assert!(a != b && library::on_bar(&cfg, a) && library::on_bar(&cfg, b));
        cfg.place_item(Item::Widget(Timer), 0);
        cfg.set_opt("pomodoro", "work", "45");
        items::restore(&mut cfg, Item::Widget(Timer));
        assert_eq!((cfg.layout[0], cfg.opt("pomodoro", "work")), (Item::Widget(Timer), "25"));
        cfg.place_item(Item::Start, 5);
        items::restore(&mut cfg, Item::Start);
        assert_eq!(cfg.layout[0], Item::Start);
    }

    #[test]
    fn the_bar_fits_the_screen_around_its_middle() {
        let wide = rect(0.0, 0.0, 1000.0, 300.0);
        assert_eq!(fit(Edge::Bottom, wide, (-200.0, 300.0), 50.0, 1.25, (12.0, BAR_H, 1.0)), 1.25);
        let z = fit(Edge::Bottom, rect(0.0, 0.0, 800.0, 300.0), (-700.0, 400.0), 0.0, 1.5, (12.0, BAR_H, 1.0));
        assert!((700.0 * z - (400.0 - SCREEN_PAD)).abs() < 0.01);
        let z = fit(Edge::Left, rect(0.0, 0.0, 300.0, 800.0), (-700.0, 400.0), -150.0, 1.5, (12.0, BAR_H, 1.0));
        assert!((550.0 * z - (400.0 - SCREEN_PAD)).abs() < 0.01);
        let z = fit(Edge::Top, rect(0.0, 0.0, 1000.0, 100.0), (-200.0, 300.0), 50.0, 1.5, (12.0, BAR_H, 1.0));
        assert!(((BAR_H + 12.0) * z - (100.0 - TAG_ROOM)).abs() < 0.01);
        let c = rect(100.0, 0.0, 900.0, 200.0);
        let off = (12.0 + BAR_H / 2.0) * 0.5;
        assert_eq!(bar_clock(Edge::Bottom, c, 0.5, (12.0, BAR_H, 1.0), 0.0), (500.0, 200.0 - off));
        assert_eq!(bar_clock(Edge::Bottom, c, 0.5, (12.0, BAR_H, 1.0), 100.0), (450.0, 200.0 - off));
        assert_eq!(bar_clock(Edge::Top, c, 0.5, (12.0, BAR_H, 1.0), 0.0), (500.0, off));
        assert_eq!(bar_clock(Edge::Left, c, 0.5, (12.0, BAR_H, 1.0), 0.0), (100.0 + off, 100.0));
        assert_eq!(bar_clock(Edge::Right, c, 0.5, (12.0, BAR_H, 1.0), 0.0), (900.0 - off, 100.0));
    }

    #[test]
    fn the_stage_shows_the_band_of_screen_by_the_bar() {
        let screen = (1920.0, 1080.0);
        let [l, t, r, b] = band(Edge::Bottom, rect(0.0, 0.0, 960.0, 200.0), 1.0, 0.0, screen);
        assert_eq!([l * 1920.0, t * 1080.0, r * 1920.0, b * 1080.0].map(f32::round), [480.0, 880.0, 1440.0, 1080.0]);
        let [l, _, r, b] = band(Edge::Top, rect(0.0, 0.0, 3840.0, 200.0), 1.0, 0.0, screen);
        assert_eq!((l, r), (0.0, 1.0));
        assert!((b * 1080.0 - 100.0).abs() < 0.01);
        let [l, t, r, _] = band(Edge::Right, rect(0.0, 0.0, 200.0, 600.0), 1.0, -500.0, screen);
        assert_eq!(((l * 1920.0).round(), t, r), (1720.0, 0.0, 1.0));
    }

    #[test]
    fn the_stage_takes_the_bars_side_and_keeps_the_bar_whole() {
        let apart = |a: D2D_RECT_F, b: D2D_RECT_F| a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
        for edge in Edge::ALL {
            for (open, split) in [(true, None), (true, Some(0.0)), (true, Some(5000.0)), (false, None)] {
                let g = dock::geo(WIDTH, HEIGHT, edge, split, open, 74.0, true);
                let s = g.stage;
                assert_eq!(s.bottom - s.top > s.right - s.left, edge.vertical(), "{edge:?}");
                assert!((if edge.vertical() { s.right - s.left } else { s.bottom - s.top }) >= 74.0, "{edge:?}");
                assert!(apart(s, g.rail) && apart(s, g.tiles), "{edge:?}");
                if open {
                    assert!(apart(s, g.leaf) && g.leaf.right > g.leaf.left && g.leaf.bottom > g.leaf.top, "{edge:?}");
                }
            }
            let c = rect(0.0, 0.0, 800.0, 200.0);
            let s = whole(edge, c, 16.0 / 9.0);
            assert!(s.left <= c.left && s.right >= c.right && s.top <= c.top && s.bottom >= c.bottom, "{edge:?}");
        }
    }
}
