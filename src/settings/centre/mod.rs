//! The control centre module's stage: the panel alone over the wallpaper, picked and edited in place.
//! The Start menu's and the search bar's modules share the stage, with nothing to pick.

mod edit;
pub(crate) mod look;

use super::*;
use crate::sys::config::CC_ITEMS;
use sheets::control_center::{self as cc, Cc};

const BADGE: f32 = 11.0;
const HINT_H: f32 = 28.0;
const BANNER_H: f32 = 36.0;
// The search bar's own switch, always on its stage.
pub(crate) const LAUNCHER_ON: Ctl = Ctl::Toggle(Flag::Opt("launcher", "on"));
const ISLAND_RADIUS: f32 = 16.0;

// The ✕ that hides an element: 22 across, straddling its top-right corner.
fn badge(r: D2D_RECT_F) -> D2D_RECT_F {
    rect(r.right - 2.0 - BADGE, r.top + 2.0 - BADGE, r.right - 2.0 + BADGE, r.top + 2.0 + BADGE)
}

// The resize handle: a 16-DIP corner just past the bottom-right one.
fn handle(r: D2D_RECT_F) -> D2D_RECT_F {
    rect(r.right - 9.0, r.bottom - 9.0, r.right + 7.0, r.bottom + 7.0)
}

// At `scale` when it fits, smaller otherwise.
pub(crate) fn fit(scale: f32, (w, h): (f32, f32), a: D2D_RECT_F) -> f32 {
    scale.min((a.right - a.left) / w.max(1.0)).min((a.bottom - a.top) / h.max(1.0)).max(0.2)
}

impl App {
    pub(crate) fn in_cc(&self) -> bool {
        self.module == CC_MODULE
    }

    // Islands and Fluent stand tall: stage left, dock right. The strip lies: stage on top.
    pub(crate) fn cc_edge(&self) -> Edge {
        if self.s.cfg.opt("controls", "center") == "strip" { Edge::Bottom } else { Edge::Left }
    }

    // Under the hint and the capsule, and under the banner.
    pub(crate) fn panel_room(&self) -> D2D_RECT_F {
        let s = self.geo().stage;
        let banner = if self.banner_says().is_some() { BANNER_H + 8.0 } else { 0.0 };
        rect(s.left + PAD, s.top + PAD + CAPSULE_H + 12.0 + banner, s.right - PAD, s.bottom - PAD)
    }

    fn shift(&self, key: &str) -> (f32, f32) {
        self.cc_shift.iter().find(|(k, ..)| *k == key).map_or((0.0, 0.0), |(_, _, dx, dy)| (dx.get(), dy.get()))
    }

    fn panel_rect(&self) -> D2D_RECT_F {
        let (w, h, _) = seam::panel_items(self.look());
        let (x, y, z) = (self.cc[0].target(), self.cc[1].target(), self.cc[2].target());
        rect(x, y, x + w * z, y + h * z)
    }

    // Each shown element where it heads (`now` false), or where it's drawn, gliding.
    pub(crate) fn cc_items(&self, now: bool) -> Vec<(Cc, D2D_RECT_F)> {
        let v = |i: usize| if now { self.cc[i].get() } else { self.cc[i].target() };
        let (x, y, z) = (v(0), v(1), v(2));
        let (_, _, items) = seam::panel_items(self.look());
        items
            .into_iter()
            .filter_map(|(key, r)| {
                let c = Cc::of(key)?;
                let (dx, dy) = if now { self.shift(key) } else { (0.0, 0.0) };
                Some((c, rect(x + (r.left + dx) * z, y + (r.top + dy) * z, x + (r.right + dx) * z, y + (r.bottom + dy) * z)))
            })
            .collect()
    }

    // Each element springs from its last place.
    pub(crate) fn sync_cc(&mut self) {
        if !self.in_cc() {
            return;
        }
        let cfg = self.look();
        let (w, h, items) = seam::panel_items(cfg);
        let a = self.panel_room();
        let z = fit(Slide::Opt("controls", "scale").get(cfg) / 100.0, (w, h), a);
        let (cx, cy) = mid(a);
        for (v, to) in self.cc.iter_mut().zip([(cx - w * z / 2.0).round(), (cy - h * z / 2.0).round(), z]) {
            v.set(to);
        }
        for (key, r) in items {
            match self.cc_shift.iter_mut().find(|(k, ..)| *k == key) {
                Some((_, last, dx, dy)) if *last != r => {
                    dx.snap(last.left + dx.get() - r.left);
                    dy.snap(last.top + dy.get() - r.top);
                    dx.set(0.0);
                    dy.set(0.0);
                    *last = r;
                }
                Some(_) => {}
                None => self.cc_shift.push((key, r, Value::dip(0.0, Spring::LAYOUT), Value::dip(0.0, Spring::LAYOUT))),
            }
        }
    }

