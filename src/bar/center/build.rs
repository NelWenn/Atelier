//! The centre as a flat list of shapes, texts and icons with their controls: built per frame, drawn and hit-tested alike.

use std::borrow::Cow;
use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};

use super::model::{Active, Look};
use super::{Center, Ctl, Feed, Tog};
use crate::bar::paint::fill_in;
use crate::sys::Icon;
use crate::sys::i18n::t;

pub(in crate::bar) enum Prim {
    Card { r: D2D_RECT_F, radius: f32, fill: D2D1_COLOR_F, line: D2D1_COLOR_F, glow: f32 },
    Text { r: D2D_RECT_F, s: Cow<'static, str>, font: Font, color: D2D1_COLOR_F, align: Align, wrap: bool },
    Icon { d: &'static str, x: f32, y: f32, size: f32, color: D2D1_COLOR_F, filled: bool },
    Track { r: D2D_RECT_F, v: f32, thick: bool, vertical: bool, alpha: f32 },
    Art { r: D2D_RECT_F, radius: f32, alpha: f32 },
    Ring { x: f32, y: f32, radius: f32, width: f32, v: f32, alpha: f32 },
    Switch { r: D2D_RECT_F, on: f32, alpha: f32 },
    Image { r: D2D_RECT_F, icon: Rc<Icon>, key: Rc<str>, alpha: f32 },
    Dashed { r: D2D_RECT_F, radius: f32 },
    Clip(Option<D2D_RECT_F>),
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::bar) enum Font {
    Title,
    Body,
    Menu,
    Head,
    Section,
    Big,
    Field,
    Huge,
    Query,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::bar) enum Align {
    Lead,
    Center,
    Trail,
}

// `C`: the controls of the panel it belongs to.
pub(in crate::bar) struct Item<C = Ctl> {
    pub prim: Prim,
    pub ctl: Option<C>,
    pub group: u8,
}

pub(in crate::bar) const WHITE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 1.0);
pub(in crate::bar) const SUB: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.62);
pub(in crate::bar) const DIM: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.45);
pub(in crate::bar) const NONE: D2D1_COLOR_F = rgba(0.0, 0.0, 0.0, 0.0);
pub(in crate::bar) const RED: D2D1_COLOR_F = rgba(1.0, 0.56, 0.56, 1.0);
pub(in crate::bar) const LINE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.08);
pub(in crate::bar) const ISLAND: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.065);
pub(in crate::bar) const ISLAND_LINE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.085);
pub(in crate::bar) const KNOB_OFF: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.12);
pub(in crate::bar) const BUTTON: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.08);
pub(in crate::bar) const SHADE: D2D1_COLOR_F = rgba(0.0, 0.0, 0.0, 0.2);
pub(in crate::bar) const DARK: D2D1_COLOR_F = rgba(0.063, 0.082, 0.129, 1.0);

pub(in crate::bar) const fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

pub(in crate::bar) fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub(in crate::bar) fn mix(a: D2D1_COLOR_F, b: D2D1_COLOR_F, k: f32) -> D2D1_COLOR_F {
    let k = k.clamp(0.0, 1.0);
    rgba(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k, a.a + (b.a - a.a) * k)
}

pub(in crate::bar) fn faded(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * a, ..c }
}

