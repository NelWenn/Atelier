//! The .lnk stores behind pins: ordered by creation time, filled atomically on first use.

use std::fs;
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_FileDescription, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PVCHF_DEFAULT, PropVariantChangeType};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IBindCtx, IPersistFile, STGM_READ};
use windows::Win32::System::SystemServices::{SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::PropertiesSystem::{GPS_DEFAULT, IPropertyStore, SHGetPropertyStoreFromParsingName};
use windows::Win32::UI::Shell::{
    IShellItem, IShellLinkW, SHCreateItemFromIDList, SHCreateItemFromParsingName, SHGetIDListFromObject, SIGDN, SIGDN_FILESYSPATH,
    SIGDN_NORMALDISPLAY, ShellLink,
};
use windows::core::{HSTRING, Interface, Result};

use crate::sys::tasks::prop_string;

// Filled aside then renamed: an interrupted first fill is redone, never kept half-done.
pub(super) fn ensure(dir: &Path, fill: impl FnOnce(&Path)) -> Option<PathBuf> {
    if dir.is_dir() {
        return Some(dir.to_owned());
    }
    let mut tmp = dir.as_os_str().to_owned();
    tmp.push(".import");
    let tmp = PathBuf::from(tmp);
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).ok()?;
    fill(&tmp);
    if fs::rename(&tmp, dir).is_err() {
        let _ = fs::remove_dir_all(&tmp);
        return dir.is_dir().then(|| dir.to_owned());
    }
    Some(dir.to_owned())
}

pub(super) fn link_path(lnk: &Path) -> Option<String> {
    let link = new_link()?;
    unsafe { link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ) }.ok()?;
    let pidl = unsafe { link.GetIDList() }.ok()?;
    let item = unsafe { SHCreateItemFromIDList::<IShellItem>(pidl) };
    unsafe { CoTaskMemFree(Some(pidl as _)) };
    item_name(&item.ok()?, SIGDN_FILESYSPATH)
}

pub(super) fn find_pinned(dir: &Path, aumid: Option<&str>, target: Option<&str>) -> Option<PathBuf> {
    let same = |a: Option<&str>, b: Option<String>| a.zip(b).is_some_and(|(a, b)| a.to_lowercase() == b.to_lowercase());
    lnks(dir).into_iter().map(|(p, ..)| p).find(|p| {
        let (id, t) = link_ids(p);
        same(aumid, id) || same(target, t)
    })
}

pub(super) fn link_ids(lnk: &Path) -> (Option<String>, Option<String>) {
    let store: Result<IPropertyStore> = unsafe { SHGetPropertyStoreFromParsingName(&HSTRING::from(lnk), None::<&IBindCtx>, GPS_DEFAULT) };
    match store {
        Ok(s) => (prop_string(&s, &PKEY_AppUserModel_ID), prop_string(&s, &PKEY_Link_TargetParsingPath)),
        Err(_) => (None, None),
    }
}

pub(super) fn new_link() -> Option<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()
}

pub(super) fn save_link(dir: &Path, item: &IShellItem, name: &str, aumid: Option<&str>) -> Option<PathBuf> {
    let link = new_link()?;
    let pidl = unsafe { SHGetIDListFromObject(item) }.ok()?;
    let set = unsafe { link.SetIDList(pidl) };
    unsafe { CoTaskMemFree(Some(pidl as _)) };
    set.ok()?;
    write_link(dir, &link, name, aumid)
}

pub(super) fn write_link(dir: &Path, link: &IShellLinkW, name: &str, aumid: Option<&str>) -> Option<PathBuf> {
    // Windows groups an app's windows by this ID: the pin must carry it to own them.
    if let Some(id) = aumid {
        let store: IPropertyStore = link.cast().ok()?;
        let mut v = PROPVARIANT::default();
        unsafe {
            PropVariantChangeType(&mut v, &PROPVARIANT::from(id), PVCHF_DEFAULT, VT_LPWSTR).ok()?;
            store.SetValue(&PKEY_AppUserModel_ID, &v).ok()?;
            store.Commit().ok()?;
        }
    }
    let path = dir.join(lnk_name(name, |n| dir.join(n).exists())?);
    unsafe { link.cast::<IPersistFile>().ok()?.Save(&HSTRING::from(path.as_path()), true) }.ok()?;
    // NTFS tunneling: a name reused within seconds inherits the deleted file's creation time.
    set_created(&path, SystemTime::now());
    Some(path)
}

