//! Opens Windows' own UI (Start, quick settings, search...) through its shortcuts, URIs and our settings window.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_A,
    VK_B, VK_CONTROL, VK_D, VK_K, VK_LWIN, VK_N, VK_RETURN, VK_S, VK_SPACE, VK_V, VK_W,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, Param, w};

// Marks the keys pressed here, for the Windows key watcher to ignore.
pub(super) const OWN_KEYS: usize = 0xA7E1;

pub fn open_start() {
    press(&[VK_LWIN]);
}

pub fn open_quick_settings() {
    press(&[VK_LWIN, VK_A]);
}

pub fn open_notification_center() {
    press(&[VK_LWIN, VK_N]);
}

pub fn open_volume_mixer() {
    press(&[VK_LWIN, VK_CONTROL, VK_V]);
}

pub fn open_widgets() {
    press(&[VK_LWIN, VK_W]);
}

pub fn open_search() {
    press(&[VK_LWIN, VK_S]);
}

pub fn show_desktop() {
    press(&[VK_LWIN, VK_D]);
}

pub fn next_keyboard_layout() {
    press(&[VK_LWIN, VK_SPACE]);
}

pub fn open_cast() {
    press(&[VK_LWIN, VK_K]);
}

// Win+B focuses the notification area, Enter opens its hidden icons.
pub fn open_tray_overflow() {
    let inputs = [chord(&[VK_LWIN, VK_B]), chord(&[VK_RETURN])].concat();
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

pub(super) fn press(keys: &[VIRTUAL_KEY]) {
    let inputs = chord(keys);
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

// Windows only lets the process behind the last input come to the front: an empty one makes it us.
pub fn claim_foreground() {
    unsafe { SendInput(&[INPUT::default()], size_of::<INPUT>() as i32) };
}

fn chord(keys: &[VIRTUAL_KEY]) -> Vec<INPUT> {
    let key = |vk: VIRTUAL_KEY, up: bool| {
        let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if vk == VK_LWIN {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        let ki = KEYBDINPUT { wVk: vk, dwFlags: flags, dwExtraInfo: OWN_KEYS, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
    };
    keys.iter().map(|&k| key(k, false)).chain(keys.iter().rev().map(|&k| key(k, true))).collect()
}

pub fn open_uri(uri: &str) {
    shell_open(&HSTRING::from(uri));
}

pub fn open_settings_app() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--settings").spawn();
    }
}

pub(super) fn shell_open(file: impl Param<PCWSTR>) -> bool {
    let h = unsafe { ShellExecuteW(None, w!("open"), file, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    h.0 as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_presses_in_order_and_releases_in_reverse() {
        let got: Vec<_> = chord(&[VK_LWIN, VK_A])
            .iter()
            .map(|i| {
                let ki = unsafe { i.Anonymous.ki };
                (ki.wVk, ki.dwFlags.contains(KEYEVENTF_KEYUP))
            })
            .collect();
        assert_eq!(got, [(VK_LWIN, false), (VK_A, false), (VK_A, true), (VK_LWIN, true)]);
        assert!(unsafe { chord(&[VK_LWIN])[1].Anonymous.ki }.dwFlags.contains(KEYEVENTF_EXTENDEDKEY));
    }
}
