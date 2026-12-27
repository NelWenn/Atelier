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

// The open control centre alone, its top-left at `origin` (context DIPs); `gap` leaves that element's place dashed,
// `shift` moves each element by its key (panel DIPs) as it glides to a new place.
pub(crate) fn paint_panel(
    ctx: &ID2D1DeviceContext,
    origin: (f32, f32),
    cfg: &Config,
    zoom: f32,
    gap: Option<&str>,
    shift: &dyn Fn(&str) -> (f32, f32),
) {
    crate::bar::center::paint_panel(ctx, origin, cfg, zoom, gap, shift);
}

// The panel's size and each shown element's rect (CC_ITEMS and CC_FOOTER keys), in panel DIPs at zoom 1, without its scale.
pub(crate) fn panel_items(cfg: &Config) -> (f32, f32, Vec<(&'static str, D2D_RECT_F)>) {
    crate::bar::center::panel_items(cfg)
}

// The panel's glass and its corner radius, in the same DIPs.
pub(crate) fn panel_glass(cfg: &Config) -> (Vec<D2D_RECT_F>, f32) {
    crate::bar::center::panel_glass(cfg)
}

// One element on its own, filling `rect`.
pub(crate) fn paint_tile(ctx: &ID2D1DeviceContext, key: &str, rect: D2D_RECT_F, cfg: &Config) {
    crate::bar::center::paint_tile(ctx, key, rect, cfg);
}

// Loads what the Start menu shows, once; `done` comes from another thread.
pub(crate) fn warm_menu(done: Box<dyn Fn() + Send>) {
    crate::bar::start::warm(done);
}

// The Start menu's size at zoom 1, without its scale.
pub(crate) fn menu_size(cfg: &Config) -> (f32, f32) {
    crate::bar::start::menu_size(cfg)
}

// The menu's pieces of glass and their corner radius, at zoom 1.
pub(crate) fn menu_glass(cfg: &Config) -> (Vec<D2D_RECT_F>, f32) {
    crate::bar::start::menu_glass(cfg)
}

// The Start menu alone, its top-left at `origin` (context DIPs).
pub(crate) fn paint_menu(ctx: &ID2D1DeviceContext, origin: (f32, f32), cfg: &Config, zoom: f32) {
    crate::bar::start::paint_menu(ctx, origin, cfg, zoom);
}

// The search bar's counterparts of the four above; its size has no scale of its own.
pub(crate) fn warm_launcher(done: Box<dyn Fn() + Send>) {
    crate::bar::launcher::warm(done);
}

pub(crate) fn launcher_size(cfg: &Config) -> (f32, f32) {
    crate::bar::launcher::launcher_size(cfg)
}

pub(crate) fn launcher_glass(cfg: &Config) -> (Vec<D2D_RECT_F>, f32) {
    crate::bar::launcher::launcher_glass(cfg)
}

pub(crate) fn paint_launcher(ctx: &ID2D1DeviceContext, origin: (f32, f32), cfg: &Config, zoom: f32) {
    crate::bar::launcher::paint_launcher(ctx, origin, cfg, zoom);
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
