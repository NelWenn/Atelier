//! The control buttons: quick settings, desktop, background tasks.

use super::*;

impl Painter {
    pub(in crate::bar) unsafe fn controls(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        s: &Spot,
        e: &Elem,
        m: &Model,
    ) {
        let pushed = self.push(ctx, e.show.get());
        unsafe { self.island(ctx, brush, swapped(m, isle(m, s.x, s.w)), 1.0) };
        for (hit, bx, bw) in m.styles.controls() {
            let (d, size, width) = match hit {
                Hit::ControlCenter => (SLIDERS, 18.0, 1.9),
                Hit::Desktop => (DESKTOP, 17.0, 1.8),
                _ => (CHEVRON_UP, 16.0, 2.0),
            };
            let key = Hover::Part(hit);
            let r = swapped(m, rect(s.x + bx, INNER_Y, bw, BTN));
            // Lit in the accent while the control centre is open.
            let on = if hit == Hit::ControlCenter { m.controls_on } else { 0.0 };
            if on > 0.002 {
                self.fill_of(ctx, brush, r, 10.0, with_alpha(self.accent, 0.3 * on));
                unsafe {
                    brush.SetColor(&with_alpha(self.accent, 0.7 * on));
                    let inner = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
                    ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: inner, radiusX: 9.5, radiusY: 9.5 },
                        brush,
                        1.0,
                        None::<&ID2D1StrokeStyle>,
                    );
                }
            }
            self.highlight(ctx, brush, m, &key, r, 10.0);
            let c = center(&r);
            let t = self.lift(m, &key, c, 1.0, 1.0, 0.0);
            self.path_in(ctx, brush, t, d, 24.0, c.x - size / 2.0, c.y - size / 2.0, size, Ink::Stroke(width), WHITE);
        }
        self.pop(ctx, pushed);
    }
}
