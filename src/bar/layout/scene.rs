//! The scene: two rows spreading from the clock, every width and gap a spring.

use std::collections::HashMap;

use crate::motion::{Spring, Value};

pub const PAD: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Start,
    Music,
    Usage,
    Sound,
    Controls,
    Battery,
    Network,
    Disk,
    Timer,
    WorldClock,
    Keyboard,
    Notifications,
    Weather,
    Search,
    AddFolder,
    Clock,
    App(String),
    Folder(String),
    Trash,
    Sep(u8),
    AppsMark,
    Room(bool),
}

impl Key {
    fn row(&self) -> u8 {
        match self {
            Key::App(_) | Key::Room(true) => 1,
            Key::Folder(_) | Key::Trash | Key::Room(false) | Key::AddFolder => 2,
            _ => 0,
        }
    }

    fn gap(&self, inner: Option<&Key>, pad: f32) -> f32 {
        if *self == Key::AppsMark {
            return 0.0;
        }
        let Some(inner) = inner else { return pad };
        match (inner.row(), self.row()) {
            // At the default padding of 6: 6 between elements, 2 between icons, 10 around a row.
            (a, b) if a != 0 && a == b => pad / 3.0,
            (0, 0) => pad,
            _ => pad * 5.0 / 3.0,
        }
    }
}

pub struct Elem {
    pub key: Key,
    pub w: Value,
    pub gap: Value,
    pub dx: Value,
    pub show: Value,
    pub gone: bool,
}

impl Elem {
    fn moving(&self) -> bool {
        self.w.moving() || self.gap.moving() || self.dx.moving() || self.show.moving()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub row: usize,
    pub i: usize,
    pub x: f32,
    pub w: f32,
}

pub struct Scene {
    pub pad: f32,
    pub rows: [Vec<Elem>; 2],
    pub clock: Value,
}

impl Scene {
    pub fn new(clock_w: f32) -> Scene {
        Scene { pad: PAD, rows: [Vec::new(), Vec::new()], clock: Value::dip(clock_w / 2.0, Spring::LAYOUT) }
    }

    pub fn elem(&self, s: &Spot) -> &Elem {
        &self.rows[s.row][s.i]
    }

    pub fn find(&self, key: &Key) -> Option<&Elem> {
        self.rows.iter().flatten().find(|e| &e.key == key)
    }

    pub fn find_mut(&mut self, key: &Key) -> Option<&mut Elem> {
        self.rows.iter_mut().flatten().find(|e| &e.key == key)
    }

    #[cfg(test)]
    pub fn sync(&mut self, side: Side, wanted: &[(Key, f32)], animate: bool) {
        let other: Vec<(Key, f32)> =
            self.rows[1 - side as usize].iter().filter(|e| !e.gone).map(|e| (e.key.clone(), e.w.target())).collect();
        match side {
            Side::Left => self.sync_both([wanted, &other], animate),
            Side::Right => self.sync_both([&other, wanted], animate),
        }
    }

    pub fn sync_both(&mut self, wanted: [&[(Key, f32)]; 2], animate: bool) {
        let before: HashMap<Key, f32> = (0..2).flat_map(|r| self.positions(r)).collect();
        let order: [Vec<Key>; 2] = [0, 1].map(|r| self.rows[r].iter().map(|e| e.key.clone()).collect());
        let mut old: [Vec<Option<Elem>>; 2] = [0, 1].map(|r| std::mem::take(&mut self.rows[r]).into_iter().map(Some).collect());
        for r in 0..2 {
            self.rows[r] = Self::next_row(r, wanted[r], &order, &mut old, animate, self.pad);
        }
        if animate {
            for r in 0..2 {
                for (p, slot) in old[r].iter_mut().enumerate() {
                    let Some(mut e) = slot.take() else { continue };
                    e.gone = true;
                    e.w.set_with(0.0, Spring::LAYOUT);
                    e.gap.set_with(0.0, Spring::LAYOUT);
                    e.show.set_with(0.0, Spring::FADE);
                    let next = &mut self.rows[r];
                    let at = order[r][..p].iter().rev().find_map(|k| next.iter().position(|n| &n.key == k)).map_or(0, |i| i + 1);
                    next.insert(at, e);
                }
            }
        }
        for r in 0..2 {
            for (key, x) in self.positions(r) {
                if let Some(&was) = before.get(&key)
                    && let Some(e) = self.rows[r].iter_mut().find(|e| e.key == key)
                {
                    let shift = was - x;
                    if shift.abs() > 0.01 {
                        let dx = e.dx.get();
                        let v = e.dx.velocity();
                        e.dx.snap(dx + shift);
                        e.dx.kick(v);
                        e.dx.set(0.0);
                    }
                }
            }
            if !animate {
                for e in &mut self.rows[r] {
                    e.dx.snap(0.0);
                }
            }
        }
    }

