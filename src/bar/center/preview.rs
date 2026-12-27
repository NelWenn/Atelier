//! The control centre for the settings' editor: the panel, where its items sit, and single tiles, from sample data
//! through the very code of the real panel.

use std::cell::RefCell;

use super::build::rgba;
use super::*;
use crate::sys::quick::Network;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::Interface;

const TILE_PAD: f32 = 6.0;

struct Sample {
    factory: usize,
    painter: Painter,
    center: Center,
    // A centre of one item, for tiles.
    single: Center,
    media: NowPlaying,
    tray: Vec<TrayIcon>,
    room: (f32, f32),
}

thread_local! {
    static SAMPLE: RefCell<Option<Sample>> = const { RefCell::new(None) };
}

// One cache for every entry point; drawing needs the caller's factory, measuring any.
fn with_sample<R>(ctx: Option<&ID2D1DeviceContext>, cfg: &Config, f: impl FnOnce(&mut Sample) -> R) -> Option<R> {
    let factory = match ctx {
        Some(ctx) => Some(unsafe { ctx.GetFactory() }.ok()?.cast::<ID2D1Factory1>().ok()?),
        None => None,
    };
    SAMPLE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let stale = match (&factory, slot.as_ref()) {
            (_, None) => true,
            (Some(f), Some(s)) => s.factory != f.as_raw() as usize,
            (None, Some(_)) => false,
        };
        if stale {
            let factory =
                factory.or_else(|| unsafe { D2D1CreateFactory::<ID2D1Factory1>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.ok())?;
            let id = factory.as_raw() as usize;
            *slot = Painter::new(factory).ok().map(|painter| Sample::new(id, painter, cfg));
        }
        slot.as_mut().map(f)
    })
}

