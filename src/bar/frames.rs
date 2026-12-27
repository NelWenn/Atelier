//! Drawing and the frame loop: frames run only while something moves.

use super::*;

pub(in crate::bar) fn step_map(map: &mut HashMap<Hover, Value>, dt: f32, rest: f32) -> bool {
    let mut moving = false;
    for v in map.values_mut() {
        moving |= v.step(dt);
    }
    map.retain(|_, v| v.moving() || v.target() != rest);
    moving
}

impl Bar {
    pub(in crate::bar) fn render(&mut self) {
        self.render_in(None);
    }

    pub(in crate::bar) fn render_in(&mut self, only: Option<(f32, f32)>) {
        let (s, view) = (self.scale(), self.view());
        let (l, r) = self.scene.extents(false);
        let (top, bottom) = self.styles.look.body();
        let body = view.rect(D2D_RECT_F { left: l, top, right: r, bottom });
        let now = px_out(body, s);
        let zoom = view.zoom;
        let grow = |r: RECT, k: i32| RECT { left: r.left - k, top: r.top - k, right: r.right + k, bottom: r.bottom + k };
        let dirty = match only {
            Some((a, b)) => grow(px_out(view.rect(D2D_RECT_F { left: a.max(l), top, right: b.min(r), bottom }), s), 3),
            None => {
                self.ensure_region(now);
                let shape = self.layer.set_shape(
                    body.left * s,
                    body.top * s,
                    (body.right - body.left) * s,
                    (body.bottom - body.top) * s,
                    self.styles.look.radius * zoom * s,
                );
                if let Err(e) = shape {
                    debug(&format!("shape: {e}"));
                }
                let d = grow(union(self.drawn, now), 2);
                self.drawn = now;
                d
            }
        };
        let alpha = 1.0 - self.hide.get().clamp(0.0, 1.0);
        if alpha != self.faded && self.layer.set_opacity(alpha).is_ok() {
            self.faded = alpha;
        }

        let spots = self.scene.place(false);
        let (time, seconds, date) = clock_strings(&self.styles);
        let media = music(&self.now, &self.config);
        let now = Instant::now();
        let progress = media
            .and_then(|n| n.timeline.map(|t| (t.position_at(now, n.playing) / t.duration.max(1.0)) as f32))
            .filter(|_| self.styles.music_progress);
        let drag = self.pin_drag.as_ref().filter(|d| d.active).zip(self.pointer).map(|(d, p)| (&d.key, p.0 - d.grab, self.lift.get()));
        self.live.pomodoro = self.pomodoro.view(&self.styles);
        self.live.anim = self.anim_start.elapsed().as_secs_f32() % 3600.0;
        self.live.still = self.companion.is_none();
        let model = Model {
            edge: self.place.edge,
            styles: &self.styles,
            live: &self.live,
            gauges: [0, 1, 2].map(|i| self.rings[i].get()),
            timer_run: self.timer_run.get(),
            pulse: self.pulse.get(),
            scroll: self.title_scroll.get(),
            origin: view.origin,
            zoom,
            top: view.top,
            only,
            bar: (l, r),
            hover: &self.hover_fx,
            press: &self.press_fx,
            rise: &self.rise_fx,
            looks: &self.looks,
            drag,
            float: None,
            media,
            art: media.and(self.art.as_ref()),
            tint: media.and(self.tint),
            progress,
            pause: self.pause.get(),
            time: &time,
            seconds: &seconds,
            date: &date,
            volume: self.shown_volume.get(),
            muted: self.muted,
            controls_on: self.center_on.get(),
            device: &self.device_name,
            trash_full: self.trash_full,
            tilts: &[],
            folder_icons: &self.folder_icons,
            trash_icons: self.trash_icons.as_ref(),
            open_folder: self.morph_lnk.as_deref().map(|l| (l, self.morph.get())).filter(|(_, k)| *k > 0.001),
            trash_drop: self.trash_drop,
            start_image: self.start_pic.as_ref().map(|(.., icon)| icon),
        };
        let (painter, scene) = (&mut self.painter, &self.scene);
        let drawn = self.layer.draw(self.place.dpi, Some(dirty), |ctx| painter.paint(ctx, scene, &spots, &model));
        if let Err(e) = drawn {
            debug(&format!("draw: {e}"));
            if self.gfx.lost() {
                self.recover();
                return;
            }
        }
        let v = self.vertical();
        let art =
            spots.iter().map(|p| (p, scene.elem(p))).find(|(_, e)| e.key == Key::Music && !e.gone && e.show.get() > 0.98).map(|(p, _)| {
                let r = paint::art_rect(p, &self.styles, v);
                let key = Hover::Elem(Key::Music);
                let lift = self.hover_fx.get(&key).map_or(0.0, Value::get) * paint::art_lift(p, &self.styles, v);
                let k = (1.0 + 0.07 * lift) * self.press_fx.get(&key).map_or(1.0, Value::get);
                let size = (r.right - r.left) * k * zoom;
                let (cx, cy) = view.to_window((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
                let (ix, iy) = paint::inward(self.place.edge);
                let (cx, cy) = (cx + 2.0 * lift * zoom * ix, cy + 2.0 * lift * zoom * iy);
                ((cx - size / 2.0) * s, (cy - size / 2.0) * s, size * s)
            });
        let playing = media.is_some_and(|n| n.playing);
        if let Some(eq) = &mut self.eq {
            eq.update(art, playing, s * zoom);
        }
        let pose = self.pose();
        if let Some(c) = &mut self.companion {
            let spot = self.painter.companion.map(|(x, y, size, opacity)| (x * s, y * s, size * s, opacity));
            c.update(&self.gfx, spot, pose);
        }
    }

    pub(in crate::bar) fn recover(&mut self) {
        if self.gfx.renew().is_err() {
            return;
        }
        if let Err(e) = self.layer.renew(&self.gfx) {
            debug(&format!("renew: {e}"));
        }
        self.painter.forget_bitmaps();
        if let Some(c) = &mut self.companion {
            c.forget();
        }
        self.place_window();
        self.kick();
    }

    pub(in crate::bar) fn out_of_sight(&self) -> bool {
        self.hide.get() == 1.0 && !self.hide.moving()
    }

    pub(in crate::bar) fn redraw(&mut self) {
        if !self.animating() && !self.out_of_sight() {
            self.render();
        }
    }

    pub(in crate::bar) fn redraw_tick(&mut self) {
        if self.animating() || self.out_of_sight() {
            return;
        }
        if !self.layer.partial() {
            self.render();
            return;
        }
        let half = self.scene.clock.get();
        let mut range = (-half, half);
        let progress = self.music_open && self.music().is_some_and(|n| n.playing);
        for p in self.scene.place(false) {
            let key = &self.scene.elem(&p).key;
            let live = matches!(key, Key::Usage | Key::Battery | Key::Network | Key::Disk | Key::Timer | Key::WorldClock | Key::Keyboard);
            if live || (*key == Key::Music && progress) {
                range = (range.0.min(p.x), range.1.max(p.x + p.w));
            }
        }
        self.render_in(Some(range));
    }

    pub(in crate::bar) fn animating(&self) -> bool {
        self.ticker.as_ref().is_some_and(Ticker::running)
    }

    pub(in crate::bar) fn kick(&mut self) {
        match &self.ticker {
            Some(t) if !t.running() => {
                self.last_t = motion::frame_time();
                self.kicked = true;
                t.start();
            }
            Some(_) => {}
            None => {
                self.last_t = motion::frame_time();
                unsafe { SetTimer(Some(self.hwnd), TIMER_FRAME, 15, None) };
            }
        }
    }

    pub(in crate::bar) fn frame(&mut self) {
        let t = motion::frame_time();
        // Still the same refresh: nothing new to show.
        if t <= self.last_t {
            if let Some(t) = &self.ticker {
                t.frame_done();
            }
            return;
        }
        let raw = (t - self.last_t) as f32;
        let dt = raw.clamp(0.0, 0.1);
        self.last_t = t;
        let (mut moving, dropped) = self.scene.step(dt);
        if dropped {
            self.targets = self.scene.place(true);
        }
        moving |= step_map(&mut self.hover_fx, dt, 0.0);
        moving |= step_map(&mut self.press_fx, dt, 1.0);
        moving |= step_map(&mut self.rise_fx, dt, 0.0);
        moving |= self.lift.step(dt) | self.center_on.step(dt) | self.step_center(dt) | self.step_start(dt) | self.step_launcher(dt);
        let list = &self.list;
        let looks = &mut self.looks;
        self.launching.retain_mut(|(key, since, last)| {
            *since += dt;
            *last += dt;
            let running = list.apps.iter().any(|a| &a.key == key && !a.windows.is_empty());
            if running || *since > HOP_FOR {
                return false;
            }
            if *last >= HOP_EVERY {
                *last = 0.0;
                if let Some(l) = looks.get_mut(key.as_str()) {
                    l.hop.kick(-HOP_KICK);
                }
            }
            true
        });
        moving |= !self.launching.is_empty();
        for l in self.looks.values_mut() {
            moving |= l.dot.step(dt) | l.active.step(dt) | l.hop.step(dt);
        }
        for v in &mut self.rings {
            moving |= v.step(dt);
        }
        moving |= self.shown_volume.step(dt) | self.pause.step(dt) | self.zoom.step(dt) | self.hide.step(dt);
        moving |= self.timer_run.step(dt) | self.pulse.step(dt) | self.title_scroll.step(dt) | self.morph.step(dt);
        let shelf_moved = self.shelf.as_mut().is_some_and(|s| s.step(dt));
        if shelf_moved {
            moving = true;
            self.draw_shelf();
        }
        if self.thumbs.step(dt) {
            moving = true;
            let a = self.thumbs.get();
            self.peek.iter().chain(self.peek_out.iter()).for_each(|p| p.set_opacity(a));
        } else if self.peek_out.is_some() && self.thumbs.get() == 0.0 {
            self.peek_out = None;
        }
        moving |= self.dragging || self.pin_drag.as_ref().is_some_and(|d| d.active);
        let drawn = Instant::now();
        if !self.out_of_sight() || self.faded > 0.0 {
            self.render();
        }
        if let Some(trace) = &mut self.trace {
            let gap = self.traced.elapsed().as_secs_f32() * 1000.0;
            self.traced = Instant::now();
            trace.push((raw * 1000.0, drawn.elapsed().as_secs_f32() * 1000.0, gap, self.kicked));
            self.kicked = false;
            if trace.len() >= 4000 {
                self.write_trace();
            }
        }
        if !moving {
            self.settle();
        }
        if let Some(t) = &self.ticker {
            t.frame_done();
        }
    }

    pub(in crate::bar) fn write_trace(&mut self) {
        let Some(trace) = &mut self.trace else { return };
        let csv: String = trace.drain(..).map(|(dt, ms, gap, k)| format!("{dt:.3},{ms:.3},{gap:.3},{}\n", k as u8)).collect();
        let path = std::env::temp_dir().join("atelier-frames.csv");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, csv.as_bytes()));
    }

