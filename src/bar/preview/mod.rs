//! The bar drawn in the settings window, with sample data.

mod item;
mod parts;

use item::*;
pub use parts::Part;
use parts::*;

use std::collections::HashMap;

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};

use windows::Win32::Graphics::Direct2D::{D2D1_ROUNDED_RECT, ID2D1DeviceContext, ID2D1Factory1, ID2D1StrokeStyle};

use windows::core::Interface;

use super::paint::{self, AppLook, BAR_H, Hover, Live, Model, Painter, SOUND_FULL, Styles, TINT};

use super::scene::{self, Key, Scene, Spot};

use super::{MAX_BAR, accent, clock_strings, key_of, rows};

use crate::motion::{Spring, Value};

use crate::sys::config::{Compact, Config, Edge, Item, Widget};

use crate::sys::media::{NowPlaying, Player};

use crate::sys::status::{self, Battery, Link, Traffic, Zone};

use crate::sys::weather::Weather;

use crate::sys::{Icon, picture, pins, screens, shell, tasks};

pub struct Preview {
    painter: Option<(usize, Painter)>,
    scene: Scene,
    config: Config,
    styles: Styles,
    live: Live,
    zone: Option<Zone>,
    apps: Vec<Key>,
    folders: Vec<Key>,
    looks: HashMap<String, AppLook>,
    media: NowPlaying,
    trash_full: bool,
    screen_w: f32,
    clock: (String, String, String),
    view: (f32, f32, f32),
    drag: Option<Drag>,
    anchor: Option<f32>,
    recentre: Value,
    painted: f32,
    edge: Edge,
    still: HashMap<Hover, Value>,
    frosted: bool,
    tilts: Vec<(Key, f32)>,
    glass: Option<(D2D_RECT_F, f32)>,
    icon_base: u32,
    icon_px: u32,
    thumb_looks: HashMap<String, AppLook>,
    thumb_hover: HashMap<Hover, Value>,
    folder_icons: HashMap<String, Rc<Icon>>,
    icons_for: Option<(Vec<(String, Option<(String, String)>)>, u32)>,
    trash_icons: Option<(Rc<Icon>, Rc<Icon>)>,
    start_pic: Option<(String, std::time::SystemTime, u32, Rc<Icon>)>,
    thumb_pic: Option<(String, std::time::SystemTime, u32, Rc<Icon>)>,
}

impl Preview {
    pub fn new(config: &Config, icon_px: u32) -> Preview {
        let folders = pins::folders();
        let screen_w = screens::list().first().map_or(1920.0, |s| (s.rect.right - s.rect.left) as f32 * 96.0 / s.dpi as f32);
        let styles = Styles::new(config);
        let zone = Zone::find(&styles.zone);
        let mut preview = Preview {
            painter: None,
            scene: Scene::new(styles.clock_width(false)),
            config: config.clone(),
            live: sample(&styles, zone.as_ref()),
            zone,
            styles,
            apps: Vec::new(),
            folders: folders.into_iter().map(|f| Key::Folder(f.lnk)).collect(),
            looks: HashMap::new(),
            media: NowPlaying {
                title: crate::sys::i18n::t("Titre du morceau").into(),
                artist: crate::sys::i18n::t("Artiste").into(),
                playing: false,
                player: Player::Spotify,
                window: None,
                timeline: None,
            },
            trash_full: shell::recycle_bin_items() > 0,
            screen_w,
            clock: (String::new(), String::new(), String::new()),
            view: (0.0, 0.0, 1.0),
            drag: None,
            anchor: None,
            recentre: Value::dip(0.0, Spring::LAYOUT),
            painted: 0.0,
            edge: Edge::Bottom,
            still: HashMap::new(),
            frosted: false,
            tilts: Vec::new(),
            glass: None,
            icon_base: icon_px,
            icon_px: 0,
            thumb_looks: HashMap::new(),
            thumb_hover: HashMap::new(),
            folder_icons: HashMap::new(),
            icons_for: None,
            trash_icons: None,
            start_pic: None,
            thumb_pic: None,
        };
        preview.set_config(config, false);
        preview
    }

