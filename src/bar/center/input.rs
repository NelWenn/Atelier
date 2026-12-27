//! The centre's pointer and keys, and what each control does.

use super::*;
use crate::sys::quick::{Ask, Radio};
use crate::sys::tray::Click;

impl Bar {
    pub(in crate::bar) fn handle_center(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => self.close_center(),
            WM_MOUSEMOVE => {
                let (x, y) = self.center_win.dips(lp);
                let Some(c) = &mut self.center else { return Some(LRESULT(0)) };
                if let Some(ctl) = c.drag {
                    self.drag_slider(ctl, x, y);
                    return Some(LRESULT(0));
                }
                if !c.tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.center_win.hwnd,
                        dwHoverTime: 0,
                    };
                    c.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
                }
                let hit = c.hit(x, y);
                if c.set_hover(hit) {
                    self.kick();
                    let tip =
                        hit.and_then(|h| Some((self.center_tip(h)?, self.popup_cell(&self.center_win, self.center.as_ref()?.rect_of(h)?))));
                    self.want_tip(tip);
                }
            }
            WM_MOUSELEAVE => {
                if let Some(c) = &mut self.center {
                    c.tracking = false;
                    if c.drag.is_none() && c.set_hover(None) {
                        self.kick();
                    }
                }
                self.want_tip(None);
            }
            WM_LBUTTONDOWN => {
                let (x, y) = self.center_win.dips(lp);
                let Some(c) = &mut self.center else { return Some(LRESULT(0)) };
                let hit = c.hit(x, y);
                // An open power menu takes the next click: on it, or anywhere to close it.
                if c.power.target() > 0.0 && !matches!(hit, Some(Ctl::Sleep | Ctl::Restart | Ctl::ShutDown | Ctl::Power)) {
                    c.power.set(0.0);
                    self.kick();
                    return Some(LRESULT(0));
                }
                c.pressed = hit;
                if matches!(hit, Some(Ctl::Bright | Ctl::Volume)) {
                    c.drag = hit;
                    unsafe { SetCapture(self.center_win.hwnd) };
                    if let Some(ctl) = hit {
                        self.drag_slider(ctl, x, y);
                    }
                    return Some(LRESULT(0));
                }
                self.draw_center();
            }
            WM_RBUTTONUP => {
                let (x, y) = self.center_win.dips(lp);
                if let Some(Ctl::Tray(i)) = self.center.as_ref().and_then(|c| c.hit(x, y)) {
                    self.tray_click(i, Click::Right);
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = self.center_win.dips(lp);
                let Some(c) = &mut self.center else { return Some(LRESULT(0)) };
                let pressed = c.pressed.take();
                if c.drag.take().is_some() {
                    unsafe { _ = ReleaseCapture() };
                    self.draw_center();
                    return Some(LRESULT(0));
                }
                match pressed.filter(|p| c.hit(x, y) == Some(*p)) {
                    Some(ctl) => self.act(ctl),
                    None => self.draw_center(),
                }
            }
            WM_CAPTURECHANGED => {
                if let Some(c) = &mut self.center {
                    c.drag = None;
                }
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
                unsafe { _ = ScreenToClient(self.center_win.hwnd, &mut pt) };
                let client = LPARAM(((pt.y as u16 as isize) << 16) | pt.x as u16 as isize);
                let (x, y) = self.center_win.dips(client);
                let notches = ((wp.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                match self.center.as_ref().and_then(|c| c.hit(x, y)) {
                    Some(Ctl::Volume) => self.set_volume(self.level + notches * 0.02, true),
                    Some(Ctl::Bright) => {
                        let now = self.center.as_ref().and_then(|c| c.bright.or(c.state.brightness)).unwrap_or(0.5);
                        self.set_brightness(now + notches * 0.05);
                    }
                    _ => return Some(LRESULT(0)),
                }
                self.draw_center();
            }
            WM_KEYDOWN if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE => self.step_back(),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    // Esc: the power menu, a page, an open section, then the centre itself.
    fn step_back(&mut self) {
        let Some(c) = &mut self.center else { return };
        if c.power.target() > 0.0 {
            c.power.set(0.0);
        } else if c.page.target() > 0.0 {
            c.page.set(0.0);
        } else if let Some(e) = c.expand.iter_mut().find(|e| e.target() > 0.0) {
            e.set(0.0);
        } else {
            return self.close_center();
        }
        self.kick();
    }

    fn drag_slider(&mut self, ctl: Ctl, x: f32, y: f32) {
        let Some((r, thick, vertical)) = self.center.as_ref().and_then(|c| c.track(ctl)) else { return };
        let inset = if thick { 12.0 } else { 8.0 };
        let v = if vertical {
            (r.bottom - y) / (r.bottom - r.top).max(1.0)
        } else {
            (x - r.left - inset) / (r.right - r.left - 2.0 * inset).max(1.0)
        }
        .clamp(0.0, 1.0);
        match ctl {
            Ctl::Volume => self.set_volume(v, true),
            _ => self.set_brightness(v),
        }
        self.draw_center();
    }

    fn set_brightness(&mut self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        if let Some(c) = &mut self.center {
            c.bright = Some(v);
        }
        if let Some(q) = &self.quick {
            q.ask(Ask::Brightness(v));
        }
    }

    fn leave(&mut self, then: impl FnOnce(&Bar)) {
        self.close_center();
        then(self);
    }

    fn act(&mut self, ctl: Ctl) {
        let mode = self.center.as_ref().map_or(Mode::Islands, |c| c.mode);
        match ctl {
            Ctl::Toggle(tog) => self.flip(tog),
            Ctl::More(Tog::Wifi) if mode == Mode::Strip => self.expand(0),
            Ctl::More(Tog::Wifi) => {
                if let Some(c) = &mut self.center {
                    c.page.set(1.0);
                }
                if let Some(q) = &self.quick {
                    q.ask(Ask::Scan);
                }
            }
            Ctl::More(_) => self.leave(|_| shell::open_uri("ms-settings:bluetooth")),
            Ctl::Output | Ctl::Sound => self.leave(|_| shell::open_uri("ms-settings:sound")),
            Ctl::Mixer => self.leave(|_| shell::open_volume_mixer()),
            Ctl::Prev => self.media.send(Command::Previous),
            Ctl::Play => self.media.send(Command::TogglePlayPause),
            Ctl::Next => self.media.send(Command::Next),
            Ctl::Player => {
                let window = self.music().and_then(|n| n.window);
                self.leave(|_| window.into_iter().for_each(tasks::focus_window));
            }
            Ctl::Overflow => {
                self.close_center();
                self.open_tray_menu();
            }
            Ctl::Tray(i) => self.tray_click(i, Click::Left),
            Ctl::Argus => self.leave(|b| apps::open_task_manager(&b.config.task_manager)),
            Ctl::Settings => self.leave(|_| shell::open_uri("ms-settings:")),
            Ctl::Lock => self.leave(|_| power::lock()),
            Ctl::Power if mode == Mode::Strip => self.expand(4),
            Ctl::Power => {
                if let Some(c) = &mut self.center {
                    c.power.set(if c.power.target() > 0.0 { 0.0 } else { 1.0 });
                }
            }
            Ctl::Sleep => self.leave(|_| power::sleep()),
            Ctl::Restart => self.leave(|_| power::restart()),
            Ctl::ShutDown => self.leave(|_| power::shut_down()),
            Ctl::Back => {
                if let Some(c) = &mut self.center {
                    c.page.set(0.0);
                }
            }
            Ctl::Radio => self.flip(Tog::Wifi),
            Ctl::Net(i) => {
                let net = self.center.as_ref().and_then(|c| c.state.networks.get(i as usize).cloned());
                match net {
                    Some(n) if n.connected => {}
                    Some(n) if n.known => {
                        if let Some(q) = &self.quick {
                            q.ask(Ask::Connect(n.ssid));
                        }
                    }
                    // A new network needs its password: Windows' own list asks for it.
                    _ => self.leave(|_| shell::open_uri("ms-availablenetworks:")),
                }
            }
            Ctl::Disconnect => {
                if let Some(q) = &self.quick {
                    q.ask(Ask::Disconnect);
                }
            }
            Ctl::WifiSettings => self.leave(|_| shell::open_uri("ms-settings:network-wifi")),
            Ctl::Rescan => {
                if let Some(q) = &self.quick {
                    q.ask(Ask::Scan);
                }
            }
            Ctl::Head(s) => self.expand(s as usize),
            Ctl::Pause => self.flip(Tog::Focus),
            Ctl::Extend => {
                self.pomodoro.left += 300.0;
                self.live.pomodoro = self.pomodoro.view(&self.styles);
                self.redraw();
            }
            Ctl::Bright | Ctl::Volume => {}
        }
        self.kick();
        self.draw_center();
    }

    // One strip section open at a time.
    fn expand(&mut self, s: usize) {
        let Some(c) = &mut self.center else { return };
        let open = c.expand[s].target() == 0.0;
        for (i, e) in c.expand.iter_mut().enumerate() {
            e.set(if i == s && open { 1.0 } else { 0.0 });
        }
        if open
            && s == 0
            && let Some(q) = &self.quick
        {
            q.ask(Ask::Scan);
        }
    }

    // A toggle with a public API switches in place; the others open their page of Windows' settings.
    fn flip(&mut self, tog: Tog) {
        let Some(c) = &mut self.center else { return };
        let radio = |on: Option<bool>| on.map(|on| !on);
        match tog {
            Tog::Wifi | Tog::Bluetooth => {
                let (state, which, page) = match tog {
                    Tog::Wifi => (&mut c.state.wifi, Radio::Wifi, "ms-settings:network-wifi"),
                    _ => (&mut c.state.bluetooth, Radio::Bluetooth, "ms-settings:bluetooth"),
                };
                match radio(*state) {
                    Some(on) => {
                        *state = Some(on);
                        if let Some(q) = &self.quick {
                            q.ask(Ask::Radio(which, on));
                        }
                    }
                    None => return self.leave(|_| shell::open_uri(page)),
                }
            }
            Tog::Hotspot => match radio(c.state.hotspot) {
                Some(on) => {
                    c.state.hotspot = Some(on);
                    if let Some(q) = &self.quick {
                        q.ask(Ask::Hotspot(on));
                    }
                }
                None => return self.leave(|_| shell::open_uri("ms-settings:network-mobilehotspot")),
            },
            Tog::Focus => self.click(Hit::Timer),
            Tog::Airplane => return self.leave(|_| shell::open_uri("ms-settings:network-airplanemode")),
            Tog::Night => return self.leave(|_| shell::open_uri("ms-settings:nightlight")),
            Tog::Energy => return self.leave(|_| shell::open_uri("ms-settings:batterysaver")),
            Tog::Access => return self.leave(|_| shell::open_uri("ms-settings:easeofaccess")),
            Tog::Cast => return self.leave(|_| shell::open_cast()),
            Tog::Edit => return self.leave(|_| shell::open_settings_app()),
        }
        let focus = self.pomodoro.running();
        if let Some(c) = &mut self.center {
            c.sync(focus, false);
        }
    }

    fn tray_click(&mut self, i: u8, how: Click) {
        self.want_tip(None);
        let Some(key) = self.tray_icons.get(i as usize).map(|t| t.key.clone()) else { return };
        let mut pt = POINT::default();
        unsafe { _ = GetCursorPos(&mut pt) };
        crate::sys::tray::click(&key, how, (pt.x, pt.y));
    }

    // The names of the icon-only buttons.
    fn center_tip(&self, ctl: Ctl) -> Option<String> {
        let open = |s: u8| self.center.as_ref().is_some_and(|c| c.expand[s as usize].target() > 0.0);
        let text = match ctl {
            Ctl::Argus => return Some(self.task_manager.clone()),
            Ctl::Tray(i) => return self.tray_icons.get(i as usize).map(|t| t.tip.clone()).filter(|t| !t.is_empty()),
            Ctl::Settings => "Paramètres",
            Ctl::Lock => "Verrouiller",
            Ctl::Power => "Alimentation",
            Ctl::Prev => "Morceau précédent",
            Ctl::Next => "Morceau suivant",
            Ctl::Play if self.music().is_some_and(|n| n.playing) => "Pause",
            Ctl::Play => "Lecture",
            Ctl::Rescan => "Actualiser",
            Ctl::Back => "Revenir",
            Ctl::More(Tog::Wifi) => "Réseaux Wi-Fi",
            Ctl::More(_) => "Paramètres Bluetooth",
            Ctl::Head(s) if open(s) => "Afficher moins",
            Ctl::Head(_) => "Afficher plus",
            Ctl::Overflow => "Tâches de fond",
            _ => return None,
        };
        Some(t(text).to_owned())
    }
}
