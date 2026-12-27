//! Comportement sheets: position, screens, visibility.

use super::*;

pub(crate) const MINI: Spring = Spring { response: 0.5, damping: 0.8 };

const BITS: [(f32, f32, Bit); 11] = [
    (0.05, 0.5, Bit::Start),
    (0.15, 0.42, Bit::App),
    (0.22, 0.42, Bit::App),
    (0.29, 0.42, Bit::App),
    (0.36, 0.42, Bit::App),
    (0.5, 0.5, Bit::Clock),
    (0.62, 0.36, Bit::Widget),
    (0.69, 0.36, Bit::Widget),
    (0.76, 0.36, Bit::Widget),
    (0.87, 0.42, Bit::App),
    (0.94, 0.42, Bit::App),
];

#[derive(Clone, Copy)]
enum Bit {
    Start,
    App,
    Clock,
    Widget,
}

pub(crate) fn position(l: &mut Layout, s: &State) {
    l.groups(2);
    l.card("bord", "BORD DE L'ÉCRAN", 1);
    l.line(Line::Edges, 184.0);
    l.card("centrage", "CENTRAGE", 1);
    looks::strip(l, "centering", Centering::ALL.len(), looks::CARD, GAP, true, |i| Ctl::Look(Look::Centering(i)));
    if let Some(i) = Seg::Centering.chosen(s) {
        l.line(Line::Says(Seg::Centering, i), 36.0);
    }
}

pub(crate) fn screens(l: &mut Layout, s: &State) {
    l.groups(2);
    l.card("ecrans", if s.screens.len() > 1 { "ÉCRANS AVEC LA BARRE" } else { "" }, 1);
    looks::strip(l, "screen sets", 2, looks::CARD, GAP, true, |i| Ctl::Look(Look::Screens(i)));
    if s.screens.len() > 1 {
        l.card("choisir", "ÉCRAN PAR ÉCRAN", 1);
        looks::strip(l, "screens", s.screens.len(), looks::CARD, GAP, true, |i| Ctl::Toggle(Flag::Screen(i)));
    }
}

pub(crate) fn visibility(l: &mut Layout, s: &State) {
    l.groups(1);
    l.card("visibilite", "", 1);
    looks::strip(l, "visibility", Visibility::ALL.len(), looks::CARD, GAP, true, |i| Ctl::Look(Look::Visibility(i)));
    if let Some(i) = Seg::Visibility.chosen(s) {
        l.line(Line::Says(Seg::Visibility, i), 36.0);
    }
}

pub(crate) fn bar_on(p: &Paint, s: D2D_RECT_F, edge: Edge, accent: D2D1_COLOR_F) {
    let r = bar_rect(s, edge);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let radius = w.min(h) * 0.3;
    p.fill(r, radius, rgba(0.05, 0.07, 0.08, 0.75));
    p.outline(r, radius, rgba(1.0, 1.0, 1.0, 0.3));
    let (along, across, upright) = if edge.vertical() { (h, w, true) } else { (w, h, false) };
    for (k, at) in [0.12, 0.3, 0.42, 0.5, 0.62, 0.86].into_iter().enumerate() {
        let d = across * 0.18;
        let (x, y) = if upright { (mid(r).0, r.top + at * along) } else { (r.left + at * along, mid(r).1) };
        let c = if k == 3 { accent } else { rgba(1.0, 1.0, 1.0, 0.75) };
        p.fill(rect(x - d, y - d, x + d, y + d), d * 0.4, c);
    }
}

pub(crate) fn bar_hint(p: &Paint, s: D2D_RECT_F, edge: Edge) {
    let r = bar_rect(s, edge);
    let radius = (r.right - r.left).min(r.bottom - r.top) * 0.3;
    p.outline(r, radius, rgba(1.0, 1.0, 1.0, 0.45));
}

fn edge_slot(s: D2D_RECT_F, e: Edge) -> D2D_RECT_F {
    let (w, h) = (s.right - s.left, s.bottom - s.top);
    let (along, thick) = (0.16, 24.0_f32.min(w.min(h) * 0.16));
    match e {
        Edge::Bottom => rect(s.left + w * along, s.bottom - 6.0 - thick, s.right - w * along, s.bottom - 6.0),
        Edge::Top => rect(s.left + w * along, s.top + 6.0, s.right - w * along, s.top + 6.0 + thick),
        Edge::Left => rect(s.left + 6.0, s.top + h * along, s.left + 6.0 + thick, s.bottom - h * along),
        Edge::Right => rect(s.right - 6.0 - thick, s.top + h * along, s.right - 6.0, s.bottom - h * along),
    }
}