pub(in crate::bar) mod icon {
    pub const WIFI: &str = "M2.8 9.2a13.2 13.2 0 0 1 18.4 0M5.9 12.5a8.6 8.6 0 0 1 12.2 0M9 15.8a4.2 4.2 0 0 1 6 0M12 19.4h.01";
    pub const BLUETOOTH: &str = "M7 7.5l10 9-5 4.5V3l5 4.5-10 9";
    pub const PLANE: &str =
        "M12 3c.8 0 1.5.7 1.5 1.5V9l7 4v2l-7-2v4.5l2 1.5v1.5l-3.5-1-3.5 1V19l2-1.5V13l-7 2v-2l7-4V4.5C10.5 3.7 11.2 3 12 3z";
    pub const HOTSPOT: &str =
        "M12 12h.01M8.5 15.5a5 5 0 0 1 0-7M15.5 8.5a5 5 0 0 1 0 7M5.6 18.4a9 9 0 0 1 0-12.8M18.4 5.6a9 9 0 0 1 0 12.8";
    pub const FOCUS: &str = "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17zM12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM12 12h.01";
    pub const MOON: &str = "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z";
    pub const LEAF: &str = "M5 19c0-8 5-13 14-14c0 9-5 14-13 14zM5 19l7-7";
    pub const PERSON: &str = "M12 4.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3zM5 9l7 1.5L19 9M12 10.5V15M9 20l3-5 3 5";
    pub const CAST: &str =
        "M3.5 8V6.5a1 1 0 0 1 1-1h15a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H14M3.5 18.5h.01M3.5 15a3.5 3.5 0 0 1 3.5 3.5M3.5 11.5a7 7 0 0 1 7 7";
    pub const PENCIL: &str = "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4";
    pub const SUN: &str = "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4";
    pub const SPEAKER: &str = "M4 9.5h3l4.5-3.5v12L7 14.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11";
    pub const RIGHT: &str = "M10 7l5 5-5 5";
    pub const DOWN: &str = "M7 10l5 5 5-5";
    pub const LEFT: &str = "M14 7l-5 5 5 5";
    pub const UP: &str = "M7 14l5-5 5 5";
    pub const LOCK: &str = "M6.5 11h11v9h-11zM8.5 11V8a3.5 3.5 0 0 1 7 0v3";
    pub const PADLOCK: &str = "M7.5 11.5h9v7h-9zM9.5 11.5V9a2.5 2.5 0 0 1 5 0v2.5";
    pub const GEAR: &str = "M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6zM12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8";
    pub const POWER: &str = "M12 3.5v8M7.5 6.5a7 7 0 1 0 9 0";
    pub const RESTART: &str = "M5 12a7 7 0 1 0 2.1-5M5 4.5V8h3.5";
    pub const ACTIVITY: &str = "M3 12.5h3.6l2.4-6 5 12 2.4-6H21";
    pub const MORE: &str = "M6 12h.01M12 12h.01M18 12h.01";
    pub const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
    pub const GLOBE: &str = "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17zM3.5 12h17M12 3.5c2.5 2.6 3.5 5.4 3.5 8.5s-1 5.9-3.5 8.5c-2.5-2.6-3.5-5.4-3.5-8.5s1-5.9 3.5-8.5z";
    pub const LAPTOP: &str = "M5 6.5h14v9H5zM3 18.5h18";
    pub const MIXER: &str = "M4 7h9M18 7h2M4 17h2M11 17h9M16 5a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM8 15a2 2 0 1 0 0 4a2 2 0 1 0 0-4z";
    pub const BATTERY: &str = "M3.5 8h15v8h-15zM20.5 10.5v3";
    pub const PLAY: &str = "M7.5 4.9v14.2a1 1 0 0 0 1.52.85l11.2-7.1a1 1 0 0 0 0-1.7L9.02 4.05A1 1 0 0 0 7.5 4.9z";
    pub const PAUSE: &str = "M6.6 4.5h3a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-13a1 1 0 0 1 1-1zM14.4 4.5h3a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-13a1 1 0 0 1 1-1z";
    pub const PREV: &str = "M11.4 6.3v11.4a.8.8 0 0 1-1.25.66L2.7 12.66a.8.8 0 0 1 0-1.32l7.45-5.7a.8.8 0 0 1 1.25.66zM21.4 6.3v11.4a.8.8 0 0 1-1.25.66l-7.45-5.7a.8.8 0 0 1 0-1.32l7.45-5.7a.8.8 0 0 1 1.25.66z";
    pub const NEXT: &str = "M12.6 6.3v11.4a.8.8 0 0 0 1.25.66l7.45-5.7a.8.8 0 0 0 0-1.32l-7.45-5.7a.8.8 0 0 0-1.25.66zM2.6 6.3v11.4a.8.8 0 0 0 1.25.66l7.45-5.7a.8.8 0 0 0 0-1.32L3.85 5.64a.8.8 0 0 0-1.25.66z";
}