    pub(in crate::bar) fn settle(&mut self) {
        match &self.ticker {
            Some(t) => t.stop(),
            None => unsafe {
                _ = KillTimer(Some(self.hwnd), TIMER_FRAME);
            },
        }
        if self.out_of_sight() {
            if let Some(p) = self.next.take() {
                self.apply_place(p, true);
                return;
            }
            self.set_region(self.strip_px());
            if let Some(eq) = &mut self.eq {
                eq.update(None, false, 1.0);
            }
            if let Some(c) = &mut self.companion {
                c.update(&self.gfx, None, Pose::Idle);
            }
        } else {
            self.set_region(self.reach(self.drawn));
        }
        let (list, scene) = (&self.list, &self.scene);
        self.looks.retain(|k, _| list.apps.iter().any(|a| &a.key == k) || scene.find(&Key::App(k.clone())).is_some());
        self.check_cover();
    }

    pub(in crate::bar) fn animations(&self) -> Option<u32> {
        if self.hide.target() != 0.0 || self.next.is_some() {
            return None;
        }
        let weather = self.config.shown(Widget::Weather) && self.styles.weather_animate && self.live.weather.is_some();
        weather.then_some(50)
    }

    pub(in crate::bar) fn pose(&self) -> Pose {
        match self.cameo {
            Some(Pose::Party) => Pose::Party,
            Some(p) if !self.pomodoro.running() => p,
            _ => Pose::of(&self.live.pomodoro),
        }
    }

