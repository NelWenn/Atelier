//! The title row: logo, module switcher and gear.

use super::*;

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
        if i == 0 {
            self.attach_desktop();
        } else {
            self.detach_desktop();
        }
        self.clock_timer();
        self.slots.clear();
        self.update_hover();
        self.changed();
    }

    pub(crate) fn module_rects(&self) -> [D2D_RECT_F; MODULES.len()] {
        let f = &self.fonts;
        let mut x = PAD + 36.0 + f.width("Atelier", &f.brand) + 6.0;
        let mut out = [rect(0.0, 0.0, 0.0, 0.0); MODULES.len()];
        for (i, (r, w)) in out.iter_mut().zip(self.module_w).enumerate() {
            let soon = if i == 0 { 0.0 } else { f.width(t("bientôt"), &f.detail) + 18.0 };
            *r = rect(x, (TOP - 28.0) / 2.0, x + 40.0 + w + soon, (TOP + 28.0) / 2.0);
            x = r.right + 4.0;
        }
        out
    }

    pub(crate) fn gear_rect(&self) -> D2D_RECT_F {
        let right = self.dims().0 - self.caption_w - 8.0;
        rect(right - 32.0, (TOP - 32.0) / 2.0, right, (TOP + 32.0) / 2.0)
    }

    pub(crate) fn frame_at(&self, at: POINT) -> bool {
        let k = 96.0 / self.dpi;
        let (x, y) = (at.x as f32 * k, at.y as f32 * k);
        y < TOP && !inside(&self.gear_rect(), x, y) && !self.module_rects().iter().any(|r| inside(r, x, y))
    }

    pub(crate) fn read_caption(&mut self) {
        let mut b = RECT::default();
        let (mut w, mut c) = (RECT::default(), POINT::default());
        let read = unsafe {
            DwmGetWindowAttribute(self.hwnd, DWMWA_CAPTION_BUTTON_BOUNDS, (&raw mut b).cast(), size_of::<RECT>() as u32).is_ok()
                && GetWindowRect(self.hwnd, &mut w).is_ok()
                && windows::Win32::Graphics::Gdi::ClientToScreen(self.hwnd, &mut c).as_bool()
        };
        let right = (c.x - w.left) as f32 + self.size.0 as f32;
        let dips = (right - b.left as f32) * 96.0 / self.dpi;
        self.caption_w = if read && b.right > b.left { dips.clamp(CAPTION_W / 2.0, CAPTION_W * 2.0) } else { CAPTION_W };
    }

    pub(crate) fn draw_header(&self, p: &Paint) {
        let (f, pal) = (&self.fonts, self.pal());
        let mid = TOP / 2.0;
        self.chrome(p.ctx, |c| {
            if let Some(logo) = &c.logo {
                unsafe {
                    p.ctx.DrawBitmap(
                        logo,
                        Some(&rect(PAD, mid - 11.0, PAD + 22.0, mid + 11.0)),
                        1.0,
                        D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                        None,
                        None,
                    )
                };
            }
        });
        p.text("Atelier", &f.brand, rect(PAD + 30.0, 0.0, PAD + 140.0, TOP), pal.text);

        let rects = self.module_rects();
        let well = rect(rects[0].left - 3.0, rects[0].top - 3.0, rects[MODULES.len() - 1].right + 3.0, rects[0].bottom + 3.0);
        p.fill(well, 10.0, pal.seg_track);
        for (i, r) in rects.iter().enumerate() {
            if i == self.module {
                p.fill(rect(r.left, r.top + 1.0, r.right, r.bottom + 1.0), 8.0, pal.seg_shadow);
                p.fill(*r, 8.0, pal.seg_thumb);
            } else if self.mods[i].get() > 0.002 {
                p.fill(*r, 8.0, fade(pal.hover, self.mods[i].get()));
            }
            let ink = if i == self.module { pal.text } else { pal.muted };
            let cy = (r.top + r.bottom) / 2.0;
            p.text(MODULES[i].1, &f.icon, rect(r.left + 10.0, cy - 8.0, r.left + 26.0, cy + 8.0), ink);
            let name = rect(r.left + 32.0, r.top, r.left + 32.0 + self.module_w[i] + 2.0, r.bottom);
            p.text(t(MODULES[i].0), if i == self.module { &f.strong_sm } else { &f.line_sm }, name, ink);
            if i > 0 {
                let chip = rect(name.right + 6.0, cy - 9.0, r.right - 8.0, cy + 9.0);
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
    }

    pub(crate) fn relabel(&mut self) {
        let f = &self.fonts;
        self.module_w = std::array::from_fn(|i| f.width(t(MODULES[i].0), &f.strong_sm));
        self.slots.clear();
        self.arts.get_mut().clear();
    }
}
