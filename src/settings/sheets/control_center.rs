//! The control centre's model (its items, their order and sizes, its footer) and its four leaves.

use super::*;
use crate::sys::config::{CC_FOOTER, CC_ITEMS};

// One element of the centre: an item of the panel or a button of its footer, by index.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cc {
    Item(usize),
    Foot(usize),
}

impl Cc {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Cc::Item(k) => CC_ITEMS[k].key,
            Cc::Foot(k) => CC_FOOTER[k].0,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Cc::Item(k) => CC_ITEMS[k].label,
            Cc::Foot(k) => CC_FOOTER[k].1,
        }
    }

    pub(crate) fn about(self) -> &'static str {
        match self {
            Cc::Item(k) => CC_ITEMS[k].about,
            Cc::Foot(k) => CC_FOOTER[k].2,
        }
    }

    pub(crate) fn of(key: &str) -> Option<Cc> {
        let item = CC_ITEMS.iter().position(|i| i.key == key).map(Cc::Item);
        item.or_else(|| CC_FOOTER.iter().position(|f| f.0 == key).map(Cc::Foot))
    }

    pub(crate) fn foot(self) -> bool {
        matches!(self, Cc::Foot(_))
    }

    pub(crate) fn glyph(self) -> &'static str {
        match self.key() {
            "wifi" => "\u{E701}",
            "bluetooth" => "\u{E702}",
            "airplane" => "\u{E709}",
            "hotspot" => "\u{E704}",
            "focus" => "\u{E916}",
            "nightlight" => "\u{E708}",
            "energy" | "battery" => "\u{E83F}",
            "accessibility" => "\u{E776}",
            "cast" => "\u{EC15}",
            "editbar" => "\u{E70F}",
            "brightness" => "\u{E706}",
            "volume" => "\u{E767}",
            "media" => "\u{E8D6}",
            "taskmanager" => "\u{E9D9}",
            "settings" => "\u{E713}",
            "lock" => "\u{E72E}",
            "power" => "\u{E7E8}",
            _ => "\u{E712}",
        }
    }
}

pub(crate) fn all() -> impl Iterator<Item = Cc> {
    (0..CC_ITEMS.len()).map(Cc::Item).chain((0..CC_FOOTER.len()).map(Cc::Foot))
}

// Grid cells (columns, rows) of a size in the islands' 4 columns.
pub(crate) fn cells(size: &str) -> (usize, usize) {
    match size {
        "wide" => (2, 1),
        "large" => (2, 2),
        "tall" => (1, 2),
        "full" => (4, 1),
        _ => (1, 1),
    }
}

pub(crate) fn size_name(k: usize, size: &str) -> &'static str {
    let toggle = CC_ITEMS[k].sizes.contains(&"small");
    match size {
        "small" => "Petite",
        "wide" if toggle => "Moyenne",
        "wide" => "Demi-largeur",
        "large" => "Grande",
        "tall" => "Verticale",
        _ => "Pleine largeur",
    }
}

fn default_size(k: usize) -> &'static str {
    let item = &CC_ITEMS[k];
    let listed =
        dock::defaults().opt("controls", "items").split(',').filter_map(|e| e.trim().split_once(':')).find(|(key, _)| *key == item.key);
    listed.and_then(|(_, s)| item.sizes.iter().find(|&&z| z == s)).copied().unwrap_or(item.sizes[0])
}

