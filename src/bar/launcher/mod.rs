//! The launcher: a bar of glass over everything (apps, files, sums, actions, the Web), opened by a shortcut.

mod commands;
mod field;
mod input;
mod page;
// For the settings' live preview.
mod preview;
mod window;

pub use preview::{launcher_glass, launcher_size, paint_launcher, warm};

use super::center::{Item, icon};
use super::start::Data;
use super::*;
use crate::sys::calc::{self, Answer};
use crate::sys::files::{File, Finder, News, icon_key};
use crate::sys::habits::Habits;
use crate::sys::start::{self as source, SLIP, folded};
use commands::COMMANDS;
use field::Field;
use std::collections::HashSet;
use std::path::Path;

const FIELD: f32 = 64.0;
const ROW: f32 = 50.0;
const SUM: f32 = 88.0;
const FOOT: f32 = 42.0;
// Around the rows.
const PAD: f32 = 8.0;
const ROOM: f32 = 7.5 * ROW;
const TALLEST: f32 = FIELD + ROOM + FOOT;

const GROW: Spring = Spring { response: 0.32, damping: 0.86 };
const GLIDE: Spring = Spring { response: 0.24, damping: 0.88 };
const APPEAR: Spring = Spring { response: 0.2, damping: 1.0 };
const CARET: Spring = Spring { response: 0.12, damping: 1.0 };

type Icons = HashMap<String, (Rc<str>, Rc<Icon>)>;

#[derive(Default)]
pub(in crate::bar) struct Launcher {
    win: Option<Popup>,
    open: Option<Session>,
    finder: Option<Finder>,
    habits: Habits,
    icons: Icons,
}

#[derive(Clone, Copy)]
struct Look {
    width: f32,
    opacity: f32,
    corner: f32,
    suggest: bool,
    files: bool,
    everywhere: bool,
    calc: bool,
    actions: bool,
    // Its name and what comes before the words.
    web: Option<(&'static str, &'static str)>,
}

impl Look {
    fn of(cfg: &Config) -> Look {
        let num = |key: &str, default: f32| cfg.opt("launcher", key).parse::<f32>().unwrap_or(default);
        let on = |key: &str| cfg.flag("launcher", key);
        Look {
            width: num("width", 680.0),
            opacity: num("opacity", 62.0) / 100.0,
            corner: num("corner", 24.0),
            suggest: on("suggest"),
            files: on("files"),
            everywhere: cfg.opt("launcher", "where") == "all",
            calc: on("calc"),
            actions: on("actions"),
            web: match cfg.opt("launcher", "web") {
                _ if !on("online") => None,
                "duckduckgo" => Some(("DuckDuckGo", "https://duckduckgo.com/?q=")),
                "bing" => Some(("Bing", "https://www.bing.com/search?q=")),
                "qwant" => Some(("Qwant", "https://www.qwant.com/?q=")),
                _ => Some(("Google", "https://www.google.com/search?q=")),
            },
        }
    }
}

#[derive(Clone)]
enum What {
    Sum(Answer),
    App(usize),
    File(File),
    Command(usize),
    Link(String),
    Web,
    Act(Act),
}

impl What {
    fn high(&self) -> f32 {
        if matches!(self, What::Sum(_)) { SUM } else { ROW }
    }
}

// What can be done with a result: the first is what Enter does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Act {
    Open,
    New,
    Admin,
    Pin,
    Reveal,
    Copy,
}

struct Row {
    key: String,
    what: What,
    y: Value,
    show: Value,
    // Where it comes from as it appears.
    from: (f32, f32),
}

// The result whose actions show.
struct About {
    key: String,
    name: String,
    what: What,
}

struct Session {
    look: Look,
    dpi: f32,
    field: Field,
    rows: Vec<Row>,
    // Fading out as the list closes.
    gone: Vec<Row>,
    files: Vec<File>,
    number: u32,
    about: Option<About>,
    sel: usize,
    sel_y: Value,
    sel_h: Value,
    scroll: Value,
    tall: Value,
    caret: Value,
    // The window that had the keyboard.
    back: HWND,
    pointer: Option<(f32, f32)>,
    items: Vec<Item<()>>,
}

