//! The widget library: a panel of cards to drop onto the bar.

use super::*;
pub(crate) const SEARCH: (&str, &str) = ("", "search");
pub(crate) const NEW_SEPARATOR: Item = Item::Separator(0);
pub(crate) const PANEL_W: f32 = 440.0;
pub(crate) const INSET: f32 = 12.0;
const PANEL_RADIUS: f32 = 16.0;
pub(crate) const SLIDE: Spring = Spring { response: 0.32, damping: 0.92 };
const OPEN_AFTER: u32 = 180;
const CLOSE_AFTER: u32 = 350;
const TAB: (f32, f32) = (30.0, 116.0);
const ZONE: f32 = 14.0;
const CARD: (f32, f32) = (196.0, 150.0);
const ART_H: f32 = 96.0;
const CARD_GAP: f32 = 16.0;
pub(crate) const ITEM_SCALE: f32 = 1.35;

const SECTIONS: [(&str, &[Item]); 5] = [
    ("MÉDIA", &[Item::Widget(Widget::Music), Item::Widget(Widget::Sound)]),
    (
        "SYSTÈME",
        &[
            Item::Widget(Widget::Usage),
            Item::Widget(Widget::Battery),
            Item::Widget(Widget::Network),
            Item::Widget(Widget::Disk),
            Item::Widget(Widget::Keyboard),
            Item::Widget(Widget::Controls),
        ],
    ),
    (
        "PRODUCTIVITÉ",
        &[Item::Widget(Widget::Timer), Item::Widget(Widget::Folders), Item::Widget(Widget::Search), Item::Widget(Widget::Notifications)],
    ),
    ("INFOS", &[Item::Widget(Widget::WorldClock), Item::Widget(Widget::Weather)]),
    ("STRUCTURE", &[NEW_SEPARATOR]),
];

pub(crate) fn entries() -> impl Iterator<Item = Item> {
    SECTIONS.into_iter().flat_map(|(_, items)| items.iter().copied())
}

pub(crate) fn on_bar(cfg: &Config, item: Item) -> bool {
    item != NEW_SEPARATOR && cfg.layout.contains(&item)
}

fn matches(item: Item, section: &'static str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    let (name, about) = items::info(item);
    q.is_empty() || [t(name), t(about), t(section)].iter().any(|s| s.to_lowercase().contains(&q))
}

fn wide(cfg: &Config, item: Item) -> bool {
    match item {
        Item::Widget(Widget::Music) => cfg.opt("music", "style") == "wide",
        Item::Widget(Widget::Weather) => cfg.opt("weather", "style") == "scene",
        Item::Widget(Widget::Usage) => cfg.opt("usage", "style") == "text",
        Item::Widget(Widget::Search) => cfg.opt("search", "style") == "pill",
        Item::Widget(Widget::Network) => cfg.opt("network", "style") == "speeds",
        Item::Widget(Widget::Folders) => true,
        _ => false,
    }
}

fn scroll_max(lib: &Library) -> f32 {
    (lib.bottom + INSET - lib.panel.bottom).max(0.0)
}

pub(crate) struct Library {
    pub(crate) panel: D2D_RECT_F,
    close: D2D_RECT_F,
    search: D2D_RECT_F,
    top: f32,
    bottom: f32,
    captions: Vec<(&'static str, D2D_RECT_F)>,
    cards: Vec<(Item, D2D_RECT_F)>,
}

impl App {
    fn from_right(&self) -> bool {
        self.s.cfg.edge == Edge::Left
    }

    pub(crate) fn library(&self) -> Library {
        self.library_at(self.geo().stage)
    }

