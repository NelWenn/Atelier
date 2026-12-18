//! The pomodoro: ring, minimal, and the animated tomato.

use super::*;

pub(in crate::bar) const SPARKLE: &str = "M12 2c.8 5.2 4.8 9.2 10 10-5.2.8-9.2 4.8-10 10-.8-5.2-4.8-9.2-10-10 5.2-.8 9.2-4.8 10-10z";

impl Painter {
    pub(in crate::bar) fn pomodoro(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let p = m.live.pomodoro;
        let color = match (p.phase, p.running) {
            (Phase::Work, true) => self.accent,
            (_, true) => GREEN,
            (Phase::Work, false) => with_alpha(self.accent, 0.7),
            (_, false) => with_alpha(GREEN, 0.7),
        };
        match m.styles.pomodoro {
            PomodoroStyle::Ring => self.pomodoro_ring(ctx, brush, r, v, m),
            PomodoroStyle::Minimal => {
                let mid = (r.top + r.bottom) / 2.0;
                let font = if v { &self.fonts.value } else { &self.fonts.big };
                self.text(
                    ctx,
                    brush,
                    &countdown(p.left),
                    font,
                    rect(r.left, mid - 10.0, r.right - r.left, 20.0),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    if p.running { WHITE } else { MUTED },
                );
                let w = (r.right - r.left - 16.0).max(0.0);
                fill(ctx, brush, rect(r.left + 8.0, mid + 11.0, w, 2.0), 1.0, TRACK);
                self.fill_of(ctx, brush, rect(r.left + 8.0, mid + 11.0, w * (p.left / p.total.max(1.0)), 2.0), 1.0, color);
            }
            PomodoroStyle::Buddy => {
                let c = if v {
                    Vector2::new((r.left + r.right) / 2.0, r.top + 22.0)
                } else {
                    Vector2::new(r.left + 22.0, (r.top + r.bottom) / 2.0 + 1.0)
                };
                self.buddy(ctx, brush, c, m);
                let text = countdown(p.left);
                if v {
                    self.text(
                        ctx,
                        brush,
                        &text,
                        &self.fonts.value,
                        rect(r.left, r.top + 42.0, r.right - r.left, 18.0),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        WHITE,
                    );
                } else {
                    let mid = (r.top + r.bottom) / 2.0;
                    self.text(
                        ctx,
                        brush,
                        &text,
                        &self.fonts.big,
                        rect(r.left + 42.0, mid - 15.0, r.right - r.left - 44.0, 20.0),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        WHITE,
                    );
                    self.text(
                        ctx,
                        brush,
                        p.phase.label(),
                        &self.fonts.tiny,
                        rect(r.left + 42.0, mid + 4.0, r.right - r.left - 44.0, 12.0),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        with_alpha(color, 1.0),
                    );
                }
            }
        }
    }