impl Session {
    fn new(look: Look, dpi: f32, back: HWND) -> Session {
        Session {
            look,
            dpi,
            field: Field::default(),
            rows: Vec::new(),
            gone: Vec::new(),
            files: Vec::new(),
            number: 0,
            about: None,
            sel: 0,
            sel_y: Value::dip(0.0, GLIDE),
            sel_h: Value::dip(ROW, GLIDE),
            scroll: Value::dip(0.0, GLIDE),
            tall: Value::dip(FIELD, GROW),
            caret: Value::dip(0.0, CARET),
            back,
            pointer: None,
            items: Vec::new(),
        }
    }

    fn step(&mut self, dt: f32) -> bool {
        let one = [&mut self.sel_y, &mut self.sel_h, &mut self.scroll, &mut self.tall, &mut self.caret];
        let rows = self.rows.iter_mut().chain(&mut self.gone).flat_map(|r| [&mut r.y, &mut r.show]);
        let moving = one.into_iter().chain(rows).fold(false, |m, v| v.step(dt) | m);
        self.gone.retain(|r| r.show.moving());
        moving
    }

    fn length(&self) -> f32 {
        self.rows.iter().map(|r| r.what.high()).sum()
    }

    // The list's visible height.
    fn room(&self) -> f32 {
        self.length().min(ROOM - 2.0 * PAD)
    }

    // The rows now shown: those already there glide to their place, the others appear.
    fn set_rows(&mut self, found: Vec<(String, What)>, from: (f32, f32)) {
        let mut old = std::mem::take(&mut self.rows);
        let first = old.is_empty();
        let mut y = 0.0;
        for (key, what) in found {
            let high = what.high();
            let row = match old.iter().position(|r| r.key == key) {
                Some(i) => {
                    let mut row = old.swap_remove(i);
                    row.what = what;
                    row.y.set(y);
                    row
                }
                None => {
                    let mut show = Value::new(0.0, APPEAR);
                    show.set(1.0);
                    Row { key, what, y: Value::dip(y, GLIDE), show, from }
                }
            };
            self.rows.push(row);
            y += high;
        }
        self.gone.clear();
        if self.rows.is_empty() {
            old.iter_mut().for_each(|r| r.show.set(0.0));
            self.gone = old;
            return self.tall.set(FIELD);
        }
        self.sel = self.sel.min(self.rows.len() - 1);
        self.tall.set(FIELD + self.room() + 2.0 * PAD + FOOT);
        self.aim();
        if first {
            self.sel_y.snap(self.sel_y.target());
            self.sel_h.snap(self.sel_h.target());
            self.scroll.snap(self.scroll.target());
        }
    }

    // The highlight to the selected row, and the list along with it.
    fn aim(&mut self) {
        let Some(row) = self.rows.get(self.sel) else { return };
        let (y, high, room) = (row.y.target(), row.what.high(), self.room());
        self.sel_y.set(y);
        self.sel_h.set(high);
        let scroll = self.scroll.target().min(y).max(y + high - room);
        self.scroll.set(scroll.clamp(0.0, (self.length() - room).max(0.0)));
    }

    fn select(&mut self, by: i32) {
        let n = self.rows.len() as i32;
        if n > 0 {
            self.sel = (self.sel as i32 + by).rem_euclid(n) as usize;
            self.aim();
        }
    }

    fn row_at(&self, y: f32) -> Option<usize> {
        let at = y - FIELD - PAD;
        let list = at + self.scroll.get();
        let holds = |r: &Row| (r.y.target()..r.y.target() + r.what.high()).contains(&list);
        self.rows.iter().position(holds).filter(|_| (0.0..self.room()).contains(&at))
    }

