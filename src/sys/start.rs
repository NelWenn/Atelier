//! What the Start menu shows from Windows: installed apps by category, pins, recent files, the account.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, OpenProcessToken, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHGetKnownFolderPath,
};
use windows::core::{HSTRING, PWSTR};

use super::i18n::{english, t};
use super::shell::shell_icon;
use super::tasks::apps_item;
use super::{Icon, apps, picture, pins};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Work,
    Create,
    Web,
    Games,
    Media,
    System,
}

// Whole words of an app's name or ID; the first list that knows one wins, System takes the rest.
const KNOWN: [(Category, &str); 5] = [
    (
        Category::Work,
        "word|winword|excel|powerpoint|powerpnt|outlook|outlookforwindows|onenote|teams|msteams|publisher|notion|\
         slack|zoom|acrobat|pdf|libreoffice|writer|calc|impress|office|todos|to do|loop|trello|asana|obsidian|\
         evernote|calendrier|calendar|courrier|mail|contacts|visio|thunderbird|bloc notes|notepad|windowsnotepad|\
         stickynotes|pense betes|wordpad|copilot|claude|chatgpt",
    ),
    (
        Category::Create,
        "visual studio|code|photoshop|illustrator|figma|blender|paint|gimp|inkscape|premiere|after effects|indesign|\
         lightroom|davinci|resolve|unity|unreal|godot|intellij|pycharm|rustrover|webstorm|android studio|sublime|git|\
         github|cursor|affinity|krita|canva|audacity|ableton|fl studio|obs|clipchamp|docker|postman|autocad|sketchup|\
         xcode|garageband|imovie",
    ),
    (
        Category::Web,
        "edge|msedge|chrome|firefox|opera|brave|vivaldi|arc|safari|internet explorer|discord|whatsapp|telegram|signal|\
         messenger|messages|skype|facetime|filezilla|transmission|qbittorrent|tor|instagram|facebook|linkedin|\
         yourphone|mobile connecte|phone link|remote desktop|bureau a distance|teamviewer|anydesk",
    ),
    (
        Category::Games,
        "steam|epic games|xbox|gamingapp|gog|battle net|riot|minecraft|roblox|ubisoft|ea|origin|solitaire|game|games|\
         jeu|jeux|playnite|league of legends|valorant|fortnite|chess|echecs",
    ),
    (
        Category::Media,
        "spotify|vlc|media player|lecteur multimedia|zunemusic|zunevideo|photos|films|movies|netflix|prime video|\
         primevideo|disney|deezer|itunes|music|musique|tv|youtube|plex|kodi|foobar2000|enregistreur|\
         windowssoundrecorder|recorder|camera|windowscamera|quicktime|podcasts|photo booth",
    ),
];

impl Category {
    pub const ALL: [Category; 6] = [Category::Work, Category::Create, Category::Web, Category::Games, Category::Media, Category::System];

    pub fn label(self) -> &'static str {
        t(match self {
            // The Pomodoro's "Travail" reads "Focus" in English.
            Category::Work if english() => "Work",
            Category::Work => "Travail",
            Category::Create => "Création",
            Category::Web => "Internet",
            Category::Games => "Jeux",
            Category::Media => "Multimédia",
            Category::System => "Système",
        })
    }

    fn of(words: &str) -> Category {
        let knows = |keys: &str| keys.split('|').any(|k| words.contains(&format!(" {k} ")));
        KNOWN.iter().find(|(_, keys)| knows(keys)).map_or(Category::System, |(c, _)| *c)
    }
}

pub struct Entry {
    pub id: String,
    pub name: String,
    pub cat: Category,
    words: String,
}

impl Entry {
    fn new(app: apps::App) -> Option<Entry> {
        const NOISE: [&str; 10] = [
            "uninstall",
            "uninstaller",
            "desinstaller",
            "desinstallation",
            "readme",
            "lisez moi",
            "release notes",
            "website",
            "manual",
            "faq",
        ];
        let words = folded(&app.name);
        if app.id.starts_with("http") || NOISE.iter().any(|n| words.contains(&format!(" {n} "))) {
            return None;
        }
        let cat = Category::of(&format!("{words}{}", folded(&app.id)));
        Some(Entry { id: app.id, name: app.name, cat, words })
    }

    pub fn rank(&self, query: &str) -> Option<u8> {
        rank(&self.words, query)
    }

    // The heading it sorts under.
    pub fn letter(&self) -> char {
        self.words[1..].chars().next().filter(char::is_ascii_alphabetic).map_or('#', |c| c.to_ascii_uppercase())
    }
}

