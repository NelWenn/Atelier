//! What Setup installs relies on: --open (the Start menu entry) and --uninstall (Settings > Apps > Installed apps).

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW, RegDeleteKeyW};
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::{FOLDERID_Programs, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetWindowThreadProcessId, IDYES, IsIconic, MB_DEFBUTTON2, MB_ICONQUESTION, MB_SETFOREGROUND, MB_YESNO,
    MESSAGEBOX_STYLE, MessageBoxW, PostMessageW, SW_RESTORE, SetForegroundWindow, ShowWindow, WM_CLOSE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::i18n::t;

const BAR: PCWSTR = w!("AtelierBar");
const SETTINGS: PCWSTR = w!("AtelierWindow");

pub fn open() {
    let Ok(exe) = std::env::current_exe() else { return };
    if unsafe { FindWindowW(BAR, PCWSTR::null()) }.is_err() {
        _ = Command::new(&exe).spawn();
    }
    if !focus(SETTINGS) {
        _ = Command::new(&exe).arg("--settings").spawn();
    }
}

pub fn uninstall(quiet: bool) {
    unsafe { _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    super::config::load(); // for its language
    let sure = t("Désinstaller Atelier ?\n\nAtelier sera fermé et la barre des tâches de Windows reviendra.");
    if !quiet && !ask(sure, MB_ICONQUESTION) {
        return;
    }
    if !close_all() {
        std::process::exit(1); // still open (unsaved settings kept, or hung): nothing removed
    }
    super::shell::restore_native_taskbar();
    unsafe {
        _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Run"), w!("Atelier"));
        _ = RegDeleteKeyW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Atelier"));
    }
    if let Some(programs) = programs() {
        _ = fs::remove_file(programs.join("Atelier.lnk"));
    }
    let settings = t("Supprimer aussi vos réglages d'Atelier ?\n\nLes garder permet de les retrouver si vous réinstallez Atelier.");
    if !quiet && ask(settings, MB_ICONQUESTION | MB_DEFBUTTON2) {
        if let Some(data) = std::env::var_os("APPDATA") {
            _ = fs::remove_dir_all(PathBuf::from(data).join("Atelier"));
        }
    }
    remove_folder();
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Atelier"), MB_YESNO | MB_SETFOREGROUND | style) == IDYES }
}

fn focus(class: PCWSTR) -> bool {
    let Ok(hwnd) = (unsafe { FindWindowW(class, PCWSTR::null()) }) else { return false };
    unsafe {
        if IsIconic(hwnd).as_bool() {
            _ = ShowWindow(hwnd, SW_RESTORE);
        }
        _ = SetForegroundWindow(hwnd);
    }
    true
}

// Waits for the processes, not just their windows: they hold the exe until they exit. Settings with unsaved
// changes ask first: hence 30 s. True once every one has exited.
fn close_all() -> bool {
    let mut running = Vec::new();
    for class in [BAR, SETTINGS] {
        let mut after = None;
        while let Ok(hwnd) = unsafe { FindWindowExW(None, after, class, PCWSTR::null()) } {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                running.extend(OpenProcess(PROCESS_SYNCHRONIZE, false, pid));
                _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            after = Some(hwnd);
        }
    }
    let end = Instant::now() + Duration::from_secs(30);
    running.into_iter().fold(true, |closed, process| unsafe {
        let exited = WaitForSingleObject(process, end.saturating_duration_since(Instant::now()).as_millis() as u32) == WAIT_OBJECT_0;
        _ = CloseHandle(process);
        closed && exited
    })
}

fn programs() -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None).ok()?;
        let dir = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as _));
        dir.map(PathBuf::from)
    }
}

// Only Setup's own folder, by a hidden cmd that outlives this process.
fn remove_folder() {
    let (Ok(exe), Some(local)) = (std::env::current_exe(), std::env::var_os("LOCALAPPDATA")) else { return };
    let dir = PathBuf::from(local).join(r"Programs\Atelier");
    if !exe.parent().is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(dir.as_os_str())) {
        return;
    }
    let shell = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
    _ = Command::new(shell)
        .raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display()))
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn();
}
