//! The open leaf: its header, reset and fold.

use super::*;

pub(crate) const HEAD: f32 = 64.0;
pub(crate) const INNER: f32 = 24.0;
pub(crate) const LEAF_RADIUS: f32 = 16.0;
const BUTTON_H: f32 = 32.0;

fn leaf_info(leaf: Leaf) -> (&'static str, &'static str, &'static str) {
    match leaf {
        Leaf::Cat(page, i) => CATS[page].get(i).map_or(("", "", ""), |c| (c.name, c.about, c.glyph)),
        Leaf::Item(item) => {
            let (name, about) = items::info(item);
            let glyph = match item {
                Item::Widget(w) => items::glyph(w),
                Item::Start => "\u{E80F}",
                Item::Apps => "\u{E71D}",
                Item::Clock => "\u{E823}",
                Item::Separator(_) => "\u{E738}",
            };
            (name, about, glyph)
        }
    }
}

impl App {
    pub(crate) fn head_buttons(&self, r: D2D_RECT_F) -> [(Ctl, D2D_RECT_F); 2] {
        let f = &self.fonts;
        let y = r.top + (HEAD - BUTTON_H) / 2.0;
        let fold = rect(r.right - INNER - BUTTON_H, y, r.right - INNER, y + BUTTON_H);
        let w = (f.width(t("Rétablir"), &f.line_sm) + 40.0).round();
        [(Ctl::Fold, fold), (Ctl::Reset, rect(fold.left - 8.0 - w, y, fold.left - 8.0, y + BUTTON_H))]
    }

    pub(crate) fn fold(&mut self) {
        match self.sect() {
            WIDGETS => self.s.selected = None,
            sect => self.cat[sect] = None,
        }
    }

    pub(crate) fn resettable(&self, leaf: Leaf) -> bool {
        let mut cfg = self.s.cfg.clone();
        reset(&mut cfg, leaf);
        cfg != self.s.cfg
    }

    pub(crate) fn reset_leaf(&mut self) {
        if let Some(leaf) = self.leaf() {
            let size = self.s.cfg.size;
            reset(&mut self.s.cfg, leaf);
            let to = std::mem::replace(&mut self.s.cfg.size, size);
            self.set_size(to);
            self.commit();
        }
    }

    pub(crate) fn draw_drawer(&self, p: &Paint) {
        let pal = self.pal();
        let g = self.geo_now();
        let s = g.stage;
        p.transform(Matrix3x2::identity());
        let edge = match self.dock_edge() {
            Edge::Bottom | Edge::Top => rect(s.left, s.bottom, s.right, s.bottom + 1.0),
            Edge::Left => rect(s.right, s.top, s.right + 1.0, s.bottom),
            Edge::Right => rect(s.left - 1.0, s.top, s.left, s.bottom),
        };
        p.fill(edge, 0.0, pal.rule);
        let open = g.leaf.right - g.leaf.left > 2.0 && g.leaf.bottom - g.leaf.top > 2.0;
        if open {
            let grip = self.grip(&g);
            let hover = self.anim(Ctl::Grip).hover.get();
            let (cx, cy) = (mid(grip).0, mid(grip).1);
            let pill = if self.dock_edge().vertical() {
                rect(cx - 2.0, cy - 22.0, cx + 2.0, cy + 22.0)
            } else {
                rect(cx - 22.0, s.bottom + 6.0, cx + 22.0, s.bottom + 10.0)
            };
            let pill = if self.dock_edge() == Edge::Right {
                rect(s.left - 10.0, pill.top, s.left - 6.0, pill.bottom)
            } else if self.dock_edge() == Edge::Left {
                rect(s.right + 6.0, pill.top, s.right + 10.0, pill.bottom)
            } else {
                pill
            };
            p.fill(pill, 2.0, fade(pal.text, 0.24 + 0.3 * hover));
            p.fill(g.leaf, LEAF_RADIUS, pal.surface);
            self.draw_leaf(p, g.leaf);
        }
        if self.module == 0 {
            self.draw_rail(p, g.rail);
        }
        self.draw_tiles(p, &g, open);
    }

    fn draw_leaf(&self, p: &Paint, r: D2D_RECT_F) {
        let Some(leaf) = self.shown.or(self.pages.leaving.map(|l| l.0)) else { return };
        p.clip(r);
        self.draw_leaf_in(p, r, leaf);
        p.unclip();
    }

