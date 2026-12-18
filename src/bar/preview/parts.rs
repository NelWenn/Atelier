//! Picking, dragging and placing parts in the preview.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Widget(Widget),
    Clock,
    Start,
    Apps,
    Separator(u8),
}

impl Part {
    pub fn item(self) -> Item {
        match self {
            Part::Widget(w) => Item::Widget(w),
            Part::Clock => Item::Clock,
            Part::Start => Item::Start,
            Part::Apps => Item::Apps,
            Part::Separator(n) => Item::Separator(n),
        }
    }

    pub fn of(item: Item) -> Part {
        match item {
            Item::Widget(w) => Part::Widget(w),
            Item::Clock => Part::Clock,
            Item::Start => Part::Start,
            Item::Apps => Part::Apps,
            Item::Separator(n) => Part::Separator(n),
        }
    }
}

pub(in crate::bar) struct Drag {
    pub(in crate::bar) item: Item,
    pub(in crate::bar) pointer: f32,
    pub(in crate::bar) grab: f32,
    pub(in crate::bar) landing: Option<Value>,
    pub(in crate::bar) lift: Value,
}

impl Preview {
    pub fn part_at(&self, x: f32, y: f32) -> Option<Part> {
        let spots = self.scene.place(true);
        let (sx, sy) = self.to_scene(x, y);
        let (top, bottom) = self.styles.look.body();
        if !(top..bottom).contains(&sy) {
            return None;
        }
        let inside = |p: Part| self.rect_of(p, &spots).is_some_and(|r| sx >= r.left && sx < r.right);
        let seps = self.config.layout.iter().filter(|i| matches!(i, Item::Separator(_))).map(|&i| Part::of(i));
        [Part::Clock, Part::Start, Part::Apps].into_iter().chain(seps).chain(Widget::ALL.into_iter().map(Part::Widget)).find(|&p| inside(p))
    }

    pub fn part_rect(&self, part: Part) -> Option<D2D_RECT_F> {
        let spots = self.scene.place(true);
        self.rect_of(part, &spots).map(|r| self.to_view(r, 0.0))
    }

    pub fn slot_at(&self, item: Item, x: f32, y: f32) -> usize {
        let spots = self.scene.place(true);
        let sx = self.to_scene(x, y).0 + self.painted - self.shift(true);
        let (mut centre, mut before) = (f32::MIN, 0);
        for &i in self.config.layout.iter().filter(|&&i| i != item) {
            if let Some(r) = self.rect_of(Part::of(i), &spots) {
                centre = (r.left + r.right) / 2.0;
            }
            if centre < sx {
                before += 1;
            }
        }
        before
    }

    pub fn grab(&mut self, item: Item, x: f32, y: f32) {
        if let Some(Drag { item: w, landing: Some(l), .. }) = self.drag.take() {
            let keys = self.keys(w);
            for e in self.scene.rows.iter_mut().flatten().filter(|e| keys.contains(&e.key)) {
                let v = e.dx.velocity() + l.velocity();
                e.dx.snap(e.dx.get() + l.get());
                e.dx.kick(v);
                e.dx.set(0.0);
            }
        }
        if self.anchor.take().is_some() {
            self.recentre.snap(self.painted);
            self.recentre.set(0.0);
        }
        let spots = self.scene.place(false);
        let Some(r) = self.rect_of(Part::of(item), &spots) else { return };
        let pointer = self.to_scene(x, y).0;
        if item == Item::Clock {
            self.anchor = Some(self.shift(false) + self.start_x(false));
        }
        let mut lift = Value::new(0.0, Spring::HOVER);
        lift.set(1.0);
        self.drag = Some(Drag { item, pointer: pointer + self.painted, grab: pointer - r.left, landing: None, lift });
    }

    pub fn drag_to(&mut self, x: f32, y: f32) {
        let sx = self.to_scene(x, y).0 + self.painted;
        if let Some(d) = self.drag.as_mut().filter(|d| d.landing.is_none()) {
            d.pointer = sx;
        }
    }

