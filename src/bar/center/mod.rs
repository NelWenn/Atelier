//! Atelier's control centre: one state drawn three ways (islands, fluent, strip), opened from the Contrôles island.

mod build;
mod fluent;
mod input;
mod islands;
mod model;
mod parts;
// Called by the settings' live preview.
mod preview;
mod strip;

pub(in crate::bar) use build::{
    Align, BUTTON, DARK, DIM, Font, ISLAND, ISLAND_LINE, Item, LINE, NONE, Prim, SUB, WHITE, faded, icon, mix, rect, rgba,
};
pub(in crate::bar) use model::{Entry, Foot, Kind, Look, Place, Size, TOGS, Tog};
// For the settings' panel editor.
pub(in crate::bar) use preview::on_glass;
pub use preview::{paint_panel, paint_tile, panel_glass, panel_items};

use super::*;
use crate::sys::power;
use crate::sys::quick::{self, Quick, State};
use crate::sys::status::Battery;
use crate::sys::tray::TrayIcon;
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::bar) enum Mode {
    Islands,
    Fluent,
    Strip,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::bar) enum Ctl {
    Toggle(Tog),
    More(Tog),
    Bright,
    Volume,
    Output,
    Prev,
    Play,
    Next,
    Player,
    Overflow,
    Argus,
    Settings,
    Lock,
    Power,
    Sleep,
    Restart,
    ShutDown,
    Back,
    Radio,
    Net(u8),
    Disconnect,
    WifiSettings,
    Rescan,
    Head(u8),
    Pause,
    Extend,
    Mixer,
    Sound,
    Tray(u8),
}

// What the centre shows from the bar's own state, gathered for one build.
pub(in crate::bar) struct Feed<'a> {
    pub volume: f32,
    pub muted: bool,
    pub device: &'a str,
    pub media: Option<&'a NowPlaying>,
    pub progress: f32,
    pub focus: Pomo,
    pub end: String,
    pub battery: Option<Battery>,
    pub left: Option<u32>,
    pub saver: bool,
    pub tray: &'a [TrayIcon],
    pub ink: D2D1_COLOR_F,
    pub brightness: Option<f32>,
    pub span: f32,
    pub room: (f32, f32),
    pub vertical: bool,
}

pub(in crate::bar) struct Center {
    pub mode: Mode,
    pub entries: Vec<Entry>,
    pub footer: Vec<Foot>,
    pub look: Look,
    pub state: State,
    pub open: Value,
    pub ons: [Value; 10],
    pub page: Value,
    pub expand: [Value; 5],
    pub power: Value,
    pub hover: Option<Ctl>,
    pub glow: Vec<(Ctl, Value)>,
    pub pressed: Option<Ctl>,
    pub drag: Option<Ctl>,
    pub bright: Option<f32>,
    pub items: Vec<Item>,
    // Where each shown toggle and block sits, by its settings key.
    pub slots: Vec<(&'static str, D2D_RECT_F)>,
    pub size: (f32, f32),
    pub tracking: bool,
    pub left: Option<u32>,
    pub saver: bool,
}

const REVEAL: Spring = Spring { response: 0.46, damping: 0.86 };
const PAGE: Spring = Spring { response: 0.38, damping: 0.88 };
const POP: Spring = Spring { response: 0.28, damping: 0.84 };

impl Center {
    fn new(config: &Config) -> Center {
        let mode = mode_of(config);
        let mut open = Value::new(0.0, REVEAL);
        open.set(1.0);
        let (left, saver) = power::battery_left();
        Center {
            mode,
            entries: model::entries(config),
            footer: model::footer(config),
            look: model::look(config),
            state: State { brightness: None, ..Default::default() },
            open,
            ons: [Value::new(0.0, Spring::FADE); 10],
            page: Value::new(0.0, PAGE),
            expand: [Value::new(0.0, Spring::LAYOUT); 5],
            power: Value::new(0.0, POP),
            hover: None,
            glow: Vec::new(),
            pressed: None,
            drag: None,
            bright: None,
            items: Vec::new(),
            slots: Vec::new(),
            size: (0.0, 0.0),
            tracking: false,
            left,
            saver,
        }
    }

    pub fn on(&self, tog: Tog) -> f32 {
        self.ons[tog.index()].get()
    }

    // Each toggle's state, eased in as it changes.
    fn sync(&mut self, focus: bool, snap: bool) {
        for tog in TOGS {
            let on = match tog {
                Tog::Wifi => self.state.wifi == Some(true),
                Tog::Bluetooth => self.state.bluetooth == Some(true),
                Tog::Hotspot => self.state.hotspot == Some(true),
                Tog::Focus => focus,
                Tog::Energy => self.saver,
                Tog::Airplane | Tog::Night | Tog::Access | Tog::Cast | Tog::Edit => false,
            };
            let v = &mut self.ons[tog.index()];
            if snap { v.snap(f32::from(on)) } else { v.set(f32::from(on)) }
        }
    }

