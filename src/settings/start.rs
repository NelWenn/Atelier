//! The Start menu module: its live menu on the stage, its sketches, tile pictures and summaries.

use super::*;
use centre::look;
use sheets::start_menu::CONTENT;

impl App {
    pub(crate) fn in_start(&self) -> bool {
        self.module == START_MODULE
    }

    // What the menu shows loads in the background, once; the stage repaints when it's there.
    pub(crate) fn warm_menu(&mut self) {
        if !std::mem::replace(&mut self.menu_warm, true) {
            seam::warm_menu(self.repainter());
        }
    }

    // Repaints the stage, from any thread.
    pub(crate) fn repainter(&self) -> Box<dyn Fn() + Send> {
        let hwnd = self.hwnd.0 as isize;
        Box::new(move || unsafe { _ = PostMessageW(Some(HWND(hwnd as _)), WM_MENU, WPARAM(0), LPARAM(0)) })
    }

    // The menu's size at zoom 1, or the search bar's in its module.
    fn menu_size(&self) -> (f32, f32) {
        if self.in_launcher() { seam::launcher_size(self.look()) } else { seam::menu_size(self.look()) }
    }

    // The menu's centre and its drawn width: a style of another size glides on from the last one's width.
    pub(crate) fn sync_start(&mut self) {
        if !self.in_start() && !self.in_launcher() {
            return;
        }
        let a = self.panel_room();
        let (w, h) = self.menu_size();
        let (cx, cy) = mid(a);
        let scale = if self.in_launcher() { 1.0 } else { Slide::Opt("startmenu", "scale").get(self.look()) / 100.0 };
        let wide = w * centre::fit(scale, (w, h), a);
        for (v, to) in self.cc.iter_mut().zip([cx, cy, wide]) {
            v.set(to);
        }
    }

    pub(crate) fn draw_menu_live(&self, p: &Paint) {
        let (at, z) = self.menu_at();
        seam::paint_menu(p.ctx, at, self.look(), z);
    }

    // Where the menu is drawn, on whole pixels, and its zoom.
    pub(crate) fn menu_at(&self) -> ((f32, f32), f32) {
        let (w, h) = self.menu_size();
        let [cx, cy, wide] = self.cc.map(|v| v.get());
        let z = wide / w.max(1.0);
        let k = self.dpi / 96.0;
        let snap = |v: f32| (v * k).round() / k;
        ((snap(cx - wide / 2.0), snap(cy - h * z / 2.0)), z)
    }

    // A style's sketch: classic, two panes, pages, islands.
    pub(crate) fn menu_art(&self, p: &Paint, r: D2D_RECT_F, style: usize) {
        self.backdrop(p, r, 8.0, 0.3 + 0.1 * style as f32);
        let (glass, white, accent) = (rgba(0.06, 0.08, 0.1, 0.6), rgba(1.0, 1.0, 1.0, 0.18), self.accent());
        let h = (r.bottom - r.top) * 0.88;
        let w = h * 1.35;
        let (x, y) = (mid(r).0 - w / 2.0, mid(r).1 - h / 2.0);
        let bx = |l: f32, t: f32, bw: f32, bh: f32| rect(x + l * w, y + t * h, x + (l + bw) * w, y + (t + bh) * h);
        // Apps spread evenly over a box, the first in the accent.
        let apps = |area: D2D_RECT_F, cols: usize, rows: usize| {
            let (cw, ch) = ((area.right - area.left) / cols as f32, (area.bottom - area.top) / rows as f32);
            for i in 0..cols * rows {
                let (cx, cy) = (area.left + cw * ((i % cols) as f32 + 0.5), area.top + ch * ((i / cols) as f32 + 0.5));
                p.circle(cx, cy, h * 0.04, if i == 0 { accent } else { rgba(1.0, 1.0, 1.0, 0.45) }, 0.0);
            }
        };
        match style {
            0 => {
                p.fill(bx(0.0, 0.0, 1.0, 1.0), 6.0, glass);
                p.fill(bx(0.07, 0.08, 0.86, 0.11), 3.0, white);
                apps(bx(0.05, 0.25, 0.9, 0.32), 6, 2);
                for i in 0..5 {
                    p.fill(bx(0.07 + i as f32 * 0.176, 0.62, 0.156, 0.16), 2.0, white);
                }
                p.fill(bx(0.07, 0.88, 0.86, 0.03), 1.0, white);
            }
            1 => {
                p.fill(bx(0.0, 0.0, 1.0, 1.0), 6.0, glass);
                for i in 0..6 {
                    p.fill(bx(0.06, 0.09 + i as f32 * 0.145, 0.24, 0.08), 2.0, white);
                }
                p.fill(bx(0.35, 0.08, 0.005, 0.84), 0.0, white);
                p.fill(bx(0.41, 0.08, 0.53, 0.11), 3.0, white);
                apps(bx(0.39, 0.26, 0.57, 0.66), 4, 3);
            }
            2 => {
                p.fill(bx(0.0, 0.0, 1.0, 1.0), 6.0, glass);
                p.fill(bx(0.07, 0.08, 0.86, 0.11), 3.0, white);
                apps(bx(0.07, 0.24, 0.86, 0.54), 5, 3);
                for i in 0..3 {
                    p.fill(bx(0.2 + i as f32 * 0.205, 0.84, 0.19, 0.09), 2.0, if i == 0 { accent } else { white });
                }
            }
            _ => {
                p.fill(bx(0.0, 0.0, 0.67, 0.79), 6.0, glass);
                apps(bx(0.03, 0.05, 0.61, 0.69), 4, 3);
                p.fill(bx(0.0, 0.84, 0.67, 0.16), 4.0, glass);
                p.fill(bx(0.05, 0.89, 0.34, 0.06), 1.5, white);
                for i in 0..3 {
                    let top = i as f32 * 0.345;
                    p.fill(bx(0.71, top, 0.29, 0.31), 4.0, glass);
                    p.fill(bx(0.755, top + 0.08, 0.2, 0.06), 1.5, white);
                }
            }
        }
    }

