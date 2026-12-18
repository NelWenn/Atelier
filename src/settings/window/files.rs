//! File dialogs, and importing the Start button's picture.

use super::*;
use std::path::PathBuf;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::HSTRING;

pub(crate) struct Files {
    kind: &'static str,
    spec: PCWSTR,
    title: &'static str,
    start: Option<&'static str>,
}

pub(crate) const APPS: Files =
    Files { kind: "Applications", spec: w!("*.exe"), title: "Choisir une application", start: Some("ProgramFiles") };
pub(crate) const PICTURES: Files =
    Files { kind: "Images", spec: w!("*.png;*.jpg;*.jpeg;*.ico;*.bmp;*.gif;*.svg"), title: "Choisir une image", start: None };

pub(crate) fn browse(hwnd: HWND, files: Files) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let (name, title) = (HSTRING::from(t(files.kind)), HSTRING::from(t(files.title)));
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: files.spec }]).ok()?;
        dialog.SetTitle(&title).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
        if let Some(dir) = files.start.and_then(std::env::var_os)
            && let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir.as_os_str()), None::<&IBindCtx>)
        {
            _ = dialog.SetDefaultFolder(&folder);
        }
        dialog.Show(Some(hwnd)).ok()?;
        let path = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as _));
        s
    }
}

pub(crate) fn import_picture(hwnd: HWND) -> Option<String> {
    let from = PathBuf::from(browse(hwnd, PICTURES)?);
    let ext = from.extension()?.to_str()?.to_ascii_lowercase();
    let dir = atelier_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let to = dir.join(format!("start-image.{ext}"));
    if !from.to_string_lossy().eq_ignore_ascii_case(&to.to_string_lossy()) {
        std::fs::copy(&from, &to).ok()?;
        for old in std::fs::read_dir(&dir).ok()?.flatten() {
            let name = old.file_name();
            if name.to_string_lossy().starts_with("start-image.") && old.path() != to {
                _ = std::fs::remove_file(old.path());
            }
        }
    }
    Some(to.to_string_lossy().into_owned())
}

fn atelier_dir() -> Option<PathBuf> {
    match std::env::var_os("ATELIER_CONFIG").filter(|p| !p.is_empty()) {
        Some(file) => Some(PathBuf::from(file).parent()?.to_path_buf()),
        None => Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Atelier")),
    }
}
