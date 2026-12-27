//! The rail of sections and the tiles of the dock.

use super::*;

pub(crate) const TILE_RADIUS: f32 = 12.0;
const SECTION_GLYPHS: [&str; PAGES.len()] = ["\u{E8A9}", "\u{E771}", "\u{E71D}", "\u{E770}"];

fn tile_rect(r: D2D_RECT_F, i: usize, upright: bool, scroll: f32) -> D2D_RECT_F {
    let k = i as f32;
    if upright {
        let y = (r.top + k * (TILE_H + GAP) - scroll).round();
        return rect(r.left, y, r.right, y + TILE_H);
    }
    let w = ((r.right - r.left + GAP) / 5.0 - GAP).max(TILE_W);
    let x = r.left + k * (w + GAP) - scroll;
    rect(x.round(), r.top, (x + w).round(), r.bottom)
}

fn tiles_over(r: D2D_RECT_F, n: usize, upright: bool) -> f32 {
    let last = tile_rect(r, n.saturating_sub(1), upright, 0.0);
    if upright { (last.bottom - r.bottom).max(0.0) } else { (last.right - r.right).max(0.0) }
}

pub(crate) fn rail_rows(r: D2D_RECT_F) -> [D2D_RECT_F; PAGES.len()] {
    std::array::from_fn(|i| {
        let y = r.top + 4.0 + i as f32 * ROW;
        rect(r.left + 4.0, y, r.right - 4.0, y + ROW)
    })
}

impl App {
    pub(crate) fn tile_count(&self) -> usize {
        let sect = self.sect();
        if sect == WIDGETS { 1 + self.s.cfg.layout.len() } else { CATS[sect].len() }
    }

    pub(crate) fn tile_at(&self, i: usize) -> Option<Tile> {
        match (self.sect(), i) {
            (WIDGETS, 0) => Some(Tile::Add),
            (WIDGETS, i) => self.s.cfg.layout.get(i - 1).map(|&item| Tile::Item(item)),
            (page, i) => (i < CATS[page].len()).then_some(Tile::Cat(i)),
        }
    }

    fn open_tile(&self) -> Option<Tile> {
        match self.leaf()? {
            Leaf::Item(item) => Some(Tile::Item(item)),
            Leaf::Cat(_, i) => Some(Tile::Cat(i)),
        }
    }

    pub(crate) fn tile_place(&self, g: &Geo, i: usize, scroll: f32) -> D2D_RECT_F {
        tile_rect(g.tiles, i, self.dock_edge().vertical(), scroll)
    }

    pub(crate) fn dock_max(&self) -> f32 {
        tiles_over(self.geo().tiles, self.tile_count(), self.dock_edge().vertical())
    }

    pub(crate) fn scroll_dock(&mut self, delta: f32, direct: bool) -> bool {
        let Some((x, y)) = self.mouse else { return false };
        if !inside(&self.geo().tiles, x, y) {
            return false;
        }
        let max = self.dock_max();
        let to = ((if direct { self.dock_scroll.get() } else { self.dock_scroll.target() }) + delta).clamp(0.0, max);
        if direct {
            self.dock_scroll.snap(to)
        } else {
            self.dock_scroll.set(to)
        }
        self.update_hover();
        self.changed();
        true
    }

    pub(crate) fn reveal_tile(&mut self) {
        let Some(open) = self.open_tile() else { return };
        let Some(i) = (0..self.tile_count()).find(|&i| self.tile_at(i) == Some(open)) else { return };
        let g = self.geo();
        let upright = self.dock_edge().vertical();
        let r = self.tile_place(&g, i, 0.0);
        let (from, to, room) = if upright {
            (r.top - g.tiles.top, r.bottom - g.tiles.top, g.tiles.bottom - g.tiles.top)
        } else {
            (r.left - g.tiles.left, r.right - g.tiles.left, g.tiles.right - g.tiles.left)
        };
        let now = self.dock_scroll.target();
        let want = if from < now {
            from
        } else if to > now + room {
            to - room
        } else {
            now
        };
        self.dock_scroll.set(want.clamp(0.0, self.dock_max()));
    }

    pub(crate) fn open_tile_ctl(&mut self, tile: Tile) {
        match tile {
            Tile::Add => {
                self.open_panel(true);
                self.panel_held = self.panel_open;
                return;
            }
            Tile::Item(item) => {
                let open = self.s.selected != Some(item);
                self.s.selected = open.then_some(item);
                if open && item == Item::Widget(Widget::Folders) {
                    self.s.folders = items::pinned();
                }
            }
            Tile::Cat(i) => {
                let sect = self.sect();
                self.cat[sect] = (self.cat[sect] != Some(i)).then_some(i);
            }
        }
        self.reveal_tile();
    }

