//! Callouts on the stage: labels, dimension lines, the screen middle.

use super::*;

impl App {
    pub(crate) fn draw_callouts(&self, p: &Paint, c: D2D_RECT_F) {
        let Some(Leaf::Cat(page, i)) = self.leaf() else { return };
        let edge = self.s.cfg.edge;
        let at = |item: Item, f: f32| part(item).and_then(|p| self.preview.borrow().part_rect(p)).map(|r| facing(edge, r, f));
        let glass = || seam::glass(&self.preview.borrow());
        let cfg = self.look();
        let px = |key: &str| cfg.opt("bar", key).parse::<f32>().unwrap_or(0.0).round() as i32;
        match (page, i) {
            (APPARENCE, 1) => {
                if let Some((g, _)) = glass() {
                    self.pins(p, &[(Cow::Borrowed(t("Verre")), facing(edge, g, 0.12))]);
                }
            }
            (APPARENCE, 2) => {
                let Some((g, radius)) = glass() else { return };
                let label = format!("{} px", px("thickness"));
                match edge {
                    Edge::Bottom | Edge::Top => self.dimension(p, g.top, g.bottom, g.left - 14.0, true, &label),
                    _ => self.dimension(p, g.left, g.right, g.top - 14.0, false, &label),
                }
                let k = radius * 0.3;
                let corner = match edge {
                    Edge::Bottom | Edge::Right => Vector2::new(g.left + k, g.top + k),
                    Edge::Top => Vector2::new(g.left + k, g.bottom - k),
                    Edge::Left => Vector2::new(g.right - k, g.top + k),
                };
                self.pins(p, &[(Cow::Owned(format!("{} {} px", t("Arrondi"), px("radius"))), corner)]);
            }
            (APPARENCE, 3) => {
                let Some((g, _)) = glass() else { return };
                let long = ((if edge.vertical() { g.bottom - g.top } else { g.right - g.left }) / self.zoom.get().max(0.01) * cfg.size)
                    .round() as i32;
                let mut label = format!("{} {} % · {long} px", t("Taille"), (cfg.size * 100.0).round() as i32);
                if cfg.margin >= 1.0 {
                    label.push_str(&format!(" · {} {} px", t("marge"), cfg.margin.round() as i32));
                    let (a, z) = match edge {
                        Edge::Bottom => (Vector2::new(g.right + 12.0, g.bottom), Vector2::new(g.right + 12.0, c.bottom)),
                        Edge::Top => (Vector2::new(g.right + 12.0, c.top), Vector2::new(g.right + 12.0, g.top)),
                        Edge::Left => (Vector2::new(c.left, g.bottom + 12.0), Vector2::new(g.left, g.bottom + 12.0)),
                        Edge::Right => (Vector2::new(g.right, g.bottom + 12.0), Vector2::new(c.right, g.bottom + 12.0)),
                    };
                    p.segment(a, z, self.pal().dimension);
                }
                match edge {
                    Edge::Bottom => self.dimension(p, g.left, g.right, g.top - 18.0, false, &label),
                    Edge::Top => self.dimension(p, g.left, g.right, g.bottom + 18.0, false, &label),
                    Edge::Left => self.dimension(p, g.top, g.bottom, g.right + 18.0, true, &label),
                    Edge::Right => self.dimension(p, g.top, g.bottom, g.left - 18.0, true, &label),
                }
            }
            (APPARENCE, 4) => {
                let mut pins: [(Cow<'static, str>, Vector2); 3] = std::array::from_fn(|_| (Cow::Borrowed(""), Vector2::default()));
                let mut n = 0;
                for (item, f, name) in [
                    (Item::Apps, 0.18, "Élément actif"),
                    (Item::Widget(Widget::Usage), 0.5, "Jauges"),
                    (Item::Widget(Widget::Notifications), 0.5, "Badges"),
                ] {
                    if let Some(v) = at(item, f) {
                        pins[n] = (Cow::Borrowed(t(name)), v);
                        n += 1;
                    }
                }
                self.pins(p, &pins[..n]);
            }
            (BARRE, 0) => self.draw_middle(p, c),
            _ => {}
        }
    }

    fn draw_middle(&self, p: &Paint, c: D2D_RECT_F) {
        let b = self.screen_band(c);
        let upright = self.s.cfg.edge.vertical();
        let (a0, a1, f0, f1) = if upright { (c.top, c.bottom, b[1], b[3]) } else { (c.left, c.right, b[0], b[2]) };
        if f1 - f0 <= 0.0 {
            return;
        }
        let m = a0 + (0.5 - f0) / (f1 - f0) * (a1 - a0);
        if m < a0 + 8.0 || m > a1 - 8.0 {
            return;
        }
        let glass = seam::glass(&self.preview.borrow()).map(|(g, _)| g);
        let (from, to) = match (self.s.cfg.edge, glass) {
            (Edge::Bottom, Some(g)) => (Vector2::new(m, c.top), Vector2::new(m, g.top - 8.0)),
            (Edge::Top, Some(g)) => (Vector2::new(m, g.bottom + 8.0), Vector2::new(m, c.bottom)),
            (Edge::Left, Some(g)) => (Vector2::new(g.right + 8.0, m), Vector2::new(c.right, m)),
            (Edge::Right, Some(g)) => (Vector2::new(c.left, m), Vector2::new(g.left - 8.0, m)),
            _ if upright => (Vector2::new(c.left, m), Vector2::new(c.right, m)),
            _ => (Vector2::new(m, c.top), Vector2::new(m, c.bottom)),
        };
        self.chrome(p.ctx, |ch| unsafe {
            p.brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.5));
            p.ctx.DrawLine(from, to, p.brush, 1.0, ch.dash.as_ref());
        });
        let f = &self.fonts;
        let label = t("Milieu de l'écran");
        let w = f.width(label, &f.detail) + 20.0;
        let r = match self.s.cfg.edge {
            Edge::Bottom => rect(m - w / 2.0, c.top + 52.0, m + w / 2.0, c.top + 52.0 + PIN.1),
            Edge::Top => rect(m - w / 2.0, c.bottom - 52.0 - PIN.1, m + w / 2.0, c.bottom - 52.0),
            Edge::Left => rect(c.right - PAD - w, m - PIN.1 - 6.0, c.right - PAD, m - 6.0),
            Edge::Right => rect(c.left + PAD, m - PIN.1 - 6.0, c.left + PAD + w, m - 6.0),
        };
        self.label(p, r, label, 1.0);
    }

