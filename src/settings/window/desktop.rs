//! The live desktop under the stage, and the layer windows it shows in.

use super::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::core::{BOOL, HSTRING};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Backdrop {
    Live,
    Picture(bool),
    Gradient,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Thumb {
    pub(crate) id: isize,
    source: HWND,
    at: [i32; 8],
}

fn wallpaper_window() -> Option<HWND> {
    unsafe extern "system" fn behind_icons(hwnd: HWND, found: LPARAM) -> BOOL {
        unsafe {
            if FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok() {
                if let Ok(w) = FindWindowExW(None, Some(hwnd), w!("WorkerW"), PCWSTR::null()) {
                    *(found.0 as *mut HWND) = w;
                }
                return false.into();
            }
        }
        true.into()
    }
    unsafe {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
        // Asks Progman for the WorkerW that draws the wallpaper behind the icons.
        SendMessageTimeoutW(progman, 0x052C, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, None);
        let mut found = HWND::default();
        _ = EnumWindows(Some(behind_icons), LPARAM(&raw mut found as isize));
        Some(if !found.is_invalid() && IsWindowVisible(found).as_bool() { found } else { progman })
    }
}

fn picture() -> Option<IWICBitmap> {
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let monitor = desktop.GetMonitorDevicePathAt(0).ok()?;
        let path = desktop.GetWallpaper(PCWSTR(monitor.0));
        CoTaskMemFree(Some(monitor.0 as _));
        let path = path.ok()?;
        let file = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as _));
        let file = file.filter(|f| !f.is_empty())?;
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let frame = wic
            .CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
            .ok()?
            .GetFrame(0)
            .ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        let k = (1920.0 / w.max(1) as f32).min(1.0);
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), WICBitmapInterpolationModeFant).ok()?;
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        wic.CreateBitmapFromSource(&converter, WICBitmapCacheOnLoad).ok()
    }
}

