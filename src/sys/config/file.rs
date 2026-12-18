//! Reads and writes config.ini: unknown keys and bad values are ignored, missing ones keep their default.

use std::fs;
use std::path::PathBuf;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, PostMessageW, RegisterWindowMessageW};
use windows::core::{PCWSTR, w};

use super::options::valid;
use super::{
    Centering, Compact, Config, Edge, FOLDER_COLORS, FOLDER_ICONS, GLASS_MAX, Item, Language, MARGIN_MAX, SIZE_MAX, SIZE_MIN, Screens,
    Visibility, Widget, options_of,
};

impl Config {
    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        let (mut left, mut right, mut layout, mut placed_seps) = (None, None, None, false);
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let flag = || match value {
                "true" | "1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            };
            match key.trim() {
                "layout" => layout = Some(items(value)),
                "layout_v" => placed_seps = value == "2",
                "left" => left = Some(widgets(value)),
                "right" => right = Some(widgets(value)),
                "clock_seconds" => c.clock_seconds = flag().unwrap_or(c.clock_seconds),
                "spotify" => c.spotify = flag().unwrap_or(c.spotify),
                "youtube" => c.youtube = flag().unwrap_or(c.youtube),
                "sound_compact" => {
                    if let Some(m) = [Compact::Auto, Compact::Always, Compact::Never].into_iter().find(|m| m.key() == value) {
                        c.sound_compact = m;
                    }
                }
                "accent" => c.accent = hex(value).unwrap_or(c.accent),
                "accent2" => c.accent2 = hex(value),
                "glass" => c.glass = number(value, 0.0, GLASS_MAX).unwrap_or(c.glass),
                "size" => c.size = number(value, SIZE_MIN, SIZE_MAX).unwrap_or(c.size),
                "margin" => c.margin = number(value, 0.0, MARGIN_MAX).unwrap_or(c.margin),
                "edge" => c.edge = Edge::ALL.into_iter().find(|e| e.key() == value).unwrap_or(c.edge),
                "visibility" => c.visibility = Visibility::ALL.into_iter().find(|v| v.key() == value).unwrap_or(c.visibility),
                "centering" => c.centering = Centering::ALL.into_iter().find(|v| v.key() == value).unwrap_or(c.centering),
                "language" => c.language = Language::ALL.into_iter().find(|v| v.key() == value).unwrap_or(c.language),
                "instant" => c.instant = value == "true",
                "screens" => {
                    c.screens = match value {
                        "primary" => Screens::Primary,
                        "all" => Screens::All,
                        list => {
                            let mut names: Vec<String> = Vec::new();
                            for n in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                                if !names.iter().any(|m| m.eq_ignore_ascii_case(n)) {
                                    names.push(n.to_owned());
                                }
                            }
                            if names.is_empty() { Screens::Primary } else { Screens::Only(names) }
                        }
                    }
                }
                "file_manager" => c.file_manager = value.to_owned(),
                k if k.starts_with("folderlook.") => {
                    let name = &k["folderlook.".len()..];
                    if let Some((icon, colour)) = value.split_once(',')
                        && FOLDER_ICONS.iter().any(|(v, _)| *v == icon)
                        && FOLDER_COLORS.iter().any(|(v, _)| *v == colour)
                        && !name.is_empty()
                    {
                        c.folder_looks.insert(name.to_owned(), (icon.to_owned(), colour.to_owned()));
                    }
                }
                k if k.contains('.') => {
                    let (owner, name) = k.split_once('.').unwrap_or_default();
                    if let Some(o) = options_of(owner).iter().find(|o| o.key == name)
                        && valid(o, value)
                    {
                        c.opts.insert(format!("{owner}.{name}"), value.to_owned());
                    }
                }
                "task_manager" => c.task_manager = value.to_owned(),
                _ => {}
            }
        }
        let parsed = layout.is_some() || left.is_some() || right.is_some();
        match layout {
            Some(l) => c.layout = l,
            // Files from before `layout`: rebuilt from the left and right lists.
            None if left.is_some() || right.is_some() => {
                let left = left.unwrap_or(c.left.clone());
                let right: Vec<Widget> = right.unwrap_or(c.right.clone()).into_iter().filter(|w| !left.contains(w)).collect();
                c.layout = [Item::Start]
                    .into_iter()
                    .chain(left.into_iter().map(Item::Widget))
                    .chain([Item::Apps, Item::Clock])
                    .chain(right.into_iter().map(Item::Widget))
                    .collect();
            }
            None => {}
        }
        // Files from before placed separators: put them where the bar drew them.
        if parsed && !placed_seps && !c.layout.iter().any(|i| matches!(i, Item::Separator(_))) {
            let at = |c: &Config, item: Item| c.layout.iter().position(|&i| i == item);
            if let Some(k) = at(&c, Item::Clock) {
                c.layout.insert(k + 1, Item::Separator(2));
                c.layout.insert(k, Item::Separator(1));
            }
            if let Some(k) = at(&c, Item::Widget(Widget::Folders)) {
                c.layout.insert(k, Item::Separator(3));
            }
        }
        c.fix_layout();
        c
    }

    pub fn serialize(&self) -> String {
        let [r, g, b] = self.accent;
        let accent2 = self.accent2.map_or(String::new(), |[r, g, b]| format!("{r:02X}{g:02X}{b:02X}"));
        let screens = match &self.screens {
            Screens::Primary => "primary".to_owned(),
            Screens::All => "all".to_owned(),
            Screens::Only(names) => names.iter().map(|n| line(n)).collect::<Vec<_>>().join(","),
        };
        format!(
            "layout={}\nlayout_v=2\nclock_seconds={}\nsound_compact={}\naccent={r:02X}{g:02X}{b:02X}\naccent2={accent2}\nglass={}\nspotify={}\nyoutube={}\n\
             edge={}\nscreens={}\nsize={}\nmargin={}\nvisibility={}\ncentering={}\nlanguage={}\ninstant={}\nfile_manager={}\ntask_manager={}\n",
            self.layout.iter().map(|i| i.key().into_owned()).collect::<Vec<_>>().join(","),
            self.clock_seconds,
            self.sound_compact.key(),
            self.glass,
            self.spotify,
            self.youtube,
            self.edge.key(),
            if screens.is_empty() { "primary".to_owned() } else { screens },
            self.size,
            self.margin,
            self.visibility.key(),
            self.centering.key(),
            self.language.key(),
            self.instant,
            line(&self.file_manager),
            line(&self.task_manager),
        ) + &self.opts.iter().map(|(k, v)| format!("{k}={}\n", line(v))).collect::<String>()
            + &self.folder_looks.iter().map(|(n, (i, c))| format!("folderlook.{}={i},{c}\n", line(n))).collect::<String>()
    }
}

