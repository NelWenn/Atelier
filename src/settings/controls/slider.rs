//! Sliders: effect tracks for the glass, ruled tracks with a diagram for sizes.

use super::*;
use crate::sys::config::Swatch;
use dock::Art;
use std::mem::ManuallyDrop;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Slide {
    Glass,
    Size,
    Margin,
    Opt(&'static str, &'static str),
}

impl Slide {
    pub(crate) fn range(self) -> (f32, f32, f32) {
        match self {
            // Glass runs from darkest on the left to clear.
            Slide::Glass => (GLASS_MAX, 0.0, 100.0),
            Slide::Size => (SIZE_MIN, SIZE_MAX, 100.0),
            Slide::Margin => (0.0, MARGIN_MAX, 1.0),
            Slide::Opt(owner, key) => match options::range(owner, key) {
                Some((min, max, step, _)) => (min, max, 1.0 / step.max(0.001)),
                None => (0.0, 1.0, 1.0),
            },
        }
    }

    pub(crate) fn get(self, cfg: &Config) -> f32 {
        match self {
            Slide::Glass => cfg.glass,
            Slide::Size => cfg.size,
            Slide::Margin => cfg.margin,
            Slide::Opt(owner, key) => cfg.opt(owner, key).parse().unwrap_or(0.0),
        }
    }

    pub(crate) fn set(self, cfg: &mut Config, v: f32) {
        match self {
            Slide::Glass => cfg.glass = v,
            Slide::Size => cfg.size = v,
            Slide::Margin => cfg.margin = v,
            Slide::Opt(owner, key) => cfg.set_opt(owner, key, &number(v)),
        }
    }

    pub(crate) fn label(self, t: f32) -> String {
        let (from, to, _) = self.range();
        let v = from + t * (to - from);
        match self {
            Slide::Glass => format!("{} %", (t * 100.0).round() as i32),
            Slide::Size => format!("{} %", (v * 100.0).round() as i32),
            Slide::Margin => format!("{} px", v.round() as i32),
            Slide::Opt(owner, key) => {
                let step = options::range(owner, key).map_or(1.0, |r| r.2);
                let unit = options::range(owner, key).map_or("", |r| r.3);
                let v = (v / step).round() * step;
                format!("{} {unit}", number(v))
            }
        }
    }
}

pub(crate) fn number(v: f32) -> String {
    if (v - v.round()).abs() < 0.001 { format!("{}", v.round() as i32) } else { format!("{:.2}", v).trim_end_matches('0').to_owned() }
}

pub(crate) fn value_at(x: f32, x0: f32, x1: f32, (from, to, per): (f32, f32, f32)) -> f32 {
    let p = ((x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
    ((from + p * (to - from)) * per).round() / per
}

pub(crate) fn fraction(v: f32, (from, to, _): (f32, f32, f32)) -> f32 {
    ((v - from) / (to - from)).clamp(0.0, 1.0)
}

const DIAGRAM: (f32, f32) = (40.0, 30.0);
const DIAGRAM_GAP: f32 = 10.0;

pub(crate) fn slider(l: &mut Layout, name: &'static str, slide: Slide) {
    l.line(Line::Value(name, slide), 24.0);
    l.line(Line::Track(slide), 36.0);
    if is_fader(slide) {
        return l.full(28.0, Ctl::Slider(slide));
    }
    if has_diagram(slide) {
        l.skip(DIAGRAM.0 + DIAGRAM_GAP);
    }
    if slide == Slide::Size {
        l.ctl(28.0, 28.0, 4.0, Ctl::SizeAgain);
        l.ctl(28.0, 28.0, 8.0, Ctl::SizeBack);
    }
    l.full(30.0, Ctl::Slider(slide));
}

pub(crate) fn is_fader(slide: Slide) -> bool {
    matches!(slide, Slide::Glass | Slide::Opt("bar", "blur" | "saturation") | Slide::Opt("controls" | "startmenu" | "launcher", "opacity"))
}

fn has_diagram(slide: Slide) -> bool {
    matches!(
        slide,
        Slide::Size
            | Slide::Margin
            | Slide::Opt("bar", "radius" | "thickness" | "icon" | "padding")
            | Slide::Opt("controls" | "startmenu", "corner" | "scale")
            | Slide::Opt("launcher", "corner" | "width")
    )
}

fn cut_round(p: &Paint, r: D2D_RECT_F, radius: f32, draw: impl FnOnce()) {
    unsafe {
        let Ok(shape) = p.ctx.GetFactory().and_then(|f| f.CreateRoundedRectangleGeometry(&rounded(r, radius))) else { return draw() };
        let mut layer = D2D1_LAYER_PARAMETERS1 {
            contentBounds: r,
            geometricMask: ManuallyDrop::new(shape.cast().ok()),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            ..Default::default()
        };
        p.ctx.PushLayer(&layer, None::<&ID2D1Layer>);
        ManuallyDrop::drop(&mut layer.geometricMask);
        draw();
        p.ctx.PopLayer();
    }
}

fn fade_along(p: &Paint, r: D2D_RECT_F, (from, to): (f32, f32), draw: impl FnOnce()) {
    unsafe {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: rgba(0.0, 0.0, 0.0, from) },
            D2D1_GRADIENT_STOP { position: 1.0, color: rgba(0.0, 0.0, 0.0, to) },
        ];
        let props =
            D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2::new(r.left, r.top), endPoint: Vector2::new(r.right, r.top) };
        let ramp = ID2D1RenderTarget::CreateGradientStopCollection(p.ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            .and_then(|stops| p.ctx.CreateLinearGradientBrush(&props, None, &stops));
        let Ok(ramp) = ramp else { return draw() };
        let mut layer = D2D1_LAYER_PARAMETERS1 {
            contentBounds: r,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(ramp.cast().ok()),
            ..Default::default()
        };
        p.ctx.PushLayer(&layer, None::<&ID2D1Layer>);
        ManuallyDrop::drop(&mut layer.opacityBrush);
        draw();
        p.ctx.PopLayer();
    }
}

