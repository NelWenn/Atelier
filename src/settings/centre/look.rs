//! How the control centre's leaves and tiles look: element rows, size cards, tile pictures, card sketches.

use super::*;
use crate::sys::config::{CC_FOOTER, Swatch};

pub(crate) fn shown_says(n: usize, hidden: usize) -> String {
    let shown = format!("{n} {}", t(if n == 1 { "affiché" } else { "affichés" }));
    if hidden == 0 { shown } else { format!("{shown} · {hidden} {}", t(if hidden == 1 { "masqué" } else { "masqués" })) }
}

pub(crate) fn glass_says(owner: &str, cfg: &Config) -> String {
    format!("{} % · {} {}", cfg.opt(owner, "opacity"), t("arrondi"), cfg.opt(owner, "corner"))
}

impl App {
    pub(crate) fn draw_cc_count(&self, p: &Paint, title: &'static str, n: usize, r: D2D_RECT_F, shown: f32) {
        let f = &self.fonts;
        let text = format!("{} · {n}", t(title));
        p.text(&text, &f.caption, rect(r.left + CARD_PAD, r.top + 8.0, r.right - CARD_PAD, r.bottom), fade(self.pal().muted, shown));
    }

    // One row: grip, icon, name and what it does, its size, then the switch (a control of its own).
    pub(crate) fn draw_cc_row(&self, p: &Paint, c: Cc, row: D2D_RECT_F, shown: f32, lifted: bool) {
        let (f, pal) = (&self.fonts, self.pal());
        let accent = self.accent_ink();
        if !lifted && self.row_drag.is_some_and(|d| d.0 == c) {
            let slot = rect(row.left, row.top, row.right, row.top + cc::ROW_H);
            self.chrome(p.ctx, |ch| unsafe {
                p.brush.SetColor(&fade(pal.text, 0.3 * shown));
                p.ctx.DrawRoundedRectangle(&rounded(inflate(slot, -0.5), 12.0), p.brush, 1.5, ch.dash.as_ref());
            });
            return;
        }
        let on = cc::shown(&self.s.cfg, c);
        let open = on && self.s.cc_open == Some(c) && !lifted;
        let a = self.anim(Ctl::CcRow(c));
        let hover = if lifted { 0.0 } else { (a.hover.get() + 0.6 * a.press.get()).clamp(0.0, 1.6) };
        let picked = self.cc_sel == Some(c);
        p.fill(row, 12.0, fade(if open { accent } else { pal.text }, (if open { 0.08 } else { 0.043 }) * shown));
        if hover > 0.002 && !open {
            p.fill(row, 12.0, fade(pal.hover, hover * shown));
        }
        p.outline(row, 12.0, fade(if open || picked { accent } else { pal.border }, shown));
        let cy = row.top + cc::ROW_H / 2.0;
        let ink = fade(if on { pal.text } else { mix(pal.text, pal.muted, 0.5) }, shown);
        if on {
            for (dx, dy) in [(0.0, -4.5), (0.0, 0.0), (0.0, 4.5), (4.5, -4.5), (4.5, 0.0), (4.5, 4.5)] {
                p.circle(row.left + 15.0 + dx, cy + dy, 1.3, fade(pal.muted, (0.7 + 0.3 * hover) * shown), 0.0);
            }
        }
        let (bx, br) = (row.left + 50.0, 15.0);
        p.circle(bx, cy, br, fade(pal.text, 0.12 * shown), 0.0);
        p.text(c.glyph(), &f.glyph, rect(bx - br, cy - br, bx + br, cy + br), ink);
        let switch = cc::switch_rect(row);
        let mut right = switch.left - 12.0;
        if let (Cc::Item(k), true) = (c, cc::islands(&self.s.cfg)) {
            let name = t(cc::size_name(k, cc::size(&self.s.cfg, k)));
            let w = (f.width(name, &f.chip) + 20.0).ceil();
            let chip = rect(right - w, cy - 13.0, right, cy + 13.0);
            p.fill(chip, 8.0, fade(pal.text, 0.08 * shown));
            p.text(name, &f.chip, chip, fade(pal.text, 0.8 * shown));
            right = chip.left - 12.0;
        }
        let x = row.left + 76.0;
        p.text(t(c.label()), &f.strong_sm, rect(x, row.top + 7.0, right, row.top + 25.0), ink);
        p.text(t(c.about()), &f.detail, rect(x, row.top + 25.0, right, row.top + 42.0), fade(pal.muted, shown));
        if !open {
            return;
        }
        let below = row.top + cc::ROW_H;
        if cc::islands(&self.s.cfg) {
            p.text(t("TAILLE"), &f.caption, rect(row.left + 54.0, below + 2.0, row.right - 12.0, below + 18.0), fade(pal.muted, shown));
        } else {
            let note = t("La taille des tuiles se règle dans le style Îlots.");
            p.text(note, &f.detail, rect(x, below - 4.0, row.right - 12.0, below + cc::NOTE_H - 10.0), fade(pal.muted, shown));
        }
    }

