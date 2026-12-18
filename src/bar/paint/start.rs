//! The Start button and its glyphs.

use super::*;

pub(in crate::bar) const WIN11: &str = "M2.8 1.8H10.4A1 1 0 0 1 11.4 2.8V10.4A1 1 0 0 1 10.4 11.4H2.8A1 1 0 0 1 1.8 10.4V2.8A1 1 0 0 1 2.8 1.8ZM13.6 1.8H21.2A1 1 0 0 1 22.2 2.8V10.4A1 1 0 0 1 21.2 11.4H13.6A1 1 0 0 1 12.6 10.4V2.8A1 1 0 0 1 13.6 1.8ZM2.8 12.6H10.4A1 1 0 0 1 11.4 13.6V21.2A1 1 0 0 1 10.4 22.2H2.8A1 1 0 0 1 1.8 21.2V13.6A1 1 0 0 1 2.8 12.6ZM13.6 12.6H21.2A1 1 0 0 1 22.2 13.6V21.2A1 1 0 0 1 21.2 22.2H13.6A1 1 0 0 1 12.6 21.2V13.6A1 1 0 0 1 13.6 12.6Z";

pub(in crate::bar) const WIN_SQUARES: &str = "M4.9 2.5H8.7A2.4 2.4 0 0 1 11.1 4.9V8.7A2.4 2.4 0 0 1 8.7 11.1H4.9A2.4 2.4 0 0 1 2.5 8.7V4.9A2.4 2.4 0 0 1 4.9 2.5ZM15.3 2.5H19.1A2.4 2.4 0 0 1 21.5 4.9V8.7A2.4 2.4 0 0 1 19.1 11.1H15.3A2.4 2.4 0 0 1 12.9 8.7V4.9A2.4 2.4 0 0 1 15.3 2.5ZM4.9 12.9H8.7A2.4 2.4 0 0 1 11.1 15.3V19.1A2.4 2.4 0 0 1 8.7 21.5H4.9A2.4 2.4 0 0 1 2.5 19.1V15.3A2.4 2.4 0 0 1 4.9 12.9ZM15.3 12.9H19.1A2.4 2.4 0 0 1 21.5 15.3V19.1A2.4 2.4 0 0 1 19.1 21.5H15.3A2.4 2.4 0 0 1 12.9 19.1V15.3A2.4 2.4 0 0 1 15.3 12.9Z";

pub(in crate::bar) const COMPASS_LEGS: &str = "M10.7 8.2L6.1 19.8M13.3 8.2l4.6 11.6";

pub(in crate::bar) const COMPASS_ARC: &str = "M8.2 14.1q3.8 1.7 7.6 0";

pub(in crate::bar) const COMPASS_HEAD: &str = "M12 2.8a2.9 2.9 0 1 1 0 5.8a2.9 2.9 0 1 1 0-5.8z";

pub(in crate::bar) const GRID9: &str = "M3.5 2H5.9A1.5 1.5 0 0 1 7.4 3.5V5.9A1.5 1.5 0 0 1 5.9 7.4H3.5A1.5 1.5 0 0 1 2 5.9V3.5A1.5 1.5 0 0 1 3.5 2ZM10.8 2H13.2A1.5 1.5 0 0 1 14.7 3.5V5.9A1.5 1.5 0 0 1 13.2 7.4H10.8A1.5 1.5 0 0 1 9.3 5.9V3.5A1.5 1.5 0 0 1 10.8 2ZM18.1 2H20.5A1.5 1.5 0 0 1 22 3.5V5.9A1.5 1.5 0 0 1 20.5 7.4H18.1A1.5 1.5 0 0 1 16.6 5.9V3.5A1.5 1.5 0 0 1 18.1 2ZM3.5 9.3H5.9A1.5 1.5 0 0 1 7.4 10.8V13.2A1.5 1.5 0 0 1 5.9 14.7H3.5A1.5 1.5 0 0 1 2 13.2V10.8A1.5 1.5 0 0 1 3.5 9.3ZM10.8 9.3H13.2A1.5 1.5 0 0 1 14.7 10.8V13.2A1.5 1.5 0 0 1 13.2 14.7H10.8A1.5 1.5 0 0 1 9.3 13.2V10.8A1.5 1.5 0 0 1 10.8 9.3ZM18.1 9.3H20.5A1.5 1.5 0 0 1 22 10.8V13.2A1.5 1.5 0 0 1 20.5 14.7H18.1A1.5 1.5 0 0 1 16.6 13.2V10.8A1.5 1.5 0 0 1 18.1 9.3ZM3.5 16.6H5.9A1.5 1.5 0 0 1 7.4 18.1V20.5A1.5 1.5 0 0 1 5.9 22H3.5A1.5 1.5 0 0 1 2 20.5V18.1A1.5 1.5 0 0 1 3.5 16.6ZM10.8 16.6H13.2A1.5 1.5 0 0 1 14.7 18.1V20.5A1.5 1.5 0 0 1 13.2 22H10.8A1.5 1.5 0 0 1 9.3 20.5V18.1A1.5 1.5 0 0 1 10.8 16.6ZM18.1 16.6H20.5A1.5 1.5 0 0 1 22 18.1V20.5A1.5 1.5 0 0 1 20.5 22H18.1A1.5 1.5 0 0 1 16.6 20.5V18.1A1.5 1.5 0 0 1 18.1 16.6Z";

