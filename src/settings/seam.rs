//! Thin calls into the bar's preview and shell helpers.

use super::*;
use windows::UI::Composition::{CompositionBrush, Compositor};

#[allow(dead_code)]
pub(crate) const HOST_BLUR: f32 = crate::bar::comp::HOST_BLUR;

pub(crate) fn frost_brush(c: &Compositor, blur: f32, saturation: f32) -> Option<CompositionBrush> {
    crate::bar::comp::frost_brush(c, blur, saturation).ok()
}

pub(crate) fn frost_opacity(blur: f32) -> f32 {
    crate::bar::comp::frost_opacity(blur)
}

pub(crate) fn paint_item(preview: &mut Preview, ctx: &ID2D1DeviceContext, item: Item, r: D2D_RECT_F, cfg: Option<&Config>) -> bool {
    preview.paint_item(ctx, item, r, cfg);
    true
}

pub(crate) fn glass(preview: &Preview) -> Option<(D2D_RECT_F, f32)> {
    preview.glass()
}

pub(crate) fn set_frosted(preview: &mut Preview, on: bool) {
    preview.set_frosted(on);
}

pub(crate) fn tilt(preview: &mut Preview, tilts: &[(Part, f32)]) {
    preview.set_tilts(tilts);
}

pub(crate) fn known_icon(key: &str, px: u32) -> Option<crate::sys::Icon> {
    crate::sys::shell::known_icon(key, px)
}

pub(crate) fn tint_icon(icon: &crate::sys::Icon, colour: &str) -> crate::sys::Icon {
    crate::sys::shell::tint_icon(icon, colour)
}

pub(crate) fn part(item: Item) -> Option<Part> {
    Some(Part::of(item))
}