    /// Plays a one-off movement, then goes back to what it was doing.
    pub(in crate::bar) fn cameo(&mut self, pose: Pose) {
        if self.styles.pomodoro == PomodoroStyle::Buddy && self.config.shown(Widget::Timer) {
            self.cameo = Some(pose);
            unsafe { SetTimer(Some(self.hwnd), TIMER_CAMEO, (pose.clip().secs * 1000.0) as u32, None) };
        }
    }

    pub(in crate::bar) fn update_anim(&mut self) {
        let want = self.animations();
        if want != self.anim_ms {
            self.anim_ms = want;
            unsafe {
                match want {
                    Some(ms) => _ = SetTimer(Some(self.hwnd), TIMER_ANIM, ms, None),
                    None => _ = KillTimer(Some(self.hwnd), TIMER_ANIM),
                }
            }
            if want.is_none() {
                self.redraw();
            }
        }
    }

    pub(in crate::bar) fn anim_frame(&mut self) {
        self.update_anim();
        if self.anim_ms.is_none() || self.animating() || self.out_of_sight() {
            return;
        }
        if !self.layer.partial() {
            self.render();
            return;
        }
        let range = self
            .scene
            .place(false)
            .into_iter()
            .filter(|p| self.scene.elem(p).key == Key::Weather)
            .fold(None, |r: Option<(f32, f32)>, p| Some(r.map_or((p.x, p.x + p.w), |(a, b)| (a.min(p.x), b.max(p.x + p.w)))));
        if let Some(r) = range {
            self.render_in(Some(r));
        }
    }
}
