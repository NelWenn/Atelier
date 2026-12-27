//! The launcher drawn: the field, the rows gliding under it, the foot that says what the keys do.

use super::*;
use crate::bar::center::{Align, BUTTON, DIM, Font, ISLAND_LINE, LINE, NONE, Prim, SUB, WHITE, faded, rect, rgba};
use crate::bar::popups::menu::{ARROW, DOC, FOLDER, LENS, PIN, UNPIN};
use std::borrow::Cow;

const ENTER: &str = "M19 6v6.5a2 2 0 0 1-2 2H6M10 10.5l-4 4 4 4";
const TAB: &str = "M4 12h12M11.5 7l5 5-5 5M20 6.5v11";
const COPY: &str = "M9 9h10.5v11.5H9zM15 9V4H4.5v11.5H9";
const EQUALS: &str = "M6 9.5h12M6 14.5h12";

const TEXT_X: f32 = 62.0;
const ICON: f32 = 32.0;

pub(super) type Measure<'a> = &'a dyn Fn(&str, Font) -> f32;

struct Pen<'a> {
    items: &'a mut Vec<Item<()>>,
    measure: Measure<'a>,
    alpha: f32,
    shift: (f32, f32),
}

impl Pen<'_> {
    fn push(&mut self, prim: Prim) {
        if self.alpha > 0.002 {
            self.items.push(Item { prim, ctl: None, group: 0 });
        }
    }

    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
        rect(x + self.shift.0, y + self.shift.1, w, h)
    }

    fn card(&mut self, r: D2D_RECT_F, radius: f32, fill: D2D1_COLOR_F, line: D2D1_COLOR_F) {
        let a = self.alpha;
        self.push(Prim::Card { r, radius, fill: faded(fill, a), line: faded(line, a), glow: 0.0 });
    }

    fn accent(&mut self, r: D2D_RECT_F, radius: f32, alpha: f32) {
        self.push(Prim::Card { r, radius, fill: NONE, line: NONE, glow: self.alpha * alpha });
    }

    fn text(&mut self, r: D2D_RECT_F, s: impl Into<Cow<'static, str>>, font: Font, color: D2D1_COLOR_F, align: Align) {
        let color = faded(color, self.alpha);
        self.push(Prim::Text { r, s: s.into(), font, color, align, wrap: false });
    }

    fn glyph(&mut self, d: &'static str, cx: f32, cy: f32, size: f32, color: D2D1_COLOR_F) {
        let r = self.at(cx - size / 2.0, cy - size / 2.0, size, size);
        self.push(Prim::Icon { d, x: r.left, y: r.top, size, color: faded(color, self.alpha), filled: false });
    }

    fn clip(&mut self, r: Option<D2D_RECT_F>) {
        self.items.push(Item { prim: Prim::Clip(r), ctl: None, group: 0 });
    }

    // Right to left from `x`: what a key does, then the key. Returns where the next one ends.
    fn key(&mut self, x: f32, cy: f32, says: &'static str, d: &'static str) -> f32 {
        let w = (self.measure)(t(says), Font::Body);
        let cap = self.at(x - 26.0, cy - 10.0, 26.0, 20.0);
        self.card(cap, 6.0, BUTTON, ISLAND_LINE);
        self.glyph(d, x - 13.0, cy, 13.0, SUB);
        let r = self.at(x - 34.0 - w, cy - 10.0, w, 20.0);
        self.text(r, t(says), Font::Body, SUB, Align::Trail);
        x - 34.0 - w - 18.0
    }
}

impl Session {
    // The caret's place in the text, and how far the text is pushed left to keep it in sight.
    pub(super) fn place_caret(&mut self, measure: Measure) -> f32 {
        let x = measure(&self.field.text()[..self.field.caret], Font::Query);
        self.caret.set(x);
        (x - (self.look.width - TEXT_X - 30.0)).max(0.0)
    }