    // Why what the stage shows isn't in use, and the button that changes it; without one, the banner carries a switch.
    fn banner_says(&self) -> Option<(&'static str, &'static str)> {
        match self.module {
            CC_MODULE if !cc::on_bar(&self.s.cfg) => Some((t("Le widget Contrôles n'est pas sur la barre"), t("L'ajouter"))),
            START_MODULE if !self.s.cfg.flag("startmenu", "replace") => {
                Some((t("Le menu de Windows est utilisé."), t("Utiliser celui d'Atelier")))
            }
            LAUNCHER_MODULE => Some((
                t(if self.flag(Flag::Opt("launcher", "on")) { "Barre de recherche activée" } else { "Barre de recherche désactivée" }),
                "",
            )),
            _ => None,
        }
    }

    fn banner(&self, (says, action): (&str, &str)) -> (D2D_RECT_F, D2D_RECT_F) {
        let (f, s) = (&self.fonts, self.geo_now().stage);
        let top = s.top + PAD + CAPSULE_H + 8.0;
        if action.is_empty() {
            let r = rect(s.left + PAD, top, (s.left + PAD + 78.0 + f.width(says, &f.detail)).ceil(), top + BANNER_H);
            return (r, rect(r.left + 12.0, r.top + 4.0, r.left + 52.0, r.bottom - 4.0));
        }
        let button = (f.width(action, &f.label) + 28.0).ceil();
        let w = (14.0 + f.width(says, &f.detail) + 12.0 + button + 4.0).ceil();
        let r = rect(s.left + PAD, top, (s.left + PAD + w).min(s.right - PAD), top + BANNER_H);
        (r, rect(r.right - 4.0 - button, r.top + 4.0, r.right - 4.0, r.bottom - 4.0))
    }

    pub(crate) fn centre_hit(&self, x: f32, y: f32) -> Option<Hit> {
        if let Some(hit) = self.capsule_hit(x, y) {
            return hit;
        }
        if !inside(&self.geo().stage, x, y) {
            return self.drawer_hit(x, y);
        }
        if self.banner_says().is_some_and(|says| inside(&self.banner(says).1, x, y)) {
            return Some(Hit::Ctl(if self.in_launcher() { LAUNCHER_ON } else { Ctl::Banner }));
        }
        if !self.in_cc() {
            return Some(Hit::Stage);
        }
        let items = self.cc_items(false);
        let grows = self.cc_sel.filter(|_| cc::islands(self.look()));
        if let Some(&(Cc::Item(k), r)) = items.iter().find(|(c, _)| Some(*c) == grows)
            && inside(&inflate(handle(r), 4.0), x, y)
        {
            return Some(Hit::Ctl(Ctl::CcGrow(k)));
        }
        // The badge answers only while it shows: over its element or itself.
        let near = match self.hover {
            Some(Hit::Ctl(Ctl::CcPick(c) | Ctl::CcHide(c))) => Some(c),
            _ => None,
        };
        if let Some(&(c, _)) = items.iter().find(|(c, r)| Some(*c) == near && inside(&badge(*r), x, y)) {
            return Some(Hit::Ctl(Ctl::CcHide(c)));
        }
        Some(items.iter().find(|(_, r)| inside(r, x, y)).map_or(Hit::Stage, |&(c, _)| Hit::Ctl(Ctl::CcPick(c))))
    }

    pub(crate) fn draw_centre(&self, p: &Paint) {
        let (w, h) = self.dims();
        p.transform(Matrix3x2::identity());
        p.fill(rect(0.0, TOP, w, h), 0.0, self.pal().drawer);
        let s = self.geo_now().stage;
        p.clip(s);
        self.draw_wall(p, s);
        match self.module {
            START_MODULE => self.draw_menu_live(p),
            LAUNCHER_MODULE => self.draw_launcher_live(p),
            _ => {
                self.draw_panel(p);
                self.draw_cc_marks(p);
                self.draw_hint(p, s);
            }
        }
        if let Some(says) = self.banner_says() {
            self.draw_banner(p, says);
        }
        p.unclip();
        self.draw_drawer(p);
        self.draw_capsule(p);
        self.draw_cc_lifted(p);
    }

    fn draw_panel(&self, p: &Paint) {
        let cfg = self.look();
        let gap = self.cc_drag.map(|d| d.0).filter(|&c| cc::shown(cfg, c)).map(Cc::key);
        let shift = |key: &str| self.shift(key);
        seam::paint_panel(p.ctx, (self.cc[0].get(), self.cc[1].get()), cfg, self.cc[2].get(), gap, &shift);
    }

