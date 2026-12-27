//! Drawing and scrolling a laid-out sheet.

use super::*;

impl App {
    pub(crate) fn draw_page(&self, p: &Paint, l: &Layout, scroll: f32, rise: f32, opacity: f32, live: bool, clip: D2D_RECT_F) {
        if opacity <= 0.002 {
            return;
        }
        let group = opacity < 0.998;
        if group {
            p.push(clip, opacity);
        }
        let top = rise - scroll;
        let slot = |k: Key| self.slots.iter().find(|(key, _)| live && *key == k).map(|(_, s)| s);
        if live {
            for (k, s) in self.slots.iter().filter(|(_, s)| s.going() && s.parent.is_none()) {
                self.draw_block(p, (0.0, top), &s.last, Some(s), true);
                if matches!(k, Key::Panel(_)) {
                    self.draw_lines_gone(p, top, *k, s);
                }
            }
        }
        let mut cut = false;
        let mut i = 0;
        while i < l.items.len() {
            let n = 1 + l.items[i + 1..].iter().take_while(|(_, e)| matches!(e, El::Ctl(_))).count();
            let block = &l.items[i..i + n];
            i += n;
            let (r, el) = block[0];
            let key = key_of(el);
            if cut && matches!(el, El::Panel(_)) {
                p.unclip();
                cut = false;
            }
            let s = key.and_then(slot);
            self.draw_block(p, (0.0, top), block, s, true);
            if let (El::Panel(_), Some(k)) = (el, key) {
                p.transform(Matrix3x2::translation(0.0, top));
                match s {
                    Some(s) => {
                        p.clip(rect(s.x.get(), s.y.get(), s.x.get() + s.w.get(), s.y.get() + s.h.get()));
                        cut = true;
                        self.draw_lines_gone(p, top, k, s);
                    }
                    None => {
                        p.clip(r);
                        cut = true;
                    }
                }
            }
        }
        if cut {
            p.unclip();
        }
        p.transform(Matrix3x2::identity());
        if group {
            p.pop();
        }
    }

    pub(crate) fn draw_lines_gone(&self, p: &Paint, top: f32, panel: Key, s: &Slot) {
        let mut gone = self.slots.iter().filter(|(_, l)| l.parent == Some(panel) && l.going()).peekable();
        if gone.peek().is_none() {
            return;
        }
        p.transform(Matrix3x2::translation(0.0, top));
        p.clip(rect(s.x.get(), s.y.get(), s.x.get() + s.w.get(), s.y.get() + s.h.get()));
        for (_, l) in gone {
            self.draw_block(p, (0.0, top), &l.last, Some(l), true);
        }
        p.unclip();
    }

    pub(crate) fn draw_block(&self, p: &Paint, (left, top): (f32, f32), block: &[(D2D_RECT_F, El)], s: Option<&Slot>, bare: bool) {
        let pal = self.pal();
        let (r, el) = block[0];
        let (dx, dy, w, h, shown, dim) = match s {
            Some(s) => (s.x.get() - r.left, s.y.get() - r.top, s.w.get(), s.h.get(), s.shown.get(), s.dim.get()),
            None => (0.0, 0.0, r.right - r.left, r.bottom - r.top, 1.0, lit(dimmed(el))),
        };
        if shown <= 0.002 {
            return;
        }
        let dx = dx + left;
        p.transform(Matrix3x2::translation(dx, top + dy));
        let free = block[1..].iter().map(|(c, _)| c.left).filter(|&x| x > r.left + 1.0).fold(r.right - CARD_PAD, f32::min) - 10.0;
        match el {
            El::Panel(_) if bare => {
                if r.left > self.leaf_area().left + 1.0 {
                    p.fill(rect(r.left - GAP / 2.0, r.top + 8.0, r.left - GAP / 2.0 + 1.0, r.top + h - 8.0), 0.0, fade(pal.rule, shown));
                }
            }
            El::Panel(_) => {
                let r = rect(r.left, r.top, r.left + w, r.top + h);
                p.fill(r, RADIUS, fade(pal.card, shown));
                p.outline(r, RADIUS, fade(pal.border, shown));
            }
            El::Line(line, rule) => {
                if rule {
                    p.fill(rect(r.left + CARD_PAD, r.top - 0.5, r.right - CARD_PAD, r.top + 0.5), 0.0, fade(pal.rule, shown));
                }
                self.draw_line(p, line, r, free, shown, dim);
            }
            El::Ctl(_) => {}
        }
        if block.len() > 1 {
            let accent = self.accent();
            let faded = shown < 0.998;
            if faded {
                p.push(inflate(r, 2.0), shown);
            }
            for &(cr, el) in &block[1..] {
                if let El::Ctl(c) = el {
                    self.draw_ctl(p, c, cr, (dx, top + dy), accent);
                }
            }
            if faded {
                p.pop();
            }
        }
    }

