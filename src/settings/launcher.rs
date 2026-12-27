//! The search bar's module: its live bar on the stage, tile pictures and summaries.

use super::*;
use centre::look;
use sheets::launcher::FEATURES;

impl App {
    pub(crate) fn in_launcher(&self) -> bool {
        self.module == LAUNCHER_MODULE
    }

    pub(crate) fn warm_launcher(&mut self) {
        if !std::mem::replace(&mut self.launcher_warm, true) {
            seam::warm_launcher(self.repainter());
        }
    }

    pub(crate) fn draw_launcher_live(&self, p: &Paint) {
        let (at, z) = self.menu_at();
        seam::paint_launcher(p.ctx, at, self.look(), z);
    }

    // The dock tiles' pictures: what it does, its shape and glass, its keys.
    pub(crate) fn launcher_tile_art(&self, p: &Paint, r: D2D_RECT_F, k: usize) {
        let (cfg, f) = (&self.s.cfg, &self.fonts);
        let white = |a: f32| rgba(1.0, 1.0, 1.0, a);
        let (cx, cy) = mid(r);
        match k {
            0 => {
                p.fill(r, 8.0, rgba(0.0, 0.0, 0.0, 0.27));
                // Four fit: the sources, without the suggestions.
                let lit = FEATURES.map(|(key, _, glyph)| (glyph, if cfg.flag("launcher", key) { 0.85 } else { 0.25 }));
                self.glyph_row(p, r, &lit[1..]);
            }
            1 => {
                self.backdrop(p, r, 8.0, 0.4);
                let width = Slide::Opt("launcher", "width");
                let w = (r.right - r.left - 20.0) * (0.6 + 0.4 * fraction(width.get(cfg), width.range()));
                let rows = if cfg.flag("launcher", "suggest") { 2 } else { 0 };
                let h = 24.0 + 16.0 * rows as f32;
                let bar = rect(cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
                let num = |key: &str| cfg.opt("launcher", key).parse::<f32>().unwrap_or(0.0);
                let corner = num("corner") * 0.4;
                p.fill(bar, corner, rgba(0.06, 0.08, 0.1, num("opacity") / 100.0));
                p.outline(bar, corner, white(0.2));
                let y = bar.top + 12.0;
                p.text(G_FIND, &f.glyph_sm, rect(bar.left + 6.0, y - 8.0, bar.left + 22.0, y + 8.0), white(0.85));
                p.fill(rect(bar.left + 26.0, y - 2.0, bar.left + 26.0 + w * 0.35, y + 2.0), 2.0, white(0.35));
                for i in 0..rows {
                    let y = y + 16.0 * (i + 1) as f32;
                    p.fill(rect(bar.left + 10.0, y - 4.0, bar.left + 18.0, y + 4.0), 2.0, if i == 0 { self.accent() } else { white(0.45) });
                    p.fill(rect(bar.left + 26.0, y - 2.0, bar.right - 14.0, y + 2.0), 2.0, white(0.18));
                }
            }
            _ => {
                p.fill(r, 8.0, rgba(0.0, 0.0, 0.0, 0.27));
                let keys: Vec<&str> = t(looks::chosen_name("launcher", "keys", cfg)).split(" + ").collect();
                let cap = |key: &str| f.width(key, &f.label) + 24.0;
                let ink = white(if cfg.flag("launcher", "on") { 0.9 } else { 0.4 });
                let mut x = cx - (keys.iter().map(|key| cap(key) + 8.0).sum::<f32>() - 8.0) / 2.0;
                for key in keys {
                    let r = rect(x, cy - 16.0, x + cap(key), cy + 16.0);
                    p.fill(r, 8.0, white(0.1));
                    p.outline(r, 8.0, white(0.2));
                    p.text(key, &f.label, r, ink);
                    x = r.right + 8.0;
                }
            }
        }
    }

    pub(crate) fn launcher_summary(&self, k: usize) -> String {
        let cfg = &self.s.cfg;
        match k {
            0 => {
                let n = FEATURES.iter().filter(|(key, ..)| cfg.flag("launcher", key)).count();
                format!("{n} {}", t(if n < 2 { "activée" } else { "activées" }))
            }
            1 => format!("{} px · {}", cfg.opt("launcher", "width"), look::glass_says("launcher", cfg)),
            _ if cfg.flag("launcher", "on") => t(looks::chosen_name("launcher", "keys", cfg)).to_owned(),
            _ => t("Désactivée").to_owned(),
        }
    }
}