    pub(in crate::bar) fn shift(&self, target: bool) -> f32 {
        match self.anchor {
            Some(a) => a - self.start_x(target),
            None if target => 0.0,
            None => self.recentre.get(),
        }
    }

    pub(in crate::bar) fn start_x(&self, target: bool) -> f32 {
        self.scene.place(target).iter().find(|s| self.scene.elem(s).key == Key::Start).map_or(0.0, |s| s.x)
    }

    pub fn release(&mut self) {
        let spots = self.scene.place(false);
        let Some(dx) = self.drag.as_ref().filter(|d| d.landing.is_none()).map(|d| self.float_dx(d, &spots)) else { return };
        if self.anchor.is_some() {
            self.recentre.snap(self.shift(false));
            self.recentre.set(0.0);
            self.anchor = None;
        }
        if let Some(d) = &mut self.drag {
            let mut landing = Value::dip(dx, Spring::LAYOUT);
            landing.set(0.0);
            d.landing = Some(landing);
            d.lift.set(0.0);
        }
    }

    pub fn held(&self) -> Option<Item> {
        self.drag.as_ref().map(|d| d.item)
    }

    pub(in crate::bar) fn float_dx(&self, d: &Drag, spots: &[Spot]) -> f32 {
        if let Some(l) = d.landing {
            return l.get();
        }
        self.rect_of(Part::of(d.item), spots).map_or(0.0, |r| d.pointer - self.shift(false) - d.grab - r.left)
    }

    pub(in crate::bar) fn keys(&self, item: Item) -> Vec<Key> {
        match item {
            Item::Start => vec![Key::Start],
            Item::Clock => vec![Key::Clock],
            Item::Apps => self.apps.iter().cloned().chain([Key::AppsMark]).collect(),
            Item::Widget(w) => match key_of(w) {
                Some(k) => vec![k],
                None => [Key::Trash, Key::AddFolder].into_iter().chain(self.folders.iter().cloned()).collect(),
            },
            Item::Separator(n) => vec![Key::Sep(n)],
        }
    }

    pub(in crate::bar) fn rect_of(&self, part: Part, spots: &[Spot]) -> Option<D2D_RECT_F> {
        let (top, h) = self.styles.look.band();
        let full = |l: f32, r: f32| D2D_RECT_F { left: l, top, right: r, bottom: top + h };
        match part {
            Part::Clock => {
                let half = self.scene.clock.get();
                Some(full(-half, half))
            }
            part => {
                let keys = self.keys(part.item());
                let mut span: Option<(f32, f32)> = None;
                for s in spots {
                    let e = self.scene.elem(s);
                    if e.gone || !keys.contains(&e.key) {
                        continue;
                    }
                    let (l, r) = (s.x, s.x + s.w);
                    span = Some(span.map_or((l, r), |(a, b)| (a.min(l), b.max(r))));
                }
                let least = match part {
                    Part::Separator(_) => 12.0,
                    Part::Apps => paint::BTN,
                    _ => 0.0,
                };
                span.map(|(a, b)| {
                    let grow = ((least - (b - a)) / 2.0).max(0.0);
                    (a - grow, b + grow)
                })
                .filter(|(a, b)| b > a)
                .map(|(a, b)| full(a, b))
            }
        }
    }

    pub(in crate::bar) fn to_view(&self, r: D2D_RECT_F, grow: f32) -> D2D_RECT_F {
        let (cx, top, zoom) = self.view;
        let (l, t, rr, b) =
            (cx + r.left * zoom - grow, top + r.top * zoom - grow, cx + r.right * zoom + grow, top + r.bottom * zoom + grow);
        if self.edge.vertical() {
            D2D_RECT_F { left: t, top: l, right: b, bottom: rr }
        } else {
            D2D_RECT_F { left: l, top: t, right: rr, bottom: b }
        }
    }

    pub(in crate::bar) fn to_scene(&self, x: f32, y: f32) -> (f32, f32) {
        let (cx, top, zoom) = self.view;
        let (along, across) = if self.edge.vertical() { (y, x) } else { (x, y) };
        ((along - cx) / zoom, (across - top) / zoom)
    }
}
