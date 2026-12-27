//! The builder every style draws with: shapes, texts, icons and the controls they carry.

use super::*;
use crate::bar::center::{BUTTON, DARK, DIM, ISLAND, ISLAND_LINE, NONE, SUB, WHITE, faded, mix, rgba};
use crate::bar::popups::menu::LENS;
use std::borrow::Cow;

const PERSON: &str = "M12 4.5a3.8 3.8 0 1 0 0 7.6a3.8 3.8 0 1 0 0-7.6zM4.8 20c.6-3.7 3.5-5.6 7.2-5.6s6.6 1.9 7.2 5.6";
const CROSS: &str = "M7 7l10 10M17 7L7 17";

pub(super) struct Ui<'a> {
    items: Vec<Item<Ctl>>,
    hits: Vec<(Ctl, D2D_RECT_F)>,
    pub s: &'a Start,
    pub d: &'a Data,
    pub f: &'a Shown<'a>,
    // Shapes of a later group rise a beat later as the menu opens.
    pub group: u8,
    pub alpha: f32,
    pub shift: (f32, f32),
    clips: Vec<D2D_RECT_F>,
    pub(super) scroll_max: f32,
    pub(super) grid_at: (f32, f32),
}

pub(super) struct Done {
    pub items: Vec<Item<Ctl>>,
    pub hits: Vec<(Ctl, D2D_RECT_F)>,
    pub scroll_max: f32,
    pub grid_at: (f32, f32),
}

