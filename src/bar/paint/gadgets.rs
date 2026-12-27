//! Small widgets: battery, network, disk, notifications, search, world clock, keyboard.

use super::*;

pub(in crate::bar) const RED: D2D1_COLOR_F = rgba(1.0, 0.271, 0.227, 1.0);

pub(in crate::bar) const BOLT: &str = "M13.2 2.5L5 13.4h6.1L10.3 21.5l8.2-10.9h-6.1z";

pub(in crate::bar) const WIFI: &str = "M2.8 9.2a13.2 13.2 0 0 1 18.4 0M5.9 12.5a8.6 8.6 0 0 1 12.2 0M9 15.8a4.2 4.2 0 0 1 6 0M12 19.4h.01";

pub(in crate::bar) const WIFI_OFF: &str =
    "M2.8 9.2a13.2 13.2 0 0 1 18.4 0M5.9 12.5a8.6 8.6 0 0 1 12.2 0M9 15.8a4.2 4.2 0 0 1 6 0M12 19.4h.01M4 4l16 16";

pub(in crate::bar) const ETHERNET: &str = "M5 6.5h14v10h-3.5V19h-7v-2.5H5zM9 10v2.5M12 10v2.5M15 10v2.5";

pub(super) const DESKTOP: &str = "M3.5 5h17v11h-17zM8.5 19.5h7M12 16v3.5";

pub(in crate::bar) const BELL: &str = "M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5h4";

pub(in crate::bar) const LENS: &str = "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13zM15.3 15.3L20 20";

pub(super) fn cell(s: &Spot, m: &Model) -> D2D_RECT_F {
    if m.edge.vertical() {
        let a = s.x + s.w / 2.0;
        rect(a - ISLAND_H / 2.0, MID - s.w / 2.0, ISLAND_H, s.w)
    } else {
        isle(m, s.x, s.w)
    }
}

pub(in crate::bar) fn inset(r: D2D_RECT_F, k: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: r.left + k, top: r.top + k, right: r.right - k, bottom: r.bottom - k }
}