fn stars(p: &Paint, r: D2D_RECT_F) {
    let (mut y, mut row) = (r.top + 5.0, 0);
    while y < r.bottom {
        let mut x = r.left + 4.0 + 8.5 * (row % 2) as f32;
        while x < r.right {
            p.circle(x, y, 0.8, rgba(1.0, 1.0, 1.0, 0.55), 0.0);
            x += 17.0;
        }
        (y, row) = (y + 11.0, row + 1);
    }
}

impl App {
    pub(crate) fn thumb(&self, slide: Slide) -> f32 {
        let at = self.thumbs.iter().find(|(k, _)| *k == slide).map(|(_, v)| v.get());
        at.unwrap_or_else(|| fraction(slide.get(&self.s.cfg), slide.range())).clamp(0.0, 1.0)
    }

    pub(crate) fn slide(&mut self, slide: Slide, x: f32) -> bool {
        let Some((_, page)) = self.page_layout() else { return false };
        let Some(r) = page.items.iter().find(|(_, el)| *el == El::Ctl(Ctl::Slider(slide))).map(|&(r, _)| r) else { return false };
        let v = value_at(x, r.left + KNOB, r.right - KNOB, slide.range());
        if v == slide.get(&self.s.cfg) {
            return false;
        }
        if slide == Slide::Size {
            self.size_live(v);
            return true;
        }
        slide.set(&mut self.s.cfg, v);
        self.commit_soon();
        true
    }

    pub(crate) fn draw_fader(&self, p: &Paint, slide: Slide, r: D2D_RECT_F, hover: f32) {
        self.cached(p, Art::Fader(slide), r, |p, a| self.fader_art(p, slide, a));
        p.outline(r, 8.0, fade(self.pal().text, 0.12));
        let x = r.left + KNOB + self.thumb(slide) * (r.right - r.left - 2.0 * KNOB);
        let half = 3.0 + hover.clamp(0.0, 1.0);
        let pill = rect(x - half, r.top + 3.0, x + half, r.bottom - 3.0);
        p.fill(rect(pill.left - 1.5, pill.top, pill.right + 1.5, pill.bottom + 3.0), half + 1.5, rgba(0.0, 0.0, 0.0, 0.25));
        p.fill(inflate(pill, 1.5), half + 1.5, rgba(0.0, 0.0, 0.0, 0.45));
        p.fill(pill, half, rgba(1.0, 1.0, 1.0, 1.0));
    }

    fn fader_art(&self, p: &Paint, slide: Slide, r: D2D_RECT_F) {
        let cfg = &self.s.cfg;
        let num = |key: &str, d: f32| cfg.opt("bar", key).parse::<f32>().unwrap_or(d);
        let most = |key: &str, d: f32| options::range("bar", key).map_or(d, |r| r.1);
        let (blur, saturation) = (num("blur", seam::HOST_BLUR), num("saturation", 170.0) / 100.0);
        cut_round(p, r, 8.0, || match slide {
            Slide::Glass => {
                self.band(p, r, blur, saturation, false);
                fade_along(p, r, (1.0, 0.0), || p.fill(r, 0.0, D2D1_COLOR_F { a: GLASS_MAX, ..stage::GLASS_TINT }));
            }
            // The panel's glass, from see-through to solid.
            Slide::Opt("controls" | "startmenu" | "launcher", _) => {
                self.band(p, r, blur, saturation, false);
                fade_along(p, r, (0.2, 1.0), || p.fill(r, 0.0, rgba(0.078, 0.106, 0.133, 1.0)));
            }
            Slide::Opt(_, "blur") => {
                self.band(p, r, 0.0, 1.0, true);
                fade_along(p, r, (0.0, 1.0), || self.band(p, r, most("blur", 60.0), saturation, false));
            }
            _ => {
                self.band(p, r, blur, 1.0, false);
                fade_along(p, r, (0.0, 1.0), || self.band(p, r, blur, most("saturation", 200.0) / 100.0, false));
            }
        });
    }