fn items(value: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for name in value.split(',').map(str::trim) {
        let item = match name {
            "start" => Some(Item::Start),
            "apps" => Some(Item::Apps),
            "clock" => Some(Item::Clock),
            n if n.starts_with("sep") => n[3..].parse::<u8>().ok().filter(|&k| k > 0).map(Item::Separator),
            n => Widget::ALL.into_iter().find(|w| w.key() == n).map(Item::Widget),
        };
        if let Some(i) = item.filter(|i| !out.contains(i)) {
            out.push(i);
        }
    }
    out
}

fn widgets(value: &str) -> Vec<Widget> {
    let mut out = Vec::new();
    for name in value.split(',').map(str::trim) {
        if let Some(w) = Widget::ALL.into_iter().find(|w| w.key() == name)
            && !out.contains(&w)
        {
            out.push(w);
        }
    }
    out
}

fn number(value: &str, min: f32, max: f32) -> Option<f32> {
    value.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(min, max))
}

pub(super) fn line(value: &str) -> String {
    value.replace(['\r', '\n'], "").trim().to_owned()
}

fn hex(value: &str) -> Option<[u8; 3]> {
    let v = value.strip_prefix('#').unwrap_or(value);
    if v.len() != 6 || !v.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&v[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

// %ATELIER_CONFIG% overrides the path (scripts/dev.sh ui).
fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ATELIER_CONFIG").filter(|p| !p.is_empty()) {
        return Some(p.into());
    }
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Atelier\config.ini"))
}

pub fn load() -> Config {
    let c = path().and_then(|p| fs::read_to_string(p).ok()).map(|t| Config::parse(&t)).unwrap_or_default();
    crate::sys::i18n::set(c.language);
    c
}

pub fn save(config: &Config) -> bool {
    let Some(path) = path() else { return false };
    // Written aside then renamed, so the bar never reads half a file.
    let tmp = path.with_extension("ini.tmp");
    let ok = path.parent().is_some_and(|d| fs::create_dir_all(d).is_ok())
        && fs::write(&tmp, config.serialize()).is_ok()
        && fs::rename(&tmp, &path).is_ok();
    if !ok {
        let _ = fs::remove_file(&tmp);
    }
    ok
}

pub fn changed_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("Atelier.ConfigChanged")) }
}

pub fn notify_bar() {
    let msg = changed_message();
    if msg == 0 {
        return;
    }
    let mut after = None;
    while let Ok(hwnd) = unsafe { FindWindowExW(None, after, w!("AtelierBar"), PCWSTR::null()) } {
        let _ = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0)) };
        after = Some(hwnd);
    }
}
