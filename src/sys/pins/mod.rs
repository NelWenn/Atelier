//! Pinned apps: .lnk files in %APPDATA%\Atelier\Pinned, ordered by creation time.

mod folders;
mod links;

pub use folders::{
    FolderItem, FolderPin, folder_icon, folder_items, folders, open, open_path, pick_folder, pin_folder, reorder_folders, unpin_folder,
};
pub(crate) use links::{display_name, file_description, is_folder, item_name, link_path};

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SIGDN_DESKTOPABSOLUTEPARSING};
use windows::core::{GUID, HSTRING};

use crate::sys::tasks::{AppEntry, apps_item};
use links::{
    ensure, find_pinned, link_ids, lnk_name, lnks, new_link, parse, place, remove_in, reorder_in, save_link, set_created, write_link,
};

pub fn store_dir() -> Option<PathBuf> {
    store_in(Path::new(&std::env::var_os("APPDATA")?))
}

fn store_in(appdata: &Path) -> Option<PathBuf> {
    ensure(&appdata.join(r"Atelier\Pinned"), |tmp| {
        // First run: copy the native taskbar's pins (its folder is only read).
        for (src, created, _) in lnks(&appdata.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar")) {
            let Some(name) = src.file_name() else { continue };
            let dst = tmp.join(name);
            if fs::copy(&src, &dst).is_ok()
                && let Some(t) = created
            {
                set_created(&dst, t);
            }
        }
    })
}

pub(super) fn list() -> Vec<(PathBuf, Option<SystemTime>)> {
    store_dir().map(|d| lnks(&d)).unwrap_or_default().into_iter().map(|(p, _, m)| (p, m)).collect()
}

pub fn pin(app: &AppEntry) -> bool {
    app.pinned.is_some() || save_pin(app).is_some()
}

pub fn unpin(app: &AppEntry) -> bool {
    app.pinned.as_deref().is_some_and(|lnk| remove_in(store_dir(), lnk))
}

pub fn pin_item(parsing_name: &str, at: Option<usize>) -> Option<usize> {
    let dir = store_dir()?;
    let pin = new_pin(&dir, parsing_name)?;
    place(&dir, &pin, at)
}

pub fn reorder(lnks: &[String]) -> bool {
    reorder_in(store_dir(), lnks)
}

fn save_pin(app: &AppEntry) -> Option<PathBuf> {
    let dir = store_dir()?;
    // The AppsFolder entry when there is one: packaged apps cannot be started from their exe.
    let item = app.aumid.as_deref().and_then(|id| apps_item::<IShellItem>(id).ok()).and_then(|i| Some((display_name(&i)?, i)));
    match (item, &app.exe) {
        (Some((name, item)), _) => save_link(&dir, &item, &name, app.aumid.as_deref()),
        (None, Some(exe)) => {
            let link = new_link()?;
            unsafe { link.SetPath(&HSTRING::from(exe)) }.ok()?;
            let name = file_description(exe)
                .or_else(|| Some(Path::new(exe).file_stem()?.to_string_lossy().into_owned()))
                .unwrap_or_else(|| app.name.clone());
            write_link(&dir, &link, &name, app.aumid.as_deref())
        }
        (None, None) => None,
    }
}

fn new_pin(dir: &Path, parsing_name: &str) -> Option<PathBuf> {
    let item: IShellItem = parse(parsing_name).ok()?;
    let id = item_name(&item, SIGDN_DESKTOPABSOLUTEPARSING)?;
    let name = display_name(&item).unwrap_or_else(|| id.clone());
    if let Some(app) = apps_id(parsing_name).or_else(|| apps_id(&id)) {
        // No AUMID of its own: pin its exe, which keys the app's windows.
        if let Some((item, exe)) = known_folder_file(app).and_then(|exe| Some((parse::<IShellItem>(&exe).ok()?, exe))) {
            return find_pinned(dir, None, Some(&exe)).or_else(|| save_link(dir, &item, &name, None));
        }
        return find_pinned(dir, Some(app), Some(&id)).or_else(|| save_link(dir, &item, &name, Some(app)));
    }
    let ext = |e: &str| Path::new(&id).extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
    if ext("lnk") {
        let (aumid, target) = link_ids(Path::new(&id));
        if let Some(p) = find_pinned(dir, aumid.as_deref(), target.as_deref()) {
            return Some(p);
        }
        let dst = dir.join(lnk_name(&name, |n| dir.join(n).exists())?);
        fs::copy(&id, &dst).ok()?;
        set_created(&dst, SystemTime::now());
        return Some(dst);
    }
    let name = if ext("exe") { file_description(&id).unwrap_or(name) } else { name };
    find_pinned(dir, None, Some(&id)).or_else(|| save_link(dir, &item, &name, None))
}

fn apps_id(parsing_name: &str) -> Option<&str> {
    [r"shell:AppsFolder\", r"::{4234D49B-0245-4DF3-B780-3893943456E1}\"].iter().find_map(|prefix| {
        let head = parsing_name.get(..prefix.len())?;
        let id = &parsing_name[prefix.len()..];
        (head.eq_ignore_ascii_case(prefix) && !id.is_empty()).then_some(id)
    })
}

// Apps without an AUMID get "{KNOWNFOLDERID}\relative\path.exe" as AppsFolder ID.
fn known_folder_file(app_id: &str) -> Option<String> {
    let (guid, rest) = app_id.strip_prefix('{')?.split_once(r"}\")?;
    let guid = GUID::try_from(guid).ok()?;
    let dir = unsafe { SHGetKnownFolderPath(&guid, KF_FLAG_DEFAULT, None) }.ok()?;
    let s = unsafe { dir.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(dir.0 as _)) };
    Some(format!(r"{}\{rest}", s?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_ids() {
        assert_eq!(
            apps_id(r"shell:appsfolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
            Some("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App")
        );
        assert_eq!(apps_id(r"::{4234d49b-0245-4df3-b780-3893943456e1}\Chrome"), Some("Chrome"));
        assert_eq!(apps_id(r"shell:AppsFolder\"), None);
        assert_eq!(apps_id(r"C:\shell:AppsFolder\x"), None);
        assert_eq!(apps_id("é"), None);

        let windir = std::env::var("windir").unwrap();
        let notepad = known_folder_file(r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\notepad.exe").unwrap();
        assert!(notepad.eq_ignore_ascii_case(&format!(r"{windir}\notepad.exe")));
        assert_eq!(known_folder_file("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), None);
        assert_eq!(known_folder_file(r"{nope}\x.exe"), None);
    }

    #[test]
    fn first_run_import() {
        let appdata = std::env::temp_dir().join(format!("atelier-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&appdata);
        let native = appdata.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        fs::create_dir_all(&native).unwrap();
        fs::write(native.join("a.lnk"), b"a").unwrap();
        let tmp = appdata.join(r"Atelier\Pinned.import");
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("stale.lnk"), b"x").unwrap();
        let dir = store_in(&appdata).unwrap();
        assert_eq!(names(&dir), ["a.lnk"]);
        assert!(!tmp.exists());
        fs::write(native.join("b.lnk"), b"b").unwrap();
        fs::remove_file(dir.join("a.lnk")).unwrap();
        assert_eq!(store_in(&appdata), Some(dir.clone()));
        assert!(names(&dir).is_empty());
        assert_eq!(names(&native), ["a.lnk", "b.lnk"]);
        fs::remove_dir_all(&appdata).unwrap();
    }

    fn names(dir: &Path) -> Vec<String> {
        lnks(dir).iter().map(|(p, ..)| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }
}
