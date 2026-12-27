//! Files by name: an index read in the background, answering as it grows, gone from memory once the launcher rests.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant, UNIX_EPOCH};

use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, KF_FLAG_DEFAULT,
    SHCreateItemFromParsingName, SHGetKnownFolderPath,
};
use windows::core::HSTRING;

use super::Icon;
use super::shell::shell_icon;
use super::start::folded;

const DRIVE_FIXED: u32 = 3;
// Kept this long after the last question.
const REST: Duration = Duration::from_secs(300);
// Older than this when the launcher opens, the index is read again.
const STALE: Duration = Duration::from_secs(60);
const MOST: usize = 400_000;
const SHOWN: usize = 8;

#[derive(Clone)]
pub struct File {
    pub path: String,
    pub name: String,
    pub folder: bool,
}

pub enum News {
    // The files that answer the question of this number.
    Found(u32, Vec<File>),
    Icon(String, Icon),
}

enum Ask {
    Refresh,
    Find(u32, String),
    Icon(String, String),
}

pub struct Finder {
    ask: Sender<Ask>,
    news: Receiver<News>,
    pub everywhere: bool,
}

impl Finder {
    pub fn start(everywhere: bool, px: u32, ping: Box<dyn Fn() + Send>) -> Finder {
        let ((ask, asked), (out, news)) = (channel(), channel());
        let _ = std::thread::Builder::new().name("files".into()).spawn(move || {
            unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            serve(&asked, &out, &*ping, everywhere, px);
            if com {
                unsafe { CoUninitialize() };
            }
        });
        Finder { ask, news, everywhere }
    }

    // False once it has gone to rest: start another.
    pub fn refresh(&self) -> bool {
        self.ask.send(Ask::Refresh).is_ok()
    }

    // `query`: folded words.
    pub fn find(&self, number: u32, query: String) {
        let _ = self.ask.send(Ask::Find(number, query));
    }

    // It comes as news, unless it already did.
    pub fn want_icon(&self, f: &File) {
        let _ = self.ask.send(Ask::Icon(icon_key(f), f.path.clone()));
    }

    pub fn news(&self) -> Option<News> {
        self.news.try_recv().ok()
    }
}

// Files of a kind share an icon; programs, shortcuts and folders have their own.
pub fn icon_key(f: &File) -> String {
    let kind = Path::new(&f.path).extension().map(|e| e.to_string_lossy().to_lowercase());
    match kind {
        _ if f.folder => f.path.clone(),
        Some(k) if !matches!(k.as_str(), "exe" | "lnk" | "url" | "ico") => format!(".{k}"),
        Some(_) => f.path.clone(),
        None => ".".into(),
    }
}

fn serve(asked: &Receiver<Ask>, out: &Sender<News>, ping: &dyn Fn(), everywhere: bool, px: u32) {
    let mut index = Index::default();
    let mut walk = Some(Walk::new(everywhere));
    let (mut begun, mut read, mut rest) = (Instant::now(), Instant::now(), STALE);
    let mut last: Option<(u32, String)> = None;
    let mut told = Instant::now();
    let mut held: HashSet<String> = HashSet::new();
    let mut icons: VecDeque<(String, String)> = VecDeque::new();
    loop {
        let mut due = false;
        loop {
            let busy = walk.is_some() || !icons.is_empty() || due;
            let ask = if busy {
                asked.try_recv().map_err(|e| e == TryRecvError::Disconnected)
            } else {
                asked.recv_timeout(REST).map_err(|_| true)
            };
            match ask {
                Ok(Ask::Refresh) => {
                    if walk.is_none() && read.elapsed() > rest {
                        (walk, begun) = (Some(Walk::new(everywhere)), Instant::now());
                    }
                }
                // Only the newest question counts, and the icons of its answer.
                Ok(Ask::Find(n, q)) => {
                    icons.clear();
                    (last, due) = (Some((n, q)), true);
                }
                Ok(Ask::Icon(key, path)) => {
                    if !held.contains(&key) {
                        icons.push_back((key, path));
                    }
                }
                Err(true) => return,
                Err(false) => break,
            }
        }
        if let Some(w) = &mut walk {
            let end = Instant::now() + Duration::from_millis(8);
            while Instant::now() < end && w.step() {}
            let done = w.done();
            // The first reading answers as it goes; a later one, once it is whole.
            if done && let Some(w) = walk.take() {
                (index, read) = (w.index, Instant::now());
                // Slow folders, as on a network share, are read less often.
                rest = STALE.max(begun.elapsed() * 20);
            }
            due |= done || (index.files.is_empty() && told.elapsed() > Duration::from_millis(250));
        }
        if due && let Some((n, q)) = &last {
            told = Instant::now();
            let from = walk.as_ref().map(|w| &w.index).filter(|_| index.files.is_empty()).unwrap_or(&index);
            let found = from.find(q);
            if out.send(News::Found(*n, found)).is_err() {
                return;
            }
            ping();
        } else if let Some((key, path)) = icons.pop_front()
            && held.insert(key.clone())
            && let Some(icon) = shell_icon(unsafe { SHCreateItemFromParsingName(&HSTRING::from(&path), None::<&IBindCtx>) }, px)
        {
            if out.send(News::Icon(key, icon)).is_err() {
                return;
            }
            ping();
        }
    }
}

#[derive(Default)]
struct Index {
    // Each file's folded name, then its name.
    text: String,
    files: Vec<Entry>,
    dirs: Vec<PathBuf>,
}