impl Painter {
    pub(super) unsafe fn gadget(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let show = e.show.get();
        let pushed = self.push(ctx, show);
        let b = cell(s, m);
        let key = Hover::Elem(e.key.clone());
        if e.key == Key::WorldClock {
            unsafe { self.island(ctx, brush, b, 1.0) };
        }
        if e.key == Key::Search && m.styles.search_pill && !m.edge.vertical() {
            let pill = D2D_RECT_F { left: b.left + 2.0, top: b.top + 8.0, right: b.right - 2.0, bottom: b.bottom - 8.0 };
            unsafe { self.island(ctx, brush, pill, 1.0) };
        }
        self.highlight(ctx, brush, m, &key, inset(b, 2.0), 10.0);
        let saved = self.base;
        self.base = self.lift(m, &key, center(&b), show, 1.0, 0.0);
        unsafe { ctx.SetTransform(&self.base) };
        let v = m.edge.vertical();
        match e.key {
            Key::Battery => self.battery(ctx, brush, b, v, m),
            Key::Network => self.network(ctx, brush, b, v, m),
            Key::Disk => self.disk(ctx, brush, b, v, m),
            Key::Timer => self.pomodoro(ctx, brush, b, v, m),
            Key::Notifications => self.notifications(ctx, brush, b, m),
            Key::Weather => self.weather(ctx, brush, b, v, m),
            Key::Search => self.search(ctx, brush, b, v, m),
            Key::WorldClock => self.world(ctx, brush, b, v, m),
            Key::Keyboard => self.keyboard(ctx, brush, b, v, m),
            _ => {}
        }
        if e.key == Key::Timer
            && let Some(c) = &mut self.companion
        {
            c.3 = show;
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        self.pop(ctx, pushed);
    }

    pub(in crate::bar) fn ring(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        c: Vector2,
        r: f32,
        fraction: Option<f32>,
        color: D2D1_COLOR_F,
        width: f32,
    ) {
        let around = rect(c.x - r, c.y - r, 2.0 * r, 2.0 * r);
        unsafe {
            let track = self.paint_of(ctx, brush, around, with_alpha(color, color.a * if fraction.is_some() { 0.22 } else { 0.1 }));
            ctx.DrawEllipse(&D2D1_ELLIPSE { point: c, radiusX: r, radiusY: r }, &track, width, None::<&ID2D1StrokeStyle>);
            if let Some(arc) = fraction.and_then(|f| ring_arc(&self.factory, c, r, f.clamp(0.0, 1.0))) {
                let b = self.paint_of(ctx, brush, around, color);
                ctx.DrawGeometry(&arc, &b, width, &self.stroke);
            }
        }
    }

    pub(in crate::bar) fn glyph(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        d: &'static str,
        c: Vector2,
        size: f32,
        ink: Ink,
        color: D2D1_COLOR_F,
    ) {
        self.path(ctx, brush, d, 24.0, c.x - size / 2.0, c.y - size / 2.0, size, ink, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn lines(
        &self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        b: D2D_RECT_F,
        a: (&str, &IDWriteTextFormat, D2D1_COLOR_F),
        c: (&str, &IDWriteTextFormat, D2D1_COLOR_F),
        gap: f32,
    ) {
        let mid = (b.top + b.bottom) / 2.0;
        self.text(ctx, brush, a.0, a.1, rect(b.left, mid - gap - 8.0, b.right - b.left, 16.0), DWRITE_TEXT_ALIGNMENT_CENTER, a.2);
        self.text(ctx, brush, c.0, c.1, rect(b.left, mid + gap - 8.0, b.right - b.left, 16.0), DWRITE_TEXT_ALIGNMENT_CENTER, c.2);
    }

    pub(in crate::bar) fn battery_glyph(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        c: Vector2,
        k: f32,
        b: Option<Battery>,
    ) {
        let (w, h) = (22.0 * k, 11.0 * k);
        let body = rect(c.x - w / 2.0 - 1.0, c.y - h / 2.0, w, h);
        unsafe {
            brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.8));
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: body, radiusX: 3.0 * k, radiusY: 3.0 * k },
                brush,
                1.2,
                None::<&ID2D1StrokeStyle>,
            );
        }
        fill(ctx, brush, rect(body.right + 1.0, c.y - 2.5 * k, 1.8 * k, 5.0 * k), 0.9 * k, rgba(1.0, 1.0, 1.0, 0.6));
        let Some(b) = b else { return };
        let level = b.percent as f32 / 100.0;
        let color = if b.charging {
            GREEN
        } else if b.percent <= 20 {
            RED
        } else {
            WHITE
        };
        if level > 0.0 {
            fill(ctx, brush, rect(body.left + 2.0, body.top + 2.0, ((w - 4.0) * level).max(1.5), h - 4.0), 1.5 * k, color);
        }
        if b.charging {
            self.glyph(ctx, brush, BOLT, Vector2::new(body.left + w / 2.0, c.y), 12.0 * k, Ink::Fill, WHITE);
        }
    }

    pub(in crate::bar) fn battery(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let st = m.styles;
        let b = m.live.battery;
        let pct = b.map_or("--".to_owned(), |b| percent(f32::from(b.percent)));
        let c = center(&r);
        match st.battery {
            BatteryStyle::Icon if st.battery_percent => {
                if v {
                    self.battery_glyph(ctx, brush, Vector2::new(c.x, r.top + 16.0), 1.0, b);
                    self.text(
                        ctx,
                        brush,
                        &pct,
                        &self.fonts.value,
                        rect(r.left, r.top + 28.0, r.right - r.left, 18.0),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        LABEL,
                    );
                } else {
                    self.battery_glyph(ctx, brush, Vector2::new(r.left + 19.0, c.y), 1.0, b);
                    self.text(
                        ctx,
                        brush,
                        &pct,
                        &self.fonts.device,
                        rect(r.left + 34.0, r.top, r.right - r.left - 36.0, r.bottom - r.top),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        WHITE,
                    );
                }
            }
            BatteryStyle::Icon => self.battery_glyph(ctx, brush, c, 1.0, b),
            BatteryStyle::Ring => {
                let color = b.map_or(WHITE, |b| {
                    if b.charging {
                        GREEN
                    } else if b.percent <= 20 {
                        RED
                    } else {
                        WHITE
                    }
                });
                self.ring(ctx, brush, c, 15.0, b.map(|b| b.percent as f32 / 100.0), color, 2.8);
                match b {
                    Some(b) if st.battery_percent => self.text(
                        ctx,
                        brush,
                        &b.percent.to_string(),
                        &self.fonts.value,
                        rect(c.x - 15.0, c.y - 8.0, 30.0, 16.0),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        WHITE,
                    ),
                    Some(b) if b.charging => self.glyph(ctx, brush, BOLT, c, 15.0, Ink::Fill, WHITE),
                    _ => self.battery_glyph(ctx, brush, c, 0.6, b),
                }
            }
            BatteryStyle::Percent => {
                let charging = b.is_some_and(|b| b.charging);
                let color = if b.is_some_and(|b| b.percent <= 20 && !b.charging) { RED } else { WHITE };
                if charging {
                    let at = if v { Vector2::new(c.x, r.top + 9.0) } else { Vector2::new(r.left + 9.0, c.y) };
                    self.glyph(ctx, brush, BOLT, at, 12.0, Ink::Fill, GREEN);
                }
                let t = if v && charging {
                    rect(r.left, r.top + 14.0, r.right - r.left, r.bottom - r.top - 14.0)
                } else if charging {
                    rect(r.left + 14.0, r.top, r.right - r.left - 14.0, r.bottom - r.top)
                } else {
                    r
                };
                let digits = if v { pct.replace('\u{202f}', "") } else { pct };
                self.text(ctx, brush, &digits, &self.fonts.device, t, DWRITE_TEXT_ALIGNMENT_CENTER, color);
            }
        }
    }

    pub(in crate::bar) fn network(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let t = m.live.traffic;
        if !m.styles.net_speeds {
            let d = match t.link {
                Link::Wifi => WIFI,
                Link::Ethernet => ETHERNET,
                Link::None => WIFI_OFF,
            };
            let color = if t.link == Link::None { SECONDARY } else { WHITE };
            self.glyph(ctx, brush, d, center(&r), 20.0, Ink::Stroke(1.9), color);
            return;
        }
        let (down, up) = (format!("↓ {}", rate(t.down, v)), format!("↑ {}", rate(t.up, v)));
        let f = if v { &self.fonts.tiny } else { &self.fonts.value };
        self.lines(ctx, brush, r, (&down, f, WHITE), (&up, f, SECONDARY), 7.5);
    }

    pub(in crate::bar) fn disk(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let st = m.styles;
        let used = m.live.disk.map(|(free, total)| 1.0 - free as f32 / total.max(1) as f32);
        let color = if used.is_some_and(|u| u > 0.9) { RED } else { self.accent };
        let letter = st.drive.to_string();
        let c = center(&r);
        match st.disk {
            DiskStyle::Ring => {
                self.ring(ctx, brush, c, 15.0, used, color, 2.8);
                self.text(
                    ctx,
                    brush,
                    &letter,
                    &self.fonts.device,
                    rect(c.x - 15.0, c.y - 8.0, 30.0, 16.0),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    WHITE,
                );
            }
            DiskStyle::Bar => {
                let (l, g) = if v {
                    (rect(r.left, c.y - 17.0, r.right - r.left, 16.0), rect(c.x - 15.0, c.y + 5.0, 30.0, 5.0))
                } else {
                    (rect(r.left + 4.0, r.top, 20.0, r.bottom - r.top), rect(r.left + 26.0, c.y - 2.5, r.right - r.left - 32.0, 5.0))
                };
                self.text(ctx, brush, &format!("{letter}:"), &self.fonts.device, l, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
                fill(ctx, brush, g, 2.5, TRACK);
                if let Some(u) = used {
                    self.fill_of(ctx, brush, rect(g.left, g.top, ((g.right - g.left) * u).max(5.0), g.bottom - g.top), 2.5, color);
                }
            }
            DiskStyle::Text => {
                let free = m.live.disk.map_or("--".to_owned(), |(f, _)| bytes(f));
                if v {
                    let (n, unit) = free.split_once('\u{202f}').unwrap_or((&free, ""));
                    self.lines(ctx, brush, r, (n, &self.fonts.device, WHITE), (unit, &self.fonts.tiny, SECONDARY), 7.0);
                } else {
                    self.text(ctx, brush, &fill_in(t("{} libres"), &[&free]), &self.fonts.small, r, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
                }
            }
        }
    }

    pub(in crate::bar) fn notifications(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, m: &Model) {
        let c = center(&r);
        self.glyph(ctx, brush, BELL, c, 20.0, Ink::Stroke(1.9), WHITE);
        let Some(n) = m.live.notifications.filter(|&n| m.styles.badge && n > 0) else { return };
        let label = if n > 9 { "9+".to_owned() } else { n.to_string() };
        let w = if n > 9 { 18.0 } else { 14.0 };
        let badge = rect(c.x + 3.0, c.y - 13.0, w, 14.0);
        self.fill_of(ctx, brush, badge, 7.0, self.accent);
        self.text(ctx, brush, &label, &self.fonts.tiny, badge, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
    }

    pub(in crate::bar) fn search(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        if m.styles.search_pill && !v {
            let mid = (r.top + r.bottom) / 2.0;
            self.glyph(ctx, brush, LENS, Vector2::new(r.left + 20.0, mid), 15.0, Ink::Stroke(2.0), MUTED);
            self.text(
                ctx,
                brush,
                t("Rechercher"),
                &self.fonts.body,
                rect(r.left + 34.0, r.top, r.right - r.left - 40.0, r.bottom - r.top),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                SECONDARY,
            );
        } else {
            self.glyph(ctx, brush, LENS, center(&r), 19.0, Ink::Stroke(2.0), WHITE);
        }
    }

    pub(in crate::bar) fn world(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let (time, place) = (&m.live.world.0, &m.live.world.1);
        if v {
            self.lines(ctx, brush, inset(r, 2.0), (time, &self.fonts.device, WHITE), (place, &self.fonts.tiny, SECONDARY), 7.5);
        } else {
            self.lines(ctx, brush, inset(r, 4.0), (time, &self.fonts.big, WHITE), (place, &self.fonts.small, SECONDARY), 8.5);
        }
    }

    pub(in crate::bar) fn keyboard(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let (code, name, _) = &m.live.keyboard;
        if m.styles.keyboard_name && !v {
            self.text(ctx, brush, name, &self.fonts.device, inset(r, 6.0), DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
            return;
        }
        let c = center(&r);
        let cap = rect(c.x - 14.0, c.y - 11.0, 28.0, 22.0);
        unsafe {
            brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.55));
            ctx.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: cap, radiusX: 5.5, radiusY: 5.5 }, brush, 1.2, None::<&ID2D1StrokeStyle>);
        }
        self.text(ctx, brush, code, &self.fonts.header, cap, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
    }
}