pub(in crate::bar) const SPARK: &str = "M10.4 4.6Q11.95 11.85 19.2 13.4Q11.95 14.95 10.4 22.2Q8.85 14.95 1.6 13.4Q8.85 11.85 10.4 4.6ZM18.7 1.8Q19.3 4.6 22.1 5.2Q19.3 5.8 18.7 8.6Q18.1 5.8 15.3 5.2Q18.1 4.6 18.7 1.8Z";

pub(in crate::bar) const DOT_GLYPH: &str = "M12 7.4A4.6 4.6 0 1 1 12 16.6A4.6 4.6 0 1 1 12 7.4ZM12 2.4A9.6 9.6 0 1 1 12 21.6A9.6 9.6 0 1 1 12 2.4ZM12 4.1A7.9 7.9 0 1 0 12 19.9A7.9 7.9 0 1 0 12 4.1Z";

pub(in crate::bar) const RING_GLYPH: &str =
    "M12 2.4A9.6 9.6 0 1 1 12 21.6A9.6 9.6 0 1 1 12 2.4ZM12 6.6A5.4 5.4 0 1 0 12 17.4A5.4 5.4 0 1 0 12 6.6Z";

pub(in crate::bar) const HEX_GLYPH: &str = "M10.09 2.5Q12 1.4 13.91 2.5L19.27 5.6Q21.18 6.7 21.18 8.9L21.18 15.1Q21.18 17.3 19.27 18.4L13.91 21.5Q12 22.6 10.09 21.5L4.73 18.4Q2.82 17.3 2.82 15.1L2.82 8.9Q2.82 6.7 4.73 5.6ZM9.4 9.7Q8.71 10.1 8.71 10.9L8.71 13.1Q8.71 13.9 9.4 14.3L11.31 15.4Q12 15.8 12.69 15.4L14.6 14.3Q15.29 13.9 15.29 13.1L15.29 10.9Q15.29 10.1 14.6 9.7L12.69 8.6Q12 8.2 11.31 8.6Z";

pub(in crate::bar) const PETALS: &str = "M12.71 12.71C16.6 11.36 20.34 14.12 19.21 19.21C14.12 20.34 11.36 16.6 12.71 12.71ZM11.29 12.71C12.64 16.6 9.88 20.34 4.79 19.21C3.66 14.12 7.4 11.36 11.29 12.71ZM11.29 11.29C7.4 12.64 3.66 9.88 4.79 4.79C9.88 3.66 12.64 7.4 11.29 11.29ZM12.71 11.29C11.36 7.4 14.12 3.66 19.21 4.79C20.34 9.88 16.6 12.64 12.71 11.29Z";