struct Entry {
    at: u32,
    folded: u16,
    name: u16,
    dir: u32,
    when: u32,
    folder: bool,
}

impl Index {
    fn add(&mut self, dir: u32, name: &str, folder: bool, when: u32) {
        let words = folded(name);
        let (Ok(at), Ok(long), Ok(len)) = (u32::try_from(self.text.len()), u16::try_from(words.len()), u16::try_from(name.len())) else {
            return;
        };
        self.text.push_str(&words);
        self.text.push_str(name);
        self.files.push(Entry { at, folded: long, name: len, dir, when, folder });
    }

    // Names that hold every word, those that start with the query first, then the most recently changed.
    fn find(&self, query: &str) -> Vec<File> {
        let query = query.trim();
        let words: Vec<&str> = query.split(' ').filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(u8, u32, u32)> = Vec::new();
        for (i, f) in self.files.iter().enumerate() {
            let name = &self.text[f.at as usize..][..usize::from(f.folded)];
            if words.iter().all(|w| name.contains(w)) {
                let starts = |w: &str| name.match_indices(w).any(|(at, _)| name.as_bytes()[at - 1] == b' ');
                let rank = if name[1..].starts_with(query) { 0 } else { u8::from(!words.iter().all(|w| starts(w))) + 1 };
                hits.push((rank, u32::MAX - f.when, i as u32));
            }
        }
        if hits.len() > SHOWN {
            hits.select_nth_unstable(SHOWN);
            hits.truncate(SHOWN);
        }
        hits.sort_unstable();
        hits.into_iter().map(|(.., i)| self.file(&self.files[i as usize])).collect()
    }

    fn file(&self, f: &Entry) -> File {
        let name = &self.text[f.at as usize + usize::from(f.folded)..][..usize::from(f.name)];
        let path = self.dirs[f.dir as usize].join(name).to_string_lossy().into_owned();
        let link = [".lnk", ".url"].iter().find_map(|x| name.strip_suffix(x));
        File { path, name: link.unwrap_or(name).to_owned(), folder: f.folder }
    }
}

// Reads the folders level by level: what is near the top is found first.
struct Walk {
    index: Index,
    todo: VecDeque<PathBuf>,
    roots: HashSet<PathBuf>,
}

impl Walk {
    fn new(everywhere: bool) -> Walk {
        let todo: VecDeque<PathBuf> = roots(everywhere).into();
        Walk { index: Index::default(), roots: todo.iter().cloned().collect(), todo }
    }

    fn done(&self) -> bool {
        self.todo.is_empty() || self.index.files.len() >= MOST
    }

    // One folder; false when none is left.
    fn step(&mut self) -> bool {
        const HIDDEN: u32 = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;
        const SKIPPED: [&str; 8] =
            ["node_modules", "__pycache__", "appdata", "windows", "program files", "program files (x86)", "programdata", "windows.old"];
        if self.done() {
            return false;
        }
        let Some(dir) = self.todo.pop_front() else { return false };
        let Ok(entries) = fs::read_dir(&dir) else { return true };
        let id = self.index.dirs.len() as u32;
        for e in entries.flatten() {
            let (Ok(meta), name) = (e.metadata(), e.file_name()) else { continue };
            let name = name.to_string_lossy();
            let folder = meta.is_dir();
            if meta.file_attributes() & HIDDEN != 0 || name.starts_with(['.', '$', '~']) {
                continue;
            }
            if folder && !meta.is_symlink() {
                let path = e.path();
                // A root has its own place in the queue, and its own action.
                if self.roots.contains(&path) || SKIPPED.iter().any(|s| name.eq_ignore_ascii_case(s)) {
                    continue;
                }
                self.todo.push_back(path);
            }
            let when = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as u32);
            self.index.add(id, &name, folder, when);
        }
        self.index.dirs.push(dir);
        true
    }
}

// The user's folders, wherever they were moved, then the whole profile; every fixed disk when asked.
fn roots(everywhere: bool) -> Vec<PathBuf> {
    let known = [FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos];
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    for id in &known {
        if let Ok(dir) = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) } {
            if let Ok(s) = unsafe { dir.to_string() } {
                add(s.into());
            }
            unsafe { CoTaskMemFree(Some(dir.0 as _)) };
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        add(home.into());
    }
    if everywhere {
        let drives = unsafe { GetLogicalDrives() };
        for letter in (0..26u8).filter(|i| drives & (1 << i) != 0).map(|i| char::from(b'A' + i)) {
            let root = format!("{letter}:\\");
            if unsafe { GetDriveTypeW(&HSTRING::from(&root)) } == DRIVE_FIXED {
                add(root.into());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_by_their_words_best_first() {
        let mut index = Index::default();
        index.dirs.push(PathBuf::from("C:\\x"));
        for (name, when) in
            [("Mon budget.xlsx", 9), ("Budget 2025.xlsx", 5), ("Budget 2026.xlsx", 7), ("Rapport d'été.pdf", 1), ("Jeu.lnk", 1)]
        {
            index.add(0, name, false, when);
        }
        let find = |q: &str| index.find(&folded(q)).into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(find("budg"), ["Budget 2026.xlsx", "Budget 2025.xlsx", "Mon budget.xlsx"]);
        assert_eq!(find("2025 budget"), ["Budget 2025.xlsx"]);
        assert_eq!(find("ete pdf"), ["Rapport d'été.pdf"]);
        assert_eq!(find("jeu"), ["Jeu"]);
        assert!(find("").is_empty() && find("zzz").is_empty());
    }
}
