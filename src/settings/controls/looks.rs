//! Looks picked by sight: cards and colour swatches.

use super::*;
use crate::sys::config::{FOLDER_COLORS, FOLDER_ICONS, OptKind, SWATCHES, Swatch, options_of, swatch, theme_preset};
use dock::Art;

pub(crate) const CARD: (f32, f32) = (136.0, 88.0);
const CARD_MOST: f32 = 260.0;
pub(crate) const SWATCH: f32 = 28.0;
pub(crate) const PILL: f32 = 48.0;
pub(crate) const SWATCH_GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Look {
    Theme(usize),
    StartIcon(usize),
    StartColor(usize),
    StartImport,
    FolderIcon(usize, usize),
    FolderColor(usize, usize),
    Style(&'static str, usize),
    Selection(usize),
    Border(usize),
    Islands(bool),
    Centering(usize),
    Visibility(usize),
    Screens(usize),
    Center(usize),
    Place(&'static str, usize),
    CcActive(usize),
    CcSliders(usize),
}

impl Look {
    pub(crate) fn seen(self) -> bool {
        !matches!(self, Look::Visibility(_) | Look::Screens(_) | Look::FolderIcon(..) | Look::FolderColor(..) | Look::StartImport)
    }
}

pub(crate) fn values(owner: &str, key: &str) -> &'static [(&'static str, &'static str)] {
    match options_of(owner).iter().find(|o| o.key == key).map(|o| &o.kind) {
        Some(OptKind::Choice(v)) => v,
        _ => &[],
    }
}

pub(crate) fn chosen_name(owner: &str, key: &str, cfg: &Config) -> &'static str {
    let value = cfg.opt(owner, key);
    values(owner, key).iter().find(|(v, _)| *v == value).map_or("", |(_, name)| name)
}

pub(crate) fn folder_look<'a>(cfg: &'a Config, lnk: &str) -> (&'a str, &'a str) {
    cfg.folder_looks.get(lnk).map_or(("folder", "auto"), |(i, c)| (i.as_str(), c.as_str()))
}

pub(crate) fn apply_theme(cfg: &mut Config, theme: &str) {
    cfg.set_opt("bar", "theme", theme);
    for &(key, value) in theme_preset(theme) {
        match key {
            "glass" => cfg.glass = value.parse::<f32>().unwrap_or(cfg.glass).clamp(0.0, GLASS_MAX),
            _ => cfg.set_opt("bar", key, value),
        }
    }
}

pub(crate) fn theme_custom(cfg: &Config) -> bool {
    theme_preset(cfg.opt("bar", "theme")).iter().any(|&(key, value)| match key {
        "glass" => value.parse::<f32>().is_ok_and(|v| (v - cfg.glass).abs() > 0.001),
        _ => cfg.opt("bar", key) != value,
    })
}

pub(crate) fn accent_swatch(cfg: &Config) -> Swatch {
    cfg.accent2.map_or(Swatch::Solid(cfg.accent), |b| Swatch::Gradient(cfg.accent, b))
}

pub(crate) fn accent_name(cfg: &Config) -> &'static str {
    SWATCHES.iter().find(|(_, _, s)| config::accent_of(*s) == (cfg.accent, cfg.accent2)).map_or("Personnalisée", |(_, name, _)| name)
}

pub(crate) fn apply(cfg: &mut Config, look: Look, folders: &[(String, String)]) -> bool {
    let pick =
        |cfg: &mut Config, owner: &str, key: &str, i: usize| values(owner, key).get(i).map(|&(v, _)| cfg.set_opt(owner, key, v)).is_some();
    match look {
        Look::Theme(i) => values("bar", "theme").get(i).map(|&(theme, _)| apply_theme(cfg, theme)).is_some(),
        Look::StartIcon(i) => pick(cfg, "start", "icon", i),
        Look::StartColor(i) => pick(cfg, "start", "color", i),
        Look::StartImport => false,
        Look::Style(owner, i) => pick(cfg, owner, "style", i),
        Look::Selection(i) => pick(cfg, "bar", "selection", i),
        Look::Border(i) => pick(cfg, "bar", "border", i),
        Look::Islands(on) => {
            cfg.set_opt("bar", "islands", if on { "true" } else { "false" });
            true
        }
        Look::Centering(i) => Centering::ALL.get(i).map(|&c| cfg.centering = c).is_some(),
        Look::Center(i) => pick(cfg, "controls", "center", i),
        Look::Place(owner, i) => pick(cfg, owner, "place", i),
        Look::CcActive(i) => pick(cfg, "controls", "active", i),
        Look::CcSliders(i) => pick(cfg, "controls", "sliders", i),
        Look::Visibility(i) => Visibility::ALL.get(i).map(|&v| cfg.visibility = v).is_some(),
        Look::Screens(i) => {
            cfg.screens = if i == 0 { Screens::Primary } else { Screens::All };
            true
        }
        Look::FolderIcon(f, i) | Look::FolderColor(f, i) => {
            let Some((_, lnk)) = folders.get(f) else { return false };
            let (icon, colour) = folder_look(cfg, lnk);
            let (mut icon, mut colour) = (icon.to_owned(), colour.to_owned());
            match look {
                Look::FolderIcon(..) => icon = FOLDER_ICONS.get(i).map_or(icon, |(v, _)| (*v).to_owned()),
                _ => colour = FOLDER_COLORS.get(i).map_or(colour, |(v, _)| (*v).to_owned()),
            }
            if (icon.as_str(), colour.as_str()) == ("folder", "auto") {
                cfg.folder_looks.remove(lnk);
            } else {
                cfg.folder_looks.insert(lnk.clone(), (icon, colour));
            }
            true
        }
    }
}

