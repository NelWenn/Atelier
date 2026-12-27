//! Context menus: their items, opening and running them.

use super::*;
use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::bar::paint::Hit;
use crate::bar::paint::fill_in;
use crate::sys::Icon;
use crate::sys::i18n::t;
use crate::sys::jumplist::{self, JumpItem, Section};
use crate::sys::tasks::AppEntry;

pub const PAD: f32 = 6.0;
pub const ITEM_H: f32 = 34.0;
pub const HEADER_H: f32 = 28.0;
pub const SEP_H: f32 = 9.0;
const MAX_RECENT: usize = 8;

pub const PIN: &str = "M8 4h8M9.5 4l-.5 5-3 3h12l-3-3-.5-5M12 12v8";
pub const UNPIN: &str = "M8 4h8M9.5 4l-.5 5-3 3h12l-3-3-.5-5M12 12v8M4 4l16 16";
pub const CLOSE: &str = "M6.5 6.5l11 11M17.5 6.5l-11 11";
pub const GEAR: &str = "M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6zM12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8";
pub const POWER: &str = "M12 3.5v8M7.5 6.5a7 7 0 1 0 9 0";
pub const FOLDER: &str = "M3 7.5A1.5 1.5 0 0 1 4.5 6h4l2 2h9A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z";
pub const TRASH: &str = "M4 7h16M9 7V4.5h6V7M6 7l1 13h10l1-13";
pub const CALENDAR: &str = "M4.5 6h15a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM3.5 10h17M8 4v4M16 4v4";
pub const DOC: &str = "M7 3.5h7l4.5 4.5v12.5H7zM14 3.5V8h4.5";
pub const ARROW: &str = "M5 12h14M13 6l6 6-6 6";
pub const SLIDERS: &str = "M4 7h9M18 7h2M4 17h2M11 17h9M16 5a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM8 15a2 2 0 1 0 0 4a2 2 0 1 0 0-4z";
pub const SPEAKER: &str = "M4 9.5h3l4.5-3.5v12L7 14.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11";
pub const ACTIVITY: &str = "M3 12.5h3.6l2.4-6 5 12 2.4-6H21";
pub const BELL: &str = "M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5h4";
pub const NEXT: &str = "M6 6l8 6-8 6zM17.5 6v12";
pub const PREV: &str = "M18 6l-8 6 8 6zM6.5 6v12";
pub const PLAY: &str = "M7 5.5v13l11-6.5z";
pub const RESET: &str = "M5 12a7 7 0 1 0 2.1-5M5 4.5V8h3.5";
pub const DESKTOP: &str = "M3.5 5h17v11h-17zM8.5 19.5h7M12 16v3.5";
pub const KEYBOARD: &str = "M3.5 7h17v10h-17zM7 10.5h.01M10.3 10.5h.01M13.6 10.5h.01M17 10.5h.01M8 14h8";
pub const WIFI: &str = "M2.8 9.2a13.2 13.2 0 0 1 18.4 0M5.9 12.5a8.6 8.6 0 0 1 12.2 0M9 15.8a4.2 4.2 0 0 1 6 0M12 19.4h.01";
pub const CLOCK: &str = "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17zM12 7.5V12l3 2";
pub const BATTERY: &str = "M3.5 8h15v8h-15zM20.5 10.5v3";
pub const CLOUD: &str = "M7 18.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 7 11a3.75 3.75 0 0 0 0 7.5z";
pub const LENS: &str = "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13zM15.3 15.3L20 20";

