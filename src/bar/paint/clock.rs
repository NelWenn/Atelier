//! The clock, in a row or stacked on a vertical bar.

use super::*;

impl Painter {
    pub(in crate::bar) unsafe fn clock(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, half: f32, m: &Model) {
        if m.edge.vertical() {
            return unsafe { self.clock_stacked(ctx, brush, half, m) };
        }
        let island = isle(m, -half, 2.0 * half);
        unsafe { self.island(ctx, brush, island, 1.0) };
        self.highlight(ctx, brush, m, &Hover::Part(Hit::Clock), rect(-half + 3.0, INNER_Y, 2.0 * half - 6.0, BTN), 10.0);
        self.clip(ctx, island);
        let y = if m.date.is_empty() { INNER_Y + 11.5 } else { INNER_Y + 4.0 };
        let r = rect(-half + 3.0, y, 2.0 * half - 6.0, 21.0);
        let full = format!("{}{}", m.time, m.seconds);
        let s: Vec<u16> = full.encode_utf16().collect();
        let tail =
            DWRITE_TEXT_RANGE { startPosition: m.time.encode_utf16().count() as u32, length: m.seconds.encode_utf16().count() as u32 };
        unsafe {
            if let Ok(layout) = self.dw.CreateTextLayout(&s, &self.fonts.clock, r.right - r.left, r.bottom - r.top) {
                let _ = layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                if tail.length > 0 {
                    let _ = layout.SetFontSize(12.0, tail);
                    let _ = layout.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, tail);
                    if let Ok(muted) = ctx.CreateSolidColorBrush(&MUTED, None) {
                        let _ = layout.SetDrawingEffect(&muted, tail);
                    }
                }
                brush.SetColor(&WHITE);
                ctx.DrawTextLayout(Vector2::new(r.left, r.top), &layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
        self.text(
            ctx,
            brush,
            m.date,
            &self.fonts.body,
            rect(-half + 3.0, INNER_Y + 26.0, 2.0 * half - 6.0, 15.0),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            MUTED,
        );
        self.unclip(ctx);
    }

    pub(in crate::bar) unsafe fn clock_stacked(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, half: f32, m: &Model) {
        let island = rect(PAD, -half, ISLAND_H, 2.0 * half);
        unsafe { self.island(ctx, brush, island, 1.0) };
        self.highlight(ctx, brush, m, &Hover::Part(Hit::Clock), rect(INNER_Y, -half + 3.0, BTN, 2.0 * half - 6.0), 10.0);
        self.clip(ctx, island);
        let (hours, minutes) = m.time.split_once(':').unwrap_or((m.time, ""));
        let seconds = m.seconds.trim_start_matches(':').trim();
        let y = if seconds.is_empty() { -22.0 } else { -29.5 };
        self.text(ctx, brush, hours, &self.fonts.clock, rect(PAD, y, ISLAND_H, 22.0), DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
        self.text(ctx, brush, minutes, &self.fonts.clock, rect(PAD, y + 22.0, ISLAND_H, 22.0), DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
        self.text(ctx, brush, seconds, &self.fonts.device, rect(PAD, y + 44.0, ISLAND_H, 15.0), DWRITE_TEXT_ALIGNMENT_CENTER, MUTED);
        self.unclip(ctx);
    }
}
