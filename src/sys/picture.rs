//! A picture the user imported (the Start button's): raster files through WIC, SVG through Direct2D.

use std::mem::size_of;
use std::sync::Mutex;
use std::time::SystemTime;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1_SVG_ATTRIBUTE_POD_TYPE_LENGTH,
    D2D1_SVG_ATTRIBUTE_POD_TYPE_VIEWBOX, D2D1_SVG_LENGTH, D2D1_SVG_LENGTH_UNITS_NUMBER, D2D1_SVG_LENGTH_UNITS_PERCENTAGE, D2D1_SVG_VIEWBOX,
    D2D1CreateFactory, ID2D1DeviceContext5, ID2D1Factory1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode, IWICImagingFactory, WICBitmapCacheOnLoad,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface, w};

use super::Icon;

pub fn stamp(path: &str) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

pub fn picture(path: &str, px: u32) -> Option<Icon> {
    type Entry = ((String, SystemTime, u32), Option<Icon>);
    static CACHE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
    let key = (path.to_owned(), stamp(path)?, px);
    if let Some(hit) = CACHE.lock().ok()?.iter().find(|(k, _)| *k == key).map(|(_, i)| i.clone()) {
        return hit;
    }
    let svg = path.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    let icon = if svg { vector(path, px) } else { raster(path, px) };
    if let Ok(mut cache) = CACHE.lock() {
        if cache.len() >= 4 {
            cache.remove(0);
        }
        cache.push((key, icon.clone()));
    }
    icon
}

fn raster(path: &str, px: u32) -> Option<Icon> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let size = |f: &IWICBitmapFrameDecode| {
            let (mut w, mut h) = (0, 0);
            f.GetSize(&mut w, &mut h).ok().map(|()| (w, h))
        };
        let frames = decoder.GetFrameCount().ok()?;
        let frame = (0..frames).filter_map(|i| decoder.GetFrame(i).ok()).max_by_key(|f| size(f).map_or(0, |(w, h)| w as u64 * h as u64))?;
        let (w, h) = size(&frame)?;
        if w == 0 || h == 0 {
            return None;
        }
        let k = px as f32 / w.max(h) as f32;
        let (fw, fh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, fw, fh, WICBitmapInterpolationModeFant).ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut pixels = vec![0; (fw * fh * 4) as usize];
        conv.CopyPixels(std::ptr::null(), fw * 4, &mut pixels).ok()?;
        Some(Icon { width: fw, height: fh, pixels })
    }
}

fn vector(path: &str, px: u32) -> Option<Icon> {
    let bytes = std::fs::read(path).ok()?;
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bitmap = wic.CreateBitmap(px, px, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).ok()?;
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let dc: ID2D1DeviceContext5 = factory.CreateWicBitmapRenderTarget(&bitmap, &props).ok()?.cast().ok()?;
        let stream = SHCreateMemStream(Some(&bytes))?;
        let doc = dc.CreateSvgDocument(&stream, D2D_SIZE_F { width: px as f32, height: px as f32 }).ok()?;
        // Fill the box: a viewBox (from width and height if missing), then 100% size.
        let root = doc.GetRoot().ok()?;
        let mut vb = D2D1_SVG_VIEWBOX::default();
        let has_box = root
            .GetAttributeValue2(
                w!("viewBox"),
                D2D1_SVG_ATTRIBUTE_POD_TYPE_VIEWBOX,
                (&raw mut vb).cast(),
                size_of::<D2D1_SVG_VIEWBOX>() as u32,
            )
            .is_ok()
            && vb.width > 0.0
            && vb.height > 0.0;
        if !has_box {
            let length = |name| {
                let mut l = D2D1_SVG_LENGTH::default();
                root.GetAttributeValue2(name, D2D1_SVG_ATTRIBUTE_POD_TYPE_LENGTH, (&raw mut l).cast(), size_of::<D2D1_SVG_LENGTH>() as u32)
                    .ok()
                    .map(|()| l)
            };
            if let (Some(w), Some(h)) = (length(w!("width")), length(w!("height")))
                && w.units == D2D1_SVG_LENGTH_UNITS_NUMBER
                && w.value > 0.0
                && h.value > 0.0
            {
                let vb = D2D1_SVG_VIEWBOX { x: 0.0, y: 0.0, width: w.value, height: h.value };
                root.SetAttributeValue2(
                    w!("viewBox"),
                    D2D1_SVG_ATTRIBUTE_POD_TYPE_VIEWBOX,
                    (&raw const vb).cast(),
                    size_of::<D2D1_SVG_VIEWBOX>() as u32,
                )
                .ok()?;
            }
        }
        let full = D2D1_SVG_LENGTH { value: 100.0, units: D2D1_SVG_LENGTH_UNITS_PERCENTAGE };
        for name in [w!("width"), w!("height")] {
            root.SetAttributeValue2(
                name,
                D2D1_SVG_ATTRIBUTE_POD_TYPE_LENGTH,
                (&raw const full).cast(),
                size_of::<D2D1_SVG_LENGTH>() as u32,
            )
            .ok()?;
        }
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        dc.DrawSvgDocument(&doc);
        dc.EndDraw(None, None).ok()?;
        let mut pixels = vec![0; (px * px * 4) as usize];
        bitmap.CopyPixels(std::ptr::null(), px * 4, &mut pixels).ok()?;
        Some(Icon { width: px, height: px, pixels })
    }
}