// The shown items in order, each with a size it allows; unknown or repeated keys are skipped.
pub(crate) fn items(cfg: &Config) -> Vec<(usize, &'static str)> {
    let mut out: Vec<(usize, &'static str)> = Vec::new();
    for entry in cfg.opt("controls", "items").split(',').map(str::trim) {
        let (key, size) = entry.split_once(':').unwrap_or((entry, ""));
        let Some(k) = CC_ITEMS.iter().position(|i| i.key == key) else { continue };
        if out.iter().all(|&(j, _)| j != k) {
            out.push((k, CC_ITEMS[k].sizes.iter().find(|&&s| s == size).copied().unwrap_or_else(|| default_size(k))));
        }
    }
    out
}

fn write_items(cfg: &mut Config, list: &[(usize, &str)]) {
    let text: Vec<String> = list.iter().map(|&(k, size)| format!("{}:{size}", CC_ITEMS[k].key)).collect();
    cfg.set_opt("controls", "items", &text.join(","));
}

pub(crate) fn size(cfg: &Config, k: usize) -> &'static str {
    items(cfg).iter().find(|(j, _)| *j == k).map_or_else(|| default_size(k), |&(_, s)| s)
}

pub(crate) fn set_size(cfg: &mut Config, k: usize, size: &'static str) {
    let mut list = items(cfg);
    if let Some(e) = list.iter_mut().find(|(j, _)| *j == k) {
        e.1 = size;
        write_items(cfg, &list);
    }
}

// The shown elements of one group (items, or footer buttons), in order.
pub(crate) fn order(cfg: &Config, foot: bool) -> Vec<Cc> {
    if !foot {
        return items(cfg).into_iter().map(|(k, _)| Cc::Item(k)).collect();
    }
    let mut out = Vec::new();
    for key in cfg.opt("controls", "footer").split(',').map(str::trim) {
        if let Some(k) = CC_FOOTER.iter().position(|f| f.0 == key)
            && !out.contains(&Cc::Foot(k))
        {
            out.push(Cc::Foot(k));
        }
    }
    out
}

pub(crate) fn set_order(cfg: &mut Config, foot: bool, list: &[Cc]) {
    if foot {
        let keys: Vec<&str> = list.iter().map(|c| c.key()).collect();
        return cfg.set_opt("controls", "footer", &keys.join(","));
    }
    let sizes: Vec<(usize, &str)> = list.iter().filter_map(|&c| if let Cc::Item(k) = c { Some((k, size(cfg, k))) } else { None }).collect();
    write_items(cfg, &sizes);
}

pub(crate) fn hidden(cfg: &Config, foot: bool) -> Vec<Cc> {
    let on = order(cfg, foot);
    all().filter(|c| c.foot() == foot && !on.contains(c)).collect()
}

pub(crate) fn shown(cfg: &Config, c: Cc) -> bool {
    order(cfg, c.foot()).contains(&c)
}

// Off: out of the order. On: back at the end, at its usual size.
pub(crate) fn toggle(cfg: &mut Config, c: Cc) {
    let mut list = order(cfg, c.foot());
    match list.iter().position(|&d| d == c) {
        Some(i) => _ = list.remove(i),
        None => list.push(c),
    }
    set_order(cfg, c.foot(), &list);
}

pub(crate) fn islands(cfg: &Config) -> bool {
    cfg.opt("controls", "center") == "islands"
}

pub(crate) fn on_bar(cfg: &Config) -> bool {
    cfg.layout.contains(&Item::Widget(Widget::Controls))
}

// The Contrôles item keeps its own options; the centre has a module of its own.
pub(crate) fn item_sheet(l: &mut Layout, s: &State) {
    l.groups(3);
    l.card("options", "OPTIONS", 1);
    options::lines(l, s, Item::Widget(Widget::Controls), &dock::CENTRE_KEYS);
    l.ruled(Line::Row("centre link"), 44.0, true);
    l.full(32.0, Ctl::GoCentre);
}

pub(crate) const ROW_H: f32 = 50.0;
pub(crate) const ROW_GAP: f32 = 6.0;
pub(crate) const SIZES_H: f32 = 100.0;
pub(crate) const NOTE_H: f32 = 34.0;
const SWITCH: (f32, f32) = (40.0, 20.0);
// Three cards side by side in the leaf, names whole.
pub(crate) const CARD3: (f32, f32) = (128.0, 88.0);

