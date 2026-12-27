//! Showing and hiding: auto-hide, smart hiding when covered, the reserved area.

use super::*;

impl Bar {
    pub(in crate::bar) fn update_reserve(&mut self) {
        let p = self.place;
        let px = match self.config.visibility {
            Visibility::Always => ((p.margin + p.thick * p.size + RESERVE_GAP) * self.scale()).round() as i32,
            _ => 0,
        };
        let want = Some((p.edge, p.monitor, px));
        if want != self.reserved
            && let Some(a) = &mut self.appbar
        {
            a.set(p.edge, p.monitor, px);
            self.reserved = want;
        }
    }

    pub(in crate::bar) fn slide(&mut self, out: bool) {
        let t = if out { 1.0 } else { 0.0 };
        if self.hide.target() != t {
            self.hide.set(t);
            self.kick();
            self.update_anim();
        }
    }

    pub(in crate::bar) fn engaged(&self) -> bool {
        self.pointer.is_some()
            || self.dragged_in
            || self.menu.is_some()
            || self.center.is_some()
            || self.start.is_some()
            || self.tray_menu.is_some()
            || self.shelf.is_some()
            || self.peek.is_some()
            || self.pressed.is_some()
            || self.dragging
            || self.pin_drag.is_some()
            || self.music_open
            || self.sound_open
    }

    pub(in crate::bar) fn update_shown(&mut self, delay: bool) {
        if self.next.is_some() {
            return;
        }
        let shown = visible(self.config.visibility, self.engaged(), self.covered);
        if shown || !delay {
            if self.hide_armed {
                unsafe { _ = KillTimer(Some(self.hwnd), TIMER_HIDE) };
                self.hide_armed = false;
            }
            self.slide(!shown);
        } else {
            unsafe { SetTimer(Some(self.hwnd), TIMER_HIDE, HIDE_DELAY, None) };
            self.hide_armed = true;
        }
    }

    pub(in crate::bar) fn set_watch(&mut self) {
        let smart = self.config.visibility == Visibility::Smart;
        if smart != self.watch.is_some() {
            self.watch = if smart { tasks::watch_windows(Some(on_window_event)) } else { None };
            self.covered = false;
        }
        if let Some(w) = &mut self.watch {
            w.follow(tasks::foreground_pid());
        }
    }

    pub(in crate::bar) fn cover_area(&self) -> RECT {
        let r = self.bar_px(self.view_at(0.0), true);
        RECT { left: self.win.left + r.left, top: self.win.top + r.top, right: self.win.left + r.right, bottom: self.win.top + r.bottom }
    }

    pub(in crate::bar) fn check_cover(&mut self) {
        let Some(w) = &mut self.watch else { return };
        w.follow(tasks::foreground_pid());
        let covered = tasks::covered(self.cover_area(), unsafe { GetCurrentProcessId() });
        if covered != self.covered {
            self.covered = covered;
            self.update_shown(false);
        }
    }
}
