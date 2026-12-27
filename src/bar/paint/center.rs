//! Drawing the control centre's shapes, with hover glows, presses and the staggered reveal as it opens.

use super::*;
use crate::bar::center::{Align, Ctl, Font, Item, Prim};

pub(in crate::bar) struct CenterLook<'a, C = Ctl> {
    pub open: f32,
    pub glow: &'a [(C, Value)],
    pub pressed: Option<C>,
    // Only what meets this rectangle: one tile of the panel.
    pub only: Option<D2D_RECT_F>,
    // The panel's edge and sheen, and its corner radius.
    pub frame: Option<(D2D_RECT_F, f32)>,
}

const KNOB_SHADOW: D2D1_COLOR_F = rgba(0.0, 0.0, 0.0, 0.28);

impl Painter {
    pub fn measure_center(&self, s: &str, font: Font) -> f32 {
        self.measure_with(self.center_font(font), s)
    }

    fn center_font(&self, font: Font) -> &IDWriteTextFormat {
        match font {
            Font::Title => &self.fonts.title,
            Font::Body => &self.fonts.body,
            Font::Menu => &self.fonts.menu,
            Font::Head => &self.fonts.letter,
            Font::Section => &self.fonts.big,
            Font::Big => &self.fonts.clock,
            Font::Field => &self.fonts.field,
            Font::Huge => &self.fonts.huge,
            Font::Query => &self.fonts.query,
        }
    }

    pub fn paint_center<C: Copy + PartialEq>(
        &mut self,
        ctx: &ID2D1DeviceContext,
        items: &[Item<C>],
        look: &CenterLook<C>,
        art: Option<&Arc<Icon>>,
    ) {
        let Some(brush) = self.begin(ctx) else { return };
        let base = self.base;
        let groups = items.iter().map(|i| i.group).max().unwrap_or(0) as f32 + 1.0;
        let mut clips = 0;
        for it in items {
            if let Prim::Clip(r) = it.prim {
                self.base = base;
                unsafe { ctx.SetTransform(&base) };
                match r {
                    Some(r) => {
                        self.clip(ctx, r);
                        clips += 1;
                    }
                    None if clips > 0 => {
                        self.unclip(ctx);
                        clips -= 1;
                    }
                    None => {}
                }
                continue;
            }
            let k = reveal(look.open, it.group, groups);
            if k <= 0.002 || look.only.is_some_and(|o| !meets(&it.prim, o)) {
                continue;
            }
            self.base = Matrix3x2::translation(0.0, (1.0 - k) * 10.0) * base;
            unsafe { ctx.SetTransform(&self.base) };
            let glow = it.ctl.and_then(|c| look.glow.iter().find(|(g, _)| *g == c)).map_or(0.0, |(_, v)| v.get());
            let pressed = it.ctl.is_some() && it.ctl == look.pressed;
            self.center_prim(ctx, &brush, &it.prim, k, glow, pressed, art);
        }
        for _ in 0..clips {
            self.unclip(ctx);
        }
        self.base = base;
        if let Some((r, radius)) = look.frame {
            unsafe { ctx.SetTransform(&(Matrix3x2::translation(r.left, r.top) * base)) };
            self.frame(ctx, &brush, r.right - r.left, r.bottom - r.top, radius);
        }
        unsafe { ctx.SetTransform(&base) };
    }

