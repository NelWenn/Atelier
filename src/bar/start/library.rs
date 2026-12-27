//! Every app: by letter, by category, and the grids that scroll them.

use super::*;
use crate::bar::center::{DIM, ISLAND, NONE, SUB, WHITE, rgba};

impl Ui<'_> {
    // The content's offset within a scrolling area; draws the area's thin bar.
    fn scroll(&mut self, r: D2D_RECT_F, content: f32) -> f32 {
        let room = r.bottom - r.top;
        self.scroll_max = (content - room).max(0.0);
        let at = self.s.scroll.get().clamp(0.0, self.scroll_max);
        if self.scroll_max > 0.0 {
            let long = (room * room / content).max(28.0);
            let y = r.top + (room - long) * at / self.scroll_max;
            self.card(rect(r.right + 3.0, y, 3.0, long), 1.5, rgba(1.0, 1.0, 1.0, 0.22), NONE, None);
        }
        at
    }

    // A line of a scrolling area melts away near the edge it leaves by.
    fn melted(&mut self, area: D2D_RECT_F, y: f32, draw: impl FnOnce(&mut Self)) {
        let at = self.s.scroll.get();
        let below = if at < self.scroll_max - 1.0 { ((area.bottom - y) / 36.0).clamp(0.0, 1.0) } else { 1.0 };
        let above = if at > 1.0 { ((y - area.top) / 20.0).clamp(0.0, 1.0) } else { 1.0 };
        let was = self.alpha;
        self.alpha *= below.min(above);
        draw(self);
        self.alpha = was;
    }

    fn line(&mut self, area: D2D_RECT_F, r: D2D_RECT_F, draw: impl FnOnce(&mut Self, D2D_RECT_F)) {
        if r.bottom > area.top && r.top < area.bottom {
            self.melted(area, (r.top + r.bottom) / 2.0, |ui| draw(ui, r));
        }
    }

    pub(super) fn grid(&mut self, area: D2D_RECT_F, apps: &[usize], cols: usize, row: f32, icon: f32) {
        let w = (area.right - area.left) / cols as f32;
        let up = self.scroll(area, apps.len().div_ceil(cols) as f32 * row);
        self.clip(area);
        for (i, &app) in apps.iter().enumerate() {
            let r = rect(area.left + (i % cols) as f32 * w, area.top + (i / cols) as f32 * row - up, w, row);
            self.line(area, r, |ui, r| ui.tile(r, app, icon, Ctl::App(app as u16)));
        }
        self.unclip();
    }

    fn app_row(&mut self, r: D2D_RECT_F, app: usize) {
        if let Some(a) = self.d.apps.get(app) {
            self.row(r, &a.id, &a.name, 30.0, None, Ctl::App(app as u16));
        }
    }

    // From A to Z, each letter over its apps.
    pub(super) fn letters(&mut self, area: D2D_RECT_F, cols: usize) {
        const HEAD: f32 = 28.0;
        const ROW: f32 = 42.0;
        let d = self.d;
        let blocks: Vec<&[start::Entry]> = d.apps.chunk_by(|a, b| a.letter() == b.letter()).collect();
        let tall = |b: &[start::Entry]| HEAD + b.len().div_ceil(cols) as f32 * ROW;
        let up = self.scroll(area, blocks.iter().map(|b| tall(b)).sum());
        let (mut y, mut at, w) = (area.top - up, 0, (area.right - area.left) / cols as f32);
        self.clip(area);
        for b in blocks {
            let letter = b[0].letter().to_string();
            self.line(area, rect(area.left + 12.0, y, 60.0, HEAD), |ui, r| ui.text(r, letter, Font::Title, DIM, Align::Lead));
            for i in 0..b.len() {
                let r = rect(area.left + (i % cols) as f32 * w, y + HEAD + (i / cols) as f32 * ROW, w, ROW);
                self.line(area, r, |ui, r| ui.app_row(r, at + i));
            }
            (y, at) = (y + tall(b), at + b.len());
        }
        self.unclip();
    }

    // Categories that open in place, one at a time.
    pub(super) fn folds(&mut self, area: D2D_RECT_F) {
        const HEAD: f32 = 44.0;
        const ROW: f32 = 42.0;
        let groups: Vec<(usize, Vec<usize>, f32)> = Category::ALL
            .into_iter()
            .enumerate()
            .map(|(i, c)| (i, self.d.of(c), self.s.groups[i].get().clamp(0.0, 1.0)))
            .filter(|(_, apps, _)| !apps.is_empty())
            .collect();
        let up = self.scroll(area, groups.iter().map(|(_, a, k)| HEAD + a.len() as f32 * ROW * k).sum());
        let (mut y, w) = (area.top - up, area.right - area.left);
        self.clip(area);
        for (i, apps, k) in groups {
            self.line(area, rect(area.left, y, w, HEAD), |ui, r| {
                ui.spot(r, 12.0, Ctl::Group(i as u8));
                ui.text(rect(r.left + 12.0, r.top, w - 90.0, HEAD), Category::ALL[i].label(), Font::Title, WHITE, Align::Lead);
                ui.text(rect(r.right - 76.0, r.top, 40.0, HEAD), apps.len().to_string(), Font::Body, SUB, Align::Trail);
                ui.glyph(if k > 0.5 { icon::DOWN } else { icon::RIGHT }, r.right - 20.0, r.top + HEAD / 2.0, 16.0, SUB);
            });
            if k > 0.002 {
                let open = rect(area.left, y + HEAD, w, apps.len() as f32 * ROW * k);
                self.clip(open);
                let was = self.alpha;
                self.alpha *= k;
                for (n, &app) in apps.iter().enumerate() {
                    self.line(area, rect(area.left, open.top + n as f32 * ROW, w, ROW), |ui, r| ui.app_row(r, app));
                }
                self.alpha = was;
                self.unclip();
            }
            y += HEAD + apps.len() as f32 * ROW * k;
        }
        self.unclip();
    }

    // Four icons in a square, as a category shows itself.
    pub(super) fn four<'k>(&mut self, cx: f32, cy: f32, keys: impl Iterator<Item = (&'k str, &'k str)>, icon: f32) {
        const GAP: f32 = 12.0;
        for (i, (key, name)) in keys.take(4).enumerate() {
            let x = cx + if i % 2 == 0 { -icon - GAP / 2.0 } else { GAP / 2.0 };
            let y = cy + if i < 2 { -icon - GAP / 2.0 } else { GAP / 2.0 };
            self.app_icon(rect(x, y, icon, icon), key, name);
        }
    }

    // A category as a box of its first apps.
    pub(super) fn boxed(&mut self, r: D2D_RECT_F, cat: Category, icon: f32) {
        let i = Category::ALL.iter().position(|c| *c == cat).unwrap_or(0);
        self.card(r, 18.0, ISLAND, crate::bar::center::ISLAND_LINE, Some(Ctl::Cat(i as u8)));
        let d = self.d;
        let apps = d.apps.iter().filter(|a| a.cat == cat).map(|a| (a.id.as_str(), a.name.as_str()));
        self.four((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, apps, icon);
    }

    // A view opened from the home screen: the way back, its title, its content.
    pub(super) fn inside(&mut self, r: D2D_RECT_F, view: View, cols: usize) {
        self.card(rect(r.left, r.top, 40.0, 40.0), 20.0, ISLAND, NONE, Some(Ctl::Back));
        self.glyph(icon::LEFT, r.left + 20.0, r.top + 20.0, 18.0, WHITE);
        let title = match view {
            View::Cat(c) => c.label(),
            View::Recents => t("Récents"),
            _ => t("Toutes les applications"),
        };
        self.text(rect(r.left + 54.0, r.top, 400.0, 40.0), title, Font::Section, WHITE, Align::Lead);
        let area = D2D_RECT_F { top: r.top + 52.0, ..r };
        match view {
            View::Cat(c) => self.grid(area, &self.d.of(c), cols, 112.0, 52.0),
            View::Recents => self.recents(area, 60.0, 40.0),
            _ => self.letters(area, 3),
        }
    }
}
