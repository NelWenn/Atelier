//! The bar's and the widgets' options, read from the config.

use super::*;

pub const MUSIC_MINI: f32 = 30.0;

pub const MUSIC_WIDE: f32 = 200.0;

pub(in crate::bar) const SOUND_PCT: f32 = 78.0;

pub(in crate::bar) const SOUND_PCT_V: f32 = 58.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MusicStyle {
    Art,
    Mini,
    Wide,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UsageStyle {
    Rings,
    Bars,
    Text,
    Column,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BatteryStyle {
    Icon,
    Ring,
    Percent,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiskStyle {
    Ring,
    Bar,
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DateStyle {
    Short,
    Long,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeatherStyle {
    Full,
    Temp,
    Icon,
    Scene,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PomodoroStyle {
    Ring,
    Buddy,
    Minimal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FolderOpen {
    Stack,
    Grid,
    Manager,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Border {
    None,
    Subtle,
    Strong,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Selection {
    Glow,
    Pill,
    Underline,
    Lift,
    Ring,
    Dot,
    Spotlight,
    Tile,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartIcon {
    Windows,
    Win11,
    Custom,
    Atelier,
    Grid,
    Spark,
    Dot,
    Ring,
    Hex,
    Petals,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StartColor {
    White,
    Accent,
    Gradient,
    Blue,
    Swatch(Swatch),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub thickness: f32,
    pub radius: f32,
    pub icon: f32,
    pub pad: f32,
    pub blur: f32,
    pub saturation: f32,
    pub border: Border,
    pub selection: Selection,
    pub islands: bool,
    pub start: StartIcon,
    pub start_color: StartColor,
    pub presence: f32,
}

impl Look {
    pub fn new(c: &Config) -> Look {
        let num = |k: &str, d: f32| c.opt("bar", k).parse::<f32>().unwrap_or(d);
        let thickness = num("thickness", BAR_H).clamp(40.0, 96.0);
        Look {
            thickness,
            radius: num("radius", BAR_RADIUS).clamp(0.0, thickness / 2.0),
            icon: num("icon", APP_ICON).clamp(16.0, BTN - 2.0),
            pad: num("padding", PAD).clamp(0.0, 20.0),
            blur: num("blur", 30.0).max(0.0),
            saturation: num("saturation", 170.0).max(0.0) / 100.0,
            border: match c.opt("bar", "border") {
                "subtle" => Border::Subtle,
                "strong" => Border::Strong,
                _ => Border::None,
            },
            selection: match c.opt("bar", "selection") {
                "pill" => Selection::Pill,
                "underline" => Selection::Underline,
                "lift" => Selection::Lift,
                "ring" => Selection::Ring,
                "dot" => Selection::Dot,
                "spotlight" => Selection::Spotlight,
                "tile" => Selection::Tile,
                _ => Selection::Glow,
            },
            islands: c.flag("bar", "islands"),
            start: match c.opt("start", "icon") {
                "win11" => StartIcon::Win11,
                "custom" => StartIcon::Custom,
                "atelier" => StartIcon::Atelier,
                "grid" => StartIcon::Grid,
                "spark" => StartIcon::Spark,
                "dot" => StartIcon::Dot,
                "ring" => StartIcon::Ring,
                "hex" => StartIcon::Hex,
                "petals" => StartIcon::Petals,
                _ => StartIcon::Windows,
            },
            start_color: match c.opt("start", "color") {
                "white" => StartColor::White,
                "accent" => StartColor::Accent,
                "gradient" => StartColor::Gradient,
                "blue" => StartColor::Blue,
                key => crate::sys::config::swatch(key).map_or(StartColor::Blue, StartColor::Swatch),
            },
            presence: super::super::comp::frost_opacity(num("blur", 30.0).max(0.0)).max((c.glass / 0.2).min(1.0)),
        }
    }

    pub fn body(&self) -> (f32, f32) {
        (MID - self.thickness / 2.0, MID + self.thickness / 2.0)
    }

    pub fn band(&self) -> (f32, f32) {
        let h = (self.thickness - 2.0 * self.pad).max((BTN + 2.0).min(self.thickness - 2.0));
        (MID - h / 2.0, h)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Styles {
    pub music: MusicStyle,
    pub music_hover: bool,
    pub music_progress: bool,
    pub usage: UsageStyle,
    pub metrics: [Option<Metric>; 3],
    pub sound_percent: bool,
    pub desktop: bool,
    pub tray: bool,
    pub trash: bool,
    pub battery: BatteryStyle,
    pub battery_percent: bool,
    pub battery_hide_full: bool,
    pub net_speeds: bool,
    pub disk: DiskStyle,
    pub drive: char,
    pub look: Look,
    pub folder_open: FolderOpen,
    pub folder_sort: String,
    pub folder_count: usize,
    pub folder_add: bool,
    pub folder_looks: std::collections::BTreeMap<String, (String, String)>,
    pub start_image: String,
    pub pomodoro: PomodoroStyle,
    pub weather_animate: bool,
    pub work: u32,
    pub short: u32,
    pub long: u32,
    pub rounds: u32,
    pub auto: bool,
    pub pomodoro_sound: bool,
    pub badge: bool,
    pub weather: WeatherStyle,
    pub fahrenheit: bool,
    pub city: String,
    pub search_pill: bool,
    pub zone: String,
    pub zone_label: String,
    pub keyboard_name: bool,
    pub date: DateStyle,
    pub h12: bool,
    pub seconds: bool,
}

impl Styles {
    pub fn new(c: &Config) -> Styles {
        let o = |w: &str, k: &str| c.opt(w, k).to_owned();
        let zone = o("worldclock", "zone");
        let city = choice_label("worldclock", "zone", &zone).unwrap_or(&zone).to_owned();
        let label = o("worldclock", "label");
        Styles {
            music: match o("music", "style").as_str() {
                "mini" => MusicStyle::Mini,
                "wide" => MusicStyle::Wide,
                _ => MusicStyle::Art,
            },
            music_hover: c.flag("music", "hover"),
            music_progress: c.flag("music", "progress"),
            usage: match o("usage", "style").as_str() {
                "bars" => UsageStyle::Bars,
                "text" => UsageStyle::Text,
                "column" => UsageStyle::Column,
                _ => UsageStyle::Rings,
            },
            metrics: ["m1", "m2", "m3"].map(|k| Metric::parse(c.opt("usage", k))),
            sound_percent: c.flag("sound", "percent"),
            desktop: c.flag("controls", "desktop"),
            tray: c.flag("controls", "tray"),
            trash: c.flag("folders", "trash"),
            battery: match o("battery", "style").as_str() {
                "ring" => BatteryStyle::Ring,
                "percent" => BatteryStyle::Percent,
                _ => BatteryStyle::Icon,
            },
            battery_percent: c.flag("battery", "percent"),
            battery_hide_full: c.flag("battery", "hide_full"),
            net_speeds: o("network", "style") == "speeds",
            disk: match o("disk", "style").as_str() {
                "bar" => DiskStyle::Bar,
                "text" => DiskStyle::Text,
                _ => DiskStyle::Ring,
            },
            drive: o("disk", "drive").chars().find(char::is_ascii_alphabetic).map_or('C', |d| d.to_ascii_uppercase()),
            look: Look::new(c),
            folder_open: match o("folders", "open").as_str() {
                "grid" => FolderOpen::Grid,
                "manager" => FolderOpen::Manager,
                _ => FolderOpen::Stack,
            },
            folder_sort: o("folders", "sort"),
            folder_count: o("folders", "count").parse().unwrap_or(12),
            folder_add: c.flag("folders", "add"),
            folder_looks: c.folder_looks.clone(),
            start_image: o("start", "image").trim().to_owned(),
            pomodoro: match o("pomodoro", "style").as_str() {
                "buddy" => PomodoroStyle::Buddy,
                "minimal" => PomodoroStyle::Minimal,
                _ => PomodoroStyle::Ring,
            },
            weather_animate: c.flag("weather", "animate"),
            work: o("pomodoro", "work").parse().unwrap_or(25),
            short: o("pomodoro", "short").parse().unwrap_or(5),
            long: o("pomodoro", "long").parse().unwrap_or(15),
            rounds: o("pomodoro", "rounds").parse().unwrap_or(4).max(1),
            auto: c.flag("pomodoro", "auto"),
            pomodoro_sound: c.flag("pomodoro", "sound"),
            badge: c.flag("notifications", "badge"),
            weather: match o("weather", "style").as_str() {
                "temp" => WeatherStyle::Temp,
                "icon" => WeatherStyle::Icon,
                "scene" => WeatherStyle::Scene,
                _ => WeatherStyle::Full,
            },
            fahrenheit: o("weather", "unit") == "f",
            city: o("weather", "city").trim().to_owned(),
            search_pill: o("search", "style") == "pill",
            zone_label: if label.trim().is_empty() { t_owned(&city) } else { label.trim().to_owned() },
            zone,
            keyboard_name: o("keyboard", "style") == "name",
            date: match o("clock", "date").as_str() {
                "long" => DateStyle::Long,
                "none" => DateStyle::None,
                _ => DateStyle::Short,
            },
            h12: c.flag("clock", "h12"),
            seconds: c.clock_seconds,
        }
    }

    pub fn seconds(&self, p: Phase) -> f32 {
        60.0 * match p {
            Phase::Work => self.work,
            Phase::Short => self.short,
            Phase::Long => self.long,
        }
        .max(1) as f32
    }

    pub fn music_rest(&self, vertical: bool) -> f32 {
        match (self.music, vertical) {
            (MusicStyle::Mini, _) => MUSIC_MINI,
            (MusicStyle::Wide, false) => MUSIC_WIDE,
            _ => MUSIC_COMPACT,
        }
    }

    pub fn music_head(&self) -> f32 {
        if self.music == MusicStyle::Mini { MUSIC_MINI } else { BTN }
    }

    pub fn sound_rest(&self, vertical: bool) -> f32 {
        match (self.sound_percent, vertical) {
            (false, _) => SOUND_COMPACT,
            (true, false) => SOUND_PCT,
            (true, true) => SOUND_PCT_V,
        }
    }

    pub fn clock_width(&self, vertical: bool) -> f32 {
        if vertical {
            return if self.seconds || self.h12 { CLOCK_V_SECONDS } else { CLOCK_V };
        }
        let ampm = if self.h12 { 22.0 } else { 0.0 };
        let short = if self.seconds { CLOCK_W } else { CLOCK_W_NO_SECONDS } + ampm;
        match self.date {
            DateStyle::Short => short,
            DateStyle::Long => short.max(150.0),
            DateStyle::None => ampm + if self.seconds { 100.0 } else { 80.0 },
        }
    }

    pub fn controls(&self) -> Vec<(Hit, f32, f32)> {
        let mut out = vec![(Hit::ControlCenter, 40.0)];
        if self.desktop {
            out.push((Hit::Desktop, 34.0));
        }
        if self.tray {
            out.push((Hit::Tray, 32.0));
        }
        let mut x = 3.0;
        out.into_iter()
            .map(|(h, w)| {
                let at = x;
                x += w + 2.0;
                (h, at, w)
            })
            .collect()
    }

    pub fn width(&self, w: Widget, vertical: bool) -> f32 {
        let shown = self.metrics.iter().flatten().count().max(1) as f32;
        match (w, vertical) {
            (Widget::Usage, false) if self.usage == UsageStyle::Text => {
                10.0 + self.metrics.iter().flatten().map(|m| m.text_w()).sum::<f32>()
            }
            (Widget::Usage, false) if self.usage == UsageStyle::Column => {
                16.0 + self.metrics.iter().flatten().map(|m| m.text_w()).fold(0.0, f32::max)
            }
            (Widget::Usage, true) if matches!(self.usage, UsageStyle::Text | UsageStyle::Column) => 8.0 + 26.0 * shown,
            (Widget::Usage, _) => USAGE_W,
            (Widget::Controls, _) => self.controls().last().map_or(CONTROLS_W, |(_, x, w)| x + w + 3.0),
            (Widget::Battery, v) => match (self.battery, self.battery_percent, v) {
                (BatteryStyle::Icon, true, false) => 78.0,
                (BatteryStyle::Icon, true, true) => 56.0,
                (BatteryStyle::Percent, _, false) => 60.0,
                _ => BTN,
            },
            (Widget::Network, false) if self.net_speeds => 88.0,
            (Widget::Network, true) if self.net_speeds => 52.0,
            (Widget::Disk, false) => match self.disk {
                DiskStyle::Ring => BTN,
                DiskStyle::Bar => 66.0,
                DiskStyle::Text => 104.0,
            },
            (Widget::Disk, true) if self.disk == DiskStyle::Text => 48.0,
            (Widget::Timer, false) => match self.pomodoro {
                PomodoroStyle::Ring => 100.0,
                PomodoroStyle::Buddy => 96.0,
                PomodoroStyle::Minimal => 60.0,
            },
            (Widget::Timer, true) => match self.pomodoro {
                PomodoroStyle::Minimal => BTN,
                _ => 72.0,
            },
            (Widget::Weather, false) => match self.weather {
                WeatherStyle::Full => 78.0,
                WeatherStyle::Temp => 54.0,
                WeatherStyle::Icon => BTN,
                WeatherStyle::Scene => 104.0,
            },
            (Widget::Weather, true) if matches!(self.weather, WeatherStyle::Full | WeatherStyle::Scene) => 54.0,
            (Widget::Search, false) if self.search_pill => 150.0,
            (Widget::WorldClock, false) => 88.0,
            (Widget::WorldClock, true) => 54.0,
            (Widget::Keyboard, false) if self.keyboard_name => 104.0,
            _ => BTN,
        }
    }

    pub fn clock_text(&self, t: &SYSTEMTIME) -> (String, String, String) {
        let (hm, ampm) = hm(t, self.h12);
        let mut tail = if self.seconds { format!(":{:02}", t.wSecond) } else { String::new() };
        tail.push_str(ampm);
        let date = match self.date {
            DateStyle::Short => date(t, false, false),
            DateStyle::Long => date(t, true, false),
            DateStyle::None => String::new(),
        };
        (hm, tail, date)
    }
}