// `photo` at half its size, blurred and saturated.
fn blurred(ctx: &ID2D1DeviceContext, photo: &ID2D1Bitmap, sigma: f32, saturation: f32) -> Result<ID2D1Bitmap> {
    unsafe {
        let size = photo.GetSize();
        let half = D2D_SIZE_F { width: size.width / 2.0, height: size.height / 2.0 };
        let target = ctx.CreateCompatibleRenderTarget(Some(&half), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
        let dc: ID2D1DeviceContext = target.cast()?;
        let blur = dc.CreateEffect(&CLSID_D2D1GaussianBlur)?;
        blur.SetInput(0, photo, true);
        blur.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes())?;
        let hard = (D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes();
        blur.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &hard)?;
        let vivid = dc.CreateEffect(&CLSID_D2D1Saturation)?;
        vivid.SetInput(0, &blur.GetOutput()?, true);
        vivid.SetValue(D2D1_SATURATION_PROP_SATURATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &saturation.to_le_bytes())?;
        dc.BeginDraw();
        dc.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
        dc.SetTransform(&Matrix3x2::scale(0.5, 0.5));
        dc.DrawImage(&vivid.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        dc.EndDraw(None, None)?;
        target.GetBitmap()
    }
}

extern "system" fn layer_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Over the title row's frame, the pointer goes through to the window.
        WM_NCHITTEST if with_app(|app| app.frame_at(client_point(hwnd, lp))) == Some(true) => return LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => {
            unsafe { _ = SetForegroundWindow(GetAncestor(hwnd, GA_ROOTOWNER)) };
            return LRESULT(MA_NOACTIVATE as isize);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_SETCURSOR => {
            if let Some(Some(r)) = with_app(|app| app.handle(msg, wp, lp)) {
                return r;
            }
        }
        WM_PAINT => {
            unsafe { _ = ValidateRect(Some(hwnd), None) };
            with_app(|app| app.paint());
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

pub(crate) fn layers(window: HWND, instance: HINSTANCE) -> (HWND, HWND) {
    unsafe {
        let class = w!("AtelierStage");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(layer_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        });
        let layer = |owner: HWND, ex: WINDOW_EX_STYLE| {
            let ex = ex | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            CreateWindowExW(ex, class, w!(""), WS_POPUP, 0, 0, 0, 0, Some(owner), None, Some(instance), None).unwrap_or_default()
        };
        let host = layer(window, WS_EX_TRANSPARENT);
        if host.is_invalid() {
            return (host, host);
        }
        (host, layer(host, WINDOW_EX_STYLE(0)))
    }
}

impl App {
    pub(crate) fn wallpaper(&self, p: &Paint, screen: D2D_RECT_F, r: D2D_RECT_F, radius: f32) {
        self.chrome(p.ctx, |c| match &c.wall {
            Some(wall) => unsafe {
                let (sx, sy) = ((screen.right - screen.left) / WALL.0, (screen.bottom - screen.top) / WALL.1);
                wall.SetTransform(&(Matrix3x2::scale(sx, sy) * Matrix3x2::translation(screen.left, screen.top)));
                p.ctx.FillRoundedRectangle(&rounded(r, radius), wall);
            },
            None => wallpaper(p, r, radius),
        });
    }

    pub(crate) fn screen_dpi(&self) -> f32 {
        let s = self.s.screens.iter().find(|s| s.primary).or(self.s.screens.first());
        s.map_or(96.0, |s| s.dpi.max(1) as f32)
    }

    pub(crate) fn real_screen(&self) -> (f32, f32) {
        let s = self.s.screens.iter().find(|s| s.primary).or(self.s.screens.first());
        s.map(|s| {
            let k = 96.0 / s.dpi.max(1) as f32;
            (((s.rect.right - s.rect.left) as f32 * k).max(320.0), ((s.rect.bottom - s.rect.top) as f32 * k).max(240.0))
        })
        .unwrap_or((1920.0, 1080.0))
    }

    pub(crate) fn place_layers(&self) {
        let mut r = RECT::default();
        let mut at = POINT::default();
        unsafe {
            if GetClientRect(self.hwnd, &mut r).is_err() || !ClientToScreen(self.hwnd, &mut at).as_bool() {
                return;
            }
            for w in [self.host, self.overlay].into_iter().filter(|w| !w.is_invalid()) {
                _ = SetWindowPos(w, None, at.x, at.y, r.right, r.bottom, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    pub(crate) fn show_layers(&self, show: bool) {
        if self.overlay.is_invalid() {
            return;
        }
        for w in [self.host, self.overlay] {
            unsafe {
                if IsWindowVisible(w).as_bool() != show {
                    _ = ShowWindow(w, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
        }
        if !show {
            self.detach_desktop();
        } else if self.thumb.get().id == 0 {
            self.attach_desktop();
        }
    }

    pub(crate) fn attach_desktop(&self) {
        self.detach_desktop();
        if self.overlay.is_invalid() || self.frost.is_none() {
            return;
        }
        let Some(source) = wallpaper_window() else { return };
        if let Ok(id) = unsafe { DwmRegisterThumbnail(self.host, source) } {
            self.thumb.set(Thumb { id, source, at: [0; 8] });
        }
    }

    pub(crate) fn detach_desktop(&self) {
        let thumb = self.thumb.take();
        if thumb.id != 0 {
            unsafe { _ = DwmUnregisterThumbnail(thumb.id) };
        }
    }

    pub(crate) fn new_wallpaper(&mut self) {
        *self.picture.get_mut() = None;
        *self.photo.get_mut() = None;
        *self.blur_wall.get_mut() = None;
        (*self.fx.get_mut(), *self.mask.get_mut()) = (None, None);
        self.arts.get_mut().clear();
        if self.thumb.get().id != 0 {
            self.attach_desktop();
        }
    }

    pub(crate) fn desktop(&self, p: &Paint, c: D2D_RECT_F, band: [f32; 4], whole: D2D_RECT_F, radius: f32) -> Backdrop {
        if self.live_desktop(c, band) {
            unsafe { p.ctx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY) };
            p.fill(c, radius, rgba(0.0, 0.0, 0.0, 0.0));
            unsafe { p.ctx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER) };
            return Backdrop::Live;
        }
        let Some(photo) = self.photo(p.ctx) else {
            self.wallpaper(p, whole, c, radius);
            return Backdrop::Gradient;
        };
        let size = unsafe { photo.GetSize() };
        let (w, h) = (size.width, size.height);
        let source = rect(band[0] * w, band[1] * h, band[2] * w, band[3] * h);
        unsafe { p.ctx.DrawBitmap(&photo, Some(&c), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, Some(&source), None) };
        Backdrop::Picture(self.module == 0 && self.frost_picture(p, &photo, source, c).is_some())
    }

    pub(crate) fn blurred_wall(&self, ctx: &ID2D1DeviceContext) -> Option<(ID2D1BitmapBrush1, (f32, f32))> {
        let cfg = &self.last;
        let num = |key: &str, default: f32| cfg.opt("bar", key).parse::<f32>().unwrap_or(default);
        let (blur, saturation) = (num("blur", seam::HOST_BLUR).max(0.0), num("saturation", 170.0).max(0.0) / 100.0);
        let device = unsafe { ctx.GetDevice() }.map_or(0, |d| d.as_raw() as usize);
        let key = (device, blur.to_bits(), saturation.to_bits());
        if let Some((k, brush, size)) = &*self.blur_wall.borrow()
            && *k == key
        {
            return Some((brush.clone(), *size));
        }
        let photo = self.photo(ctx)?;
        let size = unsafe { photo.GetSize() };
        let half = (size.width / 2.0, size.height / 2.0);
        let sigma = (seam::HOST_BLUR / 3.0).hypot((blur - seam::HOST_BLUR).max(0.0) / 3.0) * size.width / self.real_screen().0;
        let bitmap = blurred(ctx, &photo, sigma, saturation).ok()?;
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            };
            let brush = ctx.CreateBitmapBrush(&bitmap, Some(&props), None).ok()?;
            *self.blur_wall.borrow_mut() = Some((key, brush.clone(), half));
            Some((brush, half))
        }
    }

    fn frost_picture(&self, p: &Paint, photo: &ID2D1Bitmap, source: D2D_RECT_F, c: D2D_RECT_F) -> Option<()> {
        let (g, radius) = seam::glass(&self.preview.borrow())?;
        let g = rect(g.left.max(c.left), g.top.max(c.top), g.right.min(c.right), g.bottom.min(c.bottom));
        if g.right <= g.left || g.bottom <= g.top || source.right <= source.left || source.bottom <= source.top {
            return None;
        }
        let cfg = self.look();
        let num = |key: &str, default: f32| cfg.opt("bar", key).parse::<f32>().unwrap_or(default);
        let (blur, saturation) = (num("blur", seam::HOST_BLUR).max(0.0), num("saturation", 170.0).max(0.0) / 100.0);
        let host = seam::HOST_BLUR / 3.0;
        let extra = (blur - seam::HOST_BLUR).max(0.0) / 3.0;
        let sigma = host.hypot(extra) * unsafe { photo.GetSize() }.width / self.real_screen().0;
        unsafe {
            let device = p.ctx.GetDevice().map_or(0, |d| d.as_raw() as usize);
            let mut fx = self.fx.borrow_mut();
            if fx.as_ref().is_none_or(|f| f.0 != device) {
                let blurred = p.ctx.CreateEffect(&CLSID_D2D1GaussianBlur).ok()?;
                blurred.SetInput(0, photo, true);
                blurred
                    .SetValue(
                        D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                        D2D1_PROPERTY_TYPE_ENUM,
                        &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes(),
                    )
                    .ok()?;
                let saturated = p.ctx.CreateEffect(&CLSID_D2D1Saturation).ok()?;
                saturated.SetInput(0, &blurred.GetOutput().ok()?, true);
                *fx = Some((device, blurred, saturated, f32::NAN, f32::NAN));
            }
            let (_, blurred, saturated, was_sigma, was_saturation) = fx.as_mut()?;
            if *was_sigma != sigma {
                blurred
                    .SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes())
                    .ok()?;
                *was_sigma = sigma;
            }
            if *was_saturation != saturation {
                saturated.SetValue(D2D1_SATURATION_PROP_SATURATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &saturation.to_le_bytes()).ok()?;
                *was_saturation = saturation;
            }
            let image = saturated.GetOutput().ok()?;
            drop(fx);
            let shape = [g.left, g.top, g.right, g.bottom, radius];
            let mut kept = self.mask.borrow_mut();
            if kept.as_ref().is_none_or(|(k, _)| *k != shape) {
                let made: ID2D1Geometry = p.ctx.GetFactory().ok()?.CreateRoundedRectangleGeometry(&rounded(g, radius)).ok()?.cast().ok()?;
                *kept = Some((shape, made));
            }
            let mask = kept.as_ref()?.1.clone();
            drop(kept);
            let mut layer = D2D1_LAYER_PARAMETERS1 {
                contentBounds: g,
                geometricMask: std::mem::ManuallyDrop::new(Some(mask)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: seam::frost_opacity(blur),
                ..Default::default()
            };
            p.ctx.PushLayer(&layer, None::<&ID2D1Layer>);
            std::mem::ManuallyDrop::drop(&mut layer.geometricMask);
            let (sx, sy) = ((c.right - c.left) / (source.right - source.left), (c.bottom - c.top) / (source.bottom - source.top));
            p.transform(
                Matrix3x2::translation(-source.left, -source.top) * Matrix3x2::scale(sx, sy) * Matrix3x2::translation(c.left, c.top),
            );
            // DrawImage puts the source rectangle at the target offset: keep it in place.
            p.ctx.DrawImage(
                &image,
                Some(&Vector2::new(source.left, source.top)),
                Some(&source),
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            p.transform(Matrix3x2::identity());
            p.ctx.PopLayer();
        }
        p.fill(g, radius, D2D1_COLOR_F { a: cfg.glass, ..stage::GLASS_TINT });
        Some(())
    }

    fn live_desktop(&self, c: D2D_RECT_F, band: [f32; 4]) -> bool {
        let thumb = self.thumb.get();
        if thumb.id == 0 {
            return false;
        }
        let screen = self.s.screens.iter().find(|s| s.primary).or(self.s.screens.first()).map(|s| s.rect);
        let mut o = RECT::default();
        let (Some(m), Ok(())) = (screen, unsafe { GetWindowRect(thumb.source, &mut o) }) else {
            self.detach_desktop();
            return false;
        };
        let (mw, mh) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
        let (x, y) = (m.left - o.left, m.top - o.top);
        let k = self.dpi / 96.0;
        let px = |v: f32| (v * k).round() as i32;
        let at = [
            px(c.left),
            px(c.top),
            px(c.right),
            px(c.bottom),
            x + (band[0] * mw) as i32,
            y + (band[1] * mh) as i32,
            x + (band[2] * mw) as i32,
            y + (band[3] * mh) as i32,
        ];
        if at != thumb.at {
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: at[0], top: at[1], right: at[2], bottom: at[3] },
                rcSource: RECT { left: at[4], top: at[5], right: at[6], bottom: at[7] },
                opacity: 255,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
            };
            if unsafe { DwmUpdateThumbnailProperties(thumb.id, &props) }.is_err() {
                self.detach_desktop();
                return false;
            }
            self.thumb.set(Thumb { at, ..thumb });
        }
        true
    }

    pub(crate) fn photo(&self, ctx: &ID2D1DeviceContext) -> Option<ID2D1Bitmap> {
        let device = unsafe { ctx.GetDevice() }.map_or(0, |d| d.as_raw() as usize);
        if let Some((d, b)) = &*self.photo.borrow()
            && *d == device
        {
            return Some(b.clone());
        }
        let picture = self.picture.borrow_mut().get_or_insert_with(picture).clone()?;
        let bitmap: ID2D1Bitmap = unsafe { ctx.CreateBitmapFromWicBitmap(&picture, None) }.ok()?.cast().ok()?;
        *self.photo.borrow_mut() = Some((device, bitmap.clone()));
        Some(bitmap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;

    #[test]
    fn the_wallpaper_blurs() -> Result<()> {
        unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dxgi: IDXGIDevice = crate::gfx::d3d_device()?.cast()?;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let ctx = factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            // As in the window: a target of the swap chain's format, mid-frame.
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 192.0,
                dpiY: 192.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                ..Default::default()
            };
            ctx.SetTarget(&ctx.CreateBitmap(D2D_SIZE_U { width: 64, height: 64 }, None, 0, &props)?);
            ctx.BeginDraw();
            let photo: ID2D1Bitmap = ctx.CreateBitmapFromWicBitmap(&picture().expect("a wallpaper"), None)?.cast()?;
            blurred(&ctx, &photo, 10.0, 1.7).map(|_| ())
        }
    }
}
