//! The sound widget: level ring, output device and volume slider.

use super::*;

impl Painter {
    pub(in crate::bar) unsafe fn sound(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let show = e.show.get();
        let v = m.edge.vertical();
        let open = sound_open(s.w, m.styles, v);
        let pushed = self.push(ctx, show);
        let island = isle(m, s.x, s.w);
        unsafe { self.island(ctx, brush, island, (open * 2.5).min(1.0)) };
        let head = rect(block(s, 0.0, BTN), INNER_Y, BTN, BTN);
        let c = center(&head);
        let key = Hover::Elem(Key::Sound);
        unsafe { ctx.SetTransform(&self.lift(m, &key, c, show, 1.0 - open, 0.0)) };
        let level = if m.muted { 0.0 } else { m.volume.clamp(0.0, 1.0) };
        unsafe {
            brush.SetColor(&TRACK);
            ctx.DrawEllipse(&D2D1_ELLIPSE { point: c, radiusX: 15.0, radiusY: 15.0 }, brush, 2.6, None::<&ID2D1StrokeStyle>);
            if let Some(arc) = ring_arc(&self.factory, c, 15.0, level) {
                let b = self.paint_of(ctx, brush, rect(c.x - 15.0, c.y - 15.0, 30.0, 30.0), self.accent);
                ctx.DrawGeometry(&arc, &b, 2.6, &self.stroke);
            }
        }
        let saved = self.base;
        unsafe { ctx.GetTransform(&mut self.base) };
        let icon = if m.muted || m.volume <= 0.0 { SPEAKER_MUTED } else { SPEAKER };
        self.path(ctx, brush, icon, 24.0, c.x - 8.0, c.y - 8.0, 16.0, Ink::Stroke(2.0), WHITE);
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        let pa = 1.0 - (open * 3.0).min(1.0);
        if m.styles.sound_percent && pa > 0.002 {
            let pct = if m.muted { "--".to_owned() } else { percent(m.volume * 100.0) };
            let r = match (v, s.row) {
                (true, 0) => rect(c.x - 25.0, head.top - 16.0, 50.0, 16.0),
                (true, _) => rect(c.x - 25.0, head.bottom, 50.0, 16.0),
                (false, _) => rect(block(s, BTN, 32.0), INNER_Y, 32.0, BTN),
            };
            self.text(ctx, brush, &pct, &self.fonts.value, r, DWRITE_TEXT_ALIGNMENT_CENTER, with_alpha(LABEL, pa));
        }
        let a = reveal(open);
        if a > 0.002 {
            self.clip(ctx, island);
            let d = block(s, 50.0, 150.0);
            self.highlight(ctx, brush, m, &Hover::Part(Hit::SoundMenu), rect(d, PAD + 4.0, 108.0, 22.0), 7.0);
            let name = if m.device.is_empty() { crate::sys::i18n::t("Son") } else { m.device };
            self.text(
                ctx,
                brush,
                name,
                &self.fonts.device,
                rect(d + 6.0, PAD + 6.5, 84.0, 16.0),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                with_alpha(WHITE, a),
            );
            self.path(ctx, brush, CHEVRON_UP, 24.0, d + 92.0, PAD + 9.5, 10.0, Ink::Stroke(2.6), with_alpha(MUTED, a));
            let pct = percent(m.volume * 100.0);
            self.text(
                ctx,
                brush,
                &pct,
                &self.fonts.value,
                rect(d + 108.0, PAD + 7.5, 38.0, 14.0),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                with_alpha(LABEL, a),
            );
            let (x0, tw, cy) = (d + 4.0, 142.0, PAD + 37.0);
            let thumb = x0 + THUMB / 2.0 + m.volume.clamp(0.0, 1.0) * (tw - THUMB);
            fill(ctx, brush, rect(x0, cy - 2.0, tw, 4.0), 2.0, with_alpha(TRACK, a));
            self.fill_of(ctx, brush, rect(x0, cy - 2.0, thumb - x0, 4.0), 2.0, with_alpha(self.accent, a));
            let grow = 1.0 + 0.18 * m.hover(&Hover::Part(Hit::Volume));
            unsafe {
                brush.SetColor(&rgba(0.0, 0.0, 0.0, 0.25 * a));
                ctx.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(thumb, cy + 1.0), radiusX: 7.0 * grow, radiusY: 7.0 * grow }, brush);
                brush.SetColor(&with_alpha(WHITE, a));
                ctx.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(thumb, cy), radiusX: 6.5 * grow, radiusY: 6.5 * grow }, brush);
            }
            self.unclip(ctx);
        }
        self.pop(ctx, pushed);
    }
}
