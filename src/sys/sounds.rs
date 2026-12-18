//! Atelier's alert sounds, embedded in the exe and played from memory without blocking.

use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::core::PCWSTR;

fn data(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "chime" => include_bytes!("../../assets/sounds/chime.wav"),
        "bell" => include_bytes!("../../assets/sounds/bell.wav"),
        "celesta" => include_bytes!("../../assets/sounds/celesta.wav"),
        "bubble" => include_bytes!("../../assets/sounds/bubble.wav"),
        "bowl" => include_bytes!("../../assets/sounds/bowl.wav"),
        "pluck" => include_bytes!("../../assets/sounds/pluck.wav"),
        _ => return None,
    })
}

pub fn play(name: &str) {
    if let Some(d) = data(name) {
        unsafe { _ = PlaySoundW(PCWSTR(d.as_ptr() as _), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}
