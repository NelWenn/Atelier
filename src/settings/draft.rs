//! The draft and its history: changes wait for Enregistrer, unless saved at once.

use super::*;
const HISTORY: usize = 50;
const DIALOG: (f32, f32) = (440.0, 176.0);

impl App {
    pub(crate) fn commit(&mut self) {
        self.restage();
        self.snapshot();
        if self.s.cfg.instant {
            self.keep();
        }
    }

    pub(crate) fn commit_soon(&mut self) {
        self.restage_soon();
        if self.s.cfg.instant {
            self.s.saved.clone_from(&self.s.cfg);
            self.write_soon();
        }
    }

    pub(crate) fn restage(&mut self) {
        self.trial = self.trial_now();
        self.show_draft();
        self.arts.get_mut().clear();
        self.clock_timer();
    }

    pub(crate) fn restage_soon(&mut self) {
        self.trial = self.trial_now();
        self.show_draft();
    }

    fn show_draft(&mut self) {
        let cfg = self.trial.as_ref().unwrap_or(&self.s.cfg);
        let preview = self.preview.get_mut();
        preview.set_edge(self.s.cfg.edge);
        preview.set_config(cfg, true);
    }

    pub(crate) fn snapshot(&mut self) {
        if self.s.cfg != self.last {
            let was = std::mem::replace(&mut self.last, self.s.cfg.clone());
            self.history.push(was);
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
            self.future.clear();
        }
    }

