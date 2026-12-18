//! Resources made once per GPU: grids, dashes, logo, wallpaper, gradients.

use super::*;

pub(crate) fn wallpaper(p: &Paint, r: D2D_RECT_F, radius: f32) {
    p.gradient(
        r,
        radius,
        &[(0.0, rgba(0.157, 0.251, 0.431, 1.0)), (0.6, rgba(0.082, 0.106, 0.173, 1.0)), (1.0, rgba(0.227, 0.141, 0.2, 1.0))],
    );
}

pub(crate) const WALL: (f32, f32) = (64.0, 36.0);

pub(crate) fn wallpaper_brush(ctx: &ID2D1DeviceContext) -> Option<ID2D1BitmapBrush1> {
    unsafe {
        let target = ctx
            .CreateCompatibleRenderTarget(
                Some(&D2D_SIZE_F { width: WALL.0, height: WALL.1 }),
                None,
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )
            .ok()?;
        let dc: ID2D1DeviceContext = target.cast().ok()?;
        let brush = dc.CreateSolidColorBrush(&rgba(1.0, 1.0, 1.0, 1.0), None).ok()?;
        dc.BeginDraw();
        dc.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
        wallpaper(&Paint { ctx: &dc, brush: &brush }, rect(0.0, 0.0, WALL.0, WALL.1), 0.0);
        dc.EndDraw(None, None).ok()?;
        let picture = target.GetBitmap().ok()?;
        let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
        };
        ctx.CreateBitmapBrush(&picture, Some(&props), None).ok()
    }
}

pub(crate) fn grid_brush(ctx: &ID2D1DeviceContext, k: f32, color: D2D1_COLOR_F, cell: f32) -> Option<ID2D1BitmapBrush1> {
    unsafe {
        let target = ctx
            .CreateCompatibleRenderTarget(
                Some(&D2D_SIZE_F { width: cell, height: cell }),
                None,
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )
            .ok()?;
        let dc: ID2D1DeviceContext = target.cast().ok()?;
        let brush = dc.CreateSolidColorBrush(&color, None).ok()?;
        let px = 1.0 / k;
        dc.BeginDraw();
        dc.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
        dc.FillRectangle(&rect(0.0, 0.0, px, cell), &brush);
        dc.FillRectangle(&rect(px, 0.0, cell, px), &brush);
        dc.EndDraw(None, None).ok()?;
        let tile = target.GetBitmap().ok()?;
        let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        ctx.CreateBitmapBrush(&tile, Some(&props), None).ok()
    }
}

pub(crate) fn dash_style(ctx: &ID2D1DeviceContext) -> Option<ID2D1StrokeStyle> {
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_FLAT,
        endCap: D2D1_CAP_STYLE_FLAT,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_MITER,
        miterLimit: 10.0,
        dashStyle: D2D1_DASH_STYLE_CUSTOM,
        dashOffset: 0.0,
    };
    unsafe { ctx.GetFactory().ok()?.CreateStrokeStyle(&props, Some(&[3.0, 3.0])).ok() }
}

pub(crate) fn logo_bitmap(ctx: &ID2D1DeviceContext, px: i32) -> Option<ID2D1Bitmap> {
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let icon = HICON(LoadImageW(Some(instance.into()), PCWSTR(1 as _), IMAGE_ICON, px, px, LR_DEFAULTCOLOR).ok()?.0);
        let wic: Option<IWICImagingFactory> = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
        let source = wic.as_ref().and_then(|f| f.CreateBitmapFromHICON(icon).ok());
        _ = DestroyIcon(icon);
        let converter = wic?.CreateFormatConverter().ok()?;
        converter
            .Initialize(&source?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        ctx.CreateBitmapFromWicBitmap(&converter, None).ok()?.cast().ok()
    }
}

pub(crate) struct Chrome {
    pub(crate) key: (usize, u32, bool),
    pub(crate) grid: Option<ID2D1BitmapBrush1>,
    pub(crate) fine: Option<ID2D1BitmapBrush1>,
    pub(crate) dash: Option<ID2D1StrokeStyle>,
    pub(crate) logo: Option<ID2D1Bitmap>,
    pub(crate) wall: Option<ID2D1BitmapBrush1>,
    pub(crate) grads: RefCell<Vec<(([u8; 3], [u8; 3]), ID2D1LinearGradientBrush)>>,
}

impl App {
    pub(crate) fn chrome<R>(&self, ctx: &ID2D1DeviceContext, f: impl FnOnce(&Chrome) -> R) -> R {
        let device = unsafe { ctx.GetDevice() }.map_or(0, |d| d.as_raw() as usize);
        let key = (device, self.dpi as u32, self.dark);
        let mut all = self.chrome.borrow_mut();
        let i = match all.iter().position(|c| c.key == key) {
            Some(i) => i,
            None => {
                if all.len() >= 2 {
                    all.remove(0);
                }
                let k = self.dpi / 96.0;
                all.push(Chrome {
                    key,
                    grid: grid_brush(ctx, k, self.pal().grid, 20.0),
                    fine: grid_brush(ctx, k, self.pal().grid, 6.0),
                    dash: dash_style(ctx),
                    logo: logo_bitmap(ctx, (22.0 * k).round() as i32),
                    wall: wallpaper_brush(ctx),
                    grads: RefCell::new(Vec::new()),
                });
                all.len() - 1
            }
        };
        f(&all[i])
    }
}
