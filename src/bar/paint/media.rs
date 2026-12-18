//! The music player: album art, title, progress and controls.

use super::*;

impl Painter {
    pub(in crate::bar) unsafe fn music(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let show = e.show.get();
        let v = m.edge.vertical();
        let wide = m.styles.music == MusicStyle::Wide && !v;
        let open = music_open(s.w, m.styles, v);
        let pushed = self.push(ctx, show);
        let island = isle(m, s.x, s.w);
        let panel = if wide { 1.0 } else { (open * 2.5).min(1.0) };
        unsafe { self.island(ctx, brush, island, panel) };
        if let Some([r, g, b]) = m.tint.filter(|_| panel > 0.002) {
            let c = rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0);
            let (from, to) = if s.row == 0 { (island.right, island.left) } else { (island.left, island.right) };
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: with_alpha(c, 0.30 * panel) },
                D2D1_GRADIENT_STOP { position: 1.0, color: with_alpha(c, 0.0) },
            ];
            unsafe {
                if let Ok(stops) = ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                    let line =
                        D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2::new(from, MID), endPoint: Vector2::new(to, MID) };
                    if let Ok(g) = ctx.CreateLinearGradientBrush(&line, None, &stops) {
                        ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: island, radiusX: 13.0, radiusY: 13.0 }, &g);
                    }
                }
            }
        }
        let art = art_rect(s, m.styles, v);
        let key = Hover::Elem(Key::Music);
        unsafe { ctx.SetTransform(&self.lift(m, &key, center(&art), show, art_lift(s, m.styles, v), 0.0)) };
        let radius = ART_RADIUS * (art.right - art.left);
        if !self.draw_art(ctx, m.art, art, radius) {
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: rgba(1.0, 0.690, 0.478, 1.0) },
                D2D1_GRADIENT_STOP { position: 0.55, color: rgba(0.910, 0.314, 0.478, 1.0) },
                D2D1_GRADIENT_STOP { position: 1.0, color: rgba(0.420, 0.247, 0.839, 1.0) },
            ];
            unsafe {
                if let Ok(stops) = ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                    let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2::new(art.left, art.top),
                        endPoint: Vector2::new(art.right, art.bottom),
                    };
                    if let Ok(g) = ctx.CreateLinearGradientBrush(&line, None, &stops) {
                        ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: art, radiusX: radius, radiusY: radius }, &g);
                    }
                }
            }
            let saved = self.base;
            unsafe { ctx.GetTransform(&mut self.base) };
            let n = (art.right - art.left) * 0.5;
            self.path(ctx, brush, MUSIC_NOTE, 24.0, art.left + n / 2.0, art.top + n / 2.0, n, Ink::Stroke(2.0), WHITE);
            self.base = saved;
        }
        unsafe {
            brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.12));
            let inner = D2D_RECT_F { left: art.left + 0.25, top: art.top + 0.25, right: art.right - 0.25, bottom: art.bottom - 0.25 };
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: inner, radiusX: radius, radiusY: radius },
                brush,
                0.5,
                None::<&ID2D1StrokeStyle>,
            );
            ctx.SetTransform(&self.base);
        }
        let (a, ac) = if wide { (1.0, reveal(open)) } else { (reveal(open), reveal(open)) };
        if a > 0.002 {
            self.clip(ctx, island);
            let (title, artist) = m.media.map_or(("", ""), |n| (n.title.as_str(), n.artist.as_str()));
            let tw = (s.w - 60.0).min(152.0);
            let tb = block(s, 52.0, tw);
            let align = if s.row == 0 && !wide { DWRITE_TEXT_ALIGNMENT_TRAILING } else { DWRITE_TEXT_ALIGNMENT_LEADING };
            let (ty, ay) = if m.progress.is_some() { (PAD + 6.0, PAD + 22.5) } else { (PAD + 9.0, PAD + 26.0) };
            let long = self.measure_with(&self.fonts.title, title);
            if wide && long > tw && m.scroll < -0.5 {
                self.clip(ctx, rect(tb, ty - 2.0, tw, 21.0));
                self.text(
                    ctx,
                    brush,
                    title,
                    &self.fonts.title,
                    rect(tb + m.scroll, ty, long + 2.0, 17.0),
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    WHITE,
                );
                self.unclip(ctx);
            } else {
                self.text(ctx, brush, title, &self.fonts.title, rect(tb, ty, tw, 17.0), align, with_alpha(WHITE, a));
            }
            self.text(ctx, brush, artist, &self.fonts.small, rect(tb, ay, tw, 15.0), align, with_alpha(SECONDARY, a));
            if let Some(p) = m.progress {
                let bar = rect(tb, PAD + 40.5, tw, 3.0);
                fill(ctx, brush, bar, 1.5, with_alpha(TRACK, a));
                if p > 0.0 {
                    fill(
                        ctx,
                        brush,
                        rect(tb, bar.top, (tw * p.clamp(0.0, 1.0)).max(3.0), 3.0),
                        1.5,
                        with_alpha(rgba(1.0, 1.0, 1.0, 0.85), a),
                    );
                }
            }
            let a = ac;
            let c = block(s, 210.0, 84.0);
            for (hit, x, w, size) in [(Hit::Prev, c, 26.0, 15.0), (Hit::Play, c + 26.0, 32.0, 18.0), (Hit::Next, c + 58.0, 26.0, 15.0)] {
                let key = Hover::Part(hit);
                let mid = Vector2::new(x + w / 2.0, MID);
                let h = m.hover(&key);
                if h > 0.002 {
                    unsafe {
                        brush.SetColor(&with_alpha(HOVER, h * a));
                        ctx.FillEllipse(&D2D1_ELLIPSE { point: mid, radiusX: 15.0, radiusY: 15.0 }, brush);
                    }
                }
                let k = m.press(&key) * (1.0 + 0.06 * h);
                let t = Matrix3x2::scale_around(k, k, mid) * self.base;
                let (gx, gy) = (mid.x - size / 2.0, mid.y - size / 2.0);
                match hit {
                    Hit::Prev => self.path_in(ctx, brush, t, BACKWARD, 24.0, gx, gy, size, Ink::Fill, with_alpha(WHITE, a)),
                    Hit::Next => self.path_in(ctx, brush, t, FORWARD, 24.0, gx, gy, size, Ink::Fill, with_alpha(WHITE, a)),
                    _ => {
                        let (play, pause) = (1.0 - m.pause, m.pause);
                        if play > 0.002 {
                            let t = Matrix3x2::scale_around(0.7 + 0.3 * play, 0.7 + 0.3 * play, mid) * t;
                            self.path_in(ctx, brush, t, PLAY, 24.0, gx, gy, size, Ink::Fill, with_alpha(WHITE, a * play));
                        }
                        if pause > 0.002 {
                            let t = Matrix3x2::scale_around(0.7 + 0.3 * pause, 0.7 + 0.3 * pause, mid) * t;
                            self.path_in(ctx, brush, t, PAUSE, 24.0, gx, gy, size, Ink::Fill, with_alpha(WHITE, a * pause));
                        }
                    }
                }
            }
            self.unclip(ctx);
        }
        self.pop(ctx, pushed);
    }

    pub(in crate::bar) fn draw_art(&mut self, ctx: &ID2D1DeviceContext, art: Option<&Arc<Icon>>, r: D2D_RECT_F, radius: f32) -> bool {
        let Some(icon) = art else {
            self.art = None;
            return false;
        };
        let key = Arc::as_ptr(icon);
        if self.art.as_ref().is_none_or(|(k, _)| *k != key) {
            self.art = bitmap(ctx, icon).map(|b| (key, b));
        }
        let Some((_, bmp)) = &self.art else { return false };
        unsafe {
            let Ok(b) = ctx.CreateBitmapBrush(bmp, None, None) else { return false };
            let (iw, ih) = (icon.width.max(1) as f32, icon.height.max(1) as f32);
            let scale = ((r.right - r.left) / iw).max((r.bottom - r.top) / ih);
            let (dx, dy) = ((r.right - r.left - iw * scale) / 2.0, (r.bottom - r.top - ih * scale) / 2.0);
            b.SetTransform(&(Matrix3x2::scale(scale, scale) * Matrix3x2::translation(r.left + dx, r.top + dy)));
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &b);
        }
        true
    }
}