    fn step(&mut self, dt: f32) -> bool {
        let mut moving = self.open.step(dt) | self.page.step(dt) | self.power.step(dt);
        for v in self.ons.iter_mut().chain(self.expand.iter_mut()) {
            moving |= v.step(dt);
        }
        for (_, v) in &mut self.glow {
            moving |= v.step(dt);
        }
        self.glow.retain(|(_, v)| v.moving() || v.target() != 0.0);
        moving
    }

    fn hit(&self, x: f32, y: f32) -> Option<Ctl> {
        self.items.iter().rev().find_map(|it| {
            let r = match &it.prim {
                Prim::Card { r, .. } | Prim::Art { r, .. } => *r,
                Prim::Track { r, .. } | Prim::Switch { r, .. } => {
                    let grow = ((28.0 - (r.bottom - r.top)) / 2.0).max(0.0);
                    D2D_RECT_F { top: r.top - grow, bottom: r.bottom + grow, ..*r }
                }
                _ => return None,
            };
            it.ctl.filter(|_| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        })
    }

    fn rect_of(&self, ctl: Ctl) -> Option<D2D_RECT_F> {
        self.items.iter().find_map(|it| match it.prim {
            Prim::Card { r, .. } if it.ctl == Some(ctl) => Some(r),
            _ => None,
        })
    }

    fn track(&self, ctl: Ctl) -> Option<(D2D_RECT_F, bool, bool)> {
        self.items.iter().find_map(|it| match it.prim {
            Prim::Track { r, thick, vertical, .. } if it.ctl == Some(ctl) => Some((r, thick, vertical)),
            _ => None,
        })
    }

    fn set_hover(&mut self, hover: Option<Ctl>) -> bool {
        if hover == self.hover {
            return false;
        }
        for (ctl, v) in &mut self.glow {
            v.set(if Some(*ctl) == hover { 1.0 } else { 0.0 });
        }
        if let Some(h) = hover
            && !self.glow.iter().any(|(c, _)| *c == h)
        {
            let mut v = Value::new(0.0, Spring::HOVER);
            v.set(1.0);
            self.glow.push((h, v));
        }
        self.hover = hover;
        true
    }

    fn build(&mut self, f: &Feed, ways: build::Ways) {
        let (mut items, mut slots) = (std::mem::take(&mut self.items), std::mem::take(&mut self.slots));
        items.clear();
        slots.clear();
        let mut ui = build::Ui::new(&mut items, &mut slots, self.look, f.ink, ways);
        self.size = match self.mode {
            Mode::Islands => islands::islands(&mut ui, self, f),
            Mode::Fluent => fluent::fluent(&mut ui, self, f),
            Mode::Strip => strip::strip(&mut ui, self, f),
        };
        (self.items, self.slots) = (items, slots);
    }
}

impl Bar {
    pub(in crate::bar) fn open_center(&mut self) {
        self.hide_tip();
        self.close_menu();
        self.close_peek();
        self.close_start();
        let mut c = Center::new(&self.config);
        c.state.brightness = quick::last_brightness();
        c.sync(self.pomodoro.running(), true);
        self.center = Some(c);
        self.quick = Some(Quick::start(Box::new(|| post(WM_QUICK))));
        self.center_on.set(1.0);
        self.draw_center();
        self.kick();
        self.arm_tick();
    }

    pub(in crate::bar) fn close_center(&mut self) {
        let Some(c) = self.center.take() else { return };
        if c.drag.is_some() {
            unsafe { _ = ReleaseCapture() };
        }
        self.quick = None;
        self.want_tip(None);
        self.center_win.hide();
        self.center_on.set(0.0);
        self.kick();
        self.arm_tick();
        self.update_shown(true);
    }

    pub(in crate::bar) fn on_quick(&mut self) {
        let (Some(c), Some(q)) = (&mut self.center, &self.quick) else { return };
        if let Some(s) = q.state() {
            c.state = s.clone();
        }
        c.sync(self.pomodoro.running(), false);
        self.kick();
        self.draw_center();
    }

    // Live readings while open: the focus countdown, the battery, the song's progress.
    pub(in crate::bar) fn tick_center(&mut self) {
        let Some(c) = &mut self.center else { return };
        (c.left, c.saver) = power::battery_left();
        c.sync(self.pomodoro.running(), false);
        self.draw_center();
    }

    pub(in crate::bar) fn center_ticks(&self) -> bool {
        self.center.is_some() && (self.pomodoro.running() || self.music().is_some_and(|n| n.playing))
    }

    pub(in crate::bar) fn step_center(&mut self, dt: f32) -> bool {
        let moving = self.center.as_mut().is_some_and(|c| c.step(dt));
        if moving {
            self.draw_center();
        }
        moving
    }

