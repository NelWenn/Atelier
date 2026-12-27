//! The pomodoro's companion on the bar: one surface per part, moved by the compositor alone.

use super::*;
use crate::bar::companion::{BOX, Clip, Id, PARTS, Part, Pose, Prop, Track};
use crate::bar::paint::svg;

/// Surfaces hold twice the pixels shown, so parts stay crisp while they turn and stretch.
const SHARP: f32 = 2.0;
const POP_MS: u32 = 380;
const POP: [(f32, f32, f32); 4] = [(0.0, 1.1, 0.82), (0.4, 0.95, 1.07), (0.72, 1.02, 0.985), (1.0, 1.0, 1.0)];
const EASE: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

pub struct Companion {
    stage: ContainerVisual,
    pop: ContainerVisual,
    pop_anim: Vector3KeyFrameAnimation,
    parts: Vec<Puppet>,
    pose: Option<Pose>,
    at: (f32, f32, f32, f32),
    drawn: f32,
}

struct Puppet {
    joint: ContainerVisual,
    skin: Option<(SpriteVisual, CompositionSurfaceBrush)>,
    moving: Vec<Prop>,
}

impl Layer {
    pub fn companion(&self) -> Result<Companion> {
        let c = self.root.Compositor()?;
        let (stage, pop) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        stage.SetIsVisible(false)?;
        pop.SetCenterPoint(Vector3::new(BOX / 2.0, BOX - 4.0, 0.0))?;
        stage.Children()?.InsertAtTop(&pop)?;
        let mut parts: Vec<Puppet> = Vec::with_capacity(PARTS.len());
        for part in &PARTS {
            let joint = c.CreateContainerVisual()?;
            joint.SetCenterPoint(Vector3::new(part.pivot.0, part.pivot.1, 0.0))?;
            let skin = if part.shapes.is_empty() {
                None
            } else {
                let (sprite, brush) = (c.CreateSpriteVisual()?, c.CreateSurfaceBrush()?);
                brush.SetStretch(CompositionStretch::Fill)?;
                sprite.SetBrush(&brush)?;
                joint.Children()?.InsertAtTop(&sprite)?;
                Some((sprite, brush))
            };
            let parent = part.parent.map_or(&pop, |p| &parts[p as usize].joint);
            parent.Children()?.InsertAtTop(&joint)?;
            parts.push(Puppet { joint, skin, moving: Vec::new() });
        }
        let pop_anim = c.CreateVector3KeyFrameAnimation()?;
        let ease = bezier(&c, EASE)?;
        for (at, x, y) in POP {
            pop_anim.InsertKeyFrameWithEasingFunction(at, Vector3::new(x, y, 1.0), &ease)?;
        }
        pop_anim.SetDuration(duration(POP_MS))?;
        self.root.Children()?.InsertAtTop(&stage)?;
        Ok(Companion { stage, pop, pop_anim, parts, pose: None, at: (f32::NAN, 0.0, 0.0, 0.0), drawn: 0.0 })
    }
}

impl Companion {
    /// `spot` is its box in pixels (left, top, size) and its opacity.
    pub fn update(&mut self, gfx: &Gfx, spot: Option<(f32, f32, f32, f32)>, pose: Pose) {
        if let Err(e) = self.apply(gfx, spot, pose) {
            crate::bar::debug(&format!("companion: {e}"));
        }
    }

    /// The device changed: its surfaces are blank.
    pub fn forget(&mut self) {
        self.drawn = 0.0;
    }

    fn apply(&mut self, gfx: &Gfx, spot: Option<(f32, f32, f32, f32)>, pose: Pose) -> Result<()> {
        let Some(at) = spot else {
            if self.pose.take().is_some() {
                self.rest()?;
                self.stage.SetIsVisible(false)?;
            }
            return Ok(());
        };
        if at != self.at {
            let (x, y, size, opacity) = at;
            self.stage.SetOffset(Vector3::new(x, y, 0.0))?;
            self.stage.SetScale(Vector3::new(size / BOX, size / BOX, 1.0))?;
            self.stage.SetOpacity(opacity.clamp(0.0, 1.0))?;
            self.at = at;
        }
        // Hovering and appearing scale it a little: only a real change of size redraws the parts.
        if self.drawn == 0.0 || ((at.2 / self.drawn - 1.0).abs() > 0.2 && at.3 > 0.98) {
            self.draw(gfx, at.2 / BOX * SHARP)?;
            self.drawn = at.2;
        }
        if self.pose != Some(pose) {
            let first = self.pose.is_none();
            self.play(pose.clip())?;
            if !first && pose != Pose::Party {
                self.pop.StartAnimation(h!("Scale"), &self.pop_anim)?;
            }
            self.stage.SetIsVisible(true)?;
            self.pose = Some(pose);
        }
        Ok(())
    }

