//! The search bar's three leaves; its own switch sits on the stage.

use super::*;
use start_menu::toggle;

// What can be turned on and off: option, what it brings, glyph.
pub(crate) const FEATURES: [(&str, &str, &str); 5] = [
    ("suggest", "Des résultats proposés avant même de taper", "\u{E734}"),
    ("files", "Trouve vos documents et vos dossiers par leur nom", "\u{E8B7}"),
    ("calc", "Calcule et convertit directement dans la barre", "\u{E8EF}"),
    ("actions", "Verrouiller, redémarrer, ouvrir une page des Paramètres", "\u{E945}"),
    ("online", "Cherche vos mots sur le Web", "\u{E774}"),
];

pub(crate) fn features(l: &mut Layout, s: &State) {
    l.groups(1);
    l.card("launcher features", "", 1);
    for (n, (key, about, _)) in FEATURES.into_iter().enumerate() {
        toggle(l, "launcher", key, about, n > 0);
        if key == "files" && s.cfg.flag("launcher", key) {
            l.line(Line::Opt("launcher", "where"), 34.0);
            l.line(Line::Field("launcher", "where"), 40.0);
            l.segs(Seg::Opt("launcher", "where"), s);
        }
        if key == "online" && s.cfg.flag("launcher", key) {
            options::lines_of(l, s, "launcher", options::find("launcher", "web").into_iter());
        }
    }
}

pub(crate) fn appearance(l: &mut Layout) {
    l.groups(1);
    l.card("launcher look", "", 1);
    slider::slider(l, "Largeur", Slide::Opt("launcher", "width"));
    slider::slider(l, "Opacité du fond", Slide::Opt("launcher", "opacity"));
    slider::slider(l, "Arrondi", Slide::Opt("launcher", "corner"));
}

pub(crate) fn shortcut(l: &mut Layout, s: &State) {
    l.groups(1);
    l.card("launcher keys", "", 1);
    options::lines_of(l, s, "launcher", options::find("launcher", "keys").into_iter());
}