    pub(crate) fn draw_rail(&self, p: &Paint, r: D2D_RECT_F) {
        let (f, pal) = (&self.fonts, self.pal());
        p.fill(r, TILE_RADIUS, pal.tile);
        p.outline(r, TILE_RADIUS, pal.border);
        let [a, b] = self.pill.map(|v| v.get());
        let on = rect(r.left + 4.0, a.min(b), r.right - 4.0, a.max(b));
        p.fill(on, 8.0, fade(pal.text, 0.08));
        let (my, accent) = ((on.top + on.bottom) / 2.0, self.accent_ink());
        p.fill(rect(on.left + 2.0, my - 7.0, on.left + 5.0, my + 7.0), 1.5, accent);
        for (i, row) in rail_rows(r).into_iter().enumerate() {
            let shown = i == self.page;
            if !shown && self.nav[i].get() > 0.002 {
                p.fill(row, 8.0, fade(pal.hover, self.nav[i].get()));
            }
            let ink = if shown { pal.text } else { pal.muted };
            p.text(SECTION_GLYPHS[i], &f.icon, rect(row.left + 10.0, row.top, row.left + 26.0, row.bottom), ink);
            let n = self.counts[i];
            let badge = if n > 0 {
                let label = n.to_string();
                let bw = (f.width(&label, &f.small) + 10.0).max(18.0);
                let b = rect(row.right - 6.0 - bw, row.top + 5.0, row.right - 6.0, row.bottom - 5.0);
                p.fill(b, 9.0, accent);
                p.text(&label, &f.small, b, on_accent(accent));
                b.left - 6.0
            } else {
                row.right - 6.0
            };
            p.text(t(PAGES[i]), if shown { &f.strong_sm } else { &f.line_sm }, rect(row.left + 34.0, row.top, badge, row.bottom), ink);
        }
    }

    pub(crate) fn draw_tiles(&self, p: &Paint, g: &Geo, open: bool) {
        let n = self.tile_count();
        let scroll = self.dock_scroll.get();
        let room = g.tiles;
        let joined = if open { self.open_tile() } else { None };
        if let Some(i) = joined.and_then(|o| (0..n).find(|&i| self.tile_at(i) == Some(o))) {
            let r = self.tile_place(g, i, scroll);
            let along =
                if self.dock_edge().vertical() { rect(-1e4, room.top, 1e4, room.bottom) } else { rect(room.left, -1e4, room.right, 1e4) };
            p.clip(along);
            self.bridge(p, r, g.leaf);
            p.unclip();
        }
        p.clip(rect(room.left - 4.0, room.top - 4.0, room.right + 4.0, room.bottom + 4.0));
        for i in 0..n {
            let r = self.tile_place(g, i, scroll);
            let out = if self.dock_edge().vertical() {
                r.bottom < room.top || r.top > room.bottom
            } else {
                r.right < room.left || r.left > room.right
            };
            if out {
                continue;
            }
            if let Some(tile) = self.tile_at(i) {
                self.draw_tile(p, i, tile, r, joined == Some(tile));
            }
        }
        p.unclip();
        let max = self.dock_max();
        if max > 0.0 {
            let pal = self.pal();
            let along = if self.dock_edge().vertical() { room.bottom - room.top } else { room.right - room.left };
            let thumb = (along * along / (along + max)).max(32.0);
            let at = self.dock_scroll.get().clamp(0.0, max) / max * (along - thumb);
            let bar = if self.dock_edge().vertical() {
                rect(room.right + 4.0, room.top + at, room.right + 7.0, room.top + at + thumb)
            } else {
                rect(room.left + at, room.bottom + 5.0, room.left + at + thumb, room.bottom + 8.0)
            };
            p.fill(bar, 1.5, fade(pal.text, 0.25));
        }
    }