pub enum Glyph {
    Path(&'static str),
    App(String, Option<Rc<Icon>>),
}

pub enum Act {
    NewWindow(String),
    Pin(String),
    Unpin(String),
    CloseWindow(isize),
    CloseAll(String),
    Jump(usize),
    Uri(&'static str),
    Settings,
    Quit,
    TaskManager,
    OpenRecycle,
    EmptyRecycle,
    OpenFolder(String),
    UnpinFolder(String),
    Mixer,
    Notifications,
    QuickSettings,
    TogglePlay,
    Next,
    Prev,
    ShowDesktop,
    SwitchKeyboard,
    Widgets,
    Search,
    OpenDrive,
    TimerToggle,
    TimerSkip,
    TimerReset,
}

pub enum Item {
    Action { label: String, glyph: Glyph, enabled: bool, act: Act },
    Header(String),
    Separator,
}

fn action(label: impl Into<String>, glyph: Glyph, act: Act) -> Item {
    Item::Action { label: label.into(), glyph, enabled: true, act }
}

fn act(label: &'static str, glyph: Glyph, act: Act) -> Item {
    action(t(label), glyph, act)
}

pub struct Menu {
    pub items: Vec<Item>,
    pub jump: Vec<JumpItem>,
    pub hover: Option<usize>,
    pub width: f32,
}

impl Menu {
    fn new(items: Vec<Item>, jump: Vec<JumpItem>) -> Menu {
        Menu { items, jump, hover: None, width: 0.0 }
    }

    pub fn height(&self) -> f32 {
        2.0 * PAD + self.items.iter().map(row_height).sum::<f32>()
    }

    pub fn rows(&self) -> Vec<D2D_RECT_F> {
        let mut y = PAD;
        self.items
            .iter()
            .map(|it| {
                let h = row_height(it);
                let r = D2D_RECT_F { left: PAD, top: y, right: self.width - PAD, bottom: y + h };
                y += h;
                r
            })
            .collect()
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.rows()
            .iter()
            .position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .filter(|&i| matches!(self.items[i], Item::Action { enabled: true, .. }))
    }

    pub fn step(&mut self, dir: isize) {
        let n = self.items.len() as isize;
        let mut i = self.hover.map_or(if dir > 0 { -1 } else { n }, |h| h as isize);
        for _ in 0..n {
            i = (i + dir).rem_euclid(n);
            if matches!(self.items[i as usize], Item::Action { enabled: true, .. }) {
                self.hover = Some(i as usize);
                return;
            }
        }
    }