    pub(crate) fn draw_line(&self, p: &Paint, line: Line, r: D2D_RECT_F, free: f32, shown: f32, dim: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let x = r.left + CARD_PAD;
        match line {
            Line::Heading(title, about) => self.draw_heading(p, r, t(title), t(about), shown),
            Line::Caption(text) => {
                p.text(t(text), &f.caption, rect(x, r.top + 4.0, free, r.bottom), fade(pal.muted, shown));
                let cfg = &self.s.cfg;
                let (owner, style) = if self.in_start() { ("startmenu", "style") } else { ("controls", "center") };
                let set = match text {
                    "COULEURS" => Some(t(looks::accent_name(cfg))),
                    "COULEUR" if !items::own_picture(cfg) => Some(t(looks::chosen_name("start", "color", cfg))),
                    "BORD DE L'ÉCRAN" => Some(cfg.edge.label()),
                    "CENTRAGE" => Some(cfg.centering.label()),
                    "STYLE DE SÉLECTION" => Some(t(looks::chosen_name("bar", "selection", cfg))),
                    "DISPOSITION" => Some(t(looks::chosen_name(owner, style, cfg))),
                    "POSITION" => Some(t(looks::chosen_name(owner, "place", cfg))),
                    "TUILE ACTIVE" => Some(t(looks::chosen_name("controls", "active", cfg))),
                    "CURSEURS" => Some(t(looks::chosen_name("controls", "sliders", cfg))),
                    _ => None,
                };
                if let Some(set) = set {
                    p.text(set, &f.caption_end, rect(x, r.top + 4.0, r.right - CARD_PAD, r.bottom), fade(pal.text, shown));
                }
            }
            Line::Text(title, detail, _) => {
                let (title, detail) = (t(title), t(detail));
                let color = fade(mix(pal.text, pal.muted, dim), shown);
                if detail.is_empty() {
                    p.text(title, &f.line, rect(x, r.top, free, r.bottom), color);
                } else {
                    let mid = (r.top + r.bottom) / 2.0;
                    p.text(title, &f.line, rect(x, mid - 19.0, free, mid + 1.0), color);
                    p.text(detail, &f.detail, rect(x, mid + 1.0, free, mid + 18.0), fade(pal.muted, shown));
                }
            }
            Line::Note(text) => p.text(t(text), &f.note, rect(x, r.top + 2.0, r.right - CARD_PAD, r.bottom), fade(pal.muted, shown)),
            Line::Says(seg, i) => {
                p.text(t(seg.says(i)), &f.note, rect(x, r.top + 4.0, r.right - CARD_PAD, r.bottom), fade(pal.muted, shown))
            }
            Line::Value(title, slide) => {
                p.text(t(title), &f.line, rect(x, r.top, free, r.bottom), fade(pal.text, shown));
                let at = self.thumb(slide);
                p.text(
                    &slide.label(at),
                    &f.detail_end,
                    rect(r.right - CARD_PAD - 80.0, r.top, r.right - CARD_PAD, r.bottom),
                    fade(pal.muted, shown),
                );
            }
            Line::Track(slide) => self.diagram(p, slide, r, shown),
            Line::Row(_) => {}
            Line::Pick(role, choice) => self.draw_pick(p, r, role, choice, shown),
            Line::Opt(owner, key) => self.draw_opt(p, owner, key, r, free, shown),
            Line::Field(..) => {}
            Line::Choice(owner, key, i) => self.draw_choice(p, owner, key, i, r, shown),
            Line::Edges => self.draw_edges(p, r, shown),
            Line::Strip(..) => {}
            Line::Folder(i) => self.draw_folder(p, r, i, shown),
            Line::Cc(c) => {
                self.draw_cc_row(p, c, rect(r.left + CARD_PAD, r.top + control_center::ROW_GAP, r.right - CARD_PAD, r.bottom), shown, false)
            }
            Line::Count(title, n) => self.draw_cc_count(p, title, n, r, shown),
            Line::About => {
                let color = fade(pal.text, shown);
                p.text("Atelier", &f.strong_sm, rect(x, r.top, free, r.top + 22.0), color);
                let version = format!("{} {}", t("Version"), env!("CARGO_PKG_VERSION"));
                p.text(&version, &f.detail, rect(x, r.top + 22.0, free, r.top + 42.0), fade(pal.muted, shown));
                let (exe, os) = self.arch;
                let arch = if exe == os { format!("{exe} {}", t("natif")) } else { format!("{exe} {} {os}", t("émulé sur")) };
                p.text(&arch, &f.detail, rect(x, r.top + 42.0, free, r.top + 62.0), fade(pal.muted, shown));
            }
        }
    }

