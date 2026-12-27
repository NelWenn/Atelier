//! Input: window messages, hit testing and hover.

use super::*;

impl App {
    pub(crate) fn handle(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_FRAME => self.frame(),
            WM_PAINT => {
                unsafe { _ = ValidateRect(Some(self.hwnd), None) };
                self.paint();
            }
            WM_SIZE if wp.0 == SIZE_MINIMIZED as usize => {
                self.clock_timer();
                self.show_layers(false);
            }
            WM_SIZE => {
                self.size = ((lp.0 & 0xFFFF) as u32, ((lp.0 >> 16) & 0xFFFF) as u32);
                let (w, h, dpi) = (self.size.0, self.size.1, self.dpi);
                if [&self.gpu, &self.stage_gpu].into_iter().flatten().any(|gpu| gpu.resize(w, h, dpi).is_err()) {
                    self.lose_gpu();
                }
                self.show_layers(true);
                let max = self.max_scroll();
                if self.scroll.target() > max {
                    self.scroll.snap(max);
                }
                self.clock_timer();
                self.preview.get_mut().refresh_clock();
                self.sync();
                let sides = self.slots.iter_mut().flat_map(|(_, s)| [&mut s.x, &mut s.w]);
                let stage = [&mut self.focus, &mut self.zoom, &mut self.dock_scroll];
                let chips = self.cc_shift.iter_mut().flat_map(|(.., x, y)| [x, y]).chain(&mut self.cc);
                for v in self.pill.iter_mut().chain(&mut self.mini).chain(&mut self.areas).chain(sides).chain(stage).chain(chips) {
                    v.snap(v.target());
                }
                self.changed();
            }
            WM_WINDOWPOSCHANGED => {
                self.place_layers();
                return None;
            }
            WM_SETTINGCHANGE if wp.0 == SPI_SETDESKWALLPAPER.0 as usize => {
                self.new_wallpaper();
                self.invalidate();
            }
            m if m == self.taskbar_created && m != 0 => {
                self.attach_desktop();
                self.invalidate();
            }
            WM_SETTINGCHANGE if lp.0 != 0 && unsafe { PCWSTR(lp.0 as *const u16).to_string() }.is_ok_and(|s| s == "ImmersiveColorSet") => {
                self.set_theme(apps_dark());
                self.invalidate();
            }
            WM_TIMER => match wp.0 {
                TIMER_CLOCK => self.tick_clock(),
                TIMER_WRITE => {
                    self.write();
                    self.changed();
                }
                TIMER_PANEL => self.panel_timer_fired(),
                TIMER_CARET => {
                    self.caret = !self.caret;
                    self.caret_ticks = self.caret_ticks.saturating_add(1);
                    if self.caret_ticks >= 10 {
                        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_CARET) };
                        self.caret = true;
                    }
                    if !self.ticker.as_ref().is_some_and(Ticker::running) {
                        self.paint_parts(self.overlay.is_invalid(), true);
                    }
                }
                _ => return None,
            },
            WM_APPS => {
                if self.take_loaded() {
                    self.changed();
                }
            }
            WM_MENU => self.invalidate(),
            WM_DISPLAYCHANGE => {
                self.s.screens = screens::list();
                self.new_wallpaper();
                self.changed();
            }
            WM_INPUTLANGCHANGE => {
                if self.preview.get_mut().refresh_clock() {
                    self.drop_ticking_arts();
                    self.paint_parts(self.overlay.is_invalid(), true);
                }
                return None;
            }
            WM_DEVICECHANGE => {
                let drives = options::drives();
                if drives != self.s.drives {
                    self.s.drives = drives;
                    self.changed();
                }
                return None;
            }
            WM_KILLFOCUS if self.edit.is_some() => {
                self.end_edit(false);
                self.changed();
            }
            WM_CHAR if self.edit.is_some() => self.type_char(wp.0 as u32),
            WM_MOUSEMOVE => {
                if !self.tracking_mouse {
                    let over = if self.overlay.is_invalid() { self.hwnd } else { self.overlay };
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: over,
                        dwHoverTime: 0,
                    };
                    self.tracking_mouse = unsafe { TrackMouseEvent(&mut track) }.is_ok();
                }
                let (x, y) = self.dips(lp);
                self.mouse = Some((x, y));
                let mut changed = match self.pressed {
                    Some(Press::Ctl(Ctl::Slider(s))) => self.slide(s, x),
                    Some(Press::Ctl(Ctl::Grip)) => self.drag_grip(x, y),
                    Some(Press::Ctl(Ctl::CcPick(c))) => self.drag_cc(c, x, y),
                    Some(Press::Ctl(Ctl::CcGrow(k))) => self.grow_cc(k, x, y),
                    Some(Press::Ctl(Ctl::CcRow(c))) => self.drag_row(c, x, y),
                    _ => false,
                };
                changed |= self.drag_move(x, y);
                changed |= self.update_hover();
                if changed {
                    self.changed();
                }
                self.panel_intent();
            }
            WM_MOUSELEAVE => {
                self.tracking_mouse = false;
                if self.pressed.is_none() && self.carry.is_none() {
                    self.mouse = None;
                    if self.update_hover() {
                        self.changed();
                    }
                    self.panel_intent();
                }
            }
            WM_LBUTTONDOWN => {
                let (x, y) = self.dips(lp);
                (self.mouse, self.press_at) = (Some((x, y)), (x, y));
                let hit = self.hit(x, y);
                if let Some(e) = &self.edit
                    && hit != Some(Hit::Ctl(Ctl::Field(e.owner, e.key)))
                {
                    self.end_edit(false);
                    self.changed();
                }
                if self.panel_open && !inside(&self.library().panel, x, y) {
                    self.open_panel(false);
                    if inside(&self.geo().stage, x, y) {
                        return Some(LRESULT(0));
                    }
                }
                let hit = self.hit(x, y);
                let press = match hit {
                    Some(Hit::Gear) => {
                        self.open_sheet(!self.sheet_open);
                        None
                    }
                    Some(Hit::Module(i)) => {
                        self.open_sheet(false);
                        self.show_module(i);
                        None
                    }
                    Some(Hit::Nav(i)) => {
                        self.select(i);
                        None
                    }
                    Some(Hit::Scrim) if !self.dialog => {
                        self.open_sheet(false);
                        None
                    }
                    Some(Hit::Scrim) => None,
                    Some(Hit::Ctl(c)) => Some(Press::Ctl(c)),
                    Some(Hit::Part(p)) => Some(Press::Part(p)),
                    Some(Hit::Stage) => Some(Press::Stage),
                    None => None,
                };
                if let Some(press) = press {
                    unsafe { SetCapture(self.hwnd) };
                    self.pressed = Some(press);
                    self.panel_intent();
                    if let Press::Ctl(Ctl::Slider(s)) = press {
                        self.size_was = self.s.cfg.size;
                        self.slide(s, x);
                    }
                    if press == Press::Ctl(Ctl::Grip) {
                        self.take_grip(x, y);
                    }
                    self.update_hover();
                    self.changed();
                }
            }
            // ReleaseCapture sends WM_CAPTURECHANGED at once, while the app is borrowed.
            WM_LBUTTONUP | WM_CAPTURECHANGED if self.pressed.is_some() || self.carry.is_some() => {
                let (pressed, carry) = (self.pressed.take(), self.carry.take());
                if msg == WM_LBUTTONUP {
                    unsafe { _ = ReleaseCapture() };
                }
                if let Some(carry) = carry {
                    self.drop_carry(carry);
                    if self.s.selected.is_some() {
                        self.select(WIDGETS);
                    }
                } else if self.cc_drag.is_some() || self.row_drag.is_some() || matches!(pressed, Some(Press::Ctl(Ctl::CcGrow(_)))) {
                    self.cc_drop();
                } else if let Some(Press::Ctl(Ctl::Slider(slide))) = pressed {
                    if slide == Slide::Size { self.size_done() } else { self.commit() }
                } else if msg == WM_LBUTTONUP {
                    let (x, y) = self.dips(lp);
                    match (pressed, self.hit(x, y)) {
                        (Some(Press::Ctl(c)), Some(Hit::Ctl(h))) if h == c => self.activate(c),
                        (Some(Press::Part(p)), Some(Hit::Part(h))) if h == p => {
                            self.s.selected = Some(stage::item(p));
                            if self.s.selected == Some(Item::Widget(Widget::Folders)) {
                                self.s.folders = items::pinned();
                            }
                            self.select(WIDGETS);
                            self.reveal_tile();
                        }
                        (Some(Press::Stage), Some(Hit::Stage)) if self.module != 0 => self.cc_sel = None,
                        (Some(Press::Stage), Some(Hit::Stage)) if self.page == WIDGETS => self.s.selected = None,
                        _ => {}
                    }
                }
                self.update_hover();
                self.changed();
                self.panel_intent();
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) & 0xFFFF) as u16 as i16;
                let (d, direct) = (-(delta as f32) / 120.0 * 64.0, delta % 120 != 0);
                let leaf = self.mouse.is_some_and(|(x, y)| inside(&self.geo().leaf, x, y));
                if !self.scroll_library(d, direct) && !self.scroll_list(d, direct) && !self.scroll_dock(d, direct) && leaf {
                    self.scroll_by(d, direct);
                }
            }
            WM_KEYDOWN if self.edit.is_some() => {}
            WM_CLOSE if self.hold_close() => {}
            WM_KEYDOWN
                if unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 && !self.dialog && self.carry.is_none() && self.pressed.is_none() =>
            {
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                let shown = self.module <= LAUNCHER_MODULE && !self.sheet_open;
                match (VIRTUAL_KEY(wp.0 as u16), shift) {
                    (VK_Z, false) if shown => self.step_history(true),
                    (VK_Y, _) | (VK_Z, true) if shown => self.step_history(false),
                    (VK_S, _) if self.s.cfg != self.s.saved => self.save(),
                    _ => return None,
                }
            }
            WM_KEYDOWN if self.dialog => match VIRTUAL_KEY(wp.0 as u16) {
                VK_ESCAPE => self.answer(Ctl::Stay),
                VK_RETURN => self.answer(Ctl::Keep),
                _ => return None,
            },
            WM_KEYDOWN => {
                let n = PAGES.len();
                match VIRTUAL_KEY(wp.0 as u16) {
                    VK_ESCAPE if self.sheet_open => self.open_sheet(false),
                    key if (CC_MODULE..=LAUNCHER_MODULE).contains(&self.module)
                        && !self.sheet_open
                        && self.carry.is_none()
                        && self.pressed.is_none() =>
                    {
                        if !self.cc_key(key) {
                            return None;
                        }
                    }
                    _ if self.module != 0 || self.sheet_open => return None,
                    VK_LEFT => self.select((self.page + n - 1) % n),
                    VK_RIGHT => self.select((self.page + 1) % n),
                    VK_UP => self.scroll_by(-64.0, false),
                    VK_DOWN => self.scroll_by(64.0, false),
                    VK_PRIOR => self.scroll_by(-self.dims().1 * 0.5, false),
                    VK_NEXT => self.scroll_by(self.dims().1 * 0.5, false),
                    VK_ESCAPE if self.panel_open || self.panel_timer == Some(true) => self.open_panel(false),
                    VK_DELETE | VK_BACK
                        if self.page == WIDGETS
                            && self.carry.is_none()
                            && matches!(self.s.selected, Some(Item::Widget(_) | Item::Separator(_))) =>
                    {
                        self.activate(Ctl::Remove);
                        self.update_hover();
                        self.changed();
                    }
                    VK_ESCAPE if self.s.menu.is_some() => {
                        self.s.menu = None;
                        self.changed();
                    }
                    VK_ESCAPE if self.carry.is_none() && self.leaf().is_some() => {
                        self.fold();
                        self.update_hover();
                        self.changed();
                    }
                    _ => return None,
                }
            }
            WM_SETCURSOR
                if (lp.0 & 0xFFFF) as u32 == HTCLIENT
                    && (self.hover == Some(Hit::Ctl(Ctl::Grip)) || self.pressed == Some(Press::Ctl(Ctl::Grip))) =>
            {
                let cursor = if self.dock_edge().vertical() { IDC_SIZEWE } else { IDC_SIZENS };
                unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
                return Some(LRESULT(1));
            }
            WM_SETCURSOR
                if (lp.0 & 0xFFFF) as u32 == HTCLIENT
                    && (matches!(self.hover, Some(Hit::Ctl(Ctl::CcGrow(_))))
                        || matches!(self.pressed, Some(Press::Ctl(Ctl::CcGrow(_))))) =>
            {
                let cursor = IDC_SIZENWSE;
                unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
                return Some(LRESULT(1));
            }
            WM_GETMINMAXINFO => {
                let info = unsafe { &mut *(lp.0 as *mut MINMAXINFO) };
                let scale = self.dpi / 96.0;
                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                _ = unsafe { GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) };
                let (work, gap) = (mi.rcWork, (FIT_GAP * scale) as i32);
                let at_most = |min: f32, room: i32| if room > 0 { ((min * scale) as i32).min(room) } else { (min * scale) as i32 };
                info.ptMinTrackSize =
                    POINT { x: at_most(MIN_SIZE.0, work.right - work.left - gap), y: at_most(MIN_SIZE.1, work.bottom - work.top - gap) };
                // Without a caption, Windows would maximize over the taskbar: the work area, past it by the frame.
                let (frame, screen) = (frame_px(self.hwnd), mi.rcMonitor);
                info.ptMaxPosition = POINT { x: work.left - screen.left - frame, y: work.top - screen.top - frame };
                info.ptMaxSize = POINT { x: work.right - work.left + 2 * frame, y: work.bottom - work.top + 2 * frame };
            }
            WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP => {
                return self.caption_input(msg, wp);
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    pub(crate) fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if self.dialog {
            return self.dialog_hit(x, y);
        }
        if y < TOP {
            if inside(&self.gear_rect(), x, y) {
                return Some(Hit::Gear);
            }
            return self.module_rects().iter().position(|r| inside(r, x, y)).map(Hit::Module);
        }
        if self.sheet_open {
            return self.sheet_hit(x, y);
        }
        if self.module > LAUNCHER_MODULE {
            return None;
        }
        if self.module != 0 {
            return self.centre_hit(x, y);
        }
        if self.page == WIDGETS
            && let Some(hit) = self.library_hit(x, y)
        {
            return hit;
        }
        if let Some(hit) = self.capsule_hit(x, y) {
            return hit;
        }
        if let Some(hit) = self.opener_hit(x, y) {
            return Some(hit);
        }
        if inside(&self.geo().stage, x, y) {
            return self.stage_hit(x, y);
        }
        self.drawer_hit(x, y)
    }

    pub(crate) fn update_hover(&mut self) -> bool {
        self.relayout();
        let hit = self.mouse.and_then(|(x, y)| self.hit(x, y));
        let hover = match (self.carry, self.pressed) {
            (Some(_), _) => None,
            (_, Some(Press::Ctl(Ctl::Slider(s)))) => Some(Hit::Ctl(Ctl::Slider(s))),
            (_, Some(Press::Ctl(c))) => hit.filter(|&h| h == Hit::Ctl(c)),
            (_, Some(Press::Part(p))) => hit.filter(|&h| h == Hit::Part(p)),
            (_, Some(Press::Stage)) => None,
            _ => hit,
        };
        let moved = std::mem::replace(&mut self.hover, hover) != hover;
        if moved {
            self.try_hover();
        }
        self.aim_badge() || moved
    }
}