    pub fn take_act(&mut self, i: usize) -> Option<Act> {
        match self.items.get_mut(i)? {
            Item::Action { enabled: true, act, .. } => Some(std::mem::replace(act, Act::Quit)),
            _ => None,
        }
    }
}

fn row_height(it: &Item) -> f32 {
    match it {
        Item::Action { .. } => ITEM_H,
        Item::Header(_) => HEADER_H,
        Item::Separator => SEP_H,
    }
}

pub fn for_app(app: &AppEntry) -> Menu {
    let id = app.windows.first().and_then(|&w| jumplist::window_app_id(w)).unwrap_or_else(|| app.key.clone());
    let jump = jumplist::load(&id, MAX_RECENT);
    let mut items = Vec::new();
    let mut section: Option<String> = None;
    for (i, j) in jump.iter().enumerate() {
        let (name, glyph) = match &j.section {
            Section::Pinned => (t("Épinglés").to_owned(), DOC),
            Section::Tasks => (t("Tâches").to_owned(), ARROW),
            Section::Recent => (t("Récents").to_owned(), DOC),
            Section::Frequent => (t("Fréquents").to_owned(), DOC),
            Section::Custom(n) => (n.clone(), DOC),
        };
        if section.as_ref() != Some(&name) {
            items.push(Item::Header(name.clone()));
            section = Some(name);
        }
        items.push(action(j.title.clone(), Glyph::Path(glyph), Act::Jump(i)));
    }
    if !items.is_empty() {
        items.push(Item::Separator);
    }
    items.push(action(app.name.clone(), Glyph::App(app.key.clone(), app.icon.clone()), Act::NewWindow(app.key.clone())));
    items.push(if app.pinned.is_some() {
        act("Détacher de la barre", Glyph::Path(UNPIN), Act::Unpin(app.key.clone()))
    } else {
        act("Épingler à la barre", Glyph::Path(PIN), Act::Pin(app.key.clone()))
    });
    match app.windows.as_slice() {
        [] => {}
        [one] => items.push(act("Fermer la fenêtre", Glyph::Path(CLOSE), Act::CloseWindow(*one))),
        many => items.push(action(
            fill_in(t("Fermer les {} fenêtres"), &[&many.len().to_string()]),
            Glyph::Path(CLOSE),
            Act::CloseAll(app.key.clone()),
        )),
    }
    Menu::new(items, jump)
}

pub fn for_bar(hit: Option<Hit>, playing: bool, task_manager: &str, timer: bool) -> Menu {
    let task_manager = || action(fill_in(t("Ouvrir {}"), &[task_manager]), Glyph::Path(ACTIVITY), Act::TaskManager);
    let mut items = match hit {
        Some(Hit::Clock) => vec![
            act("Calendrier et notifications", Glyph::Path(BELL), Act::Notifications),
            act("Paramètres de date et d'heure", Glyph::Path(CALENDAR), Act::Uri("ms-settings:dateandtime")),
        ],
        Some(Hit::SoundIcon | Hit::SoundMenu | Hit::Volume) => vec![
            act("Mélangeur de volume", Glyph::Path(SLIDERS), Act::Mixer),
            act("Paramètres du son", Glyph::Path(SPEAKER), Act::Uri("ms-settings:sound")),
        ],
        Some(Hit::Usage) => vec![task_manager()],
        Some(Hit::MusicArt | Hit::MusicInfo | Hit::Prev | Hit::Play | Hit::Next) => vec![
            act(if playing { "Pause" } else { "Lecture" }, Glyph::Path(PLAY), Act::TogglePlay),
            act("Morceau suivant", Glyph::Path(NEXT), Act::Next),
            act("Morceau précédent", Glyph::Path(PREV), Act::Prev),
        ],
        Some(Hit::ControlCenter | Hit::Desktop | Hit::Tray) => vec![
            act("Paramètres rapides", Glyph::Path(SLIDERS), Act::QuickSettings),
            act("Afficher le bureau", Glyph::Path(DESKTOP), Act::ShowDesktop),
            task_manager(),
        ],
        Some(Hit::Start) => vec![act("Paramètres Windows", Glyph::Path(GEAR), Act::Uri("ms-settings:"))],
        Some(Hit::Battery) => vec![
            act("Alimentation et batterie", Glyph::Path(BATTERY), Act::Uri("ms-settings:batterysaver")),
            act("Options d'alimentation", Glyph::Path(GEAR), Act::Uri("ms-settings:powersleep")),
        ],
        Some(Hit::Network) => vec![
            act("Réseau et Internet", Glyph::Path(WIFI), Act::Uri("ms-settings:network")),
            act("Wi-Fi", Glyph::Path(WIFI), Act::Uri("ms-settings:network-wifi")),
        ],
        Some(Hit::Disk) => vec![
            act("Ouvrir le lecteur", Glyph::Path(FOLDER), Act::OpenDrive),
            act("Stockage", Glyph::Path(GEAR), Act::Uri("ms-settings:storagesense")),
        ],
        Some(Hit::Timer) => vec![
            act(if timer { "Pause" } else { "Démarrer" }, Glyph::Path(PLAY), Act::TimerToggle),
            act("Passer", Glyph::Path(NEXT), Act::TimerSkip),
            act("Réinitialiser", Glyph::Path(RESET), Act::TimerReset),
        ],
        Some(Hit::Notifications) => vec![
            act("Centre de notifications", Glyph::Path(BELL), Act::Notifications),
            act("Paramètres des notifications", Glyph::Path(GEAR), Act::Uri("ms-settings:notifications")),
        ],
        Some(Hit::Weather) => vec![act("Widgets de Windows", Glyph::Path(CLOUD), Act::Widgets)],
        Some(Hit::Search) => vec![
            act("Rechercher", Glyph::Path(LENS), Act::Search),
            act("Paramètres de recherche", Glyph::Path(GEAR), Act::Uri("ms-settings:search")),
        ],
        Some(Hit::WorldClock) => vec![
            act("Horloge", Glyph::Path(CLOCK), Act::Uri("ms-clock:")),
            act("Paramètres de date et d'heure", Glyph::Path(CALENDAR), Act::Uri("ms-settings:dateandtime")),
        ],
        Some(Hit::Keyboard) => vec![
            act("Changer de clavier", Glyph::Path(KEYBOARD), Act::SwitchKeyboard),
            act("Langue et région", Glyph::Path(GEAR), Act::Uri("ms-settings:regionlanguage")),
        ],
        _ => Vec::new(),
    };
    if !items.is_empty() {
        items.push(Item::Separator);
    }
    items.push(act("Paramètres d'Atelier", Glyph::Path(GEAR), Act::Settings));
    items.push(act("Quitter Atelier", Glyph::Path(POWER), Act::Quit));
    Menu::new(items, Vec::new())
}

pub fn for_trash(full: bool) -> Menu {
    let empty = Item::Action { label: t("Vider la corbeille").into(), glyph: Glyph::Path(TRASH), enabled: full, act: Act::EmptyRecycle };
    Menu::new(vec![act("Ouvrir la corbeille", Glyph::Path(FOLDER), Act::OpenRecycle), empty], Vec::new())
}

pub fn for_folder(lnk: &str) -> Menu {
    Menu::new(
        vec![
            act("Ouvrir", Glyph::Path(FOLDER), Act::OpenFolder(lnk.into())),
            act("Retirer de la barre", Glyph::Path(UNPIN), Act::UnpinFolder(lnk.into())),
        ],
        Vec::new(),
    )
}

impl Bar {
    pub(in crate::bar) fn open_menu(&mut self, mut m: Menu, center: f32) {
        self.close_panels();
        self.hide_tip();
        self.close_peek();
        (self.shelf, self.shelf_wanted) = (None, None);
        if self.morph.target() != 0.0 {
            self.morph.set(0.0);
            self.kick();
        }
        self.menu_win.set_glass(true);
        m.width = self.painter.menu_width(&m);
        let rect = self.popup_rect(center, m.width, m.height());
        let s = self.scale();
        self.menu = Some(m);
        self.menu_win.show(rect, 12.0 * s, s, self.place.edge);
        self.draw_menu();
    }