    fn find(&mut self, all: &Sources) {
        let from = if self.about.is_some() { (14.0, 0.0) } else { (0.0, 5.0) };
        // The apps may have been read again since.
        if let Some(About { key, what: What::App(i), .. }) = &mut self.about
            && let Some(now) = all.data.apps.iter().position(|a| key.strip_prefix("app:") == Some(&a.id))
        {
            *i = now;
        }
        let found = match &self.about {
            Some(a) => acts(&a.what, all).into_iter().enumerate().map(|(i, a)| (format!("act:{i}"), What::Act(a))).collect(),
            None if self.field.text().trim().is_empty() => {
                if self.look.suggest {
                    all.suggestions()
                } else {
                    Vec::new()
                }
            }
            None => self.answers(all),
        };
        self.set_rows(found, from);
    }

    // A sum or an address first, then apps and actions by how well they answer and how often they serve, files, the Web.
    fn answers(&mut self, all: &Sources) -> Vec<(String, What)> {
        let text = self.field.text().trim();
        let query = folded(text);
        let mut out = Vec::new();
        if self.look.calc
            && let Some(sum) = calc::answer(text)
        {
            out.push(("=".into(), What::Sum(sum)));
        }
        if let Some(url) = address(text) {
            out.push(("link".into(), What::Link(url)));
        } else if let Some(file) = typed_path(text) {
            out.push((format!("file:{}", file.path), What::File(file)));
        }

        let apps =
            all.data.apps.iter().enumerate().filter_map(|(i, a)| Some((a.rank(&query)?, 0.0, format!("app:{}", a.id), What::App(i))));
        let actions = self.look.actions && query.trim().chars().count() > 1;
        let actions = COMMANDS.iter().enumerate().filter(|_| actions);
        let actions = actions.filter_map(|(i, c)| Some((c.rank(&query)?, 0.4, format!("do:{}", c.id), What::Command(i))));
        let mut best: Vec<(f64, u8, String, What)> = apps
            .chain(actions)
            .map(|(rank, late, key, what)| {
                let used = (all.habits.weight(&key).ln_1p() * 0.7).min(2.5);
                (f64::from(rank) + late - used, rank, key, what)
            })
            .collect();
        // What only looks like the words shows when nothing else answers.
        if best.iter().any(|b| b.1 < SLIP) {
            best.retain(|b| b.1 < SLIP);
        }
        best.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(best.into_iter().take(6).map(|(.., key, what)| (key, what)));

        let named: HashSet<String> = out.iter().filter_map(|(_, w)| all.app(w)).map(|a| folded(&a.name)).collect();
        self.files.retain(|f| {
            let name = folded(&f.name) + &folded(&f.path);
            query.split_whitespace().all(|w| name.contains(w))
        });
        for f in self.files.iter().filter(|f| !named.contains(&folded(&f.name))) {
            let key = format!("file:{}", f.path);
            if out.iter().all(|(k, _)| *k != key) {
                out.push((key, What::File(f.clone())));
            }
        }
        if self.look.web.is_some() {
            out.push(("web".into(), What::Web));
        }
        out
    }
}

// Where results come from.
struct Sources<'a> {
    data: &'a Data,
    habits: &'a Habits,
    icons: &'a Icons,
    list: &'a [tasks::AppEntry],
}

impl<'a> Sources<'a> {
    fn app(&self, what: &What) -> Option<&'a source::Entry> {
        if let What::App(i) = what { self.data.apps.get(*i) } else { None }
    }

    // Its front window, when it runs.
    fn window(&self, what: &What) -> Option<isize> {
        let id = &self.app(what)?.id;
        let same = |a: &&tasks::AppEntry| a.key.eq_ignore_ascii_case(id) || a.aumid.as_ref().is_some_and(|k| k.eq_ignore_ascii_case(id));
        self.list.iter().find(same)?.windows.first().copied()
    }

    fn name(&self, what: &What) -> String {
        match what {
            What::App(_) => self.app(what).map(|a| a.name.clone()).unwrap_or_default(),
            What::File(f) => f.name.clone(),
            What::Command(i) => t(COMMANDS[*i].name).to_owned(),
            What::Sum(a) => a.shown.clone(),
            What::Link(url) => url.clone(),
            What::Web | What::Act(_) => String::new(),
        }
    }

    // The most used, completed with the Start menu's pins.
    fn suggestions(&self) -> Vec<(String, What)> {
        let what = |key: &str| {
            let (kind, id) = key.split_once(':')?;
            Some(match kind {
                "app" => What::App(self.data.apps.iter().position(|a| a.id == id)?),
                "do" => What::Command(COMMANDS.iter().position(|c| c.id == id)?),
                "file" => What::File(file_at(id)?),
                _ => return None,
            })
        };
        let mut out: Vec<(String, What)> = self.habits.top(12).into_iter().filter_map(|k| Some((k.to_owned(), what(k)?))).take(5).collect();
        for i in &self.data.pinned {
            let key = format!("app:{}", self.data.apps[*i].id);
            if out.len() < 5 && out.iter().all(|(k, _)| *k != key) {
                out.push((key, What::App(*i)));
            }
        }
        out
    }
}