    fn band(&self, p: &Paint, r: D2D_RECT_F, blur: f32, saturation: f32, stars: bool) {
        let Some(photo) = self.photo(p.ctx) else {
            self.wallpaper(p, r, r, 0.0);
            if stars {
                self::stars(p, r);
            }
            return;
        };
        unsafe {
            let size = photo.GetSize();
            let w = size.width * 0.6;
            let h = (w * (r.bottom - r.top) / (r.right - r.left).max(1.0)).min(size.height);
            let source = rect(size.width * 0.2, size.height - h, size.width * 0.8, size.height);
            let sigma = blur / 3.0 * size.width / self.real_screen().0;
            let Ok(blurred) = p.ctx.CreateEffect(&CLSID_D2D1GaussianBlur) else { return };
            blurred.SetInput(0, &photo, true);
            _ = blurred.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes());
            _ = blurred.SetValue(
                D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes(),
            );
            let Ok(saturated) = p.ctx.CreateEffect(&CLSID_D2D1Saturation) else { return };
            let Ok(input) = blurred.GetOutput() else { return };
            saturated.SetInput(0, &input, true);
            _ = saturated.SetValue(D2D1_SATURATION_PROP_SATURATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &saturation.to_le_bytes());
            let Ok(image) = saturated.GetOutput() else { return };
            let mut m = Matrix3x2::identity();
            p.ctx.GetTransform(&mut m);
            let k = (r.right - r.left) / w;
            p.transform(
                Matrix3x2::translation(-source.left, -source.top) * Matrix3x2::scale(k, k) * Matrix3x2::translation(r.left, r.top) * m,
            );
            // DrawImage puts the source rectangle at the target offset: keep it in place.
            p.ctx.DrawImage(
                &image,
                Some(&Vector2::new(source.left, source.top)),
                Some(&source),
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            p.transform(m);
        }
    }

    pub(crate) fn draw_ruler(&self, p: &Paint, slide: Slide, r: D2D_RECT_F, hover: f32) {
        let pal = self.pal();
        let (x0, x1) = (r.left + KNOB, r.right - KNOB);
        let x = x0 + self.thumb(slide) * (x1 - x0);
        let cy = r.top + 13.0;
        p.fill(rect(x0, cy - 2.0, x1, cy + 2.0), 2.0, fade(pal.track, 0.6));
        if x > x0 + 0.5 {
            let fill = rect(x0, cy - 2.0, x, cy + 2.0);
            match self.s.cfg.accent2 {
                Some(b) => self.fill_swatch(p, fill, Swatch::Gradient(self.s.cfg.accent, b)),
                None => p.fill(fill, 2.0, self.accent()),
            }
        }
        for i in 0..=8 {
            let tx = (x0 + (x1 - x0) * i as f32 / 8.0).round();
            p.fill(rect(tx, r.bottom - 6.0, tx + 1.0, r.bottom - 1.0), 0.0, fade(pal.text, 0.25));
        }
        p.circle(x, cy + 1.5, KNOB + 0.5, rgba(0.0, 0.0, 0.0, 0.2), 0.0);
        p.circle(x, cy, KNOB, pal.knob, 0.0);
        p.circle(x, cy, KNOB - 0.5, pal.knob_ring, 1.0);
        p.circle(x, cy, 5.0 + hover.clamp(0.0, 1.0), self.accent(), 0.0);
    }

