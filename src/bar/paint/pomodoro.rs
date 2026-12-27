//! The pomodoro: a ring, the companion, or just the time; all with the same session track.

use super::*;
use crate::bar::companion::{BOX, Pose};

const TRACK_H: f32 = 3.0;

fn companion_box(r: D2D_RECT_F, v: bool) -> D2D_RECT_F {
    if v {
        rect((r.left + r.right) / 2.0 - 24.5, r.top + 3.0, 44.0, 44.0)
    } else {
        rect(r.left, (r.top + r.bottom) / 2.0 - 23.0, 46.0, 46.0)
    }
}

impl Painter {
    pub(in crate::bar) fn pomodoro(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let p = m.live.pomodoro;
        let base = if p.phase == Phase::Work { self.accent } else { GREEN };
        let color = if p.running { base } else { with_alpha(base, 0.7) };
        let ink = if p.running { WHITE } else { MUTED };
        let mid = (r.top + r.bottom) / 2.0;
        let time = countdown(p.left);
        // Where the time starts beside the picture, or its top under it.
        let after = match m.styles.pomodoro {
            PomodoroStyle::Minimal => {
                let font = if v { &self.fonts.value } else { &self.fonts.big };
                self.text(ctx, brush, &time, font, rect(r.left, mid - 16.0, r.right - r.left, 20.0), DWRITE_TEXT_ALIGNMENT_CENTER, ink);
                return self.sessions(ctx, brush, rect(r.left + 9.0, mid + 8.0, r.right - r.left - 18.0, TRACK_H), &p, color);
            }
            PomodoroStyle::Ring => {
                self.pomodoro_ring(ctx, brush, r, v, m, color);
                if v { 37.0 } else { 42.0 }
            }
            PomodoroStyle::Buddy => {
                let at = companion_box(r, v);
                if m.live.still {
                    self.companion_still(ctx, at);
                } else {
                    let (b, w) = (self.base, self.window);
                    self.companion =
                        Some((at.left * b.m11 + b.m31 - w.m31, at.top * b.m22 + b.m32 - w.m32, (at.right - at.left) * b.m11, 1.0));
                }
                if v { 47.0 } else { 52.0 }
            }
        };
        if v {
            let line = rect(r.left, r.top + after, r.right - r.left, 18.0);
            self.text(ctx, brush, &time, &self.fonts.value, line, DWRITE_TEXT_ALIGNMENT_CENTER, ink);
            let track = rect(r.left + 9.0, line.bottom + 2.0, r.right - r.left - 18.0, TRACK_H);
            self.sessions(ctx, brush, track, &p, color);
        } else {
            let x = r.left + after;
            self.text(ctx, brush, &time, &self.fonts.big, rect(x, mid - 16.0, r.right - x, 20.0), DWRITE_TEXT_ALIGNMENT_LEADING, ink);
            self.sessions(ctx, brush, rect(x + 1.0, mid + 8.0, r.right - x - 8.0, TRACK_H), &p, color);
        }
    }

    /// One segment per session, the current one filling up; a break is a single bar running down.
    fn sessions(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, p: &Pomo, color: D2D1_COLOR_F) {
        let left = (p.left / p.total.max(1.0)).clamp(0.0, 1.0);
        let work = p.phase == Phase::Work;
        let (n, gap) = (if work { p.rounds.clamp(1, 8) } else { 1 }, 3.0);
        let w = (r.right - r.left - gap * (n - 1) as f32) / n as f32;
        for i in 0..n {
            let share = match (work, i.cmp(&p.done)) {
                (false, _) => left,
                (_, std::cmp::Ordering::Less) => 1.0,
                (_, std::cmp::Ordering::Equal) => 1.0 - left,
                _ => 0.0,
            };
            let x = r.left + i as f32 * (w + gap);
            fill(ctx, brush, rect(x, r.top, w, TRACK_H), TRACK_H / 2.0, TRACK);
            if share > 0.0 {
                self.fill_of(ctx, brush, rect(x, r.top, (w * share).max(TRACK_H.min(w)), TRACK_H), TRACK_H / 2.0, color);
            }
        }
    }

    /// At work, unmoving: for the settings and where the compositor cannot run it.
    fn companion_still(&mut self, ctx: &ID2D1DeviceContext, r: D2D_RECT_F) {
        let k = (r.right - r.left) / BOX;
        let place = Matrix3x2::scale(k, k) * Matrix3x2::translation(r.left, r.top) * self.base;
        for (part, at) in Pose::Work.clip().still() {
            unsafe { ctx.SetTransform(&(at * place)) };
            for shape in part.shapes {
                if let Some(geo) = self.geo(shape.d) {
                    _ = shape.draw(ctx, &self.factory, &geo);
                }
            }
        }
        unsafe { ctx.SetTransform(&self.base) };
    }

    fn pomodoro_ring(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        r: D2D_RECT_F,
        v: bool,
        m: &Model,
        color: D2D1_COLOR_F,
    ) {
        let p = m.live.pomodoro;
        let c =
            if v { Vector2::new((r.left + r.right) / 2.0, r.top + 19.0) } else { Vector2::new(r.left + 21.0, (r.top + r.bottom) / 2.0) };
        let k = 1.0 + 0.12 * m.pulse;
        let saved = self.base;
        self.base = Matrix3x2::scale_around(k, k, c) * self.base;
        unsafe { ctx.SetTransform(&self.base) };
        self.ring(ctx, brush, c, 14.0, Some(p.left / p.total.max(1.0)), color, 2.6);
        for (d, a) in [(PLAY, 1.0 - m.timer_run), (PAUSE, m.timer_run)] {
            if a > 0.002 {
                let t = Matrix3x2::scale_around(0.7 + 0.3 * a, 0.7 + 0.3 * a, c) * self.base;
                self.path_in(ctx, brush, t, d, 24.0, c.x - 6.0, c.y - 6.0, 12.0, Ink::Fill, with_alpha(WHITE, a));
            }
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
    }
}