impl Tog {
    pub fn icon(self) -> &'static str {
        match self {
            Tog::Wifi => icon::WIFI,
            Tog::Bluetooth => icon::BLUETOOTH,
            Tog::Airplane => icon::PLANE,
            Tog::Hotspot => icon::HOTSPOT,
            Tog::Focus => icon::FOCUS,
            Tog::Night => icon::MOON,
            Tog::Energy => icon::LEAF,
            Tog::Access => icon::PERSON,
            Tog::Cast => icon::CAST,
            Tog::Edit => icon::PENCIL,
        }
    }

    // The chevron that opens more: networks for Wi-Fi, Windows' Bluetooth page.
    pub fn more(self) -> bool {
        matches!(self, Tog::Wifi | Tog::Bluetooth)
    }
}

// What a toggle says under its name.
pub(in crate::bar) fn status(tog: Tog, c: &Center, f: &Feed) -> Option<Cow<'static, str>> {
    let st = &c.state;
    let word = |on: bool| Cow::Borrowed(t(if on { "Activé" } else { "Désactivé" }));
    // Still being read: an empty line keeps the name where it will stay.
    let later = Some(Cow::Borrowed(""));
    match tog {
        Tog::Wifi => match st.wifi {
            None => later,
            Some(false) => Some(word(false)),
            Some(true) => Some(st.ssid().map_or(Cow::Borrowed(t("Non connecté")), |s| Cow::Owned(s.to_owned()))),
        },
        Tog::Bluetooth => match st.bluetooth {
            None => later,
            Some(true) => Some(st.device.clone().map_or(word(true), Cow::Owned)),
            Some(false) => Some(word(false)),
        },
        Tog::Hotspot => Some(st.hotspot.map_or(Cow::Borrowed(""), word)),
        Tog::Focus if f.focus.running => Some(Cow::Owned(fill_in(t("{} min restantes"), &[&minutes(f.focus.left).to_string()]))),
        Tog::Focus => Some(Cow::Borrowed(t("Prête"))),
        Tog::Energy if f.saver => Some(word(true)),
        Tog::Airplane | Tog::Night | Tog::Energy | Tog::Access | Tog::Cast | Tog::Edit => None,
    }
}

pub(in crate::bar) fn minutes(secs: f32) -> u32 {
    (secs / 60.0).ceil() as u32
}

pub(in crate::bar) fn clock(secs: f32) -> String {
    let s = secs.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

pub(in crate::bar) struct Ui<'a> {
    pub out: &'a mut Vec<Item>,
    pub group: u8,
    pub dx: f32,
    pub alpha: f32,
    pub look: Look,
    pub ink: D2D1_COLOR_F,
    measure: &'a dyn Fn(&str, Font) -> f32,
    gap: Option<&'a str>,
    shift: Option<&'a dyn Fn(&str) -> (f32, f32)>,
    slots: &'a mut Vec<(&'static str, D2D_RECT_F)>,
    // The current item's glide, from `shift`.
    off: (f32, f32),
}

// How a build measures text, which item is being dragged, and how far each item glides.
pub(in crate::bar) struct Ways<'a> {
    pub measure: &'a dyn Fn(&str, Font) -> f32,
    pub gap: Option<&'a str>,
    pub shift: Option<&'a dyn Fn(&str) -> (f32, f32)>,
}

impl<'a> Ui<'a> {
    pub fn new(
        out: &'a mut Vec<Item>,
        slots: &'a mut Vec<(&'static str, D2D_RECT_F)>,
        look: Look,
        ink: D2D1_COLOR_F,
        ways: Ways<'a>,
    ) -> Ui<'a> {
        Ui {
            out,
            group: 0,
            dx: 0.0,
            alpha: 1.0,
            look,
            ink,
            measure: ways.measure,
            gap: ways.gap,
            shift: ways.shift,
            slots,
            off: (0.0, 0.0),
        }
    }
}

