//! Controls: their kinds, animation state, drawing and activation.

pub(crate) mod looks;
pub(crate) mod options;
pub(crate) mod slider;

use super::*;
use crate::sys::config::CC_ITEMS;
pub(crate) use slider::{Slide, fraction};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Flag {
    Seconds,
    Spotify,
    Youtube,
    Screen(usize),
    Opt(&'static str, &'static str),
    Startup,
    Instant,
    Cc(Cc),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seg {
    Compact,
    Visibility,
    Centering,
    Language,
    Opt(&'static str, &'static str),
}

impl Seg {
    pub(crate) fn count(self, s: &State) -> usize {
        match self {
            Seg::Opt(owner, key) => options::count(owner, key, s),
            _ => 3,
        }
    }

    pub(crate) fn label(self, i: usize, s: &State) -> Cow<'static, str> {
        match self {
            Seg::Compact => t(["Auto", "Toujours", "Jamais"][i.min(2)]).into(),
            Seg::Visibility => Visibility::ALL[i.min(2)].label().into(),
            Seg::Centering => Centering::ALL[i.min(2)].label().into(),
            Seg::Language if i == 0 => t("Automatique").into(),
            Seg::Language => Language::ALL[i.min(2)].label().into(),
            Seg::Opt(owner, key) => options::name(owner, key, i, s),
        }
    }

    pub(crate) fn chosen(self, s: &State) -> Option<usize> {
        let cfg = &s.cfg;
        match self {
            Seg::Compact => {
                Some([Compact::Auto, Compact::Always, Compact::Never].iter().position(|&m| m == cfg.sound_compact).unwrap_or(0))
            }
            Seg::Visibility => Visibility::ALL.iter().position(|&v| v == cfg.visibility),
            Seg::Centering => Centering::ALL.iter().position(|&c| c == cfg.centering),
            Seg::Language => Language::ALL.iter().position(|&l| l == cfg.language),
            Seg::Opt(owner, key) => options::chosen(owner, key, s),
        }
    }

    pub(crate) fn choose(self, i: usize, s: &mut State) {
        let cfg = &mut s.cfg;
        match self {
            Seg::Compact => cfg.sound_compact = [Compact::Auto, Compact::Always, Compact::Never][i.min(2)],
            Seg::Visibility => cfg.visibility = Visibility::ALL[i.min(2)],
            Seg::Centering => cfg.centering = Centering::ALL[i.min(2)],
            Seg::Language => cfg.language = Language::ALL[i.min(2)],
            Seg::Opt(owner, key) => {
                if let Some(value) = options::value(owner, key, i, s) {
                    s.cfg.set_opt(owner, key, &value);
                }
            }
        }
    }

    pub(crate) fn says(self, i: usize) -> &'static str {
        match (self, i) {
            (Seg::Compact, 0) => "Le haut-parleur seul quand la barre manque de place",
            (Seg::Compact, 1) => "Toujours le haut-parleur seul, ouvert au survol",
            (Seg::Compact, _) => "Volume et sortie toujours affichés",
            (Seg::Visibility, 0) => "Toujours affichée ; les fenêtres agrandies s'arrêtent avant elle",
            (Seg::Visibility, 1) => "Se masque quand le pointeur la quitte ; revient au bord de l'écran",
            (Seg::Visibility, _) => "Se masque quand une fenêtre la recouvre",
            (Seg::Centering, 0) => "L'horloge au milieu ; la barre ne se décale que pour rester visible",
            (Seg::Centering, 1) => "Toute la barre au milieu de l'écran",
            (Seg::Centering, _) => "L'horloge, puis toute la barre quand un côté s'allonge",
            (Seg::Language, 0) => "La langue d'affichage de Windows",
            _ => "",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ctl {
    Toggle(Flag),
    Seg(Seg, usize),
    Swatch(usize),
    Slider(Slide),
    Edge(Edge),
    Remove,
    Reset,
    Fold,
    Grip,
    Tile(Tile),
    Entry(Item),
    PanelTab,
    ClosePanel,
    Unplace(Item),
    Undo,
    Redo,
    Revert,
    Save,
    Keep,
    Discard,
    Stay,
    Pick(Role, Choice),
    Menu(&'static str, &'static str),
    Choose(&'static str, &'static str, usize),
    Field(&'static str, &'static str),
    Look(Look),
    CloseSheet,
    Link,
    Quit,
    SizeBack,
    SizeAgain,
    CcRow(Cc),
    CcSize(usize, usize),
    CcPick(Cc),
    CcHide(Cc),
    CcGrow(usize),
    GoCentre,
    Banner,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    System,
    App(usize),
    Listed(usize),
    Chosen,
    Others,
    List,
    Browse,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Hit {
    Nav(usize),
    Module(usize),
    Gear,
    Ctl(Ctl),
    Part(Part),
    Stage,
    Scrim,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Press {
    Ctl(Ctl),
    Part(Part),
    Stage,
}

#[derive(Clone, Copy)]
pub(crate) struct Anim {
    pub(crate) hover: Value,
    pub(crate) press: Value,
    pub(crate) on: Value,
    pub(crate) tint: Value,
}

impl Anim {
    pub(crate) fn new(c: Ctl, [hover, press, on, tint]: [f32; 4]) -> Anim {
        let (hover_spring, on_spring) = match c {
            Ctl::Toggle(_) => (Spring::HOVER, TOGGLE),
            Ctl::Swatch(_) => (Spring::FADE, Spring::APPEAR),
            Ctl::Slider(_) => (Spring::HOVER, Spring::FADE),
            Ctl::Pick(..) | Ctl::Menu(..) | Ctl::Choose(..) => (Spring::FADE, Spring::HOVER),
            Ctl::Look(_) => (Spring::FADE, Spring::APPEAR),
            _ => (Spring::FADE, Spring::FADE),
        };
        Anim {
            hover: Value::new(hover, hover_spring),
            press: Value::new(press, Spring::PRESS),
            on: Value::new(on, on_spring),
            tint: Value::new(tint, Spring::FADE),
        }
    }

    pub(crate) fn set(&mut self, [hover, press, on, tint]: [f32; 4]) {
        self.hover.set(hover);
        self.press.set(press);
        self.on.set(on);
        self.tint.set(tint);
    }
}

impl App {
    pub(crate) fn targets(&self, c: Ctl) -> [f32; 4] {
        let hover = self.hover == Some(Hit::Ctl(c));
        let on = match c {
            Ctl::Toggle(flag) => self.flag(flag),
            Ctl::Swatch(i) => {
                config::SWATCHES.get(i).is_some_and(|&(_, _, s)| config::accent_of(s) == (self.s.cfg.accent, self.s.cfg.accent2))
            }
            Ctl::Edge(e) => self.s.cfg.edge == e,
            Ctl::Pick(role, choice) => applications::on(&self.s, role, choice),
            Ctl::Menu(owner, key) => self.s.menu == Some((owner, key)),
            Ctl::Choose(owner, key, i) => options::chosen(owner, key, &self.s) == Some(i),
            Ctl::Field(owner, key) => self.edit.as_ref().is_some_and(|e| (e.owner, e.key) == (owner, key)),
            Ctl::Look(look) => self.look_on(look),
            Ctl::CcSize(k, i) => control_center::size(&self.s.cfg, k) == CC_ITEMS[k].sizes[i],
            _ => false,
        };
        let held = self.pressed == Some(Press::Ctl(c));
        [lit(hover), lit(hover && held), lit(on), lit(on)]
    }

    pub(crate) fn anim(&self, c: Ctl) -> Anim {
        self.ctls.iter().find(|(k, _)| *k == c).map_or_else(|| Anim::new(c, self.targets(c)), |&(_, a)| a)
    }

    pub(crate) fn draw_ctl(&self, p: &Paint, c: Ctl, r: D2D_RECT_F, (x, y): (f32, f32), accent: D2D1_COLOR_F) {
        let (f, pal) = (&self.fonts, self.pal());
        let a = self.anim(c);
        let (hover, press, on) = (a.hover.get(), a.press.get(), a.on.get());
        let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let s =
            if matches!(c, Ctl::Toggle(_) | Ctl::Slider(_) | Ctl::Seg(..) | Ctl::Field(..)) { 1.0 } else { 1.0 - (1.0 - SQUEEZE) * press };
        let mut m = Matrix3x2::scale_around(s, s, Vector2::new(cx, cy));
        (m.m31, m.m32) = (m.m31 + x, m.m32 + y);
        p.transform(m);
        match c {
            Ctl::Toggle(Flag::Screen(i)) => self.draw_screen_card(p, r, i, hover, on),
            Ctl::Toggle(_) => {
                let tint = a.tint.get();
                let r = rect(r.left, cy - 10.0, r.right, cy + 10.0);
                p.outline(r, 10.0, fade(pal.toggle_off, 1.0 - tint));
                p.fill(r, 10.0, D2D1_COLOR_F { a: tint, ..accent });
                let radius = 6.0 + hover;
                let x = r.left + 10.0 + on * 20.0;
                let (wider, side) = (2.0 * radius * STRETCH * press.max(0.0), on.clamp(0.0, 1.0));
                let knob = rect(x - radius - wider * side, cy - radius, x + radius + wider * (1.0 - side), cy + radius);
                p.fill(knob, radius, mix(pal.knob_off, pal.knob_on, tint));
            }
            Ctl::Seg(seg, i) => {
                let (sel, shown) = self
                    .segs
                    .iter()
                    .find(|(g, ..)| *g == seg)
                    .map_or((0.0, 0.0), |(_, sel, shown)| (sel.get(), shown.get().clamp(0.0, 1.0)));
                let near = (1.0 - (sel - i as f32).abs()).clamp(0.0, 1.0) * shown;
                if i == 0 {
                    let n = seg.count(&self.s) as f32;
                    let w = r.right - r.left;
                    p.fill(rect(r.left - 2.0, r.top - 2.0, r.left + n * w + (n - 1.0) * SEG_GAP + 2.0, r.bottom + 2.0), 6.0, pal.seg_track);
                    if shown > 0.002 {
                        let at = r.left + sel * (w + SEG_GAP);
                        let held = seg.chosen(&self.s).map_or(0.0, |k| self.anim(Ctl::Seg(seg, k)).press.get());
                        let k = 1.0 - (1.0 - SQUEEZE) * held;
                        let mut m = Matrix3x2::scale_around(k, k, Vector2::new(at + w / 2.0, cy));
                        (m.m31, m.m32) = (m.m31 + x, m.m32 + y);
                        p.transform(m);
                        let thumb = rect(at, r.top, at + w, r.bottom);
                        p.fill(rect(thumb.left, thumb.top + 1.0, thumb.right, thumb.bottom + 1.0), 4.0, fade(pal.seg_shadow, shown));
                        p.fill(thumb, 4.0, fade(pal.seg_thumb, shown));
                        p.transform(Matrix3x2::translation(x, y));
                    }
                }
                if hover > 0.002 && near < 0.5 {
                    p.fill(r, 4.0, fade(pal.hover, hover));
                }
                p.text(&seg.label(i, &self.s), &f.center, r, mix(pal.muted, pal.text, near));
            }
            Ctl::Swatch(i) => {
                if let Some(&(_, _, s)) = config::SWATCHES.get(i) {
                    self.draw_swatch(p, r, s, hover, on);
                }
            }
            Ctl::Slider(slide) if slider::is_fader(slide) => self.draw_fader(p, slide, r, hover),
            Ctl::Slider(slide) => self.draw_ruler(p, slide, r, hover),
            Ctl::GoCentre => self.draw_go_centre(p, r, hover),
            Ctl::CcSize(k, i) => self.draw_size_card(p, k, i, r, hover, on),
            Ctl::SizeBack | Ctl::SizeAgain => {
                let back = c == Ctl::SizeBack;
                let live = !if back { &self.size_back } else { &self.size_again }.is_empty();
                if hover > 0.002 && live {
                    p.fill(r, 8.0, fade(pal.hover, hover));
                }
                p.text(if back { G_UNDO } else { G_REDO }, &f.icon, r, if live { pal.text } else { fade(pal.text, 0.35) });
            }
            Ctl::CloseSheet => {
                p.circle(cx, cy, 16.0, fade(pal.hover, 1.5 * hover), 0.0);
                p.text(G_CLOSE, &f.icon, r, pal.text);
            }
            Ctl::Link => {
                if hover > 0.002 {
                    p.fill(r, 6.0, fade(pal.hover, hover));
                }
                let link = format!("{}  {G_OPEN}", side_panel::GITHUB.trim_start_matches("https://"));
                p.text(&link, &f.line, rect(r.left + 8.0, r.top, r.right - 8.0, r.bottom), self.accent_ink());
            }
            Ctl::Quit => {
                p.fill(r, 8.0, pal.danger_bg);
                if hover > 0.002 {
                    p.fill(r, 8.0, fade(pal.hover, hover));
                }
                p.outline(r, 8.0, pal.danger_border);
                p.text(t("Quitter Atelier"), &f.center, r, pal.danger);
            }
            Ctl::Menu(owner, key) => self.draw_menu(p, owner, key, r, hover, on),
            Ctl::Look(look) => self.draw_look(p, look, r, hover, on),
            Ctl::Field(owner, key) => self.draw_field(p, owner, key, r, on),
            Ctl::Pick(..)
            | Ctl::Edge(_)
            | Ctl::Choose(..)
            | Ctl::Remove
            | Ctl::Reset
            | Ctl::Fold
            | Ctl::Grip
            | Ctl::Tile(_)
            | Ctl::Entry(_)
            | Ctl::Unplace(_)
            | Ctl::Undo
            | Ctl::Redo
            | Ctl::Revert
            | Ctl::Save
            | Ctl::Keep
            | Ctl::Discard
            | Ctl::Stay
            | Ctl::PanelTab
            | Ctl::ClosePanel
            | Ctl::Banner
            | Ctl::CcRow(_)
            | Ctl::CcPick(_)
            | Ctl::CcHide(_)
            | Ctl::CcGrow(_) => {}
        }
    }

    pub(crate) fn activate(&mut self, c: Ctl) {
        let cfg = &mut self.s.cfg;
        match c {
            Ctl::Toggle(Flag::Screen(i)) => {
                let mut on = behaviour::screens_on(&cfg.screens, &self.s.screens);
                if let Some(o) = on.get_mut(i) {
                    *o = !*o;
                }
                match behaviour::screens_of(&on, &self.s.screens, &cfg.screens) {
                    Some(screens) => cfg.screens = screens,
                    None => return,
                }
            }
            Ctl::Toggle(Flag::Startup) => {
                side_panel::start_with_windows(!self.startup);
                self.startup = side_panel::starts_with_windows();
                return;
            }
            Ctl::Toggle(Flag::Instant) => {
                let on = !cfg.instant;
                self.apply_now(|c| c.instant = on);
                if on && self.s.cfg != self.s.saved {
                    self.keep();
                }
                return;
            }
            Ctl::CloseSheet => return self.open_sheet(false),
            Ctl::Look(Look::StartImport) => unsafe {
                _ = PostMessageW(Some(self.hwnd), WM_IMPORT, WPARAM(0), LPARAM(0));
                return;
            },
            Ctl::Look(look) => return self.pick_look(look),
            Ctl::CcPick(c) => return self.cc_select(c),
            Ctl::CcRow(c) => return self.cc_row(c),
            Ctl::CcHide(c) => return self.cc_hide(c),
            Ctl::CcGrow(_) => return,
            Ctl::CcSize(k, i) => control_center::set_size(cfg, k, CC_ITEMS[k].sizes[i]),
            Ctl::Toggle(Flag::Cc(c)) => control_center::toggle(cfg, c),
            Ctl::GoCentre => return self.show_module(CC_MODULE),
            Ctl::Banner if self.module == START_MODULE => cfg.set_opt("startmenu", "replace", "true"),
            Ctl::Banner => {
                let controls = Item::Widget(Widget::Controls);
                let at = dock::defaults().layout.iter().position(|&i| i == controls).unwrap_or(cfg.layout.len());
                cfg.place_item(controls, at.min(cfg.layout.len()));
            }
            Ctl::SizeBack => return self.step_size(true),
            Ctl::SizeAgain => return self.step_size(false),
            Ctl::Link => return side_panel::open_github(),
            Ctl::Quit => {
                self.quitting = true;
                if !self.hold_close() {
                    side_panel::quit(self.hwnd);
                }
                return;
            }
            Ctl::Toggle(Flag::Opt(owner, key)) => {
                let on = !cfg.flag(owner, key);
                cfg.set_opt(owner, key, if on { "true" } else { "false" });
            }
            Ctl::Toggle(flag) => {
                let on = match flag {
                    Flag::Seconds => &mut cfg.clock_seconds,
                    Flag::Spotify => &mut cfg.spotify,
                    Flag::Youtube => &mut cfg.youtube,
                    Flag::Screen(_) | Flag::Opt(..) | Flag::Startup | Flag::Instant | Flag::Cc(_) => return,
                };
                *on = !*on;
            }
            Ctl::Seg(Seg::Language, i) => {
                let language = Language::ALL[i.min(2)];
                self.apply_now(|c| c.language = language);
                i18n::set(language);
                self.relabel();
                return self.changed();
            }
            Ctl::Seg(seg, i) => seg.choose(i, &mut self.s),
            Ctl::Swatch(i) => {
                if let Some(&(_, _, s)) = config::SWATCHES.get(i) {
                    (cfg.accent, cfg.accent2) = config::accent_of(s);
                }
            }
            Ctl::Slider(_) | Ctl::Grip => return,
            Ctl::Edge(e) => cfg.edge = e,
            Ctl::Remove => {
                match self.s.selected {
                    Some(Item::Widget(w)) => cfg.hide(w),
                    Some(item @ Item::Separator(_)) => cfg.remove_item(item),
                    _ => return,
                }
                self.s.selected = None;
                self.wobble();
            }
            Ctl::Reset => return self.reset_leaf(),
            Ctl::Fold => return self.fold(),
            Ctl::Tile(tile) => return self.open_tile_ctl(tile),
            Ctl::Entry(item) => return self.add_entry(item),
            Ctl::PanelTab => return self.open_panel(true),
            Ctl::ClosePanel => return self.open_panel(false),
            Ctl::Unplace(item) => {
                cfg.remove_item(item);
                if self.s.selected == Some(item) {
                    self.s.selected = None;
                }
                self.commit();
                return self.wobble();
            }
            Ctl::Undo => return self.step_history(true),
            Ctl::Redo => return self.step_history(false),
            Ctl::Revert => return self.revert(),
            Ctl::Save => return self.save(),
            Ctl::Keep | Ctl::Discard | Ctl::Stay => return self.answer(c),
            Ctl::Pick(role, choice) => return self.pick(role, choice),
            Ctl::Menu(owner, key) => {
                self.s.menu = if self.s.menu == Some((owner, key)) { None } else { Some((owner, key)) };
                return;
            }
            Ctl::Choose(owner, key, i) => {
                self.s.menu = None;
                Seg::Opt(owner, key).choose(i, &mut self.s);
            }
            Ctl::Field(owner, key) => return self.begin_edit(owner, key),
        }
        self.commit();
    }

    pub(crate) fn flag(&self, flag: Flag) -> bool {
        let cfg = &self.s.cfg;
        match flag {
            Flag::Seconds => cfg.clock_seconds,
            Flag::Spotify => cfg.spotify,
            Flag::Youtube => cfg.youtube,
            Flag::Screen(i) => behaviour::screens_on(&cfg.screens, &self.s.screens).get(i).copied().unwrap_or(false),
            Flag::Opt(owner, key) => cfg.flag(owner, key),
            Flag::Startup => self.startup,
            Flag::Instant => cfg.instant,
            Flag::Cc(c) => control_center::shown(cfg, c),
        }
    }
}