// The panel's size at zoom 1 (its `scale` left to the caller) and where each shown item and footer element sits.
pub fn panel_items(cfg: &Config) -> (f32, f32, Vec<(&'static str, D2D_RECT_F)>) {
    with_sample(None, cfg, |s| {
        let (w, h) = s.layout(false, cfg, None, None);
        (w, h, s.center.slots.clone())
    })
    .unwrap_or_default()
}

// The panel's one piece of glass, and its corner radius.
pub fn panel_glass(cfg: &Config) -> (Vec<D2D_RECT_F>, f32) {
    let (w, h, _) = panel_items(cfg);
    (vec![build::rect(0.0, 0.0, w, h)], model::look(cfg).corner)
}

// The panel with its top-left at `origin` (context DIPs). `gap`: the item being dragged, left as an empty slot;
// `shift`: how far each item glides, in panel DIPs.
pub fn paint_panel(
    ctx: &ID2D1DeviceContext,
    origin: (f32, f32),
    cfg: &Config,
    zoom: f32,
    gap: Option<&str>,
    shift: &dyn Fn(&str) -> (f32, f32),
) {
    with_sample(Some(ctx), cfg, |s| {
        s.layout(false, cfg, gap, Some(shift));
        s.draw(ctx, origin, zoom);
    });
}

// One item or footer element, shown or hidden, at its size in `cfg` (or its first), on a piece of the panel's glass.
pub fn paint_tile(ctx: &ID2D1DeviceContext, key: &str, rect: D2D_RECT_F, cfg: &Config) {
    with_sample(Some(ctx), cfg, |s| s.tile(ctx, key, rect, cfg));
}

impl Sample {
    fn new(factory: usize, painter: Painter, cfg: &Config) -> Sample {
        let tray = [[0x58, 0x65, 0xF2], [0x0A, 0x84, 0xFF], [0x1B, 0x28, 0x38], [0xE5, 0x39, 0x35]]
            .iter()
            .enumerate()
            .map(|(i, &c)| TrayIcon {
                key: Rc::from(format!("preview:tray:{i}")),
                hwnd: 0,
                id: i as u32,
                guid: None,
                tip: String::new(),
                icon: Some(Rc::new(dot(c))),
            })
            .collect();
        let media = NowPlaying {
            title: "Night Drive".into(),
            artist: "Neon Coast".into(),
            playing: true,
            player: Player::Spotify,
            window: None,
            timeline: None,
        };
        Sample { factory, painter, center: sample(cfg), single: sample(cfg), media, tray, room: room() }
    }

    // Laid out with a real screen's room, whatever the editor's stage: the panel as it opens on screen.
    fn layout(&mut self, single: bool, cfg: &Config, gap: Option<&str>, shift: Option<&dyn Fn(&str) -> (f32, f32)>) -> (f32, f32) {
        self.painter.accent = accent(cfg.accent);
        self.painter.accent2 = cfg.accent2.map(accent);
        let center = if single { &mut self.single } else { &mut self.center };
        center.mode = mode_of(cfg);
        center.look = model::look(cfg);
        if !single {
            (center.entries, center.footer) = (model::entries(cfg), model::footer(cfg));
        }
        let focus = Pomo { phase: Phase::Work, left: 18.0 * 60.0, total: 25.0 * 60.0, running: true, done: 1, rounds: 4 };
        let feed = Feed {
            volume: 0.64,
            muted: false,
            device: t("Haut-parleurs"),
            media: Some(&self.media),
            progress: 0.38,
            focus,
            end: ends_at(focus.left, cfg.flag("clock", "h12")),
            battery: Some(Battery { percent: 82, charging: false, ac: false }),
            left: center.left,
            saver: false,
            tray: &self.tray,
            ink: on_accent(self.painter.accent, self.painter.accent2),
            brightness: center.state.brightness,
            span: 0.0,
            room: self.room,
            vertical: false,
        };
        let painter = &self.painter;
        let measure = |text: &str, font: Font| painter.measure_center(text, font);
        center.build(&feed, build::Ways { measure: &measure, gap, shift });
        center.size
    }

    // The laid-out panel with its glass, top-left at `at`.
    fn draw(&mut self, ctx: &ID2D1DeviceContext, at: (f32, f32), zoom: f32) {
        let (w, h) = self.center.size;
        let (radius, opacity) = (self.center.look.corner, self.center.look.opacity);
        let mut base = Matrix3x2::identity();
        unsafe {
            ctx.GetTransform(&mut base);
            let text_mode = ctx.GetTextAntialiasMode();
            ctx.SetTransform(&(Matrix3x2::scale(zoom, zoom) * Matrix3x2::translation(at.0, at.1) * base));
            let panel = build::rect(0.0, 0.0, w, h);
            let look = paint::CenterLook { open: 1.0, glow: &[], pressed: None, only: None, frame: Some((panel, radius)) };
            on_glass(ctx, panel, radius, opacity, || self.painter.paint_center(ctx, &self.center.items, &look, None));
            ctx.SetTransform(&base);
            ctx.SetTextAntialiasMode(text_mode);
        }
    }

    fn tile(&mut self, ctx: &ID2D1DeviceContext, key: &str, target: D2D_RECT_F, cfg: &Config) {
        let shown = model::entries(cfg);
        if let Some(kind) = Kind::from_key(key) {
            let size = shown.iter().find(|e| e.kind == kind).map_or(kind.first_size(), |e| e.size);
            (self.single.entries, self.single.footer) = (vec![Entry { kind, size }], Vec::new());
        } else if let Some(foot) = Foot::from_key(key) {
            (self.single.entries, self.single.footer) = (Vec::new(), vec![foot]);
        } else {
            return;
        }
        self.layout(true, cfg, None, None);
        let Some(&(_, r)) = self.single.slots.iter().find(|(k, _)| *k == key) else { return };
        let g = D2D_RECT_F { left: r.left - TILE_PAD, top: r.top - TILE_PAD, right: r.right + TILE_PAD, bottom: r.bottom + TILE_PAD };
        let (gw, gh, tw, th) = (g.right - g.left, g.bottom - g.top, target.right - target.left, target.bottom - target.top);
        let k = (tw / gw).min(th / gh);
        let (x, y) = (target.left + (tw - gw * k) / 2.0 - g.left * k, target.top + (th - gh * k) / 2.0 - g.top * k);
        let opacity = self.single.look.opacity;
        let mut base = Matrix3x2::identity();
        unsafe {
            ctx.GetTransform(&mut base);
            let text_mode = ctx.GetTextAntialiasMode();
            ctx.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(x, y) * base));
            if let Ok(brush) = ctx.CreateSolidColorBrush(&D2D1_COLOR_F { a: opacity.max(0.6), ..POPUP_TINT }, None) {
                ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: g, radiusX: 18.0, radiusY: 18.0 }, &brush);
                ctx.PushAxisAlignedClip(&g, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                let look = paint::CenterLook { open: 1.0, glow: &[], pressed: None, only: Some(g), frame: None };
                self.painter.paint_center(ctx, &self.single.items, &look, None);
                ctx.PopAxisAlignedClip();
                brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.12));
                let edge = D2D_RECT_F { left: g.left + 0.5, top: g.top + 0.5, right: g.right - 0.5, bottom: g.bottom - 0.5 };
                ctx.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: edge, radiusX: 17.5, radiusY: 17.5 },
                    &brush,
                    1.0,
                    None::<&ID2D1StrokeStyle>,
                );
            }
            ctx.SetTransform(&base);
            ctx.SetTextAntialiasMode(text_mode);
        }
    }
}

