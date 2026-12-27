//! Editing the control centre by hand: picking, dragging, resizing on the stage, and reordering the leaf's rows.

use super::*;

impl App {
    // An element picked on the stage: ringed, and its leaf opens on its row.
    pub(crate) fn cc_select(&mut self, c: Cc) {
        self.cc_sel = Some(c);
        self.cat[CC_SECT] = Some(if c.foot() { 3 } else { 1 });
        if !c.foot() {
            self.s.cc_open = Some(c);
        }
        self.sync();
        self.reveal(Key::Line(Line::Cc(c)));
        self.reveal_tile();
    }

    pub(crate) fn cc_row(&mut self, c: Cc) {
        self.cc_sel = cc::shown(&self.s.cfg, c).then_some(c);
        if !c.foot() && cc::shown(&self.s.cfg, c) {
            self.s.cc_open = (self.s.cc_open != Some(c)).then_some(c);
            self.sync();
            self.reveal(Key::Line(Line::Cc(c)));
        }
    }

    pub(crate) fn cc_hide(&mut self, c: Cc) {
        if cc::shown(&self.s.cfg, c) {
            cc::toggle(&mut self.s.cfg, c);
        }
        if self.cc_sel == Some(c) {
            self.cc_sel = None;
        }
        self.commit();
    }

    // Delete hides the picked element; Escape closes the open list or lets go of the element, then folds the leaf.
    pub(crate) fn cc_key(&mut self, key: VIRTUAL_KEY) -> bool {
        match key {
            VK_DELETE | VK_BACK => match self.cc_sel {
                Some(c) => self.cc_hide(c),
                None => return false,
            },
            VK_ESCAPE if self.s.menu.is_some() => self.s.menu = None,
            VK_ESCAPE if self.cc_sel.is_some() => self.cc_sel = None,
            VK_ESCAPE if self.leaf().is_some() => self.fold(),
            _ => return false,
        }
        self.update_hover();
        self.changed();
        true
    }

    // It takes the place in the order that lands closest to where it is held; off the panel it hides.
    pub(crate) fn drag_cc(&mut self, c: Cc, x: f32, y: f32) -> bool {
        if self.cc_drag.is_none() {
            if (x - self.press_at.0).hypot(y - self.press_at.1) <= DRAG_START {
                return false;
            }
            let Some((_, r)) = self.cc_items(false).into_iter().find(|(d, _)| *d == c) else { return false };
            self.cc_drag = Some((c, (self.press_at.0 - r.left, self.press_at.1 - r.top), (r.right - r.left, r.bottom - r.top)));
            self.cc_sel = None;
        }
        let foot = c.foot();
        let was = cc::order(&self.s.cfg, foot);
        let mut list = was.clone();
        if inside(&inflate(self.panel_rect(), 24.0), x, y) {
            list = self.nearest_order(c, &was, (x, y));
        } else {
            list.retain(|&d| d != c);
        }
        if list != was {
            cc::set_order(&mut self.s.cfg, foot, &list);
            // Back from off the panel, it keeps the size it had.
            if let (Cc::Item(k), false) = (c, was.contains(&c)) {
                let size = cc::size(&self.last, k);
                cc::set_size(&mut self.s.cfg, k, size);
            }
        }
        true
    }

    // Every place is laid out for real, so tiles of any size settle without flickering between two orders.
    fn nearest_order(&self, c: Cc, was: &[Cc], (x, y): (f32, f32)) -> Vec<Cc> {
        let Some((_, grab, (w, h))) = self.cc_drag else { return was.to_vec() };
        let (left, top, z) = (self.cc[0].target(), self.cc[1].target(), self.cc[2].target().max(0.01));
        let held = ((x - grab.0 + w / 2.0 - left) / z, (y - grab.1 + h / 2.0 - top) / z);
        let mut cfg = self.s.cfg.clone();
        let mut off = |list: &[Cc]| {
            cc::set_order(&mut cfg, c.foot(), list);
            let (_, _, items) = seam::panel_items(&cfg);
            items.iter().find(|(key, _)| *key == c.key()).map_or(f32::MAX, |(_, r)| (mid(*r).0 - held.0).hypot(mid(*r).1 - held.1))
        };
        // A new place must be clearly closer than the current one.
        let now = if was.contains(&c) { off(was) - 10.0 } else { f32::MAX };
        let (mut best, mut least) = (was.to_vec(), now);
        let others: Vec<Cc> = was.iter().copied().filter(|&d| d != c).collect();
        for i in 0..=others.len() {
            let mut list = others.clone();
            list.insert(i, c);
            let d = off(&list);
            if d < least {
                (best, least) = (list, d);
            }
        }
        best
    }

    // The resize corner: the allowed size closest to where the pointer is, live.
    pub(crate) fn grow_cc(&mut self, k: usize, x: f32, y: f32) -> bool {
        let Some((_, r)) = self.cc_items(false).into_iter().find(|(d, _)| *d == Cc::Item(k)) else { return false };
        let z = self.cc[2].target().max(0.01);
        let now = cc::size(&self.s.cfg, k);
        let (cols, rows) = cc::cells(now);
        let unit = |len: f32, n: usize| (len / z - 8.0 * (n - 1) as f32) / n as f32;
        let (uw, uh) = (unit(r.right - r.left, cols), unit(r.bottom - r.top, rows));
        let span = |n: usize, u: f32| n as f32 * u + 8.0 * (n - 1) as f32;
        let (want_w, want_h) = ((x - r.left) / z, (y - r.top) / z);
        let off = |s: &str| {
            let (c, r) = cc::cells(s);
            (span(c, uw) - want_w).abs() + (span(r, uh) - want_h).abs()
        };
        let best = CC_ITEMS[k].sizes.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b)));
        match best {
            Some(s) if s != now => {
                cc::set_size(&mut self.s.cfg, k, s);
                true
            }
            _ => false,
        }
    }

    // A shown row follows the pointer; past the middle of another, they trade places.
    pub(crate) fn drag_row(&mut self, c: Cc, x: f32, y: f32) -> bool {
        let at = y + self.scroll.target();
        let was = cc::order(&self.s.cfg, c.foot());
        let rows: Vec<(Cc, D2D_RECT_F)> = self.laid.as_ref().map_or_else(Vec::new, |(_, l)| {
            l.items.iter().filter_map(|&(r, el)| if let El::Line(Line::Cc(d), _) = el { Some((d, r)) } else { None }).collect()
        });
        if self.row_drag.is_none() {
            if (x - self.press_at.0).hypot(y - self.press_at.1) <= DRAG_START || !was.contains(&c) {
                return false;
            }
            let Some(&(_, r)) = rows.iter().find(|(d, _)| *d == c) else { return false };
            self.row_drag = Some((c, at - r.top));
            self.s.cc_open = None;
        }
        let Some(me) = was.iter().position(|&d| d == c) else { return true };
        let over = rows.iter().find(|(d, r)| *d != c && r.top <= at && at < r.bottom);
        if let Some((i, r)) = over.and_then(|(d, r)| Some((was.iter().position(|e| e == d)?, r))) {
            let half = (r.top + r.bottom) / 2.0;
            if (i > me && at > half) || (i < me && at < half) {
                let mut list = was.clone();
                list.remove(me);
                list.insert(i, c);
                cc::set_order(&mut self.s.cfg, c.foot(), &list);
            }
        }
        true
    }

    // A gesture ends: one undo step for all it changed.
    pub(crate) fn cc_drop(&mut self) {
        (self.cc_drag, self.row_drag) = (None, None);
        if self.s.cfg != self.last {
            self.commit();
        }
    }
}