    pub(in crate::bar) fn draw_menu(&mut self) {
        let (painter, menu) = (&mut self.painter, &self.menu);
        if let Some(m) = menu {
            self.menu_win.draw(self.place.dpi, |ctx| painter.paint_menu(ctx, m));
        }
    }

    pub(in crate::bar) fn close_menu(&mut self) -> Option<Menu> {
        self.menu_win.hide();
        if self.tray_menu.take().is_some() {
            self.want_tip(None);
            self.update_shown(true);
        }
        self.shelf_wanted = None;
        if self.shelf_press.take().is_some() {
            unsafe { _ = ReleaseCapture() };
        }
        if self.morph.target() != 0.0 {
            self.morph.set(0.0);
            self.kick();
        }
        let m = self.menu.take();
        if m.is_some() || self.shelf.take().is_some() {
            self.update_shown(true);
        }
        m
    }

    pub(in crate::bar) fn choose(&mut self, i: usize) {
        let Some(mut m) = self.close_menu() else { return };
        if let Some(act) = m.take_act(i) {
            self.run(act, &m.jump);
        }
    }

    pub(in crate::bar) fn run(&mut self, act: Act, jump: &[JumpItem]) {
        let app = |key: &str| self.list.apps.iter().find(|a| a.key == key);
        match act {
            Act::NewWindow(k) => app(&k).into_iter().for_each(tasks::launch_new),
            Act::Pin(k) | Act::Unpin(k) => {
                if let Some(a) = app(&k) {
                    let _ = if a.pinned.is_some() { pins::unpin(a) } else { pins::pin(a) };
                }
                self.refresh_tasks();
            }
            Act::CloseWindow(h) => tasks::close_window(h),
            Act::CloseAll(k) => app(&k).into_iter().for_each(tasks::close_all),
            Act::Jump(i) => jump.get(i).into_iter().for_each(jumplist::invoke),
            Act::Uri(u) => shell::open_uri(u),
            Act::Settings => shell::open_settings_app(),
            Act::Quit => match others::main_window().filter(|_| self.others.is_none()) {
                Some(main) => unsafe { _ = PostMessageW(Some(main), WM_CLOSE, WPARAM(0), LPARAM(0)) },
                None => post(WM_CLOSE),
            },
            Act::TaskManager => apps::open_task_manager(&self.config.task_manager),
            Act::OpenRecycle => shell::open_recycle_bin(),
            Act::EmptyRecycle => post(WM_EMPTY_TRASH),
            Act::OpenFolder(lnk) => pins::open(&lnk, &self.config.file_manager),
            Act::UnpinFolder(lnk) => {
                pins::unpin_folder(&lnk);
                self.refresh_folders();
            }
            Act::Mixer => shell::open_volume_mixer(),
            Act::Notifications => shell::open_notification_center(),
            Act::QuickSettings => shell::open_quick_settings(),
            Act::ShowDesktop => shell::show_desktop(),
            Act::SwitchKeyboard => shell::next_keyboard_layout(),
            Act::Widgets => shell::open_widgets(),
            Act::Search => shell::open_search(),
            Act::OpenDrive => self.click(Hit::Disk),
            Act::TimerToggle => self.click(Hit::Timer),
            Act::TimerSkip => {
                self.pomodoro.next(&self.styles);
                self.timer_run.set(if self.pomodoro.running() { 1.0 } else { 0.0 });
                self.kick();
                self.update_anim();
            }
            Act::TimerReset => {
                self.pomodoro = Pomodoro::new(&self.styles);
                self.timer_run.set(0.0);
                self.kick();
                self.update_anim();
            }
            Act::TogglePlay => self.media.send(Command::TogglePlayPause),
            Act::Next => self.media.send(Command::Next),
            Act::Prev => self.media.send(Command::Previous),
        }
    }