fn is_set(cfg: &Config, look: Look, folders: &[(String, String)]) -> bool {
    let lnk = |f: usize| folders.get(f).map_or("", |(_, lnk)| lnk.as_str());
    let at = |owner: &str, key: &str, i: usize| values(owner, key).get(i).is_some_and(|(v, _)| cfg.opt(owner, key) == *v);
    match look {
        Look::Theme(i) => at("bar", "theme", i),
        Look::StartIcon(i) => at("start", "icon", i),
        Look::StartColor(i) => at("start", "color", i),
        Look::StartImport => false,
        Look::Style(owner, i) => at(owner, "style", i),
        Look::Selection(i) => at("bar", "selection", i),
        Look::Border(i) => at("bar", "border", i),
        Look::Islands(on) => cfg.flag("bar", "islands") == on,
        Look::Center(i) => at("controls", "center", i),
        Look::Place(owner, i) => at(owner, "place", i),
        Look::CcActive(i) => at("controls", "active", i),
        Look::CcSliders(i) => at("controls", "sliders", i),
        Look::Centering(i) => Centering::ALL.get(i) == Some(&cfg.centering),
        Look::Visibility(i) => Visibility::ALL.get(i) == Some(&cfg.visibility),
        Look::Screens(i) => cfg.screens == if i == 0 { Screens::Primary } else { Screens::All },
        Look::FolderIcon(f, i) => FOLDER_ICONS.get(i).is_some_and(|(v, _)| folder_look(cfg, lnk(f)).0 == *v),
        Look::FolderColor(f, i) => FOLDER_COLORS.get(i).is_some_and(|(v, _)| folder_look(cfg, lnk(f)).1 == *v),
    }
}

fn item_of(owner: &str) -> Item {
    match owner {
        "start" => Item::Start,
        "clock" => Item::Clock,
        _ => Widget::ALL.into_iter().find(|w| w.key() == owner).map_or(Item::Clock, Item::Widget),
    }
}

pub(crate) fn strip(
    l: &mut Layout,
    name: &'static str,
    n: usize,
    (w, h): (f32, f32),
    gap: f32,
    stretch: bool,
    tile: impl Fn(usize) -> Ctl,
) {
    let room = l.x1 - l.x0 - 2.0 * CARD_PAD;
    let most = (((room + gap) / (w + gap)).floor() as usize).max(1);
    let rows = n.div_ceil(most).max(1);
    let per = n.div_ceil(rows).max(1);
    let w = if stretch { ((room - (per - 1) as f32 * gap) / per as f32).clamp(w, CARD_MOST.max(w)).floor() } else { w };
    let mut i = 0;
    for row in 0..rows {
        let count = n / rows + usize::from(row < n % rows);
        if count == 0 {
            break;
        }
        l.line(Line::Strip(name, row), h + 12.0);
        for _ in 0..count {
            l.lctl(w, h, gap, tile(i));
            i += 1;
        }
    }
}

fn folder_color(value: &str) -> D2D1_COLOR_F {
    match value {
        "blue" => rgba(0.33, 0.6, 1.0, 1.0),
        "orange" => rgba(1.0, 0.58, 0.24, 1.0),
        "green" => rgba(0.32, 0.8, 0.46, 1.0),
        "purple" => rgba(0.66, 0.5, 1.0, 1.0),
        "pink" => rgba(1.0, 0.45, 0.66, 1.0),
        "yellow" => rgba(0.98, 0.8, 0.3, 1.0),
        "gray" => rgba(0.62, 0.63, 0.68, 1.0),
        _ => rgba(0.97, 0.76, 0.32, 1.0),
    }
}

