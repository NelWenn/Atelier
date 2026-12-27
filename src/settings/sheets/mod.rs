//! Sheet layout: the groups, lines and controls of the open leaf.

pub(crate) mod app_loader;
pub(crate) mod appearance;
pub(crate) mod applications;
pub(crate) mod behaviour;
pub(crate) mod control_center;
mod draw;
pub(crate) mod items;
pub(crate) mod launcher;
mod springs;
pub(crate) mod start_menu;

use super::*;
pub(crate) use springs::{Pages, Slot, place};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Line {
    Heading(&'static str, &'static str),
    Caption(&'static str),
    Text(&'static str, &'static str, bool),
    Note(&'static str),
    Value(&'static str, Slide),
    Row(&'static str),
    Says(Seg, usize),
    Track(Slide),
    Pick(Role, Choice),
    About,
    Opt(&'static str, &'static str),
    Field(&'static str, &'static str),
    Choice(&'static str, &'static str, usize),
    Edges,
    Strip(&'static str, usize),
    Folder(usize),
    Cc(Cc),
    Count(&'static str, usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum El {
    Panel(&'static str),
    Line(Line, bool),
    Ctl(Ctl),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Key {
    Panel(&'static str),
    Line(Line),
}

pub(crate) fn key_of(el: El) -> Option<Key> {
    match el {
        El::Panel(name) => Some(Key::Panel(name)),
        El::Line(Line::Text(title, _, _), _) => Some(Key::Line(Line::Text(title, "", false))),
        El::Line(Line::Count(title, _), _) => Some(Key::Line(Line::Count(title, 0))),
        El::Line(line, _) => Some(Key::Line(line)),
        El::Ctl(_) => None,
    }
}

pub(crate) fn dimmed(el: El) -> bool {
    matches!(el, El::Line(Line::Text(_, _, true), _))
}

pub(crate) struct Grid {
    pub(crate) x0: f32,
    pub(crate) x1: f32,
    pub(crate) cols: usize,
    pub(crate) col: usize,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    pub(crate) row: Vec<usize>,
    pub(crate) stretch: bool,
}

pub(crate) struct Layout {
    pub(crate) items: Vec<(D2D_RECT_F, El)>,
    pub(crate) x0: f32,
    pub(crate) x1: f32,
    pub(crate) y: f32,
    pub(crate) line: (f32, f32, f32, f32),
    pub(crate) panel: Option<usize>,
    pub(crate) grid: Option<Grid>,
}

impl Layout {
    pub(crate) fn new(r: D2D_RECT_F) -> Layout {
        Layout {
            items: Vec::new(),
            x0: r.left,
            x1: r.right.max(r.left + 1.0),
            y: r.top,
            line: (0.0, 0.0, 0.0, 0.0),
            panel: None,
            grid: None,
        }
    }

    pub(crate) fn heading(&mut self, title: &'static str, about: &'static str) {
        self.close();
        self.items.push((rect(self.x0, self.y, self.x1, self.y + 34.0), El::Line(Line::Heading(title, about), false)));
        self.y += 34.0 + 8.0;
    }

    pub(crate) fn panel(&mut self, name: &'static str) {
        self.close();
        self.open(name);
    }

    pub(crate) fn open(&mut self, name: &'static str) {
        self.panel = Some(self.items.len());
        self.items.push((rect(self.x0, self.y, self.x1, self.y), El::Panel(name)));
        self.y += 6.0;
    }

    pub(crate) fn close(&mut self) {
        if let Some(p) = self.panel.take() {
            self.y += 8.0;
            self.items[p].0.bottom = self.y;
            match &mut self.grid {
                Some(g) => {
                    g.bottom = g.bottom.max(self.y);
                    g.row.push(p);
                }
                None => self.y += GAP,
            }
        }
    }

    pub(crate) fn groups(&mut self, most: usize) -> usize {
        let cols = (((self.x1 - self.x0 + GAP) / (360.0 + GAP)).floor() as usize).clamp(1, most.max(1));
        self.grid(self.x0, self.x1, cols, true);
        cols
    }

    pub(crate) fn grid(&mut self, x0: f32, x1: f32, cols: usize, stretch: bool) {
        self.close();
        self.grid = Some(Grid { x0, x1, cols: cols.max(1), col: 0, top: self.y, bottom: self.y, row: Vec::new(), stretch });
    }

    pub(crate) fn card(&mut self, name: &'static str, caption: &'static str, span: usize) {
        self.close();
        let Some(g) = self.grid.as_mut() else { return };
        let span = span.clamp(1, g.cols);
        if g.col + span > g.cols {
            Self::wrap(g, &mut self.items);
        }
        let cw = (g.x1 - g.x0 - GAP * (g.cols - 1) as f32) / g.cols as f32;
        self.x0 = g.x0 + g.col as f32 * (cw + GAP);
        self.x1 = self.x0 + cw * span as f32 + GAP * (span - 1) as f32;
        self.y = g.top;
        g.col += span;
        self.open(name);
        if !caption.is_empty() {
            self.line(Line::Caption(caption), 28.0);
        }
    }

    pub(crate) fn wrap(g: &mut Grid, items: &mut [(D2D_RECT_F, El)]) {
        if g.stretch {
            for &p in &g.row {
                items[p].0.bottom = g.bottom;
            }
        }
        g.row.clear();
        (g.col, g.top) = (0, g.bottom + GAP);
        g.bottom = g.top;
    }

    pub(crate) fn end_grid(&mut self) {
        self.close();
        if let Some(mut g) = self.grid.take() {
            Self::wrap(&mut g, &mut self.items);
            (self.x0, self.x1, self.y) = (g.x0, g.x1, g.top);
        }
    }

    pub(crate) fn line(&mut self, line: Line, h: f32) {
        self.ruled(line, h, false);
    }

    pub(crate) fn ruled(&mut self, line: Line, h: f32, rule: bool) {
        self.items.push((rect(self.x0, self.y, self.x1, self.y + h), El::Line(line, rule)));
        self.line = (self.y, h, self.x1 - CARD_PAD, self.x0 + CARD_PAD);
        self.y += h;
        if let Some(p) = self.panel {
            self.items[p].0.bottom = self.y;
        }
    }

    pub(crate) fn ctl(&mut self, w: f32, h: f32, gap: f32, ctl: Ctl) {
        let (top, lh, right, _) = self.line;
        let top = top + (lh - h) / 2.0;
        self.items.push((rect(right - w, top, right, top + h), El::Ctl(ctl)));
        self.line.2 -= w + gap;
    }

    pub(crate) fn lctl(&mut self, w: f32, h: f32, gap: f32, ctl: Ctl) {
        let (top, lh, _, left) = self.line;
        let top = top + (lh - h) / 2.0;
        self.items.push((rect(left, top, left + w, top + h), El::Ctl(ctl)));
        self.line.3 += w + gap;
    }

    pub(crate) fn skip(&mut self, w: f32) {
        self.line.3 += w;
    }

    pub(crate) fn full(&mut self, h: f32, ctl: Ctl) {
        let (top, lh, right, left) = self.line;
        let top = top + (lh - h) / 2.0;
        self.items.push((rect(left, top, right, top + h), El::Ctl(ctl)));
        self.line.3 = right;
    }

    pub(crate) fn segs(&mut self, seg: Seg, s: &State) {
        let count = seg.count(s);
        let n = count.max(1) as f32;
        let (top, lh, right, left) = self.line;
        let w = (right - left - 4.0 - (n - 1.0) * SEG_GAP) / n;
        let y = top + (lh - 28.0) / 2.0;
        for i in 0..count {
            let x = left + 2.0 + i as f32 * (w + SEG_GAP);
            self.items.push((rect(x, y, x + w, y + 28.0), El::Ctl(Ctl::Seg(seg, i))));
        }
        self.line.3 = right;
    }

    pub(crate) fn cover(&mut self, ctl: Ctl) {
        let (top, h, ..) = self.line;
        self.items.push((rect(self.x0, top, self.x1, top + h), El::Ctl(ctl)));
    }

    pub(crate) fn bottom(&self) -> f32 {
        self.items.iter().map(|(r, _)| r.bottom).fold(0.0, f32::max) + PAD
    }

    pub(crate) fn find(&self, line: Line) -> Option<D2D_RECT_F> {
        self.items.iter().find_map(|&(r, el)| matches!(el, El::Line(l, _) if l == line).then_some(r))
    }
}

pub(crate) fn layout(leaf: Leaf, r: D2D_RECT_F, s: &State) -> Layout {
    let mut l = Layout::new(r);
    match leaf {
        Leaf::Item(item) => items::leaf(&mut l, s, item),
        Leaf::Cat(APPARENCE, 0) => appearance::themes(&mut l),
        Leaf::Cat(APPARENCE, 1) => appearance::glass(&mut l, s),
        Leaf::Cat(APPARENCE, 2) => appearance::shape(&mut l),
        Leaf::Cat(APPARENCE, 3) => appearance::dimensions(&mut l),
        Leaf::Cat(APPARENCE, _) => appearance::accent(&mut l),
        Leaf::Cat(APPLICATIONS, 0) => applications::picker(&mut l, s, Role::FileManager),
        Leaf::Cat(APPLICATIONS, 1) => applications::picker(&mut l, s, Role::TaskManager),
        Leaf::Cat(APPLICATIONS, _) => applications::media(&mut l),
        Leaf::Cat(CC_SECT, 0) => control_center::style(&mut l),
        Leaf::Cat(CC_SECT, 1) => control_center::elements(&mut l, s),
        Leaf::Cat(CC_SECT, 2) => control_center::appearance(&mut l, s),
        Leaf::Cat(CC_SECT, _) => control_center::footer(&mut l, s),
        Leaf::Cat(START_SECT, 0) => start_menu::style(&mut l),
        Leaf::Cat(START_SECT, 1) => start_menu::content(&mut l),
        Leaf::Cat(START_SECT, 2) => start_menu::appearance(&mut l),
        Leaf::Cat(START_SECT, _) => start_menu::opening(&mut l),
        Leaf::Cat(LAUNCHER_SECT, 0) => launcher::features(&mut l, s),
        Leaf::Cat(LAUNCHER_SECT, 1) => launcher::appearance(&mut l),
        Leaf::Cat(LAUNCHER_SECT, _) => launcher::shortcut(&mut l, s),
        Leaf::Cat(_, 0) => behaviour::position(&mut l, s),
        Leaf::Cat(_, 1) => behaviour::screens(&mut l, s),
        Leaf::Cat(..) => behaviour::visibility(&mut l, s),
    }
    l.end_grid();
    l
}
