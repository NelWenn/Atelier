//! The launcher's keys and pointer, and what each result does.

use super::commands::Run;
use super::*;
use crate::sys::clipboard;

impl Bar {
    pub(in crate::bar) fn handle_launcher(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let done = Some(LRESULT(0));
        let win = self.launcher.win.as_mut()?;
        if msg == WM_TIMER && win.on_timer(wp.0) {
            win.release();
            return done;
        }
        let (x, y) = win.dips(lp);
        let s = self.launcher.open.as_mut()?;
        match msg {
            WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => self.close_launcher(false),
            WM_CLOSE => self.close_launcher(true),
            WM_MOUSEMOVE => {
                // Opened under a resting pointer, the selection stays with the keys.
                let moved = s.pointer.replace((x, y)).is_some_and(|p| (p.0 - x).hypot(p.1 - y) > 0.5);
                if let Some(i) = s.row_at(y).filter(|i| moved && *i != s.sel) {
                    s.sel = i;
                    let scroll = s.scroll.target();
                    s.aim();
                    s.scroll.set(scroll);
                    self.draw_launcher();
                    self.kick();
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if y > s.tall.get() {
                    self.close_launcher(true);
                } else if y < FIELD && s.about.is_some() {
                    self.leave_actions();
                } else if y < FIELD {
                    let painter = &self.painter;
                    let to = s.stop_at(x, &|text, font| painter.measure_center(text, font));
                    if msg == WM_LBUTTONDBLCLK {
                        s.field.select_all()
                    } else {
                        s.field.go(to, false)
                    }
                    self.draw_launcher();
                    self.kick();
                }
            }
            WM_LBUTTONUP => {
                if s.on_actions(x, y) {
                    self.show_actions();
                } else if let Some(i) = s.row_at(y) {
                    s.sel = i;
                    self.enter_launcher(Act::Open);
                }
            }
            WM_RBUTTONUP => {
                if let Some(i) = s.row_at(y) {
                    s.sel = i;
                    self.show_actions();
                }
            }
            WM_MOUSEWHEEL => {
                let by = ((wp.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0 * ROW * 1.5;
                let most = (s.length() - s.room()).max(0.0);
                s.scroll.set((s.scroll.target() - by).clamp(0.0, most));
                self.kick();
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(wp.0 as u32).filter(|c| !c.is_control()) {
                    s.about = None;
                    s.field.insert(c.encode_utf8(&mut [0; 4]));
                    self.ask_launcher();
                }
            }
            WM_KEYDOWN => self.launcher_pressed(VIRTUAL_KEY(wp.0 as u16)),
            _ => return None,
        }
        done
    }

    fn launcher_pressed(&mut self, key: VIRTUAL_KEY) {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0.into()) } < 0;
        let (shift, ctrl) = (held(VK_SHIFT), held(VK_CONTROL) && !held(VK_MENU));
        let (Some(win), Some(s)) = (&self.launcher.win, &mut self.launcher.open) else { return };
        let (hwnd, acting) = (win.hwnd, s.about.is_some());
        match key {
            VK_ESCAPE if acting => return self.leave_actions(),
            // First the words, then the launcher.
            VK_ESCAPE if !s.field.text().is_empty() => s.field = Field::default(),
            VK_ESCAPE => return self.close_launcher(true),
            VK_RETURN if ctrl => return self.enter_launcher(Act::Reveal),
            VK_RETURN => return self.enter_launcher(Act::Open),
            VK_UP | VK_DOWN => {
                s.select(if key == VK_UP { -1 } else { 1 });
                self.draw_launcher();
                return self.kick();
            }
            VK_TAB | VK_K if key == VK_TAB || ctrl => return if acting { self.leave_actions() } else { self.show_actions() },
            VK_LEFT | VK_BACK if acting => return self.leave_actions(),
            _ if acting => return,
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END => {
                let sel = s.field.selection();
                let to = match key {
                    VK_HOME => 0,
                    VK_END => s.field.text().len(),
                    VK_LEFT if !shift && !sel.is_empty() => sel.start,
                    VK_RIGHT if !shift && !sel.is_empty() => sel.end,
                    _ => s.field.next(key == VK_RIGHT, ctrl),
                };
                s.field.go(to, shift);
                self.draw_launcher();
                return self.kick();
            }
            VK_BACK | VK_DELETE => {
                if !s.field.erase(key == VK_DELETE, ctrl) {
                    return;
                }
            }
            VK_A if ctrl => {
                s.field.select_all();
                return self.draw_launcher();
            }
            // Nothing selected in the words: the result's path or sum.
            VK_C if ctrl && s.field.selection().is_empty() => return self.enter_launcher(Act::Copy),
            VK_C | VK_X if ctrl && !s.field.selection().is_empty() => {
                clipboard::copy(hwnd, s.field.selected());
                if key == VK_C {
                    return;
                }
                s.field.erase(true, false);
            }
            VK_V if ctrl => match clipboard::paste(hwnd) {
                Some(text) => s.field.insert(&text),
                None => return,
            },
            _ => return,
        }
        self.ask_launcher();
    }

    // The selected result's other actions take the list's place.
    fn show_actions(&mut self) {
        let Some(mut s) = self.launcher.open.take() else { return };
        let all = self.sources();
        if s.about.is_none()
            && let Some(r) = s.rows.get(s.sel)
        {
            let name = if let What::Web = r.what { s.field.text().trim().to_owned() } else { all.name(&r.what) };
            (s.about, s.sel) = (Some(About { key: r.key.clone(), name, what: r.what.clone() }), 0);
        }
        self.launcher.open = Some(s);
        self.find_launcher();
    }

    // Back to the results, on the one they were about.
    fn leave_actions(&mut self) {
        let Some(s) = &mut self.launcher.open else { return };
        let key = s.about.take().map(|a| a.key);
        self.find_launcher();
        if let Some(s) = &mut self.launcher.open {
            s.sel = s.rows.iter().position(|r| Some(&r.key) == key.as_ref()).unwrap_or(0);
            s.aim();
            self.draw_launcher();
        }
    }

    // `act`: what the keys ask of a result; a row of actions knows its own. Reveal means "run as administrator" for an app.
    fn enter_launcher(&mut self, act: Act) {
        let Some(s) = &self.launcher.open else { return };
        let Some(r) = s.rows.get(s.sel) else { return };
        let (key, what, act, sure) = match (&r.what, &s.about) {
            (What::Act(own), Some(a)) => (a.key.clone(), a.what.clone(), *own, true),
            (what @ What::App(_), _) => (r.key.clone(), what.clone(), if act == Act::Reveal { Act::Admin } else { act }, false),
            (what @ What::Sum(_), _) => (r.key.clone(), what.clone(), Act::Copy, false),
            (what, _) => (r.key.clone(), what.clone(), act, false),
        };
        let (words, web) = (s.field.text().trim().to_owned(), s.look.web);
        if let What::Command(i) = what
            && let Run::Sure(_) = COMMANDS[i].run
            && !sure
        {
            return self.show_actions();
        }
        let id = match what {
            What::App(i) => self.start_data.apps.get(i).map(|a| a.id.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        if act == Act::Pin {
            self.start_data.toggle_pin(&id);
            return self.leave_actions();
        }
        if act == Act::Copy {
            let text = match &what {
                What::Sum(a) => &a.copied,
                What::File(f) => &f.path,
                What::Link(url) => url,
                _ => return,
            };
            if let Some(w) = &self.launcher.win {
                clipboard::copy(w.hwnd, text);
            }
            return self.close_launcher(true);
        }
        let window = self.sources().window(&what).filter(|_| act == Act::Open);
        if matches!(what, What::App(_) | What::File(_) | What::Command(_)) {
            self.launcher.habits.add(&key);
        }
        self.close_launcher(false);
        match what {
            What::App(_) => match (window, act) {
                (Some(w), _) => tasks::focus_window(w),
                (None, Act::Admin) => apps::launch_as_admin(&id),
                _ => apps::launch(&id),
            },
            What::File(f) if act == Act::Reveal => apps::show_in_folder(&f.path),
            What::File(f) if f.folder => apps::open_folder(&self.config.file_manager, move || Some(f.path)),
            What::File(f) => apps::open_file(&f.path),
            What::Command(i) => match COMMANDS[i].run {
                Run::Do(f) | Run::Sure(f) => f(self),
                Run::Open(place) => apps::open_file(place),
                Run::Page(page) => apps::open_file(&format!("ms-settings:{page}")),
            },
            What::Link(url) => apps::open_file(&url),
            What::Web => {
                if let Some((_, url)) = web {
                    apps::open_file(&format!("{url}{}", crate::bar::start::escaped(&words)));
                }
            }
            What::Sum(_) | What::Act(_) => {}
        }
    }
}