    fn next_row(
        r: usize,
        wanted: &[(Key, f32)],
        order: &[Vec<Key>; 2],
        old: &mut [Vec<Option<Elem>>; 2],
        animate: bool,
        pad: f32,
    ) -> Vec<Elem> {
        let mut next: Vec<Elem> = Vec::with_capacity(wanted.len() + 2);
        for (k, (key, w)) in wanted.iter().enumerate() {
            let gap = key.gap(k.checked_sub(1).map(|j| &wanted[j].0), pad);
            let mut found = None;
            for row in [r, 1 - r] {
                if found.is_none() {
                    found = order[row].iter().position(|o| o == key).and_then(|p| old[row][p].take());
                }
            }
            let e = match found {
                Some(mut e) => {
                    e.gone = false;
                    e.w.set_with(*w, Spring::LAYOUT);
                    e.gap.set_with(gap, Spring::LAYOUT);
                    e.show.set_with(1.0, Spring::APPEAR);
                    if !animate {
                        e.w.snap(*w);
                        e.gap.snap(gap);
                        e.show.snap(1.0);
                    }
                    e
                }
                None if animate => {
                    let mut e = Elem {
                        key: key.clone(),
                        w: Value::dip(0.0, Spring::LAYOUT),
                        gap: Value::dip(0.0, Spring::LAYOUT),
                        dx: Value::dip(0.0, Spring::LAYOUT),
                        show: Value::new(0.0, Spring::APPEAR),
                        gone: false,
                    };
                    e.w.set(*w);
                    e.gap.set(gap);
                    e.show.set(1.0);
                    e
                }
                None => Elem {
                    key: key.clone(),
                    w: Value::dip(*w, Spring::LAYOUT),
                    gap: Value::dip(gap, Spring::LAYOUT),
                    dx: Value::dip(0.0, Spring::LAYOUT),
                    show: Value::new(1.0, Spring::APPEAR),
                    gone: false,
                },
            };
            next.push(e);
        }
        next
    }

    fn positions(&self, r: usize) -> Vec<(Key, f32)> {
        let half = self.clock.get();
        let mut edge = half;
        self.rows[r]
            .iter()
            .map(|e| {
                edge += e.gap.get();
                let w = e.w.get();
                let x = if r == 0 { -edge - w } else { edge } + e.dx.get();
                edge += w;
                (e.key.clone(), x)
            })
            .collect()
    }

    pub fn step(&mut self, dt: f32) -> (bool, bool) {
        let mut moving = self.clock.step(dt);
        let mut dropped = false;
        for row in &mut self.rows {
            for e in row.iter_mut() {
                moving |= e.w.step(dt) | e.gap.step(dt) | e.dx.step(dt) | e.show.step(dt);
            }
            let before = row.len();
            row.retain(|e| !(e.gone && !e.moving()));
            dropped |= row.len() != before;
        }
        (moving, dropped)
    }

    pub fn place(&self, target: bool) -> Vec<Spot> {
        let v = |x: &Value| if target { x.target() } else { x.get() };
        let half = v(&self.clock);
        let mut spots = Vec::with_capacity(self.rows[0].len() + self.rows[1].len());
        for (r, row) in self.rows.iter().enumerate() {
            let mut edge = half;
            for (i, e) in row.iter().enumerate() {
                edge += v(&e.gap);
                let w = v(&e.w);
                let dx = if target { 0.0 } else { e.dx.get() };
                let x = if r == 0 { -edge - w } else { edge } + dx;
                edge += w;
                if !(target && e.gone) {
                    spots.push(Spot { row: r, i, x, w });
                }
            }
        }
        spots
    }