fn acts(what: &What, all: &Sources) -> Vec<Act> {
    match what {
        What::App(_) if all.window(what).is_some() => vec![Act::Open, Act::New, Act::Admin, Act::Pin],
        What::App(_) => vec![Act::Open, Act::Admin, Act::Pin],
        What::File(_) => vec![Act::Open, Act::Reveal, Act::Copy],
        What::Link(_) => vec![Act::Open, Act::Copy],
        What::Sum(_) => vec![Act::Copy],
        What::Command(_) | What::Web => vec![Act::Open],
        What::Act(_) => Vec::new(),
    }
}

// A file by its path. A network path is trusted: asking for it could hang.
fn file_at(path: &str) -> Option<File> {
    let p = Path::new(path);
    let folder = if path.starts_with(r"\\") { p.extension().is_none() } else { std::fs::metadata(p).ok()?.is_dir() };
    let name = p.file_name().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned());
    Some(File { path: path.to_owned(), name, folder })
}

// C:\...
fn typed_path(text: &str) -> Option<File> {
    let path = text.trim_matches('"');
    let b = path.as_bytes();
    (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
        .then(|| file_at(&path.replace('/', "\\")))?
}

// "github.com/x", "https://…": a page to open rather than words to search.
fn address(text: &str) -> Option<String> {
    const ENDS: [&str; 24] = [
        "com", "fr", "net", "org", "io", "dev", "app", "gg", "tv", "be", "ch", "ca", "eu", "uk", "de", "es", "it", "ai", "co", "me",
        "info", "xyz", "lu", "gouv",
    ];
    if text.contains(char::is_whitespace) || text.contains(['"', '\\']) {
        return None;
    }
    let low = text.to_lowercase();
    if let Some(rest) = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://")) {
        return rest.contains('.').then(|| text.to_owned());
    }
    let host = low.split(['/', '?', '#']).next()?.split(':').next()?;
    let (name, end) = host.rsplit_once('.')?;
    let plain = !name.is_empty() && host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-'));
    (plain && !host.contains("..") && ENDS.contains(&end)).then(|| format!("https://{text}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_told_from_words() {
        assert_eq!(address("github.com/NelWenn").as_deref(), Some("https://github.com/NelWenn"));
        assert_eq!(address("http://a.b").as_deref(), Some("http://a.b"));
        for words in ["readme.md", "photo", "a b.com", ".com", "me@site.com", "file:///x.com", "12.5"] {
            assert_eq!(address(words), None, "{words}");
        }
    }

    #[test]
    fn rows_keep_their_place_and_the_selection_stays_in_view() {
        let mut s = Session::new(Look::of(&Config::default()), 96.0, HWND::default());
        let rows = |n: usize| (0..n).map(|i| (i.to_string(), What::Web)).collect::<Vec<_>>();
        s.set_rows(rows(12), (0.0, 0.0));
        assert_eq!(s.tall.target(), TALLEST);
        s.select(-1);
        assert_eq!((s.sel, s.scroll.target()), (11, 12.0 * ROW - s.room()));
        s.set_rows(rows(2), (0.0, 0.0));
        assert_eq!((s.sel, s.scroll.target()), (1, 0.0));
        s.set_rows(Vec::new(), (0.0, 0.0));
        assert_eq!((s.tall.target(), s.gone.len()), (FIELD, 2));
    }
}