const START_VIOLET: [u8; 3] = [0x9E, 0x6B, 0xFF];

impl App {
    pub(crate) fn fill_swatch(&self, p: &Paint, r: D2D_RECT_F, s: Swatch) {
        let radius = (r.bottom - r.top) / 2.0;
        let (a, b) = match s {
            Swatch::Solid(c) => return p.fill(r, radius, rgb8(c)),
            Swatch::Gradient(a, b) => (a, b),
        };
        self.chrome(p.ctx, |c| unsafe {
            let mut grads = c.grads.borrow_mut();
            let brush = match grads.iter().find(|(k, _)| *k == (a, b)) {
                Some((_, brush)) => brush.clone(),
                None => {
                    let stops =
                        [D2D1_GRADIENT_STOP { position: 0.0, color: rgb8(a) }, D2D1_GRADIENT_STOP { position: 1.0, color: rgb8(b) }];
                    let Ok(stops) = ID2D1RenderTarget::CreateGradientStopCollection(p.ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                    else {
                        return;
                    };
                    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
                    let Ok(brush) = p.ctx.CreateLinearGradientBrush(&props, None, &stops) else { return };
                    grads.push(((a, b), brush.clone()));
                    brush
                }
            };
            brush.SetStartPoint(Vector2::new(r.left, r.top));
            brush.SetEndPoint(Vector2::new(r.right, r.bottom));
            p.ctx.FillRoundedRectangle(&rounded(r, radius), &brush);
        });
    }

    pub(crate) fn look_on(&self, look: Look) -> bool {
        is_set(&self.s.cfg, look, &self.s.folders)
    }

    pub(crate) fn pick_look(&mut self, look: Look) {
        if apply(&mut self.s.cfg, look, &self.s.folders) {
            self.commit();
        }
    }

    pub(crate) fn draw_look(&self, p: &Paint, look: Look, r: D2D_RECT_F, hover: f32, on: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let ink = self.accent_ink();
        match look {
            Look::StartColor(i) => {
                let value = values("start", "color").get(i).map_or("", |(v, _)| *v);
                let s = match value {
                    "white" => Swatch::Solid([0xFF, 0xFF, 0xFF]),
                    "accent" => accent_swatch(&self.s.cfg),
                    "gradient" => Swatch::Gradient(self.s.cfg.accent, START_VIOLET),
                    v => swatch(v).unwrap_or(Swatch::Solid(self.s.cfg.accent)),
                };
                let rest = items::own_picture(&self.s.cfg);
                if rest {
                    p.push(inflate(r, 6.0), 0.35);
                }
                self.draw_swatch(p, r, s, if rest { 0.0 } else { hover }, on);
                if rest {
                    p.pop();
                }
            }
            Look::FolderColor(_, i) => {
                let value = FOLDER_COLORS.get(i).map_or("", |(v, _)| *v);
                let c = folder_color(value);
                let s = Swatch::Solid([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8]);
                self.draw_swatch(p, r, s, hover, on);
                if value == "auto" {
                    p.text("A", &f.label, r, rgba(0.1, 0.1, 0.1, 0.8));
                }
            }
            Look::FolderIcon(folder, i) => {
                let Some(&(icon, _)) = FOLDER_ICONS.get(i) else { return };
                let colour = self.s.folders.get(folder).map_or("auto", |(_, lnk)| folder_look(&self.s.cfg, lnk).1);
                let k = on.clamp(0.0, 1.0);
                p.fill(r, 8.0, mix(pal.tile, fade(ink, 0.12), k));
                if hover > 0.002 {
                    p.fill(r, 8.0, fade(pal.hover, hover * (1.0 - k)));
                }
                p.outline(r, 8.0, mix(pal.border, ink, k));
                if k > 0.002 {
                    p.outline(inflate(r, -1.0), 7.0, fade(ink, k));
                }
                self.draw_folder_icon(p, icon, colour, inflate(r, -8.0), 1.0);
            }
            _ => {
                let saved = is_set(&self.s.saved, look, &self.s.folders) && !self.look_on(look);
                let custom = matches!(look, Look::Theme(_)) && self.look_on(look) && theme_custom(&self.s.cfg);
                let tag = if saved {
                    Some(t("avant"))
                } else if custom {
                    Some(t("personnalisé"))
                } else {
                    None
                };
                self.card(p, r, hover, on, self.look_name(look), tag, Art::Look(look), |p, art| self.look_art(p, look, art));
            }
        }
    }

    fn look_name(&self, look: Look) -> &'static str {
        let named = |owner: &str, key: &str, i: usize| values(owner, key).get(i).map_or("", |(_, name)| t(name));
        match look {
            Look::Theme(i) => named("bar", "theme", i),
            Look::StartIcon(i) => named("start", "icon", i),
            Look::StartImport => t("Importer une image…"),
            Look::Style(owner, i) => named(owner, "style", i),
            Look::Selection(i) => named("bar", "selection", i),
            Look::Border(i) => named("bar", "border", i),
            Look::Islands(on) => t(if on { "Avec cadres" } else { "Sans cadres" }),
            Look::Center(i) => named("controls", "center", i),
            // Short on the card; the caption above names it whole.
            Look::Place(owner, i) => t(match values(owner, "place").get(i).map_or("", |(v, _)| *v) {
                "island" => "Sur Contrôles",
                "start" => "Sur Démarrer",
                "corner" => "Dans le coin",
                _ => "Au centre",
            }),
            Look::CcActive(i) => named("controls", "active", i),
            Look::CcSliders(i) => named("controls", "sliders", i),
            Look::Centering(i) => Centering::ALL.get(i).map_or("", |c| c.label()),
            Look::Visibility(i) => Visibility::ALL.get(i).map_or("", |v| v.label()),
            Look::Screens(i) => t(if i == 0 { "Écran principal" } else { "Tous les écrans" }),
            Look::StartColor(_) | Look::FolderIcon(..) | Look::FolderColor(..) => "",
        }
    }

