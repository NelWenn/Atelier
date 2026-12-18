//! Pinned folders (%APPDATA%\Atelier\Folders, Downloads on first use) and their contents.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem,
    SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH,
};
use windows::core::HSTRING;

use super::links::{
    display_name, ensure, find_pinned, is_folder, item_name, link_path, lnks, parse, place, remove_in, reorder_in, save_link,
};
use crate::sys::Icon;
use crate::sys::shell::shell_icon;
use crate::sys::tasks::shell_open;

fn folders_dir() -> Option<PathBuf> {
    ensure(&Path::new(&std::env::var_os("APPDATA")?).join(r"Atelier\Folders"), |tmp| {
        if let Ok(item) = unsafe { SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) } {
            save_link(tmp, &item, &display_name(&item).unwrap_or_else(|| crate::sys::i18n::t("Téléchargements").into()), None);
        }
    })
}

pub struct FolderPin {
    pub lnk: String,
    pub name: String,
    pub downloads: bool,
}

pub fn folders() -> Vec<FolderPin> {
    // Compared as paths: Downloads may be redirected (\\Mac\Home\Downloads in a VM).
    let downloads = unsafe { SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }
        .ok()
        .and_then(|i| item_name(&i, SIGDN_FILESYSPATH));
    folders_dir()
        .map(|d| lnks(&d))
        .unwrap_or_default()
        .into_iter()
        .map(|(p, ..)| FolderPin {
            name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            downloads: downloads.as_deref().is_some_and(|d| link_path(&p).is_some_and(|t| t.eq_ignore_ascii_case(d))),
            lnk: p.to_string_lossy().into_owned(),
        })
        .collect()
}

pub fn pin_folder(parsing_name: &str, at: Option<usize>) -> Option<usize> {
    let dir = folders_dir()?;
    let item = parse::<IShellItem>(parsing_name).ok()?;
    let (true, Some(id)) = (is_folder(&item), item_name(&item, SIGDN_DESKTOPABSOLUTEPARSING)) else { return None };
    let name = display_name(&item).unwrap_or_else(|| id.clone());
    let lnk = find_pinned(&dir, None, Some(&id)).or_else(|| save_link(&dir, &item, &name, None))?;
    place(&dir, &lnk, at)
}

pub fn unpin_folder(lnk: &str) -> bool {
    remove_in(folders_dir(), lnk)
}

pub fn reorder_folders(lnks: &[String]) -> bool {
    reorder_in(folders_dir(), lnks)
}

pub fn open_path(path: &str) {
    let path = path.to_owned();
    shell_open(move || Some(path));
}

pub struct FolderItem {
    pub name: String,
    pub path: String,
    pub icon: Option<Icon>,
}

// folder_items and folder_icon read the disk: call them off the UI thread, COM initialized.
pub fn folder_items(lnk: &str, sort: &str, count: usize, px: u32) -> Vec<FolderItem> {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2 | 0x4; // FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM
    let Some(dir) = link_path(Path::new(lnk)) else { return Vec::new() };
    let Ok(entries) = fs::read_dir(&dir) else { return Vec::new() };
    let mut all: Vec<(String, PathBuf, bool, SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            (m.file_attributes() & HIDDEN == 0).then(|| {
                (e.file_name().to_string_lossy().into_owned(), e.path(), m.is_dir(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH))
            })
        })
        .collect();
    let ext = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match sort {
        "name" => all.sort_by_key(|(n, ..)| n.to_lowercase()),
        "kind" => all.sort_by_key(|(n, p, dir, _)| (!dir, ext(p), n.to_lowercase())),
        _ => all.sort_by(|a, b| b.3.cmp(&a.3)),
    }
    all.into_iter()
        .take(count)
        .map(|(name, path, ..)| {
            let path = path.to_string_lossy().into_owned();
            let icon = shell_icon(parse(&path), px);
            let name = if ext(Path::new(&name)) == "lnk" {
                Path::new(&name).file_stem().map_or(name.clone(), |s| s.to_string_lossy().into_owned())
            } else {
                name
            };
            FolderItem { name, path, icon }
        })
        .collect()
}

pub fn folder_icon(lnk: &str, look: Option<(&str, &str)>, px: u32) -> Option<Icon> {
    let icon = match look {
        Some((key, _)) => crate::sys::shell::known_icon(key, px),
        None => link_path(Path::new(lnk)).and_then(|p| shell_icon(parse(&p), px)).or_else(|| crate::sys::shell::known_icon("folder", px)),
    }?;
    Some(match look {
        Some((_, colour)) if colour != "auto" => crate::sys::shell::tint_icon(&icon, colour),
        _ => icon,
    })
}

// Blocks while Windows' folder dialog is open: call it off the UI thread.
pub fn pick_folder(title: &str) -> bool {
    let picked = || -> Option<String> {
        let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
        unsafe {
            let options = dialog.GetOptions().ok()?;
            dialog.SetOptions(options | FOS_PICKFOLDERS).ok()?;
            dialog.SetTitle(&HSTRING::from(title)).ok()?;
            dialog.Show(None).ok()?; // cancelled: an error
            item_name(&dialog.GetResult().ok()?, SIGDN_DESKTOPABSOLUTEPARSING)
        }
    };
    picked().and_then(|p| pin_folder(&p, None)).is_some()
}

pub fn open(lnk: &str, file_manager: &str) {
    let lnk = lnk.to_owned();
    if file_manager.is_empty() {
        shell_open(move || Some(lnk));
    } else {
        crate::sys::apps::open_folder(file_manager, move || link_path(Path::new(&lnk)));
    }
}
