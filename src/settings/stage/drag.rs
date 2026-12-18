//! Dragging items along the bar and cards out of the library.

use super::*;
const DROP_ZONE: f32 = 24.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Carry {
    Bar(Item),
    Tile(Item),
}

pub(crate) struct Ghost {
    item: Item,
    pub(crate) x: Value,
    pub(crate) y: Value,
    grab: (f32, f32),
    pub(crate) lift: Value,
    pub(crate) shown: Value,
}

impl Ghost {
    fn carries(&self, carry: Carry) -> bool {
        let (Carry::Bar(i) | Carry::Tile(i)) = carry;
        i == self.item || (self.item == library::NEW_SEPARATOR && matches!(i, Item::Separator(_)))
    }
}

const CHIP: (f32, f32) = (196.0, 48.0);

pub(crate) fn moved(cfg: &Config, item: Item, index: usize) -> Option<Config> {
    let mut next = cfg.clone();
    next.place_item(item, index);
    (next != *cfg).then_some(next)
}

fn slot(preview: &Preview, _cfg: &Config, item: Item, x: f32, y: f32) -> Option<usize> {
    Some(preview.slot_at(item, x, y))
}

impl App {
    fn lift(&mut self, item: Item, x: f32, y: f32) -> bool {
        let preview = self.preview.get_mut();
        preview.grab(item, x, y);
        preview.held() == Some(item)
    }

    pub(crate) fn drag_move(&mut self, x: f32, y: f32) -> bool {
        let far = (x - self.press_at.0).hypot(y - self.press_at.1) > DRAG_START;
        match self.pressed {
            Some(Press::Part(p)) if far && self.page == WIDGETS => {
                let it = item(p);
                if self.lift(it, self.press_at.0, self.press_at.1) {
                    (self.carry, self.pressed, self.s.selected) = (Some(Carry::Bar(it)), None, Some(it));
                }
            }
            Some(Press::Ctl(Ctl::Entry(entry))) if far => {
                let Some(r) = self.entry_rect(entry) else { return false };
                let mut lift = Value::new(0.0, Spring::HOVER);
                lift.set(1.0);
                let grab = ((self.press_at.0 - r.left).min(CHIP.0 - 12.0), (self.press_at.1 - r.top).min(CHIP.1 - 8.0));
                let (gx, gy) = (Value::dip(r.left, Spring::LAYOUT), Value::dip(r.top, Spring::LAYOUT));
                self.ghost = Some(Ghost { item: entry, x: gx, y: gy, grab, lift, shown: Value::new(1.0, Spring::FADE) });
                (self.carry, self.pressed) = (Some(Carry::Tile(entry)), None);
            }
            _ => {}
        }
        let Some(carry) = self.carry else { return false };
        if let Carry::Tile(_) = carry
            && self.panel_open
            && !inside(&self.library().panel, x, y)
        {
            self.open_panel(false);
        }
        if let Some(g) = self.ghost.as_mut().filter(|g| g.carries(carry)) {
            g.x.snap(x - g.grab.0);
            g.y.snap(y - g.grab.1);
        }
        match carry {
            Carry::Bar(it) => {
                let preview = self.preview.get_mut();
                preview.drag_to(x, y);
                if let Some(cfg) = slot(preview, &self.s.cfg, it, x, y).and_then(|i| moved(&self.s.cfg, it, i)) {
                    self.s.cfg = cfg;
                    preview.set_config(&self.s.cfg, true);
                    self.arts.get_mut().clear();
                }
            }
            Carry::Tile(it) if !self.s.cfg.layout.contains(&it) && self.over_bar(x, y) => {
                let preview = self.preview.get_mut();
                let at = slot(preview, &self.s.cfg, it, x, y).unwrap_or(self.s.cfg.layout.len());
                let placed = match it {
                    library::NEW_SEPARATOR => self.s.cfg.add_separator(at),
                    _ => {
                        self.s.cfg.place_item(it, at);
                        it
                    }
                };
                preview.set_config(&self.s.cfg, true);
                self.arts.get_mut().clear();
                (self.s.selected, self.carry) = (Some(placed), Some(Carry::Tile(placed)));
                if let Some(g) = &mut self.ghost {
                    g.shown.set(0.0);
                }
            }
            Carry::Tile(_) => {}
        }
        true
    }