    fn draw(&self, gfx: &Gfx, k: f32) -> Result<()> {
        for (part, puppet) in PARTS.iter().zip(&self.parts) {
            if let Some((sprite, brush)) = &puppet.skin {
                let (surface, (x, y, w, h)) = skin(gfx, part, k)?;
                brush.SetSurface(&surface)?;
                sprite.SetOffset(Vector3::new(x, y, 0.0))?;
                sprite.SetSize(Vector2::new(w, h))?;
            }
        }
        Ok(())
    }

    fn rest(&mut self) -> Result<()> {
        for p in &mut self.parts {
            for prop in p.moving.drain(..) {
                p.joint.StopAnimation(name(prop))?;
            }
        }
        Ok(())
    }

    fn play(&mut self, clip: &'static Clip) -> Result<()> {
        self.rest()?;
        for (part, p) in PARTS.iter().zip(&self.parts) {
            p.joint.SetOffset(Vector3::new(0.0, 0.0, 0.0))?;
            p.joint.SetScale(Vector3::new(1.0, 1.0, 1.0))?;
            p.joint.SetRotationAngleInDegrees(0.0)?;
            p.joint.SetOpacity(1.0)?;
            p.joint.SetIsVisible(clip.visible(part))?;
        }
        let c = self.stage.Compositor()?;
        let ease = bezier(&c, EASE)?;
        for track in clip.tracks {
            self.start(&c, clip, track, &ease)?;
        }
        Ok(())
    }

    fn start(&mut self, c: &Compositor, clip: &Clip, track: &Track, ease: &CubicBezierEasingFunction) -> Result<()> {
        let a = c.CreateScalarKeyFrameAnimation()?;
        for key in track.keys.chunks_exact(2) {
            a.InsertKeyFrameWithEasingFunction(key[0] / clip.secs, key[1], ease)?;
        }
        // A fixed value ends at once: nothing keeps running for it.
        let fixed = track.keys.len() == 2;
        a.SetDuration(duration(if fixed { 1 } else { (clip.secs * 1000.0) as u32 }))?;
        if !clip.once && !fixed {
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        }
        let puppet = &mut self.parts[track.part as Id as usize];
        puppet.joint.StartAnimation(name(track.prop), &a)?;
        puppet.moving.push(track.prop);
        Ok(())
    }
}

fn name(prop: Prop) -> &'static HSTRING {
    match prop {
        Prop::X => h!("Offset.X"),
        Prop::Y => h!("Offset.Y"),
        Prop::Turn => h!("RotationAngleInDegrees"),
        Prop::ScaleX => h!("Scale.X"),
        Prop::ScaleY => h!("Scale.Y"),
        Prop::Fade => h!("Opacity"),
    }
}

/// A part drawn on its own surface at `k` pixels per unit, and its place in the box.
fn skin(gfx: &Gfx, part: &Part, k: f32) -> Result<(CompositionDrawingSurface, (f32, f32, f32, f32))> {
    let factory: ID2D1Factory = gfx.factory.cast()?;
    let mut shapes = Vec::with_capacity(part.shapes.len());
    let mut b = D2D_RECT_F { left: f32::MAX, top: f32::MAX, right: f32::MIN, bottom: f32::MIN };
    for shape in part.shapes {
        let geo = svg::geometry(&factory, shape.d)?;
        let r = shape.bounds(&gfx.factory, &geo)?;
        b = D2D_RECT_F { left: b.left.min(r.left), top: b.top.min(r.top), right: b.right.max(r.right), bottom: b.bottom.max(r.bottom) };
        shapes.push((shape, geo));
    }
    // Two clear pixels around it keep its edges smooth.
    let (x, y) = (b.left - 2.0 / k, b.top - 2.0 / k);
    let (w, h) = (((b.right - x) * k).ceil() + 2.0, ((b.bottom - y) * k).ceil() + 2.0);
    let surface = gfx.graphics.CreateDrawingSurface(
        Size { Width: w, Height: h },
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        DirectXAlphaMode::Premultiplied,
    )?;
    unsafe {
        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        let ctx: ID2D1DeviceContext = interop.BeginDraw(None, &mut offset)?;
        let (ox, oy) = (offset.x as f32, offset.y as f32);
        ctx.SetDpi(96.0, 96.0);
        ctx.SetTransform(&Matrix3x2::identity());
        ctx.PushAxisAlignedClip(&D2D_RECT_F { left: ox, top: oy, right: ox + w, bottom: oy + h }, D2D1_ANTIALIAS_MODE_ALIASED);
        ctx.Clear(Some(&D2D1_COLOR_F::default()));
        ctx.SetTransform(&(Matrix3x2::translation(-x, -y) * Matrix3x2::scale(k, k) * Matrix3x2::translation(ox, oy)));
        let drawn = shapes.iter().try_for_each(|(shape, geo)| shape.draw(&ctx, &gfx.factory, geo));
        ctx.SetTransform(&Matrix3x2::identity());
        ctx.PopAxisAlignedClip();
        interop.EndDraw()?;
        drawn?;
    }
    Ok((surface, (x, y, w / k, h / k)))
}
