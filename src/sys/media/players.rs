//! Which media session is Spotify or a browser's YouTube tab, matched against the visible windows.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
use windows::core::{BOOL, Owned, PWSTR};

use super::Player;
use crate::sys::jumplist::window_app_id;

const BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "librewolf.exe",
    "waterfox.exe",
    "floorp.exe",
    "zen.exe",
    "thorium.exe",
];

// Session IDs naming a browser; the hex ones are hashes of Firefox's install path.
const SHORT_IDS: &[(&str, &str)] =
    &[("chrome", "chrome.exe"), ("msedge", "msedge.exe"), ("308046b0af4a39cb", "firefox.exe"), ("e7cf176e110c211b", "firefox.exe")];

pub(super) struct Win {
    pub(super) hwnd: isize,
    title: String,
    exe: String,
    id: Option<String>,
}

pub(super) fn pick(aumid: &str, wins: &[Win]) -> Option<(Player, Option<isize>)> {
    // Desktop and Store builds both run Spotify.exe.
    if aumid.to_ascii_lowercase().contains("spotify") {
        let w = wins.iter().find(|w| w.exe.eq_ignore_ascii_case("spotify.exe"));
        return Some((Player::Spotify, w.map(|w| w.hwnd)));
    }
    let same_app = |w: &Win| {
        w.id.as_deref().is_some_and(|id| id.eq_ignore_ascii_case(aumid))
            || w.exe.eq_ignore_ascii_case(aumid)
            || SHORT_IDS.iter().any(|(id, exe)| id.eq_ignore_ascii_case(aumid) && exe.eq_ignore_ascii_case(&w.exe))
    };
    wins.iter()
        .find(|w| youtube_title(&w.title) && BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(&w.exe)) && same_app(w))
        .map(|w| (Player::YouTube, Some(w.hwnd)))
}

fn youtube_title(title: &str) -> bool {
    let page = title.strip_prefix('(').and_then(|t| t.split_once(") ")).map_or(title, |(_, t)| t);
    title.contains("- YouTube") || page.starts_with("YouTube")
}

pub(super) fn windows() -> Vec<Win> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe { (*(lparam.0 as *mut Vec<HWND>)).push(hwnd) };
        true.into()
    }
    let mut hwnds: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut hwnds as isize)) };
    let me = std::process::id();
    hwnds
        .into_iter()
        .filter_map(|hwnd| {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            // Our own windows are skipped: GetWindowText would wait on the UI thread.
            if pid == me || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
                return None;
            }
            let mut buf = [0u16; 512];
            let n = unsafe { GetWindowTextW(hwnd, &mut buf) }.clamp(0, buf.len() as i32) as usize;
            if n == 0 {
                return None;
            }
            let title = String::from_utf16_lossy(&buf[..n]);
            let hwnd = hwnd.0 as isize;
            let id = if youtube_title(&title) { window_app_id(hwnd) } else { None };
            Some(Win { hwnd, title, exe: exe_name(pid)?, id })
        })
        .collect()
}

fn exe_name(pid: u32) -> Option<String> {
    let process = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?) };
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    let path = String::from_utf16_lossy(buf.get(..len as usize)?);
    path.rsplit('\\').next().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{Player, Win, pick};

    fn win(hwnd: isize, title: &str, exe: &str, id: Option<&str>) -> Win {
        Win { hwnd, title: title.into(), exe: exe.into(), id: id.map(Into::into) }
    }

    #[test]
    fn pick_spotify_and_youtube_only() {
        let chrome_yt = win(1, "Lofi beats - YouTube - Google Chrome", "chrome.exe", Some("Chrome"));
        let spotify = win(2, "Daft Punk - One More Time", "Spotify.exe", None);
        let discord = win(3, "#general | Friends - Discord", "Discord.exe", None);
        let all = [chrome_yt, spotify, discord];

        assert_eq!(pick("com.squirrel.Discord.Discord", &all), None);
        assert_eq!(pick("Spotify.exe", &all), Some((Player::Spotify, Some(2))));
        assert_eq!(pick("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", &all), Some((Player::Spotify, Some(2))));
        assert_eq!(pick("Spotify.exe", &[]), Some((Player::Spotify, None)));
        assert_eq!(pick("Chrome", &all), Some((Player::YouTube, Some(1))));
        assert_eq!(pick("Chrome._crx_magkoliahgffibhgfkmoealggombgknl", &all), None);

        let profile = [win(4, "Mix - YouTube - Google Chrome", "chrome.exe", Some("Chrome.UserData.Profile2"))];
        assert_eq!(pick("Chrome", &profile), Some((Player::YouTube, Some(4))));
        let edge = [win(5, "Video - YouTube and 3 more pages - Personal - Microsoft\u{200b} Edge", "msedge.exe", Some("MSEdge"))];
        assert_eq!(pick("MSEdge", &edge), Some((Player::YouTube, Some(5))));
        let firefox = [win(6, "(2) Video - YouTube \u{2014} Mozilla Firefox", "firefox.exe", None)];
        assert_eq!(pick("308046B0AF4A39CB", &firefox), Some((Player::YouTube, Some(6))));
        let ytm = [win(7, "YouTube Music", "chrome.exe", Some("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod"))];
        assert_eq!(pick("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod", &ytm), Some((Player::YouTube, Some(7))));
        let brave = [win(8, "Song - YouTube - Brave", "brave.exe", Some("Brave.ABCDEF"))];
        assert_eq!(pick("Brave.ABCDEF", &brave), Some((Player::YouTube, Some(8))));

        assert_eq!(pick("Chrome", &[win(9, "Inbox - Gmail - Google Chrome", "chrome.exe", None)]), None);
        assert_eq!(pick("MSEdge", &all), None);
        let notepad = [win(10, "YouTube links - Notepad", "Notepad.exe", Some("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"))];
        assert_eq!(pick("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", &notepad), None);
        let pwa = [win(11, "Discord | #general | YouTube Fans", "chrome.exe", Some("Chrome._crx_discord"))];
        assert_eq!(pick("Chrome._crx_discord", &pwa), None);
        assert_eq!(pick("Chrome", &pwa), None);
        let audio = [win(12, "Mix - YouTube - Audio playing - Google Chrome", "chrome.exe", Some("Chrome"))];
        assert_eq!(pick("Chrome", &audio), Some((Player::YouTube, Some(12))));
        let home = [win(13, "(3) YouTube - Google Chrome", "chrome.exe", Some("Chrome"))];
        assert_eq!(pick("Chrome", &home), Some((Player::YouTube, Some(13))));
    }
}
