//! Pointer: hover effects, presses, clicks, widgets opening on hover.

use super::*;

impl Bar {
    pub(in crate::bar) fn set_hover_fx(&mut self) {
        let still = !self.dragging && self.pin_drag.as_ref().is_none_or(|d| !d.active);
        if let Some(k) = self.lit.take() {
            self.hover_fx.entry(k).or_insert_with(|| Value::new(0.0, Spring::HOVER)).set(0.0);
        }
        if let Some(h) = self.hover.filter(|_| still) {
            let k = self.hover_key(h);
            self.hover_fx.entry(k.clone()).or_insert_with(|| Value::new(0.0, Spring::HOVER)).set(1.0);
            self.lit = Some(k);
        }
        self.kick();
    }

    pub(in crate::bar) fn hover_key(&self, hit: Hit) -> Hover {
        match hit {
            Hit::Start => Hover::Elem(Key::Start),
            Hit::MusicArt => Hover::Elem(Key::Music),
            Hit::App(i) => self.list.apps.get(i).map_or(Hover::Part(hit), |a| Hover::Elem(Key::App(a.key.clone()))),
            Hit::Usage => Hover::Elem(Key::Usage),
            Hit::SoundIcon => Hover::Elem(Key::Sound),
            Hit::Folder(i) => self.folders.get(i).map_or(Hover::Part(hit), |f| Hover::Elem(Key::Folder(f.lnk.clone()))),
            Hit::Trash => Hover::Elem(Key::Trash),
            Hit::Battery => Hover::Elem(Key::Battery),
            Hit::Network => Hover::Elem(Key::Network),
            Hit::Disk => Hover::Elem(Key::Disk),
            Hit::Timer => Hover::Elem(Key::Timer),
            Hit::WorldClock => Hover::Elem(Key::WorldClock),
            Hit::Keyboard => Hover::Elem(Key::Keyboard),
            Hit::Notifications => Hover::Elem(Key::Notifications),
            Hit::Weather => Hover::Elem(Key::Weather),
            Hit::Search => Hover::Elem(Key::Search),
            Hit::AddFolder => Hover::Elem(Key::AddFolder),
            other => Hover::Part(other),
        }
    }

    pub(in crate::bar) fn squeeze(&mut self, hit: Hit) {
        self.release();
        let k = self.hover_key(hit);
        self.press_fx.entry(k.clone()).or_insert_with(|| Value::new(1.0, Spring::PRESS)).set(0.9);
        self.squeezed = Some(k);
        self.kick();
    }

    pub(in crate::bar) fn release(&mut self) {
        if let Some(k) = self.squeezed.take() {
            self.press_fx.entry(k).or_insert_with(|| Value::new(1.0, Spring::PRESS)).set(1.0);
            self.kick();
        }
    }

    pub(in crate::bar) fn update_open(&mut self) {
        let (in_music, in_sound) = self.in_widgets();
        let want = if in_music && !self.music_open {
            Some(Key::Music)
        } else if in_sound && !self.sound_open && self.sound_folded() {
            Some(Key::Sound)
        } else {
            None
        };
        if want != self.intent || (want.is_some() && self.speed > PASSING) {
            let arm = want.is_some();
            self.intent = want;
            unsafe {
                if arm {
                    SetTimer(Some(self.hwnd), TIMER_INTENT, INTENT_MS, None);
                } else {
                    _ = KillTimer(Some(self.hwnd), TIMER_INTENT);
                }
            }
        }
        let pending = (self.music_open && !in_music) || (self.sound_open && !in_sound && !self.dragging);
        if pending != self.collapse_armed {
            self.collapse_armed = pending;
            unsafe {
                if pending {
                    SetTimer(Some(self.hwnd), TIMER_COLLAPSE, COLLAPSE_DELAY, None);
                } else {
                    _ = KillTimer(Some(self.hwnd), TIMER_COLLAPSE);
                }
            }
        }
    }

    pub(in crate::bar) fn in_widgets(&self) -> (bool, bool) {
        let flat = !self.vertical();
        (
            flat && self.styles.music_hover && within(self.elem_rect(&Key::Music), self.pointer),
            flat && within(self.elem_rect(&Key::Sound), self.pointer),
        )
    }

