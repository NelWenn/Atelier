//! State to animation targets, animation steps, and painting.

use super::*;

pub(crate) fn aim_pill(pill: &mut [Value; 2], (a, b): (f32, f32)) {
    if a != pill[0].target() || b != pill[1].target() {
        let on = a > pill[0].get();
        let (lead, trail) = (PILL_LEAD, Spring::LAYOUT);
        pill[0].set_with(a, if on { trail } else { lead });
        pill[1].set_with(b, if on { lead } else { trail });
    }
}

pub(crate) fn now() -> f64 {
    let (mut freq, mut count) = (0i64, 0i64);
    unsafe {
        _ = QueryPerformanceFrequency(&mut freq);
        _ = QueryPerformanceCounter(&mut count);
    }
    count as f64 / freq.max(1) as f64
}

impl App {
    pub(crate) fn changed(&mut self) {
        self.sync();
        let moving = self.values().any(|v| v.moving()) || self.preview.get_mut().moving();
        match self.ticker.as_ref().map(Ticker::running) {
            Some(true) => {}
            Some(false) if moving => {
                // First frame now rather than at the ticker's next tick.
                let next = motion::frame_time();
                let (window, stage) = self.what_moves();
                let moving = self.step((next - now()) as f32);
                self.clock = next;
                self.paint_parts(window, stage);
                if moving && let Some(ticker) = &self.ticker {
                    ticker.start();
                }
            }
            Some(false) => self.invalidate(),
            None => {
                self.land();
                self.invalidate();
            }
        }
    }

    pub(crate) fn frame(&mut self) {
        let t = motion::frame_time();
        if t > self.clock {
            self.follow_pointer();
            let (window, stage) = self.what_moves();
            let moving = self.step((t - self.clock) as f32);
            self.clock = t;
            self.paint_parts(window, stage);
            if !moving && let Some(ticker) = &self.ticker {
                ticker.stop();
            }
        }
        if let Some(ticker) = &self.ticker {
            ticker.frame_done();
        }
    }

    pub(crate) fn what_moves(&mut self) -> (bool, bool) {
        let head = self.mods.iter().chain(&self.caps).chain([&self.gear, &self.warn]).filter(|v| v.moving()).count();
        let stage = self.preview.get_mut().moving() || self.values().filter(|v| v.moving()).count() > head;
        (head > 0 || self.overlay.is_invalid(), stage)
    }

