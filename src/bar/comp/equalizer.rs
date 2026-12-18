//! The "now playing" bars over the album art, run by the compositor.

use super::*;

pub struct Equalizer {
    pub(in crate::bar) visual: ShapeVisual,
    pub(in crate::bar) scrim: CompositionRoundedRectangleGeometry,
    pub(in crate::bar) bars: Vec<Bar>,
    pub(in crate::bar) props: CompositionPropertySet,
    pub(in crate::bar) fade_in: ScalarKeyFrameAnimation,
    pub(in crate::bar) fade_out: ScalarKeyFrameAnimation,
    pub(in crate::bar) at: (f32, f32),
    pub(in crate::bar) fit: (f32, f32),
    pub(in crate::bar) shown: bool,
    pub(in crate::bar) playing: bool,
    pub(in crate::bar) state: Dance,
}

pub(in crate::bar) struct Bar {
    pub(in crate::bar) shape: CompositionSpriteShape,
    pub(in crate::bar) geometry: CompositionRoundedRectangleGeometry,
    pub(in crate::bar) height: HSTRING,
    pub(in crate::bar) dance: ScalarKeyFrameAnimation,
    pub(in crate::bar) size: ExpressionAnimation,
    pub(in crate::bar) offset: ExpressionAnimation,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::bar) enum Dance {
    Stopped,
    Running,
    Paused(Instant),
}

impl Layer {
    pub fn equalizer(&self) -> Result<Equalizer> {
        let c = self.root.Compositor()?;
        let visual = c.CreateShapeVisual()?;
        visual.SetOpacity(0.0)?;
        visual.SetIsVisible(false)?;
        let shapes = visual.Shapes()?;
        let scrim = c.CreateRoundedRectangleGeometry()?;
        scrim.SetOffset(Vector2::new(BLEED, BLEED))?;
        let scrim_shape = c.CreateSpriteShapeWithGeometry(&scrim)?;
        scrim_shape.SetFillBrush(&c.CreateColorBrushWithColor(SCRIM)?)?;
        shapes.Append(&scrim_shape)?;

        let props = c.CreatePropertySet()?;
        for name in [h!("width"), h!("tallest"), h!("mix")] {
            props.InsertScalar(name, 0.0)?;
        }
        let white = c.CreateColorBrushWithColor(BAR_COLOR)?;
        let step = bezier(&c, STEP_CURVE)?;
        let mut bars = Vec::new();
        for (i, (levels, ms)) in DANCE.iter().enumerate() {
            let height = HSTRING::from(format!("f{i}"));
            props.InsertScalar(&height, levels[0])?;
            let geometry = c.CreateRoundedRectangleGeometry()?;
            let shape = c.CreateSpriteShapeWithGeometry(&geometry)?;
            shape.SetFillBrush(&white)?;
            shapes.Append(&shape)?;
            let tall = format!("Lerp(p.width, p.tallest * p.f{i}, p.mix)");
            let expression = |e: String| -> Result<ExpressionAnimation> {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                Ok(e)
            };
            let (size, offset) =
                (expression(format!("Vector2(p.width, {tall})"))?, expression(format!("Vector2(0, (p.tallest - {tall}) / 2)"))?);
            let dance = c.CreateScalarKeyFrameAnimation()?;
            dance.InsertKeyFrame(0.0, levels[0])?;
            for (k, &v) in levels.iter().enumerate().skip(1) {
                dance.InsertKeyFrameWithEasingFunction(k as f32 / levels.len() as f32, v, &step)?;
            }
            dance.InsertKeyFrameWithEasingFunction(1.0, levels[0], &step)?;
            dance.SetDuration(duration(*ms))?;
            dance.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            bars.push(Bar { shape, geometry, height, dance, size, offset });
        }
        self.root.Children()?.InsertAtTop(&visual)?;
        Ok(Equalizer {
            fade_in: scalar_to(&c, 1.0, FADE_MS, FADE_CURVE)?,
            fade_out: scalar_to(&c, 0.0, FADE_MS, FADE_CURVE)?,
            visual,
            scrim,
            bars,
            props,
            at: (f32::NAN, f32::NAN),
            fit: (f32::NAN, f32::NAN),
            shown: false,
            playing: false,
            state: Dance::Stopped,
        })
    }
}

impl Equalizer {
    pub fn update(&mut self, art: Option<(f32, f32, f32)>, playing: bool, scale: f32) {
        if let Err(e) = self.apply(art, playing, scale) {
            crate::bar::debug(&format!("equalizer: {e}"));
        }
    }

