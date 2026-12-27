//! Opening, drawing and closing the launcher: one window, ready before the first press.

use super::*;
use crate::bar::center::rect;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};

// Its top edge, down the screen.
const DOWN: f32 = 0.2;

impl Launcher {
    pub(in crate::bar) fn is(&self, hwnd: HWND) -> bool {
        self.win.as_ref().is_some_and(|w| w.hwnd == hwnd)
    }
}

impl Bar {
    pub(in crate::bar) fn launcher_on(&self) -> bool {
        self.config.flag("launcher", "on")
    }

    pub(in crate::bar) fn launcher_key(&self) -> VIRTUAL_KEY {
        match self.config.opt("launcher", "keys") {
            "alt" => VK_MENU,
            "ctrl" => VK_CONTROL,
            _ => VK_LWIN,
        }
    }

    // Its window is made ahead of the first press; the files are let go once it is turned off.
    pub(in crate::bar) fn ready_launcher(&mut self, on: bool) {
        if !on {
            self.launcher.finder = None;
            self.launcher.icons.clear();
        } else if self.launcher.win.is_none() {
            self.launcher.win = Popup::new(&self.gfx, Kind::Menu, POPUP_TINT).ok();
        }
    }

    pub(in crate::bar) fn toggle_launcher(&mut self) {
        if self.launcher.open.is_some() {
            self.close_launcher(true);
        } else {
            self.open_launcher();
        }
    }

    fn open_launcher(&mut self) {
        let back = unsafe { GetForegroundWindow() };
        self.hide_tip();
        self.close_menu();
        self.close_peek();
        self.close_panels();
        self.ready_launcher(true);
        let mut at = POINT::default();
        unsafe { _ = GetCursorPos(&mut at) };
        let under = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) }.0 as isize;
        let screens = screens::list();
        let Some(screen) = screens.iter().find(|s| s.handle == under).or(screens.first()) else { return };
        let look = Look::of(&self.config);
        let l = &mut self.launcher;
        l.habits = Habits::load();
        let Some(win) = &mut l.win else { return };

        let k = screen.dpi as f32 / 96.0;
        let (w, h) = ((look.width * k).round() as i32, (TALLEST * k).ceil() as i32);
        let m = screen.rect;
        let left = m.left + (m.right - m.left - w) / 2;
        let top = (m.top + ((m.bottom - m.top) as f32 * DOWN) as i32).min(m.bottom - h - (16.0 * k) as i32).max(m.top);
        win.set_glass(true);
        win.set_tint(D2D1_COLOR_F { a: look.opacity, ..POPUP_TINT });
        win.show(RECT { left, top, right: left + w, bottom: top + h }, look.corner * k, k, Edge::Top);
        win.shape(look.width, FIELD, look.corner);

        l.open = Some(Session::new(look, screen.dpi as f32, back));
        // It rests after a while without questions: another takes over.
        let ready = !look.files || l.finder.as_ref().is_some_and(|f| f.everywhere == look.everywhere && f.refresh());
        if !ready {
            let px = source_px(k);
            l.finder = Some(Finder::start(look.everywhere, px, Box::new(|| post(WM_FILES))));
            l.icons.clear();
        }
        self.refresh_start();
        self.find_launcher();
    }

    // `back`: the keyboard returns to the window that had it.
    pub(in crate::bar) fn close_launcher(&mut self, back: bool) {
        let Some(s) = self.launcher.open.take() else { return };
        if let Some(w) = &mut self.launcher.win {
            w.hide();
        }
        if back && !s.back.is_invalid() {
            unsafe { _ = SetForegroundWindow(s.back) };
        }
    }

    pub(super) fn sources(&self) -> Sources<'_> {
        Sources { data: &self.start_data, habits: &self.launcher.habits, icons: &self.launcher.icons, list: &self.list.apps }
    }

    // The results for what is typed now, from what is already known.
    pub(in crate::bar) fn find_launcher(&mut self) {
        let Some(mut s) = self.launcher.open.take() else { return };
        s.find(&self.sources());
        if let Some(finder) = &self.launcher.finder {
            for r in &s.rows {
                if let What::File(f) = &r.what
                    && !self.launcher.icons.contains_key(&icon_key(f))
                {
                    finder.want_icon(f);
                }
            }
        }
        self.launcher.open = Some(s);
        self.draw_launcher();
        self.kick();
    }

    // The text changed: what is known answers at once, the files a blink later.
    pub(super) fn ask_launcher(&mut self) {
        let l = &mut self.launcher;
        let Some(s) = &mut l.open else { return };
        (s.sel, s.number) = (0, s.number.wrapping_add(1));
        let query = folded(s.field.text());
        if s.look.files && query.trim().chars().count() > 1 {
            if let Some(f) = &l.finder {
                f.find(s.number, query);
            }
        } else {
            s.files.clear();
        }
        self.find_launcher();
    }

    pub(in crate::bar) fn on_files_news(&mut self) {
        let l = &mut self.launcher;
        let (mut found, mut icons) = (false, false);
        while let Some(news) = l.finder.as_ref().and_then(Finder::news) {
            match news {
                News::Found(n, files) => {
                    if let Some(s) = l.open.as_mut().filter(|s| s.number == n) {
                        (s.files, found) = (files, true);
                    }
                }
                News::Icon(key, icon) => {
                    l.icons.insert(key.clone(), (key.into(), Rc::new(icon)));
                    icons = true;
                }
            }
        }
        if found && l.open.as_ref().is_some_and(|s| s.about.is_none()) {
            self.find_launcher();
        } else if icons {
            self.draw_launcher();
        }
    }

    pub(in crate::bar) fn step_launcher(&mut self, dt: f32) -> bool {
        let moving = self.launcher.open.as_mut().is_some_and(|s| s.step(dt));
        if moving {
            self.draw_launcher();
        }
        moving
    }

    pub(super) fn draw_launcher(&mut self) {
        let Some(mut s) = self.launcher.open.take() else { return };
        let painter = &self.painter;
        let measure = |text: &str, font| painter.measure_center(text, font);
        let pushed = s.place_caret(&measure);
        let mut items = std::mem::take(&mut s.items);
        page::build(&mut items, &s, pushed, &self.sources(), &measure);
        s.items = items;
        let (w, tall, corner) = (s.look.width, s.tall.get(), s.look.corner);
        if let Some(win) = &self.launcher.win {
            let look =
                paint::CenterLook { open: 1.0, glow: &[], pressed: None, only: None, frame: Some((rect(0.0, 0.0, w, tall), corner)) };
            let painter = &mut self.painter;
            win.shape(w, tall, corner);
            win.draw(s.dpi, |ctx| painter.paint_center(ctx, &s.items, &look, None));
        }
        self.launcher.open = Some(s);
    }
}

pub(super) fn source_px(k: f32) -> u32 {
    (40.0 * k).ceil() as u32
}
