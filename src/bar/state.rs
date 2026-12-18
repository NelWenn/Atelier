//! What the bar shows: the seconds tick, readings, apps, audio and settings.

use super::*;

impl Bar {
    pub(in crate::bar) fn arm_tick(&self) {
        let t = unsafe { GetLocalTime() };
        let ms = u32::from(t.wMilliseconds.min(999));
        let wait = if self.config.clock_seconds { 1000 - ms } else { (60 - u32::from(t.wSecond.min(59))) * 1000 - ms };
        unsafe { SetTimer(Some(self.hwnd), TIMER_TICK, wait.min(1000) + 5, None) };
    }

    pub(in crate::bar) fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(3) {
            let _ = self.refresh_tasks();
        }
        let layout = self.read_widgets(false);
        let before = (self.muted, self.trash_full, self.device_name.clone());
        self.refresh_audio();
        if self.guard.is_some() {
            shell::enforce_hidden();
        }
        if self.parent.as_ref().is_some_and(Parent::gone) {
            post(WM_CLOSE);
        }
        self.check_cover();
        if self.ticks.is_multiple_of(5)
            && let Some(o) = &mut self.others
        {
            o.update(&self.extra_screens, true);
        }
        if self.ticks.is_multiple_of(5) {
            self.refresh_folders();
        }
        if self.ticks.is_multiple_of(30) {
            self.trash_full = shell::recycle_bin_items() > 0;
        }
        let changed = before != (self.muted, self.trash_full, self.device_name.clone());
        let sound = self.sound_target();
        if layout || self.scene.find(&Key::Sound).is_some_and(|e| e.w.target() != sound) {
            self.sync(true);
        }
        self.scroll_title();
        if self.rings.iter().any(Value::moving) || self.shown_volume.moving() || self.pulse.moving() || self.title_scroll.moving() {
            self.kick();
        }
        if changed {
            self.redraw();
        } else {
            self.redraw_tick();
        }
        self.arm_tick();
    }

    pub(in crate::bar) fn read_widgets(&mut self, first: bool) -> bool {
        let (st, shown) = (&self.styles, |w| self.config.shown(w));
        let wants = |m: Metric| shown(Widget::Usage) && st.metrics.contains(&Some(m));
        if shown(Widget::Usage) {
            self.sample = self.usage.sample();
        }
        let traffic = (shown(Widget::Network) || wants(Metric::Net)).then(|| self.net.sample()).unwrap_or_default();
        let gpu = if wants(Metric::Gpu) { self.gpu.sample() } else { None };
        let slow = first || self.ticks.is_multiple_of(5);
        let system = if wants(Metric::Disk) && slow {
            status::disk_space(status::system_drive()).map(|(f, t)| 100.0 * (1.0 - f as f32 / t.max(1) as f32))
        } else {
            None
        };
        let metrics = st.metrics.map(|m| match m? {
            Metric::GpuTemp => self.sample.gpu_temp,
            Metric::Cpu => Some(self.sample.cpu),
            Metric::Ram => Some(self.sample.ram),
            Metric::Gpu => gpu,
            Metric::Disk => {
                system.or_else(|| self.live.metrics.iter().zip(st.metrics).find(|(_, m)| *m == Some(Metric::Disk)).and_then(|(v, _)| *v))
            }
            Metric::Net => Some(traffic.down + traffic.up),
        });
        for ((v, raw), m) in self.rings.iter_mut().zip(metrics).zip(st.metrics) {
            let t = m.zip(raw).map_or(0.0, |(m, raw)| m.level(raw));
            if v.moving() || (t - v.get()).abs() > 0.25 {
                v.set(t);
            } else {
                v.snap(t);
            }
        }
        self.live.metrics = metrics;
        self.live.traffic = traffic;
        let had = self.battery_shown();
        self.live.battery = if shown(Widget::Battery) { status::battery() } else { None };
        if shown(Widget::Disk) && slow {
            self.live.disk = status::disk_space(self.styles.drive);
        }
        if shown(Widget::WorldClock) {
            let (hm, ampm) = self.zone.as_ref().and_then(Zone::now).map_or(("--:--".into(), ""), |t| paint::hm(&t, self.styles.h12));
            self.live.world = (format!("{hm}{ampm}"), self.styles.zone_label.clone());
        }
        if shown(Widget::Keyboard) {
            self.read_keyboard();
        }
        if self.pomodoro.over() {
            let was = self.pomodoro.phase;
            self.pomodoro.next(&self.styles);
            if self.styles.pomodoro_sound {
                let tone = match (was, self.pomodoro.phase) {
                    (Phase::Work, Phase::Long) => "tone_long",
                    (Phase::Work, _) => "tone_focus",
                    _ => "tone_break",
                };
                crate::sys::sounds::play(self.config.opt("pomodoro", tone));
            }
            if was == Phase::Work {
                self.party_at = Some(Instant::now());
            }
            self.timer_run.set(if self.pomodoro.running() { 1.0 } else { 0.0 });
            self.pulse.kick(9.0);
            self.kick();
            self.update_anim();
        }
        had != self.battery_shown()
    }

    pub(in crate::bar) fn update_feeds(&mut self) {
        let bar = self.hwnd.0 as isize;
        let ping = move |msg: u32| -> Box<dyn Fn() + Send> {
            Box::new(move || unsafe { _ = PostMessageW(Some(HWND(bar as _)), msg, WPARAM(0), LPARAM(0)) })
        };
        match (self.config.shown(Widget::Notifications), self.notifs.is_some()) {
            (true, false) => self.notifs = Some(Notifications::start(ping(WM_NOTIFIED))),
            (false, true) => (self.notifs, self.live.notifications) = (None, None),
            _ => {}
        }
        let (city, f, en) = (self.styles.city.clone(), self.styles.fahrenheit, crate::sys::i18n::english());
        match (self.config.shown(Widget::Weather), &self.weather) {
            (true, None) => self.weather = Some(Feed::start(city, f, en, ping(WM_WEATHER))),
            (true, Some(feed)) => feed.set(&city, f, en),
            (false, Some(_)) => (self.weather, self.live.weather) = (None, None),
            (false, None) => {}
        }
    }

    pub(in crate::bar) fn read_keyboard(&mut self) -> bool {
        let k = status::keyboard().unwrap_or_default();
        let changed = k != self.live.keyboard;
        self.live.keyboard = k;
        changed
    }

    pub(in crate::bar) fn scroll_title(&mut self) {
        let over = match self.music() {
            Some(n)
                if self.styles.music == MusicStyle::Wide
                    && !self.vertical()
                    && matches!(self.hover, Some(Hit::MusicArt | Hit::MusicInfo)) =>
            {
                let room = (self.scene.find(&Key::Music).map_or(MUSIC_WIDE, |e| e.w.target()) - 60.0).min(152.0);
                self.painter.title_width(&n.title) - room
            }
            _ => 0.0,
        };
        let to = if over <= 0.0 {
            0.0
        } else if self.title_scroll.moving() || !self.ticks.is_multiple_of(3) {
            return;
        } else if self.title_scroll.target() < 0.0 {
            0.0
        } else {
            -over
        };
        if self.title_scroll.target() != to {
            self.title_scroll.set(to);
            self.kick();
        }
    }

    pub(in crate::bar) fn update_looks(&mut self, animate: bool) {
        for (i, a) in self.list.apps.iter().enumerate() {
            let active = self.list.active == Some(i);
            let dot = if active {
                18.0
            } else if a.windows.is_empty() {
                0.0
            } else {
                6.0
            };
            let look = self.looks.entry(a.key.clone()).or_insert_with(|| paint::AppLook {
                icon: None,
                letter: String::new(),
                dot: Value::dip(0.0, Spring::LAYOUT),
                active: Value::new(0.0, Spring::FADE),
                hop: Value::dip(0.0, Spring::HOP),
            });
            look.icon = a.icon.clone();
            look.letter = a.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            look.dot.set(dot);
            look.active.set(if active { 1.0 } else { 0.0 });
            if !animate {
                look.dot.snap(dot);
                look.active.snap(if active { 1.0 } else { 0.0 });
            }
        }
    }

    pub(in crate::bar) fn refresh_tasks(&mut self) -> bool {
        let before = self.list_signature();
        self.list = self.tasks.refresh(unsafe { GetCurrentProcessId() });
        if self.list_signature() == before {
            return false;
        }
        self.update_looks(true);
        self.sync(true);
        if let Some(p) = &self.peek {
            match self.list.apps.iter().position(|a| a.key == p.key) {
                Some(i) if !p.matches(&self.list.apps[i]) => {
                    self.close_peek();
                    if !self.list.apps[i].windows.is_empty() {
                        self.open_peek(i);
                    }
                }
                Some(_) => {}
                None => self.close_peek(),
            }
        }
        true
    }

    pub(in crate::bar) fn list_signature(&self) -> (Vec<(String, Vec<isize>, bool)>, Option<usize>) {
        (self.list.apps.iter().map(|a| (a.key.clone(), a.windows.clone(), a.pinned.is_some())).collect(), self.list.active)
    }

    pub(in crate::bar) fn refresh_audio(&mut self) {
        if self.audio.as_ref().is_none_or(|a| !a.is_default()) {
            self.audio = Audio::new();
        }
        if let Some(a) = &self.audio {
            if !self.dragging {
                self.level = a.volume();
                self.shown_volume.set(self.level);
            }
            self.muted = a.muted();
            if self.device_name != a.device_name() {
                self.device_name = a.device_name().to_owned();
            }
        }
    }

    pub(in crate::bar) fn set_volume(&mut self, v: f32, follow: bool) {
        self.level = v.clamp(0.0, 1.0);
        if let Some(a) = &self.audio {
            a.set_volume(self.level);
            if self.muted && self.level > 0.0 {
                a.set_muted(false);
                self.muted = false;
            }
        }
        if follow {
            self.shown_volume.snap(self.level);
            self.redraw();
        } else {
            self.shown_volume.set(self.level);
            self.kick();
        }
    }

    pub(in crate::bar) fn reload_config(&mut self) {
        self.config = config::load();
        let styles = Styles::new(&self.config);
        if styles.zone != self.styles.zone {
            self.zone = Zone::find(&styles.zone);
        }
        let pomodoro = (styles.work, styles.short, styles.long, styles.rounds)
            != (self.styles.work, self.styles.short, self.styles.long, self.styles.rounds);
        if pomodoro && !self.pomodoro.running() {
            self.pomodoro = Pomodoro::new(&styles);
        }
        self.styles = styles;
        self.scene.pad = self.styles.look.pad;
        self.apply_frost();
        self.read_widgets(true);
        self.update_feeds();
        self.update_anim();
        self.task_manager = apps::name(Role::TaskManager, &self.config.task_manager);
        self.painter.accent = accent(self.config.accent);
        self.painter.accent2 = self.config.accent2.map(accent);
        self.load_folder_icons();
        self.load_start_picture();
        let _ = self.layer.set_tint(D2D1_COLOR_F { a: self.config.glass, ..TINT });
        self.close_peek();
        self.hide_tip();
        self.arm_tick();
        if self.others.is_some() {
            self.update_screens();
        }
        self.set_watch();
        self.update_reserve();
        self.sync(true);
        self.redraw();
        self.replace(false);
        self.check_cover();
        self.update_shown(true);
    }

    pub(in crate::bar) fn apply_frost(&mut self) {
        let look = &self.styles.look;
        let want = (look.blur, look.saturation);
        if want == self.frosted {
            return;
        }
        self.frosted = want;
        let brush = self.gfx.frost_with(want.0, want.1).ok();
        let _ = self.layer.set_frost(brush.as_ref(), comp::frost_opacity(want.0));
    }
}
