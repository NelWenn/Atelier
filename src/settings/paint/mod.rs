//! Direct2D drawing helpers, colours and geometry.

mod chrome;
mod fonts;
mod palette;

use super::*;
pub(crate) use chrome::*;
pub(crate) use fonts::*;
pub(crate) use palette::*;

pub(crate) const fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

pub(crate) const fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

pub(crate) fn rounded(r: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }
}

pub(crate) fn inflate(r: D2D_RECT_F, d: f32) -> D2D_RECT_F {
    rect(r.left - d, r.top - d, r.right + d, r.bottom + d)
}

pub(crate) fn rgb8([r, g, b]: [u8; 3]) -> D2D1_COLOR_F {
    rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub(crate) fn mix(a: D2D1_COLOR_F, b: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F {
    let m = |x: f32, y: f32| x + (y - x) * t;
    rgba(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}

pub(crate) fn fade(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * a, ..c }
}

pub(crate) fn lit(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

pub(crate) fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub(crate) fn mid(r: D2D_RECT_F) -> (f32, f32) {
    ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
}

pub(crate) struct Paint<'a> {
    pub(crate) ctx: &'a ID2D1DeviceContext,
    pub(crate) brush: &'a ID2D1SolidColorBrush,
}

impl Paint<'_> {
    pub(crate) fn fill(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
        unsafe {
            self.brush.SetColor(&color);
            self.ctx.FillRoundedRectangle(&rounded(r, radius), self.brush);
        }
    }

    pub(crate) fn outline(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
        let r = rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5);
        unsafe {
            self.brush.SetColor(&color);
            self.ctx.DrawRoundedRectangle(&rounded(r, (radius - 0.5).max(0.0)), self.brush, 1.0, None::<&ID2D1StrokeStyle>);
        }
    }

    pub(crate) fn circle(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F, stroke: f32) {
        let e = D2D1_ELLIPSE { point: Vector2::new(x, y), radiusX: radius, radiusY: radius };
        unsafe {
            self.brush.SetColor(&color);
            if stroke > 0.0 {
                self.ctx.DrawEllipse(&e, self.brush, stroke, None::<&ID2D1StrokeStyle>)
            } else {
                self.ctx.FillEllipse(&e, self.brush)
            }
        }
    }

    pub(crate) fn segment(&self, a: Vector2, b: Vector2, color: D2D1_COLOR_F) {
        self.line(a, b, color, 1.0);
    }

    pub(crate) fn line(&self, a: Vector2, b: Vector2, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.brush.SetColor(&color);
            self.ctx.DrawLine(a, b, self.brush, width, None::<&ID2D1StrokeStyle>);
        }
    }

    pub(crate) fn stroke(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.brush.SetColor(&color);
            self.ctx.DrawRoundedRectangle(&rounded(r, radius), self.brush, width, None::<&ID2D1StrokeStyle>);
        }
    }

    pub(crate) fn text(&self, s: &str, format: &IDWriteTextFormat, r: D2D_RECT_F, color: D2D1_COLOR_F) {
        if color.a < 0.002 || s.is_empty() {
            return;
        }
        unsafe { self.brush.SetColor(&color) };
        wide(s, |s| unsafe { self.ctx.DrawText(s, format, &r, self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL) });
    }

    pub(crate) fn layout(&self, l: &IDWriteTextLayout, x: f32, y: f32, color: D2D1_COLOR_F) {
        unsafe {
            self.brush.SetColor(&color);
            self.ctx.DrawTextLayout(Vector2::new(x, y), l, self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }

    pub(crate) fn transform(&self, m: Matrix3x2) {
        unsafe { self.ctx.SetTransform(&m) };
    }

    pub(crate) fn turned(&self, degrees: f32, c: Vector2, draw: impl FnOnce()) {
        let mut m = Matrix3x2::identity();
        unsafe { self.ctx.GetTransform(&mut m) };
        self.transform(Matrix3x2::rotation_around(degrees, c) * m);
        draw();
        self.transform(m);
    }

    pub(crate) fn push(&self, bounds: D2D_RECT_F, opacity: f32) {
        let layer = D2D1_LAYER_PARAMETERS1 { contentBounds: bounds, maskTransform: Matrix3x2::identity(), opacity, ..Default::default() };
        unsafe { self.ctx.PushLayer(&layer, None::<&ID2D1Layer>) };
    }

    pub(crate) fn pop(&self) {
        unsafe { self.ctx.PopLayer() };
    }

    pub(crate) fn clip(&self, r: D2D_RECT_F) {
        unsafe { self.ctx.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    }

    pub(crate) fn unclip(&self) {
        unsafe { self.ctx.PopAxisAlignedClip() };
    }

    pub(crate) fn gradient(&self, r: D2D_RECT_F, radius: f32, stops: &[(f32, D2D1_COLOR_F)]) {
        let stops: Vec<_> = stops.iter().map(|&(position, color)| D2D1_GRADIENT_STOP { position, color }).collect();
        unsafe {
            let Ok(stops) = ID2D1RenderTarget::CreateGradientStopCollection(self.ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: Vector2::new(r.left, r.top),
                endPoint: Vector2::new(r.right, r.bottom),
            };
            if let Ok(b) = self.ctx.CreateLinearGradientBrush(&props, None, &stops) {
                self.ctx.FillRoundedRectangle(&rounded(r, radius), &b);
            }
        }
    }
}
