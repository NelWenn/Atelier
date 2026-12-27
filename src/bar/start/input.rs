//! The menu's pointer and keys: typing searches, arrows walk through what shows, pins are dragged into order.

use super::*;
use crate::sys::start as source;

// How far a press travels before it drags a pin.
const SLACK: f32 = 6.0;

impl Ctl {
    fn in_sheet(self) -> bool {
        use Ctl::*;
        matches!(self, Lock | Sleep | Restart | ShutDown | Open | Admin | TogglePin | Reveal)
    }
}

impl Start {
    fn open_sheet(&mut self, sheet: Sheet, at: (f32, f32)) {
        (self.sheet, self.sheet_at, self.sel) = (sheet, at, None);
        self.sheet_in.set(1.0);
    }

    fn scroll_by(&mut self, dips: f32) -> bool {
        let to = (self.scroll.target() + dips).clamp(0.0, self.scroll_max);
        let moves = to != self.scroll.target();
        self.scroll.set(to);
        moves
    }

    // To the nearest control that way; past an edge, the list scrolls or the pins turn their page.
    fn steer(&mut self, dx: f32, dy: f32, data: &Data) {
        let sheet = self.sheet_in.target() > 0.0;
        let reach = |c: Ctl| if sheet { c.in_sheet() } else { !matches!(c, Ctl::Search | Ctl::Clear | Ctl::Page(_)) };
        let middle = |r: &D2D_RECT_F| ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let Some(from) = self.sel.and_then(|c| self.rect_of(c)) else {
            let first = |want: fn(Ctl) -> bool| self.hits.iter().map(|h| h.0).find(|&c| reach(c) && want(c));
            self.sel = first(|c| matches!(c, Ctl::Pin(_))).or_else(|| first(|_| true));
            return;
        };
        let (x, y) = middle(&from);
        let cost = |r: &D2D_RECT_F| {
            let (cx, cy) = middle(r);
            let along = (cx - x) * dx + (cy - y) * dy;
            (along > 6.0).then(|| along + 2.5 * ((cx - x) * dy).abs().max(((cy - y) * dx).abs()))
        };
        let best = self
            .hits
            .iter()
            .filter(|(c, _)| reach(*c) && Some(*c) != self.sel)
            .filter_map(|(c, r)| Some((*c, cost(r)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c);
        match (self.sel, best) {
            (Some(Ctl::App(_)), to) if dy != 0.0 && !matches!(to, Some(Ctl::App(_))) && self.scroll_by(dy * 92.0) => {}
            (Some(Ctl::Pin(_)), to) if dx != 0.0 && !matches!(to, Some(Ctl::Pin(_))) => {
                let page = self.page as i32 + dx as i32;
                if (0..self.pages(data) as i32).contains(&page) {
                    self.go_page(page as usize, data);
                    self.sel = data.pinned.get(self.page * self.grid().per_page()).map(|&a| Ctl::Pin(a as u16));
                } else if to.is_some() {
                    self.sel = to;
                }
            }
            (_, Some(_)) => self.sel = best,
            _ => {}
        }
    }
}

impl Bar {
    fn start_at(&self, i: usize, lp: LPARAM) -> (f32, f32) {
        let (x, y) = self.start_wins[i].dips(lp);
        let slab = self.start.as_ref().and_then(|s| s.slabs.get(i));
        slab.map_or((x, y), |s| (x + s.left, y + s.top))
    }

    // `i`: which of the menu's windows; the first has the keyboard.
    pub(in crate::bar) fn handle_start(&mut self, i: usize, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let done = Some(LRESULT(0));
        match msg {
            WM_MOUSEACTIVATE if i > 0 => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_ACTIVATE if i == 0 && (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => self.close_start(),
            WM_CLOSE => self.close_start(),
            WM_MOUSEMOVE => {
                let at = self.start_at(i, lp);
                let hwnd = self.start_wins[i].hwnd;
                let Some(s) = &mut self.start else { return done };
                if s.drag.is_some() {
                    self.drag_pin(at);
                    return done;
                }
                if s.tracking != Some(i) {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    s.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok().then_some(i);
                }
                let hit = s.hit(at.0, at.1);
                if s.set_hover(hit) {
                    let tip = hit.and_then(|h| Some((self.start_tip(h)?, self.start_cell(i, h)?)));
                    self.want_tip(tip);
                    self.kick();
                }
            }
            WM_MOUSELEAVE => {
                if let Some(s) = self.start.as_mut().filter(|s| s.tracking == Some(i)) {
                    s.tracking = None;
                    if s.drag.is_none() && s.set_hover(None) {
                        self.kick();
                    }
                    self.want_tip(None);
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let at = self.start_at(i, lp);
                let hwnd = self.start_wins[i].hwnd;
                self.want_tip(None);
                let Some(s) = &mut self.start else { return done };
                let hit = s.hit(at.0, at.1);
                // An open sheet takes the next click: on it, or anywhere to close it.
                if s.sheet_in.target() > 0.0 && !hit.is_some_and(|h| h == Ctl::Sheet || h.in_sheet()) {
                    s.sheet_in.set(0.0);
                    self.kick();
                    return done;
                }
                (s.pressed, s.sel) = (hit, None);
                if let Some(Ctl::Pin(app)) = hit {
                    s.drag = Some(Drag { app: app.into(), slot: 0, active: false, from: at, at });
                    unsafe { SetCapture(hwnd) };
                }
                self.draw_start();
            }
            WM_LBUTTONUP => {
                let at = self.start_at(i, lp);
                let Some(s) = &mut self.start else { return done };
                let pressed = s.pressed.take();
                let order = s.drag.as_ref().filter(|d| d.active).map(|_| s.order(&self.start_data));
                if s.drag.take().is_some() {
                    unsafe { _ = ReleaseCapture() };
                }
                if let Some(order) = order {
                    self.start_data.set_order(&order);
                    self.draw_start();
                    self.kick();
                } else if let Some(ctl) = pressed.filter(|p| s.hit(at.0, at.1) == Some(*p)) {
                    self.start_act(ctl);
                } else {
                    self.draw_start();
                }
            }
            WM_CAPTURECHANGED => {
                if let Some(s) = &mut self.start {
                    s.drag = None;
                }
            }
            WM_RBUTTONUP => {
                let at = self.start_at(i, lp);
                self.want_tip(None);
                let Some(s) = &mut self.start else { return done };
                match s.hit(at.0, at.1) {
                    Some(Ctl::Pin(a) | Ctl::App(a)) => s.open_sheet(Sheet::App(a), at),
                    Some(Ctl::File(f)) => s.open_sheet(Sheet::File(f), at),
                    _ => s.sheet_in.set(0.0),
                }
                self.draw_start();
                self.kick();
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
                unsafe { _ = ScreenToClient(self.start_wins[i].hwnd, &mut pt) };
                let at = self.start_at(i, LPARAM(((pt.y as u16 as isize) << 16) | pt.x as u16 as isize));
                self.wheel_start(((wp.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0, at);
            }
            WM_CHAR => {
                let Some(c) = char::from_u32(wp.0 as u32).filter(|c| !c.is_control()) else { return done };
                let Some(s) = &mut self.start else { return done };
                let query = format!("{}{c}", s.query);
                if !query.trim().is_empty() && query.chars().count() <= 80 {
                    s.set_query(query, &self.start_data);
                    self.draw_start();
                    self.kick();
                }
            }
            WM_KEYDOWN => self.start_key(VIRTUAL_KEY(wp.0 as u16)),
            _ => return None,
        }
        done
    }

    fn start_key(&mut self, key: VIRTUAL_KEY) {
        let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0;
        let Some(s) = &mut self.start else { return };
        let data = &self.start_data;
        match key {
            VK_ESCAPE => {
                if s.sheet_in.target() > 0.0 {
                    s.sheet_in.set(0.0);
                } else if !s.query.is_empty() {
                    s.set_query(String::new(), data);
                } else if s.view != View::Home {
                    s.go(View::Home);
                } else {
                    return self.close_start();
                }
            }
            VK_BACK if !s.query.is_empty() => {
                let mut query = std::mem::take(&mut s.query);
                query.pop();
                s.set_query(if ctrl { String::new() } else { query }, data);
            }
            VK_BACK => s.go(View::Home),
            VK_LEFT => s.steer(-1.0, 0.0, data),
            VK_RIGHT => s.steer(1.0, 0.0, data),
            VK_UP => s.steer(0.0, -1.0, data),
            VK_DOWN => s.steer(0.0, 1.0, data),
            VK_TAB if s.look.style == Style::Panes => {
                let to = 1 - s.sort as u8;
                return self.start_act(Ctl::Sort(to));
            }
            VK_TAB if s.look.style != Style::Classic => {
                let n = if s.look.style == Style::Pages { pages::count(s.look.show) } else { 2 };
                s.go_tab((s.tab + if shift { n - 1 } else { 1 }) % n);
            }
            VK_RETURN => match s.sel {
                Some(ctl) => return self.start_act(ctl),
                None => return,
            },
            _ => return,
        }
        self.draw_start();
        self.kick();
    }

    fn wheel_start(&mut self, notches: f32, (x, y): (f32, f32)) {
        let Some(s) = &mut self.start else { return };
        let over_pins = s.query.is_empty() && matches!(s.hit(x, y), Some(Ctl::Pin(_) | Ctl::Page(_)));
        if over_pins {
            // One page per turn, however many notches a touchpad sends.
            if s.page_at.moving() {
                return;
            }
            let page = (s.page as i32 - notches.signum() as i32).max(0) as usize;
            s.go_page(page, &self.start_data);
        } else {
            s.scroll_by(-notches * 92.0);
        }
        self.kick();
    }

    fn drag_pin(&mut self, at: (f32, f32)) {
        let Some(s) = &mut self.start else { return };
        let Some(d) = &mut s.drag else { return };
        d.at = at;
        if !d.active {
            if (at.0 - d.from.0).hypot(at.1 - d.from.1) < SLACK {
                return;
            }
            d.active = true;
        }
        // Held against a side, the page turns.
        let (left, width) = (s.grid_at.0, s.grid().size().0);
        if !s.page_at.moving() {
            if at.0 > left + width - 8.0 {
                s.go_page(s.page + 1, &self.start_data);
            } else if at.0 < left + 8.0 && s.page > 0 {
                s.go_page(s.page - 1, &self.start_data);
            }
        }
        let slot = s.slot_at(at, &self.start_data);
        if let Some(d) = &mut s.drag {
            d.slot = slot;
        }
        self.draw_start();
        self.kick();
    }

    fn leave_start(&mut self, then: impl FnOnce(&mut Bar)) {
        self.close_start();
        then(self);
    }

    fn start_act(&mut self, ctl: Ctl) {
        let Some(s) = &mut self.start else { return };
        let data = &self.start_data;
        let app = |i: u16| data.apps.get(usize::from(i)).map(|a| a.id.clone());
        let file = |i: u8| data.recents.get(usize::from(i)).map(|f| f.path.clone());
        match ctl {
            Ctl::Search | Ctl::Sheet => {}
            Ctl::Clear => s.set_query(String::new(), data),
            Ctl::Pin(i) | Ctl::App(i) => {
                let id = app(i);
                return self.leave_start(|_| id.iter().for_each(|id| apps::launch(id)));
            }
            Ctl::File(i) => {
                let path = file(i);
                return self.leave_start(|_| path.iter().for_each(|p| apps::open_file(p)));
            }
            Ctl::Everywhere => {
                let uri = format!("search-ms:query={}", escaped(s.query.trim()));
                return self.leave_start(|_| shell::open_uri(&uri));
            }
            Ctl::Page(p) => s.go_page(p.into(), data),
            Ctl::Cat(i) => s.go(Category::ALL.get(usize::from(i)).map_or(View::Home, |c| View::Cat(*c))),
            Ctl::All => s.go(View::All),
            Ctl::Files => s.go(View::Recents),
            Ctl::Back => s.go(View::Home),
            Ctl::Tab(i) => s.go_tab(i.into()),
            Ctl::Sort(i) => {
                (s.sort, self.start_sort) = (i.into(), i.into());
                s.sort_at.set(i.into());
                s.scroll.snap(0.0);
            }
            Ctl::Group(i) => {
                for (g, v) in s.groups.iter_mut().enumerate() {
                    v.set(if g == usize::from(i) && v.target() == 0.0 { 1.0 } else { 0.0 });
                }
            }
            Ctl::Account => return self.leave_start(|_| shell::open_uri("ms-settings:yourinfo")),
            Ctl::Power => {
                if let Some(r) = s.rect_of(ctl) {
                    s.open_sheet(Sheet::Power, (r.right, r.top - 10.0));
                }
            }
            Ctl::Lock => return self.leave_start(|_| power::lock()),
            Ctl::Sleep => return self.leave_start(|_| power::sleep()),
            Ctl::Restart => return self.leave_start(|_| power::restart()),
            Ctl::ShutDown => return self.leave_start(|_| power::shut_down()),
            Ctl::Open => {
                let ctl = match s.sheet {
                    Sheet::App(i) => Ctl::App(i),
                    Sheet::File(i) => Ctl::File(i),
                    Sheet::Power => return,
                };
                return self.start_act(ctl);
            }
            Ctl::Admin | Ctl::TogglePin => {
                let Sheet::App(i) = s.sheet else { return };
                let Some(id) = app(i) else { return };
                if ctl == Ctl::Admin {
                    return self.leave_start(|_| apps::launch_as_admin(&id));
                }
                s.sheet_in.set(0.0);
                self.start_data.toggle_pin(&id);
                s.go_page(s.page, &self.start_data);
            }
            Ctl::Reveal => {
                let Sheet::File(i) = s.sheet else { return };
                let path = file(i);
                return self.leave_start(|_| path.iter().for_each(|p| apps::show_in_folder(p)));
            }
            Ctl::Player => {
                let window = self.music().and_then(|n| n.window);
                return self.leave_start(|_| window.into_iter().for_each(tasks::focus_window));
            }
            Ctl::Prev => self.media.send(Command::Previous),
            Ctl::Play => self.media.send(Command::TogglePlayPause),
            Ctl::Next => self.media.send(Command::Next),
            Ctl::Date => return self.leave_start(|b| b.click(Hit::Clock)),
            Ctl::Weather => return self.leave_start(|b| b.click(Hit::Weather)),
            Ctl::Folder(i) => return self.leave_start(|_| source::user_folder(i).iter().for_each(|p| crate::sys::pins::open_path(p))),
        }
        self.draw_start();
        self.kick();
    }

    fn start_cell(&self, i: usize, ctl: Ctl) -> Option<RECT> {
        let s = self.start.as_ref()?;
        let (r, slab) = (s.rect_of(ctl)?, s.slabs.get(i)?);
        Some(self.popup_cell(&self.start_wins[i], rect(r.left - slab.left, r.top - slab.top, r.right - r.left, r.bottom - r.top)))
    }

    // The names of the icon-only buttons.
    fn start_tip(&self, ctl: Ctl) -> Option<String> {
        let text = match ctl {
            Ctl::Account => return Some(self.start_data.name.clone()).filter(|n| !n.is_empty()),
            Ctl::Power => "Alimentation",
            Ctl::Prev => "Morceau précédent",
            Ctl::Next => "Morceau suivant",
            Ctl::Play if self.music().is_some_and(|n| n.playing) => "Pause",
            Ctl::Play => "Lecture",
            Ctl::Back if self.start.as_ref().is_some_and(|s| s.look.style != Style::Islands) => "Revenir",
            Ctl::Clear => "Effacer",
            _ => return None,
        };
        Some(t(text).to_owned())
    }
}

// Percent-encoded for a URI.
pub(in crate::bar) fn escaped(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_query_stays_one_uri_argument() {
        assert_eq!(super::escaped("été & \"x\""), "%C3%A9t%C3%A9%20%26%20%22x%22");
    }
}