    pub(crate) fn sync(&mut self) {
        let (w, h) = self.dims();
        let leaf = self.leaf();
        let open = |owner: &str| match owner {
            "launcher" => leaf == Some(Leaf::Cat(LAUNCHER_SECT, 0)),
            _ => {
                self.page == WIDGETS
                    && self.module == 0
                    && (owner.is_empty() || self.s.selected.is_some_and(|i| options::owner(i) == Some(owner)))
            }
        };
        if self.s.menu.is_some_and(|(owner, _)| !open(owner)) {
            self.s.menu = None;
        }
        if self.edit.as_ref().is_some_and(|e| !open(e.owner)) {
            self.end_edit(false);
        }
        if leaf != self.shown {
            match (self.shown, leaf) {
                (Some(from), Some(to)) => {
                    let scroll = self.pages.switch(from, to, self.scroll.get());
                    self.scroll.snap(scroll);
                }
                (None, Some(_)) => {
                    self.pages.appear();
                    self.scroll.snap(0.0);
                }
                (Some(from), None) => self.pages.fold(from, self.scroll.get()),
                (None, None) => {}
            }
            self.shown = leaf;
            self.slots.clear();
        }
        self.relayout();
        let g = self.geo();
        let area = self.leaf_area();
        let bottom = self.laid.as_ref().map_or(area.top, |(_, l)| l.bottom() - PAD);
        let max = (bottom - area.bottom).max(0.0);
        if self.scroll.target() > max {
            self.scroll.set(max);
        }
        for (i, v) in self.nav.iter_mut().enumerate() {
            v.set(lit(i != self.page && self.hover == Some(Hit::Nav(i))));
        }
        for (i, v) in self.mods.iter_mut().enumerate() {
            v.set(lit(i != self.module && self.hover == Some(Hit::Module(i))));
        }
        self.gear.set(lit(self.hover == Some(Hit::Gear) || self.sheet_open));
        for (i, v) in self.caps.iter_mut().enumerate() {
            v.set(lit(self.caption_hot == Some(i)));
        }
        let dirty = self.s.cfg != self.s.saved;
        self.bar_in.set(lit(dirty && self.module <= LAUNCHER_MODULE));
        self.dialog_in.set(lit(self.dialog));
        let most = self.library_max();
        if self.gallery_scroll.target() > most {
            self.gallery_scroll.set(most);
        }
        self.panel.set(lit(self.panel_open));
        let row = dock::rail_rows(g.rail)[self.page];
        aim_pill(&mut self.pill, (row.top, row.bottom));
        let most = self.dock_max();
        if self.dock_scroll.target() > most {
            self.dock_scroll.set(most);
        }
        if self.slots.is_empty() {
            self.length.snap(bottom);
        } else {
            self.length.set(bottom);
        }
        if let Some((_, page)) = &self.laid {
            place(&mut self.slots, page);
        }
        self.sync_cc();
        self.sync_start();

        self.sheet.set(lit(self.sheet_open));
        self.prefs_laid = (self.sheet_open || self.sheet.get() > 0.002).then(|| side_panel::sheet(w - side_panel::SHEET_W, h, &self.s));
        let mut ctls = std::mem::take(&mut self.ctls);
        let mut more: Vec<Ctl> = Edge::ALL.map(Ctl::Edge).to_vec();
        more.extend([Ctl::Fold, Ctl::Reset, Ctl::Grip, Ctl::Undo, Ctl::Redo, Ctl::Revert, Ctl::Save, Ctl::Keep, Ctl::Discard, Ctl::Stay]);
        more.extend([Ctl::Field(library::SEARCH.0, library::SEARCH.1), Ctl::PanelTab, Ctl::ClosePanel, Ctl::Banner, centre::LAUNCHER_ON]);
        more.extend(centre::stage_ctls());
        more.extend(library::entries().map(Ctl::Entry));
        more.extend(self.s.cfg.layout.iter().filter(|i| matches!(i, Item::Widget(_) | Item::Separator(_))).map(|&i| Ctl::Unplace(i)));
        more.extend((0..self.tile_count()).filter_map(|i| self.tile_at(i)).map(Ctl::Tile));
        let items = self.laid.iter().flat_map(|(_, l)| &l.items).chain(self.prefs_laid.iter().flat_map(|l| &l.items));
        for c in items.clone().filter_map(|&(_, el)| if let El::Ctl(c) = el { Some(c) } else { None }).chain(more) {
            if !ctls.iter().any(|(k, _)| *k == c) {
                ctls.push((c, Anim::new(c, self.targets(c))));
            }
        }
        for (c, anim) in &mut ctls {
            anim.set(self.targets(*c));
        }
        self.ctls = ctls;

        for &(_, el) in items {
            let El::Ctl(Ctl::Seg(seg, 0)) = el else { continue };
            let chosen = seg.chosen(&self.s);
            match self.segs.iter_mut().find(|(g, ..)| *g == seg) {
                Some((_, sel, shown)) => {
                    if let Some(i) = chosen {
                        sel.set(i as f32);
                    }
                    shown.set(lit(chosen.is_some()));
                }
                None => self.segs.push((
                    seg,
                    Value::new(chosen.unwrap_or(0) as f32, Spring::LAYOUT),
                    Value::new(lit(chosen.is_some()), Spring::FADE),
                )),
            }
        }
        for (v, to) in self.areas.iter_mut().zip([g.stage, g.leaf].into_iter().flat_map(|r| [r.left, r.top, r.right, r.bottom])) {
            v.set(to);
        }
        for &(_, el) in self.laid.iter().flat_map(|(_, l)| &l.items) {
            let El::Ctl(Ctl::Slider(slide)) = el else { continue };
            let at = fraction(slide.get(&self.s.cfg), slide.range());
            match self.thumbs.iter_mut().find(|(k, _)| *k == slide) {
                Some((_, v)) => v.set(at),
                None => self.thumbs.push((slide, Value::new(at, THUMB))),
            }
        }
        let accent = rgb8(self.s.cfg.accent);
        for (v, c) in self.accent.iter_mut().zip([accent.r, accent.g, accent.b]) {
            v.set(c);
        }
        self.warn.set(lit(self.save_failed));
        self.sync_editor();
        self.sync_placement();
        self.tally();
    }

    pub(crate) fn relayout(&mut self) {
        let area = self.leaf_area();
        self.laid = self.leaf().map(|leaf| (leaf, layout(leaf, area, &self.s)));
        self.gone = self.pages.leaving.map(|(leaf, ..)| layout(leaf, area, &self.s));
    }