pub(crate) fn bar_rect(s: D2D_RECT_F, edge: Edge) -> D2D_RECT_F {
    let (w, h) = (s.right - s.left, s.bottom - s.top);
    let thick = (w.min(h) * 0.14).clamp(4.0, 12.0);
    let gap = thick * 0.4;
    let (cx, cy) = mid(s);
    match edge {
        Edge::Bottom => rect(cx - w * 0.36, s.bottom - gap - thick, cx + w * 0.36, s.bottom - gap),
        Edge::Top => rect(cx - w * 0.36, s.top + gap, cx + w * 0.36, s.top + gap + thick),
        Edge::Left => rect(s.left + gap, cy - h * 0.36, s.left + gap + thick, cy + h * 0.36),
        Edge::Right => rect(s.right - gap - thick, cy - h * 0.36, s.right - gap, cy + h * 0.36),
    }
}

fn mini_screen(r: D2D_RECT_F, aspect: f32) -> D2D_RECT_F {
    let w = ((r.bottom - r.top - 24.0) * aspect).min(r.right - r.left - 2.0 * CARD_PAD).max(1.0);
    let h = w / aspect;
    let cx = mid(r).0;
    let top = r.top + 4.0;
    rect((cx - w / 2.0).round(), top.round(), (cx + w / 2.0).round(), (top + h).round())
}

pub(crate) fn edge_hit(s: D2D_RECT_F, x: f32, y: f32) -> Option<Edge> {
    inside(&inflate(s, 8.0), x, y).then(|| edge_at(s, x, y))
}

fn edge_at(s: D2D_RECT_F, x: f32, y: f32) -> Edge {
    let (w, h) = ((s.right - s.left).max(1.0), (s.bottom - s.top).max(1.0));
    let near = [
        (Edge::Bottom, (s.bottom - y) / h),
        (Edge::Top, (y - s.top) / h),
        (Edge::Left, (x - s.left) / w),
        (Edge::Right, (s.right - x) / w),
    ];
    near.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).map_or(Edge::Bottom, |n| n.0)
}

fn mini_bar(edge: Edge, long: f32, thick: f32, gap: f32, w: f32, h: f32) -> [f32; 4] {
    let across = long.min(w - 16.0);
    let down = long.min(h - 16.0);
    match edge {
        Edge::Bottom => [(w - across) / 2.0, h - gap - thick, (w + across) / 2.0, h - gap],
        Edge::Top => [(w - across) / 2.0, gap, (w + across) / 2.0, gap + thick],
        Edge::Left => [gap, (h - down) / 2.0, gap + thick, (h + down) / 2.0],
        Edge::Right => [w - gap - thick, (h - down) / 2.0, w - gap, (h + down) / 2.0],
    }
}

pub(crate) fn screens_on(choice: &Screens, all: &[Screen]) -> Vec<bool> {
    let on: Vec<bool> = all
        .iter()
        .map(|s| match choice {
            Screens::All => true,
            Screens::Primary => s.primary,
            Screens::Only(names) => names.iter().any(|n| n.eq_ignore_ascii_case(&s.device)),
        })
        .collect();
    if on.contains(&true) { on } else { (0..all.len()).map(|i| i == 0).collect() }
}

pub(crate) fn screens_of(on: &[bool], all: &[Screen], was: &Screens) -> Option<Screens> {
    if !on.contains(&true) {
        return None;
    }
    let away: Vec<String> = match was {
        Screens::Only(names) => names.iter().filter(|n| !all.iter().any(|s| s.device.eq_ignore_ascii_case(n))).cloned().collect(),
        _ => Vec::new(),
    };
    if away.is_empty() && on.iter().zip(all).all(|(&o, s)| o == s.primary) {
        return Some(Screens::Primary);
    }
    if away.is_empty() && on.iter().all(|&o| o) {
        return Some(Screens::All);
    }
    let here = all.iter().zip(on).filter(|(_, o)| **o).map(|(s, _)| s.device.clone());
    Some(Screens::Only(here.chain(away).collect()))
}

