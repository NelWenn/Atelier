//! What installing does: the exe in place, its Start menu shortcut, the uninstall entry, startup.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, RegSetValueExW,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::Shell::{FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
use windows::core::{HSTRING, Interface, PCWSTR, w};

use crate::text::text;

const BAR: PCWSTR = w!("AtelierBar");
const SETTINGS: PCWSTR = w!("AtelierWindow");
const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const UNINSTALL: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Atelier");
const NAME: PCWSTR = w!("Atelier");
const REPO: &str = "https://github.com/NelWenn/Atelier";

pub fn exe() -> io::Result<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("%LOCALAPPDATA%"))?;
    Ok(PathBuf::from(local).join("Programs").join("Atelier").join("atelier.exe"))
}

// The uninstall entry comes last: until it exists, Setup offers a first install again.
pub fn install(exe: &Path, image: &[u8], startup: bool) -> io::Result<()> {
    close_atelier();
    if let Some(dir) = exe.parent() {
        fs::create_dir_all(dir)?;
    }
    write(exe, image)?;
    shortcut(exe)?;
    if startup {
        set_run(exe)
    } else {
        remove_run()
    }
    remove_old();
    register(exe, image.len())
}

pub fn registered() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, UNINSTALL, w!("UninstallString"), RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}

pub fn update(exe: &Path, image: &[u8]) -> io::Result<()> {
    close_atelier();
    write(exe, image)?;
    register(exe, image.len())?;
    if value(RUN, NAME).is_some() {
        set_run(exe);
    }
    Ok(())
}

// From the profile folder, so the bar never holds the folder Setup ran from (a USB stick, say).
pub fn open(exe: &Path) -> io::Result<()> {
    let home = std::env::var_os("USERPROFILE").map_or_else(std::env::temp_dir, PathBuf::from);
    Command::new(exe).arg("--open").current_dir(home).spawn().map(drop)
}

// An older Setup (left in Downloads, say) only opens a newer Atelier, never replaces it.
pub fn installed_newer() -> bool {
    let v = |s: &str| s.split('.').map(|n| n.parse().unwrap_or(0u32)).collect::<Vec<_>>();
    value(UNINSTALL, w!("DisplayVersion")).is_some_and(|d| v(&d) > v(env!("CARGO_PKG_VERSION")))
}

// WM_CLOSE, so the bar gives the native taskbar back as it goes; then wait for the processes, which hold
// the single-instance mutex and the exe until they exit. Settings with unsaved changes ask first: hence 30 s.
fn close_atelier() {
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
    for process in running {
        unsafe {
            WaitForSingleObject(process, end.saturating_duration_since(Instant::now()).as_millis() as u32);
            _ = CloseHandle(process);
        }
    }
}

// Written aside, then swapped in: an exiting Atelier may still hold the old exe for a moment.
fn write(exe: &Path, image: &[u8]) -> io::Result<()> {
    let tmp = exe.with_extension("exe.new");
    fs::write(&tmp, image)?;
    let start = Instant::now();
    loop {
        match fs::rename(&tmp, exe) {
            Ok(()) => return Ok(()),
            Err(_) if start.elapsed() < Duration::from_secs(8) => thread::sleep(Duration::from_millis(150)),
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(io::Error::other(format!("{} {}: {e}", exe.display(), text().busy)));
            }
        }
    }
}

fn shortcut(exe: &Path) -> io::Result<()> {
    let dir = programs()?;
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io::Error::other)?;
        link.SetPath(&HSTRING::from(exe.as_os_str())).map_err(io::Error::other)?;
        link.SetArguments(w!("--open")).map_err(io::Error::other)?;
        link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0).map_err(io::Error::other)?;
        link.SetDescription(&HSTRING::from(text().tagline)).map_err(io::Error::other)?;
        let file: IPersistFile = link.cast().map_err(io::Error::other)?;
        file.Save(&HSTRING::from(dir.join("Atelier.lnk").as_os_str()), true).map_err(io::Error::other)
    }
}

fn programs() -> io::Result<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None).map_err(io::Error::other)?;
        let dir = path.to_string().map_err(io::Error::other);
        CoTaskMemFree(Some(path.0 as _));
        Ok(PathBuf::from(dir?))
    }
}

// Settings > Apps > Installed apps.
fn register(exe: &Path, size: usize) -> io::Result<()> {
    let mut key = HKEY::default();
    let made = unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, UNINSTALL, None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None)
    };
    if made != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(made.0 as i32));
    }
    let path = exe.display().to_string();
    let dir = exe.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let strings = [
        ("DisplayName", "Atelier".to_owned()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
        ("Publisher", "NelWenn".to_owned()),
        ("DisplayIcon", format!("\"{path}\",0")),
        ("InstallLocation", dir),
        ("UninstallString", format!("\"{path}\" --uninstall")),
        ("QuietUninstallString", format!("\"{path}\" --uninstall --quiet")),
        ("URLInfoAbout", REPO.to_owned()),
        ("HelpLink", format!("{REPO}/issues")),
    ];
    let dwords = [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", (size / 1024) as u32)];
    let mut result = Ok(());
    for (name, value) in &strings {
        let bytes: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        let set = unsafe { RegSetValueExW(key, &HSTRING::from(*name), None, REG_SZ, Some(&bytes)) };
        if set != ERROR_SUCCESS {
            result = Err(io::Error::from_raw_os_error(set.0 as i32));
        }
    }
    for (name, value) in dwords {
        let set = unsafe { RegSetValueExW(key, &HSTRING::from(name), None, REG_DWORD, Some(&value.to_le_bytes())) };
        if set != ERROR_SUCCESS {
            result = Err(io::Error::from_raw_os_error(set.0 as i32));
        }
    }
    unsafe { _ = RegCloseKey(key) };
    result
}

// The same value as the settings' startup switch writes.
fn set_run(exe: &Path) {
    let command: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain([0]).collect();
    unsafe { _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr() as _), (command.len() * 2) as u32) };
}

fn remove_run() {
    unsafe { _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
}

fn value(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) };
    (got == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
}

// The former launcher installed into %LOCALAPPDATA%\Atelier.
fn remove_old() {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    for name in ["atelier-arm64.exe", "atelier-x64.exe"] {
        let _ = fs::remove_file(PathBuf::from(&local).join("Atelier").join(name));
    }
}
