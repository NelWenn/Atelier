//! Tile pictures, cached as bitmaps, and the backdrops they use.

use super::*;

fn item_seed(item: Item) -> f32 {
    let k = Widget::ALL.iter().position(|&w| Item::Widget(w) == item).unwrap_or(7) as f32;
    0.13 + 0.37 * k
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Art {
    Tile(usize, Tile),
    Entry(Item),
    Look(Look),
    Screen(usize),
    Fader(Slide),
}

impl Art {
    fn ticks(self) -> bool {
        let ticking = |i: Item| matches!(i, Item::Clock | Item::Widget(Widget::WorldClock | Widget::Keyboard));
        match self {
            Art::Tile(_, Tile::Item(i)) | Art::Entry(i) => ticking(i),
            Art::Look(Look::Style(owner, _)) => matches!(owner, "clock" | "worldclock" | "keyboard"),
            Art::Look(Look::Islands(_)) => true,
            _ => false,
        }
    }
}

impl App {
    pub(crate) fn draw_art(&self, p: &Paint, tile: Tile, r: D2D_RECT_F) {
        let (f, pal) = (&self.fonts, self.pal());
        let cfg = &self.s.cfg;
        let white = rgba(1.0, 1.0, 1.0, 1.0);
        match tile {
            Tile::Add => {
                p.fill(r, 8.0, pal.well);
                self.chrome(p.ctx, |c| unsafe {
                    p.brush.SetColor(&fade(pal.text, 0.35));
                    p.ctx.DrawRoundedRectangle(&rounded(inflate(r, -6.0), 8.0), p.brush, 1.5, c.dash.as_ref());
                });
                p.text(G_ADD, &f.glyph_lg, r, self.accent_ink());
            }
            Tile::Item(item) => {
                self.backdrop(p, r, 8.0, item_seed(item));
                self.render(p, item, inflate(r, -6.0), None);
            }
            Tile::Cat(i) => match (self.sect(), i) {
                (CC_SECT, k) => self.cc_tile_art(p, r, k),
                (START_SECT, k) => self.start_tile_art(p, r, k),
                (LAUNCHER_SECT, k) => self.launcher_tile_art(p, r, k),
                (APPARENCE, 0) => {
                    self.backdrop(p, r, 8.0, 0.2);
                    self.theme_bar(p, r, cfg.opt("bar", "theme"));
                }
                (APPARENCE, 1) => {
                    self.backdrop(p, r, 8.0, 0.55);
                    let pane = rect(r.left + 0.25 * (r.right - r.left), r.top + 10.0, r.right - 10.0, r.bottom - 10.0);
                    appearance::glass_pane(p, pane, cfg.glass, cfg.opt("bar", "border"));
                }
                (APPARENCE, 2) => {
                    self.blueprint(p, r);
                    let radius: f32 = cfg.opt("bar", "radius").parse().unwrap_or(18.0);
                    let thick: f32 = cfg.opt("bar", "thickness").parse().unwrap_or(62.0);
                    let k = ((r.bottom - r.top - 24.0) / thick.max(1.0)).min(0.5);
                    let body = rect(r.left + 16.0, mid(r).1 - thick * k / 2.0 + 4.0, r.right - 40.0, mid(r).1 + thick * k / 2.0 + 4.0);
                    p.outline(body, (radius * k).min((body.bottom - body.top) / 2.0), fade(white, 0.9));
                    p.text(
                        &format!("R {}", radius.round() as i32),
                        &f.label,
                        rect(body.left, r.top + 2.0, body.left + 48.0, body.top - 2.0),
                        self.accent_ink(),
                    );
                    p.text(
                        &format!("{}", thick.round() as i32),
                        &f.label,
                        rect(body.right + 4.0, body.top, r.right, body.bottom),
                        pal.dimension,
                    );
                }
                (APPARENCE, 3) => {
                    self.blueprint(p, r);
                    let (cx, cy) = mid(r);
                    let chip = rect(cx - 30.0, cy - 12.0, cx + 30.0, cy + 12.0);
                    p.fill(chip, 8.0, fade(white, 0.1));
                    p.text(&format!("{} %", (cfg.size * 100.0).round() as i32), &f.chip, chip, white);
                    p.fill(rect(r.left + 12.0, r.bottom - 10.0, r.right - 12.0, r.bottom - 9.0), 0.0, pal.dimension);
                    p.text(
                        &format!("{}", cfg.margin.round() as i32),
                        &f.label,
                        rect(r.left + 12.0, r.bottom - 30.0, r.left + 44.0, r.bottom - 12.0),
                        self.accent_ink(),
                    );
                }
                (APPARENCE, _) => {
                    self.backdrop(p, r, 8.0, 0.35);
                    let (cy, swatch) = (mid(r).1, looks::accent_swatch(cfg));
                    self.fill_swatch(p, rect(r.left + 12.0, cy - 14.0, r.left + 60.0, cy + 14.0), swatch);
                    self.render(p, Item::Apps, rect(r.left + 84.0, r.top + 8.0, r.right - 8.0, r.bottom - 8.0), None);
                }
                (APPLICATIONS, k @ (0 | 1)) => {
                    p.fill(r, 8.0, pal.well);
                    let role = if k == 0 { Role::FileManager } else { Role::TaskManager };
                    let id = if k == 0 { cfg.file_manager.as_str() } else { cfg.task_manager.as_str() };
                    let (cx, cy) = mid(r);
                    self.app_icon(p, role, id, rect(cx - 16.0, cy - 16.0, cx + 16.0, cy + 16.0), 1.0);
                }
                (APPLICATIONS, _) => {
                    self.backdrop(p, r, 8.0, 0.65);
                    self.render(p, Item::Widget(Widget::Music), inflate(r, -8.0), None);
                }
                (_, 0) => {
                    let s = self.monitor(p, r);
                    behaviour::bar_on(p, s, cfg.edge, self.accent());
                }
                (_, 1) => self.draw_screens_art(p, r),
                _ => {
                    let s = self.monitor(p, r);
                    match cfg.visibility {
                        Visibility::Always => behaviour::bar_on(p, s, cfg.edge, self.accent()),
                        _ => behaviour::bar_hint(p, s, cfg.edge),
                    }
                    let (cx, cy) = mid(s);
                    p.circle(cx, cy, 12.0, rgba(0.0, 0.0, 0.0, 0.45), 0.0);
                    p.text("\u{E7B3}", &f.icon, rect(cx - 10.0, cy - 10.0, cx + 10.0, cy + 10.0), white);
                }
            },
        }
    }

    fn draw_screens_art(&self, p: &Paint, r: D2D_RECT_F) {
        let on = behaviour::screens_on(&self.s.cfg.screens, &self.s.screens);
        let n = self.s.screens.len().clamp(1, 3);
        let w = ((r.right - r.left - 8.0 * (n as f32 - 1.0)) / n as f32).min(96.0);
        let x0 = mid(r).0 - (n as f32 * w + (n as f32 - 1.0) * 8.0) / 2.0;
        for i in 0..n {
            let cell = rect(x0 + i as f32 * (w + 8.0), r.top + 6.0, x0 + i as f32 * (w + 8.0) + w, r.bottom - 6.0);
            let s = self.monitor(p, cell);
            if on.get(i).copied().unwrap_or(i == 0) {
                behaviour::bar_on(p, s, self.s.cfg.edge, self.accent());
            }
        }
    }

    pub(crate) fn monitor(&self, p: &Paint, r: D2D_RECT_F) -> D2D_RECT_F {
        let (sw, sh) = self.real_screen();
        let room = rect(r.left, r.top, r.right, r.bottom - 8.0);
        let w = ((room.bottom - room.top) * sw / sh).min(room.right - room.left);
        let h = w * sh / sw;
        let (cx, _) = mid(r);
        let frame = rect(
            (cx - w / 2.0).round(),
            room.top + ((room.bottom - room.top - h) / 2.0).round(),
            (cx + w / 2.0).round(),
            room.top + ((room.bottom - room.top + h) / 2.0).round(),
        );
        p.fill(rect(cx - 10.0, frame.bottom, cx + 10.0, frame.bottom + 5.0), 0.0, rgba(0.1, 0.11, 0.12, 1.0));
        p.fill(rect(cx - 18.0, frame.bottom + 5.0, cx + 18.0, frame.bottom + 7.0), 1.0, rgba(0.1, 0.11, 0.12, 1.0));
        p.fill(frame, 4.0, rgba(0.03, 0.04, 0.05, 1.0));
        let glass = inflate(frame, -2.0);
        self.screen_picture(p, glass, 2.0);
        glass
    }

    pub(crate) fn screen_picture(&self, p: &Paint, r: D2D_RECT_F, radius: f32) {
        match self.blurred_wall(p.ctx) {
            Some((brush, (bw, bh))) => unsafe {
                brush.SetTransform(
                    &(Matrix3x2::scale((r.right - r.left) / bw.max(1.0), (r.bottom - r.top) / bh.max(1.0))
                        * Matrix3x2::translation(r.left, r.top)),
                );
                p.ctx.FillRoundedRectangle(&rounded(r, radius), &brush);
            },
            None => self.wallpaper(p, r, r, radius),
        }
    }

    pub(crate) fn backdrop(&self, p: &Paint, r: D2D_RECT_F, radius: f32, seed: f32) {
        let (sw, sh) = self.real_screen();
        let (cw, ch) = ((r.right - r.left) / library::ITEM_SCALE, (r.bottom - r.top) / library::ITEM_SCALE);
        let x = seed.fract() * (sw - cw).max(0.0);
        match self.blurred_wall(p.ctx) {
            Some((brush, (bw, bh))) => unsafe {
                let s = (r.right - r.left) / (cw * bw / sw);
                brush.SetTransform(
                    &(Matrix3x2::translation(-x * bw / sw, -(sh - ch) * bh / sh)
                        * Matrix3x2::scale(s, s)
                        * Matrix3x2::translation(r.left, r.top)),
                );
                p.ctx.FillRoundedRectangle(&rounded(r, radius), &brush);
            },
            None => {
                let k = library::ITEM_SCALE;
                let screen = rect(r.left - x * k, r.bottom - sh * k, r.left - x * k + sw * k, r.bottom);
                self.wallpaper(p, screen, r, radius);
            }
        }
    }

    fn blueprint(&self, p: &Paint, r: D2D_RECT_F) {
        p.fill(r, 8.0, rgba(0.055, 0.094, 0.157, 1.0));
        self.chrome(p.ctx, |c| {
            if let Some(grid) = &c.grid {
                unsafe {
                    grid.SetTransform(&Matrix3x2::translation(r.left, r.top));
                    p.ctx.FillRoundedRectangle(&rounded(r, 8.0), grid);
                }
            }
        });
    }

    pub(crate) fn render(&self, p: &Paint, item: Item, r: D2D_RECT_F, cfg: Option<&Config>) -> bool {
        let mut m = Matrix3x2::identity();
        unsafe { p.ctx.GetTransform(&mut m) };
        let mut preview = self.preview.borrow_mut();
        seam::set_frosted(&mut preview, true);
        let drawn = seam::paint_item(&mut preview, p.ctx, item, r, cfg);
        seam::set_frosted(&mut preview, self.frosted.get());
        drop(preview);
        p.transform(m);
        drawn
    }

    pub(crate) fn cached(&self, p: &Paint, key: Art, r: D2D_RECT_F, draw: impl FnOnce(&Paint, D2D_RECT_F)) {
        let (w, h) = ((r.right - r.left).round().max(1.0), (r.bottom - r.top).round().max(1.0));
        let size = (w as u32, h as u32);
        let kept = self.arts.borrow().iter().find(|(k, a, b, _)| *k == key && (*a, *b) == size).map(|(.., bitmap)| bitmap.clone());
        let bitmap = kept.or_else(|| {
            let made = self.bake(p.ctx, (w, h), draw)?;
            let mut arts = self.arts.borrow_mut();
            arts.retain(|(k, ..)| *k != key);
            arts.push((key, size.0, size.1, made.clone()));
            Some(made)
        });
        if let Some(b) = bitmap {
            unsafe {
                p.ctx.DrawBitmap(&b, Some(&rect(r.left, r.top, r.left + w, r.top + h)), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None)
            };
        }
    }

    fn bake(&self, ctx: &ID2D1DeviceContext, (w, h): (f32, f32), draw: impl FnOnce(&Paint, D2D_RECT_F)) -> Option<ID2D1Bitmap> {
        unsafe {
            let target = ctx
                .CreateCompatibleRenderTarget(
                    Some(&D2D_SIZE_F { width: w, height: h }),
                    None,
                    None,
                    D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
                )
                .ok()?;
            let dc: ID2D1DeviceContext = target.cast().ok()?;
            let brush = dc.CreateSolidColorBrush(&rgba(1.0, 1.0, 1.0, 1.0), None).ok()?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.BeginDraw();
            dc.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
            self.baking.set(true);
            draw(&Paint { ctx: &dc, brush: &brush }, rect(0.0, 0.0, w, h));
            self.baking.set(false);
            dc.EndDraw(None, None).ok()?;
            target.GetBitmap().ok()
        }
    }

    pub(crate) fn drop_ticking_arts(&mut self) {
        self.arts.get_mut().retain(|(k, ..)| !k.ticks());
    }
}