    // The dock tiles' pictures: the chosen style, what the menu shows, its glass, the Windows key.
    pub(crate) fn start_tile_art(&self, p: &Paint, r: D2D_RECT_F, k: usize) {
        let cfg = &self.s.cfg;
        let white = |a: f32| rgba(1.0, 1.0, 1.0, a);
        match k {
            0 => {
                let style = looks::values("startmenu", "style").iter().position(|(v, _)| *v == cfg.opt("startmenu", "style"));
                self.menu_art(p, r, style.unwrap_or(0));
            }
            1 => {
                p.fill(r, 8.0, rgba(0.0, 0.0, 0.0, 0.27));
                self.glyph_row(p, r, &CONTENT.map(|(key, _, glyph)| (glyph, if cfg.flag("startmenu", key) { 0.85 } else { 0.25 })));
            }
            2 => self.glass_art(p, r, "startmenu"),
            _ => {
                p.fill(r, 8.0, rgba(0.0, 0.0, 0.0, 0.27));
                let (cx, cy) = mid(r);
                let key = rect(cx - 24.0, cy - 24.0, cx + 24.0, cy + 24.0);
                p.fill(key, 10.0, white(0.1));
                p.outline(key, 10.0, white(0.2));
                let ink = if cfg.flag("startmenu", "replace") { self.accent() } else { white(0.45) };
                for (x, y) in [(cx - 10.0, cy - 10.0), (cx + 1.0, cy - 10.0), (cx - 10.0, cy + 1.0), (cx + 1.0, cy + 1.0)] {
                    p.fill(rect(x, y, x + 9.0, y + 9.0), 1.0, ink);
                }
            }
        }
    }

    // The top of a pane, its corners and glass as set.
    pub(crate) fn glass_art(&self, p: &Paint, r: D2D_RECT_F, owner: &str) {
        self.backdrop(p, r, 8.0, 0.5);
        let num = |key: &str| self.s.cfg.opt(owner, key).parse::<f32>().unwrap_or(0.0);
        let pane = rect(r.left + 28.0, r.top + 16.0, r.right - 28.0, r.bottom + 48.0);
        p.clip(r);
        p.fill(pane, num("corner"), rgba(0.078, 0.106, 0.133, num("opacity") / 100.0));
        p.outline(pane, num("corner"), rgba(1.0, 1.0, 1.0, 0.25));
        p.unclip();
    }

    pub(crate) fn start_summary(&self, k: usize) -> String {
        let cfg = &self.s.cfg;
        match k {
            0 => format!("{} · {} %", t(looks::chosen_name("startmenu", "style", cfg)), cfg.opt("startmenu", "scale")),
            1 => {
                let n = CONTENT.iter().filter(|(key, ..)| cfg.flag("startmenu", key)).count();
                look::shown_says(n, CONTENT.len() - n)
            }
            2 => look::glass_says("startmenu", cfg),
            _ => t(match (cfg.flag("startmenu", "replace"), cfg.flag("startmenu", "winkey")) {
                (false, _) => "Menu de Windows",
                (_, true) => "Bouton et touche Windows",
                _ => "Bouton Démarrer",
            })
            .to_owned(),
        }
    }
}