impl<'a> Ui<'a> {
    pub fn new(mut items: Vec<Item<Ctl>>, mut hits: Vec<(Ctl, D2D_RECT_F)>, s: &'a Start, d: &'a Data, f: &'a Shown<'a>) -> Ui<'a> {
        items.clear();
        hits.clear();
        Ui { items, hits, s, d, f, group: 0, alpha: 1.0, shift: (0.0, 0.0), clips: Vec::new(), scroll_max: 0.0, grid_at: s.grid_at }
    }

    pub fn finish(self) -> Done {
        Done { items: self.items, hits: self.hits, scroll_max: self.scroll_max, grid_at: self.grid_at }
    }

    fn at(&self, r: D2D_RECT_F) -> D2D_RECT_F {
        let (x, y) = self.shift;
        D2D_RECT_F { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }
    }

    fn push(&mut self, r: D2D_RECT_F, prim: Prim, ctl: Option<Ctl>) {
        if self.alpha > 0.002 && self.clips.last().is_none_or(|c| meet(r, *c).is_some()) {
            self.items.push(Item { prim, ctl, group: self.group });
        }
    }

    pub fn clip(&mut self, r: D2D_RECT_F) {
        let r = self.at(r);
        let r = self.clips.last().map_or(r, |c| meet(r, *c).unwrap_or(rect(r.left, r.top, 0.0, 0.0)));
        self.clips.push(r);
        self.items.push(Item { prim: Prim::Clip(Some(r)), ctl: None, group: self.group });
    }

    pub fn unclip(&mut self) {
        self.clips.pop();
        self.items.push(Item { prim: Prim::Clip(None), ctl: None, group: self.group });
    }

    // A control with nothing drawn of its own.
    pub fn touch(&mut self, r: D2D_RECT_F, ctl: Ctl) {
        let r = self.at(r);
        if self.alpha > 0.5
            && let Some(r) = self.clips.last().map_or(Some(r), |c| meet(r, *c))
        {
            self.hits.push((ctl, r));
        }
    }

    pub fn card(&mut self, r: D2D_RECT_F, radius: f32, fill: D2D1_COLOR_F, line: D2D1_COLOR_F, ctl: Option<Ctl>) {
        if let Some(c) = ctl {
            self.touch(r, c);
        }
        let line = if ctl.is_some() && ctl == self.s.sel { faded(WHITE, 0.6) } else { line };
        let (r, a) = (self.at(r), self.alpha);
        self.push(r, Prim::Card { r, radius, fill: faded(fill, a), line: faded(line, a), glow: 0.0 }, ctl);
    }

    // Filled with the user's accent.
    pub fn accent(&mut self, r: D2D_RECT_F, radius: f32, ctl: Option<Ctl>) {
        if let Some(c) = ctl {
            self.touch(r, c);
        }
        let r = self.at(r);
        self.push(r, Prim::Card { r, radius, fill: NONE, line: NONE, glow: self.alpha }, ctl);
    }

    // A raised box of the glass, as the modules sit on.
    pub fn plate(&mut self, r: D2D_RECT_F, ctl: Option<Ctl>) {
        self.card(r, 18.0, ISLAND, ISLAND_LINE, ctl);
    }

    // Bare until hovered.
    pub fn spot(&mut self, r: D2D_RECT_F, radius: f32, ctl: Ctl) {
        self.card(r, radius, NONE, NONE, Some(ctl));
    }

    pub fn text(&mut self, r: D2D_RECT_F, s: impl Into<Cow<'static, str>>, font: Font, color: D2D1_COLOR_F, align: Align) {
        let r = self.at(r);
        self.push(r, Prim::Text { r, s: s.into(), font, color: faded(color, self.alpha), align, wrap: false }, None);
    }

    pub fn glyph(&mut self, d: &'static str, cx: f32, cy: f32, size: f32, color: D2D1_COLOR_F) {
        let r = self.at(rect(cx - size / 2.0, cy - size / 2.0, size, size));
        let filled = [icon::PLAY, icon::PAUSE, icon::PREV, icon::NEXT].contains(&d);
        self.push(r, Prim::Icon { d, x: r.left, y: r.top, size, color: faded(color, self.alpha), filled }, None);
    }

    pub fn heading(&mut self, x: f32, y: f32, w: f32, s: &'static str) {
        self.text(rect(x, y, w, 24.0), t(s), Font::Section, WHITE, Align::Lead);
    }

    pub fn round(&mut self, cx: f32, cy: f32, size: f32, d: &'static str, ctl: Ctl) {
        self.card(rect(cx - size / 2.0, cy - size / 2.0, size, size), size / 2.0, NONE, NONE, Some(ctl));
        self.glyph(d, cx, cy, (size * 0.46).round(), WHITE);
    }

    // An app's or a file's icon, or its first letter until it is loaded.
    pub fn app_icon(&mut self, r: D2D_RECT_F, key: &str, name: &str) {
        let at = self.at(r);
        match self.d.icon(key) {
            Some((key, icon)) => {
                let (key, icon) = (key.clone(), icon.clone());
                self.push(at, Prim::Image { r: at, icon, key, alpha: self.alpha }, None);
            }
            None => {
                self.card(r, (r.right - r.left) * 0.26, BUTTON, NONE, None);
                let letter: String = name.chars().next().into_iter().flat_map(char::to_uppercase).collect();
                self.text(r, letter, Font::Section, SUB, Align::Center);
            }
        }
    }

    // An icon with its name under it; the icon rises as the pointer comes.
    pub fn tile(&mut self, r: D2D_RECT_F, app: usize, icon: f32, ctl: Ctl) {
        let Some(a) = self.d.apps.get(app) else { return };
        self.spot(rect(r.left + 3.0, r.top, r.right - r.left - 6.0, r.bottom - r.top), 18.0, ctl);
        let cx = (r.left + r.right) / 2.0;
        let top = (r.top + r.bottom - icon - 26.0) / 2.0 - 2.0 * self.s.lit(ctl);
        let k = if self.s.pressed == Some(ctl) { icon * 0.94 } else { icon };
        self.app_icon(rect(cx - k / 2.0, top + (icon - k) / 2.0, k, k), &a.id, &a.name);
        let y = (r.top + r.bottom + icon - 26.0) / 2.0 + 9.0;
        self.text(rect(r.left + 7.0, y, r.right - r.left - 14.0, 17.0), a.name.clone(), Font::Menu, WHITE, Align::Center);
    }

    // An icon, a name, and a quiet note at the end.
    pub fn row(&mut self, r: D2D_RECT_F, key: &str, name: &str, icon: f32, note: Option<Cow<'static, str>>, ctl: Ctl) {
        self.spot(r, 12.0, ctl);
        let cy = (r.top + r.bottom) / 2.0;
        self.app_icon(rect(r.left + 8.0, cy - icon / 2.0, icon, icon), key, name);
        let mut right = r.right - 10.0;
        if let Some(note) = note {
            let w = (self.f.measure)(&note, Font::Body);
            self.text(rect(right - w, r.top, w, r.bottom - r.top), note, Font::Body, SUB, Align::Trail);
            right -= w + 10.0;
        }
        let x = r.left + 8.0 + icon + 12.0;
        self.text(rect(x, r.top, right - x, r.bottom - r.top), name.to_owned(), Font::Menu, WHITE, Align::Lead);
    }

    // Typing always lands here: the field shows it.
    pub fn search(&mut self, r: D2D_RECT_F) {
        let (h, query) = (r.bottom - r.top, &self.s.query);
        let line = if query.is_empty() { ISLAND_LINE } else { rgba(1.0, 1.0, 1.0, 0.3) };
        self.card(r, h / 2.0, ISLAND, line, Some(Ctl::Search));
        let cy = (r.top + r.bottom) / 2.0;
        self.glyph(LENS, r.left + 28.0, cy, 18.0, WHITE);
        let field = rect(r.left + 50.0, r.top, r.right - r.left - 100.0, h);
        if query.is_empty() {
            return self.text(field, t("Rechercher une application ou un fichier"), Font::Field, SUB, Align::Lead);
        }
        let w = (self.f.measure)(query, Font::Field).min(field.right - field.left);
        self.text(field, query.clone(), Font::Field, WHITE, Align::Lead);
        self.accent(rect(field.left + w + 1.0, cy - 9.0, 2.0, 18.0), 1.0, None);
        self.round(r.right - 26.0, cy, 28.0, CROSS, Ctl::Clear);
    }

    // The account: its picture, or a silhouette; its name when there is room.
    pub fn account(&mut self, x: f32, cy: f32, size: f32, name: f32) {
        let whole = if name > 0.0 { size + 12.0 + (self.f.measure)(&self.d.name, Font::Title).min(name) + 14.0 } else { size };
        self.card(rect(x, cy - size / 2.0, whole, size), size / 2.0, NONE, NONE, Some(Ctl::Account));
        let pic = rect(x + 4.0, cy - size / 2.0 + 4.0, size - 8.0, size - 8.0);
        match &self.d.picture {
            Some(icon) => {
                let r = self.at(pic);
                self.push(r, Prim::Image { r, icon: icon.clone(), key: "start:account".into(), alpha: self.alpha }, None);
            }
            None => {
                self.card(pic, (size - 8.0) / 2.0, rgba(1.0, 1.0, 1.0, 0.13), NONE, None);
                self.glyph(PERSON, x + size / 2.0, cy, (size * 0.44).round(), WHITE);
            }
        }
        if name > 0.0 {
            self.text(
                rect(x + size + 6.0, cy - size / 2.0, whole - size - 12.0, size),
                self.d.name.clone(),
                Font::Title,
                WHITE,
                Align::Lead,
            );
        }
    }

    // The open menu of choices: over the power button, or where the right click was.
    pub fn sheet(&mut self) {
        const ROW: f32 = 38.0;
        let (s, k) = (self.s, self.s.sheet_in.get().clamp(0.0, 1.0));
        if k <= 0.002 {
            return;
        }
        let rows = s.sheet.rows(self.d);
        let wide = rows.iter().map(|(name, ..)| (self.f.measure)(t(name), Font::Menu)).fold(0.0, f32::max);
        let (w, h, at) = (wide + 72.0, rows.len() as f32 * ROW + 12.0, s.sheet_at);
        let holds = |r: &&D2D_RECT_F| at.0 >= r.left && at.0 < r.right && at.1 >= r.top && at.1 < r.bottom;
        let (x, y, room) = match s.sheet {
            Sheet::Power => (at.0 - w, at.1 - h, &s.slabs[0]),
            _ => (at.0, at.1, s.slabs.iter().find(holds).unwrap_or(&s.slabs[0])),
        };
        let (x, y) = (x.min(room.right - 10.0 - w).max(room.left + 10.0), y.min(room.bottom - 10.0 - h).max(room.top + 10.0));
        let (was, shift) = (self.alpha, self.shift);
        (self.alpha, self.shift.1) = (k, shift.1 + 8.0 * (1.0 - k));
        let r = rect(x, y, w, h);
        self.card(r, 16.0, faded(DARK, 0.97), rgba(1.0, 1.0, 1.0, 0.14), None);
        self.touch(r, Ctl::Sheet);
        for (i, (name, d, ctl)) in rows.into_iter().enumerate() {
            let r = rect(x + 6.0, y + 6.0 + i as f32 * ROW, w - 12.0, ROW);
            self.spot(r, 10.0, ctl);
            self.glyph(d, r.left + 21.0, r.top + ROW / 2.0, 17.0, WHITE);
            self.text(rect(r.left + 42.0, r.top, w - 58.0, ROW), t(name), Font::Menu, WHITE, Align::Lead);
        }
        (self.alpha, self.shift) = (was, shift);
    }

    // Choices side by side, the thumb gliding under the chosen one.
    pub fn segments(&mut self, r: D2D_RECT_F, names: &[&'static str], at: f32, ctl: fn(u8) -> Ctl) {
        let (h, w) = (r.bottom - r.top, (r.right - r.left - 8.0) / names.len() as f32);
        let round = h / 2.0;
        self.card(r, round, ISLAND, ISLAND_LINE, None);
        self.card(rect(r.left + 4.0 + at * w, r.top + 4.0, w, h - 8.0), round - 4.0, rgba(1.0, 1.0, 1.0, 0.14), NONE, None);
        for (i, name) in names.iter().enumerate() {
            let cell = rect(r.left + 4.0 + i as f32 * w, r.top + 4.0, w, h - 8.0);
            self.spot(cell, round - 4.0, ctl(i as u8));
            let on = (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
            self.text(cell, t(name), Font::Title, mix(SUB, WHITE, on), Align::Center);
        }
    }

    pub fn art(&mut self, r: D2D_RECT_F, radius: f32) {
        let r = self.at(r);
        self.push(r, Prim::Art { r, radius, alpha: self.alpha }, None);
    }

    // What the query finds: apps, recent files, then a search through every file.
    pub fn results(&mut self, r: D2D_RECT_F) {
        const ROW: f32 = 48.0;
        let (was, shift) = (self.alpha, self.shift);
        let k = self.s.view_in.get().clamp(0.0, 1.0);
        (self.alpha, self.shift.1) = (was * k, shift.1 + 8.0 * (1.0 - k));
        let line = |i: usize| rect(r.left, r.top + i as f32 * ROW, r.right - r.left, ROW);
        let room = (((r.bottom - r.top) / ROW) as usize).saturating_sub(1);
        let shown = self.s.found.len().min(room);
        for (i, found) in self.s.found.iter().take(shown).enumerate() {
            match *found {
                Found::App(a) => {
                    if let Some(app) = self.d.apps.get(a) {
                        self.row(line(i), &app.id, &app.name, 32.0, Some(app.cat.label().into()), Ctl::App(a as u16));
                    }
                }
                Found::File(f) => {
                    if let Some(file) = self.d.recents.get(f) {
                        self.row(line(i), &file.path, &file.name, 32.0, Some(modules::ago(file.when).into()), Ctl::File(f as u8));
                    }
                }
            }
        }
        let last = line(shown);
        self.spot(last, 12.0, Ctl::Everywhere);
        self.glyph(LENS, last.left + 24.0, last.top + ROW / 2.0, 18.0, DIM);
        let says = paint::fill_in(t("Rechercher « {} » dans tous les fichiers"), &[self.s.query.trim()]);
        self.text(rect(last.left + 52.0, last.top, last.right - last.left - 62.0, ROW), says, Font::Menu, SUB, Align::Lead);
        (self.alpha, self.shift) = (was, shift);
    }

    // The current view's content fades in as it takes its place.
    pub fn arriving(&mut self, draw: impl FnOnce(&mut Self)) {
        let (was, shift) = (self.alpha, self.shift);
        let k = self.s.view_in.get().clamp(0.0, 1.0);
        (self.alpha, self.shift.1) = (was * k, shift.1 + 8.0 * (1.0 - k));
        draw(self);
        (self.alpha, self.shift) = (was, shift);
    }
}

fn meet(a: D2D_RECT_F, b: D2D_RECT_F) -> Option<D2D_RECT_F> {
    let r = D2D_RECT_F { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) };
    (r.right > r.left && r.bottom > r.top).then_some(r)
}