    pub(in crate::bar) fn buddy(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, c: Vector2, m: &Model) {
        use std::f32::consts::TAU;
        let p = m.live.pomodoro;
        let t = m.live.anim;
        let party = m.live.party;
        let napping = p.running && p.phase == Phase::Long;
        let breath = if p.running { (t * TAU / 3.2).sin() } else { 0.0 };
        let (sx, sy) = (1.0 - 0.025 * breath, 1.0 + 0.04 * breath);
        let sway = if p.running && p.phase == Phase::Short { 5.0 * (t * TAU / 5.0).sin() } else { 0.0 };
        let hop = if party < 0.9 { -6.0 * (party / 0.45 * std::f32::consts::PI).sin().abs() } else { 0.0 };
        let feet = Vector2::new(c.x, c.y + 11.0);
        let saved = self.base;
        self.base =
            Matrix3x2::scale_around(sx, sy, feet) * Matrix3x2::rotation_around(sway, feet) * Matrix3x2::translation(0.0, hop) * self.base;
        unsafe { ctx.SetTransform(&self.base) };
        let ellipse = |x: f32, y: f32, rx: f32, ry: f32, color: D2D1_COLOR_F| unsafe {
            brush.SetColor(&color);
            ctx.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(x, y), radiusX: rx, radiusY: ry }, brush);
        };
        ellipse(c.x, c.y + 1.0, 12.5, 11.0, rgba(1.0, 0.384, 0.302, 1.0));
        ellipse(c.x + 1.5, c.y + 5.0, 9.5, 5.5, rgba(0.85, 0.22, 0.20, 0.35));
        ellipse(c.x - 5.5, c.y - 4.0, 3.2, 2.0, rgba(1.0, 1.0, 1.0, 0.35));
        let leaf = rgba(0.36, 0.78, 0.40, 1.0);
        for a in [-55.0f32, 0.0, 55.0] {
            let tip = Vector2::new(c.x, c.y - 9.5);
            let saved = self.base;
            unsafe { ctx.SetTransform(&(Matrix3x2::rotation_around(a, tip) * saved)) };
            ellipse(tip.x, tip.y - 2.0, 1.8, 3.6, leaf);
            unsafe { ctx.SetTransform(&saved) };
        }
        fill(ctx, brush, rect(c.x - 0.8, c.y - 15.0, 1.6, 4.0), 0.8, rgba(0.30, 0.62, 0.32, 1.0));
        let ink = rgba(0.24, 0.07, 0.07, 1.0);
        let blink = p.running && ((t % 4.7) < 0.14 || ((t + 1.9) % 11.3) < 0.12);
        for dx in [-4.2f32, 4.2] {
            if napping || blink {
                fill(ctx, brush, rect(c.x + dx - 1.8, c.y - 0.5, 3.6, 1.2), 0.6, ink);
            } else {
                ellipse(c.x + dx, c.y - 0.5, 1.5, 1.9, ink);
                ellipse(c.x + dx + 0.5, c.y - 1.2, 0.5, 0.5, WHITE);
            }
            ellipse(c.x + dx * 1.6, c.y + 3.5, 2.0, 1.2, rgba(1.0, 0.62, 0.62, 0.55));
        }
        if party < 1.4 {
            ellipse(c.x, c.y + 4.2, 2.2, 1.8, ink);
        } else {
            fill(ctx, brush, rect(c.x - 1.6, c.y + 3.6, 3.2, 1.1), 0.55, ink);
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        if napping {
            let k = (t * 0.6) % 1.0;
            let z = rect(c.x + 9.0 + 3.0 * k, c.y - 14.0 - 6.0 * k, 10.0, 10.0);
            self.text(ctx, brush, "z", &self.fonts.tiny, z, DWRITE_TEXT_ALIGNMENT_CENTER, with_alpha(WHITE, 0.9 * (1.0 - k)));
        }
        if party < 1.4 {
            let a = 1.0 - party / 1.4;
            for (i, (dx, dy)) in [(-15.0f32, -9.0f32), (14.0, -11.0), (-12.0, 8.0), (16.0, 6.0)].into_iter().enumerate() {
                let grow = 0.6 + 0.6 * ((party * 6.0 + i as f32).sin().abs());
                let at = Vector2::new(c.x + dx * (0.8 + 0.3 * party), c.y + dy * (0.8 + 0.3 * party));
                self.glyph(ctx, brush, SPARKLE, at, 7.0 * grow, Ink::Fill, with_alpha(rgba(1.0, 0.86, 0.4, 1.0), a));
            }
        }
    }

    pub(in crate::bar) fn pomodoro_ring(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        r: D2D_RECT_F,
        v: bool,
        m: &Model,
    ) {
        let p = m.live.pomodoro;
        let c =
            if v { Vector2::new((r.left + r.right) / 2.0, r.top + 19.0) } else { Vector2::new(r.left + 21.0, (r.top + r.bottom) / 2.0) };
        let k = 1.0 + 0.12 * m.pulse;
        let saved = self.base;
        self.base = Matrix3x2::scale_around(k, k, c) * self.base;
        unsafe { ctx.SetTransform(&self.base) };
        let color = match (p.phase, p.running) {
            (Phase::Work, true) => self.accent,
            (_, true) => GREEN,
            (Phase::Work, false) => with_alpha(self.accent, 0.7),
            (_, false) => with_alpha(GREEN, 0.7),
        };
        self.ring(ctx, brush, c, 14.0, Some(p.left / p.total.max(1.0)), color, 2.6);
        let (play, pause) = (1.0 - m.timer_run, m.timer_run);
        for (d, a) in [(PLAY, play), (PAUSE, pause)] {
            if a > 0.002 {
                let t = Matrix3x2::scale_around(0.7 + 0.3 * a, 0.7 + 0.3 * a, c) * self.base;
                self.path_in(ctx, brush, t, d, 24.0, c.x - 6.0, c.y - 6.0, 12.0, Ink::Fill, with_alpha(WHITE, a));
            }
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        let text = countdown(p.left);
        let n = p.rounds.min(8);
        let dots = |x0: f32, y: f32| {
            for i in 0..n {
                let a = if i < p.done {
                    0.9
                } else if i == p.done && p.phase == Phase::Work && p.running {
                    0.55
                } else {
                    0.22
                };
                fill(ctx, brush, rect(x0 + i as f32 * 7.0, y - 2.0, 4.0, 4.0), 2.0, with_alpha(WHITE, a));
            }
        };
        if v {
            self.text(
                ctx,
                brush,
                &text,
                &self.fonts.value,
                rect(r.left, r.top + 36.0, r.right - r.left, 18.0),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                WHITE,
            );
            dots(c.x - (n as f32 * 7.0 - 3.0) / 2.0, r.top + 62.0);
        } else {
            let mid = (r.top + r.bottom) / 2.0;
            self.text(
                ctx,
                brush,
                &text,
                &self.fonts.big,
                rect(r.left + 40.0, mid - 15.0, r.right - r.left - 42.0, 20.0),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                WHITE,
            );
            dots(r.left + 41.0, mid + 11.0);
        }
    }
}
