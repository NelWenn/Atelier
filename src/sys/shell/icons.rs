//! Icons drawn by Windows at the exact size (shell items, folder looks, the Recycle Bin), and recoloured.

use std::ffi::c_void;
use std::sync::Mutex;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetDIBits, GetObjectW, ReleaseDC, SelectObject,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHDefExtractIconW, SHGSI_ICONLOCATION, SHGetStockIconInfo, SHSTOCKICONID, SHSTOCKICONINFO, SIID_RECYCLER,
    SIID_RECYCLERFULL, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx, HICON};
use windows::core::{HSTRING, Owned, Result};

use crate::sys::Icon;

// Icon resource IDs in imageres.dll; older keys map to the nearest look.
fn imageres_id(key: &str) -> i32 {
    match key {
        "documents" => 112,
        "downloads" => 184,
        "pictures" => 113,
        "music" => 108,
        "videos" => 189,
        "desktop" => 183,
        "onedrive" => 1040,
        "objects3d" => 198,
        "contacts" | "public" => 178,
        "searches" => 1025,
        "zip" => 174,
        "fonts" => 129,
        "network" => 73,
        "history" => 5353,
        "done" => 166,
        "stack" | "libraries" => 5382,
        "explorer" => 5325,
        "favorites" | "star" | "links" => 1024,
        "user" => 1029,
        "gallery" => 1003,
        "computer" => 109,
        "drive" | "usb" => 32,
        "cloud" => 1043,
        "work" => 1306,
        "console" | "code" => 5323,
        "private" => 1304,
        _ => FOLDER_ID,
    }
}

const FOLDER_ID: i32 = 1023;

pub fn known_icon(key: &str, px: u32) -> Option<Icon> {
    static CACHE: Mutex<Vec<((String, u32), Option<Icon>)>> = Mutex::new(Vec::new());
    if let Some(hit) = CACHE.lock().ok()?.iter().find(|((k, p), _)| k == key && *p == px).map(|(_, i)| i.clone()) {
        return hit;
    }
    let dll = system_file("imageres.dll");
    let icon = extract(&dll, -imageres_id(key), px).or_else(|| extract(&dll, -FOLDER_ID, px));
    if let Ok(mut cache) = CACHE.lock() {
        cache.push(((key.to_owned(), px), icon.clone()));
    }
    icon
}

fn system_file(name: &str) -> HSTRING {
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    HSTRING::from(format!("{}\\{name}", String::from_utf16_lossy(&buf[..n.min(buf.len())])))
}

fn extract(file: &HSTRING, index: i32, px: u32) -> Option<Icon> {
    let mut hicon = HICON::default();
    unsafe { SHDefExtractIconW(file, index, 0, Some(&mut hicon), None, px) }.ok().ok()?;
    if hicon.is_invalid() {
        return None;
    }
    let icon = icon_pixels(hicon, px);
    unsafe { _ = DestroyIcon(hicon) };
    icon
}

fn stock_icon(id: SHSTOCKICONID, px: u32) -> Option<Icon> {
    let mut info = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
    unsafe { SHGetStockIconInfo(id, SHGSI_ICONLOCATION, &mut info) }.ok()?;
    let len = info.szPath.iter().position(|&c| c == 0).unwrap_or(info.szPath.len());
    extract(&HSTRING::from_wide(&info.szPath[..len]), info.iIcon, px)
}

pub fn recycle_bin_icons(px: u32) -> Option<(Icon, Icon)> {
    Some((stock_icon(SIID_RECYCLER, px)?, stock_icon(SIID_RECYCLERFULL, px)?))
}

pub fn icon_pixels(hicon: HICON, px: u32) -> Option<Icon> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: px as i32,
            biHeight: -(px as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, dib.into());
        // Drawn onto transparent black: the colours come out premultiplied.
        let drawn = DrawIconEx(dc, 0, 0, hicon, px as i32, px as i32, 0, None, DI_NORMAL).is_ok();
        let mut pixels = if drawn && !bits.is_null() {
            std::slice::from_raw_parts(bits as *const u8, (px * px * 4) as usize).to_vec()
        } else {
            Vec::new()
        };
        SelectObject(dc, old);
        _ = DeleteObject(dib.into());
        _ = DeleteDC(dc);
        if pixels.is_empty() {
            return None;
        }
        // An old icon without alpha: opaque wherever it drew.
        if pixels.chunks_exact(4).all(|p| p[3] == 0) {
            for p in pixels.chunks_exact_mut(4) {
                if p[0] | p[1] | p[2] != 0 {
                    p[3] = 255;
                }
            }
        }
        Some(Icon { width: px, height: px, pixels })
    }
}

