//! The painter: the bar drawn with Direct2D in scene DIPs.

mod apps;
mod center;
mod clock;
mod controls;
mod draw;
mod folders;
mod gadgets;
mod glass;
mod hits;
mod live;
mod media;
mod model;
mod pomodoro;
mod popups;
mod sound;
mod start;
mod styles;
pub(in crate::bar) mod svg;
mod usage;
mod weather;

pub(in crate::bar) use center::CenterLook;
use draw::*;
use gadgets::*;
pub use hits::*;
pub use live::*;
pub use model::*;
pub use popups::*;
pub use styles::*;
pub use usage::*;
pub use weather::*;

use super::menu::{self, Glyph, Item, Menu};
use super::peek::{self, Peek};
use super::scene::{Elem, Key, PAD, Scene, Spot};
use super::shelf::{self, Shelf};
use crate::motion::{Spring, Value};
use crate::sys::Icon;
use crate::sys::config::{Config, Edge, Swatch, Widget, accent_of, options_of};
use crate::sys::i18n::{english, t};
use crate::sys::media::NowPlaying;
use crate::sys::status::{Battery, Link, Traffic};
use crate::sys::weather::Weather;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{PCWSTR, Result, w};

pub const BAR_H: f32 = 62.0;

pub const BAR_RADIUS: f32 = 18.0;

const MID: f32 = BAR_H / 2.0;

const ISLAND_H: f32 = 50.0;

pub const BTN: f32 = 44.0;

const INNER_Y: f32 = PAD + 3.0;

pub const START_W: f32 = 50.0;

pub const MUSIC_COMPACT: f32 = 44.0;

pub const MUSIC_FULL: f32 = 300.0;

pub const SOUND_COMPACT: f32 = 44.0;

pub const SOUND_FULL: f32 = 206.0;

pub const CLOCK_W: f32 = 126.0;

pub const CLOCK_W_NO_SECONDS: f32 = 104.0;

pub const CLOCK_V: f32 = 62.0;

pub const CLOCK_V_SECONDS: f32 = 80.0;

pub const USAGE_W: f32 = 44.0;

pub const CONTROLS_W: f32 = 80.0;

pub const SEP_W: f32 = 5.0;

pub const ADD_W: f32 = 32.0;

const THUMB: f32 = 13.0;

const APP_ICON: f32 = 28.0;

const ART: f32 = 36.0;

const ART_RADIUS: f32 = 0.22;

pub const TINT: D2D1_COLOR_F = rgba(0.0706, 0.0471, 0.0706, 0.2);

pub const POPUP_TINT: D2D1_COLOR_F = rgba(0.094, 0.063, 0.086, 0.62);

const WHITE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 1.0);

const MUTED: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.8);

const SECONDARY: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.6);

const LABEL: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.82);

const ISLAND_FILL: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.06);

const ISLAND_STROKE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.12);

const ISLAND_SHINE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.08);

const HOVER: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.10);

const ACTIVE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.13);

const DOT: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.62);

const SEP: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.16);

const TRACK: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.2);

pub const ACCENT: D2D1_COLOR_F = rgba(1.0, 0.541, 0.361, 1.0);

const GREEN: D2D1_COLOR_F = rgba(0.290, 0.871, 0.502, 1.0);

const BLUE: D2D1_COLOR_F = rgba(0.498, 0.698, 1.0, 1.0);

const fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn with_alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * a, ..c }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn center(r: &D2D_RECT_F) -> Vector2 {
    Vector2::new((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
}

pub fn inward(edge: Edge) -> (f32, f32) {
    match edge {
        Edge::Bottom => (0.0, -1.0),
        Edge::Top => (0.0, 1.0),
        Edge::Left => (1.0, 0.0),
        Edge::Right => (-1.0, 0.0),
    }
}

fn swapped(m: &Model, r: D2D_RECT_F) -> D2D_RECT_F {
    if m.edge.vertical() { D2D_RECT_F { left: r.top, top: r.left, right: r.bottom, bottom: r.right } } else { r }
}

fn upright(m: &Model, x: f32) -> Matrix3x2 {
    if m.edge.vertical() { Matrix3x2::translation(MID - x, x - MID) } else { Matrix3x2::identity() }
}

fn isle(m: &Model, x: f32, w: f32) -> D2D_RECT_F {
    let (top, h) = if m.edge.vertical() { (PAD, ISLAND_H) } else { m.styles.look.band() };
    rect(x, top, w, h)
}

fn anchor(s: &Spot, key: &Key, m: &Model) -> f32 {
    match key {
        Key::Start => s.x + START_W / 2.0,
        Key::Music => block(s, 0.0, m.styles.music_head()) + m.styles.music_head() / 2.0,
        Key::Sound => block(s, 0.0, BTN) + BTN / 2.0,
        Key::App(_) | Key::Folder(_) | Key::Trash => s.x + BTN / 2.0,
        _ => s.x + s.w / 2.0,
    }
}

fn reveal(open: f32) -> f32 {
    let t = ((open - 0.3) / 0.7).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const MUSIC_NOTE: &str = "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0a2.5 2.5 0 1 1 5 0zM19 16a2.5 2.5 0 1 1-5 0a2.5 2.5 0 1 1 5 0z";

const BACKWARD: &str = "M11.4 6.3v11.4a.8.8 0 0 1-1.25.66L2.7 12.66a.8.8 0 0 1 0-1.32l7.45-5.7a.8.8 0 0 1 1.25.66zM21.4 6.3v11.4a.8.8 0 0 1-1.25.66l-7.45-5.7a.8.8 0 0 1 0-1.32l7.45-5.7a.8.8 0 0 1 1.25.66z";

const FORWARD: &str = "M12.6 6.3v11.4a.8.8 0 0 0 1.25.66l7.45-5.7a.8.8 0 0 0 0-1.32l-7.45-5.7a.8.8 0 0 0-1.25.66zM2.6 6.3v11.4a.8.8 0 0 0 1.25.66l7.45-5.7a.8.8 0 0 0 0-1.32L3.85 5.64a.8.8 0 0 0-1.25.66z";

const PLAY: &str = "M7.5 4.9v14.2a1 1 0 0 0 1.52.85l11.2-7.1a1 1 0 0 0 0-1.7L9.02 4.05A1 1 0 0 0 7.5 4.9z";

const PAUSE: &str = "M6.6 4.5h3a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-13a1 1 0 0 1 1-1zM14.4 4.5h3a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-13a1 1 0 0 1 1-1z";

const SPEAKER: &str = "M4 9.5h3l4.5-3.5v12L7 14.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11";

const SPEAKER_MUTED: &str = "M4 9.5h3l4.5-3.5v12L7 14.5H4zM16 9.5l5 5M21 9.5l-5 5";

const CHEVRON_UP: &str = "M7 14l5-5 5 5";

const SLIDERS: &str = "M4 7h9M18 7h2M4 17h2M11 17h9M16 5a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM8 15a2 2 0 1 0 0 4a2 2 0 1 0 0-4z";

fn block(s: &Spot, off: f32, bw: f32) -> f32 {
    if s.row == 0 { s.x + s.w - off - bw } else { s.x + off }
}

struct Fonts {
    title: IDWriteTextFormat,
    body: IDWriteTextFormat,
    small: IDWriteTextFormat,
    clock: IDWriteTextFormat,
    value: IDWriteTextFormat,
    device: IDWriteTextFormat,
    big: IDWriteTextFormat,
    tiny: IDWriteTextFormat,
    letter: IDWriteTextFormat,
    menu: IDWriteTextFormat,
    header: IDWriteTextFormat,
    field: IDWriteTextFormat,
    huge: IDWriteTextFormat,
    query: IDWriteTextFormat,
}

pub(in crate::bar) enum Ink {
    Fill,
    Stroke(f32),
}

pub struct Painter {
    factory: ID2D1Factory1,
    dw: IDWriteFactory,
    fonts: Fonts,
    stroke: ID2D1StrokeStyle,
    dash: Option<ID2D1StrokeStyle>,
    geos: HashMap<&'static str, ID2D1PathGeometry>,
    icons: HashMap<String, (*const Icon, ID2D1Bitmap)>,
    art: Option<(*const Icon, ID2D1Bitmap)>,
    base: Matrix3x2,
    window: Matrix3x2,
    /// Where the companion sits: left, top, size in the window's DIPs, and its opacity.
    pub companion: Option<(f32, f32, f32, f32)>,
    pub accent: D2D1_COLOR_F,
    pub accent2: Option<D2D1_COLOR_F>,
    islands: bool,
    grads: Vec<([u8; 8], ID2D1LinearGradientBrush)>,
    spot: Option<([u8; 8], ID2D1RadialGradientBrush)>,
    sheen: Option<ID2D1LinearGradientBrush>,
}

impl Painter {
    pub fn new(factory: ID2D1Factory1) -> Result<Painter> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let locale = crate::sys::i18n::locale();
            let make = |family: PCWSTR, size: f32, weight: DWRITE_FONT_WEIGHT, ellipsis: bool| -> Result<IDWriteTextFormat> {
                let f = dw.CreateTextFormat(
                    family,
                    None::<&IDWriteFontCollection>,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if ellipsis {
                    let sign = dw.CreateEllipsisTrimmingSign(&f)?;
                    let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                    f.SetTrimming(&trim, &sign)?;
                }
                Ok(f)
            };
            let (text, display) = (w!("Segoe UI Variable Text"), w!("Segoe UI Variable Display"));
            let fonts = Fonts {
                title: make(text, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, true)?,
                body: make(text, 12.0, DWRITE_FONT_WEIGHT_NORMAL, true)?,
                small: make(text, 11.5, DWRITE_FONT_WEIGHT_NORMAL, true)?,
                clock: make(display, 18.0, DWRITE_FONT_WEIGHT_BOLD, false)?,
                value: make(text, 11.0, DWRITE_FONT_WEIGHT_NORMAL, false)?,
                device: make(text, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, true)?,
                big: make(display, 15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?,
                tiny: make(text, 9.5, DWRITE_FONT_WEIGHT_NORMAL, true)?,
                letter: make(display, 14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?,
                menu: make(text, 13.0, DWRITE_FONT_WEIGHT_NORMAL, true)?,
                header: make(text, 11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, true)?,
                field: make(text, 14.0, DWRITE_FONT_WEIGHT_NORMAL, true)?,
                huge: make(display, 36.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?,
                query: make(display, 22.0, DWRITE_FONT_WEIGHT_NORMAL, false)?,
            };
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            let stroke = ID2D1Factory::CreateStrokeStyle(&factory, &props, None)?;
            Ok(Painter {
                factory,
                dw,
                fonts,
                stroke,
                dash: None,
                geos: HashMap::new(),
                icons: HashMap::new(),
                art: None,
                base: Matrix3x2::identity(),
                window: Matrix3x2::identity(),
                companion: None,
                accent: ACCENT,
                accent2: None,
                islands: true,
                grads: Vec::new(),
                spot: None,
                sheen: None,
            })
        }
    }

    pub fn paint(&mut self, ctx: &ID2D1DeviceContext, scene: &Scene, spots: &[Spot], m: &Model) {
        unsafe {
            let mut window = Matrix3x2::identity();
            ctx.GetTransform(&mut window);
            if m.only.is_none() {
                self.companion = None;
            }
            self.window = window;
            let at = if m.edge.vertical() { Matrix3x2::translation(m.top, m.origin) } else { Matrix3x2::translation(m.origin, m.top) };
            self.base = Matrix3x2::scale(m.zoom, m.zoom) * at * window;
            ctx.SetTransform(&self.base);
            // ClearType needs an opaque target.
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let Ok(brush) = ctx.CreateSolidColorBrush(&WHITE, None) else { return };
            self.islands = m.styles.look.islands;
            self.gloss(ctx, m.bar, m.styles.look.body(), m.edge.vertical(), m.styles.look.radius, m.styles.look.presence);
            self.border(ctx, &brush, m);
            let outside = |x: f32, w: f32| m.only.is_some_and(|(a, b)| x + w < a || x > b);
            let half = scene.clock.get();
            let clock_floats = m.float.is_some_and(|(keys, ..)| keys.contains(&Key::Clock));
            if !outside(-half, 2.0 * half) && !clock_floats {
                self.turned(ctx, m, 0.0, m.tilt(&Key::Clock), |p| p.clock(ctx, &brush, half, m));
            }
            let mut dragged = None;
            let mut floating = Vec::new();
            for s in spots {
                if outside(s.x, s.w) {
                    continue;
                }
                let e = scene.elem(s);
                if let Some((k, x, lift)) = m.drag
                    && *k == e.key
                {
                    dragged = Some((Spot { x: x - BTN / 2.0, ..*s }, e, lift));
                    continue;
                }
                if let Some((keys, ..)) = m.float
                    && !e.gone
                    && keys.contains(&e.key)
                {
                    floating.push((*s, e));
                    continue;
                }
                self.turned(ctx, m, s.x + s.w / 2.0, m.tilt(&e.key), |p| p.element(ctx, &brush, s, e, m));
            }
            if let Some((_, dx, lift)) = m.float
                && (!floating.is_empty() || clock_floats)
            {
                let clock = if clock_floats { (-half, half) } else { (f32::MAX, f32::MIN) };
                let left = floating.iter().map(|(s, _)| s.x).fold(clock.0, f32::min);
                let right = floating.iter().map(|(s, e)| s.x + e.w.target()).fold(clock.1, f32::max);
                let saved = self.base;
                let k = 1.0 + 0.05 * lift;
                let (ix, iy) = inward(m.edge);
                let (c, shift) = match m.edge.vertical() {
                    true => (Vector2::new(MID, (left + right) / 2.0), Matrix3x2::translation(4.0 * lift * ix, dx)),
                    false => (Vector2::new((left + right) / 2.0, MID), Matrix3x2::translation(dx, 4.0 * lift * iy)),
                };
                self.base = Matrix3x2::scale_around(k, k, c) * shift * self.base;
                ctx.SetTransform(&self.base);
                if clock_floats {
                    self.clock(ctx, &brush, half, m);
                }
                for (s, e) in floating {
                    let whole = Elem {
                        key: e.key.clone(),
                        w: Value::dip(e.w.target(), Spring::LAYOUT),
                        gap: e.gap,
                        dx: e.dx,
                        show: Value::new(1.0, Spring::FADE),
                        gone: false,
                    };
                    self.element(ctx, &brush, &Spot { w: e.w.target(), ..s }, &whole, m);
                }
                self.base = saved;
                ctx.SetTransform(&self.base);
            }
            if let Some((s, e, lift)) = dragged {
                let saved = self.base;
                let k = 1.0 + 0.14 * lift;
                let c = Vector2::new(s.x + BTN / 2.0, INNER_Y + BTN / 2.0);
                let (ix, iy) = inward(m.edge);
                self.base = Matrix3x2::scale_around(k, k, c)
                    * Matrix3x2::translation(5.0 * lift * ix, 5.0 * lift * iy)
                    * upright(m, c.x)
                    * self.base;
                ctx.SetTransform(&self.base);
                match &e.key {
                    Key::App(key) => self.app(ctx, &brush, s.x, e, key, m, Some(lift)),
                    Key::Folder(lnk) => self.folder(ctx, &brush, &s, e, lnk, m),
                    _ => {}
                }
                self.base = saved;
                ctx.SetTransform(&self.base);
            }
            ctx.SetTransform(&window);
        }
    }

    fn turned(&mut self, ctx: &ID2D1DeviceContext, m: &Model, along: f32, degrees: f32, draw: impl FnOnce(&mut Self)) {
        if degrees.abs() < 0.01 {
            return draw(self);
        }
        let saved = self.base;
        let c = if m.edge.vertical() { Vector2::new(MID, along) } else { Vector2::new(along, MID) };
        self.base = Matrix3x2::rotation_around(degrees, c) * self.base;
        unsafe { ctx.SetTransform(&self.base) };
        draw(self);
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
    }

    fn element(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let saved = self.base;
        if !matches!(e.key, Key::Controls | Key::Sep(..)) {
            self.base = upright(m, anchor(s, &e.key, m)) * self.base;
            unsafe { ctx.SetTransform(&self.base) };
        }
        unsafe {
            match &e.key {
                Key::Start => self.start(ctx, brush, s, e, m),
                Key::Music => self.music(ctx, brush, s, e, m),
                Key::App(k) => self.app(ctx, brush, s.x, e, k, m, None),
                Key::Usage => self.usage(ctx, brush, s, e, m),
                Key::Sound => self.sound(ctx, brush, s, e, m),
                Key::Controls => self.controls(ctx, brush, s, e, m),
                Key::Folder(lnk) => self.folder(ctx, brush, s, e, lnk, m),
                Key::Trash => self.trash(ctx, brush, s, e, m),
                Key::AddFolder => self.add_tile(ctx, brush, s, e, m),
                Key::Battery
                | Key::Network
                | Key::Disk
                | Key::Timer
                | Key::WorldClock
                | Key::Keyboard
                | Key::Notifications
                | Key::Weather
                | Key::Search => self.gadget(ctx, brush, s, e, m),
                Key::Sep(_) => {
                    let band = if m.edge.vertical() { ISLAND_H } else { m.styles.look.band().1 };
                    let h = (band * 0.48).round();
                    let a = if m.styles.look.border == Border::Strong { 1.8 } else { 1.0 };
                    fill(
                        ctx,
                        brush,
                        swapped(m, rect(s.x + (s.w - 1.0) / 2.0, MID - h / 2.0, 1.0, h)),
                        0.0,
                        with_alpha(SEP, a * e.show.get()),
                    );
                }
                Key::Room(_) | Key::Clock | Key::AppsMark => {}
            }
        }
        self.base = saved;
        unsafe { ctx.SetTransform(&self.base) };
    }
}
