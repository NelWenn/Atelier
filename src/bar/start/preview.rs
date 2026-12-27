//! The Start menu for the settings' stage, with the user's own apps, through the very code of the real one.

use std::cell::RefCell;

use super::*;
use crate::bar::center::on_glass;
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, ID2D1Factory1};
use windows::core::Interface;

struct Sample {
    data: Data,
    // Tied to the caller's factory.
    painter: Option<(usize, Painter)>,
}

thread_local! {
    static SAMPLE: RefCell<Sample> = RefCell::new(Sample { data: Data::default(), painter: None });
}

// Loads the apps and icons in the background, calling `done` from there as they arrive.
pub fn warm(done: Box<dyn Fn() + Send>) {
    let dpi = crate::sys::screens::list().iter().map(|s| s.dpi).max().unwrap_or(96);
    SAMPLE.with_borrow_mut(|s| s.data.refresh(data::icon_px(dpi as f32 / 96.0), done));
}

// The menu's size at zoom 1, without its `scale` option.
pub fn menu_size(cfg: &Config) -> (f32, f32) {
    extent(&Look::of(cfg).slabs(true))
}

// The menu's pieces of glass, and their corner radius.
pub fn menu_glass(cfg: &Config) -> (Vec<D2D_RECT_F>, f32) {
    let look = Look::of(cfg);
    (look.slabs(true), look.corner)
}

// The menu's first view with its glass, its top-left at `origin` (context DIPs).
pub fn paint_menu(ctx: &ID2D1DeviceContext, origin: (f32, f32), cfg: &Config, zoom: f32) {
    SAMPLE.with_borrow_mut(|s| _ = s.paint(ctx, origin, cfg, zoom));
}

impl Sample {
    fn paint(&mut self, ctx: &ID2D1DeviceContext, at: (f32, f32), cfg: &Config, zoom: f32) -> Option<()> {
        use windows::Foundation::Numerics::Matrix3x2;
        self.data.take();
        let factory = unsafe { ctx.GetFactory() }.ok()?.cast::<ID2D1Factory1>().ok()?;
        let id = factory.as_raw() as usize;
        if self.painter.as_ref().is_none_or(|(f, _)| *f != id) {
            self.painter = Some((id, Painter::new(factory).ok()?));
        }
        let (_, painter) = self.painter.as_mut()?;
        painter.accent = accent(cfg.accent);
        painter.accent2 = cfg.accent2.map(accent);

        let mut s = Start::new(cfg, 0);
        s.open.snap(1.0);
        let media = NowPlaying {
            title: "Night Drive".into(),
            artist: "Neon Coast".into(),
            playing: true,
            player: Player::Spotify,
            window: None,
            timeline: None,
        };
        let weather = Weather { temp: Some(8.0), code: Some(2), day: true, min: Some(4.0), max: Some(11.0), place: "Paris".into() };
        s.build(
            &self.data,
            &Shown {
                media: Some(&media).filter(|_| s.look.show.media),
                progress: 0.38,
                weather: Some(&weather).filter(|_| s.look.show.weather),
                now: unsafe { GetLocalTime() },
                ink: center::on_accent(painter.accent, painter.accent2),
                measure: &|text, font| painter.measure_center(text, font),
            },
        );
        let mut base = Matrix3x2::identity();
        unsafe {
            ctx.GetTransform(&mut base);
            let text_mode = ctx.GetTextAntialiasMode();
            ctx.SetTransform(&(Matrix3x2::scale(zoom, zoom) * Matrix3x2::translation(at.0, at.1) * base));
            for slab in &s.slabs {
                let look =
                    paint::CenterLook { open: 1.0, glow: &[], pressed: None, only: Some(*slab), frame: Some((*slab, s.look.corner)) };
                on_glass(ctx, *slab, s.look.corner, s.look.opacity, || painter.paint_center(ctx, &s.items, &look, None));
            }
            ctx.SetTransform(&base);
            ctx.SetTextAntialiasMode(text_mode);
        }
        Some(())
    }
}
