//! What the centre holds, as the settings choose: its items and their sizes, its footer, and how the panel looks.

use super::build::{Font, Ui};
use crate::sys::config::{CC_FOOTER, CC_ITEMS, Config};
use crate::sys::i18n::t;

// The toggles, in CC_ITEMS' order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::bar) enum Tog {
    Wifi,
    Bluetooth,
    Airplane,
    Hotspot,
    Focus,
    Night,
    Energy,
    Access,
    Cast,
    Edit,
}

pub(in crate::bar) const TOGS: [Tog; 10] =
    [Tog::Wifi, Tog::Bluetooth, Tog::Airplane, Tog::Hotspot, Tog::Focus, Tog::Night, Tog::Energy, Tog::Access, Tog::Cast, Tog::Edit];

impl Tog {
    pub fn index(self) -> usize {
        TOGS.iter().position(|&t| t == self).unwrap_or(0)
    }

    pub fn label(self) -> &'static str {
        Kind::Toggle(self).label()
    }

    /// Its name, or a shorter one where the full name would be cut.
    pub fn name(self, ui: &Ui, font: Font, room: f32) -> &'static str {
        let short = match self {
            Tog::Hotspot => "Partage",
            Tog::Focus => "Focus",
            Tog::Night => "Nuit",
            Tog::Energy => "Énergie",
            Tog::Edit => "Modifier",
            _ => return self.label(),
        };
        if ui.width(self.label(), font) <= room { self.label() } else { t(short) }
    }

    pub fn key(self) -> &'static str {
        Kind::Toggle(self).key()
    }
}

// One element of CC_ITEMS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::bar) enum Kind {
    Toggle(Tog),
    Bright,
    Volume,
    Media,
    Tray,
}

impl Kind {
    fn index(self) -> usize {
        match self {
            Kind::Toggle(t) => t.index(),
            Kind::Bright => 10,
            Kind::Volume => 11,
            Kind::Media => 12,
            Kind::Tray => 13,
        }
    }

    fn at(i: usize) -> Option<Kind> {
        Some(match i {
            0..10 => Kind::Toggle(TOGS[i]),
            10 => Kind::Bright,
            11 => Kind::Volume,
            12 => Kind::Media,
            13 => Kind::Tray,
            _ => return None,
        })
    }

    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::at(CC_ITEMS.iter().position(|i| i.key == key)?)
    }

    pub fn key(self) -> &'static str {
        CC_ITEMS[self.index()].key
    }

    pub fn label(self) -> &'static str {
        t(CC_ITEMS[self.index()].label)
    }

    pub fn first_size(self) -> Size {
        CC_ITEMS[self.index()].sizes.first().and_then(|s| Size::parse(s)).unwrap_or(Size::Small)
    }

    fn size(self, name: &str) -> Size {
        let allowed = CC_ITEMS[self.index()].sizes;
        allowed.iter().find(|s| **s == name).and_then(|s| Size::parse(s)).unwrap_or(self.first_size())
    }
}

// Cells in the islands' 4-column grid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::bar) enum Size {
    Small,
    Wide,
    Large,
    Tall,
    Full,
}

impl Size {
    fn parse(s: &str) -> Option<Size> {
        Some(match s {
            "small" => Size::Small,
            "wide" => Size::Wide,
            "large" => Size::Large,
            "tall" => Size::Tall,
            "full" => Size::Full,
            _ => return None,
        })
    }

    pub fn cells(self) -> (usize, usize) {
        match self {
            Size::Small => (1, 1),
            Size::Wide => (2, 1),
            Size::Large => (2, 2),
            Size::Tall => (1, 2),
            Size::Full => (4, 1),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::bar) struct Entry {
    pub kind: Kind,
    pub size: Size,
}

// The footer's elements, in CC_FOOTER's order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::bar) enum Foot {
    Battery,
    Tasks,
    Settings,
    Lock,
    Power,
}

const FEET: [Foot; 5] = [Foot::Battery, Foot::Tasks, Foot::Settings, Foot::Lock, Foot::Power];

impl Foot {
    pub fn key(self) -> &'static str {
        CC_FOOTER[FEET.iter().position(|&f| f == self).unwrap_or(0)].0
    }

    pub fn from_key(key: &str) -> Option<Foot> {
        FEET.get(CC_FOOTER.iter().position(|f| f.0 == key)?).copied()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::bar) enum Active {
    Accent,
    Soft,
    White,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::bar) enum Place {
    Island,
    Bar,
    Corner,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::bar) struct Look {
    pub place: Place,
    pub scale: f32,
    pub opacity: f32,
    pub corner: f32,
    pub active: Active,
    pub thick: bool,
    pub labels: bool,
    pub status: bool,
}

// "key:size" pairs in order; unknown keys are skipped, a missing or unknown size is the item's first.
pub(in crate::bar) fn entries(cfg: &Config) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for pair in cfg.opt("controls", "items").split(',') {
        let (key, size) = pair.split_once(':').unwrap_or((pair, ""));
        if let Some(kind) = Kind::from_key(key.trim())
            && !out.iter().any(|e| e.kind == kind)
        {
            out.push(Entry { kind, size: kind.size(size.trim()) });
        }
    }
    out
}

pub(in crate::bar) fn footer(cfg: &Config) -> Vec<Foot> {
    let mut out = Vec::new();
    for key in cfg.opt("controls", "footer").split(',') {
        if let Some(f) = Foot::from_key(key.trim())
            && !out.contains(&f)
        {
            out.push(f);
        }
    }
    out
}

pub(in crate::bar) fn look(cfg: &Config) -> Look {
    let num = |key: &str, default: f32, lo: f32, hi: f32| cfg.opt("controls", key).trim().parse().unwrap_or(default).clamp(lo, hi);
    Look {
        place: match cfg.opt("controls", "place") {
            "bar" => Place::Bar,
            "corner" => Place::Corner,
            _ => Place::Island,
        },
        scale: num("scale", 100.0, 80.0, 120.0) / 100.0,
        opacity: num("opacity", 62.0, 20.0, 100.0) / 100.0,
        corner: num("corner", 24.0, 8.0, 36.0).round(),
        active: match cfg.opt("controls", "active") {
            "soft" => Active::Soft,
            "white" => Active::White,
            _ => Active::Accent,
        },
        thick: cfg.opt("controls", "sliders") != "thin",
        labels: cfg.flag("controls", "labels"),
        status: cfg.flag("controls", "status"),
    }
}