    pub(crate) fn step_history(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.history, &mut self.future) } else { (&mut self.future, &mut self.history) };
        let Some(cfg) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.s.cfg, cfg));
        self.last = self.s.cfg.clone();
        self.after_jump();
    }

    pub(crate) fn revert(&mut self) {
        if self.s.cfg != self.s.saved {
            self.s.cfg = self.s.saved.clone();
            self.snapshot();
            self.after_jump();
        }
    }

    fn after_jump(&mut self) {
        if let Some(Item::Widget(_) | Item::Separator(_)) = self.s.selected
            && !self.s.cfg.layout.contains(&self.s.selected.unwrap_or(Item::Clock))
        {
            self.s.selected = None;
        }
        self.end_edit(false);
        self.trial = None;
        self.show_draft();
        self.arts.get_mut().clear();
        self.clock_timer();
        if self.s.cfg.instant {
            self.keep();
        }
        self.changed();
    }

    pub(crate) fn save(&mut self) {
        self.keep();
        self.changed();
    }

    pub(crate) fn keep(&mut self) {
        let was = std::mem::replace(&mut self.s.saved, self.s.cfg.clone());
        if !self.write() {
            self.s.saved = was;
        }
    }

    pub(crate) fn write(&mut self) -> bool {
        if self.write_due {
            unsafe { _ = KillTimer(Some(self.hwnd), TIMER_WRITE) };
            self.write_due = false;
        }
        self.save_failed = !config::save(&self.s.saved);
        if !self.save_failed {
            config::notify_bar();
        }
        !self.save_failed
    }

    pub(crate) fn write_soon(&mut self) {
        if !self.write_due {
            self.write_due = true;
            unsafe { SetTimer(Some(self.hwnd), TIMER_WRITE, 60, None) };
        }
    }

    // In the draft, what is saved and every kept draft: undo never changes it.
    fn everywhere(&mut self, set: impl Fn(&mut Config)) {
        for c in
            std::iter::once(&mut self.s.cfg).chain([&mut self.s.saved, &mut self.last]).chain(&mut self.history).chain(&mut self.future)
        {
            set(c);
        }
    }

    pub(crate) fn apply_now(&mut self, set: impl Fn(&mut Config)) {
        self.everywhere(set);
        self.write();
    }

    pub(crate) fn size_live(&mut self, v: f32) {
        self.everywhere(|c| c.size = v);
        self.restage_soon();
        self.write_soon();
    }

    pub(crate) fn size_done(&mut self) {
        if self.s.cfg.size != self.size_was {
            self.size_before(self.size_was);
        }
        if self.write_due {
            self.write();
        }
        self.restage();
    }

    pub(crate) fn set_size(&mut self, v: f32) {
        if v != self.s.cfg.size {
            self.size_before(self.s.cfg.size);
            self.everywhere(|c| c.size = v);
            self.write();
        }
    }

    pub(crate) fn step_size(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.size_back, &mut self.size_again) } else { (&mut self.size_again, &mut self.size_back) };
        let Some(v) = from.pop() else { return };
        to.push(self.s.cfg.size);
        self.everywhere(|c| c.size = v);
        self.write();
        self.restage();
    }

    fn size_before(&mut self, was: f32) {
        self.size_back.push(was);
        if self.size_back.len() > HISTORY {
            self.size_back.remove(0);
        }
        self.size_again.clear();
    }

    pub(crate) fn hold_close(&mut self) -> bool {
        if self.write_due {
            self.write();
        }
        if self.s.cfg == self.s.saved || self.closing {
            return false;
        }
        self.end_edit(false);
        self.dialog = true;
        self.open_sheet(false);
        self.open_panel(false);
        self.update_hover();
        self.changed();
        true
    }

    fn dialog_rects(&self) -> (D2D_RECT_F, [(Ctl, D2D_RECT_F); 3]) {
        let (w, h) = self.dims();
        let card = rect(
            ((w - DIALOG.0) / 2.0).round(),
            ((h - DIALOG.1) / 2.0).round(),
            ((w + DIALOG.0) / 2.0).round(),
            ((h + DIALOG.1) / 2.0).round(),
        );
        let y = card.bottom - 20.0 - 32.0;
        let mut x = card.right - 20.0;
        let mut out = [(Ctl::Keep, card); 3];
        for (slot, (c, width)) in out.iter_mut().rev().zip([(Ctl::Keep, 112.0), (Ctl::Discard, 150.0), (Ctl::Stay, 90.0)]) {
            *slot = (c, rect(x - width, y, x, y + 32.0));
            x -= width + 8.0;
        }
        (card, out)
    }

    pub(crate) fn dialog_hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (_, buttons) = self.dialog_rects();
        Some(buttons.iter().find(|(_, r)| inside(r, x, y)).map_or(Hit::Scrim, |&(c, _)| Hit::Ctl(c)))
    }

    pub(crate) fn answer(&mut self, c: Ctl) {
        self.dialog = false;
        match c {
            Ctl::Keep => {
                self.save();
                if self.save_failed {
                    return self.changed();
                }
                self.close_now();
            }
            Ctl::Discard => self.close_now(),
            _ => {
                self.quitting = false;
                self.changed()
            }
        }
    }

    fn close_now(&mut self) {
        self.closing = true;
        if self.quitting {
            return side_panel::quit(self.hwnd);
        }
        unsafe { _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    pub(crate) fn draw_dialog(&self, p: &Paint) {
        let k = self.dialog_in.get().clamp(0.0, 1.0);
        if k <= 0.002 {
            return;
        }
        let (f, pal) = (&self.fonts, self.pal());
        let (w, h) = self.dims();
        p.transform(Matrix3x2::identity());
        p.fill(rect(0.0, TOP, w, h), 0.0, rgba(0.0, 0.0, 0.0, 0.35 * k));
        let (card, buttons) = self.dialog_rects();
        let s = 0.96 + 0.04 * k;
        let (cx, cy) = mid(card);
        p.transform(Matrix3x2::scale_around(s, s, Vector2::new(cx, cy)));
        p.push(inflate(card, 24.0), k);
        for i in 1..=4 {
            let d = i as f32 * 3.0;
            p.fill(rect(card.left - d, card.top - d + 6.0, card.right + d, card.bottom + d + 6.0), 16.0 + d, rgba(0.0, 0.0, 0.0, 0.05));
        }
        p.fill(card, 16.0, pal.sheet_solid);
        p.outline(card, 16.0, pal.border);
        let x = card.left + 22.0;
        p.text(t("Enregistrer les modifications ?"), &f.title, rect(x, card.top + 18.0, card.right - 22.0, card.top + 46.0), pal.text);
        let n = self.pending_all;
        let says =
            format!("{n} {} · {}", if n > 1 { t("modifications") } else { t("modification") }, t("pas encore appliquées à la barre"));
        p.text(&says, &f.note, rect(x, card.top + 52.0, card.right - 22.0, card.top + 92.0), pal.muted);
        for (c, r) in buttons {
            let hover = self.anim(c).hover.get();
            let label = match c {
                Ctl::Keep => t("Enregistrer"),
                Ctl::Discard => t("Ne pas enregistrer"),
                _ => t("Annuler"),
            };
            if c == Ctl::Keep {
                p.fill(r, 8.0, mix(rgb8(self.s.cfg.accent), rgba(0.0, 0.0, 0.0, 1.0), 0.12 - 0.12 * hover));
                p.text(label, &f.center, r, rgba(1.0, 1.0, 1.0, 1.0));
            } else {
                p.fill(r, 8.0, pal.button);
                if hover > 0.002 {
                    p.fill(r, 8.0, fade(pal.hover, hover));
                }
                p.outline(r, 8.0, pal.button_border);
                p.text(label, &f.center, r, pal.text);
            }
        }
        p.pop();
        p.transform(Matrix3x2::identity());
    }
}