    pub(crate) fn values(&mut self) -> impl Iterator<Item = &mut Value> {
        let Pages { leave, enter, rise, .. } = &mut self.pages;
        let ctls = self.ctls.iter_mut().flat_map(|(_, a)| [&mut a.hover, &mut a.press, &mut a.on, &mut a.tint]);
        let slots = self.slots.iter_mut().flat_map(|(_, s)| [&mut s.x, &mut s.y, &mut s.w, &mut s.h, &mut s.shown, &mut s.dim]);
        let ghost = self.ghost.iter_mut().flat_map(|g| [&mut g.x, &mut g.y, &mut g.lift, &mut g.shown]);
        let segs = self.segs.iter_mut().flat_map(|(_, sel, shown)| [sel, shown]);
        let wobbles = self.wobbles.iter_mut().map(|(_, v)| v);
        [
            &mut self.scroll,
            &mut self.length,
            &mut self.warn,
            &mut self.zoom,
            &mut self.focus,
            &mut self.sheet,
            &mut self.gear,
            &mut self.gallery_scroll,
            &mut self.panel,
            &mut self.badge_in,
            &mut self.bar_in,
            &mut self.dialog_in,
            &mut self.upright,
            &mut self.list_scroll,
            &mut self.tag,
            &mut self.dock_scroll,
            leave,
            enter,
            rise,
        ]
        .into_iter()
        .chain(&mut self.pill)
        .chain(&mut self.nav)
        .chain(&mut self.mods)
        .chain(&mut self.caps)
        .chain(self.cc_shift.iter_mut().flat_map(|(.., x, y)| [x, y]))
        .chain(&mut self.cc)
        .chain(&mut self.accent)
        .chain(segs)
        .chain(&mut self.areas)
        .chain(self.thumbs.iter_mut().map(|(_, v)| v))
        .chain(&mut self.rings)
        .chain(&mut self.mini)
        .chain(ctls)
        .chain(slots)
        .chain(ghost)
        .chain(wobbles)
    }

    pub(crate) fn step(&mut self, dt: f32) -> bool {
        let mut moving = self.values().fold(false, |moving, v| v.step(dt) | moving);
        moving |= self.preview.get_mut().step(dt);
        if !self.pages.leave.moving() {
            (self.pages.leaving, self.gone) = (None, None);
        }
        self.settle_ghost();
        moving
    }

    pub(crate) fn land(&mut self) {
        for v in self.values() {
            v.snap(v.target());
        }
        self.preview.get_mut().step(10.0);
        (self.pages.leaving, self.gone) = (None, None);
        self.settle_ghost();
    }

    pub(crate) fn paint(&mut self) {
        self.paint_parts(true, true);
    }

    pub(crate) fn paint_parts(&mut self, window: bool, stage: bool) {
        let (w, h, dpi) = (self.size.0, self.size.1, self.dpi);
        if self.gpu.is_none() {
            self.gpu = Gpu::new(self.hwnd, w, h, dpi).ok();
        }
        if self.stage_gpu.is_none() && !self.overlay.is_invalid() {
            self.stage_gpu = Gpu::new(self.overlay, w, h, dpi).ok();
        }
        let mut lost = false;
        if let Some(gpu) = self.gpu.as_ref().filter(|_| window) {
            lost |= gpu.frame(|ctx, brush| self.draw(&Paint { ctx, brush })).is_err();
        }
        if let Some(gpu) = self.stage_gpu.as_ref().filter(|_| stage) {
            lost |= gpu.frame(|ctx, brush| self.draw_layer(&Paint { ctx, brush })).is_err();
        }
        if lost {
            self.lose_gpu();
            self.invalidate();
        }
    }

    pub(crate) fn lose_gpu(&mut self) {
        (self.gpu, self.stage_gpu) = (None, None);
        self.icons.get_mut().retain(|_, p| !matches!(p, Pic::Bitmap(_)));
        self.chrome.get_mut().clear();
        *self.photo.get_mut() = None;
        *self.blur_wall.get_mut() = None;
        self.arts.get_mut().clear();
        self.folder_icons.get_mut().clear();
        (*self.fx.get_mut(), *self.mask.get_mut()) = (None, None);
    }

    pub(crate) fn draw_layer(&self, p: &Paint) {
        unsafe { p.ctx.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0))) };
        p.transform(Matrix3x2::identity());
        self.draw_content(p);
    }

    pub(crate) fn draw_content(&self, p: &Paint) {
        if let Some(frost) = self.frost.as_ref().filter(|_| !(CC_MODULE..=LAUNCHER_MODULE).contains(&self.module)) {
            frost.glass(&[], 0.0);
        }
        if self.module == 0 {
            let (w, h) = self.dims();
            p.fill(rect(0.0, TOP, w, h), 0.0, self.pal().drawer);
            self.draw_stage(p);
            self.draw_openers(p);
            self.draw_drawer(p);
            self.draw_library(p);
            self.draw_capsule(p);
            self.draw_ghost(p);
        } else {
            if let Some(frost) = &self.frost {
                let none = rect(0.0, 0.0, 0.0, 0.0);
                frost.bar(none, 0.0, rgba(0.0, 0.0, 0.0, 0.0), &self.s.cfg, 1.0, false);
                if self.module > LAUNCHER_MODULE {
                    frost.capsule(none, 0.0, rgba(0.0, 0.0, 0.0, 0.0), 0.0, false);
                }
            }
            if self.module <= LAUNCHER_MODULE {
                self.draw_centre(p);
            }
        }
        self.draw_sheet(p);
        self.draw_dialog(p);
    }

    pub(crate) fn draw(&self, p: &Paint) {
        unsafe { p.ctx.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0))) };
        p.transform(Matrix3x2::identity());
        self.draw_header(p);
        if self.module > LAUNCHER_MODULE {
            self.draw_soon(p);
        }
        if self.overlay.is_invalid() {
            self.draw_content(p);
        }
    }
}