    pub(in crate::bar) fn draw_center(&mut self) {
        if self.center.is_none() {
            return;
        }
        let (s, edge, vertical) = (self.scale(), self.place.edge, self.vertical());
        let (l, r) = self.scene.extents(false);
        let zoom = self.view().zoom;
        let m = &self.place.monitor;
        let room = ((m.right - m.left) as f32 / s - 16.0, (m.bottom - m.top) as f32 / s - 16.0);
        let ink = on_accent(self.painter.accent, self.painter.accent2);
        let media = music(&self.now, &self.config);
        let progress =
            media.and_then(|n| n.timeline.map(|t| (t.position_at(Instant::now(), n.playing) / t.duration.max(1.0)) as f32)).unwrap_or(0.0);
        let focus = self.pomodoro.view(&self.styles);
        let end = ends_at(focus.left, self.styles.h12);
        let battery = status::battery();
        let Some(c) = self.center.as_mut() else { return };
        let feed = Feed {
            volume: self.shown_volume.get(),
            muted: self.muted,
            device: &self.device_name,
            media,
            progress,
            focus,
            end,
            battery,
            left: c.left,
            saver: c.saver,
            tray: &self.tray_icons,
            ink,
            brightness: c.bright.or(c.state.brightness),
            span: (r - l) * zoom,
            room,
            vertical,
        };
        let painter = &mut self.painter;
        let measure = |text: &str, font: Font| painter.measure_center(text, font);
        let before = c.size;
        c.build(&feed, build::Ways { measure: &measure, gap: None, shift: None });
        let (w, h) = c.size;
        // The chosen size, then smaller if the screen asks for it: scaled down, never cut.
        let (look, mode) = (c.look, c.mode);
        let k = look.scale.min(room.0 / w.max(1.0)).min(room.1 / h.max(1.0));
        if !self.center_win.shown || before != c.size {
            let v = self.view_at(0.0);
            let island = self.hit_center(Hit::ControlCenter);
            let (along, grows) = match look.place {
                Place::Island => (island, true),
                Place::Bar => ((l + r) / 2.0, false),
                // The bar's far end, where Windows keeps its clock: the screen's corner there.
                Place::Corner => (1.0e6, false),
            };
            let along = if mode == Mode::Strip && look.place == Place::Island { (l + r) / 2.0 } else { along };
            let rect = self.popup_rect(along, w * k, h * k);
            let from = ((v.origin + island * v.zoom) * s).round() as i32;
            self.center_win.anchor = grows.then_some(if vertical { self.win.top + from } else { self.win.left + from });
            self.center_win.set_tint(D2D1_COLOR_F { a: look.opacity, ..POPUP_TINT });
            self.center_win.show(rect, look.corner * s * k, s * k, edge);
        }
        let Some(c) = self.center.as_ref() else { return };
        let look = paint::CenterLook {
            open: c.open.get(),
            glow: &c.glow,
            pressed: c.pressed.filter(|p| c.hover == Some(*p)),
            only: None,
            frame: Some((build::rect(0.0, 0.0, w, h), c.look.corner)),
        };
        let art = media.and(self.art.as_ref());
        let painter = &mut self.painter;
        self.center_win.draw(self.place.dpi * k, |ctx| painter.paint_center(ctx, &c.items, &look, art));
    }
}

fn mode_of(config: &Config) -> Mode {
    match config.opt("controls", "center") {
        "fluent" => Mode::Fluent,
        "strip" => Mode::Strip,
        _ => Mode::Islands,
    }
}

pub(in crate::bar) fn on_accent(a: D2D1_COLOR_F, b: Option<D2D1_COLOR_F>) -> D2D1_COLOR_F {
    let b = b.unwrap_or(a);
    let lum = |c: D2D1_COLOR_F| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    if (lum(a) + lum(b)) / 2.0 > 0.55 { build::rgba(0.027, 0.067, 0.122, 1.0) } else { build::WHITE }
}

// "Fin à 17:00": when the focus session ends.
fn ends_at(left: f32, h12: bool) -> String {
    let now = unsafe { GetLocalTime() };
    let mins = (u32::from(now.wHour) * 60 + u32::from(now.wMinute) + (left / 60.0).ceil() as u32) % (24 * 60);
    let (h, m) = (mins / 60, mins % 60);
    if h12 { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}:{m:02}") }
}

pub(in crate::bar) fn battery_text(f: &Feed) -> Option<(String, Cow<'static, str>)> {
    let b = f.battery?;
    let left = match (b.charging, b.ac, f.left) {
        (true, ..) => Cow::Borrowed(t("En charge")),
        (_, true, _) => Cow::Borrowed(t("Sur secteur")),
        (_, _, Some(s)) if s >= 3600 => {
            Cow::Owned(paint::fill_in(t("{} h {} restantes"), &[&(s / 3600).to_string(), &format!("{:02}", s % 3600 / 60)]))
        }
        (_, _, Some(s)) => Cow::Owned(paint::fill_in(t("{} min restantes"), &[&(s / 60).max(1).to_string()])),
        _ => Cow::Borrowed(""),
    };
    Some((paint::percent(b.percent as f32), left))
}