    fn bridge(&self, p: &Paint, t: D2D_RECT_F, leaf: D2D_RECT_F) {
        let pal = self.pal();
        let k = TILE_RADIUS;
        let fillet = |sq: D2D_RECT_F, (cx, cy): (f32, f32)| {
            p.fill(sq, 0.0, pal.surface);
            p.circle(cx, cy, k, pal.drawer, 0.0);
        };
        match self.dock_edge() {
            Edge::Bottom | Edge::Top => {
                p.fill(rect(t.left, leaf.bottom - LEAF_RADIUS, t.right, t.top + k), 0.0, pal.surface);
                if t.left - k >= leaf.left + LEAF_RADIUS {
                    fillet(rect(t.left - k, leaf.bottom - 1.0, t.left + 1.0, t.top), (t.left - k, t.top));
                }
                if t.right + k <= leaf.right - LEAF_RADIUS {
                    fillet(rect(t.right - 1.0, leaf.bottom - 1.0, t.right + k, t.top), (t.right + k, t.top));
                }
            }
            Edge::Left => {
                p.fill(rect(leaf.right - LEAF_RADIUS, t.top, t.left + k, t.bottom), 0.0, pal.surface);
                if t.top - k >= leaf.top + LEAF_RADIUS {
                    fillet(rect(leaf.right - 1.0, t.top - k, t.left, t.top + 1.0), (t.left, t.top - k));
                }
                if t.bottom + k <= leaf.bottom - LEAF_RADIUS {
                    fillet(rect(leaf.right - 1.0, t.bottom - 1.0, t.left, t.bottom + k), (t.left, t.bottom + k));
                }
            }
            Edge::Right => {
                p.fill(rect(t.right - k, t.top, leaf.left + LEAF_RADIUS, t.bottom), 0.0, pal.surface);
                if t.top - k >= leaf.top + LEAF_RADIUS {
                    fillet(rect(t.right, t.top - k, leaf.left + 1.0, t.top + 1.0), (t.right, t.top - k));
                }
                if t.bottom + k <= leaf.bottom - LEAF_RADIUS {
                    fillet(rect(t.right, t.bottom - 1.0, leaf.left + 1.0, t.bottom + k), (t.right, t.bottom + k));
                }
            }
        }
    }

    fn draw_tile(&self, p: &Paint, i: usize, tile: Tile, r: D2D_RECT_F, open: bool) {
        let (f, pal) = (&self.fonts, self.pal());
        let a = self.anim(Ctl::Tile(tile));
        let (hover, press) = (a.hover.get().clamp(0.0, 1.0), a.press.get());
        let lift = if open { 0.0 } else { 2.0 * hover };
        let (cx, cy) = mid(r);
        let k = 1.0 - (1.0 - SQUEEZE) * press;
        let mut m = Matrix3x2::scale_around(k, k, Vector2::new(cx, cy));
        m.m32 -= lift;
        p.transform(m);
        if open {
            p.fill(r, TILE_RADIUS, pal.surface);
            let side = match self.dock_edge() {
                Edge::Bottom | Edge::Top => rect(r.left, r.top, r.right, r.top + TILE_RADIUS),
                Edge::Left => rect(r.left, r.top, r.left + TILE_RADIUS, r.bottom),
                Edge::Right => rect(r.right - TILE_RADIUS, r.top, r.right, r.bottom),
            };
            p.fill(side, 0.0, pal.surface);
        } else {
            p.fill(r, TILE_RADIUS, pal.tile);
            if hover > 0.002 {
                p.fill(r, TILE_RADIUS, fade(pal.hover, hover));
            }
            p.outline(r, TILE_RADIUS, pal.border);
        }
        let art_h = if self.dock_edge().vertical() { 84.0 } else { 64.0 };
        let art = rect(r.left + 8.0, r.top + 8.0, r.right - 8.0, r.top + 8.0 + art_h);
        self.cached(p, Art::Tile(self.sect(), tile), art, |p, a| self.draw_art(p, tile, a));
        let x = r.left + 12.0;
        let name = t(self.tile_name(tile));
        let y = art.bottom + 8.0;
        let nw = f.width(name, &f.strong_sm).min(r.right - 28.0 - x);
        p.text(name, &f.strong_sm, rect(x, y, x + nw + 1.0, y + 18.0), pal.text);
        if self.tile_dots.get(i).copied().unwrap_or(false) {
            p.circle(x + nw + 9.0, y + 9.0, 3.5, self.accent_ink(), 0.0);
        }
        let value = if open { self.accent_ink() } else { pal.muted };
        p.text(self.tile_says.get(i).map_or("", String::as_str), &f.detail, rect(x, y + 18.0, r.right - 10.0, y + 34.0), value);
        p.transform(Matrix3x2::identity());
    }

    fn tile_name(&self, tile: Tile) -> &'static str {
        match tile {
            Tile::Add => "Ajouter",
            Tile::Item(item) => items::info(item).0,
            Tile::Cat(i) => CATS[self.sect()].get(i).map_or("", |c| c.name),
        }
    }
}