    pub fn extents(&self, target: bool) -> (f32, f32) {
        let v = |x: &Value| if target { x.target() } else { x.get() };
        let half = v(&self.clock);
        let span = |row: &Vec<Elem>| row.iter().map(|e| v(&e.gap) + v(&e.w)).sum::<f32>();
        (-(half + span(&self.rows[0])) - self.pad, half + span(&self.rows[1]) + self.pad)
    }
}

pub fn span(wanted: &[(Key, f32)], pad: f32) -> f32 {
    wanted.iter().enumerate().map(|(k, (key, w))| key.gap(k.checked_sub(1).map(|j| &wanted[j].0), pad) + w).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(s: &mut Scene) {
        let mut t = 0.0;
        while s.step(1.0 / 60.0).0 {
            t += 1.0 / 60.0;
            assert!(t < 5.0, "never settled");
        }
    }

    fn apps(keys: &[&str]) -> Vec<(Key, f32)> {
        keys.iter().map(|k| (Key::App((*k).into()), 44.0)).collect()
    }

    fn assert_packed(s: &Scene) {
        for r in 0..2 {
            let mut spots: Vec<Spot> = s.place(false).into_iter().filter(|p| p.row == r && s.elem(p).dx.get().abs() < 0.001).collect();
            spots.sort_by(|a, b| a.x.total_cmp(&b.x));
            for w in spots.windows(2) {
                assert!(w[0].x + w[0].w <= w[1].x + 0.01, "overlap: {:?} {:?}", w[0], w[1]);
            }
        }
    }

    #[test]
    fn opening_an_app_never_overlaps_and_settles_packed() {
        let mut s = Scene::new(126.0);
        s.sync(Side::Left, &apps(&["a", "b"]), false);
        s.sync(Side::Left, &apps(&["a", "new", "b"]), true);
        for _ in 0..40 {
            s.step(1.0 / 60.0);
            assert_packed(&s);
        }
        settle(&mut s);
        let x: Vec<f32> = s.place(false).iter().map(|p| p.x).collect();
        assert!((x[0] - x[1] - 46.0).abs() < 0.02 && (x[1] - x[2] - 46.0).abs() < 0.02, "{x:?}");
    }

    #[test]
    fn closing_an_app_shrinks_it_where_it_was() {
        let mut s = Scene::new(126.0);
        s.sync(Side::Right, &apps(&["a", "b", "c"]), false);
        s.sync(Side::Right, &apps(&["a", "c"]), true);
        assert_eq!(s.rows[1].len(), 3, "b stays while it leaves");
        assert!(s.rows[1][1].gone && s.rows[1][1].key == Key::App("b".into()));
        settle(&mut s);
        assert_eq!(s.rows[1].len(), 2);
        let (_, right) = s.extents(false);
        assert!((right - (63.0 + 6.0 + 44.0 + 2.0 + 44.0 + PAD)).abs() < 0.02, "{right}");
    }

    #[test]
    fn reordering_slides_from_the_drawn_place() {
        let mut s = Scene::new(126.0);
        s.sync(Side::Right, &apps(&["a", "b", "c"]), false);
        let before: Vec<f32> = s.place(false).iter().map(|p| p.x).collect();
        s.sync(Side::Right, &apps(&["c", "a", "b"]), true);
        for p in s.place(false) {
            let k = &s.elem(&p).key;
            let was = match k {
                Key::App(n) if n == "a" => before[0],
                Key::App(n) if n == "b" => before[1],
                _ => before[2],
            };
            assert!((p.x - was).abs() < 0.01, "{k:?} jumped");
        }
        settle(&mut s);
        let order: Vec<Key> = s.rows[1].iter().map(|e| e.key.clone()).collect();
        assert_eq!(order, apps(&["c", "a", "b"]).into_iter().map(|a| a.0).collect::<Vec<_>>());
        assert!(s.rows[1].iter().all(|e| e.dx.get() == 0.0));
    }

    #[test]
    fn growing_keeps_the_clock_side_still() {
        let mut s = Scene::new(126.0);
        s.sync(Side::Left, &[(Key::Music, 44.0)], false);
        let right_edge = |s: &Scene| s.place(false).iter().find(|p| s.elem(p).key == Key::Music).map(|p| p.x + p.w).unwrap();
        let edge = right_edge(&s);
        s.sync(Side::Left, &[(Key::Music, 300.0)], true);
        for _ in 0..30 {
            s.step(1.0 / 60.0);
            assert!((right_edge(&s) - edge).abs() < 0.001, "the art moved");
        }
    }

    #[test]
    fn a_new_screen_jumps_everything_into_place() {
        let mut s = Scene::new(126.0);
        s.sync(Side::Right, &[(Key::Sound, 206.0), (Key::Controls, 122.0)], false);
        s.sync(Side::Right, &[(Key::Sound, 44.0), (Key::Controls, 122.0)], false);
        assert!(s.rows[1].iter().all(|e| !e.w.moving() && !e.gap.moving()), "left mid-move without frames");
        assert_eq!(s.rows[1][0].w.get(), 44.0);
    }

    #[test]
    fn spots_are_refreshed_once_a_leaving_element_is_gone() {
        let mut s = Scene::new(126.0);
        s.sync(Side::Left, &apps(&["a", "b", "c"]), false);
        s.sync(Side::Left, &apps(&["a", "c"]), true);
        let mut dropped = false;
        for _ in 0..240 {
            dropped |= s.step(1.0 / 60.0).1;
        }
        assert!(dropped, "the ghost is reported when it goes");
        for p in s.place(true) {
            assert!(p.i < s.rows[p.row].len());
        }
    }

    #[test]
    fn gaps_follow_neighbours() {
        let row = [(Key::Sep(1), 5.0), (Key::Usage, 44.0), (Key::Sep(2), 5.0), (Key::Folder("d".into()), 44.0), (Key::Trash, 44.0)];
        assert_eq!(span(&row, PAD), 6.0 + 5.0 + 6.0 + 44.0 + 6.0 + 5.0 + 10.0 + 44.0 + 2.0 + 44.0);
    }
}
