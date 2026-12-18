//! Album art: decoded to a small thumbnail, and its prevailing vivid colour.

use std::sync::Arc;

use windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties as Props;
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::IStream;
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;

use super::wait;
use crate::sys::Icon;

const THUMB: u32 = 96;

pub(super) fn decode(wic: &IWICImagingFactory, props: &Props) -> Option<Arc<Icon>> {
    let stream = wait(props.Thumbnail().ok()?.OpenReadAsync())?;
    unsafe {
        let stream: IStream = CreateStreamOverRandomAccessStream(&stream).ok()?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        let (w, h) = fit(w, h, THUMB)?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant).ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut pixels = vec![0; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut pixels).ok()?;
        Some(Arc::new(Icon { width: w, height: h, pixels }))
    }
}

fn fit(w: u32, h: u32, max: u32) -> Option<(u32, u32)> {
    if w == 0 || h == 0 {
        return None;
    }
    let long = w.max(h) as u64;
    let scale = |v: u32| ((v as u64 * max as u64 + long / 2) / long).max(1) as u32;
    Some((scale(w), scale(h)))
}

pub(super) fn tint(pixels: &[u8], w: u32, h: u32) -> Option<[u8; 3]> {
    const GRID: usize = 16;
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 || pixels.len() < w * h * 4 {
        return None;
    }
    let mut cells = [[0u32; 4]; GRID * GRID];
    for (i, px) in pixels.as_chunks::<4>().0.iter().take(w * h).enumerate() {
        let cell = &mut cells[i / w * GRID / h * GRID + i % w * GRID / w];
        for (sum, &c) in cell.iter_mut().zip(px) {
            *sum += u32::from(c);
        }
    }
    // Hue histogram weighted by saturation x value: greys and blacks count for nothing.
    let (mut buckets, mut count) = ([[0f32; 4]; 12], 0u32);
    for [b, g, r, a] in cells.into_iter().filter(|c| c[3] > 0) {
        count += 1;
        let [r, g, b] = [r, g, b].map(|c| c as f32 / a as f32);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let weight = max - min;
        if max < 0.2 || weight < 0.2 * max {
            continue;
        }
        let sector = if max == r {
            (g - b) / weight
        } else if max == g {
            2.0 + (b - r) / weight
        } else {
            4.0 + (r - g) / weight
        };
        let bucket = &mut buckets[((sector * 60.0).rem_euclid(360.0) / 30.0 + 0.5) as usize % 12];
        for (sum, c) in bucket.iter_mut().zip([weight, weight * r, weight * g, weight * b]) {
            *sum += c;
        }
    }
    let [weight, r, g, b] = buckets.into_iter().max_by(|x, y| x[0].total_cmp(&y[0]))?;
    if weight <= 0.0 || weight < 0.03 * count as f32 {
        return None;
    }
    let [r, g, b] = [r, g, b].map(|c| c / weight);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    // Same hue, made bright enough to read on dark glass.
    let (v, s) = (max.max(0.8), ((max - min) / max).clamp(0.35, 0.85));
    Some([r, g, b].map(|c| (255.0 * v * (1.0 - s * (max - c) / (max - min))).round() as u8))
}

#[cfg(test)]
mod tests {
    use super::{fit, tint};

    #[test]
    fn fit_keeps_aspect() {
        assert_eq!(fit(300, 300, 96), Some((96, 96)));
        assert_eq!(fit(1280, 720, 96), Some((96, 54)));
        assert_eq!(fit(720, 1280, 96), Some((54, 96)));
        assert_eq!(fit(48, 24, 96), Some((96, 48)));
        assert_eq!(fit(10_000, 1, 96), Some((96, 1)));
        assert_eq!(fit(u32::MAX, u32::MAX, 96), Some((96, 96)));
        assert_eq!(fit(0, 10, 96), None);
    }

    fn art(w: u32, h: u32, color: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = color(x, y);
                out.extend([b, g, r, 255]);
            }
        }
        out
    }

    fn sv([r, g, b]: [u8; 3]) -> (f32, f32) {
        let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
        ((max - min) / max, max / 255.0)
    }

    #[test]
    fn tint_is_the_prevailing_vivid_colour() {
        let [r, g, b] = tint(&art(96, 96, |_, _| [255, 0, 0]), 96, 96).unwrap();
        assert!(r > 230 && g < 60 && g == b, "{r} {g} {b}");
        assert_eq!(tint(&art(96, 96, |x, y| [((x + y) * 255 / 190) as u8; 3]), 96, 96), None);
        let frame = art(96, 54, |x, y| if x < 6 && y < 6 { [230, 20, 20] } else { [20, 60, 220] });
        let [r, g, b] = tint(&frame, 96, 54).unwrap();
        assert!(b > 200 && r < 100 && g < 100, "{r} {g} {b}");
        let mix = art(96, 96, |x, _| {
            if x < 48 {
                [30, 60, 200]
            } else if x < 80 {
                [230, 200, 30]
            } else {
                [128; 3]
            }
        });
        let [r, _, b] = tint(&mix, 96, 96).unwrap();
        assert!(b > r, "{r} {b}");
        assert_eq!(tint(&art(96, 96, |x, y| if x < 3 && y < 3 { [255, 0, 0] } else { [128; 3] }), 96, 96), None);
        for color in [[20, 30, 70], [200, 150, 150], [255, 0, 255]] {
            let t = tint(&art(32, 32, |_, _| color), 32, 32).unwrap();
            let (s, v) = sv(t);
            assert!(v >= 0.8 - 1e-3 && (0.35 - 0.01..=0.85 + 0.01).contains(&s), "{color:?} -> {t:?}: s {s} v {v}");
        }
        assert!(tint(&art(3, 2, |_, _| [0, 200, 0]), 3, 2).is_some_and(|[r, g, b]| g > r && g > b));
        let ghost: Vec<u8> = [0u8, 0, 100, 128].repeat(16 * 16);
        assert_eq!(tint(&ghost, 16, 16), Some([204, 31, 31]));
        assert_eq!(tint(&[0; 16 * 16 * 4], 16, 16), None);
        assert_eq!(tint(&[], 0, 0), None);
        assert_eq!(tint(&[255; 8], 4, 4), None);
    }
}