    fn pins(&self, p: &Paint, pins: &[(Cow<'static, str>, Vector2)]) {
        let f = &self.fonts;
        let ink = self.accent_ink();
        let edge = self.s.cfg.edge;
        let (dx, dy) = match edge {
            Edge::Bottom => (0.0, -1.0),
            Edge::Top => (0.0, 1.0),
            Edge::Left => (1.0, 0.0),
            Edge::Right => (-1.0, 0.0),
        };
        let mut last: Option<D2D_RECT_F> = None;
        for (label, at) in pins {
            let w = f.width(label, &f.detail) + 20.0;
            let place = |len: f32| {
                let end = Vector2::new(at.x + dx * len, at.y + dy * len);
                let r = match edge {
                    Edge::Bottom => rect(end.x - w / 2.0, end.y - PIN.1, end.x + w / 2.0, end.y),
                    Edge::Top => rect(end.x - w / 2.0, end.y, end.x + w / 2.0, end.y + PIN.1),
                    Edge::Left => rect(end.x, end.y - PIN.1 / 2.0, end.x + w, end.y + PIN.1 / 2.0),
                    Edge::Right => rect(end.x - w, end.y - PIN.1 / 2.0, end.x, end.y + PIN.1 / 2.0),
                };
                (end, r)
            };
            let (mut end, mut r) = place(PIN.0);
            let overlaps = |a: &D2D_RECT_F, b: &D2D_RECT_F| {
                a.left < b.right + 6.0 && b.left < a.right + 6.0 && a.top < b.bottom + 4.0 && b.top < a.bottom + 4.0
            };
            if last.is_some_and(|l| overlaps(&l, &r)) {
                (end, r) = place(PIN.0 + PIN.1 + 8.0);
            }
            p.segment(*at, end, fade(ink, 0.8));
            p.circle(at.x, at.y, 3.5, ink, 0.0);
            self.label(p, r, label, 1.0);
            last = Some(r);
        }
    }

    fn label(&self, p: &Paint, r: D2D_RECT_F, text: &str, alpha: f32) {
        let radius = (r.bottom - r.top) / 2.0;
        p.fill(r, radius, rgba(0.05, 0.08, 0.09, 0.8 * alpha));
        p.outline(r, radius, fade(self.accent_ink(), 0.5 * alpha));
        p.text(text, &self.fonts.chip, r, rgba(1.0, 1.0, 1.0, 0.94 * alpha));
    }

    fn dimension(&self, p: &Paint, a: f32, b: f32, at: f32, upright: bool, label: &str) {
        if b - a < 2.0 {
            return;
        }
        let f = &self.fonts;
        let color = self.pal().dimension;
        let gap = (f.width(label, &f.label) + 16.0).min(b - a);
        let mid = (a + b) / 2.0;
        let at_ = |u: f32, v: f32| if upright { Vector2::new(v, u) } else { Vector2::new(u, v) };
        p.segment(at_(a, at), at_(mid - gap / 2.0, at), color);
        p.segment(at_(mid + gap / 2.0, at), at_(b, at), color);
        for end in [a, b] {
            p.segment(at_(end, at - 6.0), at_(end, at + 6.0), color);
        }
        let text = rect(mid - gap / 2.0 - 40.0, at - 9.0, mid + gap / 2.0 + 40.0, at + 9.0);
        if upright {
            let c = Vector2::new(at, mid);
            p.turned(-90.0, c, || {
                p.text(label, &f.label, rect(c.x - gap / 2.0 - 40.0, c.y - 9.0, c.x + gap / 2.0 + 40.0, c.y + 9.0), color)
            });
        } else {
            p.text(label, &f.label, text, color);
        }
    }

    pub(crate) fn draw_tag(&self, p: &Paint) {
        let a = self.tag.get().clamp(0.0, 1.0);
        let Some(item) = self.s.selected.filter(|_| a > 0.002) else { return };
        let Some(r) = part(item).and_then(|p| self.preview.borrow().part_rect(p)) else { return };
        let f = &self.fonts;
        let name = t(items::info(item).0);
        let w = f.width(name, &f.detail) + 20.0;
        let (cx, cy) = mid(r);
        let tag = match self.s.cfg.edge {
            Edge::Bottom => rect(cx - w / 2.0, r.top - 12.0 - PIN.1, cx + w / 2.0, r.top - 12.0),
            Edge::Top => rect(cx - w / 2.0, r.bottom + 12.0, cx + w / 2.0, r.bottom + 12.0 + PIN.1),
            Edge::Left => rect(r.right + 12.0, cy - PIN.1 / 2.0, r.right + 12.0 + w, cy + PIN.1 / 2.0),
            Edge::Right => rect(r.left - 12.0 - w, cy - PIN.1 / 2.0, r.left - 12.0, cy + PIN.1 / 2.0),
        };
        self.label(p, tag, name, a);
    }
}
