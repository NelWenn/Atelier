//! Pinned folders, the add tile and the Recycle Bin.

use super::*;

pub(in crate::bar) const FOLDER_BACK: &str = "M3.5 9.5A2.5 2.5 0 0 1 6 7h6.2l2.6 3H26a2.5 2.5 0 0 1 2.5 2.5V14h-25z";

pub(in crate::bar) const PLUS: &str = "M12 5v14M5 12h14";

pub(in crate::bar) const CHEVRON_DOWN: &str = "M7 9.5l5 5 5-5";

pub(in crate::bar) const CHEVRON_RIGHT: &str = "M9.5 7l5 5-5 5";

pub(in crate::bar) const CHEVRON_LEFT: &str = "M14.5 7l-5 5 5 5";

pub(in crate::bar) const TRASH_PAPER: &str = "M9.5 9.2c.4-2.4 2.4-3.6 4.2-2.6 1.1-2 3.6-1.9 4.7-.1 1.7-.9 3.6.3 3.9 2.7z";

pub(in crate::bar) const TRASH_CREASES: &str = "M12.2 6.9l1.6 2.1M17.6 6.3l-.6 2.6";

pub(in crate::bar) const TRASH_BODY: &str = "M7 9h18l-1.7 16.4a2.2 2.2 0 0 1-2.2 2H10.9a2.2 2.2 0 0 1-2.2-2z";

pub(in crate::bar) const TRASH_RIBS: &str = "M12.2 12.5l.6 11.5M16 12.5v11.5M19.8 12.5l-.6 11.5";