impl App {
    pub(crate) fn centering_art(&self, p: &Paint, art: D2D_RECT_F, i: usize) {
        self.backdrop(p, art, 8.0, 0.3);
        let upright = self.s.cfg.edge.vertical();
        let (a0, a1, b) =
            if upright { (art.top + 6.0, art.bottom - 6.0, art.left + 12.0) } else { (art.left + 8.0, art.right - 8.0, art.bottom - 12.0) };
        let len = a1 - a0;
        let (from, to, clock) = match i {
            0 => (0.24, 0.94, 0.5),
            1 => (0.15, 0.85, 0.36),
            _ => (0.26, 0.74, 0.5),
        };
        let at = |f: f32| a0 + f * len;
        let thick = 10.0;
        let bar = if upright {
            rect(b - thick / 2.0, at(from), b + thick / 2.0, at(to))
        } else {
            rect(at(from), b - thick / 2.0, at(to), b + thick / 2.0)
        };
        let mid_line = at(0.5);
        let dash = rgba(1.0, 1.0, 1.0, 0.45);
        self.chrome(p.ctx, |c| unsafe {
            p.brush.SetColor(&dash);
            let (a, z) = if upright {
                (Vector2::new(art.left, mid_line), Vector2::new(art.right, mid_line))
            } else {
                (Vector2::new(mid_line, art.top), Vector2::new(mid_line, art.bottom))
            };
            p.ctx.DrawLine(a, z, p.brush, 1.0, c.dash.as_ref());
        });
        p.fill(bar, 4.0, rgba(0.05, 0.09, 0.1, 0.75));
        p.outline(bar, 4.0, rgba(1.0, 1.0, 1.0, 0.25));
        let c = at(clock);
        let pill = if upright { rect(b - 3.0, c - 6.0, b + 3.0, c + 6.0) } else { rect(c - 6.0, b - 3.0, c + 6.0, b + 3.0) };
        p.fill(pill, 3.0, rgba(1.0, 1.0, 1.0, 0.95));
    }

    pub(crate) fn mini_screen(&self, r: D2D_RECT_F) -> D2D_RECT_F {
        let (w, h) = self.real_screen();
        mini_screen(r, w / h)
    }

    pub(crate) fn sync_placement(&mut self) {
        let Some(line) = self.page_layout().and_then(|(_, l)| l.find(Line::Edges)) else { return };
        let s = self.mini_screen(line);
        let k = (s.right - s.left) / self.real_screen().0;
        let (l, r) = self.preview.get_mut().extents();
        let bar = self.preview.get_mut().thickness();
        let cfg = &self.s.cfg;
        let (long, thick) = ((r - l) * cfg.size * k, (bar * cfg.size * k).max(6.0));
        let [a, t, b, d] = mini_bar(cfg.edge, long, thick, cfg.margin * k, s.right - s.left, s.bottom - s.top);
        let (long, thick) = ((b - a).max(d - t), (b - a).min(d - t));
        let first = self.mini[2].target() == 0.0;
        for (v, to) in self.mini.iter_mut().zip([(a + b) / 2.0, (t + d) / 2.0, long, thick]) {
            if first { v.snap(to) } else { v.set(to) }
        }
        if first {
            self.upright.snap(lit(cfg.edge.vertical()));
        }
        self.upright.set(lit(cfg.edge.vertical()));
    }

