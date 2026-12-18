//! The glass: sheen, border, widget frames, hover and selection styles.

use super::*;

impl Painter {
    pub(in crate::bar) fn lift(&self, m: &Model, key: &Hover, c: Vector2, show: f32, lift: f32, hop: f32) -> Matrix3x2 {
        let h = m.hover(key) * lift;
        let more: f32 = if m.styles.look.selection == Selection::Lift { 2.0 } else { 1.0 };
        let s = (0.55 + 0.45 * show) * (1.0 + 0.07 * more.min(1.3) * h) * m.press(key);
        let up = 2.0 * more * h - hop - m.rise(key);
        let (ix, iy) = inward(m.edge);
        Matrix3x2::scale_around(s, s, c) * Matrix3x2::translation(ix * up, iy * up) * self.base
    }

    pub(in crate::bar) fn highlight(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        m: &Model,
        key: &Hover,
        r: D2D_RECT_F,
        radius: f32,
    ) {
        let t = m.hover(key);
        if t > 0.002 {
            self.select(ctx, brush, m, r, radius, HOVER, t);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn select(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        m: &Model,
        r: D2D_RECT_F,
        radius: f32,
        base: D2D1_COLOR_F,
        t: f32,
    ) {
        let hover = base == HOVER;
        let acc = self.accent;
        match m.styles.look.selection {
            Selection::Glow => fill(ctx, brush, r, radius, with_alpha(base, t)),
            Selection::Pill => {
                let k = if hover { 0.24 } else { 0.34 };
                self.fill_of(ctx, brush, r, (r.right - r.left).min(r.bottom - r.top) / 2.0, with_alpha(acc, k * t));
            }
            Selection::Underline if hover => {
                let c = center(&r);
                let bar = match m.edge {
                    Edge::Bottom => rect(c.x - 8.0, r.bottom - 3.0, 16.0, 2.5),
                    Edge::Top => rect(c.x - 8.0, r.top + 0.5, 16.0, 2.5),
                    Edge::Left => rect(r.left + 0.5, c.y - 8.0, 2.5, 16.0),
                    Edge::Right => rect(r.right - 3.0, c.y - 8.0, 2.5, 16.0),
                };
                self.fill_of(ctx, brush, bar, 1.25, with_alpha(acc, t));
            }
            Selection::Ring => {
                let w = 1.5;
                let b = self.paint_of(ctx, brush, r, with_alpha(acc, if hover { 0.7 } else { 1.0 } * t));
                let edge =
                    D2D_RECT_F { left: r.left + w / 2.0, top: r.top + w / 2.0, right: r.right - w / 2.0, bottom: r.bottom - w / 2.0 };
                let k = (radius - w / 2.0).max(0.0);
                unsafe {
                    ctx.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: edge, radiusX: k, radiusY: k }, &b, w, None::<&ID2D1StrokeStyle>)
                };
            }
            Selection::Spotlight => self.spotlight(ctx, m, r, radius, if hover { 0.55 } else { 0.85 } * t),
            Selection::Tile => {
                let (k, rad) = (if hover { 0.7 } else { 1.0 } * t, radius.min(9.0));
                self.fill_of(ctx, brush, r, rad, with_alpha(acc, 0.17 * k));
                let b = self.paint_of(ctx, brush, r, with_alpha(acc, 0.5 * k));
                let edge = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
                unsafe {
                    ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: edge, radiusX: rad - 0.5, radiusY: rad - 0.5 },
                        &b,
                        1.0,
                        None::<&ID2D1StrokeStyle>,
                    )
                };
            }
            Selection::Underline | Selection::Lift | Selection::Dot => {}
        }
    }

    pub(in crate::bar) fn spotlight(&mut self, ctx: &ID2D1DeviceContext, m: &Model, r: D2D_RECT_F, radius: f32, a: f32) {
        let far = self.accent2.unwrap_or(self.accent);
        let key = colour_key(self.accent, far);
        if self.spot.as_ref().is_none_or(|(k, _)| *k != key) {
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: with_alpha(self.accent, 0.62) },
                D2D1_GRADIENT_STOP { position: 0.55, color: with_alpha(far, 0.22) },
                D2D1_GRADIENT_STOP { position: 1.0, color: with_alpha(far, 0.0) },
            ];
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2::new(0.0, 0.0),
                gradientOriginOffset: Vector2::new(0.0, 0.0),
                radiusX: 1.0,
                radiusY: 1.0,
            };
            self.spot = unsafe {
                ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                    .and_then(|c| ctx.CreateRadialGradientBrush(&props, None, &c))
            }
            .ok()
            .map(|g| (key, g));
        }
        let Some((_, g)) = &self.spot else { return };
        let (c, (w, h), (ix, iy)) = (center(&r), (r.right - r.left, r.bottom - r.top), inward(m.edge));
        unsafe {
            g.SetCenter(Vector2::new(c.x + ix * w / 2.0, c.y + iy * h / 2.0));
            g.SetRadiusX(if ix != 0.0 { w } else { w * 0.8 });
            g.SetRadiusY(if iy != 0.0 { h } else { h * 0.8 });
            g.SetOpacity(a.clamp(0.0, 1.0));
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, g);
        }
    }

    pub(in crate::bar) fn grad(&mut self, ctx: &ID2D1DeviceContext, a: D2D1_COLOR_F, b: D2D1_COLOR_F) -> Option<ID2D1LinearGradientBrush> {
        let key = colour_key(a, b);
        if let Some((_, g)) = self.grads.iter().find(|(k, _)| *k == key) {
            return Some(g.clone());
        }
        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: a }, D2D1_GRADIENT_STOP { position: 1.0, color: b }];
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2::new(0.0, 0.0), endPoint: Vector2::new(1.0, 1.0) };
        let g = unsafe {
            ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .and_then(|c| ctx.CreateLinearGradientBrush(&props, None, &c))
        }
        .ok()?;
        if self.grads.len() >= 24 {
            self.grads.clear();
        }
        self.grads.push((key, g.clone()));
        Some(g)
    }

    pub(in crate::bar) fn paint_of(
        &mut self,
        ctx: &ID2D1DeviceContext,
        solid: &ID2D1SolidColorBrush,
        r: D2D_RECT_F,
        color: D2D1_COLOR_F,
    ) -> ID2D1Brush {
        let accent = self.accent;
        if let Some(to) = self.accent2
            && (color.r, color.g, color.b) == (accent.r, accent.g, accent.b)
            && let Some(g) = self.grad(ctx, D2D1_COLOR_F { a: 1.0, ..accent }, D2D1_COLOR_F { a: 1.0, ..to })
        {
            let (w, h, c) = (r.right - r.left, r.bottom - r.top, center(&r));
            let (from, to) = if w > 2.0 * h {
                (Vector2::new(r.left, c.y), Vector2::new(r.right, c.y))
            } else if h > 2.0 * w {
                (Vector2::new(c.x, r.top), Vector2::new(c.x, r.bottom))
            } else {
                (Vector2::new(r.left, r.top), Vector2::new(r.right, r.bottom))
            };
            unsafe {
                g.SetStartPoint(from);
                g.SetEndPoint(to);
                g.SetOpacity(color.a);
            }
            return (*g).clone();
        }
        unsafe { solid.SetColor(&color) };
        (**solid).clone()
    }

    pub(in crate::bar) fn fill_of(
        &mut self,
        ctx: &ID2D1DeviceContext,
        solid: &ID2D1SolidColorBrush,
        r: D2D_RECT_F,
        radius: f32,
        color: D2D1_COLOR_F,
    ) {
        let b = self.paint_of(ctx, solid, r, color);
        unsafe {
            if radius > 0.0 {
                ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &b);
            } else {
                ctx.FillRectangle(&r, &b);
            }
        }
    }

    pub(in crate::bar) fn border(&self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, m: &Model) {
        let look = &m.styles.look;
        let (width, a) = match look.border {
            Border::None => return,
            Border::Subtle => (1.0, 0.14),
            Border::Strong => (1.6, 0.32),
        };
        let ((top, bottom), (l, r), k) = (look.body(), m.bar, width / 2.0);
        let body = if m.edge.vertical() {
            rect(top + k, l + k, bottom - top - width, r - l - width)
        } else {
            rect(l + k, top + k, r - l - width, bottom - top - width)
        };
        let radius = (look.radius - k).max(0.0);
        unsafe {
            brush.SetColor(&rgba(1.0, 1.0, 1.0, a));
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: body, radiusX: radius, radiusY: radius },
                brush,
                width,
                None::<&ID2D1StrokeStyle>,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) unsafe fn gloss(
        &mut self,
        ctx: &ID2D1DeviceContext,
        (left, right): (f32, f32),
        (top, bottom): (f32, f32),
        vertical: bool,
        radius: f32,
        presence: f32,
    ) {
        if presence < 0.002 {
            return;
        }
        if self.sheen.is_none() {
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: rgba(1.0, 1.0, 1.0, 0.07) },
                D2D1_GRADIENT_STOP { position: 0.46, color: rgba(1.0, 1.0, 1.0, 0.02) },
                D2D1_GRADIENT_STOP { position: 0.56, color: rgba(1.0, 1.0, 1.0, 0.0) },
            ];
            let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2::new(0.0, 0.0), endPoint: Vector2::new(0.0, 1.0) };
            self.sheen = unsafe {
                ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                    .and_then(|c| ctx.CreateLinearGradientBrush(&line, None, &c))
            }
            .ok();
        }
        let Some(g) = &self.sheen else { return };
        let h = bottom - top;
        let (start, end, r) = match vertical {
            true => (Vector2::new(top, 0.0), Vector2::new(bottom, 0.0), rect(top, left, h, right - left)),
            false => (Vector2::new(0.0, top), Vector2::new(0.0, bottom), rect(left, top, right - left, h)),
        };
        unsafe {
            g.SetStartPoint(start);
            g.SetEndPoint(end);
            g.SetOpacity(presence.min(1.0));
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, g);
        }
    }

    pub(in crate::bar) unsafe fn island(&self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, a: f32) {
        if r.right - r.left < 1.0 || a < 0.002 || !self.islands {
            return;
        }
        fill(ctx, brush, r, 13.0, with_alpha(ISLAND_FILL, a));
        let inner = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
        unsafe {
            brush.SetColor(&with_alpha(ISLAND_STROKE, a));
            let radius = 12.5f32.min((r.right - r.left) / 2.0);
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: inner, radiusX: radius, radiusY: radius },
                brush,
                1.0,
                None::<&ID2D1StrokeStyle>,
            );
            if r.right - r.left > 26.0 {
                fill(
                    ctx,
                    brush,
                    D2D_RECT_F { left: r.left + 12.0, top: r.top + 1.0, right: r.right - 12.0, bottom: r.top + 2.0 },
                    0.0,
                    with_alpha(ISLAND_SHINE, a),
                );
            }
        }
    }
}