impl Ui<'_> {
    // What is fading out is no longer clickable.
    fn push(&mut self, prim: Prim, ctl: Option<Ctl>) {
        let ctl = ctl.filter(|_| self.alpha > 0.4);
        self.out.push(Item { prim, ctl, group: self.group });
    }

    fn at(&self, r: D2D_RECT_F) -> D2D_RECT_F {
        let (x, y) = (self.dx + self.off.0, self.off.1);
        D2D_RECT_F { left: r.left + x, right: r.right + x, top: r.top + y, bottom: r.bottom + y }
    }

    // One item or footer element: recorded for the settings, glided by `shift`, an empty dashed slot while dragged.
    pub fn item(&mut self, key: &'static str, r: D2D_RECT_F, radius: f32, draw: impl FnOnce(&mut Self)) {
        let at = self.at(r);
        self.slots.push((key, at));
        if self.gap == Some(key) {
            self.out.push(Item { prim: Prim::Dashed { r: at, radius }, ctl: None, group: self.group });
            return;
        }
        self.off = self.shift.map_or((0.0, 0.0), |s| s(key));
        draw(self);
        self.off = (0.0, 0.0);
    }

    // How an active toggle reads: its glow, how white it turns, and the ink on top.
    pub fn tone(&self, on: f32) -> (f32, f32, D2D1_COLOR_F) {
        match self.look.active {
            Active::Accent => (on, 0.0, mix(WHITE, self.ink, on)),
            Active::Soft => (on * 0.45, 0.0, WHITE),
            Active::White => (0.0, on, mix(WHITE, DARK, on)),
        }
    }

    pub fn next(&mut self) {
        self.group = self.group.saturating_add(1);
    }

    pub fn card(&mut self, r: D2D_RECT_F, radius: f32, fill: D2D1_COLOR_F, line: D2D1_COLOR_F, glow: f32, ctl: Option<Ctl>) {
        let a = self.alpha;
        self.push(Prim::Card { r: self.at(r), radius, fill: faded(fill, a), line: faded(line, a), glow: glow * a }, ctl);
    }

    pub fn hit(&mut self, r: D2D_RECT_F, ctl: Ctl) {
        self.card(r, 8.0, NONE, NONE, 0.0, Some(ctl));
    }

    pub fn text(&mut self, r: D2D_RECT_F, s: impl Into<Cow<'static, str>>, font: Font, color: D2D1_COLOR_F, align: Align) {
        let a = self.alpha;
        self.push(Prim::Text { r: self.at(r), s: s.into(), font, color: faded(color, a), align, wrap: false }, None);
    }

    pub fn wrap(&mut self, r: D2D_RECT_F, s: impl Into<Cow<'static, str>>, font: Font, color: D2D1_COLOR_F, align: Align) {
        let a = self.alpha;
        self.push(Prim::Text { r: self.at(r), s: s.into(), font, color: faded(color, a), align, wrap: true }, None);
    }

    pub fn width(&self, s: &str, font: Font) -> f32 {
        (self.measure)(s, font)
    }

    pub fn icon(&mut self, d: &'static str, x: f32, y: f32, size: f32, color: D2D1_COLOR_F) {
        let (a, r) = (self.alpha, self.at(rect(x, y, size, size)));
        self.push(Prim::Icon { d, x: r.left, y: r.top, size, color: faded(color, a), filled: false }, None);
    }

    pub fn solid(&mut self, d: &'static str, x: f32, y: f32, size: f32, color: D2D1_COLOR_F) {
        let (a, r) = (self.alpha, self.at(rect(x, y, size, size)));
        self.push(Prim::Icon { d, x: r.left, y: r.top, size, color: faded(color, a), filled: true }, None);
    }

    pub fn track(&mut self, r: D2D_RECT_F, v: f32, thick: bool, vertical: bool, ctl: Ctl) {
        let a = self.alpha;
        self.push(Prim::Track { r: self.at(r), v, thick, vertical, alpha: a }, Some(ctl));
    }

    pub fn art(&mut self, r: D2D_RECT_F, radius: f32, ctl: Option<Ctl>) {
        let a = self.alpha;
        self.push(Prim::Art { r: self.at(r), radius, alpha: a }, ctl);
    }

    pub fn ring(&mut self, x: f32, y: f32, radius: f32, width: f32, v: f32) {
        let (a, r) = (self.alpha, self.at(rect(x, y, 0.0, 0.0)));
        self.push(Prim::Ring { x: r.left, y: r.top, radius, width, v, alpha: a }, None);
    }

    pub fn switch(&mut self, r: D2D_RECT_F, on: f32, ctl: Ctl) {
        let a = self.alpha;
        self.push(Prim::Switch { r: self.at(r), on, alpha: a }, Some(ctl));
    }

    pub fn image(&mut self, r: D2D_RECT_F, icon: &Rc<Icon>, key: &Rc<str>) {
        let a = self.alpha;
        self.push(Prim::Image { r: self.at(r), icon: icon.clone(), key: key.clone(), alpha: a }, None);
    }

    pub fn clip(&mut self, r: Option<D2D_RECT_F>) {
        let r = r.map(|r| self.at(r));
        self.push(Prim::Clip(r), None);
    }

    // A round button: glass, turning to the chosen active look as it turns on.
    pub fn bubble(&mut self, x: f32, y: f32, size: f32, d: &'static str, on: f32, ctl: Option<Ctl>) {
        let (glow, white, ink) = self.tone(on);
        self.card(rect(x, y, size, size), size / 2.0, mix(KNOB_OFF, WHITE, white), NONE, glow, ctl);
        let s = (size * 0.5).round().clamp(14.0, 22.0);
        self.icon(d, x + ((size - s) / 2.0).round(), y + ((size - s) / 2.0).round(), s, ink);
    }

    pub fn chevron(&mut self, x: f32, y: f32, d: &'static str, color: D2D1_COLOR_F, ctl: Option<Ctl>) {
        if let Some(c) = ctl {
            self.card(rect(x, y, 28.0, 28.0), 14.0, NONE, NONE, 0.0, Some(c));
        }
        self.icon(d, x + 7.0, y + 7.0, 14.0, color);
    }

    pub fn line(&mut self, x: f32, y: f32, w: f32) {
        self.card(rect(x, y, w, 1.0), 0.0, LINE, NONE, 0.0, None);
    }
}

