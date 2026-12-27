//! The bar's window messages.

mod drag;
mod pointer;

pub(in crate::bar) use drag::*;

use super::*;

impl Bar {
    pub(in crate::bar) fn handle(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        if hwnd == self.preview.hwnd {
            if msg == WM_TIMER && self.preview.on_timer(wp.0) {
                return Some(LRESULT(0));
            }
            return self.handle_preview(msg, lp);
        }
        if hwnd == self.center_win.hwnd {
            if msg == WM_TIMER && self.center_win.on_timer(wp.0) {
                self.center_win.release();
                return Some(LRESULT(0));
            }
            return self.handle_center(msg, wp, lp);
        }
        if let Some(i) = self.start_wins.iter().position(|w| w.hwnd == hwnd) {
            if msg == WM_TIMER && self.start_wins[i].on_timer(wp.0) {
                self.start_wins[i].release();
                return Some(LRESULT(0));
            }
            return self.handle_start(i, msg, wp, lp);
        }
        if self.launcher.is(hwnd) {
            return self.handle_launcher(msg, wp, lp);
        }
        if hwnd == self.menu_win.hwnd {
            if msg == WM_TIMER && self.menu_win.on_timer(wp.0) {
                return Some(LRESULT(0));
            }
            return self.handle_menu(msg, wp, lp);
        }
        if hwnd == self.tip.hwnd {
            if msg == WM_TIMER && self.tip.on_timer(wp.0) {
                return Some(LRESULT(0));
            }
            return (msg == WM_MOUSEACTIVATE).then_some(LRESULT(MA_NOACTIVATE as isize));
        }
        if msg == self.shell_hook && msg != 0 {
            let code = wp.0 as u32 & !HSHELL_HIGHBIT;
            if matches!(code, HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWACTIVATED | HSHELL_WINDOWREPLACED) {
                let _ = self.refresh_tasks();
            }
            if code == HSHELL_WINDOWACTIVATED && self.config.shown(Widget::Keyboard) && self.read_keyboard() {
                self.redraw();
            }
            if code == HSHELL_WINDOWACTIVATED
                && let Some(n) = &self.notifs
            {
                n.recount();
            }
            return Some(LRESULT(0));
        }
        // Our own announcement to the tray icons' apps: Explorer has not restarted.
        if msg == self.taskbar_created && msg != 0 && wp.0 == notify_area::ANNOUNCE {
            return Some(LRESULT(0));
        }
        if msg == self.taskbar_created && msg != 0 {
            notify_area::raise();
            if self.others.is_some() {
                shell::hide_native_taskbar();
                self.guard = shell::guard_native_taskbar();
            }
            self.appbar = None;
            self.reserved = None;
            self.appbar = AppBar::register(self.hwnd, WM_APPBAR);
            self.update_reserve();
            return Some(LRESULT(0));
        }
        if msg == self.config_changed && msg != 0 {
            unsafe { SetTimer(Some(self.hwnd), TIMER_CONFIG, CONFIG_DELAY, None) };
            return Some(LRESULT(0));
        }
        match msg {
            WM_PAINT => {
                unsafe { _ = ValidateRect(Some(self.hwnd), None) };
                self.redraw();
            }
            WM_FRAME => self.frame(),
            WM_TIMER => match wp.0 {
                TIMER_TICK => self.tick(),
                TIMER_FRAME => self.frame(),
                TIMER_TIP => {
                    unsafe { _ = KillTimer(Some(self.hwnd), TIMER_TIP) };
                    self.show_tip();
                }
                TIMER_POPUP_TIP => self.show_pending_tip(),
                TIMER_PEEK => {
                    unsafe { _ = KillTimer(Some(self.hwnd), TIMER_PEEK) };
                    if let Some(Hit::App(i)) = self.hover {
                        self.open_peek(i);
                    }
                }
                TIMER_WATCH => self.watch(),
                TIMER_COLLAPSE => self.collapse(),
                TIMER_CONFIG => {
                    unsafe { _ = KillTimer(Some(self.hwnd), TIMER_CONFIG) };
                    self.reload_config();
                }
                TIMER_HIDE => {
                    unsafe { _ = KillTimer(Some(self.hwnd), TIMER_HIDE) };
                    self.hide_armed = false;
                    self.update_shown(false);
                }
                TIMER_INTENT => self.open_intent(),
                TIMER_ANIM => self.anim_frame(),
                TIMER_CAMEO => {
                    unsafe { _ = KillTimer(Some(self.hwnd), TIMER_CAMEO) };
                    self.cameo = None;
                    self.redraw();
                }
                TIMER_COVER => {
                    unsafe { _ = KillTimer(Some(self.hwnd), TIMER_COVER) };
                    COVER_DUE.store(false, Ordering::Relaxed);
                    self.check_cover();
                }
                _ => return None,
            },
            WM_MEDIA => {
                let had = self.music().is_some();
                let title = self.music().map(|n| n.title.clone());
                self.now = self.media.now();
                if self.music().map(|n| &n.title) != title.as_ref() {
                    self.title_scroll.snap(0.0);
                }
                self.art = self.media.thumbnail();
                self.tint = self.media.art_tint();
                self.draw_start();
                let playing = self.music().is_some_and(|n| n.playing);
                self.pause.set(if playing { 1.0 } else { 0.0 });
                if self.music().is_some() != had {
                    self.sync(true);
                }
                if self.pause.moving() {
                    self.kick();
                } else {
                    self.redraw();
                }
            }
            WM_APPBAR => {
                if wp.0 as u32 == ABN_FULLSCREENAPP {
                    let show = if lp.0 != 0 { SW_HIDE } else { SW_SHOWNOACTIVATE };
                    unsafe { _ = ShowWindow(self.hwnd, show) };
                } else if let Some(a) = &mut self.appbar {
                    a.on_callback(wp);
                }
            }
            WM_NOTIFIED => {
                let n = self.notifs.as_ref().and_then(Notifications::count);
                if n != self.live.notifications {
                    self.live.notifications = n;
                    self.redraw();
                }
            }
            WM_WEATHER => {
                self.live.weather = self.weather.as_ref().and_then(Feed::latest);
                self.redraw();
                self.draw_start();
                self.update_anim();
            }
            WM_START => self.on_start_news(),
            WM_WINKEY => {
                shell::claim_foreground();
                if wp.0 == WinKey::SPACE { self.toggle_launcher() } else { self.toggle_start() }
            }
            WM_FILES => self.on_files_news(),
            WM_PICKED => self.refresh_folders(),
            WM_SHELF => self.show_shelf(),
            WM_QUICK => self.on_quick(),
            WM_TRAY => {
                self.tray_icons = notify_area::icons();
                self.show_tray_menu();
                self.draw_center();
            }
            WM_FOLDER_ICONS => self.take_folder_icons(),
            WM_BIN => {
                let full = shell::recycle_bin_items() > 0;
                if full != self.trash_full {
                    self.trash_full = full;
                    self.redraw();
                }
            }
            WM_POWERBROADCAST => {
                if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC
                    && let Some(f) = &self.weather
                {
                    f.refresh();
                }
                return None;
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                if msg == WM_DISPLAYCHANGE && self.others.is_some() {
                    self.update_screens();
                }
                if self.others.is_none() && screens::find(&self.device).is_none() {
                    post(WM_CLOSE);
                    return Some(LRESULT(0));
                }
                let want = self.wanted_place();
                if (want.monitor, want.dpi) != (self.place.monitor, self.place.dpi) {
                    self.replace(true);
                }
            }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
                if !self.tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    self.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
                }
                if (self.dragging || self.pin_drag.is_some()) && wp.0 & MK_LBUTTON.0 as usize == 0 {
                    self.cancel_press();
                }
                let px = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
                self.pointer_px = Some(px);
                if self.opened_at.is_some_and(|(ax, ay)| (px.0 - ax).abs() > 3 || (px.1 - ay).abs() > 3) {
                    self.opened_at = None;
                }
                let (x, y) = self.dips(lp);
                self.pointer = Some((x, y));
                let (s, now) = (self.scale(), unsafe { GetMessageTime() } as u32);
                let (wx, wy) = (px.0 as f32 / s, px.1 as f32 / s);
                self.speed = self.last_move.map_or(0.0, |(x0, y0, t0)| (wx - x0).hypot(wy - y0) / now.wrapping_sub(t0).max(1) as f32);
                self.last_move = Some((wx, wy, now));
                if self.hide.target() != 0.0 || self.hide_armed {
                    self.update_shown(false);
                }
                if self.dragging
                    && let Some(s) = self.targets.iter().find(|s| self.scene.elem(s).key == Key::Sound).copied()
                {
                    self.set_volume(paint::volume_at(&s, x), true);
                }
                if let Some(d) = &self.pin_drag {
                    if !d.active && (x - d.start_x).abs() > DRAG_START {
                        self.hide_tip();
                        self.close_peek();
                        if let Some(d) = &mut self.pin_drag {
                            d.active = true;
                        }
                        self.release();
                        self.lift.snap(0.0);
                        self.lift.set(1.0);
                        self.hover = None;
                        self.set_hover_fx();
                    }
                    if self.pin_drag.as_ref().is_some_and(|d| d.active) {
                        let slot = self.drag_slot(x);
                        if let Some(d) = &mut self.pin_drag
                            && d.slot != slot
                        {
                            d.slot = slot;
                            self.sync(true);
                        }
                        self.kick();
                    }
                }
                let hover = self.hit(x, y);
                if hover != self.hover {
                    self.hover = hover;
                    self.hover_changed();
                }
                self.update_open();
            }
            WM_MOUSELEAVE => {
                self.tracking = false;
                self.last_move = None;
                self.pointer = None;
                self.pointer_px = None;
                self.opened_at = None;
                self.hover = None;
                self.hover_changed();
                self.update_open();
                self.update_shown(true);
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let (x, y) = self.dips(lp);
                let own = match (self.aim(x, y), &self.shelf, &self.shelf_wanted) {
                    (Some(Hit::Folder(i)), sh, wanted) => {
                        let lnk = self.folders.get(i).map(|f| f.lnk.as_str());
                        lnk.is_some() && (sh.as_ref().map(|s| s.lnk.as_str()) == lnk || wanted.as_ref().map(|w| w.0.as_str()) == lnk)
                    }
                    _ => false,
                };
                if self.menu.is_some() || ((self.shelf.is_some() || self.shelf_wanted.is_some()) && !own) {
                    self.close_menu();
                }
                // A press on the island that opened the centre closes it, and its click must not reopen it.
                self.center_shut = self.center.is_some() && self.aim(x, y) == Some(Hit::ControlCenter);
                self.tray_shut = self.tray_menu.is_some() && self.aim(x, y) == Some(Hit::Tray);
                self.start_shut = self.start.is_some() && self.aim(x, y) == Some(Hit::Start);
                self.close_panels();
                if self.tray_menu.is_some() {
                    self.close_menu();
                }
                if msg == WM_RBUTTONDOWN {
                    return Some(LRESULT(0));
                }
                self.hide_tip();
                self.pressed = self.aim(x, y);
                unsafe { SetCapture(self.hwnd) };
                if let Some(h) = self.pressed {
                    self.squeeze(h);
                }
                match self.pressed {
                    Some(Hit::Volume) => {
                        self.dragging = true;
                        if let Some(s) = self.targets.iter().find(|s| self.scene.elem(s).key == Key::Sound).copied() {
                            self.set_volume(paint::volume_at(&s, x), true);
                        }
                    }
                    Some(Hit::App(i)) if i < self.pinned_count() => {
                        let key = Key::App(self.list.apps[i].key.clone());
                        let grab = self.hit_rect(Hit::App(i)).map_or(0.0, |r| x - (r.left + r.right) / 2.0);
                        self.pin_drag = Some(PinDrag { key, folder: false, start_x: x, grab, active: false, slot: i, from: i });
                    }
                    Some(Hit::Folder(i)) => {
                        let key = Key::Folder(self.folders[i].lnk.clone());
                        let grab = self.hit_rect(Hit::Folder(i)).map_or(0.0, |r| x - (r.left + r.right) / 2.0);
                        self.pin_drag = Some(PinDrag { key, folder: true, start_x: x, grab, active: false, slot: i, from: i });
                    }
                    _ => {}
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = self.dips(lp);
                let pressed = self.pressed.take();
                let was_dragging = std::mem::take(&mut self.dragging);
                let pin_drag = self.pin_drag.take();
                unsafe { _ = ReleaseCapture() };
                self.release();
                match pin_drag {
                    Some(d) if d.active => self.drop_pin(d, x),
                    _ => {
                        if let Some(p) = pressed.filter(|p| !was_dragging && Some(*p) == self.aim(x, y)) {
                            self.click(p);
                        }
                    }
                }
                if was_dragging {
                    self.sync(true);
                }
                self.update_open();
                self.update_shown(true);
            }
            WM_CAPTURECHANGED => {
                if lp.0 != self.hwnd.0 as isize && (self.pressed.is_some() || self.dragging || self.pin_drag.is_some()) {
                    self.cancel_press();
                }
            }
            WM_RBUTTONUP => {
                let (x, y) = self.dips(lp);
                self.context_menu(self.hit(x, y), x);
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
                unsafe { _ = ScreenToClient(self.hwnd, &mut pt) };
                let s = self.scale();
                let p = self.view().to_scene(pt.x as f32 / s, pt.y as f32 / s);
                if within(self.elem_rect(&Key::Sound), Some(p)) {
                    self.hide_tip();
                    let notches = ((wp.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                    self.set_volume(self.level + notches * 0.02, false);
                }
            }
            WM_ENDSESSION if wp.0 != 0 && self.others.is_some() => {
                self.guard = None;
                shell::restore_native_taskbar();
            }
            // WM_DESTROY arrives re-entrantly while this borrow is held: clean up here.
            WM_CLOSE => {
                for t in [
                    TIMER_TICK,
                    TIMER_FRAME,
                    TIMER_TIP,
                    TIMER_PEEK,
                    TIMER_WATCH,
                    TIMER_COLLAPSE,
                    TIMER_CONFIG,
                    TIMER_HIDE,
                    TIMER_COVER,
                    TIMER_INTENT,
                    TIMER_ANIM,
                    TIMER_POPUP_TIP,
                ] {
                    unsafe { _ = KillTimer(Some(self.hwnd), t) };
                }
                (self.notifs, self.weather) = (None, None);
                self.center = None;
                (self.start, self.winkey) = (None, None);
                self.launcher = Default::default();
                self.quick = None;
                self.tray = None;
                shell::unwatch(std::mem::take(&mut self.bin_watch));
                self.ticker = None;
                self.write_trace();
                self.watch = None;
                self.peek = None;
                self.peek_out = None;
                self.drop_target = None;
                tasks::unregister_shell_hook(self.hwnd);
                self.appbar = None;
                if let Some(o) = &mut self.others {
                    o.close_all();
                    self.guard = None;
                    shell::restore_native_taskbar();
                }
                unsafe { _ = DestroyWindow(self.hwnd) };
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