pub fn shell_icon(item: Result<IShellItemImageFactory>, px: u32) -> Option<Icon> {
    let size = SIZE { cx: px as i32, cy: px as i32 };
    let hbm = unsafe { Owned::new(item.ok()?.GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?) };
    let mut bm = BITMAP::default();
    let got = unsafe { GetObjectW((*hbm).into(), size_of::<BITMAP>() as i32, Some((&raw mut bm).cast())) };
    let (w, h) = (bm.bmWidth, bm.bmHeight.saturating_abs());
    if got == 0 || w <= 0 || h <= 0 {
        return None;
    }
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    let dc = unsafe { GetDC(None) };
    let lines = unsafe { GetDIBits(dc, *hbm, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut bmi, DIB_RGB_COLORS) };
    unsafe { ReleaseDC(None, dc) };
    if lines != h {
        return None;
    }
    fix_alpha(&mut pixels);
    Some(Icon { width: w as u32, height: h as u32, pixels })
}

// To premultiplied BGRA: all-zero alpha means opaque, a colour above its alpha means straight alpha.
fn fix_alpha(bgra: &mut [u8]) {
    let (px, _) = bgra.as_chunks_mut::<4>();
    if px.iter().all(|p| p[3] == 0) {
        px.iter_mut().for_each(|p| p[3] = 255);
    } else if px.iter().any(|p| p[..3].iter().any(|&c| c > p[3])) {
        for p in px {
            let a = u16::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
}

// Recolours the main hue, keeping the shading; "gray" desaturates, "auto" leaves it as is.
pub fn tint_icon(icon: &Icon, colour: &str) -> Icon {
    let (hue, keep) = match colour {
        "blue" => (210.0, 1.0),
        "orange" => (26.0, 1.0),
        "green" => (138.0, 0.85),
        "purple" => (270.0, 0.85),
        "pink" => (332.0, 0.9),
        "yellow" => (48.0, 1.0),
        "gray" => (0.0, 0.0),
        _ => return icon.clone(),
    };
    let mut out = icon.clone();
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    for p in icon.pixels.chunks_exact(4) {
        let (h, s, _, a) = hsl(p);
        let w = s * a;
        sx += w * h.to_radians().cos();
        sy += w * h.to_radians().sin();
    }
    let grey = sx.hypot(sy) < 1.0;
    let main = sy.atan2(sx).to_degrees();
    for p in out.pixels.chunks_exact_mut(4) {
        let (h, s, l, a) = hsl(p);
        if a <= 0.0 {
            continue;
        }
        let off = (h - main + 540.0) % 360.0 - 180.0;
        let (h, s) = match () {
            _ if grey && keep > 0.0 => (hue, 0.45 * l.min(1.0 - l) * 2.0),
            _ if s < 0.12 || off.abs() > 45.0 => continue,
            _ if keep == 0.0 => (h, s * 0.08),
            _ => (hue + off, s * keep),
        };
        let [r, g, b] = rgb(h, s, l);
        p[0] = (b * a * 255.0).round() as u8;
        p[1] = (g * a * 255.0).round() as u8;
        p[2] = (r * a * 255.0).round() as u8;
    }
    out
}

fn hsl(p: &[u8]) -> (f32, f32, f32, f32) {
    let a = p[3] as f32 / 255.0;
    if a <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let (r, g, b) = ((p[2] as f32 / 255.0 / a).min(1.0), (p[1] as f32 / 255.0 / a).min(1.0), (p[0] as f32 / 255.0 / a).min(1.0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l, a);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s.min(1.0), l, a)
}

fn rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s.clamp(0.0, 1.0);
    let h = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [(r + m).clamp(0.0, 1.0), (g + m).clamp(0.0, 1.0), (b + m).clamp(0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_fixup() {
        let mut opaque = [10, 20, 30, 0, 40, 50, 60, 0];
        fix_alpha(&mut opaque);
        assert_eq!(opaque, [10, 20, 30, 255, 40, 50, 60, 255]);

        let mut straight = [255, 255, 255, 128, 9, 9, 9, 0, 1, 2, 3, 255];
        fix_alpha(&mut straight);
        assert_eq!(straight, [128, 128, 128, 128, 0, 0, 0, 0, 1, 2, 3, 255]);

        let mut premul = [100, 50, 128, 128, 0, 0, 0, 0];
        fix_alpha(&mut premul);
        assert_eq!(premul, [100, 50, 128, 128, 0, 0, 0, 0]);

        fix_alpha(&mut []);
    }
}
