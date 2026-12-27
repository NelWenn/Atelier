//! The capsule of pending changes over the stage.

use super::*;

impl App {
    pub(crate) fn capsule(&self, c: D2D_RECT_F) -> (D2D_RECT_F, [(Ctl, D2D_RECT_F); 4]) {
        let f = &self.fonts;
        let text = self.says.1;
        let save = (f.width(t("Enregistrer"), &f.strong_sm) + 28.0).ceil();
        let width = 28.0 + text + 12.0 + 1.0 + 4.0 + 3.0 * 32.0 + 8.0 + save + 4.0;
        let (x, y) = match self.dock_edge() {
            Edge::Bottom | Edge::Left => (c.right - PAD - width, c.top + PAD),
            Edge::Top => (c.right - PAD - width, c.bottom - PAD - CAPSULE_H),
            Edge::Right => (c.left + PAD, c.top + PAD),
        };
        let cap = rect(x.round(), y.round(), (x + width).round(), (y + CAPSULE_H).round());
        let icons = cap.left + 28.0 + text + 12.0 + 1.0 + 4.0;
        let icon = |k: f32| rect(icons + k * 32.0, cap.top + 4.0, icons + (k + 1.0) * 32.0, cap.bottom - 4.0);
        let buttons = [
            (Ctl::Undo, icon(0.0)),
            (Ctl::Redo, icon(1.0)),
            (Ctl::Revert, icon(2.0)),
            (Ctl::Save, rect(cap.right - 4.0 - save, cap.top + 4.0, cap.right - 4.0, cap.bottom - 4.0)),
        ];
        (cap, buttons)
    }

    pub(crate) fn capsule_hit(&self, x: f32, y: f32) -> Option<Option<Hit>> {
        if self.s.cfg == self.s.saved || self.module > LAUNCHER_MODULE {
            return None;
        }
        let (cap, buttons) = self.capsule(self.geo().stage);
        if !inside(&cap, x, y) {
            return None;
        }
        Some(buttons.iter().find(|(_, r)| inside(r, x, y)).map(|&(c, _)| Hit::Ctl(c)))
    }

    pub(crate) fn draw_capsule(&self, p: &Paint) {
        let k = self.bar_in.get();
        let tint = rgba(0.06, 0.08, 0.09, 0.55);
        if k <= 0.002 {
            if let Some(frost) = &self.frost {
                frost.capsule(rect(0.0, 0.0, 0.0, 0.0), 0.0, tint, 0.0, false);
            }
            return;
        }
        let (cap, buttons) = self.capsule(self.geo_now().stage);
        let (cx, cy) = mid(cap);
        let s = 0.9 + 0.1 * k;
        let live = self.thumb.get().id != 0;
        if let Some(frost) = &self.frost {
            let (px, (hw, hh)) = (self.dpi / 96.0, ((cap.right - cap.left) / 2.0 * s, (cap.bottom - cap.top) / 2.0 * s));
            let r = rect((cx - hw) * px, (cy - hh) * px, (cx + hw) * px, (cy + hh) * px);
            frost.capsule(r, hh * px, tint, k.clamp(0.0, 1.0), live);
        }
        let f = &self.fonts;
        let a = k.clamp(0.0, 1.0);
        p.transform(Matrix3x2::translation(-cx, -cy) * Matrix3x2::scale(s, s) * Matrix3x2::translation(cx, cy));
        p.fill(rect(cap.left, cap.top + 3.0, cap.right, cap.bottom + 4.0), CAPSULE_H / 2.0, rgba(0.0, 0.0, 0.0, 0.2 * a));
        if live && self.frost.is_some() {
            unsafe { p.ctx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY) };
            p.fill(cap, CAPSULE_H / 2.0, rgba(0.0, 0.0, 0.0, 0.0));
            unsafe { p.ctx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER) };
        } else {
            p.fill(cap, CAPSULE_H / 2.0, rgba(0.08, 0.1, 0.11, 0.9 * a));
        }
        p.push(inflate(cap, 2.0), a);
        p.outline(cap, CAPSULE_H / 2.0, rgba(1.0, 1.0, 1.0, 0.15));
        let white = rgba(1.0, 1.0, 1.0, 1.0);
        let accent = self.accent_ink();
        p.circle(cap.left + 16.0, cy, 4.0, accent, 0.0);
        let (says, text) = (&self.says.0, self.says.1);
        p.text(says, &f.strong_sm, rect(cap.left + 28.0, cap.top, cap.left + 30.0 + text, cap.bottom), white);
        let rule = cap.left + 28.0 + text + 12.0;
        p.fill(rect(rule, cy - 9.0, rule + 1.0, cy + 9.0), 0.0, rgba(1.0, 1.0, 1.0, 0.16));
        for (c, r) in buttons {
            let hover = self.anim(c).hover.get();
            if c == Ctl::Save {
                p.fill(r, (r.bottom - r.top) / 2.0, mix(accent, rgba(0.0, 0.0, 0.0, 1.0), 0.12 * (1.0 - hover)));
                p.text(t("Enregistrer"), &f.strong_sm, rect(r.left + 14.0, r.top, r.right - 12.0, r.bottom), on_accent(accent));
                continue;
            }
            let (glyph, on) = match c {
                Ctl::Undo => (G_UNDO, !self.history.is_empty()),
                Ctl::Redo => (G_REDO, !self.future.is_empty()),
                _ => (G_CLOSE, true),
            };
            let (bx, by) = mid(r);
            if hover > 0.002 && on {
                p.circle(bx, by, 15.0, rgba(1.0, 1.0, 1.0, 0.14 * hover), 0.0);
            }
            p.text(glyph, &f.icon, r, if on { white } else { rgba(1.0, 1.0, 1.0, 0.35) });
        }
        p.pop();
        let dy = if self.dock_edge() == Edge::Top { -(CAPSULE_H + 36.0) } else { 0.0 };
        for (c, r) in buttons {
            let hover = self.anim(c).hover.get().clamp(0.0, 1.0) * a;
            let name = match c {
                Ctl::Undo => format!("{} · Ctrl+Z", t("Retour")),
                Ctl::Redo => format!("{} · Ctrl+Y", t("Remettre")),
                Ctl::Revert => t("Annuler les modifications").to_owned(),
                _ => continue,
            };
            if hover > 0.02 {
                let w = f.width(&name, &f.detail) + 20.0;
                let bx = mid(r).0;
                let tip = rect(bx - w / 2.0, cap.bottom + 8.0 + dy, bx + w / 2.0, cap.bottom + 32.0 + dy);
                p.fill(tip, 8.0, rgba(0.1, 0.12, 0.14, 0.96 * hover));
                p.outline(tip, 8.0, rgba(1.0, 1.0, 1.0, 0.1 * hover));
                p.text(&name, &f.chip, tip, rgba(1.0, 1.0, 1.0, hover));
            }
        }
        p.transform(Matrix3x2::identity());
    }
}
