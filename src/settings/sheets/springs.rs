//! Sheet transitions: cross-fading leaves and sliding blocks.

use super::*;

pub(crate) struct Pages {
    pub(crate) leaving: Option<(Leaf, f32, f32)>,
    pub(crate) leave: Value,
    pub(crate) enter: Value,
    pub(crate) rise: Value,
}

impl Pages {
    pub(crate) fn new() -> Pages {
        Pages {
            leaving: None,
            leave: Value::new(0.0, PAGE_OUT),
            enter: Value::new(1.0, Spring::FADE),
            rise: Value::dip(0.0, Spring::LAYOUT),
        }
    }

    // Interrupted, the more visible leaf leaves; heading back turns it around.
    pub(crate) fn switch(&mut self, from: Leaf, to: Leaf, scroll: f32) -> f32 {
        let (leave, enter) = (self.leave, self.enter);
        let back = self.leaving.filter(|l| l.0 == to);
        if back.is_some() || enter.get() >= leave.get() {
            self.leaving = Some((from, scroll, self.rise.get()));
            self.leave = enter;
        }
        self.leave.set_with(0.0, PAGE_OUT);
        let (scroll, rise) = match back {
            Some((_, scroll, rise)) => {
                self.enter = leave;
                (scroll, rise)
            }
            None => {
                self.enter = Value::new(0.0, Spring::FADE);
                (0.0, RISE)
            }
        };
        self.enter.set_with(1.0, Spring::FADE);
        self.rise.snap(rise);
        self.rise.set(0.0);
        scroll
    }

    pub(crate) fn appear(&mut self) {
        self.enter = Value::new(0.0, Spring::FADE);
        self.enter.set(1.0);
        self.rise.snap(RISE);
        self.rise.set(0.0);
    }

    pub(crate) fn fold(&mut self, from: Leaf, scroll: f32) {
        self.leaving = Some((from, scroll, self.rise.get()));
        self.leave = self.enter;
        self.leave.set_with(0.0, PAGE_OUT);
    }
}

#[derive(Clone)]
pub(crate) struct Slot {
    pub(crate) x: Value,
    pub(crate) y: Value,
    pub(crate) w: Value,
    pub(crate) h: Value,
    pub(crate) shown: Value,
    pub(crate) dim: Value,
    pub(crate) parent: Option<Key>,
    pub(crate) last: Vec<(D2D_RECT_F, El)>,
}

impl Slot {
    pub(crate) fn going(&self) -> bool {
        self.shown.target() == 0.0 && self.shown.get() > 0.002
    }
}

pub(crate) fn place(slots: &mut Vec<(Key, Slot)>, page: &Layout) {
    let fresh = slots.is_empty();
    slots.retain(|(_, s)| s.shown.target() > 0.0 || s.shown.moving());
    for (k, s) in slots.iter_mut() {
        if !page.items.iter().any(|&(_, el)| key_of(el) == Some(*k)) {
            s.shown.set(0.0);
        }
    }
    let mut panel = None;
    for (i, &(r, el)) in page.items.iter().enumerate() {
        let Some(key) = key_of(el) else { continue };
        if let El::Panel(_) = el {
            panel = Some(key);
        }
        let parent = if matches!(el, El::Line(..)) { panel } else { None };
        let riders = page.items[i + 1..].iter().take_while(|(_, e)| matches!(e, El::Ctl(_)));
        let last: Vec<_> = std::iter::once((r, el)).chain(riders.copied()).collect();
        let dim = lit(dimmed(el));
        match slots.iter_mut().find(|(k, _)| *k == key) {
            Some((_, s)) => {
                s.x.set(r.left);
                s.y.set(r.top);
                s.w.set(r.right - r.left);
                s.h.set(r.bottom - r.top);
                s.shown.set(1.0);
                s.dim.set(dim);
                (s.parent, s.last) = (parent, last);
            }
            None => {
                let mut shown = Value::new(lit(fresh), Spring::FADE);
                shown.set(1.0);
                let dip = |v: f32| Value::dip(v, Spring::LAYOUT);
                let (x, y, w, h) = (dip(r.left), dip(r.top), dip(r.right - r.left), dip(r.bottom - r.top));
                slots.push((key, Slot { x, y, w, h, shown, dim: Value::new(dim, Spring::FADE), parent, last }));
            }
        }
    }
}