    fn draw_leaf_in(&self, p: &Paint, r: D2D_RECT_F, leaf: Leaf) {
        let (f, pal) = (&self.fonts, self.pal());
        let (name, about, glyph) = leaf_info(leaf);
        let accent = self.accent_ink();
        let icon = rect(r.left + INNER, r.top + 16.0, r.left + INNER + 32.0, r.top + 48.0);
        p.fill(icon, 8.0, fade(accent, 0.16));
        p.outline(icon, 8.0, fade(accent, 0.35));
        p.text(glyph, &f.glyph, icon, accent);
        let x = icon.right + 12.0;
        let buttons = self.head_buttons(r);
        let free = buttons[1].1.left - 16.0;
        p.text(t(name), &f.title, rect(x, r.top + 13.0, free, r.top + 33.0), pal.text);
        p.text(t(about), &f.detail, rect(x, r.top + 33.0, free, r.top + 51.0), pal.muted);
        if self.tryable(leaf) {
            let hint = t(match self.module {
                CC_MODULE => "Survolez une option pour l'essayer sur le panneau",
                START_MODULE => "Survolez une option pour l'essayer sur le menu",
                LAUNCHER_MODULE => "Survolez une option pour l'essayer sur la barre de recherche",
                _ => "Survolez une option pour l'essayer sur la barre",
            });
            let title = f.width(t(name), &f.title).max(f.width(t(about), &f.detail));
            if x + title + 32.0 + f.width(hint, &f.detail) < free {
                p.text(hint, &f.detail_end, rect(x + title + 32.0, r.top + 22.0, free, r.top + 42.0), pal.muted);
            }
        }
        for &(c, b) in &buttons {
            self.draw_head_button(p, c, b, leaf);
        }
        let clip = rect(r.left, r.top + HEAD - 4.0, r.right, r.bottom - 4.0);
        p.clip(clip);
        if let (Some((_, scroll, rise)), Some(l)) = (self.pages.leaving, &self.gone) {
            self.draw_page(p, l, scroll, rise, self.pages.leave.get(), false, clip);
        }
        if let Some((_, l)) = &self.laid {
            self.draw_page(p, l, self.scroll.get(), self.pages.rise.get(), self.pages.enter.get(), true, clip);
        }
        p.unclip();
        let area = self.leaf_area();
        let max = (self.length.get() - area.bottom).max(0.0);
        if max > 0.0 {
            let room = clip.bottom - clip.top - 8.0;
            let thumb = (room * room / (room + max)).max(32.0);
            let y = clip.top + 4.0 + self.scroll.get().clamp(0.0, max) / max * (room - thumb);
            p.fill(rect(r.right - 8.0, y, r.right - 5.0, y + thumb), 1.5, fade(pal.text, 0.3));
        }
    }

    fn draw_head_button(&self, p: &Paint, c: Ctl, r: D2D_RECT_F, leaf: Leaf) {
        let (f, pal) = (&self.fonts, self.pal());
        let a = self.anim(c);
        let (hover, press) = (a.hover.get(), a.press.get());
        let (cx, cy) = mid(r);
        let k = 1.0 - (1.0 - SQUEEZE) * press;
        p.transform(Matrix3x2::scale_around(k, k, Vector2::new(cx, cy)));
        let live = c != Ctl::Reset || (self.shown == Some(leaf) && self.reset_live);
        p.fill(r, 8.0, pal.button);
        if hover > 0.002 && live {
            p.fill(r, 8.0, fade(pal.hover, hover));
        }
        p.outline(r, 8.0, pal.button_border);
        let ink = if live { pal.text } else { fade(pal.text, 0.4) };
        match c {
            Ctl::Fold => {
                let turn = match self.dock_edge() {
                    Edge::Bottom | Edge::Top => 0.0,
                    Edge::Left => -90.0,
                    Edge::Right => 90.0,
                };
                p.turned(turn, Vector2::new(cx, cy), || p.text(G_CHEVRON, &f.icon, r, ink));
            }
            _ => {
                p.text(G_RESET, &f.icon, rect(r.left + 10.0, r.top, r.left + 26.0, r.bottom), ink);
                p.text(t("Rétablir"), &f.line_sm, rect(r.left + 30.0, r.top, r.right - 8.0, r.bottom), ink);
            }
        }
        p.transform(Matrix3x2::identity());
    }

    fn tryable(&self, leaf: Leaf) -> bool {
        match leaf {
            Leaf::Item(item) => {
                options::owner(item).is_some_and(|o| !options::values(o, "style").is_empty()) || matches!(item, Item::Start | Item::Apps)
            }
            Leaf::Cat(page, i) => {
                matches!((page, i), (APPARENCE, 0 | 1 | 2 | 4) | (BARRE, 0) | (CC_SECT, 0 | 2) | (START_SECT, 0) | (LAUNCHER_SECT, 0))
            }
        }
    }
}
