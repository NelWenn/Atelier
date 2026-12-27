//! What the painter draws from: one frame's state.

use super::*;

pub struct AppLook {
    pub icon: Option<Rc<Icon>>,
    pub letter: String,
    pub dot: Value,
    pub active: Value,
    pub hop: Value,
}

pub struct Model<'a> {
    pub edge: Edge,
    pub styles: &'a Styles,
    pub live: &'a Live,
    pub gauges: [f32; 3],
    pub timer_run: f32,
    pub pulse: f32,
    pub scroll: f32,
    pub origin: f32,
    pub zoom: f32,
    pub top: f32,
    pub only: Option<(f32, f32)>,
    pub bar: (f32, f32),
    pub hover: &'a HashMap<Hover, Value>,
    pub press: &'a HashMap<Hover, Value>,
    pub rise: &'a HashMap<Hover, Value>,
    pub looks: &'a HashMap<String, AppLook>,
    pub drag: Option<(&'a Key, f32, f32)>,
    pub float: Option<(&'a [Key], f32, f32)>,
    pub media: Option<&'a NowPlaying>,
    pub art: Option<&'a Arc<Icon>>,
    pub tint: Option<[u8; 3]>,
    pub progress: Option<f32>,
    pub pause: f32,
    pub time: &'a str,
    pub seconds: &'a str,
    pub date: &'a str,
    pub volume: f32,
    pub controls_on: f32,
    pub muted: bool,
    pub device: &'a str,
    pub trash_full: bool,
    pub tilts: &'a [(Key, f32)],
    pub folder_icons: &'a HashMap<String, Rc<Icon>>,
    pub trash_icons: Option<&'a (Rc<Icon>, Rc<Icon>)>,
    pub open_folder: Option<(&'a str, f32)>,
    pub trash_drop: bool,
    pub start_image: Option<&'a Rc<Icon>>,
}

impl Model<'_> {
    pub(in crate::bar) fn hover(&self, k: &Hover) -> f32 {
        self.hover.get(k).map_or(0.0, Value::get)
    }

    pub(in crate::bar) fn press(&self, k: &Hover) -> f32 {
        self.press.get(k).map_or(1.0, Value::get)
    }

    pub(in crate::bar) fn rise(&self, k: &Hover) -> f32 {
        self.rise.get(k).map_or(0.0, Value::get)
    }

    pub(in crate::bar) fn tilt(&self, k: &Key) -> f32 {
        self.tilts.iter().find(|(key, _)| key == k).map_or(0.0, |(_, d)| *d)
    }
}