    fn load_apps(&mut self) {
        let px = (self.icon_base as f32 * self.styles.look.icon / 28.0).ceil() as u32;
        if px == self.icon_px {
            return;
        }
        self.icon_px = px;
        let list = tasks::Tasks::new(px).refresh(std::process::id());
        let active = list.active.or_else(|| list.apps.iter().position(|a| !a.windows.is_empty())).unwrap_or(0);
        let look = |a: &tasks::AppEntry, active: bool| AppLook {
            icon: a.icon.clone(),
            letter: a.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default(),
            dot: Value::dip(
                if active {
                    18.0
                } else if a.windows.is_empty() {
                    0.0
                } else {
                    6.0
                },
                Spring::LAYOUT,
            ),
            active: Value::new(if active { 1.0 } else { 0.0 }, Spring::FADE),
            hop: Value::dip(0.0, Spring::HOP),
        };
        self.looks = list.apps.iter().enumerate().map(|(i, a)| (a.key.clone(), look(a, i == active))).collect();
        self.thumb_looks = list.apps.iter().enumerate().map(|(i, a)| (a.key.clone(), look(a, i == 0))).collect();
        self.thumb_hover =
            list.apps.get(1).map(|a| (Hover::Elem(Key::App(a.key.clone())), Value::new(1.0, Spring::HOVER))).into_iter().collect();
        self.apps = list.apps.iter().map(|a| Key::App(a.key.clone())).collect();
    }

    fn load_folder_icons(&mut self) {
        let px = (self.icon_base as f32 * (self.styles.look.icon * 1.3).min(paint::BTN - 2.0) / 28.0).ceil() as u32;
        let looks = &self.styles.folder_looks;
        let name = |lnk: &str| std::path::Path::new(lnk).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let want: Vec<(String, Option<(String, String)>)> = self
            .folders
            .iter()
            .filter_map(|k| if let Key::Folder(l) = k { Some(l.clone()) } else { None })
            .map(|lnk| {
                let look = looks.get(&name(&lnk)).cloned();
                (lnk, look)
            })
            .collect();
        if self.icons_for.as_ref().is_some_and(|(w, p)| *w == want && *p == px) {
            return;
        }
        self.folder_icons = want
            .iter()
            .filter_map(|(lnk, look)| {
                Some((lnk.clone(), Rc::new(pins::folder_icon(lnk, look.as_ref().map(|(i, c)| (i.as_str(), c.as_str())), px)?)))
            })
            .collect();
        if self.icons_for.as_ref().is_none_or(|(_, p)| *p != px) {
            self.trash_icons = shell::recycle_bin_icons(px).map(|(e, f)| (Rc::new(e), Rc::new(f)));
        }
        self.icons_for = Some((want, px));
    }

    #[allow(dead_code)]
    pub fn set_frosted(&mut self, on: bool) {
        self.frosted = on;
    }

    pub fn set_tilts(&mut self, tilts: &[(Part, f32)]) {
        let keys: Vec<(Key, f32)> = tilts
            .iter()
            .filter(|(_, d)| d.abs() >= 0.01)
            .flat_map(|&(p, d)| self.keys(p.item()).into_iter().map(move |k| (k, d)))
            .collect();
        self.tilts = keys;
    }

    #[allow(dead_code)]
    pub fn glass(&self) -> Option<(D2D_RECT_F, f32)> {
        self.glass
    }

    pub fn set_config(&mut self, config: &Config, animate: bool) {
        self.config = config.clone();
        let styles = Styles::new(config);
        if styles != self.styles {
            if styles.zone != self.styles.zone {
                self.zone = Zone::find(&styles.zone);
            }
            self.live = sample(&styles, self.zone.as_ref());
            self.styles = styles;
        }
        self.load_apps();
        self.load_folder_icons();
        let px = (self.icon_base as f32 * self.styles.look.icon / 28.0).ceil() as u32;
        self.start_pic = start_picture(self.start_pic.take(), &self.styles, px);
        self.layout(animate);
    }