// How well folded words answer a folded query, 0 first: their start, a word's start, their initials, every word of it,
// anywhere, then with a slip of the finger.
pub fn rank(words: &str, query: &str) -> Option<u8> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    let initials = || words.split_whitespace().filter_map(|w| w.chars().next()).collect::<String>();
    match () {
        _ if words[1..].starts_with(q) => Some(0),
        _ if words.contains(&format!(" {q}")) => Some(1),
        _ if q.len() > 1 && initials().starts_with(q) => Some(2),
        _ if q.contains(' ') && q.split(' ').all(|w| words.contains(&format!(" {w}"))) => Some(2),
        _ if words.contains(q) => Some(3),
        _ if words.split_whitespace().any(|w| slipped(w, q)) => Some(SLIP),
        _ => None,
    }
}

// The rank of what only looks like the query.
pub const SLIP: u8 = 4;

// `q` starts the word but for one letter: missing, added, wrong, or swapped with the next.
fn slipped(word: &str, q: &str) -> bool {
    let (w, q): (Vec<char>, Vec<char>) = (word.chars().collect(), q.chars().collect());
    if q.len() < 4 || w.first() != q.first() {
        return false;
    }
    let same = w.iter().zip(&q).take_while(|(a, b)| a == b).count();
    let (w, q) = (&w[same..], &q[same..]);
    let rest = |w: Option<&[char]>, q: Option<&[char]>| w.zip(q).is_some_and(|(w, q)| w.starts_with(q));
    rest(w.get(1..), Some(q))
        || rest(Some(w), q.get(1..))
        || rest(w.get(1..), q.get(1..))
        || (w.len() > 1 && q.len() > 1 && w[0] == q[1] && w[1] == q[0] && rest(w.get(2..), q.get(2..)))
}

// Lowercase words without accents, one space around each.
pub fn folded(s: &str) -> String {
    let mut out = String::from(" ");
    for c in s.chars().flat_map(char::to_lowercase) {
        let plain = match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if plain != ' ' || !out.ends_with(' ') {
            out.push(plain);
        }
    }
    if !out.ends_with(' ') || out.len() == 1 {
        out.push(' ');
    }
    out
}

pub struct Recent {
    pub path: String,
    pub name: String,
    pub when: SystemTime,
}

#[derive(Default)]
pub struct Account {
    pub name: String,
    pub picture: Option<Icon>,
}

pub enum News {
    // With the pinned ones' IDs.
    Apps(Vec<Entry>, Vec<String>),
    Recents(Vec<Recent>),
    Account(Account),
    Icon(String, Icon),
}

// Reads everything on its own thread, then the icons not held yet, the pins' first. The channel closes when done.
pub fn load(px: u32, have: HashSet<String>, out: Sender<News>, ping: Box<dyn Fn() + Send>) {
    let _ = std::thread::Builder::new().name("start menu".into()).spawn(move || {
        unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let mut entries: Vec<Entry> = apps::list().into_iter().filter_map(Entry::new).collect();
        entries.sort_by(|a, b| a.words.cmp(&b.words));
        let pins = saved_pins().unwrap_or_else(|| default_pins(&entries));
        let recents = recents();
        let mut wanted = pins.clone();
        wanted.extend(recents.iter().map(|r| r.path.clone()));
        wanted.extend(entries.iter().map(|e| e.id.clone()));
        let mut seen = have;
        wanted.retain(|k| seen.insert(k.clone()));
        let _ = out.send(News::Apps(entries, pins));
        let _ = out.send(News::Recents(recents));
        let _ = out.send(News::Account(account(px)));
        ping();
        for (i, key) in wanted.into_iter().enumerate() {
            let icon = if Path::new(&key).is_absolute() {
                shell_icon(unsafe { SHCreateItemFromParsingName(&HSTRING::from(&key), None::<&IBindCtx>) }, px)
            } else {
                shell_icon(apps_item(&key), px)
            };
            if let Some(icon) = icon
                && out.send(News::Icon(key, icon)).is_err()
            {
                break;
            }
            if i % 12 == 11 {
                ping();
            }
        }
        drop(out);
        ping();
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

const RECENTS: usize = 6;

// The newest files Windows remembers, those that still exist.
fn recents() -> Vec<Recent> {
    let dir = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Recent"));
    let mut links: Vec<(SystemTime, PathBuf)> = dir
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    links.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<Recent> = Vec::new();
    for (when, lnk) in links.into_iter().take(40) {
        let Some(path) = pins::link_path(&lnk) else { continue };
        let file = Path::new(&path);
        let Some(name) = file.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|_| file.is_file()) else { continue };
        if out.iter().all(|r| r.path != path) {
            out.push(Recent { path, name, when });
        }
        if out.len() == RECENTS {
            break;
        }
    }
    out
}

fn account(px: u32) -> Account {
    let mut buf = [0u16; 256];
    let mut n = buf.len() as u32;
    let named = unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(buf.as_mut_ptr())), &mut n) } != 0;
    let name = Some(String::from_utf16_lossy(&buf[..(n as usize).min(buf.len())])).filter(|s| named && !s.trim().is_empty());
    Account { name: name.or_else(|| std::env::var("USERNAME").ok()).unwrap_or_default(), picture: portrait(px) }
}