    // The caret's stop nearest to a point of the field.
    pub(super) fn stop_at(&self, x: f32, measure: Measure) -> usize {
        let text = self.field.text();
        let far = |i: usize| (measure(&text[..i], Font::Query) + TEXT_X - x).abs();
        self.field.stops().map(|i| (i, far(i))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(i, _)| i)
    }

    // The foot's button that shows a result's actions.
    pub(super) fn on_actions(&self, x: f32, y: f32) -> bool {
        self.about.is_none() && y > self.tall.get() - FOOT && y < self.tall.get() && x > self.look.width - 110.0
    }
}

pub(super) fn build(items: &mut Vec<Item<()>>, s: &Session, pushed: f32, all: &Sources, measure: Measure) {
    items.clear();
    let mut p = Pen { items, measure, alpha: 1.0, shift: (0.0, 0.0) };
    let (w, tall) = (s.look.width, s.tall.get());
    field(&mut p, s, pushed, all);

    let open = ((tall - FIELD) / 60.0).clamp(0.0, 1.0);
    if open <= 0.0 {
        return;
    }
    p.alpha = open;
    p.card(rect(0.0, FIELD - 0.5, w, 1.0), 0.0, LINE, NONE);
    let foot = tall - FOOT;
    p.clip(Some(rect(0.0, FIELD, w, (foot - FIELD).max(0.0))));
    let top = FIELD + PAD - s.scroll.get();
    if !s.rows.is_empty() {
        p.card(rect(PAD, top + s.sel_y.get(), w - 2.0 * PAD, s.sel_h.get()), 14.0, rgba(1.0, 1.0, 1.0, 0.11), ISLAND_LINE);
    }
    for r in s.gone.iter().chain(&s.rows) {
        let (k, y) = (r.show.get().clamp(0.0, 1.0), top + r.y.get());
        if y < foot && y + r.what.high() > FIELD {
            p.alpha = open * k;
            p.shift = (r.from.0 * (1.0 - k), r.from.1 * (1.0 - k));
            row(&mut p, s, &r.what, y, all);
        }
    }
    p.clip(None);
    (p.alpha, p.shift) = (open, (0.0, 0.0));
    p.card(rect(0.0, foot - 0.5, w, 1.0), 0.0, LINE, NONE);
    if let Some(r) = s.rows.get(s.sel) {
        let cy = foot + FOOT / 2.0;
        let mut x = w - 16.0;
        if s.about.is_none() {
            x = p.key(x, cy, "Actions", TAB);
        }
        x = p.key(x, cy, enter_says(&r.what, all), ENTER);
        p.text(rect(20.0, foot, (x - 20.0).max(0.0), FOOT), foot_says(&r.what, s, all), Font::Body, DIM, Align::Lead);
    }
}

fn field(p: &mut Pen, s: &Session, pushed: f32, all: &Sources) {
    let (w, cy) = (s.look.width, FIELD / 2.0);
    if let Some(a) = &s.about {
        p.glyph(icon::LEFT, 34.0, cy, 24.0, SUB);
        return p.text(rect(TEXT_X, 0.0, w - TEXT_X - 24.0, FIELD), a.name.clone(), Font::Query, WHITE, Align::Lead);
    }
    p.glyph(LENS, 34.0, cy, 23.0, WHITE);
    let text = s.field.text();
    let x = TEXT_X - pushed;
    p.clip(Some(rect(TEXT_X - 2.0, 0.0, w - TEXT_X - 18.0, FIELD)));
    if text.is_empty() {
        p.text(rect(TEXT_X, 0.0, w - TEXT_X - 24.0, FIELD), t("Rechercher ou calculer"), Font::Query, DIM, Align::Lead);
    } else {
        let long = (p.measure)(text, Font::Query);
        let sel = s.field.selection();
        if !sel.is_empty() {
            let (from, to) = ((p.measure)(&text[..sel.start], Font::Query), (p.measure)(&text[..sel.end], Font::Query));
            p.accent(rect(x + from, cy - 15.0, to - from, 30.0), 5.0, 0.45);
        }
        p.text(rect(x, 0.0, long + 8.0, FIELD), text.to_owned(), Font::Query, WHITE, Align::Lead);
        // The rest of the name Enter would open.
        if let Some(rest) = s.rows.first().filter(|_| s.sel == 0).and_then(|r| completion(text, &all.name(&r.what))) {
            p.text(rect(x + long, 0.0, 900.0, FIELD), rest, Font::Query, rgba(1.0, 1.0, 1.0, 0.28), Align::Lead);
        }
    }
    p.accent(rect(x + s.caret.get(), cy - 13.0, 2.0, 26.0), 1.0, 1.0);
    p.clip(None);
}