    // The desktop, whole and centred: live, with glass under what it carries, else its blurred picture.
    fn draw_wall(&self, p: &Paint, s: D2D_RECT_F) {
        let ((sw, sh), (cx, cy)) = (self.real_screen(), mid(s));
        let (w, h) = (s.right - s.left, s.bottom - s.top);
        let k = (w / sw).max(h / sh);
        let (sw, sh) = (sw * k, sh * k);
        let (x, y) = ((1.0 - w / sw) / 2.0, (1.0 - h / sh) / 2.0);
        let whole = rect(cx - sw / 2.0, cy - sh / 2.0, cx + sw / 2.0, cy + sh / 2.0);
        let live = self.desktop(p, s, [x, y, 1.0 - x, 1.0 - y], whole, 0.0) == desktop::Backdrop::Live;
        if !live {
            self.screen_picture(p, whole, 0.0);
        }
        self.frost_glass(s, live);
    }

    fn frost_glass(&self, s: D2D_RECT_F, live: bool) {
        let Some(frost) = &self.frost else { return };
        if !live {
            return frost.glass(&[], 0.0);
        }
        let ((x, y), z) = if self.in_cc() { ((self.cc[0].get(), self.cc[1].get()), self.cc[2].get()) } else { self.menu_at() };
        let (mut shapes, corner) = match self.module {
            START_MODULE => seam::menu_glass(self.look()),
            LAUNCHER_MODULE => seam::launcher_glass(self.look()),
            _ => seam::panel_glass(self.look()),
        };
        let k = self.dpi / 96.0;
        for r in &mut shapes {
            *r = rect(
                (x + r.left * z).max(s.left) * k,
                (y + r.top * z).max(s.top) * k,
                (x + r.right * z).min(s.right) * k,
                (y + r.bottom * z).min(s.bottom) * k,
            );
        }
        frost.glass(&shapes, corner * z * k);
    }

    // Hovered: a hairline and the ✕. Selected: the accent ring and, in Îlots, the resize corner.
    fn draw_cc_marks(&self, p: &Paint) {
        let accent = self.accent_ink();
        let z = self.cc[2].get();
        let islands = cc::islands(self.look());
        for (c, r) in self.cc_items(true) {
            if self.cc_drag.is_some_and(|d| d.0 == c) {
                continue;
            }
            let radius = (ISLAND_RADIUS * z).min((r.right - r.left).min(r.bottom - r.top) / 2.0);
            let hot = self.anim(Ctl::CcHide(c)).hover.get();
            let hover = self.anim(Ctl::CcPick(c)).hover.get().max(hot).clamp(0.0, 1.0) * f32::from(u8::from(self.cc_drag.is_none()));
            if self.cc_sel == Some(c) {
                p.stroke(inflate(r, 3.0), radius + 3.0, accent, 2.0);
                if let (true, Cc::Item(k)) = (islands, c) {
                    let corner = handle(r);
                    let live = self.anim(Ctl::CcGrow(k)).hover.get().clamp(0.0, 1.0);
                    p.clip(corner);
                    p.stroke(
                        rect(corner.right - 40.0, corner.bottom - 40.0, corner.right - 2.0, corner.bottom - 2.0),
                        14.0,
                        accent,
                        4.0 + live,
                    );
                    p.unclip();
                }
            } else if hover > 0.002 {
                p.stroke(inflate(r, 0.5), radius, rgba(1.0, 1.0, 1.0, 0.45 * hover), 1.0);
            }
            if hover > 0.002 {
                let b = badge(r);
                let (cx, cy) = mid(b);
                p.circle(cx, cy + 2.0, BADGE + 1.0, rgba(0.0, 0.0, 0.0, 0.3 * hover), 0.0);
                p.circle(cx, cy, BADGE, mix(rgba(0.165, 0.184, 0.208, hover), rgba(0.77, 0.17, 0.11, hover), hot.clamp(0.0, 1.0)), 0.0);
                p.text(G_CLOSE, &self.fonts.glyph_sm, b, rgba(1.0, 1.0, 1.0, hover));
            }
        }
    }