    fn library_at(&self, st: D2D_RECT_F) -> Library {
        let (w, h) = self.dims();
        let room = self.bar_room() + INSET;
        let left = match self.s.cfg.edge {
            Edge::Left => (st.right - INSET - PANEL_W).max(st.left + room),
            Edge::Right => (st.left + INSET).min(st.right - room - PANEL_W),
            _ => st.left + INSET,
        }
        .min(w - PAD - PANEL_W)
        .max(PAD);
        let top = if self.s.cfg.edge.vertical() { st.top + PAD + CAPSULE_H + GAP } else { st.top + INSET };
        let panel = rect(left, top, left + PANEL_W, (h - INSET).max(top + 200.0));
        let close = rect(panel.right - 48.0, panel.top + 16.0, panel.right - 16.0, panel.top + 48.0);
        let search = rect(panel.left + 16.0, panel.top + 60.0, panel.right - 16.0, panel.top + 92.0);
        let top = search.bottom + 12.0;
        let (mut y, mut captions, mut cards) = (top, Vec::new(), Vec::new());
        for (caption, items) in SECTIONS {
            let shown: Vec<Item> = items.iter().copied().filter(|&i| matches(i, caption, &self.s.query)).collect();
            if shown.is_empty() {
                continue;
            }
            captions.push((caption, rect(panel.left + 16.0, y, panel.right - 16.0, y + 26.0)));
            y += 30.0;
            let mut col = 0;
            for item in shown {
                let wide = wide(&self.s.cfg, item);
                if wide && col == 1 {
                    (y, col) = (y + CARD.1 + CARD_GAP, 0);
                }
                let x = panel.left + 16.0 + col as f32 * (CARD.0 + CARD_GAP);
                let w = if wide { 2.0 * CARD.0 + CARD_GAP } else { CARD.0 };
                cards.push((item, rect(x, y, x + w, y + CARD.1)));
                if wide || col == 1 {
                    (y, col) = (y + CARD.1 + CARD_GAP, 0);
                } else {
                    col = 1;
                }
            }
            if col == 1 {
                y += CARD.1 + CARD_GAP;
            }
            y += 4.0;
        }
        Library { panel, close, search, top, bottom: y, captions, cards }
    }

    pub(crate) fn library_max(&self) -> f32 {
        scroll_max(&self.library())
    }

    fn library_dx(&self) -> f32 {
        let off = (1.0 - self.panel.get().clamp(0.0, 1.0)) * (PANEL_W + 2.0 * INSET);
        if self.from_right() { off } else { -off }
    }

    pub(crate) fn scroll_library(&mut self, delta: f32, direct: bool) -> bool {
        let Some((x, y)) = self.mouse else { return false };
        if !self.panel_open || !inside(&self.library().panel, x, y) {
            return false;
        }
        let max = self.library_max();
        let to = ((if direct { self.gallery_scroll.get() } else { self.gallery_scroll.target() }) + delta).clamp(0.0, max);
        if direct {
            self.gallery_scroll.snap(to)
        } else {
            self.gallery_scroll.set(to)
        }
        self.update_hover();
        self.changed();
        true
    }

    pub(crate) fn library_hit(&self, x: f32, y: f32) -> Option<Option<Hit>> {
        if !self.panel_open {
            return None;
        }
        let lib = self.library();
        if !inside(&lib.panel, x, y) {
            return None;
        }
        let ctl = if inside(&lib.close, x, y) {
            Some(Ctl::ClosePanel)
        } else if inside(&lib.search, x, y) {
            Some(Ctl::Field(SEARCH.0, SEARCH.1))
        } else if y >= lib.top {
            let y = y + self.gallery_scroll.target();
            lib.cards.into_iter().find(|(_, r)| inside(r, x, y)).map(|(i, _)| Ctl::Entry(i))
        } else {
            None
        };
        Some(ctl.map(Hit::Ctl))
    }

    fn tab_at(&self, st: D2D_RECT_F) -> D2D_RECT_F {
        let cy = if self.s.cfg.edge.vertical() { mid(st).1 - 44.0 - GAP - TAB.1 / 2.0 } else { mid(st).1 }.round();
        let x = if self.from_right() { st.right - TAB.0 } else { st.left };
        rect(x, cy - TAB.1 / 2.0, x + TAB.0, cy + TAB.1 / 2.0)
    }

    pub(crate) fn opener_hit(&self, x: f32, y: f32) -> Option<Hit> {
        if self.page != WIDGETS || self.panel_open || self.carry.is_some() {
            return None;
        }
        inside(&self.tab_at(self.geo().stage), x, y).then_some(Hit::Ctl(Ctl::PanelTab))
    }

    pub(crate) fn entry_rect(&self, item: Item) -> Option<D2D_RECT_F> {
        let lib = self.library_at(self.geo_now().stage);
        let (dx, dy) = (self.library_dx(), self.gallery_scroll.get());
        lib.cards.into_iter().find(|(i, _)| *i == item).map(|(_, r)| rect(r.left + dx, r.top - dy, r.right + dx, r.top - dy + ART_H))
    }

    pub(crate) fn open_panel(&mut self, open: bool) {
        self.intent(None);
        if open == self.panel_open || (open && (self.page != WIDGETS || self.module != 0)) {
            return;
        }
        self.panel_open = open;
        if !open {
            self.panel_held = false;
        }
        if !open && self.edit.as_ref().is_some_and(|e| (e.owner, e.key) == SEARCH) {
            self.end_edit(false);
        }
        self.update_hover();
        self.changed();
    }

