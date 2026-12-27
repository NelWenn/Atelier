//! Atelier's Start menu: one state drawn in four styles (classic, panes, pages, islands), opened from the Start button.

mod classic;
mod data;
mod input;
mod islands;
mod library;
mod modules;
mod pages;
mod panes;
mod pins;
// For the settings' live preview.
mod preview;
mod ui;
mod window;

pub(in crate::bar) use data::{Data, icon_px};
pub(in crate::bar) use input::escaped;
pub use preview::{menu_glass, menu_size, paint_menu, warm};

use super::center::{Align, Font, Item, Prim, icon, rect};
use super::*;
use crate::sys::start::{self, Category, folded};
use crate::sys::weather::Weather;
use pins::Drag;
use ui::Ui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    Classic,
    Panes,
    Pages,
    Islands,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::bar) enum Ctl {
    Search,
    Clear,
    Pin(u16),
    App(u16),
    File(u8),
    Everywhere,
    Page(u8),
    Cat(u8),
    All,
    Files,
    Back,
    Tab(u8),
    Sort(u8),
    Group(u8),
    Account,
    Power,
    // The open sheet's own surface: takes the clicks between its rows.
    Sheet,
    Lock,
    Sleep,
    Restart,
    ShutDown,
    Open,
    Admin,
    TogglePin,
    Reveal,
    Player,
    Prev,
    Play,
    Next,
    Date,
    Weather,
    Folder(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Home,
    All,
    Cat(Category),
    Recents,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Found {
    App(usize),
    File(usize),
}

// What the sheet of choices is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sheet {
    Power,
    App(u16),
    File(u8),
}

impl Sheet {
    fn rows(self, data: &Data) -> Vec<(&'static str, &'static str, Ctl)> {
        match self {
            Sheet::Power => vec![
                ("Verrouiller", icon::LOCK, Ctl::Lock),
                ("Veille", icon::MOON, Ctl::Sleep),
                ("Redémarrer", icon::RESTART, Ctl::Restart),
                ("Arrêter", icon::POWER, Ctl::ShutDown),
            ],
            Sheet::App(i) => {
                let pin = if data.is_pinned(i.into()) { ("Désépingler", menu::UNPIN) } else { ("Épingler", menu::PIN) };
                vec![
                    ("Ouvrir", menu::ARROW, Ctl::Open),
                    ("Exécuter en tant qu'administrateur", icon::LOCK, Ctl::Admin),
                    (pin.0, pin.1, Ctl::TogglePin),
                ]
            }
            Sheet::File(_) => vec![("Ouvrir", menu::DOC, Ctl::Open), ("Afficher dans son dossier", menu::FOLDER, Ctl::Reveal)],
        }
    }
}

// Which modules show.
#[derive(Clone, Copy)]
struct Show {
    recents: bool,
    media: bool,
    agenda: bool,
    weather: bool,
}

#[derive(Clone, Copy)]
struct Look {
    style: Style,
    place: Place,
    scale: f32,
    opacity: f32,
    corner: f32,
    show: Show,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Bar,
    Start,
    Corner,
}

impl Look {
    fn of(cfg: &Config) -> Look {
        let opt = |key: &str| cfg.opt("startmenu", key);
        let num = |key: &str, default: f32| opt(key).parse::<f32>().unwrap_or(default);
        let on = |key: &str| cfg.flag("startmenu", key);
        Look {
            style: match opt("style") {
                "classic" => Style::Classic,
                "panes" => Style::Panes,
                "pages" => Style::Pages,
                _ => Style::Islands,
            },
            place: match opt("place") {
                "start" => Place::Start,
                "corner" => Place::Corner,
                _ => Place::Bar,
            },
            scale: num("scale", 100.0) / 100.0,
            opacity: num("opacity", 62.0) / 100.0,
            corner: num("corner", 28.0),
            show: Show { recents: on("recents"), media: on("media"), agenda: on("agenda"), weather: on("weather") },
        }
    }

    // Its slabs of glass, the main one first; the menu's size is what holds them all.
    fn slabs(&self, playing: bool) -> Vec<D2D_RECT_F> {
        match self.style {
            Style::Classic => vec![rect(0.0, 0.0, 720.0, 640.0)],
            Style::Panes => vec![rect(0.0, 0.0, 864.0, 632.0)],
            Style::Pages => vec![rect(0.0, 0.0, 640.0, 576.0)],
            Style::Islands => islands::slabs(self.show, playing),
        }
    }
}

fn extent(slabs: &[D2D_RECT_F]) -> (f32, f32) {
    slabs.iter().fold((0.0, 0.0), |(w, h), r| (f32::max(w, r.right), f32::max(h, r.bottom)))
}

// What the menu shows from the bar's own state, gathered for one build.
struct Shown<'a> {
    media: Option<&'a NowPlaying>,
    progress: f32,
    weather: Option<&'a Weather>,
    now: SYSTEMTIME,
    ink: D2D1_COLOR_F,
    measure: &'a dyn Fn(&str, Font) -> f32,
}

const REVEAL: Spring = Spring { response: 0.42, damping: 0.9 };
const SLIDE_PAGE: Spring = Spring { response: 0.36, damping: 0.92 };
const SCROLL: Spring = Spring { response: 0.28, damping: 1.0 };