// The Wi-Fi page that slides over the main content (islands and fluent).
pub(in crate::bar) fn wifi_page(ui: &mut Ui, c: &Center, area: D2D_RECT_F) {
    let (x, w) = (area.left, area.right - area.left);
    let mut y = area.top;
    let on = c.on(Tog::Wifi);
    ui.bubble(x, y + 6.0, 28.0, icon::LEFT, 0.0, Some(Ctl::Back));
    ui.text(rect(x + 38.0, y, w - 100.0, 40.0), "Wi-Fi", Font::Head, WHITE, Align::Lead);
    ui.switch(rect(x + w - 44.0, y + 9.0, 40.0, 22.0), on, Ctl::Radio);
    y += 44.0;
    ui.line(x, y, w);
    y += 8.0;
    let nets = &c.state.networks;
    if let Some(cur) = nets.iter().find(|n| n.connected) {
        ui.card(rect(x, y, w, 56.0), 14.0, ISLAND, ISLAND_LINE, 0.0, None);
        ui.bubble(x + 10.0, y + 11.0, 34.0, icon::WIFI, 1.0, None);
        ui.text(rect(x + 54.0, y + 9.0, w - 170.0, 19.0), cur.ssid.clone(), Font::Title, WHITE, Align::Lead);
        let what = if cur.secure { "Connecté, sécurisé" } else { "Connecté" };
        ui.text(rect(x + 54.0, y + 28.0, w - 170.0, 18.0), t(what), Font::Body, SUB, Align::Lead);
        let b = rect(x + w - 112.0, y + 14.0, 102.0, 28.0);
        ui.card(b, 14.0, BUTTON, ISLAND_LINE, 0.0, Some(Ctl::Disconnect));
        ui.text(b, t("Déconnecter"), Font::Body, WHITE, Align::Center);
        y += 64.0;
    }
    let caption = if c.state.scanning { "Recherche des réseaux…" } else { "Réseaux disponibles" };
    ui.text(rect(x + 4.0, y, w - 40.0, 24.0), t(caption), Font::Body, SUB, Align::Lead);
    ui.chevron(x + w - 30.0, y - 2.0, icon::RESTART, SUB, Some(Ctl::Rescan));
    y += 26.0;
    let bottom = area.bottom - 40.0;
    for (i, n) in nets.iter().enumerate().filter(|(_, n)| !n.connected) {
        if y + 40.0 > bottom {
            break;
        }
        let r = rect(x, y, w, 40.0);
        ui.card(r, 10.0, NONE, NONE, 0.0, Some(Ctl::Net(i as u8)));
        ui.icon(icon::WIFI, x + 10.0, y + 11.0, 18.0, faded(WHITE, 0.45 + 0.55 * n.signal as f32 / 100.0));
        ui.text(rect(x + 38.0, y, w - 80.0, 40.0), n.ssid.clone(), Font::Menu, WHITE, Align::Lead);
        if n.secure {
            ui.icon(icon::PADLOCK, x + w - 28.0, y + 12.0, 16.0, DIM);
        }
        y += 40.0;
    }
    let more = rect(x, area.bottom - 36.0, w, 36.0);
    ui.card(more, 10.0, NONE, NONE, 0.0, Some(Ctl::WifiSettings));
    ui.text(rect(x + 10.0, more.top, w - 40.0, 36.0), t("Plus de paramètres Wi-Fi"), Font::Body, faded(WHITE, 0.8), Align::Lead);
    ui.icon(icon::RIGHT, x + w - 24.0, more.top + 11.0, 14.0, SUB);
}