    pub(crate) fn draw_edges(&self, p: &Paint, r: D2D_RECT_F, shown: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let s = self.mini_screen(r);
        let faded = shown < 0.998;
        if faded {
            p.push(inflate(r, 2.0), shown);
        }
        let cx = mid(s).0;
        p.fill(rect(cx - 14.0, s.bottom + 4.0, cx + 14.0, s.bottom + 14.0), 0.0, rgba(0.1, 0.11, 0.12, 1.0));
        p.fill(rect(cx - 36.0, s.bottom + 14.0, cx + 36.0, s.bottom + 18.0), 2.0, rgba(0.1, 0.11, 0.12, 1.0));
        p.fill(inflate(s, 4.0), 8.0, rgba(0.03, 0.04, 0.05, 1.0));
        self.screen_picture(p, s, 4.0);
        for e in Edge::ALL.into_iter().filter(|&e| e != self.s.cfg.edge) {
            let hover = self.anim(Ctl::Edge(e)).hover.get();
            let slot = edge_slot(s, e);
            self.chrome(p.ctx, |c| unsafe {
                p.brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.35 + 0.4 * hover));
                p.ctx.DrawRoundedRectangle(&rounded(slot, 6.0), p.brush, 1.5, c.dash.as_ref());
            });
            let name = if e == self.s.saved.edge { format!("{} · {}", e.label(), t("avant")) } else { e.label().to_owned() };
            let turn = if e.vertical() { -90.0 } else { 0.0 };
            p.turned(turn, Vector2::new(mid(slot).0, mid(slot).1), || {
                let (cx, cy) = mid(slot);
                p.text(&name, &f.small, rect(cx - 60.0, cy - 8.0, cx + 60.0, cy + 8.0), rgba(1.0, 1.0, 1.0, 0.8));
            });
        }
        self.draw_mini(p, s);
        p.outline(inflate(s, 4.0), 8.0, pal.border);
        if faded {
            p.pop();
        }
    }

    fn draw_mini(&self, p: &Paint, s: D2D_RECT_F) {
        let cfg = &self.s.cfg;
        let k = (s.right - s.left) / self.real_screen().0;
        let [_, _, long, thick] = self.mini.map(|v| v.target());
        for e in Edge::ALL {
            let a = self.anim(Ctl::Edge(e));
            let hint = a.hover.get() * (1.0 - a.on.get()).clamp(0.0, 1.0);
            if hint > 0.002 {
                let [l, t, r, b] = mini_bar(e, long, thick, cfg.margin * k, s.right - s.left, s.bottom - s.top);
                let g = rect(s.left + l, s.top + t, s.left + r, s.top + b);
                let radius = (g.right - g.left).min(g.bottom - g.top) * 0.3;
                p.fill(g, radius, rgba(1.0, 1.0, 1.0, 0.12 * hint));
                p.outline(g, radius, rgba(1.0, 1.0, 1.0, 0.35 * hint));
            }
        }
        let [cx, cy, long, thick] = self.mini.map(|v| v.get());
        let (cx, cy, thick) = (s.left + cx, s.top + cy, thick.max(1.0));
        let accent = self.accent();
        p.clip(s);
        p.turned(90.0 * self.upright.get(), Vector2::new(cx, cy), || {
            let bar = rect(cx - long / 2.0, cy - thick / 2.0, cx + long / 2.0, cy + thick / 2.0);
            let radius = thick * 0.29;
            p.fill(bar, radius, rgba(0.08, 0.06, 0.09, 0.6));
            p.outline(inflate(bar, 1.0), radius + 1.0, accent);
            for (at, size, bit) in BITS {
                let (x, d) = (bar.left + at * long, size * thick / 2.0);
                match bit {
                    Bit::Start => p.fill(rect(x - d, cy - d, x + d, cy + d), d * 0.4, rgba(0.58, 0.75, 1.0, 1.0)),
                    Bit::App => p.fill(rect(x - d, cy - d, x + d, cy + d), d * 0.5, rgba(1.0, 1.0, 1.0, 0.7)),
                    Bit::Clock => p.fill(rect(x - 2.2 * d, cy - d, x + 2.2 * d, cy + d), d * 0.6, rgba(1.0, 1.0, 1.0, 0.14)),
                    Bit::Widget => p.circle(x, cy, d, fade(accent, 0.85), 0.0),
                }
            }
        });
        p.unclip();
    }

    pub(crate) fn draw_screen_card(&self, p: &Paint, r: D2D_RECT_F, i: usize, hover: f32, on: f32) {
        let Some(screen) = self.s.screens.get(i) else { return };
        let tag = screen.primary.then(|| t("principal"));
        let with_bar = on > 0.5;
        self.card(p, r, hover, on, &screen.name, tag, dock::Art::Screen(i * 2 + usize::from(with_bar)), |p, art| {
            let s = self.monitor(p, art);
            if with_bar {
                bar_on(p, s, self.s.cfg.edge, self.accent());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(device: &str, primary: bool) -> Screen {
        Screen { device: device.into(), name: String::new(), rect: RECT::default(), work: RECT::default(), dpi: 96, primary, handle: 0 }
    }

    #[test]
    fn screens_never_end_up_with_no_bar() {
        let all = [screen(r"\\.\DISPLAY2", true), screen(r"\\.\DISPLAY1", false), screen(r"\\.\DISPLAY3", false)];
        assert_eq!(screens_on(&Screens::Primary, &all), [true, false, false]);
        assert_eq!(screens_on(&Screens::All, &all), [true, true, true]);
        assert_eq!(screens_on(&Screens::Only(vec![r"\\.\display3".into()]), &all), [false, false, true]);
        assert_eq!(screens_on(&Screens::Only(vec![r"\\.\DISPLAY9".into()]), &all), [true, false, false]);
        let p = Screens::Primary;
        assert_eq!(screens_of(&[true, false, false], &all, &p), Some(Screens::Primary));
        assert_eq!(screens_of(&[true, true, true], &all, &p), Some(Screens::All));
        assert_eq!(screens_of(&[false, true, true], &all, &p), Some(Screens::Only(vec![r"\\.\DISPLAY1".into(), r"\\.\DISPLAY3".into()])));
        assert_eq!(screens_of(&[false, false, false], &all, &p), None);
        assert_eq!(screens_of(&[true], &all[..1], &p), Some(Screens::Primary));
        for choice in [Screens::Primary, Screens::All, Screens::Only(vec![r"\\.\DISPLAY1".into()])] {
            assert_eq!(screens_of(&screens_on(&choice, &all), &all, &choice), Some(choice));
        }
    }

    #[test]
    fn screens_away_stay_chosen() {
        let flip = |was: &Screens, all: &[Screen], i: usize| {
            let mut on = screens_on(was, all);
            on[i] = !on[i];
            screens_of(&on, all, was).expect("some screen on")
        };
        let only = |names: &[&str]| Screens::Only(names.iter().map(|n| format!(r"\\.\{n}")).collect());
        let office = [screen(r"\\.\D1", true), screen(r"\\.\D2", false), screen(r"\\.\D3", false)];
        let home = [screen(r"\\.\D1", true), screen(r"\\.\D2", false), screen(r"\\.\D4", false)];
        let chosen = flip(&only(&["D2", "D3"]), &home, 2);
        assert_eq!(chosen, only(&["D2", "D4", "D3"]));
        assert_eq!(screens_on(&chosen, &office), [false, true, true]);
        let elsewhere = [screen(r"\\.\D1", true), screen(r"\\.\D5", false)];
        let chosen = flip(&only(&["D2", "D3"]), &elsewhere, 1);
        assert_eq!(chosen, only(&["D1", "D5", "D2", "D3"]));
        let chosen = flip(&chosen, &elsewhere, 0);
        assert_eq!(chosen, only(&["D5", "D2", "D3"]));
        assert_eq!(screens_on(&chosen, &office), [false, true, true]);
        let was = only(&["D1", "D3"]);
        let two = [screen(r"\\.\D1", true), screen(r"\\.\D2", false)];
        let chosen = flip(&was, &two, 1);
        assert_eq!(chosen, only(&["D1", "D2", "D3"]));
        assert_eq!(flip(&chosen, &two, 1), was);
    }

    #[test]
    fn edges_split_the_screen_along_its_diagonals() {
        let s = rect(0.0, 0.0, 160.0, 100.0);
        assert_eq!(edge_at(s, 80.0, 95.0), Edge::Bottom);
        assert_eq!(edge_at(s, 80.0, 5.0), Edge::Top);
        assert_eq!(edge_at(s, 5.0, 50.0), Edge::Left);
        assert_eq!(edge_at(s, 155.0, 50.0), Edge::Right);
        assert_eq!(edge_at(s, 40.0, 85.0), Edge::Bottom);
        assert_eq!(edge_at(s, 30.0, 80.0), Edge::Left);
        assert_eq!(edge_hit(s, 300.0, 10.0), None);
    }

    #[test]
    fn the_mini_bar_lies_along_its_edge() {
        let (w, h) = (680.0, 260.0);
        for e in Edge::ALL {
            for (long, thick, gap) in [(300.0, 30.0, 0.0), (520.0, 36.0, 7.0), (900.0, 48.0, 28.0)] {
                let [l, t, r, b] = mini_bar(e, long, thick, gap, w, h);
                assert!(l >= 0.0 && t >= 0.0 && r <= w && b <= h, "{e:?} off screen");
                assert_eq!(b - t > r - l, e.vertical(), "{e:?} lies the wrong way");
            }
        }
    }
}
