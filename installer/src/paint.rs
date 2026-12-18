//! Draws the setup window with Direct2D and DirectWrite, in Windows 11's own colours for the current theme.

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, ERROR_SUCCESS, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Bitmap, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1HwndRenderTarget, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_METRICS, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetClientRect, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW};
use windows::core::{Interface, PCWSTR, Result, w};

use crate::text::text;

// The client width in DIPs; the height follows the texts.
pub const W: f32 = 460.0;
const PAD: f32 = 24.0;
const TOP: f32 = 28.0;
const LOGO: f32 = 64.0;
const CARD_PAD: f32 = 12.0;
const ICON: f32 = 16.0;
const BOX: f32 = 20.0;
const BUTTON: f32 = 32.0;
const FOOTER: f32 = 80.0;
const GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Hit {
    Startup,
    Install,
    Cancel,
}

#[derive(Default)]
pub struct Look {
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub startup: bool,
    pub busy: bool,
}

pub struct Paint {
    factory: ID2D1Factory1,
    title: IDWriteTextFormat,
    small: IDWriteTextFormat,
    label: IDWriteTextFormat,
    button: IDWriteTextFormat,
    info: IDWriteTextFormat,
    check: IDWriteTextFormat,
    tagline: IDWriteTextLayout,
    note: IDWriteTextLayout,
    version: Vec<u16>,
    tag_y: f32,
    card: D2D_RECT_F,
    check_y: f32,
    footer_y: f32,
    pub height: f32,
    pub dark: bool,
    accent: D2D1_COLOR_F,
    target: Option<Target>,
}

struct Target {
    rt: ID2D1HwndRenderTarget,
    dc: Option<ID2D1DeviceContext>,
    brush: ID2D1SolidColorBrush,
    logo: Option<ID2D1Bitmap>,
}

impl Paint {
    pub fn new() -> Result<Paint> {
        let t = text();
        unsafe {
            let factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = |family: PCWSTR, weight: DWRITE_FONT_WEIGHT, size: f32| {
                dw.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))
            };
            let centred = |f: IDWriteTextFormat| -> Result<IDWriteTextFormat> {
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                Ok(f)
            };
            let text_font = w!("Segoe UI Variable Text");
            let body = format(text_font, DWRITE_FONT_WEIGHT_NORMAL, 14.0)?;
            let small = format(text_font, DWRITE_FONT_WEIGHT_NORMAL, 12.0)?;
            let label = format(text_font, DWRITE_FONT_WEIGHT_NORMAL, 14.0)?;
            label.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let layout = |s: &str, f: &IDWriteTextFormat, width: f32| dw.CreateTextLayout(&wide(s), f, width, 400.0);
            let tagline = layout(t.tagline, &body, W - 2.0 * PAD)?;
            let note = layout(t.note, &small, W - 2.0 * PAD - 3.0 * CARD_PAD - ICON)?;