    #[allow(clippy::too_many_arguments)]
    fn center_prim(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        prim: &Prim,
        k: f32,
        glow: f32,
        pressed: bool,
        art: Option<&Arc<Icon>>,
    ) {
        match prim {
            Prim::Card { r, radius, fill: f, line, glow: on } => {
                fill(ctx, brush, *r, *radius, with_alpha(*f, k));
                if *on > 0.002 {
                    self.fill_of(ctx, brush, *r, *radius, with_alpha(self.accent, on * k));
                }
                if glow > 0.002 {
                    fill(ctx, brush, *r, *radius, rgba(1.0, 1.0, 1.0, 0.07 * glow * k));
                }
                if pressed {
                    fill(ctx, brush, *r, *radius, rgba(0.0, 0.0, 0.0, 0.14 * k));
                }
                if line.a > 0.002 {
                    outline(ctx, brush, *r, *radius, with_alpha(*line, k));
                }
            }
            Prim::Text { r, s, font, color, align, wrap } => {
                self.center_text(ctx, brush, s, *font, *r, *align, *wrap, with_alpha(*color, k))
            }
            Prim::Icon { d, x, y, size, color, filled } => {
                let ink = if *filled {
                    Ink::Fill
                } else if *d == crate::bar::center::icon::MORE {
                    Ink::Stroke(3.0)
                } else {
                    Ink::Stroke(1.8)
                };
                self.path(ctx, brush, *d, 24.0, *x, *y, *size, ink, with_alpha(*color, k));
            }
            Prim::Track { r, v, vertical: true, alpha, .. } => self.column(ctx, brush, *r, *v, alpha * k),
            Prim::Track { r, v, thick, alpha, .. } => self.track(ctx, brush, *r, *v, *thick, alpha * k),
            Prim::Art { r, radius, alpha } => {
                let pushed = self.push(ctx, alpha * k);
                if !self.draw_art(ctx, art, *r, *radius) {
                    self.fill_of(ctx, brush, *r, *radius, self.accent);
                    let s = (r.right - r.left) * 0.42;
                    let (x, y) = ((r.left + r.right - s) / 2.0, (r.top + r.bottom - s) / 2.0);
                    self.path(ctx, brush, MUSIC_NOTE, 24.0, x, y, s, Ink::Stroke(1.8), WHITE);
                }
                self.pop(ctx, pushed);
            }
            Prim::Ring { x, y, radius, width, v, alpha } => {
                let a = alpha * k;
                let c = Vector2::new(*x, *y);
                unsafe {
                    brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.12 * a));
                    let e = D2D1_ELLIPSE { point: c, radiusX: *radius, radiusY: *radius };
                    ctx.DrawEllipse(&e, brush, *width, &self.stroke);
                    if let Some(arc) = ring_arc(&self.factory, c, *radius, v.clamp(0.0, 1.0)) {
                        let r = rect(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
                        let paint = self.paint_of(ctx, brush, r, with_alpha(self.accent, a));
                        ctx.DrawGeometry(&arc, &paint, *width, &self.stroke);
                    }
                }
            }
            Prim::Switch { r, on, alpha } => {
                let a = alpha * k;
                let h = r.bottom - r.top;
                fill(ctx, brush, *r, h / 2.0, rgba(1.0, 1.0, 1.0, 0.16 * a));
                if *on > 0.002 {
                    self.fill_of(ctx, brush, *r, h / 2.0, with_alpha(self.accent, on * a));
                }
                let d = h - 6.0;
                let x = r.left + 3.0 + (r.right - r.left - 6.0 - d) * on;
                fill(ctx, brush, rect(x, r.top + 3.0, d, d), d / 2.0, rgba(1.0, 1.0, 1.0, (0.85 + 0.15 * on) * a));
            }
            Prim::Image { r, icon, key, alpha } => {
                if let Some(b) = self.app_bitmap(ctx, key, icon) {
                    unsafe { ctx.DrawBitmap(&b, Some(r), alpha * k, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
                }
            }
            Prim::Dashed { r, radius } => {
                fill(ctx, brush, *r, *radius, rgba(1.0, 1.0, 1.0, 0.04 * k));
                if self.dash.is_none() {
                    let props = D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        dashCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        miterLimit: 10.0,
                        dashStyle: D2D1_DASH_STYLE_CUSTOM,
                        dashOffset: 0.0,
                    };
                    self.dash = unsafe { ID2D1Factory::CreateStrokeStyle(&self.factory, &props, Some(&[3.0, 3.0])) }.ok();
                }
                unsafe {
                    brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.35 * k));
                    let inner = D2D_RECT_F { left: r.left + 0.75, top: r.top + 0.75, right: r.right - 0.75, bottom: r.bottom - 0.75 };
                    let rr = D2D1_ROUNDED_RECT { rect: inner, radiusX: *radius, radiusY: *radius };
                    ctx.DrawRoundedRectangle(&rr, brush, 1.5, self.dash.as_ref());
                }
            }
            Prim::Clip(_) => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn center_text(
        &self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        s: &str,
        font: Font,
        r: D2D_RECT_F,
        align: Align,
        wrap: bool,
        color: D2D1_COLOR_F,
    ) {
        if color.a < 0.002 || s.is_empty() {
            return;
        }
        let text: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let f = self.center_font(font);
            let Ok(layout) = self.dw.CreateTextLayout(&text, f, (r.right - r.left).max(1.0), (r.bottom - r.top).max(1.0)) else { return };
            let _ = layout.SetTextAlignment(match align {
                Align::Lead => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Trail => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            if wrap {
                let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            }
            brush.SetColor(&color);
            ctx.DrawTextLayout(Vector2::new(r.left, r.top), &layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }

    // A tile that fills from the bottom, as a phone's sliders do.
    fn column(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: f32, a: f32) {
        let radius = 16.0f32.min((r.right - r.left) / 2.0);
        fill(ctx, brush, r, radius, rgba(1.0, 1.0, 1.0, 0.065 * a));
        let top = (r.bottom - (r.bottom - r.top) * v.clamp(0.0, 1.0)).round();
        if top < r.bottom {
            self.clip(ctx, D2D_RECT_F { top, ..r });
            self.fill_of(ctx, brush, r, radius, with_alpha(self.accent, a));
            self.unclip(ctx);
        }
        outline(ctx, brush, r, radius, rgba(1.0, 1.0, 1.0, 0.085 * a));
    }

    // Thick: a filled pill with the knob inside (islands). Thin: a rail with a knob on it.
    fn track(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: f32, thick: bool, a: f32) {
        let v = v.clamp(0.0, 1.0);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if thick {
            fill(ctx, brush, r, h / 2.0, rgba(1.0, 1.0, 1.0, 0.1 * a));
            let knob = h - 6.0;
            let kx = r.left + 3.0 + (w - 6.0 - knob) * v;
            self.fill_of(ctx, brush, rect(r.left, r.top, kx + knob + 3.0 - r.left, h), h / 2.0, with_alpha(self.accent, a));
            fill(ctx, brush, rect(kx, r.top + 4.0, knob, knob), knob / 2.0, with_alpha(KNOB_SHADOW, a));
            fill(ctx, brush, rect(kx, r.top + 3.0, knob, knob), knob / 2.0, rgba(1.0, 1.0, 1.0, a));
        } else {
            let cy = r.top + h / 2.0;
            fill(ctx, brush, rect(r.left, cy - 2.0, w, 4.0), 2.0, rgba(1.0, 1.0, 1.0, 0.16 * a));
            let kx = r.left + 8.0 + (w - 16.0) * v;
            self.fill_of(ctx, brush, rect(r.left, cy - 2.0, kx - r.left, 4.0), 2.0, with_alpha(self.accent, a));
            fill(ctx, brush, rect(kx - 12.0, cy - 12.0, 24.0, 24.0), 12.0, with_alpha(self.accent, 0.16 * a));
            fill(ctx, brush, rect(kx - 8.0, cy - 7.0, 16.0, 16.0), 8.0, with_alpha(KNOB_SHADOW, a));
            fill(ctx, brush, rect(kx - 8.0, cy - 8.0, 16.0, 16.0), 8.0, rgba(1.0, 1.0, 1.0, a));
        }
    }
}

fn outline(ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
    unsafe {
        brush.SetColor(&color);
        let inner = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
        let rr = (radius - 0.5).max(0.0);
        ctx.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: inner, radiusX: rr, radiusY: rr }, brush, 1.0, None::<&ID2D1StrokeStyle>);
    }
}

// Each group rises and fades in a beat after the one before.
fn reveal(open: f32, group: u8, groups: f32) -> f32 {
    const SPREAD: f32 = 0.35;
    let start = SPREAD * group as f32 / groups;
    let t = ((open - start) / (1.0 - SPREAD)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn meets(prim: &Prim, o: D2D_RECT_F) -> bool {
    let r = match prim {
        Prim::Card { r, .. }
        | Prim::Text { r, .. }
        | Prim::Track { r, .. }
        | Prim::Art { r, .. }
        | Prim::Switch { r, .. }
        | Prim::Image { r, .. }
        | Prim::Dashed { r, .. } => *r,
        Prim::Icon { x, y, size, .. } => rect(*x, *y, *size, *size),
        Prim::Ring { x, y, radius, .. } => rect(x - radius, y - radius, 2.0 * radius, 2.0 * radius),
        Prim::Clip(_) => return true,
    };
    r.left < o.right && r.right > o.left && r.top < o.bottom && r.bottom > o.top
}
