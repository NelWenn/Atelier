//! Opening, drawing and closing the menu: one window of glass per slab.

use super::*;

impl Bar {
    pub(in crate::bar) fn start_replaced(&self) -> bool {
        self.config.flag("startmenu", "replace")
    }

    pub(in crate::bar) fn start_weather(&self) -> bool {
        self.start_used && self.start_replaced() && self.config.flag("startmenu", "weather")
    }

    // From the options: the apps read before the first opening, and the keys that open, watched by the main bar alone.
    pub(in crate::bar) fn apply_start(&mut self) {
        let main = self.others.is_some();
        let (start, launcher) = (main && self.start_replaced(), main && self.launcher_on());
        let win = start && self.config.flag("startmenu", "winkey");
        let space = launcher.then(|| self.launcher_key());
        WinKey::want(win, space);
        if !win && space.is_none() {
            self.winkey = None;
        } else if self.winkey.is_none() {
            self.winkey = WinKey::watch(self.hwnd, WM_WINKEY);
        }
        self.ready_launcher(launcher);
        if (start || launcher) && self.start_data.apps.is_empty() {
            self.refresh_start();
        }
    }

    // The big panels, whichever is open.
    pub(in crate::bar) fn close_panels(&mut self) {
        self.close_center();
        self.close_start();
        self.close_launcher(false);
    }

    pub(in crate::bar) fn toggle_start(&mut self) {
        if self.start.is_some() {
            self.close_start();
        } else {
            self.open_start();
        }
    }

    pub(in crate::bar) fn open_start(&mut self) {
        self.hide_tip();
        self.close_menu();
        self.close_peek();
        self.close_center();
        if !std::mem::replace(&mut self.start_used, true) {
            self.update_feeds();
        }
        self.start = Some(Start::new(&self.config, self.start_sort));
        self.refresh_start();
        self.draw_start();
        self.update_shown(false);
        self.kick();
        self.arm_tick();
    }

    pub(in crate::bar) fn close_start(&mut self) {
        let Some(s) = self.start.take() else { return };
        if s.drag.is_some() {
            unsafe { _ = ReleaseCapture() };
        }
        self.want_tip(None);
        self.start_wins.iter_mut().for_each(Popup::hide);
        self.arm_tick();
        self.update_shown(true);
    }

    // The apps, files and icons that changed since, read in the background.
    pub(in crate::bar) fn refresh_start(&mut self) {
        let bar = self.hwnd.0 as isize;
        let px = data::icon_px(self.scale() * Look::of(&self.config).scale);
        self.start_data.refresh(px, Box::new(move || unsafe { _ = PostMessageW(Some(HWND(bar as _)), WM_START, WPARAM(0), LPARAM(0)) }));
    }

    pub(in crate::bar) fn on_start_news(&mut self) {
        if !self.start_data.take() {
            return;
        }
        self.find_launcher();
        if let Some(s) = &mut self.start {
            if !s.query.is_empty() {
                s.find(&self.start_data);
            }
            s.places.clear();
            self.draw_start();
        }
    }

    pub(in crate::bar) fn start_ticks(&self) -> bool {
        self.start.is_some() && self.music().is_some_and(|n| n.playing)
    }

    pub(in crate::bar) fn step_start(&mut self, dt: f32) -> bool {
        let moving = self.start.as_mut().is_some_and(|s| s.step(dt));
        if moving {
            self.draw_start();
        }
        moving
    }

    pub(in crate::bar) fn draw_start(&mut self) {
        if self.start.is_none() {
            return;
        }
        let (scale, edge) = (self.scale(), self.place.edge);
        let m = &self.place.monitor;
        let beside = if self.vertical() { 0.0 } else { self.place.margin + self.place.thick * self.zoom.get() + POPUP_GAP };
        let room = (self.popup_room(), (m.bottom - m.top) as f32 / scale - 16.0 - beside);
        let media = music(&self.now, &self.config);
        let progress =
            media.and_then(|n| n.timeline.map(|t| (t.position_at(Instant::now(), n.playing) / t.duration.max(1.0)) as f32)).unwrap_or(0.0);
        let playing = media.is_some();
        let Some(s) = self.start.as_mut() else { return };
        let (painter, before) = (&self.painter, s.slabs.clone());
        s.build(
            &self.start_data,
            &Shown {
                media: media.filter(|_| s.look.show.media),
                progress,
                weather: self.live.weather.as_ref().filter(|w| s.look.show.weather && w.temp.is_some()),
                now: unsafe { GetLocalTime() },
                ink: center::on_accent(painter.accent, painter.accent2),
                measure: &|text, font| painter.measure_center(text, font),
            },
        );
        let (w, h) = extent(&s.slabs);
        // The chosen size, then smaller if the screen asks for it.
        let (look, slabs) = (s.look, s.slabs.clone());
        let k = look.scale.min(room.0 / w).min(room.1 / h);
        if slabs != before {
            self.place_start(&slabs, look, k, edge);
        }
        let Some(s) = self.start.as_ref() else { return };
        let art = self.art.as_ref().filter(|_| playing);
        let painter = &mut self.painter;
        for (win, slab) in self.start_wins.iter().zip(&s.slabs) {
            let look = paint::CenterLook {
                open: s.open.get(),
                glow: &s.glow,
                pressed: s.pressed.filter(|p| s.hover == Some(*p)),
                only: Some(*slab),
                frame: Some((*slab, look.corner)),
            };
            win.draw(self.place.dpi * k, |ctx| {
                shifted(ctx, -slab.left, -slab.top);
                painter.paint_center(ctx, &s.items, &look, art);
            });
        }
    }

    // One window per slab: the first takes the keyboard, the others never do.
    fn place_start(&mut self, slabs: &[D2D_RECT_F], look: Look, k: f32, edge: Edge) {
        let s = self.scale();
        while self.start_wins.len() < slabs.len() {
            let kind = if self.start_wins.is_empty() { Kind::Menu } else { Kind::Tooltip };
            let Ok(win) = Popup::new(&self.gfx, kind, POPUP_TINT) else { return };
            win.set_glass(true);
            self.start_wins.push(win);
        }
        let (l, r) = self.scene.extents(false);
        let along = match look.place {
            Place::Bar => (l + r) / 2.0,
            Place::Start => self.hit_center(Hit::Start),
            Place::Corner => -1.0e6,
        };
        let (w, h) = extent(slabs);
        let all = self.popup_rect(along, w * k, h * k);
        let px = |v: f32| (v * s * k).round() as i32;
        for (i, win) in self.start_wins.iter_mut().enumerate().rev() {
            let Some(b) = slabs.get(i) else {
                win.hide();
                continue;
            };
            let at = RECT {
                left: all.left + px(b.left),
                top: all.top + px(b.top),
                right: all.left + px(b.right),
                bottom: all.top + px(b.bottom),
            };
            win.set_tint(D2D1_COLOR_F { a: look.opacity, ..POPUP_TINT });
            win.show(at, look.corner * s * k, s * k, edge);
        }
    }
}

fn shifted(ctx: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext, x: f32, y: f32) {
    use windows::Foundation::Numerics::Matrix3x2;
    let mut base = Matrix3x2::identity();
    unsafe {
        ctx.GetTransform(&mut base);
        ctx.SetTransform(&(Matrix3x2::translation(x, y) * base));
    }
}