    pub(in crate::bar) fn open_intent(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_INTENT) };
        let (in_music, in_sound) = self.in_widgets();
        let opened = match self.intent.take() {
            Some(Key::Music) if in_music && !self.music_open => {
                self.music_open = true;
                true
            }
            Some(Key::Sound) if in_sound && !self.sound_open && self.sound_folded() => {
                self.sound_open = true;
                true
            }
            _ => false,
        };
        if opened {
            self.hide_tip();
            self.opened_at = self.pointer_px;
            self.sync(true);
            self.update_open();
        }
    }

    pub(in crate::bar) fn collapse(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_COLLAPSE) };
        self.collapse_armed = false;
        let mut changed = false;
        if self.music_open && !within(self.elem_rect(&Key::Music), self.pointer) {
            self.music_open = false;
            changed = true;
        }
        if self.sound_open && !within(self.elem_rect(&Key::Sound), self.pointer) && !self.dragging {
            self.sound_open = false;
            changed = true;
        }
        if changed {
            self.sync(true);
            self.update_shown(true);
        }
    }

    pub(in crate::bar) fn aim(&self, x: f32, y: f32) -> Option<Hit> {
        let hit = self.hit(x, y);
        if self.opened_at.is_none() {
            return hit;
        }
        match hit {
            Some(Hit::Prev | Hit::Play | Hit::Next | Hit::MusicInfo) => Some(Hit::MusicArt),
            Some(Hit::SoundMenu | Hit::Volume) => Some(Hit::SoundIcon),
            other => other,
        }
    }

    pub(in crate::bar) fn click(&mut self, hit: Hit) {
        match hit {
            Hit::Start if std::mem::take(&mut self.start_shut) => {}
            Hit::Start if self.start_replaced() => self.open_start(),
            Hit::Start => shell::open_start(),
            Hit::MusicArt | Hit::MusicInfo => {
                if let Some(w) = self.music().and_then(|n| n.window) {
                    tasks::focus_window(w);
                }
            }
            Hit::Prev => self.media.send(Command::Previous),
            Hit::Play => self.media.send(Command::TogglePlayPause),
            Hit::Next => self.media.send(Command::Next),
            Hit::App(i) => {
                self.close_peek();
                if let Some(app) = self.list.apps.get(i) {
                    if app.windows.is_empty() {
                        let key = app.key.clone();
                        if let Some(l) = self.looks.get_mut(&key) {
                            l.hop.kick(-HOP_KICK);
                        }
                        self.launching.retain(|(k, ..)| *k != key);
                        self.launching.push((key, 0.0, 0.0));
                        self.kick();
                    }
                    if let Some(app) = self.list.apps.get(i) {
                        tasks::activate(app);
                    }
                }
            }
            Hit::Clock => shell::open_notification_center(),
            Hit::Usage => apps::open_task_manager(&self.config.task_manager),
            Hit::SoundIcon => {
                if let Some(a) = &self.audio {
                    self.muted = !self.muted;
                    a.set_muted(self.muted);
                    self.redraw();
                }
            }
            Hit::SoundMenu => shell::open_volume_mixer(),
            Hit::ControlCenter if std::mem::take(&mut self.center_shut) => {}
            Hit::ControlCenter => self.open_center(),
            Hit::Folder(i) => {
                if let Some(f) = self.folders.get(i) {
                    match self.styles.folder_open {
                        FolderOpen::Manager => pins::open(&f.lnk, &self.config.file_manager),
                        FolderOpen::Stack => self.open_shelf(f.lnk.clone(), f.name.clone(), shelf::Mode::Stack),
                        FolderOpen::Grid => self.open_shelf(f.lnk.clone(), f.name.clone(), shelf::Mode::Grid),
                    }
                }
            }
            Hit::AddFolder => self.pick_folder(),
            Hit::Trash => shell::open_recycle_bin(),
            Hit::Desktop => shell::show_desktop(),
            Hit::Battery => shell::open_uri("ms-settings:batterysaver"),
            Hit::Network => shell::open_uri("ms-settings:network"),
            Hit::Disk => {
                let d = self.styles.drive;
                apps::open_folder(&self.config.file_manager, move || Some(format!("{d}:\\")));
            }
            Hit::Timer => {
                self.pomodoro.toggle();
                self.timer_run.set(if self.pomodoro.running() { 1.0 } else { 0.0 });
                self.live.pomodoro = self.pomodoro.view(&self.styles);
                self.kick();
                self.update_anim();
            }
            Hit::Notifications => {
                shell::open_notification_center();
                if let Some(n) = &self.notifs {
                    n.recount();
                }
            }
            Hit::Weather => shell::open_widgets(),
            Hit::Search if self.launcher_on() => self.toggle_launcher(),
            Hit::Search => shell::open_search(),
            Hit::WorldClock => shell::open_uri("ms-clock:"),
            Hit::Keyboard => shell::next_keyboard_layout(),
            Hit::Tray if std::mem::take(&mut self.tray_shut) => {}
            Hit::Tray => self.open_tray_menu(),
            Hit::Volume => {}
        }
    }

    pub(in crate::bar) fn hover_changed(&mut self) {
        self.set_hover_fx();
        if self.hover == Some(Hit::Timer) && self.cameo.is_none() && !self.pomodoro.running() {
            self.cameo(Pose::Hello);
        }
        unsafe {
            _ = KillTimer(Some(self.hwnd), TIMER_TIP);
            _ = KillTimer(Some(self.hwnd), TIMER_PEEK);
        }
        let still = !self.dragging && self.pin_drag.as_ref().is_none_or(|d| !d.active);
        let running = |i: usize| self.list.apps.get(i).is_some_and(|a| !a.windows.is_empty());
        match self.hover {
            _ if !still => self.hide_tip(),
            Some(Hit::App(i)) if running(i) => {
                self.hide_tip();
                if self.peek.is_some() {
                    self.open_peek(i);
                } else {
                    unsafe { SetTimer(Some(self.hwnd), TIMER_PEEK, PEEK_DELAY, None) };
                }
            }
            Some(h) if self.tip_text(h).is_some() => {
                let warm = self.tip.shown || self.tip_left.is_some_and(|t| t.elapsed().as_millis() < TIP_WARM_MS);
                if warm && self.peek.is_none() {
                    self.show_tip();
                } else {
                    unsafe { SetTimer(Some(self.hwnd), TIMER_TIP, TIP_DELAY, None) };
                }
            }
            _ => self.hide_tip(),
        }
    }
}
