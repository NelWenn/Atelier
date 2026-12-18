//! Atelier-Setup.exe: installs the build matching this PC (ARM64 or x64) for the current user, or updates it and starts it.

#![windows_subsystem = "windows"]

mod install;
mod paint;
mod text;
mod window;

use std::{fs, io};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::SystemInformation::{IMAGE_FILE_MACHINE, IMAGE_FILE_MACHINE_ARM64};
use windows::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

// Both builds must be in dist/ first: scripts/dev.sh pack or release.
static ARM64: &[u8] = include_bytes!("../../dist/atelier-arm64.exe");
static X64: &[u8] = include_bytes!("../../dist/atelier-x64.exe");

fn main() {
    unsafe {
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let image = if native_arm64() { ARM64 } else { X64 };
    let result = install::exe().and_then(|exe| match fs::read(&exe).ok().filter(|_| install::registered()) {
        Some(installed) if installed == image || install::installed_newer() => install::open(&exe),
        Some(_) => {
            let updated = install::update(&exe, image);
            install::open(&exe).and(updated)
        }
        None => window::run(exe, image).map_err(io::Error::other),
    });
    if let Err(e) = result {
        fail(None, &e);
    }
}

pub fn fail(owner: Option<HWND>, e: &io::Error) {
    let message = HSTRING::from(format!("{}\n\n{e}", text::text().failed));
    unsafe { MessageBoxW(owner, &message, w!("Atelier"), MB_OK | MB_ICONERROR) };
}

// The installer is x64: on ARM64 it runs emulated, so ask for the native machine.
fn native_arm64() -> bool {
    let (mut process, mut native) = (IMAGE_FILE_MACHINE::default(), IMAGE_FILE_MACHINE::default());
    unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, Some(&mut native)) }.is_ok() && native == IMAGE_FILE_MACHINE_ARM64
}
