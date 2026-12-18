//! Dragging pins along the bar, and drops from Explorer.

use super::*;

pub(in crate::bar) struct PinDrag {
    pub(in crate::bar) key: Key,
    pub(in crate::bar) folder: bool,
    pub(in crate::bar) start_x: f32,
    pub(in crate::bar) grab: f32,
    pub(in crate::bar) active: bool,
    pub(in crate::bar) slot: usize,
    pub(in crate::bar) from: usize,
}

pub(in crate::bar) fn chain<'a>(
    names: impl Iterator<Item = &'a String>,
    slot: usize,
    pin: fn(&str, Option<usize>) -> Option<usize>,
) -> bool {
    let (mut at, mut any) = (slot, false);
    for n in names {
        if let Some(i) = pin(n, Some(at)) {
            (at, any) = (i + 1, true);
        }
    }
    any
}

impl Bar {
    pub(in crate::bar) fn slot_at(&self, x: f32, row: impl Fn(&Key) -> bool) -> usize {
        self.targets.iter().filter(|s| row(&self.scene.elem(s).key)).filter(|s| s.x + s.w / 2.0 < x).count()
    }

    pub(in crate::bar) fn drag_slot(&self, x: f32) -> usize {
        let Some(d) = &self.pin_drag else { return 0 };
        let x = x - d.grab;
        if d.folder {
            self.slot_at(x, |k| matches!(k, Key::Folder(_)) && *k != d.key)
        } else {
            let n = self.slot_at(x, |k| matches!(k, Key::App(a) if self.is_pinned(a)) && *k != d.key);
            n.min(self.pinned_count().saturating_sub(1))
        }
    }

    pub(in crate::bar) fn drop_target_at(&self, x: f32, y: f32, folders: bool) -> Option<(bool, usize)> {
        let (top, bottom) = self.styles.look.body();
        if !(top..bottom).contains(&y) {
            return None;
        }
        let span = |row: &dyn Fn(&Key) -> bool| {
            self.targets
                .iter()
                .filter(|s| row(&self.scene.elem(s).key))
                .fold(None, |acc: Option<(f32, f32)>, s| Some(acc.map_or((s.x, s.x + s.w), |(a, b)| (a.min(s.x), b.max(s.x + s.w)))))
        };
        let apps = span(&|k| matches!(k, Key::App(_) | Key::Room(true)))
            .or_else(|| span(&|k| *k == Key::AppsMark).map(|(a, _)| (a - BTN / 2.0, a + BTN / 2.0)));
        if let Some((a, b)) = apps
            && x >= a - BTN / 2.0
            && x < b + BTN / 2.0
        {
            let slot = self.slot_at(x, |k| matches!(k, Key::App(a) if self.is_pinned(a)));
            return Some((true, slot.min(self.pinned_count())));
        }
        if folders
            && let Some((a, b)) = span(&|k| matches!(k, Key::Folder(_) | Key::Trash | Key::Room(false) | Key::AddFolder))
            && x >= a - BTN / 2.0
            && x < b + BTN / 2.0
        {
            let slot = self.slot_at(x, |k| matches!(k, Key::Folder(_)));
            return Some((false, slot.min(self.folders.len())));
        }
        None
    }

    pub(in crate::bar) fn on_drag(&mut self, e: DragEvent) -> drop::Answer {
        match e {
            DragEvent::Over { x, y, folders } => {
                if !self.dragged_in {
                    self.dragged_in = true;
                    self.update_shown(false);
                }
                let (bx, by) = self.screen_to_scene(x, y);
                let bin = self.on_trash(bx, by);
                self.hover_trash(bin);
                let target = if bin { None } else { self.drop_target_at(bx, by, folders) };
                if target != self.room {
                    self.room = target;
                    self.sync(true);
                }
                match (bin, target) {
                    (true, _) => drop::Answer::Bin,
                    (false, Some(_)) => drop::Answer::Pin,
                    (false, None) => drop::Answer::No,
                }
            }
            DragEvent::Leave => {
                self.dragged_in = false;
                self.hover_trash(false);
                if self.room.take().is_some() {
                    self.sync(true);
                }
                self.update_shown(true);
                drop::Answer::No
            }
            DragEvent::Drop { x, y, items } => {
                self.dragged_in = false;
                self.hover_trash(false);
                self.update_shown(true);
                let (bx, by) = self.screen_to_scene(x, y);
                if self.on_trash(bx, by) {
                    if self.room.take().is_some() {
                        self.sync(true);
                    }
                    return drop::Answer::Bin;
                }
                let target = self.drop_target_at(bx, by, items.iter().any(|i| i.is_folder));
                self.room = None;
                let done = match target {
                    Some((true, slot)) => chain(items.iter().map(|i| &i.parsing_name), slot, pins::pin_item),
                    Some((false, slot)) => chain(items.iter().filter(|i| i.is_folder).map(|i| &i.parsing_name), slot, pins::pin_folder),
                    None => false,
                };
                if done {
                    let _ = self.refresh_tasks();
                    self.refresh_folders();
                }
                self.sync(true);
                if done { drop::Answer::Pin } else { drop::Answer::No }
            }
        }
    }

    pub(in crate::bar) fn land(&mut self, d: &PinDrag, x: f32) {
        let now = self.scene.place(false).into_iter().find(|s| self.scene.elem(s).key == d.key).map(|s| s.x);
        if let (Some(at), Some(e)) = (now, self.scene.find_mut(&d.key)) {
            let shift = (x - d.grab - BTN / 2.0) - at;
            let v = e.dx.velocity();
            e.dx.snap(e.dx.get() + shift);
            e.dx.kick(v);
            e.dx.set(0.0);
        }
        let l = self.lift.get();
        let mut scale = Value::new(1.0 + 0.14 * l, Spring::PRESS);
        scale.set(1.0);
        self.press_fx.insert(Hover::Elem(d.key.clone()), scale);
        let mut rise = Value::dip(-5.0 * l, Spring::LAYOUT);
        rise.set(0.0);
        self.rise_fx.insert(Hover::Elem(d.key.clone()), rise);
        self.lift.snap(0.0);
        self.kick();
    }

    pub(in crate::bar) fn drop_pin(&mut self, d: PinDrag, x: f32) {
        self.land(&d, x);
        if d.slot != d.from {
            if d.folder {
                let mut order: Vec<String> = self.folders.iter().map(|f| f.lnk.clone()).collect();
                if d.from < order.len() {
                    let moved = order.remove(d.from);
                    order.insert(d.slot.min(order.len()), moved);
                    pins::reorder_folders(&order);
                }
                self.refresh_folders();
            } else {
                let pinned = self.pinned_count();
                let mut order: Vec<String> = self.list.apps.iter().take(pinned).filter_map(|a| a.pinned.clone()).collect();
                if d.from < order.len() {
                    let moved = order.remove(d.from);
                    order.insert(d.slot.min(order.len()), moved);
                    pins::reorder(&order);
                }
                let _ = self.refresh_tasks();
            }
        }
        self.sync(true);
    }

    pub(in crate::bar) fn cancel_press(&mut self) {
        self.pressed = None;
        self.release();
        self.dragging = false;
        if let Some(d) = self.pin_drag.take().filter(|d| d.active) {
            if let Some((x, _)) = self.pointer {
                self.land(&d, x);
            }
            self.sync(true);
        }
        if unsafe { GetCapture() } == self.hwnd {
            unsafe { _ = ReleaseCapture() };
        }
        self.update_open();
        self.kick();
        self.update_shown(true);
    }
}