pub(in crate::bar) struct Start {
    look: Look,
    query: String,
    found: Vec<Found>,
    view: View,
    view_in: Value,
    tab: usize,
    tab_at: Value,
    sort: usize,
    sort_at: Value,
    page: usize,
    page_at: Value,
    groups: [Value; Category::ALL.len()],
    scroll: Value,
    scroll_max: f32,
    open: Value,
    sheet: Sheet,
    sheet_at: (f32, f32),
    sheet_in: Value,
    places: HashMap<usize, [Value; 2]>,
    grid_at: (f32, f32),
    drag: Option<Drag>,
    hover: Option<Ctl>,
    glow: Vec<(Ctl, Value)>,
    pressed: Option<Ctl>,
    sel: Option<Ctl>,
    tracking: Option<usize>,
    items: Vec<Item<Ctl>>,
    hits: Vec<(Ctl, D2D_RECT_F)>,
    slabs: Vec<D2D_RECT_F>,
}

impl Start {
    fn new(config: &Config, sort: usize) -> Start {
        let look = Look::of(config);
        let mut open = Value::new(0.0, REVEAL);
        open.set(1.0);
        Start {
            look,
            query: String::new(),
            found: Vec::new(),
            view: View::Home,
            view_in: Value::new(1.0, REVEAL),
            tab: 0,
            tab_at: Value::precise(0.0, SLIDE_PAGE, 1e-3),
            sort,
            sort_at: Value::precise(sort as f32, SLIDE_PAGE, 1e-3),
            page: 0,
            page_at: Value::precise(0.0, SLIDE_PAGE, 1e-3),
            groups: [Value::new(0.0, Spring::LAYOUT); Category::ALL.len()],
            scroll: Value::dip(0.0, SCROLL),
            scroll_max: 0.0,
            open,
            sheet: Sheet::Power,
            sheet_at: (0.0, 0.0),
            sheet_in: Value::new(0.0, Spring::HOVER),
            places: HashMap::new(),
            grid_at: (0.0, 0.0),
            drag: None,
            hover: None,
            glow: Vec::new(),
            pressed: None,
            sel: None,
            tracking: None,
            items: Vec::new(),
            hits: Vec::new(),
            slabs: Vec::new(),
        }
    }

    fn step(&mut self, dt: f32) -> bool {
        let one = [
            &mut self.view_in,
            &mut self.tab_at,
            &mut self.sort_at,
            &mut self.page_at,
            &mut self.scroll,
            &mut self.open,
            &mut self.sheet_in,
        ];
        let mut moving = false;
        for v in one.into_iter().chain(&mut self.groups).chain(self.places.values_mut().flatten()) {
            moving |= v.step(dt);
        }
        for (_, v) in &mut self.glow {
            moving |= v.step(dt);
        }
        self.glow.retain(|(_, v)| v.moving() || v.target() != 0.0);
        moving
    }

    fn hit(&self, x: f32, y: f32) -> Option<Ctl> {
        let inside = |r: &D2D_RECT_F| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        self.hits.iter().rev().find(|(_, r)| inside(r)).map(|(c, _)| *c)
    }

    fn rect_of(&self, ctl: Ctl) -> Option<D2D_RECT_F> {
        self.hits.iter().rev().find(|(c, _)| *c == ctl).map(|(_, r)| *r)
    }

    fn lit(&self, ctl: Ctl) -> f32 {
        self.glow.iter().find(|(c, _)| *c == ctl).map_or(0.0, |(_, v)| v.get())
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

    fn go(&mut self, view: View) {
        if view != self.view {
            self.view = view;
            self.view_in.snap(0.0);
            self.view_in.set(1.0);
            self.scroll.snap(0.0);
            self.sel = None;
        }
    }

    fn go_tab(&mut self, tab: usize) {
        if tab != self.tab {
            self.tab = tab;
            self.tab_at.set(tab as f32);
            self.scroll.snap(0.0);
            self.sel = None;
        }
        self.go(View::Home);
    }

    fn set_query(&mut self, query: String, data: &Data) {
        if self.query.is_empty() != query.is_empty() {
            self.view_in.snap(0.0);
            self.view_in.set(1.0);
        }
        self.query = query;
        self.sheet_in.set(0.0);
        self.scroll.snap(0.0);
        self.find(data);
        self.sel = self.found.first().map(|f| match *f {
            Found::App(i) => Ctl::App(i as u16),
            Found::File(i) => Ctl::File(i as u8),
        });
    }

    // Apps by how well they answer, then recent files whose name holds the query.
    fn find(&mut self, data: &Data) {
        let query = folded(&self.query);
        let mut apps: Vec<(u8, usize)> = data.apps.iter().enumerate().filter_map(|(i, a)| Some((a.rank(&query)?, i))).collect();
        apps.sort_unstable();
        self.found = apps.into_iter().take(6).map(|(_, i)| Found::App(i)).collect();
        if self.look.show.recents && !query.trim().is_empty() {
            let files = data.recents.iter().enumerate().filter(|(_, r)| folded(&r.name).contains(query.trim()));
            self.found.extend(files.take(3).map(|(i, _)| Found::File(i)));
        }
    }

    fn build(&mut self, data: &Data, f: &Shown) {
        self.slabs = self.look.slabs(f.media.is_some());
        self.place_pins(data);
        let (items, hits) = (std::mem::take(&mut self.items), std::mem::take(&mut self.hits));
        let mut ui = Ui::new(items, hits, self, data, f);
        match self.look.style {
            Style::Classic => classic::draw(&mut ui),
            Style::Panes => panes::draw(&mut ui),
            Style::Pages => pages::draw(&mut ui),
            Style::Islands => islands::draw(&mut ui),
        }
        let done = ui.finish();
        (self.items, self.hits, self.scroll_max, self.grid_at) = (done.items, done.hits, done.scroll_max, done.grid_at);
        if self.scroll.target() > self.scroll_max {
            self.scroll.set(self.scroll_max);
        }
    }
}