fn completion(text: &str, name: &str) -> Option<String> {
    let mut rest = name.chars();
    for c in text.chars() {
        if !rest.next()?.to_lowercase().eq(c.to_lowercase()) {
            return None;
        }
    }
    Some(rest.as_str().to_owned()).filter(|r| !r.is_empty())
}

fn row(p: &mut Pen, s: &Session, what: &What, y: f32, all: &Sources) {
    let w = s.look.width;
    if let What::Sum(a) = what {
        let sum = format!("{} =", s.field.text().trim().trim_end_matches('=').trim_end());
        let (top, big) = (p.at(24.0, y + 11.0, w - 48.0, 18.0), p.at(24.0, y + 29.0, w - 48.0, 48.0));
        p.text(top, sum, Font::Menu, SUB, Align::Lead);
        return p.text(big, a.shown.clone(), Font::Huge, WHITE, Align::Lead);
    }
    let cy = y + ROW / 2.0;
    let art = p.at(20.0, cy - ICON / 2.0, ICON, ICON);
    let name = match what {
        What::Web => paint::fill_in(t("Rechercher « {} »"), &[s.field.text().trim()]),
        What::Act(act) => t(act_name(*act, s, all)).to_owned(),
        _ => all.name(what),
    };
    let held = match what {
        What::App(_) => all.app(what).and_then(|a| all.data.icon(&a.id)),
        What::File(f) => all.icons.get(&icon_key(f)),
        _ => None,
    };
    if let Some((key, icon)) = held {
        p.push(Prim::Image { r: art, icon: icon.clone(), key: key.clone(), alpha: p.alpha });
    } else {
        p.card(art, 9.0, BUTTON, NONE);
        if let What::App(_) = what {
            let letter: String = name.chars().next().into_iter().flat_map(char::to_uppercase).collect();
            p.text(art, letter, Font::Section, SUB, Align::Center);
        } else {
            p.glyph(glyph(what, s, all), 20.0 + ICON / 2.0, cy, 18.0, WHITE);
        }
    }

    let kind = kind(what, s, all);
    let long = (p.measure)(&kind, Font::Body);
    let end = w - 24.0 - long;
    let r = p.at(end, y, long, ROW);
    p.text(r, kind, Font::Body, DIM, Align::Trail);
    if all.window(what).is_some() {
        let dot = p.at(end - 13.0, cy - 2.5, 5.0, 5.0);
        p.accent(dot, 2.5, 1.0);
    }
    let room = (end - 24.0 - TEXT_X).max(0.0);
    let place = if let What::File(f) = what { folder_of(&f.path) } else { String::new() };
    if place.is_empty() {
        let r = p.at(TEXT_X, y, room, ROW);
        p.text(r, name, Font::Field, WHITE, Align::Lead);
    } else {
        let (over, under) = (p.at(TEXT_X, cy - 18.0, room, 19.0), p.at(TEXT_X, cy + 1.0, room, 16.0));
        p.text(over, name, Font::Field, WHITE, Align::Lead);
        p.text(under, place, Font::Body, DIM, Align::Lead);
    }
}

// Documents › Projets
fn folder_of(path: &str) -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let Some(dir) = Path::new(path).parent() else { return String::new() };
    let short = if home.is_empty() { dir } else { dir.strip_prefix(&home).unwrap_or(dir) };
    let names = short.components().filter_map(|c| match c {
        std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
        std::path::Component::Prefix(d) => Some(d.as_os_str().to_string_lossy().trim_start_matches('\\').to_owned()),
        _ => None,
    });
    let names: Vec<String> = names.collect();
    if names.is_empty() { t("Dossier personnel").into() } else { names.join(" › ") }
}

