//! Drawing primitives: layers, paths, text, bitmaps.

use super::*;

impl Painter {
    pub(in crate::bar) fn push(&self, ctx: &ID2D1DeviceContext, opacity: f32) -> bool {
        if opacity >= 0.999 {
            return false;
        }
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F { left: -f32::MAX, top: -f32::MAX, right: f32::MAX, bottom: f32::MAX },
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: opacity.max(0.0),
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe { ctx.PushLayer(&params, None::<&ID2D1Layer>) };
        true
    }

    pub(in crate::bar) fn pop(&self, ctx: &ID2D1DeviceContext, pushed: bool) {
        if pushed {
            unsafe { ctx.PopLayer() };
        }
    }

    pub(in crate::bar) fn geo(&mut self, d: &'static str) -> Option<ID2D1PathGeometry> {
        if let Some(g) = self.geos.get(d) {
            return Some(g.clone());
        }
        let g = svg::geometry(&self.factory, d).ok()?;
        self.geos.insert(d, g.clone());
        Some(g)
    }

    pub(in crate::bar) fn path(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        d: &'static str,
        viewbox: f32,
        x: f32,
        y: f32,
        size: f32,
        ink: Ink,
        color: D2D1_COLOR_F,
    ) {
        let Some(geo) = self.geo(d) else { return };
        let s = size / viewbox;
        unsafe {
            ctx.SetTransform(&(Matrix3x2::scale(s, s) * Matrix3x2::translation(x, y) * self.base));
            brush.SetColor(&color);
            match ink {
                Ink::Fill => ctx.FillGeometry(&geo, brush, None::<&ID2D1Brush>),
                Ink::Stroke(width) => ctx.DrawGeometry(&geo, brush, width, &self.stroke),
            }
            ctx.SetTransform(&self.base);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn path_in(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        t: Matrix3x2,
        d: &'static str,
        viewbox: f32,
        x: f32,
        y: f32,
        size: f32,
        ink: Ink,
        color: D2D1_COLOR_F,
    ) {
        let saved = self.base;
        self.base = t;
        self.path(ctx, brush, d, viewbox, x, y, size, ink, color);
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn text(
        &self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        s: &str,
        f: &IDWriteTextFormat,
        r: D2D_RECT_F,
        align: DWRITE_TEXT_ALIGNMENT,
        color: D2D1_COLOR_F,
    ) {
        if color.a < 0.002 || s.is_empty() {
            return;
        }
        let s: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dw.CreateTextLayout(&s, f, (r.right - r.left).max(1.0), r.bottom - r.top) else { return };
            let _ = layout.SetTextAlignment(align);
            brush.SetColor(&color);
            ctx.DrawTextLayout(Vector2::new(r.left, r.top), &layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }

    pub(in crate::bar) fn clip(&self, ctx: &ID2D1DeviceContext, r: D2D_RECT_F) {
        unsafe { ctx.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    }

    pub(in crate::bar) fn unclip(&self, ctx: &ID2D1DeviceContext) {
        unsafe { ctx.PopAxisAlignedClip() };
    }

    pub fn forget_bitmaps(&mut self) {
        self.icons.clear();
        self.art = None;
        self.grads.clear();
        (self.spot, self.sheen) = (None, None);
    }

    pub(in crate::bar) fn app_bitmap(&mut self, ctx: &ID2D1DeviceContext, key: &str, icon: &Rc<Icon>) -> Option<ID2D1Bitmap> {
        let ptr = Rc::as_ptr(icon);
        if let Some((p, b)) = self.icons.get(key)
            && *p == ptr
        {
            return Some(b.clone());
        }
        let b = bitmap(ctx, icon)?;
        self.icons.insert(key.to_owned(), (ptr, b.clone()));
        Some(b)
    }
}

pub(in crate::bar) fn fill(ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
    unsafe {
        brush.SetColor(&color);
        if radius > 0.0 {
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, brush);
        } else {
            ctx.FillRectangle(&r, brush);
        }
    }
}

pub(in crate::bar) fn bitmap(ctx: &ID2D1DeviceContext, icon: &Icon) -> Option<ID2D1Bitmap> {
    if icon.width == 0 || icon.height == 0 || icon.pixels.len() < (icon.width * icon.height * 4) as usize {
        return None;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let size = D2D_SIZE_U { width: icon.width, height: icon.height };
    unsafe { ID2D1RenderTarget::CreateBitmap(ctx, size, Some(icon.pixels.as_ptr().cast()), icon.width * 4, &props).ok() }
}

pub(in crate::bar) fn ring_arc(factory: &ID2D1Factory1, c: Vector2, r: f32, fraction: f32) -> Option<ID2D1PathGeometry> {
    if fraction <= 0.0 {
        return None;
    }
    let f = fraction.min(0.9999);
    let angle = f * std::f32::consts::TAU;
    let end = Vector2::new(c.x + r * angle.sin(), c.y - r * angle.cos());
    unsafe {
        let geo = ID2D1Factory::CreatePathGeometry(factory).ok()?;
        let sink = geo.Open().ok()?;
        sink.BeginFigure(Vector2::new(c.x, c.y - r), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: end,
            size: D2D_SIZE_F { width: r, height: r },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: if f > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close().ok()?;
        Some(geo)
    }
}

pub(in crate::bar) fn colour_key(a: D2D1_COLOR_F, b: D2D1_COLOR_F) -> [u8; 8] {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(a.r), q(a.g), q(a.b), q(a.a), q(b.r), q(b.g), q(b.b), q(b.a)]
}