// Sleep, restart, shut down: a card over the panel, above the power button.
pub(in crate::bar) fn power_card(ui: &mut Ui, c: &Center, button: D2D_RECT_F) {
    let k = c.power.get();
    if k < 0.01 {
        return;
    }
    let (w, h) = (196.0, 3.0 * 40.0 + 12.0);
    let x = (button.right - w).max(8.0);
    let y = button.top - 8.0 - h + (1.0 - k) * 8.0;
    let saved = ui.alpha;
    ui.alpha *= k;
    ui.card(rect(x, y, w, h), 16.0, rgba(0.13, 0.12, 0.16, 0.98), rgba(1.0, 1.0, 1.0, 0.14), 0.0, None);
    let rows = [
        (Ctl::Sleep, icon::MOON, "Mettre en veille", WHITE),
        (Ctl::Restart, icon::RESTART, "Redémarrer", WHITE),
        (Ctl::ShutDown, icon::POWER, "Arrêter", RED),
    ];
    for (i, (ctl, d, label, color)) in rows.into_iter().enumerate() {
        let r = rect(x + 6.0, y + 6.0 + i as f32 * 40.0, w - 12.0, 40.0);
        ui.card(r, 10.0, NONE, NONE, 0.0, Some(ctl));
        ui.icon(d, r.left + 12.0, r.top + 11.0, 18.0, color);
        ui.text(rect(r.left + 42.0, r.top, r.right - r.left - 48.0, 40.0), t(label), Font::Menu, color, Align::Lead);
    }
    ui.alpha = saved;
}

// The background apps' icons in `area`, cell by cell; the last cell opens them all when they do not fit.
// Without any (no host, or none yet), Windows' own overflow button.
pub(in crate::bar) fn tray_icons(ui: &mut Ui, f: &Feed, area: D2D_RECT_F, cell: f32, tiles: bool) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let cols = ((w + 4.0) / (cell + 4.0)).floor().max(1.0) as usize;
    let rows = ((h + 4.0) / (cell + 4.0)).floor().max(1.0) as usize;
    let room = cols * rows;
    let shown = if f.tray.len() > room { room - 1 } else { f.tray.len() };
    let slot = |i: usize| {
        let (c, r) = (i % cols, i / cols);
        // A single row sits at the right end, as the bar's own islands do.
        let x =
            if rows == 1 { area.right - (shown.max(1) + usize::from(f.tray.len() > shown)) as f32 * (cell + 4.0) + 4.0 } else { area.left };
        rect(x + c as f32 * (cell + 4.0), area.top + r as f32 * (cell + 4.0), cell, cell)
    };
    let fill = if tiles { BUTTON } else { NONE };
    for (i, t) in f.tray.iter().take(shown).enumerate() {
        let r = slot(i);
        ui.card(r, cell * 0.28, fill, if tiles { ISLAND_LINE } else { NONE }, 0.0, Some(Ctl::Tray(i as u8)));
        if let Some(icon) = &t.icon {
            let s = (cell * 0.55).round();
            ui.image(rect(r.left + (cell - s) / 2.0, r.top + (cell - s) / 2.0, s, s), icon, &t.key);
        }
    }
    if shown < f.tray.len() || f.tray.is_empty() {
        let r = slot(shown);
        ui.card(r, cell * 0.28, BUTTON, NONE, 0.0, Some(Ctl::Overflow));
        let s = (cell * 0.55).round();
        ui.icon(icon::MORE, r.left + (cell - s) / 2.0, r.top + (cell - s) / 2.0, s, WHITE);
    }
}