    fn look_art(&self, p: &Paint, look: Look, art: D2D_RECT_F) {
        let variant = || {
            let mut v = self.s.cfg.clone();
            apply(&mut v, look, &self.s.folders);
            v
        };
        match look {
            Look::Theme(i) => {
                self.backdrop(p, art, 8.0, 0.15 * i as f32 + 0.1);
                self.theme_bar(p, art, values("bar", "theme").get(i).map_or("", |(v, _)| *v));
            }
            Look::Style("startmenu", i) => self.menu_art(p, art, i),
            Look::StartIcon(_) | Look::Selection(_) | Look::Style(..) | Look::Islands(_) => {
                let item = match look {
                    Look::StartIcon(_) => Item::Start,
                    Look::Selection(_) => Item::Apps,
                    Look::Style(owner, _) => item_of(owner),
                    _ => Item::Clock,
                };
                self.backdrop(p, art, 8.0, 0.4);
                let drawn = self.render(p, item, inflate(art, -4.0), Some(&variant()));
                if !drawn && let Item::Widget(w) = item {
                    p.text(items::glyph(w), &self.fonts.glyph_lg, art, rgba(1.0, 1.0, 1.0, 0.9));
                }
            }
            Look::Border(i) => {
                self.backdrop(p, art, 8.0, 0.55);
                let pane = rect(art.left + 16.0, art.top + 10.0, art.right - 16.0, art.bottom - 10.0);
                appearance::glass_pane(p, pane, self.s.cfg.glass, values("bar", "border").get(i).map_or("", |(v, _)| *v));
            }
            Look::StartImport => {
                let pal = self.pal();
                p.fill(art, 8.0, pal.well);
                self.chrome(p.ctx, |c| unsafe {
                    p.brush.SetColor(&fade(pal.text, 0.35));
                    p.ctx.DrawRoundedRectangle(&rounded(inflate(art, -6.0), 8.0), p.brush, 1.5, c.dash.as_ref());
                });
                p.text("\u{E898}", &self.fonts.glyph_lg, art, self.accent_ink());
            }
            Look::Centering(i) => self.centering_art(p, art, i),
            Look::Center(i) => self.center_art(p, art, i),
            Look::Place(owner, i) => self.place_art(p, art, owner, i),
            // The real tile, drawn with this choice.
            Look::CcActive(_) | Look::CcSliders(_) => {
                self.backdrop(p, art, 8.0, 0.5);
                let key = if matches!(look, Look::CcActive(_)) { "wifi" } else { "volume" };
                let (cx, cy) = mid(art);
                let tile = rect(cx - 56.0, cy - 22.0, cx + 56.0, cy + 22.0);
                seam::paint_tile(p.ctx, key, tile, &variant());
            }
            Look::Visibility(i) => {
                let s = self.monitor(p, art);
                match i {
                    0 => behaviour::bar_on(p, s, self.s.cfg.edge, self.accent()),
                    1 => behaviour::bar_hint(p, s, self.s.cfg.edge),
                    _ => {
                        behaviour::bar_hint(p, s, self.s.cfg.edge);
                        let win = rect(
                            s.left + (s.right - s.left) * 0.2,
                            s.top + (s.bottom - s.top) * 0.18,
                            s.right - (s.right - s.left) * 0.1,
                            s.bottom - 2.0,
                        );
                        p.fill(win, 3.0, rgba(0.85, 0.87, 0.9, 0.9));
                        p.fill(rect(win.left, win.top, win.right, win.top + 5.0), 3.0, rgba(0.6, 0.63, 0.68, 1.0));
                    }
                }
            }
            Look::Screens(i) => {
                let half = (art.right - art.left - 8.0) / 2.0;
                for k in 0..2 {
                    let cell = rect(art.left + k as f32 * (half + 8.0), art.top, art.left + k as f32 * (half + 8.0) + half, art.bottom);
                    let s = self.monitor(p, cell);
                    if k == 0 || i == 1 {
                        behaviour::bar_on(p, s, self.s.cfg.edge, self.accent());
                    }
                }
            }
            Look::StartColor(_) | Look::FolderIcon(..) | Look::FolderColor(..) => {}
        }
    }