pub(crate) fn style(l: &mut Layout) {
    l.groups(1);
    l.card("cc modes", "DISPOSITION", 1);
    looks::strip(l, "cc modes", 3, CARD3, GAP, true, |i| Ctl::Look(Look::Center(i)));
    l.card("cc scale", "", 1);
    slider::slider(l, "Taille du panneau", Slide::Opt("controls", "scale"));
    l.card("cc place", "POSITION", 1);
    looks::strip(l, "cc place", 3, CARD3, GAP, true, |i| Ctl::Look(Look::Place("controls", i)));
}

pub(crate) fn elements(l: &mut Layout, s: &State) {
    rows(l, s, "DANS LE PANNEAU", &order(&s.cfg, false), true);
    rows(l, s, "MASQUÉS", &hidden(&s.cfg, false), false);
}

pub(crate) fn appearance(l: &mut Layout, s: &State) {
    l.groups(1);
    l.card("cc glass", "", 1);
    slider::slider(l, "Opacité du fond", Slide::Opt("controls", "opacity"));
    slider::slider(l, "Arrondi du panneau", Slide::Opt("controls", "corner"));
    l.card("cc active", "TUILE ACTIVE", 1);
    looks::strip(l, "cc active", 3, CARD3, GAP, true, |i| Ctl::Look(Look::CcActive(i)));
    l.card("cc sliders", "CURSEURS", 1);
    looks::strip(l, "cc sliders", 2, looks::CARD, GAP, true, |i| Ctl::Look(Look::CcSliders(i)));
    l.card("cc names", "", 1);
    let opts = config::options_of("controls").iter().filter(|o| matches!(o.key, "labels" | "status"));
    options::lines_of(l, s, "controls", opts);
}

pub(crate) fn footer(l: &mut Layout, s: &State) {
    rows(l, s, "DANS LE PIED", &order(&s.cfg, true), true);
    rows(l, s, "MASQUÉS", &hidden(&s.cfg, true), false);
}

// A group's label, then one row per element (switch, size cards when unfolded, then the row itself), inset as cards are.
fn rows(l: &mut Layout, s: &State, title: &'static str, list: &[Cc], on: bool) {
    if list.is_empty() {
        return;
    }
    l.line(Line::Count(title, list.len()), 30.0);
    for &c in list {
        let open = on && s.cc_open == Some(c);
        let extra = match c {
            Cc::Item(_) if open && islands(&s.cfg) => SIZES_H,
            Cc::Item(_) if open => NOTE_H,
            _ => 0.0,
        };
        l.line(Line::Cc(c), ROW_GAP + ROW_H + extra);
        let row = rect(l.x0 + CARD_PAD, l.y - ROW_H - extra, l.x1 - CARD_PAD, l.y);
        l.items.push((switch_rect(row), El::Ctl(Ctl::Toggle(Flag::Cc(c)))));
        if let (Cc::Item(k), SIZES_H) = (c, extra) {
            let n = CC_ITEMS[k].sizes.len();
            for i in 0..n {
                l.items.push((size_card(row, i, n), El::Ctl(Ctl::CcSize(k, i))));
            }
        }
        l.items.push((rect(row.left, row.top, row.right, row.top + ROW_H), El::Ctl(Ctl::CcRow(c))));
    }
}

pub(crate) fn switch_rect(row: D2D_RECT_F) -> D2D_RECT_F {
    let cy = row.top + ROW_H / 2.0;
    rect(row.right - 12.0 - SWITCH.0, cy - SWITCH.1 / 2.0, row.right - 12.0, cy + SWITCH.1 / 2.0)
}

// The unfolded row's size cards: under the names, 8 apart, 64 tall.
pub(crate) fn size_card(row: D2D_RECT_F, i: usize, n: usize) -> D2D_RECT_F {
    let (left, right) = (row.left + 54.0, row.right - 12.0);
    let w = (right - left - 8.0 * (n - 1) as f32) / n as f32;
    let x = left + i as f32 * (w + 8.0);
    let top = row.top + ROW_H + 24.0;
    rect(x.round(), top, (x + w).round(), top + 64.0)
}
