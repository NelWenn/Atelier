//! The launcher for the settings' stage, with the user's own apps, through the very code of the real one.

use std::cell::RefCell;

use super::*;
use crate::bar::center::{on_glass, rect};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, ID2D1Factory1};
use windows::core::Interface;

const WORDS: &str = "photo";

#[derive(Default)]
struct Sample {
    data: Data,
    // Tied to the caller's factory.
    painter: Option<(usize, Painter)>,
}

thread_local! {
    static SAMPLE: RefCell<Sample> = RefCell::new(Sample::default());
}

// Loads the apps and icons in the background, calling `done` from there as they arrive.
pub fn warm(done: Box<dyn Fn() + Send>) {
    let dpi = crate::sys::screens::list().iter().map(|s| s.dpi).max().unwrap_or(96);
    SAMPLE.with_borrow_mut(|s| s.data.refresh(crate::bar::start::icon_px(dpi as f32 / 96.0), done));
}

// Its size at zoom 1: two apps, then a row or two for each source that is on.
pub fn launcher_size(cfg: &Config) -> (f32, f32) {
    let look = Look::of(cfg);
    let rows = 2 + 2 * usize::from(look.files) + usize::from(look.actions) + usize::from(look.web.is_some());
    (look.width, FIELD + rows as f32 * ROW + 2.0 * PAD + FOOT)
}

// Its piece of glass, and its corner radius.
pub fn launcher_glass(cfg: &Config) -> (Vec<D2D_RECT_F>, f32) {
    let (w, h) = launcher_size(cfg);
    (vec![rect(0.0, 0.0, w, h)], Look::of(cfg).corner)
}

// Searching, with its glass, its top-left at `origin` (context DIPs).
pub fn paint_launcher(ctx: &ID2D1DeviceContext, origin: (f32, f32), cfg: &Config, zoom: f32) {
    SAMPLE.with_borrow_mut(|s| _ = s.paint(ctx, origin, cfg, zoom));
}

fn rows(look: Look, data: &Data) -> Vec<(String, What)> {
    let query = folded(WORDS);
    let mut apps: Vec<(u8, usize)> = data.apps.iter().enumerate().map(|(i, a)| (a.rank(&query).unwrap_or(u8::MAX), i)).collect();
    apps.sort_unstable();
    let mut out: Vec<What> = apps.into_iter().take(2).map(|(_, i)| What::App(i)).collect();
    if look.actions {
        out.extend(COMMANDS.iter().position(|c| c.id == "pictures").map(What::Command));
    }
    if look.files {
        let file = |name: &str, folder| What::File(File { path: format!(r"{}\{name}", t("Images")), name: name.into(), folder });
        out.extend([file(t("Photos de vacances"), true), file(t("Photo de groupe.jpg"), false)]);
    }
    if look.web.is_some() {
        out.push(What::Web);
    }
    out.into_iter().enumerate().map(|(i, w)| (i.to_string(), w)).collect()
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

        let look = Look::of(cfg);
        let mut s = Session::new(look, 96.0, HWND::default());
        s.field.insert(WORDS);
        s.set_rows(rows(look, &self.data), (0.0, 0.0));
        s.rows.iter_mut().for_each(|r| r.show.snap(1.0));
        let (w, h) = launcher_size(cfg);
        s.tall.snap(h);
        let measure = |text: &str, font| painter.measure_center(text, font);
        let pushed = s.place_caret(&measure);
        s.caret.snap(s.caret.target());
        let all = Sources { data: &self.data, habits: &Habits::default(), icons: &Icons::new(), list: &[] };
        let mut items = Vec::new();
        page::build(&mut items, &s, pushed, &all, &measure);

        let mut base = Matrix3x2::identity();
        let glass = rect(0.0, 0.0, w, h);
        let shown = paint::CenterLook { open: 1.0, glow: &[], pressed: None, only: None, frame: Some((glass, look.corner)) };
        unsafe {
            ctx.GetTransform(&mut base);
            let text_mode = ctx.GetTextAntialiasMode();
            ctx.SetTransform(&(Matrix3x2::scale(zoom, zoom) * Matrix3x2::translation(at.0, at.1) * base));
            on_glass(ctx, glass, look.corner, look.opacity, || painter.paint_center(ctx, &items, &shown, None));
            ctx.SetTransform(&base);
            ctx.SetTextAntialiasMode(text_mode);
        }
        Some(())
    }
}
