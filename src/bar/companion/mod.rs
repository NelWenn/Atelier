//! The pomodoro's companion: its art, its movements, and how its shapes are drawn.

mod art;
mod clips;

pub use art::{Id, PARTS};

use super::paint::{Phase, Pomo};
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::{Interface, Result};

pub const BOX: f32 = 64.0;

#[derive(Clone, Copy)]
pub struct Shade {
    from: (f32, f32),
    to: (f32, f32),
    colors: (u32, u32),
}

#[derive(Clone, Copy)]
enum Color {
    Flat(u32),
    Shade(Shade),
}

#[derive(Clone, Copy)]
pub struct Shape {
    pub d: &'static str,
    color: Color,
    stroke: Option<f32>,
    dash: Option<(f32, f32)>,
    alpha: f32,
}

const fn fill(d: &'static str, color: u32) -> Shape {
    Shape { d, color: Color::Flat(color), stroke: None, dash: None, alpha: 1.0 }
}

const fn shade(d: &'static str, shade: Shade) -> Shape {
    Shape { d, color: Color::Shade(shade), stroke: None, dash: None, alpha: 1.0 }
}

const fn line(d: &'static str, color: u32, width: f32) -> Shape {
    Shape { d, color: Color::Flat(color), stroke: Some(width), dash: None, alpha: 1.0 }
}

impl Shape {
    const fn dashed(self, on: f32, off: f32) -> Shape {
        Shape { dash: Some((on, off)), ..self }
    }

    const fn alpha(self, alpha: f32) -> Shape {
        Shape { alpha, ..self }
    }

    fn style(&self, factory: &ID2D1Factory1) -> Result<ID2D1StrokeStyle> {
        let cap = if self.dash.is_some() { D2D1_CAP_STYLE_FLAT } else { D2D1_CAP_STYLE_ROUND };
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            dashStyle: if self.dash.is_some() { D2D1_DASH_STYLE_CUSTOM } else { D2D1_DASH_STYLE_SOLID },
            dashOffset: 0.0,
        };
        let width = self.stroke.unwrap_or(1.0);
        let dashes = self.dash.map(|(on, off)| [on / width, off / width]);
        unsafe { ID2D1Factory::CreateStrokeStyle(factory, &props, dashes.as_ref().map(|d| d.as_slice())) }
    }

    pub fn bounds(&self, factory: &ID2D1Factory1, geo: &ID2D1PathGeometry) -> Result<D2D_RECT_F> {
        unsafe {
            match self.stroke {
                Some(w) => geo.GetWidenedBounds(w, &self.style(factory)?, None, 0.1),
                None => geo.GetBounds(None),
            }
        }
    }

    pub fn draw(&self, ctx: &ID2D1DeviceContext, factory: &ID2D1Factory1, geo: &ID2D1PathGeometry) -> Result<()> {
        let color = |c: u32| {
            let byte = |shift: u32| (c >> shift & 0xFF) as f32 / 255.0;
            D2D1_COLOR_F { r: byte(16), g: byte(8), b: byte(0), a: self.alpha }
        };
        unsafe {
            let brush: ID2D1Brush = match self.color {
                Color::Flat(c) => ctx.CreateSolidColorBrush(&color(c), None)?.cast()?,
                Color::Shade(s) => {
                    let stops =
                        [(0.0, s.colors.0), (1.0, s.colors.1)].map(|(position, c)| D2D1_GRADIENT_STOP { position, color: color(c) });
                    let stops = ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                    let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2::new(s.from.0, s.from.1),
                        endPoint: Vector2::new(s.to.0, s.to.1),
                    };
                    ctx.CreateLinearGradientBrush(&ends, None, &stops)?.cast()?
                }
            };
            match self.stroke {
                Some(w) => ctx.DrawGeometry(geo, &brush, w, &self.style(factory)?),
                None => ctx.FillGeometry(geo, &brush, None::<&ID2D1Brush>),
            }
        }
        Ok(())
    }
}

pub struct Part {
    pub id: Id,
    pub parent: Option<Id>,
    pub pivot: (f32, f32),
    pub shapes: &'static [Shape],
    /// Hidden unless a clip shows it.
    pub extra: bool,
}