    // A size as a card: its cells drawn small, its name under them.
    pub(crate) fn draw_size_card(&self, p: &Paint, k: usize, i: usize, r: D2D_RECT_F, hover: f32, on: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let size = CC_ITEMS[k].sizes[i];
        let accent = self.accent_ink();
        let on = on.clamp(0.0, 1.0);
        p.fill(r, 10.0, fade(pal.text, 0.06));
        if hover > 0.002 {
            p.fill(r, 10.0, fade(pal.hover, hover * (1.0 - on)));
        }
        p.outline(r, 10.0, mix(fade(pal.text, 0.09), accent, on));
        if on > 0.002 {
            p.stroke(inflate(r, -1.0), 9.0, fade(accent, on), 2.0);
        }
        let (cols, rows) = cc::cells(size);
        let (w, h) = (cols as f32 * 15.0 + (cols - 1) as f32 * 2.0, rows as f32 * 12.0 + (rows - 1) as f32 * 2.0);
        let label = rect(r.left + 4.0, r.bottom - 26.0, r.right - 4.0, r.bottom - 8.0);
        let cx = mid(r).0;
        let cells = rect((cx - w / 2.0).round(), label.top - 4.0 - h, (cx + w / 2.0).round(), label.top - 4.0);
        p.fill(cells, 4.0, fade(pal.text, 0.4 * (1.0 - on)));
        if on > 0.002 {
            p.push(inflate(cells, 1.0), on);
            self.fill_accent(p, cells, 4.0);
            p.pop();
        }
        p.text(t(cc::size_name(k, size)), &f.chip, label, pal.text);
    }

    fn fill_accent(&self, p: &Paint, r: D2D_RECT_F, radius: f32) {
        match self.s.cfg.accent2 {
            Some(b) => self.fill_swatch(p, r, Swatch::Gradient(self.s.cfg.accent, b)),
            None => p.fill(r, radius, self.accent()),
        }
    }

    // The dock tiles' pictures: the three layouts, the grid, the glass, the footer's buttons.
    pub(crate) fn cc_tile_art(&self, p: &Paint, r: D2D_RECT_F, k: usize) {
        p.fill(r, 8.0, rgba(0.0, 0.0, 0.0, 0.27));
        let (cx, cy) = mid(r);
        let white = |a: f32| rgba(1.0, 1.0, 1.0, a);
        match k {
            0 => {
                let mode = looks::values("controls", "center").iter().position(|(v, _)| *v == self.s.cfg.opt("controls", "center"));
                let shapes = [(22.0, 40.0), (34.0, 40.0), (54.0, 20.0)];
                let mut x = cx - (22.0 + 34.0 + 54.0 + 16.0) / 2.0;
                for (i, (w, h)) in shapes.into_iter().enumerate() {
                    p.fill(rect(x, cy - h / 2.0, x + w, cy + h / 2.0), 4.0, white(if mode == Some(i) { 0.3 } else { 0.13 }));
                    x += w + 8.0;
                }
            }
            1 => {
                let (u, g) = (18.0, 3.0);
                let (x0, y0) = (cx - (4.0 * u + 3.0 * g) / 2.0, cy - (3.0 * 12.0 + 2.0 * g) / 2.0);
                let cell = |c: f32, rw: f32, cs: f32, rs: f32| {
                    rect(
                        x0 + c * (u + g),
                        y0 + rw * (12.0 + g),
                        x0 + c * (u + g) + cs * u + (cs - 1.0) * g,
                        y0 + rw * (12.0 + g) + rs * 12.0 + (rs - 1.0) * g,
                    )
                };
                for (c, rw, cs) in [(0.0, 0.0, 2.0), (0.0, 1.0, 2.0), (0.0, 2.0, 1.0), (1.0, 2.0, 1.0), (2.0, 2.0, 2.0)] {
                    p.fill(cell(c, rw, cs, 1.0), 4.0, white(0.2));
                }
                self.fill_accent(p, cell(2.0, 0.0, 2.0, 2.0), 4.0);
            }
            2 => {
                let pane = rect(cx - 52.0, cy - 22.0, cx + 52.0, cy + 22.0);
                p.fill(pane, 14.0, rgba(0.043, 0.078, 0.125, 0.8));
                p.fill(pane, 14.0, white(0.08));
                p.outline(pane, 14.0, white(0.2));
                let dot = rect(pane.left + 14.0, cy - 11.0, pane.left + 36.0, cy + 11.0);
                self.fill_accent(p, dot, 11.0);
                self.fill_accent(p, rect(dot.right + 8.0, cy - 4.0, dot.right + 52.0, cy + 4.0), 4.0);
            }
            _ => {
                let buttons: Vec<_> = (0..CC_FOOTER.len()).map(|k| (Cc::Foot(k).glyph(), 0.8)).collect();
                self.glyph_row(p, r, &buttons);
            }
        }
    }

