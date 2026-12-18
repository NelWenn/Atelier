//! The Recycle Bin: open, count, empty, watch for changes, and its own drop target.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::System::Ole::IDropTarget;
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, FOLDERID_RecycleBinFolder, IShellItem, KF_FLAG_DEFAULT, SHCNE_ALLEVENTS, SHCNRF_ShellLevel, SHChangeNotifyDeregister,
    SHChangeNotifyEntry, SHChangeNotifyRegister, SHEmptyRecycleBinW, SHGetKnownFolderIDList, SHGetKnownFolderItem, SHQUERYRBINFO,
    SHQueryRecycleBinW,
};
use windows::core::{PCWSTR, w};

use super::actions::shell_open;

pub fn open_recycle_bin() {
    shell_open(w!("shell:RecycleBinFolder"));
}

pub fn recycle_bin_items() -> u64 {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.map_or(0, |()| info.i64NumItems.max(0) as u64)
}

pub fn empty_recycle_bin(owner: HWND) {
    let _ = unsafe { SHEmptyRecycleBinW(Some(owner), PCWSTR::null(), 0) };
}

// Drops go to the bin as in Explorer (confirmation, undo). COM must be initialized.
pub fn recycle_bin_target() -> Option<IDropTarget> {
    let item: IShellItem = unsafe { SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) }.ok()?;
    unsafe { item.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject) }.ok()
}

pub fn watch_recycle_bin(hwnd: HWND, msg: u32) -> u32 {
    let Ok(pidl) = (unsafe { SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT.0 as u32, None) }) else { return 0 };
    let entry = SHChangeNotifyEntry { pidl, fRecursive: true.into() };
    let id = unsafe { SHChangeNotifyRegister(hwnd, SHCNRF_ShellLevel, SHCNE_ALLEVENTS.0 as i32, msg, 1, &entry) };
    unsafe { CoTaskMemFree(Some(pidl as _)) };
    id
}

pub fn unwatch(id: u32) {
    if id != 0 {
        unsafe { _ = SHChangeNotifyDeregister(id) };
    }
}