    // "Drag to move, click to set": it steps aside while the capsule needs the room.
    fn draw_hint(&self, p: &Paint, s: D2D_RECT_F) {
        let f = &self.fonts;
        let text = t("Glissez pour déplacer, cliquez pour régler");
        let w = (28.0 + f.width(text, &f.detail) + 12.0).ceil();
        let cap = self.capsule(s).0;
        let crowded = s.left + PAD + w + 12.0 > cap.left;
        let a = if crowded { 1.0 - self.bar_in.get().clamp(0.0, 1.0) } else { 1.0 };
        if a <= 0.002 {
            return;
        }
        let top = s.top + PAD + (CAPSULE_H - HINT_H) / 2.0;
        let r = rect(s.left + PAD, top, s.left + PAD + w, top + HINT_H);
        p.fill(r, HINT_H / 2.0, rgba(0.0, 0.0, 0.0, 0.53 * a));
        p.outline(r, HINT_H / 2.0, rgba(1.0, 1.0, 1.0, 0.13 * a));
        p.circle(r.left + 16.0, mid(r).1, 4.0, rgba(0.29, 0.87, 0.5, a), 0.0);
        p.text(text, &f.detail, rect(r.left + 28.0, r.top, r.right - 10.0, r.bottom), rgba(1.0, 1.0, 1.0, 0.92 * a));
    }

    fn draw_banner(&self, p: &Paint, (says, action): (&str, &str)) {
        let f = &self.fonts;
        let (r, button) = self.banner((says, action));
        if action.is_empty() {
            let pal = self.pal();
            p.fill(r, BANNER_H / 2.0, pal.surface);
            p.outline(r, BANNER_H / 2.0, pal.border);
            p.text(says, &f.detail, rect(button.right + 12.0, r.top, r.right - 8.0, r.bottom), pal.text);
            self.draw_ctl(p, LAUNCHER_ON, button, (0.0, 0.0), self.accent());
            return p.transform(Matrix3x2::identity());
        }
        p.fill(r, BANNER_H / 2.0, rgba(0.0, 0.0, 0.0, 0.53));
        p.outline(r, BANNER_H / 2.0, rgba(1.0, 1.0, 1.0, 0.13));
        let text = rect(r.left + 14.0, r.top, button.left - 12.0, r.bottom);
        p.text(says, &f.detail, text, rgba(1.0, 1.0, 1.0, 0.9));
        let a = self.anim(Ctl::Banner);
        let (hover, press) = (a.hover.get().clamp(0.0, 1.0), a.press.get());
        let k = 1.0 - (1.0 - SQUEEZE) * press;
        p.transform(Matrix3x2::scale_around(k, k, Vector2::new(mid(button).0, mid(button).1)));
        let accent = self.accent();
        p.fill(button, (button.bottom - button.top) / 2.0, mix(accent, rgba(1.0, 1.0, 1.0, 1.0), 0.12 * hover));
        p.text(action, &f.label, button, on_accent(accent));
        p.transform(Matrix3x2::identity());
    }

    // What follows the pointer: an element off the stage, or a row of the leaf.
    fn draw_cc_lifted(&self, p: &Paint) {
        let Some((x, y)) = self.mouse else { return };
        p.transform(Matrix3x2::identity());
        if let Some((c, grab, (w, h))) = self.cc_drag {
            let r = rect(x - grab.0, y - grab.1, x - grab.0 + w, y - grab.1 + h);
            p.transform(Matrix3x2::scale_around(1.04, 1.04, Vector2::new(mid(r).0, mid(r).1)));
            p.fill(rect(r.left + 4.0, r.top + 10.0, r.right - 4.0, r.bottom + 14.0), ISLAND_RADIUS, rgba(0.0, 0.0, 0.0, 0.28));
            seam::paint_tile(p.ctx, c.key(), r, self.look());
            p.transform(Matrix3x2::identity());
        }
        if let Some((c, grab)) = self.row_drag {
            let leaf = self.geo_now().leaf;
            let area = self.leaf_area();
            let top = y - grab + cc::ROW_GAP;
            let row = rect(area.left + CARD_PAD, top, area.right - CARD_PAD, top + cc::ROW_H);
            p.clip(leaf);
            p.fill(rect(row.left + 2.0, row.top + 6.0, row.right - 2.0, row.bottom + 10.0), 14.0, rgba(0.0, 0.0, 0.0, 0.25));
            p.fill(row, 12.0, self.pal().surface);
            self.draw_cc_row(p, c, row, 1.0, true);
            self.draw_ctl(p, Ctl::Toggle(Flag::Cc(c)), cc::switch_rect(row), (0.0, 0.0), self.accent());
            p.transform(Matrix3x2::identity());
            p.unclip();
        }
    }
}

// The stage's controls, for their hover springs.
pub(crate) fn stage_ctls() -> impl Iterator<Item = Ctl> {
    cc::all().flat_map(|c| [Ctl::CcPick(c), Ctl::CcHide(c)]).chain((0..CC_ITEMS.len()).map(Ctl::CcGrow))
}