impl Painter {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) unsafe fn folder(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        s: &Spot,
        e: &Elem,
        lnk: &str,
        m: &Model,
    ) {
        let pushed = self.push(ctx, e.show.get());
        let r = rect(s.x, INNER_Y, BTN, BTN);
        let key = Hover::Elem(e.key.clone());
        self.highlight(
            ctx,
            brush,
            m,
            &key,
            D2D_RECT_F { left: r.left + 2.0, top: r.top + 2.0, right: r.right - 2.0, bottom: r.bottom - 2.0 },
            10.0,
        );
        let saved = self.base;
        self.base = self.lift(m, &key, center(&r), e.show.get(), 1.0, 0.0);
        unsafe { ctx.SetTransform(&self.base) };
        let k = m.open_folder.filter(|(l, _)| *l == lnk).map_or(0.0, |(_, k)| k.clamp(0.0, 1.0));
        let c = center(&r);
        if k < 0.999 {
            let size = folder_size(m) * (1.0 - 0.25 * k);
            let at = rect(c.x - size / 2.0, c.y - size / 2.0, size, size);
            match m.folder_icons.get(lnk).and_then(|icon| self.app_bitmap(ctx, lnk, icon)) {
                Some(b) => unsafe { ctx.DrawBitmap(&b, Some(&at), 1.0 - k, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) },
                None => {
                    let faded = self.push(ctx, 1.0 - k);
                    let back = rgba(0.243, 0.545, 0.918, 1.0);
                    self.path(ctx, brush, FOLDER_BACK, 32.0, at.left, at.top, size, Ink::Fill, back);
                    let q = size / 32.0;
                    fill(ctx, brush, rect(at.left + 3.5 * q, at.top + 11.5 * q, 25.0 * q, 15.5 * q), 3.0, rgba(0.384, 0.682, 1.0, 1.0));
                    self.pop(ctx, faded);
                }
            }
        }
        if k > 0.001 {
            let d = 30.0 * (0.8 + 0.2 * k);
            let disc = rect(c.x - d / 2.0, c.y - d / 2.0, d, d);
            fill(ctx, brush, disc, d / 2.0, rgba(0.10, 0.09, 0.12, 0.88 * k));
            unsafe {
                brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.16 * k));
                ctx.DrawEllipse(
                    &D2D1_ELLIPSE { point: c, radiusX: d / 2.0 - 0.5, radiusY: d / 2.0 - 0.5 },
                    brush,
                    1.0,
                    None::<&ID2D1StrokeStyle>,
                );
            }
            let chevron = match m.edge {
                Edge::Bottom => CHEVRON_DOWN,
                Edge::Top => CHEVRON_UP,
                Edge::Left => CHEVRON_LEFT,
                Edge::Right => CHEVRON_RIGHT,
            };
            let g = 15.0 * (0.8 + 0.2 * k);
            self.path(ctx, brush, chevron, 24.0, c.x - g / 2.0, c.y - g / 2.0, g, Ink::Stroke(2.4), rgba(1.0, 1.0, 1.0, k));
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        self.pop(ctx, pushed);
    }

    pub(in crate::bar) unsafe fn add_tile(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        s: &Spot,
        e: &Elem,
        m: &Model,
    ) {
        let pushed = self.push(ctx, e.show.get());
        let r = rect(s.x, INNER_Y, s.w, BTN);
        let key = Hover::Elem(Key::AddFolder);
        let half = (folder_size(m) / 2.0 - 2.0).min(14.0);
        let tile = D2D_RECT_F { left: r.left + 3.0, top: MID - half, right: r.right - 3.0, bottom: MID + half };
        self.highlight(ctx, brush, m, &key, tile, 8.0);
        let saved = self.base;
        self.base = self.lift(m, &key, center(&r), e.show.get(), 1.0, 0.0);
        unsafe {
            ctx.SetTransform(&self.base);
            brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.22));
            let edge = D2D_RECT_F { left: tile.left + 0.5, top: tile.top + 0.5, right: tile.right - 0.5, bottom: tile.bottom - 0.5 };
            ctx.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: edge, radiusX: 8.5, radiusY: 8.5 }, brush, 1.0, None::<&ID2D1StrokeStyle>);
        }
        let c = center(&tile);
        self.path(ctx, brush, PLUS, 24.0, c.x - 7.0, c.y - 7.0, 14.0, Ink::Stroke(2.0), MUTED);
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        self.pop(ctx, pushed);
    }

    pub(in crate::bar) unsafe fn trash(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let pushed = self.push(ctx, e.show.get());
        let r = rect(s.x, INNER_Y, BTN, BTN);
        let key = Hover::Elem(Key::Trash);
        self.highlight(
            ctx,
            brush,
            m,
            &key,
            D2D_RECT_F { left: r.left + 2.0, top: r.top + 2.0, right: r.right - 2.0, bottom: r.bottom - 2.0 },
            10.0,
        );
        let saved = self.base;
        self.base = self.lift(m, &key, center(&r), e.show.get(), 1.0, 0.0);
        unsafe { ctx.SetTransform(&self.base) };
        let full = m.trash_full || m.trash_drop;
        let icon = m.trash_icons.map(|(empty, filled)| if full { ("\u{1}trash-full", filled) } else { ("\u{1}trash", empty) });
        let c = center(&r);
        let size = folder_size(m);
        match icon.and_then(|(k, i)| self.app_bitmap(ctx, k, i)) {
            Some(b) => unsafe {
                ctx.DrawBitmap(
                    &b,
                    Some(&rect(c.x - size / 2.0, c.y - size / 2.0, size, size)),
                    1.0,
                    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                )
            },
            None => {
                let (tx, ty) = (r.left + 6.0, r.top + 6.0);
                if full {
                    self.path(ctx, brush, TRASH_PAPER, 32.0, tx, ty, 32.0, Ink::Fill, rgba(0.953, 0.937, 0.906, 1.0));
                    self.path(ctx, brush, TRASH_CREASES, 32.0, tx, ty, 32.0, Ink::Stroke(1.0), rgba(0.788, 0.761, 0.706, 1.0));
                }
                self.path(ctx, brush, TRASH_BODY, 32.0, tx, ty, 32.0, Ink::Fill, rgba(1.0, 1.0, 1.0, 0.2));
                self.path(ctx, brush, TRASH_BODY, 32.0, tx, ty, 32.0, Ink::Stroke(1.4), rgba(1.0, 1.0, 1.0, 0.9));
                self.path(ctx, brush, TRASH_RIBS, 32.0, tx, ty, 32.0, Ink::Stroke(1.2), rgba(1.0, 1.0, 1.0, 0.55));
                fill(ctx, brush, rect(tx + 6.0, ty + 7.8, 20.0, 2.6), 1.3, rgba(1.0, 1.0, 1.0, 0.92));
            }
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        self.pop(ctx, pushed);
    }
}

pub fn folder_size(m: &Model) -> f32 {
    let band = if m.edge.vertical() { ISLAND_H } else { m.styles.look.band().1 };
    (m.styles.look.icon * 1.3).min(BTN - 2.0).min(band - 4.0)
}