// Windows keeps the account's picture in several sizes: the largest, cut to a disc.
fn portrait(px: u32) -> Option<Icon> {
    let dir = PathBuf::from(std::env::var_os("PUBLIC")?).join("AccountPictures").join(sid()?);
    let files = std::fs::read_dir(dir).ok()?.flatten();
    let largest = files.filter(|f| f.path().extension().is_some()).max_by_key(|f| f.metadata().map_or(0, |m| m.len()))?;
    let mut icon = picture::picture(&largest.path().to_string_lossy(), px)?;
    let (w, h) = (icon.width as f32, icon.height as f32);
    let r = w.min(h) / 2.0;
    for (i, p) in icon.pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % icon.width) as f32 + 0.5, (i as u32 / icon.width) as f32 + 0.5);
        let k = (r + 0.5 - (x - w / 2.0).hypot(y - h / 2.0)).clamp(0.0, 1.0);
        p.iter_mut().for_each(|c| *c = (f32::from(*c) * k).round() as u8);
    }
    Some(icon)
}

fn sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let (mut buf, mut n) = ([0u64; 16], 0);
        let got = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut n);
        _ = CloseHandle(token);
        got.ok()?;
        let user = &*buf.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0 as _)));
        sid
    }
}

// Documents, Downloads, Pictures.
pub fn user_folder(i: u8) -> Option<String> {
    let id = [FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures].get(usize::from(i))?;
    let dir = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
    let s = unsafe { dir.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(dir.0 as _)) };
    s
}

fn pins_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Atelier\start-pins.txt"))
}

// App IDs, one per line; None until the user changes them.
fn saved_pins() -> Option<Vec<String>> {
    let text = std::fs::read_to_string(pins_file()?).ok()?;
    Some(text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect())
}

pub fn save_pins(ids: &[String]) {
    if let Some(file) = pins_file() {
        let _ = std::fs::write(file, ids.join("\n"));
    }
}

// Before any change: the usual apps, those installed.
fn default_pins(apps: &[Entry]) -> Vec<String> {
    const USUAL: [&str; 24] = [
        "msedge",
        "chrome",
        "firefox",
        "microsoft windows explorer",
        "outlook",
        "outlookforwindows",
        "winword",
        "excel",
        "powerpnt",
        "windows photos",
        "spotify",
        "discord",
        "immersivecontrolpanel",
        "windowsstore",
        "windowscalculator",
        "windowsnotepad",
        "microsoft paint",
        "windowsterminal",
        "zunemusic",
        "windowsalarms",
        "windowscamera",
        "todos",
        "visual studio code",
        "steam",
    ];
    let named = |k: &str| apps.iter().find(|a| format!("{}{}", a.words, folded(&a.id)).contains(&format!(" {k} ")));
    let mut out: Vec<String> = Vec::new();
    for id in USUAL.iter().filter_map(|k| named(k)).map(|a| &a.id) {
        if out.len() < 18 && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str) -> Option<Entry> {
        Entry::new(apps::App { id: id.into(), name: name.into(), exe: None })
    }

    #[test]
    fn apps_are_sorted_found_and_filtered() {
        let cat = |id: &str, name: &str| entry(id, name).map(|e| e.cat);
        assert_eq!(cat("Microsoft.Office.WINWORD.EXE.15", "Word"), Some(Category::Work));
        assert_eq!(cat("x", "Visual Studio Code"), Some(Category::Create));
        assert_eq!(cat("MSEdge", "Microsoft Edge"), Some(Category::Web));
        assert_eq!(cat("Microsoft.ZuneMusic_8wekyb3d8bbwe!App", "Lecteur multimédia"), Some(Category::Media));
        assert_eq!(cat("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculatrice"), Some(Category::System));
        assert_eq!(cat("x", "Désinstaller Foo"), None);
        let rank = |name: &str, q: &str| entry("x", name).and_then(|e| e.rank(folded(q).trim()));
        assert_eq!(rank("Éditeur vidéo", "edi"), Some(0));
        assert_eq!(rank("Visual Studio Code", "code"), Some(1));
        assert_eq!(rank("Visual Studio Code", "vsc"), Some(2));
        assert_eq!(rank("Firefox", "fox"), Some(3));
        assert_eq!(rank("Firefox", "word"), None);
        assert_eq!(rank("Visual Studio Code", "code visual"), Some(2));
        for typo in ["chorme", "chrme", "chroome", "chrime"] {
            assert_eq!(rank("Google Chrome", typo), Some(SLIP), "{typo}");
        }
        assert_eq!(rank("Google Chrome", "cherry"), None);
        assert_eq!(folded(""), "  ");
    }
}
