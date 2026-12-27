//! The title row: logo, module switcher, gear and the window buttons.

use super::*;

const ROW: f32 = 32.0;
const CAPTION_BUTTON: f32 = 36.0;
const LOGO: f32 = 24.0;

impl App {
    pub(crate) fn draw_soon(&self, p: &Paint) {
        let (f, pal) = (&self.fonts, self.pal());
        let w = self.dims().0;
        let (name, glyph, about) = MODULES[self.module];
        let card = rect(((w - 480.0) / 2.0).round(), TOP + 56.0, ((w + 480.0) / 2.0).round(), TOP + 56.0 + 236.0);
        p.fill(card, 14.0, pal.card);
        p.outline(card, 14.0, pal.border);
        let (cx, _) = mid(card);
        let well = rect(cx - 30.0, card.top + 28.0, cx + 30.0, card.top + 88.0);
        p.fill(well, 16.0, pal.hover);
        p.text(glyph, &f.glyph_lg, well, pal.text);
        let centred = |s: &str, format: &IDWriteTextFormat, top: f32, h: f32, color: D2D1_COLOR_F| {
            if let Some(l) = f.layout(s, format, card.right - card.left - 48.0, h) {
                unsafe { _ = l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER) };
                p.layout(&l, card.left + 24.0, top, color);
            }
        };
        centred(t(name), &f.h1, card.top + 104.0, 34.0, pal.text);
        let chip_w = f.width(t("Bientôt"), &f.detail) + 20.0;
        let chip = rect(cx - chip_w / 2.0, card.top + 146.0, cx + chip_w / 2.0, card.top + 168.0);
        p.fill(chip, 11.0, fade(self.accent(), 0.18));
        p.text(t("Bientôt"), &f.chip, chip, self.accent_ink());
        centred(t(about), &f.about, card.top + 180.0, 40.0, pal.muted);
    }

    pub(crate) fn show_module(&mut self, i: usize) {
        if i == self.module || self.carry.is_some() || self.pressed.is_some() {
            return;
        }
        self.open_panel(false);
        self.module = i;
        self.end_edit(false);
        self.s.menu = None;
        if i > LAUNCHER_MODULE {
            self.detach_desktop();
        } else if self.thumb.get().id == 0 {
            self.attach_desktop();
        }
        match i {
            START_MODULE => self.warm_menu(),
            LAUNCHER_MODULE => self.warm_launcher(),
            _ => {}
        }
        self.clock_timer();
        self.slots.clear();
        self.cc_sel = None;
        self.update_hover();
        self.sync();
        // A module arrives in place, not flying in from the last one's layout.
        let areas = self.areas.iter_mut().chain(&mut self.cc).chain(self.cc_shift.iter_mut().flat_map(|(.., x, y)| [x, y]));
        for v in areas {
            v.snap(v.target());
        }
        self.changed();
    }

    pub(crate) fn module_rects(&self) -> [D2D_RECT_F; MODULES.len()] {
        let f = &self.fonts;
        let (top, bottom) = ((TOP - ROW) / 2.0, (TOP + ROW) / 2.0);
        let mut x = (PAD + LOGO + 8.0 + f.width("Atelier", &f.brand) + 24.0).round();
        let mut out = [rect(0.0, 0.0, 0.0, 0.0); MODULES.len()];
        for (i, (r, w)) in out.iter_mut().zip(self.module_w).enumerate() {
            let soon = if i <= LAUNCHER_MODULE { 0.0 } else { f.width(t("bientôt"), &f.detail) + 18.0 };
            *r = rect(x, top, x + 44.0 + w + soon, bottom);
            x = r.right;
        }
        out
    }

    pub(crate) fn gear_rect(&self) -> D2D_RECT_F {
        let right = self.caption_rects()[0].left - 12.0;
        rect(right - ROW, (TOP - ROW) / 2.0, right, (TOP + ROW) / 2.0)
    }

    pub(crate) fn caption_rects(&self) -> [D2D_RECT_F; 3] {
        let right = self.dims().0 - 8.0;
        std::array::from_fn(|i| {
            let r = right - (2 - i) as f32 * (CAPTION_BUTTON + 4.0);
            rect(r - CAPTION_BUTTON, (TOP - ROW) / 2.0, r, (TOP + ROW) / 2.0)
        })
    }

    pub(crate) fn caption_at(&self, at: POINT) -> Option<usize> {
        let k = 96.0 / self.dpi;
        self.caption_rects().iter().position(|r| inside(r, at.x as f32 * k, at.y as f32 * k))
    }

    pub(crate) fn frame_at(&self, at: POINT) -> bool {
        let k = 96.0 / self.dpi;
        let (x, y) = (at.x as f32 * k, at.y as f32 * k);
        y < TOP && !inside(&self.gear_rect(), x, y) && !self.module_rects().iter().any(|r| inside(r, x, y))
    }

    // The window buttons get non-client messages: their hit codes are Windows' own.
    pub(crate) fn caption_input(&mut self, msg: u32, wp: WPARAM) -> Option<LRESULT> {
        let button = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].iter().position(|&h| h as usize == wp.0);
        match msg {
            WM_NCMOUSEMOVE if button != self.caption_hot => {
                if button.is_some() {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe { _ = TrackMouseEvent(&mut track) };
                }
                self.caption_hot = button;
                self.changed();
            }
            WM_NCMOUSELEAVE if self.caption_hot.is_some() || self.caption_down.is_some() => {
                (self.caption_hot, self.caption_down) = (None, None);
                self.changed();
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button.is_some() => {
                self.caption_down = button;
                self.changed();
                return Some(LRESULT(0));
            }
            WM_NCLBUTTONUP => {
                if button.is_some() && button == self.caption_down {
                    let zoomed = unsafe { IsZoomed(self.hwnd) }.as_bool();
                    let cmd = match button {
                        Some(0) => SC_MINIMIZE,
                        Some(1) if zoomed => SC_RESTORE,
                        Some(1) => SC_MAXIMIZE,
                        _ => SC_CLOSE,
                    };
                    unsafe { _ = PostMessageW(Some(self.hwnd), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0)) };
                }
                // The window may move from under the pointer: no hover left behind.
                (self.caption_hot, self.caption_down) = (None, None);
                self.changed();
                return button.map(|_| LRESULT(0));
            }
            _ => {}
        }
        None
    }

    pub(crate) fn draw_header(&self, p: &Paint) {
        let (f, pal) = (&self.fonts, self.pal());
        let (w, mid) = (self.dims().0, TOP / 2.0);
        self.chrome(p.ctx, |c| {
            if let Some(logo) = &c.logo {
                let r = rect(PAD, mid - LOGO / 2.0, PAD + LOGO, mid + LOGO / 2.0);
                unsafe { p.ctx.DrawBitmap(logo, Some(&r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
            }
        });
        let name = PAD + LOGO + 8.0;
        p.text("Atelier", &f.brand, rect(name, 0.0, name + f.width("Atelier", &f.brand) + 2.0, TOP), pal.text);

        let rects = self.module_rects();
        let well = rect(rects[0].left, rects[0].top, rects[MODULES.len() - 1].right, rects[0].bottom);
        p.fill(well, 10.0, pal.seg_track);
        for (i, r) in rects.iter().enumerate() {
            let pill = inflate(*r, -2.0);
            if i == self.module {
                p.fill(rect(pill.left, pill.top + 1.0, pill.right, pill.bottom + 1.0), 8.0, pal.seg_shadow);
                p.fill(pill, 8.0, pal.seg_thumb);
            } else if self.mods[i].get() > 0.002 {
                p.fill(pill, 8.0, fade(pal.hover, self.mods[i].get()));
            }
            let ink = if i == self.module { pal.text } else { pal.muted };
            p.text(MODULES[i].1, &f.icon, rect(pill.left + 10.0, mid - 8.0, pill.left + 26.0, mid + 8.0), ink);
            let label = rect(pill.left + 32.0, pill.top, pill.left + 32.0 + self.module_w[i] + 2.0, pill.bottom);
            p.text(t(MODULES[i].0), if i == self.module { &f.strong_sm } else { &f.line_sm }, label, ink);
            if i > LAUNCHER_MODULE {
                let chip = rect(label.right + 6.0, mid - 9.0, pill.right - 8.0, mid + 9.0);
                p.fill(chip, 9.0, pal.hover);
                p.text(t("bientôt"), &f.chip, chip, pal.muted);
            }
        }

        let g = self.gear_rect();
        p.fill(g, 8.0, pal.button);
        if self.gear.get() > 0.002 {
            p.fill(g, 8.0, fade(pal.hover, self.gear.get()));
        }
        p.outline(g, 8.0, pal.button_border);
        p.text(G_GEAR, &f.glyph, g, pal.text);
        let warn = self.warn.get();
        if warn > 0.002 {
            p.text(t("Réglages non enregistrés"), &f.detail, rect(g.left - 190.0, 0.0, g.left - 10.0, TOP), fade(WARNING, warn));
        }

        let zoomed = unsafe { IsZoomed(self.hwnd) }.as_bool();
        for (i, r) in self.caption_rects().into_iter().enumerate() {
            let hover = self.caps[i].get().clamp(0.0, 1.0);
            let held = self.caption_down == Some(i) && self.caption_hot == Some(i);
            let ink = if i == 2 {
                p.fill(r, 8.0, rgba(0.769, 0.169, 0.11, hover * if held { 0.8 } else { 1.0 }));
                mix(pal.text, rgba(1.0, 1.0, 1.0, 1.0), hover)
            } else {
                p.fill(r, 8.0, fade(pal.hover, hover));
                if held {
                    p.fill(r, 8.0, fade(pal.text, 0.06));
                }
                pal.text
            };
            let glyph = [G_MINIMIZE, if zoomed { G_RESTORE } else { G_MAXIMIZE }, G_CLOSE_WINDOW][i];
            p.text(glyph, &f.glyph_sm, r, ink);
        }
        p.fill(rect(0.0, TOP - 1.0, w, TOP), 0.0, pal.rule);
    }

    pub(crate) fn relabel(&mut self) {
        let f = &self.fonts;
        self.module_w = std::array::from_fn(|i| f.width(t(MODULES[i].0), &f.strong_sm));
        self.slots.clear();
        self.arts.get_mut().clear();
    }
}