    fn layout(&mut self, animate: bool) {
        self.scene.pad = self.styles.look.pad;
        let (st, v) = (&self.styles, self.edge.vertical());
        let width = |w: Widget, sound_w: f32| match w {
            Widget::Sound => Some(sound_w),
            w => width_of(st, v, w),
        };
        let sound_w = match self.config.sound_compact {
            _ if v => st.sound_rest(true),
            Compact::Always => st.sound_rest(false),
            Compact::Never => SOUND_FULL,
            Compact::Auto => {
                let [l, r] = rows(&self.config, st, &self.apps, &self.folders, |w| width(w, SOUND_FULL));
                let length =
                    scene::span(&l, self.scene.pad) + scene::span(&r, self.scene.pad) + st.clock_width(false) + 2.0 * self.scene.pad;
                if length > self.screen_w * MAX_BAR { st.sound_rest(false) } else { SOUND_FULL }
            }
        };
        let [left, right] = rows(&self.config, st, &self.apps, &self.folders, |w| width(w, sound_w));
        self.scene.sync_both([&left, &right], animate);
        let half = st.clock_width(v) / 2.0;
        if animate {
            self.scene.clock.set(half);
        } else {
            self.scene.clock.snap(half);
        }
        self.clock = clock_strings(&self.styles);
    }

    pub fn refresh_clock(&mut self) -> bool {
        let now = clock_strings(&self.styles);
        let world = (world(&self.styles, self.zone.as_ref()), self.styles.zone_label.clone());
        let keyboard = status::keyboard().unwrap_or_else(|| self.live.keyboard.clone());
        let changed = now != self.clock || world != self.live.world || keyboard != self.live.keyboard;
        (self.clock, self.live.world, self.live.keyboard) = (now, world, keyboard);
        changed
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let (mut moving, _) = self.scene.step(dt);
        moving |= self.recentre.step(dt);
        if let Some(d) = &mut self.drag {
            moving |= d.lift.step(dt);
            if let Some(l) = &mut d.landing {
                moving |= l.step(dt);
            }
            if d.landing.is_some_and(|l| !l.moving()) && !d.lift.moving() {
                self.drag = None;
            }
        }
        moving
    }

    pub fn moving(&self) -> bool {
        self.scene.rows.iter().flatten().any(|e| e.w.moving() || e.gap.moving() || e.dx.moving() || e.show.moving())
            || self.scene.clock.moving()
            || self.recentre.moving()
            || self.drag.as_ref().is_some_and(|d| d.lift.moving() || d.landing.is_some_and(|l| l.moving()))
    }

    #[allow(dead_code)]
    pub fn thickness(&self) -> f32 {
        self.styles.look.thickness
    }

    pub fn extents(&self) -> (f32, f32) {
        self.scene.extents(true)
    }

    pub fn set_edge(&mut self, edge: Edge) {
        if edge != self.edge {
            let turned = edge.vertical() != self.edge.vertical();
            self.edge = edge;
            (self.drag, self.anchor) = (None, None);
            self.recentre.snap(0.0);
            self.layout(!turned);
        }
    }

    pub fn vertical(&self) -> bool {
        self.edge.vertical()
    }