    pub(crate) fn draw_heading(&self, p: &Paint, r: D2D_RECT_F, title: &str, about: &str, shown: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let w = r.right - r.left;
        let Some(t) = f.layout(title, &f.h1, w, 34.0) else { return };
        let (mut tm, mut lm, mut am) = (DWRITE_TEXT_METRICS::default(), [DWRITE_LINE_METRICS::default()], [DWRITE_LINE_METRICS::default()]);
        let mut n = 0;
        unsafe {
            _ = t.GetMetrics(&mut tm);
            _ = t.GetLineMetrics(Some(&mut lm), &mut n);
        }
        p.layout(&t, r.left, r.top, fade(pal.text, shown));
        let x = r.left + tm.widthIncludingTrailingWhitespace + 12.0;
        if let Some(a) = f.layout(about, &f.about, (r.right - x).max(1.0), 34.0) {
            unsafe { _ = a.GetLineMetrics(Some(&mut am), &mut n) };
            p.layout(&a, x, r.top + lm[0].baseline - am[0].baseline, fade(pal.muted, shown));
        }
    }

    pub(crate) fn max_scroll(&self) -> f32 {
        let area = self.leaf_area();
        self.page_layout().map_or(0.0, |(_, l)| (l.bottom() - PAD - area.bottom).max(0.0))
    }

    pub(crate) fn scroll_by(&mut self, delta: f32, direct: bool) {
        let max = self.max_scroll();
        if direct {
            let to = (self.scroll.get() + delta).clamp(0.0, max);
            if to == self.scroll.get() && !self.scroll.moving() {
                return;
            }
            self.scroll.snap(to);
        } else {
            let to = (self.scroll.target() + delta).clamp(0.0, max);
            if to == self.scroll.target() {
                return;
            }
            self.scroll.set(to);
        }
        self.update_hover();
        self.changed();
    }

    pub(crate) fn reveal(&mut self, key: Key) {
        let Some((_, page)) = self.page_layout() else { return };
        let area = self.leaf_area();
        let Some(r) = page.items.iter().find_map(|&(r, el)| (key_of(el) == Some(key)).then_some(r)) else { return };
        let max = (page.bottom() - PAD - area.bottom).max(0.0);
        let to = (r.bottom - area.bottom).min(r.top - area.top).clamp(0.0, max);
        if to > self.scroll.target() {
            self.scroll.set(to);
        }
    }
}