const fn part(id: Id, parent: Option<Id>, pivot: (f32, f32), shapes: &'static [Shape]) -> Part {
    Part { id, parent, pivot, shapes, extra: false }
}

impl Part {
    const fn extra(self) -> Part {
        Part { extra: true, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Prop {
    X,
    Y,
    Turn,
    ScaleX,
    ScaleY,
    Fade,
}

pub struct Track {
    pub part: Id,
    pub prop: Prop,
    pub keys: &'static [f32],
}

const fn track(part: Id, prop: Prop, keys: &'static [f32]) -> Track {
    Track { part, prop, keys }
}

pub struct Clip {
    pub secs: f32,
    pub once: bool,
    pub shows: &'static [Id],
    pub hides: &'static [Id],
    pub tracks: &'static [Track],
}

impl Clip {
    pub fn visible(&self, part: &Part) -> bool {
        if part.extra { self.shows.contains(&part.id) } else { !self.hides.contains(&part.id) }
    }

    /// The part's place in the clip's first frame, inside its parent, and its opacity.
    fn first(&self, part: &Part) -> (Matrix3x2, f32) {
        let at = |prop: Prop, rest: f32| self.tracks.iter().find(|t| t.part == part.id && t.prop == prop).map_or(rest, |t| t.keys[1]);
        let pivot = Vector2::new(part.pivot.0, part.pivot.1);
        let place = Matrix3x2::scale_around(at(Prop::ScaleX, 1.0), at(Prop::ScaleY, 1.0), pivot)
            * Matrix3x2::rotation_around(at(Prop::Turn, 0.0), pivot)
            * Matrix3x2::translation(at(Prop::X, 0.0), at(Prop::Y, 0.0));
        (place, at(Prop::Fade, 1.0))
    }

    /// Every visible part of the first frame, back to front, with its transform in the box.
    pub fn still(&self) -> Vec<(&'static Part, Matrix3x2)> {
        let mut places = [Matrix3x2::identity(); PARTS.len()];
        let mut out = Vec::new();
        for (i, part) in PARTS.iter().enumerate() {
            let (place, opacity) = self.first(part);
            places[i] = part.parent.map_or(place, |p| place * places[p as usize]);
            if self.visible(part) && opacity > 0.5 {
                out.push((part, places[i]));
            }
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pose {
    Idle,
    Hello,
    Work,
    Short,
    Long,
    Party,
}

impl Pose {
    pub fn of(p: &Pomo) -> Pose {
        match (p.running, p.phase) {
            (false, _) => Pose::Idle,
            (_, Phase::Work) => Pose::Work,
            (_, Phase::Short) => Pose::Short,
            (_, Phase::Long) => Pose::Long,
        }
    }

    pub fn clip(self) -> &'static Clip {
        match self {
            Pose::Idle => &clips::IDLE,
            Pose::Hello => &clips::HELLO,
            Pose::Work => &clips::WORK,
            Pose::Short => &clips::SHORT,
            Pose::Long => &clips::LONG,
            Pose::Party => &clips::PARTY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rig_and_its_clips_hold_together() {
        for (i, p) in PARTS.iter().enumerate() {
            assert_eq!(p.id as usize, i, "parts follow the order of their ids");
            assert!(p.parent.is_none_or(|q| (q as usize) < i), "a parent comes first");
            assert!(p.shapes.iter().all(|s| crate::bar::paint::svg::parse(s.d).is_some()), "{:?} is drawable", p.id);
        }
        for pose in [Pose::Idle, Pose::Hello, Pose::Work, Pose::Short, Pose::Long, Pose::Party] {
            let clip = pose.clip();
            for t in clip.tracks {
                let times: Vec<f32> = t.keys.chunks_exact(2).map(|k| k[0]).collect();
                assert!(t.keys.len() % 2 == 0 && times[0] == 0.0, "{pose:?} {:?} starts at zero", t.part);
                assert!(times.windows(2).all(|w| w[0] < w[1]) && times[times.len() - 1] <= clip.secs, "{pose:?} {:?} in order", t.part);
                let ends = (t.keys[1], t.keys[t.keys.len() - 1]);
                assert!(clip.once || (ends.0 - ends.1).abs() < 0.12, "{pose:?} {:?} {:?} loops: {ends:?}", t.part, t.prop);
            }
        }
    }
}