    pub(crate) fn card(
        &self,
        p: &Paint,
        r: D2D_RECT_F,
        hover: f32,
        on: f32,
        name: &str,
        tag: Option<&str>,
        key: Art,
        art: impl FnOnce(&Paint, D2D_RECT_F),
    ) {
        let (f, pal) = (&self.fonts, self.pal());
        let k = on.clamp(0.0, 1.0);
        let mut m = Matrix3x2::identity();
        unsafe { p.ctx.GetTransform(&mut m) };
        let lifted = Matrix3x2::translation(0.0, -2.0 * hover.clamp(0.0, 1.0) * (1.0 - k)) * m;
        p.transform(lifted);
        let ink = self.accent_ink();
        p.fill(r, dock::TILE_RADIUS, mix(pal.tile, fade(ink, 0.12), k));
        if hover > 0.002 && k < 0.998 {
            p.fill(r, dock::TILE_RADIUS, fade(pal.hover, hover * (1.0 - k)));
        }
        p.outline(r, dock::TILE_RADIUS, mix(pal.border, ink, k));
        if k > 0.002 {
            p.outline(inflate(r, -1.0), dock::TILE_RADIUS - 1.0, fade(ink, k));
        }
        let pic = rect(r.left + 8.0, r.top + 8.0, r.right - 8.0, r.bottom - 28.0);
        self.cached(p, key, pic, art);
        let row = rect(r.left + 12.0, r.bottom - 28.0, r.right - 12.0, r.bottom - 4.0);
        let tag_w = tag.map_or(0.0, |s| f.width(s, &f.small) + 12.0);
        p.text(
            name,
            if k > 0.5 { &f.strong_sm } else { &f.line_sm },
            rect(row.left, row.top, row.right - tag_w - 4.0, row.bottom),
            pal.text,
        );
        if let Some(s) = tag {
            let cy = mid(row).1;
            let chip = rect(row.right - tag_w, cy - 8.0, row.right, cy + 8.0);
            p.fill(chip, 8.0, pal.hover);
            p.text(s, &f.small, chip, pal.muted);
        }
        if k > 0.002 {
            let (cx, cy, s) = (pic.right - 10.0, pic.top + 10.0, 0.6 + 0.4 * k);
            p.circle(cx, cy, 9.0 * s, ink, 0.0);
            p.text(G_CHECK, &f.icon, rect(cx - 8.0, cy - 8.0, cx + 8.0, cy + 8.0), fade(on_accent(ink), k.min(1.0)));
        }
        p.transform(m);
    }

    pub(crate) fn draw_swatch(&self, p: &Paint, r: D2D_RECT_F, s: Swatch, hover: f32, on: f32) {
        let pal = self.pal();
        let radius = (r.bottom - r.top) / 2.0;
        self.fill_swatch(p, r, s);
        p.outline(r, radius, rgba(0.0, 0.0, 0.0, 0.12));
        let ring = on.max(0.0);
        let hint = hover * (1.0 - ring.min(1.0));
        if hint > 0.002 {
            p.outline(inflate(r, 3.0), radius + 3.0, fade(pal.text, 0.35 * hint));
        }
        if ring > 0.002 {
            let d = 1.5 + 1.5 * ring.min(1.2);
            p.outline(inflate(r, d), radius + d, fade(pal.text, ring.min(1.0)));
            p.outline(inflate(r, d - 1.0), radius + d - 1.0, fade(pal.text, ring.min(1.0)));
            let c = match s {
                Swatch::Solid(c) | Swatch::Gradient(c, _) => rgb8(c),
            };
            p.text(G_CHECK, &self.fonts.icon, r, fade(on_accent(c), ring.min(1.0)));
        }
    }
}
