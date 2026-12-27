//! Text to and from the clipboard.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

pub fn copy(owner: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return;
        }
        if EmptyClipboard().is_ok()
            && let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)
        {
            let to = GlobalLock(mem).cast::<u16>();
            if !to.is_null() {
                to.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
                _ = GlobalUnlock(mem);
            }
            // The clipboard owns it from here, unless it refused it.
            if to.is_null() || SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(mem.0))).is_err() {
                _ = GlobalFree(Some(mem));
            }
        }
        _ = CloseClipboard();
    }
}

pub fn paste(owner: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(owner)).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT.0.into()).ok().and_then(|h| {
            let mem = HGLOBAL(h.0);
            let from = GlobalLock(mem).cast::<u16>();
            if from.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(from, GlobalSize(mem) / 2);
            let text = String::from_utf16_lossy(all.split(|&c| c == 0).next().unwrap_or_default());
            _ = GlobalUnlock(mem);
            Some(text)
        });
        _ = CloseClipboard();
        text
    }
}