// `draw` over the tint a window's backdrop gives the real panel, cut to its rounded shape.
pub(in crate::bar) fn on_glass(ctx: &ID2D1DeviceContext, r: D2D_RECT_F, radius: f32, opacity: f32, draw: impl FnOnce()) {
    let shape = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
    unsafe {
        let Some(mask) = ctx.GetFactory().ok().and_then(|f| f.CreateRoundedRectangleGeometry(&shape).ok()) else { return };
        let Ok(brush) = ctx.CreateSolidColorBrush(&D2D1_COLOR_F { a: opacity, ..POPUP_TINT }, None) else { return };
        ctx.FillGeometry(&mask, &brush, None::<&ID2D1Brush>);
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: r,
            geometricMask: std::mem::ManuallyDrop::new(mask.cast::<ID2D1Geometry>().ok()),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        ctx.PushLayer(&params, None::<&ID2D1Layer>);
        draw();
        ctx.PopLayer();
        let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
    }
}

// The primary screen's work area in DIPs, as the bar's popups get it.
fn room() -> (f32, f32) {
    let screens = crate::sys::screens::list();
    let Some(s) = screens.iter().find(|s| s.primary).or(screens.first()) else { return (1904.0, 1024.0) };
    let k = s.dpi.max(96) as f32 / 96.0;
    ((s.work.right - s.work.left) as f32 / k - 16.0, (s.work.bottom - s.work.top) as f32 / k - 16.0)
}

// The sample: Wi-Fi at home, Bluetooth headphones, a focus session, a song.
fn sample(cfg: &Config) -> Center {
    let mut c = Center::new(cfg);
    c.open.snap(1.0);
    c.state = State {
        wifi: Some(true),
        bluetooth: Some(true),
        device: Some("AirPods Pro".into()),
        networks: vec![Network { ssid: "Maison".into(), signal: 90, secure: true, known: true, connected: true }],
        scanning: false,
        hotspot: Some(false),
        brightness: Some(0.72),
    };
    (c.left, c.saver) = (Some(3 * 3600 + 40 * 60), false);
    c.sync(true, true);
    c
}

// A round coloured badge with a light dot: a stand-in app icon.
fn dot(rgb: [u8; 3]) -> crate::sys::Icon {
    const PX: u32 = 32;
    let mut pixels = Vec::with_capacity((PX * PX * 4) as usize);
    let c = (PX as f32 - 1.0) / 2.0;
    for y in 0..PX {
        for x in 0..PX {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = (c + 0.5 - d).clamp(0.0, 1.0);
            let inner = (5.5 - d).clamp(0.0, 1.0);
            let ch = |v: u8| ((v as f32 * (1.0 - inner) + 255.0 * inner) * a) as u8;
            pixels.extend_from_slice(&[ch(rgb[2]), ch(rgb[1]), ch(rgb[0]), (a * 255.0) as u8]);
        }
    }
    crate::sys::Icon { width: PX, height: PX, pixels }
}