fn kind(what: &What, s: &Session, all: &Sources) -> Cow<'static, str> {
    match what {
        What::App(_) if all.window(what).is_some() => t("Ouverte").into(),
        What::App(_) => t("Application").into(),
        What::File(f) if f.folder => t("Dossier").into(),
        What::File(f) => {
            let kind = Path::new(&f.path).extension().map(|e| e.to_string_lossy().to_uppercase()).filter(|e| e.len() < 6);
            kind.map_or_else(|| t("Fichier").into(), Cow::from)
        }
        What::Command(i) => t(if COMMANDS[*i].is_page() { "Réglage" } else { "Action" }).into(),
        What::Web => s.look.web.map_or("", |w| w.0).into(),
        What::Link(_) => t("Site Web").into(),
        What::Sum(_) | What::Act(_) => "".into(),
    }
}

fn glyph(what: &What, s: &Session, all: &Sources) -> &'static str {
    match what {
        What::File(f) if f.folder => FOLDER,
        What::File(_) | What::App(_) => DOC,
        What::Command(i) => COMMANDS[*i].glyph,
        What::Web => LENS,
        What::Link(_) => icon::GLOBE,
        What::Sum(_) => EQUALS,
        What::Act(a) => match a {
            Act::Open => s.about.as_ref().map_or(ARROW, |b| if let What::Command(i) = b.what { COMMANDS[i].glyph } else { ARROW }),
            Act::New => ARROW,
            Act::Admin => icon::LOCK,
            Act::Pin if pinned(s, all) => UNPIN,
            Act::Pin => PIN,
            Act::Reveal => FOLDER,
            Act::Copy => COPY,
        },
    }
}

fn pinned(s: &Session, all: &Sources) -> bool {
    matches!(s.about.as_ref().map(|a| &a.what), Some(What::App(i)) if all.data.is_pinned(*i))
}

fn act_name(act: Act, s: &Session, all: &Sources) -> &'static str {
    let what = s.about.as_ref().map(|a| &a.what);
    match act {
        Act::Open => match what {
            Some(w @ What::Command(_)) => enter_says(w, all),
            Some(What::App(_)) if what.and_then(|w| all.window(w)).is_some() => "Afficher la fenêtre",
            _ => "Ouvrir",
        },
        Act::New => "Ouvrir une nouvelle fenêtre",
        Act::Admin => "Exécuter en tant qu'administrateur",
        Act::Pin if pinned(s, all) => "Désépingler du menu Démarrer",
        Act::Pin => "Épingler au menu Démarrer",
        Act::Reveal => "Afficher dans son dossier",
        Act::Copy => match what {
            Some(What::File(_)) => "Copier le chemin",
            Some(What::Link(_)) => "Copier l'adresse",
            _ => "Copier le résultat",
        },
    }
}

fn enter_says(what: &What, all: &Sources) -> &'static str {
    match what {
        What::Sum(_) => "Copier",
        What::App(_) if all.window(what).is_some() => "Afficher",
        What::Command(i) if !COMMANDS[*i].opens() => "Exécuter",
        What::Web => "Rechercher",
        What::Act(_) => "Choisir",
        _ => "Ouvrir",
    }
}

fn foot_says(what: &What, s: &Session, all: &Sources) -> String {
    match what {
        What::File(f) => f.path.clone(),
        What::Act(_) => t("Échap pour revenir").into(),
        What::App(_) => all.app(what).map_or("", |a| a.cat.label()).into(),
        _ if s.field.text().is_empty() => t("Suggestions").into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_completes_what_is_typed() {
        assert_eq!(completion("éd", "Éditeur").as_deref(), Some("iteur"));
        assert_eq!(completion("chrome", "Chrome"), None);
        assert_eq!(completion("chat", "Chrome"), None);
    }
}