pub(super) fn remove_in(dir: Option<PathBuf>, lnk: &str) -> bool {
    let lnk = Path::new(lnk);
    dir.is_some_and(|d| lnk.parent() == Some(d.as_path())) && fs::remove_file(lnk).is_ok()
}

// Moves lnk to slot `at` (None: keeps it) and returns its index, so dropped items chain.
pub(super) fn place(dir: &Path, lnk: &Path, at: Option<usize>) -> Option<usize> {
    let mut order: Vec<PathBuf> = lnks(dir).into_iter().map(|(p, ..)| p).collect();
    let Some(mut at) = at else { return order.iter().position(|p| p == lnk) };
    if let Some(i) = order.iter().position(|p| p == lnk) {
        order.remove(i);
        if i < at {
            at -= 1;
        }
    }
    let at = at.min(order.len());
    order.insert(at, lnk.to_owned());
    restamp(&order).then_some(at)
}

pub(super) fn reorder_in(dir: Option<PathBuf>, wanted: &[String]) -> bool {
    dir.is_some_and(|d| restamp(&arrange(lnks(&d).into_iter().map(|(p, ..)| p).collect(), wanted)))
}

fn arrange(mut current: Vec<PathBuf>, wanted: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::with_capacity(current.len());
    for w in wanted {
        if let Some(i) = current.iter().position(|p| p.as_os_str().eq_ignore_ascii_case(w)) {
            out.push(current.remove(i));
        }
    }
    out.extend(current);
    out
}

// Creation times one second apart, the last one now: lnks then lists them in this order.
fn restamp(order: &[PathBuf]) -> bool {
    let now = SystemTime::now();
    let n = order.len() as u64;
    let failed = order.iter().zip((0..n).rev()).filter(|(p, back)| !set_created(p, now - Duration::from_secs(*back))).count();
    failed == 0
}

pub(super) fn parse<T: Interface>(parsing_name: &str) -> Result<T> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None::<&IBindCtx>) }
}

// A real folder: zip files are folders and streams at once.
pub(crate) fn is_folder(item: &IShellItem) -> bool {
    let mask = SFGAO_FOLDER | SFGAO_STREAM;
    unsafe { item.GetAttributes(mask) }.is_ok_and(|a| a & mask == SFGAO_FOLDER)
}

pub(crate) fn display_name(item: &IShellItem) -> Option<String> {
    item_name(item, SIGDN_NORMALDISPLAY)
}

pub(crate) fn item_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    let p = unsafe { item.GetDisplayName(kind) }.ok()?;
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s.filter(|s| !s.is_empty())
}

pub(crate) fn file_description(exe: &str) -> Option<String> {
    let store: IPropertyStore = unsafe { SHGetPropertyStoreFromParsingName(&HSTRING::from(exe), None::<&IBindCtx>, GPS_DEFAULT) }.ok()?;
    prop_string(&store, &PKEY_FileDescription)
}

pub(super) fn lnk_name(name: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).take(80).collect();
    let base = match clean.trim().trim_end_matches(['.', ' ']) {
        "" => "App",
        b => b,
    };
    // Device names (NUL.lnk is NUL itself): Save would "succeed" into them.
    let device = base.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (device.strip_prefix("COM").or(device.strip_prefix("LPT")))
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n));
    let base = if reserved { format!("_{base}") } else { base.to_owned() };
    (1..100).map(|i| if i == 1 { format!("{base}.lnk") } else { format!("{base} ({i}).lnk") }).find(|n| !taken(n))
}

pub(super) fn lnks(dir: &Path) -> Vec<(PathBuf, Option<SystemTime>, Option<SystemTime>)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .map(|p| {
            // Times from the file, not the listing: NTFS updates the listing's copy late.
            let meta = fs::metadata(&p).ok();
            let created = meta.as_ref().and_then(|m| m.created().ok());
            (p, created, meta.and_then(|m| m.modified().ok()))
        })
        .collect();
    v.sort_by_cached_key(|(p, created, _)| (*created, p.to_string_lossy().to_lowercase()));
    v
}