            let tag_y = TOP + LOGO + 20.0;
            let card_y = tag_y + height(&tagline) + 14.0;
            let card = rect(PAD, card_y, W - PAD, card_y + height(&note).max(ICON) + 2.0 * CARD_PAD);
            let check_y = card.bottom + 22.0;
            let footer_y = check_y + BOX + 26.0;
            let dark = dark();
            Ok(Paint {
                factory,
                title: format(w!("Segoe UI Variable Display"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 28.0)?,
                small,
                label,
                button: centred(format(text_font, DWRITE_FONT_WEIGHT_NORMAL, 14.0)?)?,
                info: centred(format(w!("Segoe Fluent Icons"), DWRITE_FONT_WEIGHT_NORMAL, ICON)?)?,
                check: centred(format(w!("Segoe Fluent Icons"), DWRITE_FONT_WEIGHT_NORMAL, 12.0)?)?,
                tagline,
                note,
                version: wide(&format!("Version {}", env!("CARGO_PKG_VERSION"))),
                tag_y,
                card,
                check_y,
                footer_y,
                height: footer_y + FOOTER,
                dark,
                accent: accent(dark),
                target: None,
            })
        }
    }

    pub fn retheme(&mut self) {
        self.dark = dark();
        self.accent = accent(self.dark);
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (install, cancel) = self.buttons();
        let startup = rect(PAD - 4.0, self.check_y - 6.0, W - PAD, self.check_y + BOX + 6.0);
        [(startup, Hit::Startup), (install, Hit::Install), (cancel, Hit::Cancel)]
            .into_iter()
            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map(|(_, hit)| hit)
    }

    fn buttons(&self) -> (D2D_RECT_F, D2D_RECT_F) {
        let (top, half) = (self.footer_y + (FOOTER - BUTTON) / 2.0, (W - 2.0 * PAD - GAP) / 2.0);
        (rect(PAD, top, PAD + half, top + BUTTON), rect(W - PAD - half, top, W - PAD, top + BUTTON))
    }

    pub fn set_dpi(&mut self, dpi: u32) {
        if let Some(t) = &self.target {
            unsafe { t.rt.SetDpi(dpi as f32, dpi as f32) };
        }
    }

    pub fn draw(&mut self, hwnd: HWND, dpi: u32, look: &Look) {
        if self.target.is_none() {
            self.target = self.target(hwnd, dpi).ok();
        }
        let Some(t) = &self.target else { return };
        let c = if self.dark { &DARK } else { &LIGHT };
        let (accent, t_) = (self.accent, text());
        let (rt, brush) = (&t.rt, &t.brush);
        let fill = |r: D2D_RECT_F, radius: f32, colour: D2D1_COLOR_F| unsafe {
            brush.SetColor(&colour);
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, brush);
        };
        let stroke = |r: D2D_RECT_F, radius: f32, colour: D2D1_COLOR_F| unsafe {
            brush.SetColor(&colour);
            let r = rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5);
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, brush, 1.0, None);
        };
        let write = |s: &[u16], f: &IDWriteTextFormat, r: D2D_RECT_F, colour: D2D1_COLOR_F| unsafe {
            brush.SetColor(&colour);
            rt.DrawText(s, f, &r, brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        };
        let place = |l: &IDWriteTextLayout, x: f32, y: f32, colour: D2D1_COLOR_F| unsafe {
            brush.SetColor(&colour);
            rt.DrawTextLayout(Vector2::new(x, y), l, brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        };
        let state = |hit: Hit| match (look.busy, look.pressed == Some(hit) && look.hover == Some(hit), look.hover == Some(hit)) {
            (true, ..) => State::Off,
            (_, true, _) => State::Down,
            (_, _, true) => State::Over,
            _ => State::Rest,
        };

        unsafe {
            let size = client(hwnd);
            if rt.GetPixelSize() != size {
                _ = rt.Resize(&size);
            }
            rt.BeginDraw();
            rt.Clear(Some(&c.top));
            fill(rect(0.0, self.footer_y, W, self.height + 1.0), 0.0, c.footer);
            fill(rect(0.0, self.footer_y, W, self.footer_y + 1.0), 0.0, c.divider);

            if let Some(logo) = &t.logo {
                let r = rect(PAD, TOP, PAD + LOGO, TOP + LOGO);
                match &t.dc {
                    Some(dc) => dc.DrawBitmap(logo, Some(&r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None),
                    None => rt.DrawBitmap(logo, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                }
            }
            let x = PAD + LOGO + 16.0;
            write(&wide("Atelier"), &self.title, rect(x, TOP + 2.0, W - PAD, TOP + 42.0), c.primary);
            write(&self.version, &self.small, rect(x, TOP + 44.0, W - PAD, TOP + 62.0), c.secondary);
            place(&self.tagline, PAD, self.tag_y, c.primary);

            fill(self.card, 6.0, c.card);
            stroke(self.card, 6.0, c.card_border);
            let (ix, iy) = (self.card.left + CARD_PAD, self.card.top + CARD_PAD);
            write(&wide("\u{E946}"), &self.info, rect(ix, iy, ix + ICON, iy + ICON), accent);
            place(&self.note, ix + ICON + CARD_PAD, iy, c.secondary);

            let b = rect(PAD, self.check_y, PAD + BOX, self.check_y + BOX);
            let s = state(Hit::Startup);
            if look.startup {
                fill(b, 4.0, if s == State::Off { c.accent_off } else { fade(accent, s) });
                write(&wide("\u{E73E}"), &self.check, b, if s == State::Off { c.on_accent_off } else { c.on_accent });
            } else {
                fill(b, 4.0, if s == State::Over || s == State::Down { c.box_over } else { c.box_rest });
                stroke(b, 4.0, if s == State::Off { c.disabled } else { c.box_border });
            }
            let ink = if look.busy { c.disabled } else { c.primary };
            write(&wide(t_.startup), &self.label, rect(PAD + BOX + 8.0, self.check_y - 4.0, W - PAD, self.check_y + BOX + 4.0), ink);

            let (install, cancel) = self.buttons();
            let s = state(Hit::Install);
            let words = if look.busy { t_.installing } else { t_.install };
            fill(install, 4.0, if s == State::Off { c.accent_off } else { fade(accent, s) });
            write(&wide(words), &self.button, install, if s == State::Off { c.on_accent_off } else { c.on_accent });
            let s = state(Hit::Cancel);
            let (face, ink) = match s {
                State::Off => (c.button_off, c.disabled),
                State::Down => (c.button_down, c.secondary),
                State::Over => (c.button_over, c.primary),
                State::Rest => (c.button, c.primary),
            };
            fill(cancel, 4.0, face);
            stroke(cancel, 4.0, c.button_border);
            write(&wide(t_.cancel), &self.button, cancel, ink);

            if rt.EndDraw(None, None).is_err_and(|e| e.code() == D2DERR_RECREATE_TARGET) {
                self.target = None;
            }
        }
    }

    fn target(&self, hwnd: HWND, dpi: u32) -> Result<Target> {
        let props = D2D1_RENDER_TARGET_PROPERTIES { dpiX: dpi as f32, dpiY: dpi as f32, ..Default::default() };
        let window = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd, pixelSize: client(hwnd), presentOptions: D2D1_PRESENT_OPTIONS_NONE };
        unsafe {
            let rt = self.factory.CreateHwndRenderTarget(&props, &window)?;
            let brush = rt.CreateSolidColorBrush(&rgba(0, 0, 0, 1.0), None)?;
            let logo = logo(&rt);
            Ok(Target { dc: rt.cast().ok(), rt, brush, logo })
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Rest,
    Over,
    Down,
    Off,
}

// Windows 11's accent fills: 90 % opacity on hover, 80 % when pressed.
fn fade(c: D2D1_COLOR_F, s: State) -> D2D1_COLOR_F {
    let a = match s {
        State::Over => 0.9,
        State::Down => 0.8,
        _ => 1.0,
    };
    D2D1_COLOR_F { a, ..c }
}

struct Colours {
    top: D2D1_COLOR_F,
    footer: D2D1_COLOR_F,
    divider: D2D1_COLOR_F,
    primary: D2D1_COLOR_F,
    secondary: D2D1_COLOR_F,
    disabled: D2D1_COLOR_F,
    card: D2D1_COLOR_F,
    card_border: D2D1_COLOR_F,
    button: D2D1_COLOR_F,
    button_over: D2D1_COLOR_F,
    button_down: D2D1_COLOR_F,
    button_off: D2D1_COLOR_F,
    button_border: D2D1_COLOR_F,
    box_rest: D2D1_COLOR_F,
    box_over: D2D1_COLOR_F,
    box_border: D2D1_COLOR_F,
    on_accent: D2D1_COLOR_F,
    accent_off: D2D1_COLOR_F,
    on_accent_off: D2D1_COLOR_F,
}

const DARK: Colours = Colours {
    top: rgba(0x2B, 0x2B, 0x2B, 1.0),
    footer: rgba(0x20, 0x20, 0x20, 1.0),
    divider: rgba(0x1A, 0x1A, 0x1A, 1.0),
    primary: rgba(255, 255, 255, 1.0),
    secondary: rgba(255, 255, 255, 0.786),
    disabled: rgba(255, 255, 255, 0.363),
    card: rgba(255, 255, 255, 0.051),
    card_border: rgba(0, 0, 0, 0.1),
    button: rgba(255, 255, 255, 0.061),
    button_over: rgba(255, 255, 255, 0.084),
    button_down: rgba(255, 255, 255, 0.033),
    button_off: rgba(255, 255, 255, 0.042),
    button_border: rgba(255, 255, 255, 0.093),
    box_rest: rgba(0, 0, 0, 0.1),
    box_over: rgba(255, 255, 255, 0.042),
    box_border: rgba(255, 255, 255, 0.544),
    on_accent: rgba(0, 0, 0, 1.0),
    accent_off: rgba(255, 255, 255, 0.158),
    on_accent_off: rgba(255, 255, 255, 0.53),
};

const LIGHT: Colours = Colours {
    top: rgba(0xFF, 0xFF, 0xFF, 1.0),
    footer: rgba(0xF3, 0xF3, 0xF3, 1.0),
    divider: rgba(0xE5, 0xE5, 0xE5, 1.0),
    primary: rgba(0, 0, 0, 0.896),
    secondary: rgba(0, 0, 0, 0.606),
    disabled: rgba(0, 0, 0, 0.361),
    card: rgba(0, 0, 0, 0.024),
    card_border: rgba(0, 0, 0, 0.058),
    button: rgba(255, 255, 255, 0.7),
    button_over: rgba(249, 249, 249, 0.5),
    button_down: rgba(249, 249, 249, 0.3),
    button_off: rgba(249, 249, 249, 0.3),
    button_border: rgba(0, 0, 0, 0.08),
    box_rest: rgba(0, 0, 0, 0.024),
    box_over: rgba(0, 0, 0, 0.058),
    box_border: rgba(0, 0, 0, 0.446),
    on_accent: rgba(255, 255, 255, 1.0),
    accent_off: rgba(0, 0, 0, 0.217),
    on_accent_off: rgba(255, 255, 255, 1.0),
};

// The caption in the window's colour: one surface.
pub fn caption(dark: bool) -> u32 {
    if dark { 0x002B_2B2B } else { 0x00FF_FFFF }
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn height(layout: &IDWriteTextLayout) -> f32 {
    let mut m = DWRITE_TEXT_METRICS::default();
    unsafe { layout.GetMetrics(&mut m) }.map_or(20.0, |()| m.height)
}

fn client(hwnd: HWND) -> D2D_SIZE_U {
    let mut r = RECT::default();
    unsafe { _ = GetClientRect(hwnd, &mut r) };
    D2D_SIZE_U { width: r.right.max(1) as u32, height: r.bottom.max(1) as u32 }
}

fn dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    read == ERROR_SUCCESS && light == 0
}

// AccentPalette holds 8 RGBA colours, lightest first: Windows 11 fills with AccentLight2 on dark, AccentDark1 on light.
fn accent(dark: bool) -> D2D1_COLOR_F {
    let (mut palette, mut size) = ([0u8; 32], 32u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
            w!("AccentPalette"),
            RRF_RT_REG_BINARY,
            None,
            Some(palette.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let i = if dark { 4 } else { 16 };
    match (read == ERROR_SUCCESS && size >= 32, dark) {
        (true, _) => rgba(palette[i], palette[i + 1], palette[i + 2], 1.0),
        (false, true) => rgba(0x4C, 0xC2, 0xFF, 1.0),
        (false, false) => rgba(0x00, 0x67, 0xC0, 1.0),
    }
}

// The icon's 256 px image, scaled by Direct2D: crisp at any DPI.
fn logo(rt: &ID2D1RenderTarget) -> Option<ID2D1Bitmap> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let icon = HICON(LoadImageW(Some(instance.into()), PCWSTR(1 as _), IMAGE_ICON, 256, 256, LR_DEFAULTCOLOR).ok()?.0);
        let wic: Option<IWICImagingFactory> = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
        let source = wic.as_ref().and_then(|f| f.CreateBitmapFromHICON(icon).ok());
        _ = DestroyIcon(icon);
        let converter = wic?.CreateFormatConverter().ok()?;
        converter
            .Initialize(&source?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        rt.CreateBitmapFromWicBitmap(&converter, None).ok()
    }
}