impl Painter {
    pub(in crate::bar) unsafe fn start(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let pushed = self.push(ctx, e.show.get());
        let key = Hover::Elem(Key::Start);
        unsafe { self.island(ctx, brush, isle(m, s.x, START_W), 1.0) };
        let btn = rect(s.x + 3.0, INNER_Y, BTN, BTN);
        self.highlight(ctx, brush, m, &key, btn, 11.0);
        let saved = self.base;
        self.base = self.lift(m, &key, center(&btn), e.show.get(), 1.0, 0.0);
        unsafe { ctx.SetTransform(&self.base) };
        let (x, y, k) = (btn.left + 11.0, INNER_Y + 11.0, 22.0 / 24.0);
        let look = m.styles.look;
        let picture = if look.start == StartIcon::Custom { m.start_image } else { None };
        let start = if look.start == StartIcon::Custom { (StartIcon::Windows, StartColor::Blue) } else { (look.start, look.start_color) };
        if let Some(img) = picture
            && let Some(b) = self.app_bitmap(ctx, "\u{1}start", img)
        {
            let (w, h) = (img.width.max(1) as f32, img.height.max(1) as f32);
            let k = look.icon / w.max(h);
            let c = center(&btn);
            let at = rect(c.x - w * k / 2.0, c.y - h * k / 2.0, w * k, h * k);
            unsafe { ctx.DrawBitmap(&b, Some(&at), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
            self.base = saved;
            unsafe { ctx.SetTransform(&self.base) };
            self.pop(ctx, pushed);
            return;
        }
        match start {
            (StartIcon::Windows, StartColor::Blue) => {
                let squares = [
                    (2.5, 2.5, rgba(0.725, 0.839, 1.0, 1.0)),
                    (12.9, 2.5, rgba(0.576, 0.745, 1.0, 1.0)),
                    (2.5, 12.9, rgba(0.576, 0.745, 1.0, 1.0)),
                    (12.9, 12.9, rgba(0.431, 0.643, 1.0, 1.0)),
                ];
                for (sx, sy, c) in squares {
                    fill(ctx, brush, rect(x + sx * k, y + sy * k, 8.6 * k, 8.6 * k), 2.4 * k, c);
                }
            }
            (StartIcon::Win11, c) => {
                let (a, b) = match c {
                    StartColor::Blue => (rgba(0.298, 0.761, 1.0, 1.0), rgba(0.0, 0.404, 0.753, 1.0)),
                    c => self.start_colours(c),
                };
                self.glyph_part(ctx, brush, WIN11, 24.0, x, y, 22.0, None, (a, b));
            }
            (icon, c) => self.start_glyph(ctx, brush, icon, c, x, y, 22.0),
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
        self.pop(ctx, pushed);
    }

    pub(in crate::bar) fn start_colours(&self, c: StartColor) -> (D2D1_COLOR_F, D2D1_COLOR_F) {
        let rgb = |[r, g, b]: [u8; 3]| rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0);
        let accent = D2D1_COLOR_F { a: 1.0, ..self.accent };
        match c {
            StartColor::White => (WHITE, WHITE),
            StartColor::Accent => (accent, self.accent2.map_or(accent, |b| D2D1_COLOR_F { a: 1.0, ..b })),
            StartColor::Gradient => (accent, rgba(0.61, 0.42, 1.0, 1.0)),
            StartColor::Blue => (rgb([0x00, 0x78, 0xD4]), rgb([0x00, 0x78, 0xD4])),
            StartColor::Swatch(sw) => {
                let (a, b) = accent_of(sw);
                (rgb(a), rgb(b.unwrap_or(a)))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn glyph_part(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        d: &'static str,
        viewbox: f32,
        x: f32,
        y: f32,
        size: f32,
        stroke: Option<f32>,
        (a, b): (D2D1_COLOR_F, D2D1_COLOR_F),
    ) {
        let Some(geo) = self.geo(d) else { return };
        let k = size / viewbox;
        let paint: ID2D1Brush = match (a == b, self.grad(ctx, a, b)) {
            (false, Some(g)) => unsafe {
                g.SetStartPoint(Vector2::new(0.0, 0.0));
                g.SetEndPoint(Vector2::new(viewbox, viewbox));
                g.SetOpacity(1.0);
                (*g).clone()
            },
            _ => unsafe {
                brush.SetColor(&a);
                (**brush).clone()
            },
        };
        unsafe {
            ctx.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(x, y) * self.base));
            match stroke {
                None => ctx.FillGeometry(&geo, &paint, None::<&ID2D1Brush>),
                Some(w) => ctx.DrawGeometry(&geo, &paint, w, &self.stroke),
            }
            ctx.SetTransform(&self.base);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn start_glyph(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        icon: StartIcon,
        c: StartColor,
        x: f32,
        y: f32,
        size: f32,
    ) {
        let parts: &[(&'static str, Option<f32>)] = match icon {
            StartIcon::Windows | StartIcon::Win11 | StartIcon::Custom => &[(WIN_SQUARES, None)],
            StartIcon::Atelier => &[(COMPASS_LEGS, Some(2.4)), (COMPASS_ARC, Some(1.3)), (COMPASS_HEAD, None)],
            StartIcon::Grid => &[(GRID9, None)],
            StartIcon::Spark => &[(SPARK, None)],
            StartIcon::Dot => &[(DOT_GLYPH, None)],
            StartIcon::Ring => &[(RING_GLYPH, None)],
            StartIcon::Hex => &[(HEX_GLYPH, None)],
            StartIcon::Petals => &[(PETALS, None)],
        };
        let colours = self.start_colours(c);
        let shadow = (rgba(0.0, 0.0, 0.0, 0.30), rgba(0.0, 0.0, 0.0, 0.30));
        let light = (rgba(1.0, 1.0, 1.0, 0.34), rgba(1.0, 1.0, 1.0, 0.0));
        for &(d, w) in parts {
            self.glyph_part(ctx, brush, d, 24.0, x, y + 0.9, size, w, shadow);
        }
        for &(d, w) in parts {
            self.glyph_part(ctx, brush, d, 24.0, x, y, size, w, colours);
        }
        if let Some(g) = self.grad(ctx, light.0, light.1) {
            let k = size / 24.0;
            for &(d, w) in parts {
                let Some(geo) = self.geo(d) else { continue };
                unsafe {
                    g.SetStartPoint(Vector2::new(0.0, 2.0));
                    g.SetEndPoint(Vector2::new(0.0, 13.0));
                    g.SetOpacity(1.0);
                    ctx.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(x, y) * self.base));
                    match w {
                        None => ctx.FillGeometry(&geo, &g, None::<&ID2D1Brush>),
                        Some(w) => ctx.DrawGeometry(&geo, &g, w, &self.stroke),
                    }
                    ctx.SetTransform(&self.base);
                }
            }
        }
    }
}
