//! Apparence sheets: theme, glass, shape, dimensions, accent.

use super::*;
use crate::sys::config::{SWATCHES, Swatch, theme_preset};

pub(crate) fn themes(l: &mut Layout) {
    l.groups(1);
    l.card("themes", "", 1);
    looks::strip(l, "themes", looks::values("bar", "theme").len(), looks::CARD, GAP, true, |i| Ctl::Look(Look::Theme(i)));
}

pub(crate) fn glass(l: &mut Layout, s: &State) {
    l.groups(2);
    l.card("verre", "TRANSPARENCE ET GIVRE", 1);
    slider::slider(l, "Transparence", Slide::Glass);
    slider::slider(l, "Givre", Slide::Opt("bar", "blur"));
    slider::slider(l, "Saturation", Slide::Opt("bar", "saturation"));
    if s.cfg.glass <= 0.001 && s.cfg.opt("bar", "blur").parse::<f32>().unwrap_or(1.0) <= 0.0 {
        l.line(Line::Note("Sans fond : seuls les éléments restent"), 20.0);
    }
    l.card("bordure", "BORDURE", 1);
    looks::strip(l, "borders", looks::values("bar", "border").len(), looks::CARD, GAP, true, |i| Ctl::Look(Look::Border(i)));
}

pub(crate) fn shape(l: &mut Layout) {
    l.groups(2);
    l.card("proportions", "PROPORTIONS", 1);
    slider::slider(l, "Arrondi", Slide::Opt("bar", "radius"));
    slider::slider(l, "Épaisseur", Slide::Opt("bar", "thickness"));
    slider::slider(l, "Marges intérieures", Slide::Opt("bar", "padding"));
    l.card("cadres", "CADRES DES WIDGETS", 1);
    looks::strip(l, "frames", 2, looks::CARD, GAP, true, |i| Ctl::Look(Look::Islands(i == 0)));
}

pub(crate) fn accent(l: &mut Layout) {
    l.groups(1);
    l.card("couleurs", "COULEURS", 1);
    let (solids, gradients): (Vec<usize>, Vec<usize>) = (0..SWATCHES.len()).partition(|&i| matches!(SWATCHES[i].2, Swatch::Solid(_)));
    looks::strip(l, "solids", solids.len(), (looks::SWATCH, looks::SWATCH), looks::SWATCH_GAP, false, |k| Ctl::Swatch(solids[k]));
    looks::strip(l, "gradients", gradients.len(), (looks::PILL, looks::SWATCH), looks::SWATCH_GAP, false, |k| Ctl::Swatch(gradients[k]));
}

pub(crate) fn glass_pane(p: &Paint, r: D2D_RECT_F, glass: f32, border: &str) {
    let radius = ((r.bottom - r.top) * 0.29).min(12.0);
    p.fill(r, radius, rgba(1.0, 1.0, 1.0, 0.06));
    p.fill(r, radius, D2D1_COLOR_F { a: glass, ..stage::GLASS_TINT });
    match border {
        "subtle" => p.outline(r, radius, rgba(1.0, 1.0, 1.0, 0.25)),
        "strong" => p.outline(r, radius, rgba(1.0, 1.0, 1.0, 0.55)),
        _ => {}
    }
}

pub(crate) fn dimensions(l: &mut Layout) {
    l.groups(2);
    l.card("dimensions", "", 1);
    slider::slider(l, "Taille", Slide::Size);
    slider::slider(l, "Marge", Slide::Margin);
}

impl App {
    pub(crate) fn theme_bar(&self, p: &Paint, r: D2D_RECT_F, theme: &str) {
        let preset = theme_preset(theme);
        let get = |k: &str, d: f32| preset.iter().find(|(key, _)| *key == k).and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(d);
        let text = |k: &str| preset.iter().find(|(key, _)| *key == k).map_or("", |(_, v)| *v);
        let cy = mid(r).1;
        let bar = rect(r.left + 10.0, cy - 11.0, r.right - 10.0, cy + 11.0);
        let radius = (get("radius", 18.0) * 22.0 / 62.0).min(11.0);
        let frost = (get("blur", 30.0) / 60.0).clamp(0.0, 1.0);
        p.fill(bar, radius, rgba(1.0, 1.0, 1.0, 0.06 + 0.1 * frost));
        p.fill(bar, radius, D2D1_COLOR_F { a: get("glass", 0.2), ..stage::GLASS_TINT });
        match text("border") {
            "subtle" => p.outline(bar, radius, rgba(1.0, 1.0, 1.0, 0.25)),
            "strong" => p.outline(bar, radius, rgba(1.0, 1.0, 1.0, 0.55)),
            _ => {}
        }
        for k in 0..4 {
            let x = bar.left + 12.0 + k as f32 * 13.0;
            p.fill(rect(x - 4.0, cy - 4.0, x + 4.0, cy + 4.0), 2.0, rgba(1.0, 1.0, 1.0, if k == 1 { 0.95 } else { 0.6 }));
        }
        let sel = bar.left + 25.0;
        match text("selection") {
            "pill" => p.fill(rect(sel - 6.5, cy - 6.5, sel + 6.5, cy + 6.5), 4.0, rgba(1.0, 1.0, 1.0, 0.22)),
            "underline" => p.fill(rect(sel - 4.0, bar.bottom - 3.5, sel + 4.0, bar.bottom - 2.0), 1.0, self.accent()),
            "glow" => p.circle(sel, cy, 7.5, fade(self.accent(), 0.35), 0.0),
            _ => {}
        }
        p.fill(rect(bar.right - 30.0, cy - 3.0, bar.right - 10.0, cy + 3.0), 3.0, rgba(1.0, 1.0, 1.0, 0.7));
    }
}
