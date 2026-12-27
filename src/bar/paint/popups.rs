//! Drawing the popups: tooltip, menu, folder popups, window previews.

use super::*;

pub(in crate::bar) const POPUP_STROKE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.12);

pub(in crate::bar) const ROW_HOVER: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.09);

pub(in crate::bar) const CLOSE_RED: D2D1_COLOR_F = rgba(0.769, 0.169, 0.110, 1.0);

pub const TIP_H: f32 = 30.0;

impl Painter {
    pub fn measure(&self, s: &str, menu: bool) -> f32 {
        self.measure_with(if menu { &self.fonts.menu } else { &self.fonts.body }, s)
    }

    pub fn title_width(&self, s: &str) -> f32 {
        self.measure_with(&self.fonts.title, s)
    }

    pub(in crate::bar) fn measure_with(&self, f: &IDWriteTextFormat, s: &str) -> f32 {
        let s: Vec<u16> = s.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            match self.dw.CreateTextLayout(&s, f, 4096.0, 64.0) {
                Ok(l) if l.GetMetrics(&mut m).is_ok() => m.widthIncludingTrailingWhitespace.ceil(),
                _ => 8.0 * s.len() as f32,
            }
        }
    }

    pub fn menu_width(&self, m: &Menu) -> f32 {
        let widest = m
            .items
            .iter()
            .map(|it| match it {
                Item::Action { label, .. } => self.measure(label, true),
                Item::Header(h) => self.measure(h, false),
                Item::Separator => 0.0,
            })
            .fold(0.0, f32::max);
        (widest + 40.0 + 24.0 + 2.0 * menu::PAD).clamp(200.0, 380.0)
    }

    pub(in crate::bar) fn frame(&self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, w: f32, h: f32, radius: f32) {
        unsafe {
            brush.SetColor(&POPUP_STROKE);
            let r = D2D_RECT_F { left: 0.5, top: 0.5, right: w - 0.5, bottom: h - 0.5 };
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: r, radiusX: radius - 0.5, radiusY: radius - 0.5 },
                brush,
                1.0,
                None::<&ID2D1StrokeStyle>,
            );
        }
        fill(ctx, brush, D2D_RECT_F { left: radius, top: 1.0, right: w - radius, bottom: 2.0 }, 0.0, ISLAND_SHINE);
    }

    pub(in crate::bar) fn begin(&mut self, ctx: &ID2D1DeviceContext) -> Option<ID2D1SolidColorBrush> {
        unsafe {
            ctx.GetTransform(&mut self.base);
            // ClearType needs an opaque target.
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            ctx.CreateSolidColorBrush(&WHITE, None).ok()
        }
    }

    pub fn paint_tooltip(&mut self, ctx: &ID2D1DeviceContext, text: &str, w: f32) {
        let Some(brush) = self.begin(ctx) else { return };
        self.frame(ctx, &brush, w, TIP_H, 8.0);
        self.text(ctx, &brush, text, &self.fonts.body, rect(0.0, 0.0, w, TIP_H), DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
    }

    pub fn paint_menu(&mut self, ctx: &ID2D1DeviceContext, m: &Menu) {
        let Some(brush) = self.begin(ctx) else { return };
        self.frame(ctx, &brush, m.width, m.height(), 12.0);
        for (i, (item, r)) in m.items.iter().zip(m.rows()).enumerate() {
            match item {
                Item::Separator => fill(ctx, &brush, rect(r.left + 8.0, r.top + 4.0, r.right - r.left - 16.0, 1.0), 0.0, POPUP_STROKE),
                Item::Header(h) => {
                    let label = h.to_uppercase();
                    self.text(
                        ctx,
                        &brush,
                        &label,
                        &self.fonts.header,
                        rect(r.left + 12.0, r.top + 6.0, r.right - r.left - 24.0, r.bottom - r.top - 6.0),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        LABEL,
                    );
                }
                Item::Action { label, glyph, enabled, .. } => {
                    if m.hover == Some(i) {
                        fill(ctx, &brush, r, 8.0, ROW_HOVER);
                    }
                    let a = if *enabled { 1.0 } else { 0.4 };
                    let (ix, iy) = (r.left + 12.0, r.top + (menu::ITEM_H - 16.0) / 2.0);
                    match glyph {
                        Glyph::Path(d) => self.path(ctx, &brush, d, 24.0, ix, iy, 16.0, Ink::Stroke(1.9), with_alpha(WHITE, a)),
                        Glyph::App(key, Some(icon)) => {
                            if let Some(b) = self.app_bitmap(ctx, key, icon) {
                                unsafe {
                                    ctx.DrawBitmap(
                                        &b,
                                        Some(&rect(ix - 1.0, iy - 1.0, 18.0, 18.0)),
                                        a,
                                        D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                                        None,
                                        None,
                                    )
                                };
                            }
                        }
                        Glyph::App(_, None) => {}
                    }
                    self.text(
                        ctx,
                        &brush,
                        label,
                        &self.fonts.menu,
                        rect(r.left + 40.0, r.top, r.right - r.left - 52.0, menu::ITEM_H),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        with_alpha(WHITE, a),
                    );
                }
            }
        }
    }

    pub fn paint_tray(&mut self, ctx: &ID2D1DeviceContext, icons: &[crate::sys::tray::TrayIcon], hover: Option<usize>) {
        let Some(brush) = self.begin(ctx) else { return };
        let n = icons.len();
        let (w, h) = super::super::popups::tray::size(n);
        self.frame(ctx, &brush, w, h, 14.0);
        for (i, t) in icons.iter().enumerate() {
            let r = super::super::popups::tray::cell(i, n);
            let inner = D2D_RECT_F { left: r.left + 2.0, top: r.top + 2.0, right: r.right - 2.0, bottom: r.bottom - 2.0 };
            if hover == Some(i) {
                fill(ctx, &brush, inner, 10.0, ROW_HOVER);
            }
            if let Some(icon) = &t.icon
                && let Some(b) = self.app_bitmap(ctx, &t.key, icon)
            {
                let c = center(&r);
                unsafe {
                    ctx.DrawBitmap(
                        &b,
                        Some(&rect(c.x - 10.0, c.y - 10.0, 20.0, 20.0)),
                        1.0,
                        D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                        None,
                        None,
                    )
                };
            }
        }
    }

    pub fn paint_shelf(&mut self, ctx: &ID2D1DeviceContext, sh: &mut Shelf) {
        let Some(brush) = self.begin(ctx) else { return };
        if sh.bitmaps.len() != sh.items.len() {
            sh.bitmaps = sh.items.iter().map(|i| i.icon.as_ref().and_then(|icon| bitmap(ctx, icon))).collect();
        }
        let rects = sh.rects();
        let (w, h) = sh.size();
        let manager = t("Ouvrir dans le gestionnaire");
        let draw_icon = |i: usize, r: D2D_RECT_F, a: f32| {
            if let Some(Some(b)) = sh.bitmaps.get(i) {
                unsafe { ctx.DrawBitmap(b, Some(&r), a, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
            }
        };
        match sh.mode {
            shelf::Mode::Stack => {
                for i in 0..rects.len() {
                    let p = sh.place(i);
                    let k = p.k;
                    if k < 0.002 {
                        continue;
                    }
                    let (x, y) = (p.c.x, p.c.y);
                    unsafe {
                        let mut t = Matrix3x2::identity();
                        ctx.GetTransform(&mut t);
                        ctx.SetTransform(&(Matrix3x2::scale_around(p.scale, p.scale, p.c) * Matrix3x2::rotation_around(p.lean, p.c) * t));
                        let icon = rect(x - shelf::ICON / 2.0, y - shelf::ICON / 2.0, shelf::ICON, shelf::ICON);
                        let hovered = sh.hover == Some(i);
                        let name = sh.items.get(i).map_or(manager, |it| it.name.as_str());
                        let pw = (self.measure_with(&self.fonts.small, name) + 22.0).min(150.0);
                        let pill = if p.label_left {
                            rect(icon.left - 8.0 - pw, y - 12.0, pw, 24.0)
                        } else {
                            rect(icon.right + 8.0, y - 12.0, pw, 24.0)
                        };
                        if hovered {
                            let acc = self.accent;
                            self.fill_of(ctx, &brush, pill, 12.0, with_alpha(acc, 0.92 * k));
                        } else {
                            fill(ctx, &brush, pill, 12.0, rgba(0.08, 0.06, 0.09, 0.78 * k));
                        }
                        let align = if p.label_left { DWRITE_TEXT_ALIGNMENT_TRAILING } else { DWRITE_TEXT_ALIGNMENT_LEADING };
                        self.text(
                            ctx,
                            &brush,
                            name,
                            &self.fonts.small,
                            rect(pill.left + 10.0, pill.top, pill.right - pill.left - 20.0, 24.0),
                            align,
                            with_alpha(WHITE, k),
                        );
                        if i < sh.items.len() {
                            if hovered {
                                let acc = self.accent;
                                self.fill_of(
                                    ctx,
                                    &brush,
                                    D2D_RECT_F {
                                        left: icon.left - 4.0,
                                        top: icon.top - 4.0,
                                        right: icon.right + 4.0,
                                        bottom: icon.bottom + 4.0,
                                    },
                                    10.0,
                                    with_alpha(acc, 0.30 * k),
                                );
                            }
                            draw_icon(i, icon, k);
                        } else {
                            if hovered {
                                let acc = self.accent;
                                self.fill_of(ctx, &brush, icon, shelf::ICON / 2.0, with_alpha(acc, 0.92 * k));
                            } else {
                                fill(ctx, &brush, icon, shelf::ICON / 2.0, rgba(0.08, 0.06, 0.09, 0.78 * k));
                            }
                            self.path(
                                ctx,
                                &brush,
                                menu::FOLDER,
                                24.0,
                                icon.left + 8.0,
                                icon.top + 8.0,
                                20.0,
                                Ink::Stroke(1.8),
                                with_alpha(WHITE, k),
                            );
                        }
                        ctx.SetTransform(&t);
                    }
                }
            }
            shelf::Mode::Grid => {
                self.frame(ctx, &brush, w, h, 14.0);
                self.text(
                    ctx,
                    &brush,
                    &sh.name,
                    &self.fonts.title,
                    rect(16.0, 4.0, w - 32.0, shelf::TITLE_H - 6.0),
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    WHITE,
                );
                if sh.items.is_empty() {
                    self.text(
                        ctx,
                        &brush,
                        t("Dossier vide"),
                        &self.fonts.body,
                        rect(16.0, shelf::TITLE_H, w - 32.0, shelf::CELL),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        SECONDARY,
                    );
                }
                for (i, r) in rects.iter().enumerate() {
                    let hovered = sh.hover == Some(i);
                    match sh.items.get(i) {
                        Some(item) => {
                            if hovered {
                                let acc = self.accent;
                                self.fill_of(
                                    ctx,
                                    &brush,
                                    D2D_RECT_F { left: r.left + 3.0, top: r.top + 3.0, right: r.right - 3.0, bottom: r.bottom - 3.0 },
                                    10.0,
                                    with_alpha(acc, 0.22),
                                );
                            }
                            let c = (r.left + r.right) / 2.0;
                            draw_icon(i, rect(c - 22.0, r.top + 8.0, 44.0, 44.0), 1.0);
                            self.text(
                                ctx,
                                &brush,
                                &item.name,
                                &self.fonts.tiny,
                                rect(r.left + 6.0, r.top + 56.0, r.right - r.left - 12.0, 20.0),
                                DWRITE_TEXT_ALIGNMENT_CENTER,
                                LABEL,
                            );
                        }
                        None => {
                            fill(ctx, &brush, rect(r.left, r.top - 6.0, r.right - r.left, 1.0), 0.0, POPUP_STROKE);
                            if hovered {
                                let acc = self.accent;
                                self.fill_of(ctx, &brush, *r, 8.0, with_alpha(acc, 0.22));
                            }
                            self.path(
                                ctx,
                                &brush,
                                menu::FOLDER,
                                24.0,
                                r.left + 10.0,
                                r.top + (r.bottom - r.top - 16.0) / 2.0,
                                16.0,
                                Ink::Stroke(1.9),
                                WHITE,
                            );
                            self.text(
                                ctx,
                                &brush,
                                manager,
                                &self.fonts.menu,
                                rect(r.left + 38.0, r.top, r.right - r.left - 48.0, r.bottom - r.top),
                                DWRITE_TEXT_ALIGNMENT_LEADING,
                                WHITE,
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn paint_preview(&mut self, ctx: &ID2D1DeviceContext, p: &Peek) {
        let Some(brush) = self.begin(ctx) else { return };
        let (w, h) = p.size();
        self.frame(ctx, &brush, w, h, 14.0);
        for (i, c) in p.cards.iter().enumerate() {
            let hovered = p.hover == Some(i);
            if hovered {
                fill(ctx, &brush, c.rect, 10.0, ROW_HOVER);
            }
            let (x, y) = (c.rect.left + 10.0, c.rect.top + 7.0);
            if let Some(icon) = &p.icon {
                if let Some(b) = self.app_bitmap(ctx, &p.key, icon) {
                    unsafe {
                        ctx.DrawBitmap(&b, Some(&rect(x, y, 16.0, 16.0)), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None)
                    };
                }
            }
            let title_w = c.rect.right - c.rect.left - 26.0 - if hovered { 34.0 } else { 10.0 };
            self.text(
                ctx,
                &brush,
                &c.title,
                &self.fonts.title,
                rect(x + 24.0, c.rect.top + 2.0, title_w, peek::TITLE_H - 4.0),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                WHITE,
            );
            if hovered {
                if p.close_hover {
                    fill(ctx, &brush, c.close, 6.0, CLOSE_RED);
                }
                self.path(ctx, &brush, menu::CLOSE, 24.0, c.close.left + 5.0, c.close.top + 5.0, 14.0, Ink::Stroke(2.0), WHITE);
            }
            match c.thumb {
                Some(t) => fill(ctx, &brush, t, 4.0, rgba(0.0, 0.0, 0.0, 0.25)),
                None => {
                    let r =
                        rect(c.rect.left + (peek::CARD_W - peek::THUMB_W) / 2.0, c.rect.top + peek::TITLE_H, peek::THUMB_W, peek::THUMB_H);
                    fill(ctx, &brush, r, 6.0, rgba(1.0, 1.0, 1.0, 0.05));
                    if let Some(b) = p.icon.as_ref().and_then(|icon| self.app_bitmap(ctx, &p.key, icon)) {
                        let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
                        unsafe {
                            ctx.DrawBitmap(
                                &b,
                                Some(&rect(cx - 24.0, cy - 24.0, 48.0, 48.0)),
                                1.0,
                                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                                None,
                                None,
                            )
                        };
                    }
                }
            }
        }
    }
}
