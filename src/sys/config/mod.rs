//! The bar's settings, stored as key=value lines in %APPDATA%\Atelier\config.ini.

mod file;
mod items;
mod options;
mod palette;
#[cfg(test)]
mod tests;

pub use file::{changed_message, load, notify_bar, save};
pub use items::{Centering, Compact, Edge, Item, Language, Screens, Visibility, Widget};
pub use options::{CC_FOOTER, CC_ITEMS, Opt, OptKind, options_of, theme_preset};
pub use palette::{FOLDER_COLORS, FOLDER_ICONS, SWATCHES, Swatch, accent_of, swatch};

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub layout: Vec<Item>,
    // The widgets before and after the clock, kept in step with `layout` by fix_layout.
    pub left: Vec<Widget>,
    pub right: Vec<Widget>,
    pub clock_seconds: bool,
    pub sound_compact: Compact,
    pub accent: [u8; 3],
    pub accent2: Option<[u8; 3]>,
    pub glass: f32,
    pub spotify: bool,
    pub youtube: bool,
    pub edge: Edge,
    pub screens: Screens,
    pub size: f32,
    pub margin: f32,
    pub visibility: Visibility,
    pub centering: Centering,
    pub language: Language,
    pub instant: bool,
    pub folder_looks: std::collections::BTreeMap<String, (String, String)>,
    pub opts: std::collections::BTreeMap<String, String>,
    pub file_manager: String,
    pub task_manager: String,
}

pub const GLASS_MAX: f32 = 0.6;
pub const SIZE_MIN: f32 = 0.8;
pub const SIZE_MAX: f32 = 1.3;
pub const MARGIN_MAX: f32 = 48.0;

impl Default for Config {
    fn default() -> Self {
        Self {
            layout: vec![
                Item::Start,
                Item::Widget(Widget::Music),
                Item::Apps,
                Item::Separator(1),
                Item::Clock,
                Item::Separator(2),
                Item::Widget(Widget::Usage),
                Item::Widget(Widget::Sound),
                Item::Widget(Widget::Controls),
                Item::Separator(3),
                Item::Widget(Widget::Folders),
            ],
            left: vec![Widget::Music],
            right: vec![Widget::Usage, Widget::Sound, Widget::Controls, Widget::Folders],
            clock_seconds: true,
            sound_compact: Compact::Auto,
            accent: [0xFF, 0x8A, 0x5C],
            accent2: None,
            glass: 0.20,
            spotify: true,
            youtube: true,
            edge: Edge::Bottom,
            screens: Screens::Primary,
            size: 1.0,
            margin: 12.0,
            visibility: Visibility::Always,
            centering: Centering::Clock,
            language: Language::Auto,
            instant: false,
            folder_looks: Default::default(),
            opts: Default::default(),
            file_manager: String::new(),
            task_manager: String::new(),
        }
    }
}

impl Config {
    pub fn place_item(&mut self, item: Item, index: usize) {
        self.layout.retain(|&i| i != item);
        self.layout.insert(index.min(self.layout.len()), item);
        self.fix_layout();
    }

    #[cfg(test)]
    pub fn place(&mut self, w: Widget, left: bool, index: usize) {
        self.hide(w);
        let clock = self.layout.iter().position(|&i| i == Item::Clock).unwrap_or(self.layout.len());
        let side: Vec<usize> =
            (0..self.layout.len()).filter(|&k| matches!(self.layout[k], Item::Widget(_)) && (k < clock) == left).collect();
        let at = match side.get(index) {
            Some(&k) => k,
            None => side.last().map_or(if left { clock } else { clock + 1 }, |&k| k + 1),
        };
        self.place_item(Item::Widget(w), at);
    }

    pub fn add_separator(&mut self, index: usize) -> Item {
        let n = (1..=u8::MAX).find(|n| !self.layout.contains(&Item::Separator(*n))).unwrap_or(u8::MAX);
        self.place_item(Item::Separator(n), index);
        Item::Separator(n)
    }

    pub fn remove_item(&mut self, item: Item) {
        if matches!(item, Item::Widget(_) | Item::Separator(_)) {
            self.layout.retain(|&i| i != item);
            self.fix_layout();
        }
    }

    pub fn hide(&mut self, w: Widget) {
        self.layout.retain(|&i| i != Item::Widget(w));
        self.fix_layout();
    }

    pub fn shown(&self, w: Widget) -> bool {
        self.layout.contains(&Item::Widget(w))
    }

    pub fn sides(&self) -> (Vec<Item>, Vec<Item>) {
        let clock = self.layout.iter().position(|&i| i == Item::Clock).unwrap_or(0);
        (self.layout[..clock].iter().rev().copied().collect(), self.layout[clock + 1..].to_vec())
    }

    fn fix_layout(&mut self) {
        let mut seen = Vec::new();
        self.layout.retain(|i| {
            !seen.contains(i) && {
                seen.push(*i);
                true
            }
        });
        if !self.layout.contains(&Item::Start) {
            self.layout.insert(0, Item::Start);
        }
        if !self.layout.contains(&Item::Clock) {
            self.layout.push(Item::Clock);
        }
        if !self.layout.contains(&Item::Apps) {
            let clock = self.layout.iter().position(|&i| i == Item::Clock).unwrap_or(0);
            self.layout.insert(clock, Item::Apps);
        }
        let clock = self.layout.iter().position(|&i| i == Item::Clock).unwrap_or(0);
        let widgets = |r: &[Item]| r.iter().filter_map(|i| if let Item::Widget(w) = i { Some(*w) } else { None }).collect::<Vec<_>>();
        self.left = widgets(&self.layout[..clock]);
        self.right = widgets(&self.layout[clock + 1..]);
    }
}