    // Round buttons side by side, each glyph at its own strength.
    pub(crate) fn glyph_row(&self, p: &Paint, r: D2D_RECT_F, glyphs: &[(&str, f32)]) {
        let (cx, cy) = mid(r);
        for (i, &(glyph, a)) in glyphs.iter().enumerate() {
            let x = cx + (i as f32 - (glyphs.len() as f32 - 1.0) / 2.0) * 36.0;
            p.circle(x, cy, 15.0, rgba(1.0, 1.0, 1.0, 0.09), 0.0);
            p.text(glyph, &self.fonts.icon, rect(x - 15.0, cy - 15.0, x + 15.0, cy + 15.0), rgba(1.0, 1.0, 1.0, a));
        }
    }

    // Where the panel or the Start menu opens: a screen, its bar, and the place.
    pub(crate) fn place_art(&self, p: &Paint, art: D2D_RECT_F, owner: &str, i: usize) {
        let s = self.monitor(p, art);
        behaviour::bar_on(p, s, Edge::Bottom, self.accent());
        let bar = behaviour::bar_rect(s, Edge::Bottom);
        let (w, h) = ((s.right - s.left) * 0.2, (s.bottom - s.top) * 0.5);
        let x = match (looks::values(owner, "place").get(i).map_or("", |(v, _)| *v), owner) {
            ("island", _) => bar.left + (bar.right - bar.left) * 0.62 - w / 2.0,
            ("start", _) => bar.left,
            ("corner", "startmenu") => s.left + 4.0,
            ("corner", _) => s.right - 4.0 - w,
            _ => mid(bar).0 - w / 2.0,
        };
        let panel = rect(x, bar.top - 3.0 - h, x + w, bar.top - 3.0);
        p.fill(panel, 3.0, rgba(0.08, 0.1, 0.13, 0.9));
        p.outline(panel, 3.0, fade(self.accent(), 0.9));
    }

    // A mode's sketch: islands, Fluent panel, strip.
    pub(crate) fn center_art(&self, p: &Paint, r: D2D_RECT_F, mode: usize) {
        self.backdrop(p, r, 8.0, 0.45 + 0.1 * mode as f32);
        let (glass, white, accent) = (rgba(0.06, 0.08, 0.1, 0.6), rgba(1.0, 1.0, 1.0, 0.18), self.accent());
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let bx = |l: f32, t: f32, rw: f32, rh: f32| rect(r.left + l * w, r.top + t * h, r.left + (l + rw) * w, r.top + (t + rh) * h);
        match mode {
            0 => {
                p.fill(bx(0.3, 0.06, 0.4, 0.88), 5.0, glass);
                p.fill(bx(0.33, 0.11, 0.21, 0.3), 3.0, white);
                p.fill(bx(0.56, 0.11, 0.11, 0.3), 3.0, fade(accent, 0.8));
                for i in 0..4 {
                    p.fill(bx(0.33 + i as f32 * 0.0875, 0.45, 0.07, 0.14), 2.0, white);
                }
                p.fill(bx(0.33, 0.63, 0.34, 0.1), 2.0, white);
                p.fill(bx(0.33, 0.77, 0.34, 0.1), 2.0, white);
            }
            1 => {
                p.fill(bx(0.28, 0.06, 0.44, 0.88), 5.0, glass);
                for i in 0..9 {
                    let (col, row) = ((i % 3) as f32, (i / 3) as f32);
                    p.fill(bx(0.31 + col * 0.13, 0.11 + row * 0.17, 0.12, 0.14), 3.0, if i < 2 { fade(accent, 0.85) } else { white });
                }
                for (i, fill) in [0.7, 0.55].into_iter().enumerate() {
                    let y = 0.66 + i as f32 * 0.13;
                    p.fill(bx(0.31, y, 0.38, 0.04), 1.0, white);
                    p.fill(bx(0.31, y, 0.38 * fill, 0.04), 1.0, accent);
                }
            }
            _ => {
                p.fill(bx(0.05, 0.4, 0.9, 0.52), 5.0, glass);
                for i in 0..5 {
                    let col = bx(0.075 + i as f32 * 0.172, 0.46, 0.158, 0.4);
                    p.fill(col, 3.0, white);
                    if i == 1 {
                        p.outline(col, 3.0, accent);
                    }
                }
            }
        }
    }

    pub(crate) fn draw_go_centre(&self, p: &Paint, r: D2D_RECT_F, hover: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        if hover > 0.002 {
            p.fill(r, 8.0, fade(pal.hover, hover));
        }
        let ink = self.accent_ink();
        p.text(t("Personnaliser le centre de contrôle"), &f.line, rect(r.left + 12.0, r.top, r.right - 32.0, r.bottom), ink);
        p.text(G_CHEVRON, &f.icon, rect(r.right - 28.0, r.top, r.right - 8.0, r.bottom), ink);
    }

    pub(crate) fn cc_summary(&self, k: usize) -> String {
        let cfg = &self.s.cfg;
        match k {
            0 => format!("{} · {} %", t(looks::chosen_name("controls", "center", cfg)), cfg.opt("controls", "scale")),
            1 => {
                let (n, m) = (cc::order(cfg, false).len(), cc::hidden(cfg, false).len());
                shown_says(n, m)
            }
            2 => glass_says("controls", cfg),
            _ => {
                let n = cc::order(cfg, true).len();
                format!("{n} {}", t(if n == 1 { "élément" } else { "éléments" }))
            }
        }
    }
}