    pub(crate) fn diagram(&self, p: &Paint, slide: Slide, r: D2D_RECT_F, shown: f32) {
        if !has_diagram(slide) || shown <= 0.002 {
            return;
        }
        let faded = shown < 0.998;
        if faded {
            p.push(inflate(r, 2.0), shown);
        }
        let (x, y) = (r.left + CARD_PAD, (r.top + (r.bottom - r.top - DIAGRAM.1) / 2.0).round());
        let tile = rect(x, y, x + DIAGRAM.0, y + DIAGRAM.1);
        p.fill(tile, 8.0, rgba(0.184, 0.435, 0.839, 0.13));
        self.chrome(p.ctx, |c| {
            if let Some(grid) = &c.fine {
                unsafe {
                    grid.SetTransform(&Matrix3x2::translation(tile.left, tile.top));
                    p.ctx.FillRoundedRectangle(&rounded(tile, 8.0), grid);
                }
            }
        });
        p.outline(tile, 8.0, rgba(0.51, 0.69, 1.0, 0.2));
        let (ink, accent) = (self.pal().text, self.accent());
        let at = |u: f32, v: f32| Vector2::new(x + u, y + v);
        let bx = |l: f32, t: f32, w: f32, h: f32| rect(x + l, y + t, x + l + w, y + t + h);
        let measure = |a: (f32, f32), b: (f32, f32), across: bool, width: f32| {
            p.line(at(a.0, a.1), at(b.0, b.1), accent, width);
            for end in [a, b] {
                let (dx, dy) = if across { (2.0, 0.0) } else { (0.0, 2.0) };
                p.line(at(end.0 - dx, end.1 - dy), at(end.0 + dx, end.1 + dy), accent, width);
            }
        };
        let upright = self.s.cfg.edge.vertical();
        match slide {
            Slide::Opt(_, "radius" | "corner") => {
                p.clip(bx(7.0, 7.0, 28.0, 21.0));
                p.stroke(bx(8.0, 8.0, 40.0, 40.0), 11.0, accent, 2.0);
                p.unclip();
            }
            Slide::Opt(_, "thickness") => {
                p.fill(bx(5.0, 9.0, 23.0, 12.0), 6.0, fade(ink, 0.12));
                p.stroke(bx(5.0, 9.0, 23.0, 12.0), 6.0, fade(ink, 0.75), 1.2);
                measure((33.0, 8.0), (33.0, 22.0), true, 1.5);
            }
            Slide::Opt(_, "width") => {
                p.fill(bx(5.0, 7.0, 30.0, 9.0), 4.5, fade(ink, 0.12));
                p.stroke(bx(5.0, 7.0, 30.0, 9.0), 4.5, fade(ink, 0.75), 1.2);
                measure((5.0, 22.0), (35.0, 22.0), false, 1.5);
            }
            Slide::Opt(_, "scale") => {
                p.stroke(bx(5.0, 10.0, 11.0, 14.0), 3.0, fade(ink, 0.6), 1.2);
                p.fill(bx(19.0, 4.0, 16.0, 20.0), 4.0, fade(accent, 0.18));
                p.stroke(bx(19.0, 4.0, 16.0, 20.0), 4.0, accent, 1.4);
            }
            Slide::Opt(_, "icon") => {
                p.stroke(bx(6.0, 14.0, 8.0, 8.0), 2.0, fade(ink, 0.6), 1.2);
                p.fill(bx(19.0, 7.0, 15.0, 15.0), 4.0, fade(accent, 0.18));
                p.stroke(bx(19.0, 7.0, 15.0, 15.0), 4.0, accent, 1.4);
            }
            Slide::Opt(..) => {
                p.fill(bx(5.0, 8.0, 12.0, 12.0), 3.0, fade(ink, 0.55));
                p.fill(bx(23.0, 8.0, 12.0, 12.0), 3.0, fade(ink, 0.55));
                measure((17.5, 24.5), (23.0, 24.5), false, 1.4);
            }
            Slide::Size if upright => {
                p.stroke(bx(9.0, 9.0, 6.0, 13.0), 3.0, fade(ink, 0.6), 1.2);
                p.fill(bx(21.0, 4.0, 9.0, 22.0), 4.5, fade(accent, 0.18));
                p.stroke(bx(21.0, 4.0, 9.0, 22.0), 4.5, accent, 1.4);
            }
            Slide::Size => {
                p.stroke(bx(4.0, 18.0, 12.0, 6.0), 3.0, fade(ink, 0.6), 1.2);
                p.fill(bx(18.0, 13.0, 18.0, 11.0), 5.5, fade(accent, 0.18));
                p.stroke(bx(18.0, 13.0, 18.0, 11.0), 5.5, accent, 1.4);
            }
            _ if upright => {
                p.line(at(7.0, 4.0), at(7.0, 26.0), fade(ink, 0.75), 1.4);
                p.fill(bx(18.0, 6.0, 7.0, 18.0), 3.5, fade(ink, 0.45));
                measure((8.5, 15.0), (16.5, 15.0), false, 1.3);
            }
            _ => {
                p.line(at(4.0, 26.0), at(36.0, 26.0), fade(ink, 0.75), 1.4);
                p.fill(bx(6.0, 8.0, 28.0, 8.0), 4.0, fade(ink, 0.45));
                measure((20.0, 17.0), (20.0, 25.0), true, 1.3);
            }
        }
        if faded {
            p.pop();
        }
    }
}