    pub(in crate::bar) fn apply(&mut self, art: Option<(f32, f32, f32)>, playing: bool, scale: f32) -> Result<()> {
        let Some((x, y, size)) = art else {
            return if self.shown { self.hide() } else { Ok(()) };
        };
        if (x, y) != self.at {
            self.visual.SetOffset(Vector3::new(x - BLEED, y - BLEED, 0.0))?;
            self.at = (x, y);
        }
        if (size, scale) != self.fit {
            self.layout(size, scale)?;
            self.fit = (size, scale);
        }
        if !self.shown {
            self.visual.SetIsVisible(true)?;
            self.shown = true;
        }
        if playing != self.playing {
            self.playing = playing;
            return if playing { self.play() } else { self.pause() };
        }
        match self.state {
            Dance::Paused(since) if since.elapsed() >= STOP_AFTER => self.stop_dance(),
            _ => Ok(()),
        }
    }

    pub(in crate::bar) fn layout(&self, size: f32, scale: f32) -> Result<()> {
        let l = bars_layout(size, scale);
        self.visual.SetSize(Vector2::new(size + 2.0 * BLEED, size + 2.0 * BLEED))?;
        self.scrim.SetSize(Vector2::new(size, size))?;
        self.scrim.SetCornerRadius(Vector2::new(ART_RADIUS * size, ART_RADIUS * size))?;
        self.props.InsertScalar(h!("width"), l.width)?;
        self.props.InsertScalar(h!("tallest"), l.tallest)?;
        for (i, b) in self.bars.iter().enumerate() {
            b.shape.SetOffset(Vector2::new(BLEED + l.left + i as f32 * l.pitch, BLEED + l.top))?;
            b.geometry.SetCornerRadius(Vector2::new(l.width / 2.0, l.width / 2.0))?;
        }
        Ok(())
    }

    pub(in crate::bar) fn play(&mut self) -> Result<()> {
        let resumed = matches!(self.state, Dance::Paused(_)) && self.each_loop(|c| c.Resume()).is_ok();
        if !resumed {
            self.stop_dance()?;
            for b in &self.bars {
                b.geometry.StartAnimation(h!("Size"), &b.size)?;
                b.geometry.StartAnimation(h!("Offset"), &b.offset)?;
                self.props.StartAnimation(&b.height, &b.dance)?;
            }
        }
        self.state = Dance::Running;
        self.props.StartAnimation(h!("mix"), &self.fade_in)?;
        self.visual.StartAnimation(h!("Opacity"), &self.fade_in)
    }

    pub(in crate::bar) fn pause(&mut self) -> Result<()> {
        if self.state == Dance::Running {
            if self.each_loop(|c| c.Pause()).is_ok() {
                self.state = Dance::Paused(Instant::now());
            } else {
                self.stop_dance()?;
            }
        }
        self.props.StartAnimation(h!("mix"), &self.fade_out)?;
        self.visual.StartAnimation(h!("Opacity"), &self.fade_out)
    }

    pub(in crate::bar) fn hide(&mut self) -> Result<()> {
        (self.shown, self.playing) = (false, false);
        self.visual.SetIsVisible(false)?;
        self.visual.StopAnimation(h!("Opacity"))?;
        self.visual.SetOpacity(0.0)?;
        self.props.StopAnimation(h!("mix"))?;
        self.props.InsertScalar(h!("mix"), 0.0)?;
        self.stop_dance()
    }

    pub(in crate::bar) fn stop_dance(&mut self) -> Result<()> {
        if self.state != Dance::Stopped {
            self.state = Dance::Stopped;
            for b in &self.bars {
                self.props.StopAnimation(&b.height)?;
                b.geometry.StopAnimation(h!("Size"))?;
                b.geometry.StopAnimation(h!("Offset"))?;
            }
        }
        Ok(())
    }

    pub(in crate::bar) fn each_loop(&self, f: impl Fn(&AnimationController) -> Result<()>) -> Result<()> {
        for b in &self.bars {
            f(&self.props.TryGetAnimationController(&b.height)?)?;
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
pub(in crate::bar) struct BarsLayout {
    pub(in crate::bar) width: f32,
    pub(in crate::bar) tallest: f32,
    pub(in crate::bar) pitch: f32,
    pub(in crate::bar) left: f32,
    pub(in crate::bar) top: f32,
}

pub(in crate::bar) fn bars_layout(size: f32, scale: f32) -> BarsLayout {
    let (width, tallest) = (BAR_W * scale, BAR_MAX * scale);
    let pitch = ((BAR_W + BAR_GAP) * scale).round();
    let n = DANCE.len() as f32;
    BarsLayout { width, tallest, pitch, left: (size - (n - 1.0) * pitch - width) / 2.0, top: (size - tallest) / 2.0 }
}