    pub(crate) fn panel_intent(&mut self) {
        let Some((x, y)) = self.mouse.filter(|_| {
            self.page == WIDGETS && self.module == 0 && self.pressed.is_none() && self.carry.is_none() && !self.sheet_open && !self.dialog
        }) else {
            return self.intent(if self.panel_open && self.carry.is_none() && self.pressed.is_none() { Some(false) } else { None });
        };
        let st = self.geo().stage;
        let zone = if self.from_right() {
            rect(st.right - ZONE, st.top, st.right, st.bottom)
        } else {
            rect(st.left, st.top, st.left + ZONE, st.bottom)
        };
        let edge = inside(&zone, x, y) || inside(&self.tab_at(st), x, y);
        let in_panel = inside(&self.library().panel, x, y);
        self.panel_held &= !in_panel;
        let want = match self.panel_open {
            true => (!self.panel_held && !edge && !in_panel).then_some(false),
            false => edge.then_some(true),
        };
        self.intent(want);
    }

    fn intent(&mut self, want: Option<bool>) {
        if want == self.panel_timer {
            return;
        }
        self.panel_timer = want;
        unsafe {
            match want {
                Some(open) => _ = SetTimer(Some(self.hwnd), TIMER_PANEL, if open { OPEN_AFTER } else { CLOSE_AFTER }, None),
                None => _ = KillTimer(Some(self.hwnd), TIMER_PANEL),
            }
        }
    }

