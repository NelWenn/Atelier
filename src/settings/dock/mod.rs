//! The dock: window geometry, the leaf and its grip.

mod art;
mod categories;
mod leaf;
mod tiles;

use super::*;
pub(crate) use art::*;
pub(crate) use categories::*;
pub(crate) use leaf::*;
pub(crate) use tiles::*;

const RAIL_W: f32 = 164.0;
const DOCK_H: f32 = 120.0;
const TILE_W: f32 = 180.0;
const COLUMN_W: f32 = 180.0;
const TILE_H: f32 = 144.0;
const ROW: f32 = 28.0;
const ROOM: [f32; 2] = [128.0, 360.0];
const LEAF_LEAST: [f32; 2] = [160.0, 360.0];
const LEAF_WANT: [f32; 2] = [324.0, 560.0];
const LEAF_CC: [f32; 2] = [324.0, 476.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Leaf {
    Cat(usize, usize),
    Item(Item),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tile {
    Add,
    Item(Item),
    Cat(usize),
}

#[derive(Clone, Copy)]
pub(crate) struct Geo {
    pub(crate) stage: D2D_RECT_F,
    pub(crate) leaf: D2D_RECT_F,
    pub(crate) rail: D2D_RECT_F,
    pub(crate) tiles: D2D_RECT_F,
    range: (f32, f32),
}

// Without a rail, the tiles take its place. `want` is the leaf's preferred size across.
pub(crate) fn geo(w: f32, h: f32, edge: Edge, split: Option<f32>, open: bool, bar: f32, rail: bool) -> Geo {
    let upright = usize::from(edge.vertical());
    let least = (bar + ROOM[upright]).round();
    let want = if rail { LEAF_WANT } else { LEAF_CC };
    if upright == 0 {
        let dock = h - PAD - DOCK_H;
        let rail = rect(PAD, dock, PAD + if rail { RAIL_W } else { -GAP }, h - PAD);
        let tiles = rect(rail.right + GAP, dock, (w - PAD).max(rail.right + GAP + 1.0), h - PAD);
        let room = dock - GAP - PAD - TOP;
        let most = (room - LEAF_LEAST[0]).max(least);
        let across = if open { split.unwrap_or(room - want[0]).clamp(least, most) } else { (room + GAP).max(least) };
        let y = (TOP + across).round();
        let bottom = (dock - GAP).max(y + PAD);
        let leaf = if open { rect(PAD, y + PAD, w - PAD, bottom) } else { rect(PAD, bottom, w - PAD, bottom) };
        return Geo { stage: rect(0.0, TOP, w, y), leaf, rail, tiles, range: (least, most) };
    }
    let left = edge == Edge::Left;
    let col = if left { rect(w - PAD - COLUMN_W, TOP + PAD, w - PAD, h - PAD) } else { rect(PAD, TOP + PAD, PAD + COLUMN_W, h - PAD) };
    let rail = rect(col.left, col.top, col.right, col.top + if rail { DOCK_H } else { -GAP });
    let tiles = rect(col.left, rail.bottom + GAP, col.right, col.bottom.max(rail.bottom + GAP + 1.0));
    let room = w - COLUMN_W - 2.0 * PAD - GAP;
    let most = (room - LEAF_LEAST[1]).max(least);
    let across = if open { split.unwrap_or(room - want[1]).clamp(least, most) } else { (room + GAP).max(least) }.round();
    let (stage, leaf) = if left {
        let inner = (col.left - GAP).max(across + PAD);
        (
            rect(0.0, TOP, across, h),
            if open { rect(across + PAD, TOP + PAD, inner, h - PAD) } else { rect(inner, TOP + PAD, inner, h - PAD) },
        )
    } else {
        let x = w - across;
        let inner = (col.right + GAP).min(x - PAD);
        (rect(x, TOP, w, h), if open { rect(inner, TOP + PAD, x - PAD, h - PAD) } else { rect(inner, TOP + PAD, inner, h - PAD) })
    };
    Geo { stage, leaf, rail, tiles, range: (least, most) }
}

pub(crate) fn content(r: D2D_RECT_F) -> D2D_RECT_F {
    rect(r.left + INNER - CARD_PAD, r.top + HEAD, (r.right - INNER + CARD_PAD).max(r.left + INNER), (r.bottom - PAD).max(r.top + HEAD))
}

impl App {
    pub(crate) fn select(&mut self, i: usize) {
        if i != self.page && self.carry.is_none() && self.pressed.is_none() {
            self.open_panel(false);
            self.page = i;
            self.dock_scroll.snap(0.0);
            self.reveal_tile();
            if i == APPLICATIONS {
                self.load_apps();
            }
            if i == WIDGETS {
                self.wobble();
            }
            self.update_hover();
            self.changed();
        }
    }

    pub(crate) fn bar_room(&self) -> f32 {
        let cfg = &self.s.cfg;
        cfg.margin + cfg.opt("bar", "thickness").parse::<f32>().unwrap_or(62.0) * cfg.size
    }

    // The bar module sits on the bar's edge; the control centre on its panel's shape; the Start menu and the search bar on the left.
    pub(crate) fn dock_edge(&self) -> Edge {
        match self.module {
            CC_MODULE => self.cc_edge(),
            START_MODULE | LAUNCHER_MODULE => Edge::Left,
            _ => self.s.cfg.edge,
        }
    }

    // The section whose tiles and leaves show: the rail's, or the module's own.
    pub(crate) fn sect(&self) -> usize {
        match self.module {
            CC_MODULE => CC_SECT,
            START_MODULE => START_SECT,
            LAUNCHER_MODULE => LAUNCHER_SECT,
            _ => self.page,
        }
    }

    fn split_slot(&self) -> usize {
        usize::from(self.dock_edge().vertical()) + 2 * self.module
    }

    fn geo_open(&self, open: bool) -> Geo {
        let (w, h) = self.dims();
        let bar = self.module == 0;
        geo(w, h, self.dock_edge(), self.split[self.split_slot()], open, if bar { self.bar_room() } else { 0.0 }, bar)
    }

    pub(crate) fn geo(&self) -> Geo {
        self.geo_open(self.leaf().is_some())
    }

    pub(crate) fn geo_now(&self) -> Geo {
        let v = |i: usize| self.areas[i].get();
        Geo { stage: rect(v(0), v(1), v(2), v(3)), leaf: rect(v(4), v(5), v(6), v(7)), ..self.geo() }
    }

    pub(crate) fn leaf(&self) -> Option<Leaf> {
        if self.module > LAUNCHER_MODULE {
            return None;
        }
        let sect = self.sect();
        if sect == WIDGETS { self.s.selected.map(Leaf::Item) } else { self.cat[sect].map(|i| Leaf::Cat(sect, i)) }
    }

    pub(crate) fn page_layout(&self) -> Option<(Leaf, &Layout)> {
        self.laid.as_ref().map(|(leaf, l)| (*leaf, l))
    }

    pub(crate) fn leaf_area(&self) -> D2D_RECT_F {
        content(self.geo_open(true).leaf)
    }

    pub(crate) fn drawer_hit(&self, x: f32, y: f32) -> Option<Hit> {
        let g = self.geo();
        if self.leaf().is_some() {
            if inside(&self.grip(&g), x, y) {
                return Some(Hit::Ctl(Ctl::Grip));
            }
            if inside(&g.leaf, x, y) {
                if let Some(&(c, _)) = self.head_buttons(g.leaf).iter().find(|(_, r)| inside(r, x, y)) {
                    return Some(Hit::Ctl(c));
                }
                return self.page_hit(&g, x, y);
            }
        }
        if self.module == 0 && inside(&g.rail, x, y) {
            let i = ((y - g.rail.top - 4.0) / ROW).floor();
            return (i >= 0.0 && (i as usize) < PAGES.len()).then_some(Hit::Nav(i as usize));
        }
        if inside(&g.tiles, x, y) {
            let scroll = self.dock_scroll.target();
            return (0..self.tile_count())
                .find(|&i| inside(&self.tile_place(&g, i, scroll), x, y))
                .and_then(|i| self.tile_at(i))
                .map(|t| Hit::Ctl(Ctl::Tile(t)));
        }
        None
    }

    fn page_hit(&self, g: &Geo, x: f32, y: f32) -> Option<Hit> {
        let (_, page) = self.page_layout()?;
        let area = self.leaf_area();
        if y < area.top || y > g.leaf.bottom {
            return None;
        }
        let y = y + self.scroll.target();
        for &(r, el) in &page.items {
            if !inside(&r, x, y) {
                continue;
            }
            match el {
                El::Ctl(Ctl::Look(Look::StartColor(_))) if items::own_picture(&self.s.cfg) => return None,
                El::Ctl(c) => return Some(Hit::Ctl(c)),
                El::Line(Line::Pick(role, Choice::List), _) => {
                    return self.list_hit(r, x, y).map(|i| Hit::Ctl(Ctl::Pick(role, Choice::Listed(i))));
                }
                El::Line(Line::Edges, _) => return behaviour::edge_hit(self.mini_screen(r), x, y).map(|e| Hit::Ctl(Ctl::Edge(e))),
                _ => {}
            }
        }
        None
    }

    fn grip(&self, g: &Geo) -> D2D_RECT_F {
        let s = g.stage;
        match self.dock_edge() {
            Edge::Bottom | Edge::Top => rect(mid(s).0 - 44.0, s.bottom, mid(s).0 + 44.0, s.bottom + 28.0),
            Edge::Left => rect(s.right, mid(s).1 - 44.0, s.right + 28.0, mid(s).1 + 44.0),
            Edge::Right => rect(s.left - 28.0, mid(s).1 - 44.0, s.left, mid(s).1 + 44.0),
        }
    }

    pub(crate) fn take_grip(&mut self, x: f32, y: f32) {
        let s = self.geo().stage;
        self.grip_off = match self.dock_edge() {
            Edge::Bottom | Edge::Top => y - s.bottom,
            Edge::Left => x - s.right,
            Edge::Right => x - s.left,
        };
    }

    pub(crate) fn drag_grip(&mut self, x: f32, y: f32) -> bool {
        let (w, _) = self.dims();
        let edge = self.dock_edge();
        let across = match edge {
            Edge::Bottom | Edge::Top => y - self.grip_off - TOP,
            Edge::Left => x - self.grip_off,
            Edge::Right => w - (x - self.grip_off),
        };
        let (least, most) = self.geo().range;
        let to = across.clamp(least, most).round();
        let slot = &mut self.split[self.split_slot()];
        if *slot == Some(to) {
            return false;
        }
        *slot = Some(to);
        self.sync();
        let blocks = self.slots.iter_mut().flat_map(|(_, s)| [&mut s.x, &mut s.y, &mut s.w, &mut s.h]);
        for v in self.areas.iter_mut().chain(blocks) {
            v.snap(v.target());
        }
        true
    }
}