pub(super) fn set_created(path: &Path, t: SystemTime) -> bool {
    // FILE_WRITE_ATTRIBUTES only: works on read-only files too.
    fs::File::options().access_mode(0x100).open(path).and_then(|f| f.set_times(fs::FileTimes::new().set_created(t))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_and_names() {
        let dir = std::env::temp_dir().join(format!("atelier-pins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for (name, secs) in [("new.lnk", 9), ("b.lnk", 5), ("A.lnk", 5), ("old.LNK", 1), ("note.txt", 0)] {
            let p = dir.join(name);
            fs::write(&p, b"x").unwrap();
            set_created(&p, t + Duration::from_secs(secs));
        }
        assert_eq!(names(&dir), ["old.LNK", "A.lnk", "b.lnk", "new.lnk"]);

        let s = |n: &str| dir.join(n).to_string_lossy().into_owned();
        let wanted = [s("NEW.lnk"), s("gone.lnk"), s("b.lnk"), s("new.lnk")];
        assert!(reorder_in(Some(dir.clone()), &wanted));
        assert_eq!(names(&dir), ["new.lnk", "b.lnk", "old.LNK", "A.lnk"]);
        assert_eq!(place(&dir, &dir.join("A.lnk"), Some(1)), Some(1));
        assert_eq!(names(&dir), ["new.lnk", "A.lnk", "b.lnk", "old.LNK"]);
        assert_eq!(place(&dir, &dir.join("new.lnk"), Some(99)), Some(3));
        assert_eq!(names(&dir), ["A.lnk", "b.lnk", "old.LNK", "new.lnk"]);
        assert_eq!(place(&dir, &dir.join("A.lnk"), Some(2)), Some(1));
        assert_eq!(names(&dir), ["b.lnk", "A.lnk", "old.LNK", "new.lnk"]);
        assert_eq!(place(&dir, &dir.join("A.lnk"), Some(1)), Some(1));
        assert_eq!(names(&dir), ["b.lnk", "A.lnk", "old.LNK", "new.lnk"]);
        let first = place(&dir, &dir.join("old.LNK"), Some(1)).unwrap();
        assert_eq!(place(&dir, &dir.join("new.lnk"), Some(first + 1)), Some(2));
        assert_eq!(names(&dir), ["b.lnk", "old.LNK", "new.lnk", "A.lnk"]);
        assert_eq!(place(&dir, &dir.join("A.lnk"), None), Some(3));

        assert!(!remove_in(Some(dir.clone()), &s(r"..\note.txt")));
        assert!(!remove_in(Some(dir.join("x")), &s("b.lnk")));
        assert!(remove_in(Some(dir.clone()), &s("b.lnk")));
        assert_eq!(names(&dir), ["old.LNK", "new.lnk", "A.lnk"]);
        fs::remove_dir_all(&dir).unwrap();

        let free = |_: &str| false;
        assert_eq!(lnk_name("Visual Studio Code", free).unwrap(), "Visual Studio Code.lnk");
        assert_eq!(lnk_name(" a<b>:c\"/\\|?*d\t. ", free).unwrap(), "abcd.lnk");
        assert_eq!(lnk_name(" .. ", free).unwrap(), "App.lnk");
        let taken = ["app.lnk", "app (2).lnk"];
        assert_eq!(lnk_name("App", |n| taken.contains(&n.to_lowercase().as_str())).unwrap(), "App (3).lnk");
        assert_eq!(lnk_name("x", |_| true), None);
        assert_eq!(lnk_name("nul", free).unwrap(), "_nul.lnk");
        assert_eq!(lnk_name("Com1 .exe", free).unwrap(), "_Com1 .exe.lnk");
        assert_eq!(lnk_name("COM10", free).unwrap(), "COM10.lnk");
        assert_eq!(lnk_name("Console", free).unwrap(), "Console.lnk");
    }

    #[test]
    fn arrange_order() {
        let p = |v: &[&str]| v.iter().map(PathBuf::from).collect::<Vec<_>>();
        let w = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(arrange(p(&["a", "b", "c", "d"]), &w(&["c", "A"])), p(&["c", "a", "b", "d"]));
        assert_eq!(arrange(p(&["a", "b"]), &w(&[])), p(&["a", "b"]));
        assert_eq!(arrange(p(&[]), &w(&["a"])), p(&[]));
    }

    fn names(dir: &Path) -> Vec<String> {
        lnks(dir).iter().map(|(p, ..)| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }
}
