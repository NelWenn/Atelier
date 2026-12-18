//! The glass recipe: the desktop behind, blurred and saturated.

use super::*;

pub(in crate::bar) const SATURATION: f32 = 1.7;

pub const HOST_BLUR: f32 = 30.0;

pub(crate) fn frost_brush(c: &Compositor, blur: f32, saturation: f32) -> Result<CompositionBrush> {
    let effect: IGraphicsEffect = frost_chain(blur, saturation)?.cast()?;
    let brush = c.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(h!("source"), &c.CreateHostBackdropBrush()?)?;
    brush.cast()
}

pub(crate) fn frost_opacity(blur: f32) -> f32 {
    (blur / HOST_BLUR).clamp(0.0, 1.0)
}

pub(in crate::bar) fn frost_chain(blur: f32, saturation: f32) -> Result<IGraphicsEffectSource> {
    let source: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(h!("source"))?.cast()?;
    let extra = ((blur - HOST_BLUR) / 3.0).max(0.0);
    let blurred: IGraphicsEffectSource = match extra > 0.01 {
        true => {
            Effect { id: CLSID_D2D1GaussianBlur, props: vec![Prop::F32(extra), Prop::U32(1), Prop::U32(1)], sources: vec![Source(source)] }
                .into()
        }
        false => source,
    };
    Ok(Effect { id: CLSID_D2D1Saturation, props: vec![Prop::F32(saturation)], sources: vec![Source(blurred)] }.into())
}

pub(in crate::bar) fn saturation_factory(compositor: &Compositor) -> Result<CompositionEffectFactory> {
    let source: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(h!("source"))?.cast()?;
    let effect: IGraphicsEffect =
        Effect { id: CLSID_D2D1Saturation, props: vec![Prop::F32(SATURATION)], sources: vec![Source(source)] }.into();
    compositor.CreateEffectFactory(&effect)
}

pub(in crate::bar) enum Prop {
    F32(f32),
    U32(u32),
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop, Agile = false)]
pub(in crate::bar) struct Effect {
    pub(in crate::bar) id: GUID,
    pub(in crate::bar) props: Vec<Prop>,
    pub(in crate::bar) sources: Vec<Source>,
}

// Read once, on the UI thread, while the compositor builds the effect factory.
pub(in crate::bar) struct Source(IGraphicsEffectSource);

unsafe impl Send for Source {}

unsafe impl Sync for Source {}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.props.len() as u32)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match self.props.get(index as usize) {
            Some(Prop::F32(v)) => PropertyValue::CreateSingle(*v)?.cast(),
            Some(Prop::U32(v)) => PropertyValue::CreateUInt32(*v)?.cast(),
            None => Err(E_BOUNDS.into()),
        }
    }
    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        self.sources.get(index as usize).map(|s| s.0.clone()).ok_or_else(|| E_BOUNDS.into())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}
