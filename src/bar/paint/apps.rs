//! App tiles: icon, running indicator, hover and active states.

use super::*;

impl Painter {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) unsafe fn app(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        x: f32,
        e: &Elem,
        key: &str,
        m: &Model,
        lifted: Option<f32>,
    ) {
        let Some(look) = m.looks.get(key) else { return };
        let show = e.show.get();
        let pushed = self.push(ctx, show);
        let r = rect(x, INNER_Y, BTN, BTN);
        let inset = D2D_RECT_F { left: r.left + 2.0, top: r.top + 2.0, right: r.right - 2.0, bottom: r.bottom - 2.0 };
        let hk = Hover::Elem(e.key.clone());
        let active = look.active.get();
        if lifted.is_none() {
            if active > 0.002 {
                self.select(ctx, brush, m, inset, 10.0, ACTIVE, active);
            }
            self.highlight(ctx, brush, m, &hk, inset, 10.0);
        }
        let icon = m.styles.look.icon;
        let tile = rect(r.left + (BTN - icon) / 2.0, r.top + (BTN - icon) / 2.0, icon, icon);
        let t = match lifted {
            Some(_) => self.base,
            None => self.lift(m, &hk, center(&r), show, 1.0, look.hop.get()),
        };
        unsafe { ctx.SetTransform(&t) };
        if let Some(l) = lifted {
            fill(ctx, brush, D2D_RECT_F { top: tile.top + 3.0, bottom: tile.bottom + 3.0, ..tile }, 8.0, rgba(0.0, 0.0, 0.0, 0.28 * l));
        }
        match look.icon.as_ref().and_then(|i| self.app_bitmap(ctx, key, i)) {
            Some(bmp) => unsafe {
                ctx.DrawBitmap(&bmp, Some(&tile), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
            },
            None => {
                fill(ctx, brush, tile, 8.0, rgba(1.0, 1.0, 1.0, 0.16));
                self.text(ctx, brush, &look.letter, &self.fonts.letter, tile, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
            }
        }
        unsafe { ctx.SetTransform(&self.base) };
        let dot = look.dot.get();
        if dot > 0.3 && lifted.is_none() {
            let a = (dot / 6.0).min(1.0);
            let t = ((dot - 6.0) / 12.0).clamp(0.0, 1.0);
            let acc = self.accent;
            let mid = center(&r);
            let pill = if m.styles.look.selection == Selection::Dot {
                let d = 4.0 + 1.2 * t;
                let at = match m.edge {
                    Edge::Bottom => Vector2::new(mid.x, r.bottom - 3.5),
                    Edge::Top => Vector2::new(mid.x, r.top + 3.5),
                    Edge::Left => Vector2::new(r.left + 3.5, mid.y),
                    Edge::Right => Vector2::new(r.right - 3.5, mid.y),
                };
                rect(at.x - d / 2.0, at.y - d / 2.0, d, d)
            } else {
                match m.edge {
                    Edge::Bottom => rect(mid.x - dot / 2.0, r.bottom - 5.0, dot, 3.0),
                    Edge::Top => rect(mid.x - dot / 2.0, r.top + 2.0, dot, 3.0),
                    Edge::Left => rect(r.left + 2.0, mid.y - dot / 2.0, 3.0, dot),
                    Edge::Right => rect(r.right - 5.0, mid.y - dot / 2.0, 3.0, dot),
                }
            };
            let round = (pill.right - pill.left).min(pill.bottom - pill.top) / 2.0;
            if self.accent2.is_some() && t > 0.0 {
                fill(ctx, brush, pill, round, with_alpha(DOT, a * (1.0 - t)));
                self.fill_of(ctx, brush, pill, round, with_alpha(acc, a * t));
            } else {
                let c = D2D1_COLOR_F {
                    r: DOT.r + (acc.r - DOT.r) * t,
                    g: DOT.g + (acc.g - DOT.g) * t,
                    b: DOT.b + (acc.b - DOT.b) * t,
                    a: (DOT.a + (acc.a - DOT.a) * t) * a,
                };
                fill(ctx, brush, pill, round, c);
            }
        }
        self.pop(ctx, pushed);
    }
}