    pub(crate) fn panel_timer_fired(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_PANEL) };
        if let Some(open) = self.panel_timer.take() {
            self.open_panel(open);
        }
    }

    pub(crate) fn add_entry(&mut self, item: Item) {
        let cfg = &mut self.s.cfg;
        let end = cfg.layout.len();
        let placed = match item {
            NEW_SEPARATOR => cfg.add_separator(end),
            Item::Widget(w) if !cfg.shown(w) => {
                let at = Config::default().layout.iter().position(|&k| k == item).unwrap_or(end);
                cfg.place_item(item, at);
                item
            }
            other => other,
        };
        self.s.selected = Some(placed);
        self.commit();
        self.open_panel(false);
        self.wobble();
    }

    pub(crate) fn draw_openers(&self, p: &Paint) {
        if self.page != WIDGETS {
            return;
        }
        let (f, pal) = (&self.fonts, self.pal());
        let shown = 1.0 - self.panel.get().clamp(0.0, 1.0);
        if shown <= 0.002 {
            return;
        }
        let accent = self.accent_ink();
        let tab = self.tab_at(self.geo_now().stage);
        let hover = self.anim(Ctl::PanelTab).hover.get();
        p.transform(Matrix3x2::identity());
        p.push(inflate(tab, 6.0), shown);
        p.fill(rect(tab.left, tab.top + 2.0, tab.right, tab.bottom + 2.0), 10.0, pal.seg_shadow);
        p.fill(tab, 10.0, pal.sheet_solid);
        p.outline(tab, 10.0, mix(pal.border, accent, hover));
        let (cx, cy) = mid(tab);
        p.text(G_ADD, &f.icon, rect(cx - 8.0, tab.top + 8.0, cx + 8.0, tab.top + 24.0), mix(pal.text, accent, hover));
        p.turned(-90.0, Vector2::new(cx, cy + 10.0), || {
            p.text(t("Widgets"), &f.chip, rect(cx - 40.0, cy + 2.0, cx + 40.0, cy + 18.0), mix(pal.muted, accent, hover));
        });
        p.pop();
    }

    pub(crate) fn draw_library(&self, p: &Paint) {
        let k = self.panel.get().clamp(0.0, 1.0);
        if k <= 0.002 {
            return;
        }
        let lib = self.library_at(self.geo_now().stage);
        let dx = self.library_dx();
        let r = rect(lib.panel.left + dx, lib.panel.top, lib.panel.right + dx, lib.panel.bottom);
        let (f, pal) = (&self.fonts, self.pal());
        p.transform(Matrix3x2::identity());
        for i in 1..=4 {
            let s = i as f32 * 4.0;
            p.fill(rect(r.left - s, r.top - s + 6.0, r.right + s, r.bottom + s + 6.0), PANEL_RADIUS + s, rgba(0.0, 0.0, 0.0, 0.025 * k));
        }
        p.fill(r, PANEL_RADIUS, fade(pal.sheet_solid, k));
        p.outline(r, PANEL_RADIUS, fade(pal.border, k));
        p.push(r, k);
        p.transform(Matrix3x2::translation(dx, 0.0));
        let head = lib.panel;
        p.text(t("Widgets"), &f.title, rect(head.left + 16.0, head.top + 16.0, head.right - 60.0, head.top + 48.0), pal.text);
        let close = self.anim(Ctl::ClosePanel).hover.get();
        let (cx, cy) = mid(lib.close);
        p.circle(cx, cy, 15.0, fade(pal.hover, 1.5 * close), 0.0);
        p.text(G_CLOSE, &f.icon, lib.close, pal.text);
        self.draw_ctl(p, Ctl::Field(SEARCH.0, SEARCH.1), lib.search, (dx, 0.0), self.accent());
        p.transform(Matrix3x2::translation(dx, 0.0));
        let clip = rect(head.left + 1.0, lib.top, head.right - 1.0, head.bottom - 1.0);
        p.clip(clip);
        let dy = self.gallery_scroll.get();
        if lib.cards.is_empty() {
            p.text(
                t("Aucun widget ne correspond."),
                &f.detail,
                rect(head.left + 16.0, lib.top + 8.0, head.right - 16.0, lib.top + 32.0),
                pal.muted,
            );
        }
        for (caption, cr) in &lib.captions {
            p.text(t(caption), &f.caption, rect(cr.left, cr.top - dy, cr.right, cr.bottom - dy), pal.muted);
        }
        for &(item, cr) in &lib.cards {
            let cr = rect(cr.left, cr.top - dy, cr.right, cr.bottom - dy);
            if cr.bottom >= clip.top && cr.top <= clip.bottom {
                self.draw_card(p, item, cr);
            }
        }
        p.unclip();
        let max = scroll_max(&lib);
        if max > 0.0 {
            let room = clip.bottom - clip.top;
            let thumb = (room * room / (room + max)).max(28.0);
            let y = clip.top + dy.clamp(0.0, max) / max * (room - thumb);
            p.fill(rect(head.right - 7.0, y + 3.0, head.right - 4.0, y + thumb - 3.0), 1.5, fade(pal.text, 0.25));
        }
        p.transform(Matrix3x2::identity());
        p.pop();
    }

    fn draw_card(&self, p: &Paint, item: Item, r: D2D_RECT_F) {
        let (f, pal) = (&self.fonts, self.pal());
        let hover = self.anim(Ctl::Entry(item)).hover.get().clamp(0.0, 1.0);
        let r = rect(r.left, r.top - 2.0 * hover, r.right, r.bottom - 2.0 * hover);
        for i in 1..=3 {
            let s = i as f32 * 2.0;
            p.fill(
                rect(r.left - s, r.top - s + 3.0 + 2.0 * hover, r.right + s, r.bottom + s + 3.0 + 2.0 * hover),
                12.0 + s,
                rgba(0.0, 0.0, 0.0, 0.03 + 0.03 * hover),
            );
        }
        p.fill(r, 12.0, pal.button);
        if hover > 0.002 {
            p.fill(r, 12.0, fade(pal.hover, hover));
        }
        p.outline(r, 12.0, pal.border);
        let art = rect(r.left, r.top, r.right, r.top + ART_H);
        let scene = |p: &Paint, a: D2D_RECT_F| {
            p.clip(a);
            self.draw_scene(p, item, a);
            p.unclip();
        };
        if self.carried(item) {
            scene(p, art);
        } else {
            self.cached(p, dock::Art::Entry(item), art, scene);
        }
        let about = if item == NEW_SEPARATOR { "Autant que vous voulez" } else { items::info(item).1 };
        p.text(t(item.label()), &f.strong_sm, rect(r.left + 12.0, art.bottom + 10.0, r.right - 12.0, art.bottom + 30.0), pal.text);
        p.text(t(about), &f.detail, rect(r.left + 12.0, art.bottom + 30.0, r.right - 12.0, art.bottom + 48.0), pal.muted);
        let ink = rgba(1.0, 1.0, 1.0, 1.0);
        if on_bar(&self.s.cfg, item) {
            let label = format!("{} {G_CHECK}", t("Sur la barre"));
            let w = f.width(&label, &f.chip) + 18.0;
            let chip = rect(art.right - 8.0 - w, art.top + 8.0, art.right - 8.0, art.top + 28.0);
            p.fill(chip, 10.0, self.accent_ink());
            p.text(&label, &f.chip, chip, ink);
        } else {
            let (cx, cy) = (art.right - 20.0, art.top + 20.0);
            p.circle(cx, cy, 12.0 + hover, self.accent_ink(), 0.0);
            p.text(G_ADD, &f.icon, rect(cx - 8.0, cy - 8.0, cx + 8.0, cy + 8.0), ink);
        }
    }

    fn draw_scene(&self, p: &Paint, item: Item, art: D2D_RECT_F) {
        let pal = self.pal();
        let k = Widget::ALL.iter().position(|&w| Item::Widget(w) == item).unwrap_or(7) as f32;
        self.backdrop(p, rect(art.left, art.top, art.right, art.bottom + 14.0), 12.0, 0.13 + 0.37 * k);
        if self.carried(item) {
            self.chrome(p.ctx, |c| unsafe {
                p.brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.6));
                p.ctx.DrawRoundedRectangle(&rounded(inflate(art, -14.0), 10.0), p.brush, 1.5, c.dash.as_ref());
            });
            return;
        }
        let (cx, cy) = mid(art);
        if item == NEW_SEPARATOR {
            let glass = rect(cx - 66.0, cy - 22.0, cx + 66.0, cy + 22.0);
            p.fill(glass, 14.0, D2D1_COLOR_F { a: self.s.cfg.glass, ..stage::GLASS_TINT });
            p.outline(glass, 14.0, rgba(1.0, 1.0, 1.0, 0.1));
            let white = rgba(1.0, 1.0, 1.0, 0.92);
            p.text(items::glyph(Widget::Sound), &self.fonts.glyph_lg, rect(cx - 56.0, cy - 14.0, cx - 28.0, cy + 14.0), white);
            p.text(items::glyph(Widget::Battery), &self.fonts.glyph_lg, rect(cx + 28.0, cy - 14.0, cx + 56.0, cy + 14.0), white);
            p.fill(rect(cx - 0.75, cy - 13.0, cx + 0.75, cy + 13.0), 0.75, rgba(1.0, 1.0, 1.0, 0.55));
            return;
        }
        let mut preview = self.preview.borrow_mut();
        let thick = preview.thickness();
        let kk = ITEM_SCALE.min((ART_H - 20.0) / thick.max(1.0));
        let room = if preview.vertical() {
            rect(cx - thick * kk / 2.0, art.top + 10.0, cx + thick * kk / 2.0, art.bottom - 10.0)
        } else {
            rect(art.left + 12.0, cy - thick * kk / 2.0, art.right - 12.0, cy + thick * kk / 2.0)
        };
        let mut m = Matrix3x2::identity();
        unsafe { p.ctx.GetTransform(&mut m) };
        seam::set_frosted(&mut preview, true);
        let drawn = seam::paint_item(&mut preview, p.ctx, item, room, None);
        seam::set_frosted(&mut preview, self.frosted.get());
        drop(preview);
        p.transform(m);
        if !drawn && let Item::Widget(w) = item {
            p.text(items::glyph(w), &self.fonts.glyph_lg, art, pal.text);
        }
    }

    pub(crate) fn draw_render(&self, p: &Paint, item: Item, r: D2D_RECT_F) {
        p.fill(r, 8.0, rgba(0.12, 0.114, 0.157, 1.0));
        p.outline(r, 8.0, rgba(1.0, 1.0, 1.0, 0.08));
        let inner = inflate(r, -4.0);
        let mut m = Matrix3x2::identity();
        unsafe { p.ctx.GetTransform(&mut m) };
        let drawn = {
            let mut preview = self.preview.borrow_mut();
            seam::set_frosted(&mut preview, false);
            let drawn = seam::paint_item(&mut preview, p.ctx, item, inner, None);
            seam::set_frosted(&mut preview, self.frosted.get());
            drawn
        };
        p.transform(m);
        if !drawn {
            let (cx, cy) = mid(r);
            match item {
                Item::Separator(_) => p.fill(rect(cx - 1.0, cy - 11.0, cx + 1.0, cy + 11.0), 1.0, rgba(1.0, 1.0, 1.0, 0.55)),
                Item::Widget(w) => p.text(items::glyph(w), &self.fonts.glyph_lg, r, rgba(1.0, 1.0, 1.0, 0.9)),
                _ => {}
            }
        }
    }
}
