//! The Start menu's four leaves.

use super::*;

// What the menu can show besides the apps: option, what it brings, glyph.
pub(crate) const CONTENT: [(&str, &str, &str); 4] = [
    ("recents", "Vos derniers fichiers ouverts", "\u{E81C}"),
    ("media", "Le morceau en cours et ses commandes", "\u{E8D6}"),
    ("agenda", "Le mois en cours et la date du jour", "\u{E787}"),
    ("weather", "Le temps qu'il fait et la température", "\u{E753}"),
];
// Taller than the other cards: a whole menu is sketched on them.
const STYLE_CARD: (f32, f32) = (136.0, 116.0);

pub(crate) fn style(l: &mut Layout) {
    l.groups(1);
    l.card("menu styles", "DISPOSITION", 1);
    let n = looks::values("startmenu", "style").len();
    looks::strip(l, "menu styles", n, STYLE_CARD, GAP, true, |i| Ctl::Look(Look::Style("startmenu", i)));
    l.card("menu places", "POSITION", 1);
    looks::strip(l, "menu places", 3, control_center::CARD3, GAP, true, |i| Ctl::Look(Look::Place("startmenu", i)));
    l.card("menu scale", "", 1);
    slider::slider(l, "Taille du menu", Slide::Opt("startmenu", "scale"));
}

pub(crate) fn content(l: &mut Layout) {
    toggles(l, CONTENT.iter().map(|&(key, about, _)| (key, about)));
}

pub(crate) fn appearance(l: &mut Layout) {
    l.groups(1);
    l.card("menu glass", "", 1);
    slider::slider(l, "Opacité du fond", Slide::Opt("startmenu", "opacity"));
    slider::slider(l, "Arrondi du menu", Slide::Opt("startmenu", "corner"));
}

pub(crate) fn opening(l: &mut Layout) {
    let keys = [("replace", "Le bouton Démarrer ouvre le menu d'Atelier"), ("winkey", "La touche Windows ouvre le menu d'Atelier")];
    toggles(l, keys.into_iter());
}

fn toggles(l: &mut Layout, keys: impl Iterator<Item = (&'static str, &'static str)>) {
    l.groups(1);
    l.card("menu toggles", "", 1);
    for (n, (key, about)) in keys.enumerate() {
        toggle(l, "startmenu", key, about, n > 0);
    }
}

pub(crate) fn toggle(l: &mut Layout, owner: &'static str, key: &'static str, about: &'static str, rule: bool) {
    let label = options::find(owner, key).map_or("", |o| o.label);
    l.ruled(Line::Text(label, about, false), 54.0, rule);
    l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Opt(owner, key)));
}