    pub(in crate::bar) fn context_menu(&mut self, hit: Option<Hit>, x: f32) {
        let playing = self.music().is_some_and(|n| n.playing);
        let m = match hit {
            Some(Hit::App(i)) => match self.list.apps.get(i) {
                Some(app) => menu::for_app(app),
                None => return,
            },
            Some(Hit::Trash) => menu::for_trash(self.trash_full),
            Some(Hit::Folder(i)) => match self.folders.get(i) {
                Some(f) => menu::for_folder(&f.lnk),
                None => return,
            },
            other => menu::for_bar(other, playing, &self.task_manager, self.pomodoro.running()),
        };
        let center = hit.map_or(x, |h| self.hit_center(h));
        self.open_menu(m, center);
    }

    pub(in crate::bar) fn handle_menu(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        if self.shelf.is_some() {
            return self.handle_shelf(msg, wp, lp);
        }
        if self.tray_menu.is_some() {
            return self.handle_tray_menu(msg, wp, lp);
        }
        match msg {
            WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => {
                self.close_menu();
            }
            WM_MOUSEMOVE => {
                let (x, y) = self.menu_win.dips(lp);
                let Some(m) = &mut self.menu else { return Some(LRESULT(0)) };
                let hover = m.hit(x, y);
                if hover != m.hover {
                    m.hover = hover;
                    self.draw_menu();
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = self.menu_win.dips(lp);
                if let Some(i) = self.menu.as_ref().and_then(|m| m.hit(x, y)) {
                    self.choose(i);
                }
            }
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                VK_ESCAPE => {
                    self.close_menu();
                }
                VK_UP | VK_DOWN => {
                    let dir = if VIRTUAL_KEY(wp.0 as u16) == VK_UP { -1 } else { 1 };
                    if let Some(m) = &mut self.menu {
                        m.step(dir);
                    }
                    self.draw_menu();
                }
                VK_RETURN | VK_SPACE => {
                    if let Some(i) = self.menu.as_ref().and_then(|m| m.hover) {
                        self.choose(i);
                    }
                }
                _ => return None,
            },
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