    pub(crate) fn follow_pointer(&mut self) {
        let Some((x, y)) = self.mouse else { return };
        match self.carry {
            Some(Carry::Tile(it)) if !self.s.cfg.layout.contains(&it) => {
                _ = self.drag_move(x, y);
                let now = match self.carry {
                    Some(Carry::Tile(i)) => i,
                    _ => it,
                };
                if self.s.cfg.layout.contains(&now) {
                    self.sync();
                }
            }
            Some(Carry::Bar(_)) => _ = self.drag_move(x, y),
            Some(Carry::Tile(it)) if self.over_bar(x, y) => {
                let Some(r) = seam::part(it).and_then(|p| self.preview.get_mut().part_rect(p)) else { return };
                let at = |i: Item| self.s.cfg.layout.iter().position(|&k| k == i);
                let first = at(it) < at(Item::Clock);
                let (gx, gy) = if self.s.cfg.edge.vertical() {
                    (mid(r).0, (if first { r.bottom } else { r.top }) + (r.bottom - r.top) / 2.0)
                } else {
                    ((if first { r.right } else { r.left }) + (r.right - r.left) / 2.0, mid(r).1)
                };
                if self.lift(it, gx, gy) {
                    self.preview.get_mut().drag_to(x, y);
                    self.carry = Some(Carry::Bar(it));
                    if let Some(g) = &mut self.ghost {
                        g.shown.set(0.0);
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn drop_carry(&mut self, carry: Carry) {
        if let Carry::Bar(_) = carry {
            self.preview.get_mut().release();
        }
        let home = self.ghost.as_ref().and_then(|g| self.entry_rect(g.item));
        if let (Some(g), Some(r)) = (&mut self.ghost, home)
            && g.shown.target() > 0.0
        {
            (g.x.set(r.left), g.y.set(r.top), g.lift.set(0.0));
        }
        if let Some(g) = &mut self.ghost {
            g.shown.set(0.0);
        }
        if self.s.cfg != self.last {
            self.commit();
            self.wobble();
        }
    }

    pub(crate) fn settle_ghost(&mut self) {
        if let Some(g) = &self.ghost {
            let held = self.carry.is_some_and(|c| g.carries(c));
            let faded = g.shown.target() == 0.0 && !g.shown.moving();
            let home = !held && !(g.x.moving() || g.y.moving() || g.lift.moving());
            if faded || home {
                self.ghost = None;
            }
        }
    }

    fn over_bar(&self, x: f32, y: f32) -> bool {
        let (cx, cy, zoom) = self.view.get();
        let preview = self.preview.borrow();
        let (l, r) = preview.extents();
        let (along, across) = if preview.vertical() { (y - cy, x - cx) } else { (x - cx, y - cy) };
        let z = DROP_ZONE;
        (l * zoom - z..r * zoom + z).contains(&along) && across.abs() < preview.thickness() * zoom / 2.0 + z
    }

    pub(crate) fn carried(&self, item: Item) -> bool {
        self.ghost.as_ref().is_some_and(|g| g.item == item)
    }

    pub(crate) fn draw_ghost(&self, p: &Paint) {
        let Some(g) = &self.ghost else { return };
        let (alpha, lift) = (g.shown.get().clamp(0.0, 1.0), g.lift.get().max(0.0));
        if alpha <= 0.002 {
            return;
        }
        let r = rect(g.x.get(), g.y.get(), g.x.get() + CHIP.0, g.y.get() + CHIP.1);
        let (cx, cy) = mid(r);
        let k = 1.0 + 0.04 * lift;
        let mut m = Matrix3x2::scale_around(k, k, Vector2::new(cx, cy)) * Matrix3x2::rotation_around(-3.0 * lift, Vector2::new(cx, cy));
        m.m32 -= 3.0 * lift;
        p.transform(m);
        p.push(inflate(r, 24.0), alpha);
        for i in 1..=4 {
            let s = i as f32 * 3.0;
            p.fill(
                rect(r.left - s, r.top - s + 8.0 * lift, r.right + s, r.bottom + s + 8.0 * lift),
                12.0 + s,
                rgba(0.0, 0.0, 0.0, 0.07 * lift),
            );
        }
        p.fill(r, 12.0, rgba(0.086, 0.078, 0.118, 0.94));
        let render = rect(r.left + 6.0, r.top + 6.0, r.left + 6.0 + 58.0, r.bottom - 6.0);
        self.draw_render(p, g.item, render);
        p.transform(m);
        p.text(
            t(g.item.label()),
            &self.fonts.strong_sm,
            rect(render.right + 10.0, r.top, r.right - 10.0, r.bottom),
            rgba(1.0, 1.0, 1.0, 1.0),
        );
        p.pop();
        p.transform(Matrix3x2::identity());
    }
}
