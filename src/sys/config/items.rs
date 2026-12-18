//! What the bar shows (items, widgets) and how it is placed (edge, visibility, centering, screens).

use super::options::{Opt, options_of};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Start,
    Apps,
    Clock,
    Widget(Widget),
    Separator(u8),
}

impl Item {
    pub fn key(self) -> std::borrow::Cow<'static, str> {
        match self {
            Item::Start => "start".into(),
            Item::Apps => "apps".into(),
            Item::Clock => "clock".into(),
            Item::Widget(w) => w.key().into(),
            Item::Separator(n) => format!("sep{n}").into(),
        }
    }

    pub fn label(self) -> &'static str {
        crate::sys::i18n::t(match self {
            Item::Start => "Démarrer",
            Item::Apps => "Applications",
            Item::Clock => "Horloge",
            Item::Widget(w) => return w.label(),
            Item::Separator(_) => "Séparateur",
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Widget {
    Music,
    Usage,
    Sound,
    Controls,
    Folders,
    Battery,
    Network,
    Disk,
    Timer,
    WorldClock,
    Keyboard,
    Notifications,
    Weather,
    Search,
}

impl Widget {
    pub const ALL: [Widget; 14] = [
        Widget::Music,
        Widget::Usage,
        Widget::Sound,
        Widget::Controls,
        Widget::Folders,
        Widget::Battery,
        Widget::Network,
        Widget::Disk,
        Widget::Timer,
        Widget::WorldClock,
        Widget::Keyboard,
        Widget::Notifications,
        Widget::Weather,
        Widget::Search,
    ];

    pub fn label(self) -> &'static str {
        crate::sys::i18n::t(match self {
            Widget::Music => "Lecteur de musique",
            Widget::Usage => "Utilisation",
            Widget::Sound => "Son",
            Widget::Controls => "Contrôles",
            Widget::Folders => "Dossiers",
            Widget::Battery => "Batterie",
            Widget::Network => "Réseau",
            Widget::Disk => "Disque",
            Widget::Timer => "Pomodoro",
            Widget::WorldClock => "Horloge mondiale",
            Widget::Keyboard => "Langue du clavier",
            Widget::Notifications => "Notifications",
            Widget::Weather => "Météo",
            Widget::Search => "Recherche",
        })
    }

    pub fn key(self) -> &'static str {
        match self {
            Widget::Music => "music",
            Widget::Usage => "usage",
            Widget::Sound => "sound",
            Widget::Controls => "controls",
            Widget::Folders => "folders",
            Widget::Battery => "battery",
            Widget::Network => "network",
            Widget::Disk => "disk",
            Widget::Timer => "pomodoro",
            Widget::WorldClock => "worldclock",
            Widget::Keyboard => "keyboard",
            Widget::Notifications => "notifications",
            Widget::Weather => "weather",
            Widget::Search => "search",
        }
    }

    pub fn options(self) -> &'static [Opt] {
        options_of(self.key())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right];

    pub fn label(self) -> &'static str {
        crate::sys::i18n::t(match self {
            Edge::Bottom => "En bas",
            Edge::Top => "En haut",
            Edge::Left => "À gauche",
            Edge::Right => "À droite",
        })
    }

    pub fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Edge::Bottom => "bottom",
            Edge::Top => "top",
            Edge::Left => "left",
            Edge::Right => "right",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visibility {
    Always,
    AutoHide,
    Smart,
}

impl Visibility {
    pub const ALL: [Visibility; 3] = [Visibility::Always, Visibility::AutoHide, Visibility::Smart];

    pub fn label(self) -> &'static str {
        crate::sys::i18n::t(match self {
            Visibility::Always => "Toujours visible",
            Visibility::AutoHide => "Masquage automatique",
            Visibility::Smart => "Intelligent",
        })
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Visibility::Always => "always",
            Visibility::AutoHide => "autohide",
            Visibility::Smart => "smart",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Centering {
    Clock,
    Bar,
    Smart,
}

impl Centering {
    pub const ALL: [Centering; 3] = [Centering::Clock, Centering::Bar, Centering::Smart];

    pub fn label(self) -> &'static str {
        crate::sys::i18n::t(match self {
            Centering::Clock => "Horloge",
            Centering::Bar => "Barre",
            Centering::Smart => "Intelligent",
        })
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Centering::Clock => "clock",
            Centering::Bar => "bar",
            Centering::Smart => "smart",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Screens {
    Primary,
    All,
    // GDI device names (\\.\DISPLAY1), never empty.
    Only(Vec<String>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Auto,
    French,
    English,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::Auto, Language::French, Language::English];

    pub fn label(self) -> &'static str {
        match self {
            Language::Auto => crate::sys::i18n::t("Automatique (langue de Windows)"),
            Language::French => "Français",
            Language::English => "English",
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Language::Auto => "auto",
            Language::French => "fr",
            Language::English => "en",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compact {
    Auto,
    Always,
    Never,
}

impl Compact {
    pub(super) fn key(self) -> &'static str {
        match self {
            Compact::Auto => "auto",
            Compact::Always => "always",
            Compact::Never => "never",
        }
    }
}