    pub fn paint(&mut self, ctx: &ID2D1DeviceContext, clock: (f32, f32), zoom: f32, marks: &[(Part, f32)]) {
        let v = self.edge.vertical();
        let (cx, top) = if v { (clock.1, clock.0 - BAR_H * zoom / 2.0) } else { (clock.0, clock.1 - BAR_H * zoom / 2.0) };
        self.painted = self.shift(false);
        let cx = cx + self.painted * zoom;
        self.view = (cx, top, zoom);
        if !self.ensure_painter(ctx) {
            return;
        }
        let (l, r) = self.scene.extents(false);
        let spots = self.scene.place(false);
        let Ok(brush) = (unsafe { ctx.CreateSolidColorBrush(&TINT, None) }) else { return };
        let (top_y, bottom_y) = self.styles.look.body();
        let body = self.to_view(D2D_RECT_F { left: l, top: top_y, right: r, bottom: bottom_y }, 0.0);
        let radius = self.styles.look.radius * zoom;
        self.glass = Some((body, radius));
        if !self.frosted {
            unsafe {
                brush.SetColor(&D2D1_COLOR_F { a: self.config.glass, ..TINT });
                ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: body, radiusX: radius, radiusY: radius }, &brush);
            }
        }
        let float = self.drag.as_ref().map(|d| (d.item, self.float_dx(d, &spots), d.lift.get()));
        let keys = float.map(|(w, ..)| self.keys(w)).unwrap_or_default();
        let Some((_, painter)) = &mut self.painter else { return };
        painter.accent = accent(self.config.accent);
        painter.accent2 = self.config.accent2.map(accent);
        let (time, seconds, date) = &self.clock;
        let model = Model {
            edge: self.edge,
            styles: &self.styles,
            live: &self.live,
            gauges: self
                .live
                .metrics
                .iter()
                .zip(self.styles.metrics)
                .map(|(v, m)| m.zip(*v).map_or(0.0, |(m, v)| m.level(v)))
                .collect::<Vec<_>>()
                .try_into()
                .unwrap_or([0.0; 3]),
            timer_run: 0.0,
            pulse: 0.0,
            scroll: 0.0,
            origin: cx,
            zoom,
            top,
            only: None,
            bar: (l, r),
            hover: &self.still,
            press: &self.still,
            rise: &self.still,
            looks: &self.looks,
            drag: None,
            float: float.map(|(_, dx, lift)| (keys.as_slice(), dx, lift)),
            media: Some(&self.media),
            art: None,
            tint: None,
            progress: self.styles.music_progress.then_some(0.35),
            pause: 0.0,
            time,
            seconds,
            date,
            volume: 0.6,
            controls_on: 0.0,
            muted: false,
            device: crate::sys::i18n::t("Haut-parleurs"),
            trash_full: self.trash_full,
            tilts: &self.tilts,
            folder_icons: &self.folder_icons,
            trash_icons: self.trash_icons.as_ref(),
            open_folder: None,
            trash_drop: false,
            start_image: self.start_pic.as_ref().map(|(.., icon)| icon),
        };
        painter.paint(ctx, &self.scene, &spots, &model);
        for &(part, a) in marks {
            if a < 0.002 {
                continue;
            }
            let Some(mut r) = self.rect_of(part, &spots) else { continue };
            if let Some((held, dx, lift)) = float
                && part == Part::of(held)
            {
                let (ix, iy) = paint::inward(self.edge);
                let up = 4.0 * lift * if v { ix } else { iy };
                (r.left, r.right) = (r.left + dx, r.right + dx);
                (r.top, r.bottom) = (r.top + up, r.bottom + up);
            }
            let r = self.to_view(r, 3.0);
            let radius = 15.0 * zoom;
            let c = accent(self.config.accent);
            unsafe {
                brush.SetColor(&D2D1_COLOR_F { a, ..c });
                ctx.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius },
                    &brush,
                    2.0,
                    None::<&ID2D1StrokeStyle>,
                );
            }
        }
    }

    fn ensure_painter(&mut self, ctx: &ID2D1DeviceContext) -> bool {
        let Some(factory) = (unsafe { ctx.GetFactory() }).ok().and_then(|f| f.cast::<ID2D1Factory1>().ok()) else { return false };
        let id = factory.as_raw() as usize;
        if self.painter.as_ref().is_none_or(|(f, _)| *f != id) {
            self.painter = Painter::new(factory).ok().map(|p| (id, p));
        }
        self.painter.is_some()
    }
}
