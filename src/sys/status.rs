//! Readings for the small widgets: battery, network, disk space, world clock, keyboard layout.

use std::time::Instant;

use windows::Win32::Foundation::{SYSTEMTIME, WIN32_ERROR};
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES, LOCALE_SISO639LANGNAME, LOCALE_SLOCALIZEDDISPLAYNAME,
    LOCALE_SNATIVELANGUAGENAME,
};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{HSTRING, PCWSTR};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub ac: bool,
}

pub fn battery() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // 128: no system battery; 255: unknown.
    if s.BatteryFlag & 128 != 0 || s.BatteryFlag == 255 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery { percent: s.BatteryLifePercent, charging: s.BatteryFlag & 8 != 0, ac: s.ACLineStatus == 1 })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Link {
    #[default]
    None,
    Wifi,
    Ethernet,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Traffic {
    pub link: Link,
    pub down: f32,
    pub up: f32,
}

#[derive(Default)]
pub struct Net {
    prev: Option<(u64, u64, Instant)>,
}

impl Net {
    pub fn sample(&mut self) -> Traffic {
        const WIFI: u32 = 71; // IF_TYPE_IEEE80211
        const ETHERNET: u32 = 6; // IF_TYPE_ETHERNET_CSMACD
        let (mut down, mut up, mut link) = (0u64, 0u64, Link::None);
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if unsafe { GetIfTable2(&mut table) } == WIN32_ERROR(0) && !table.is_null() {
            let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
            // Up and hardware (bit 0), not a filter layer repeating another adapter (bit 1).
            for r in rows.iter().filter(|r| r.OperStatus == IfOperStatusUp && r.InterfaceAndOperStatusFlags._bitfield & 3 == 1) {
                down += r.InOctets;
                up += r.OutOctets;
                link = match (link, r.Type) {
                    (_, WIFI) => Link::Wifi,
                    (Link::None, ETHERNET) => Link::Ethernet,
                    (l, _) => l,
                };
            }
            unsafe { FreeMibTable(table.cast()) };
        }
        let now = Instant::now();
        let rates = match self.prev {
            Some((d, u, t)) => {
                let s = now.duration_since(t).as_secs_f32().max(0.05);
                (down.saturating_sub(d) as f32 / s, up.saturating_sub(u) as f32 / s)
            }
            None => (0.0, 0.0),
        };
        self.prev = Some((down, up, now));
        Traffic { link, down: rates.0, up: rates.1 }
    }
}

pub fn disk_space(letter: char) -> Option<(u64, u64)> {
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!("{letter}:\\")), Some(&mut free), Some(&mut total), None) }.ok()?;
    (total > 0).then_some((free, total))
}

pub fn system_drive() -> char {
    std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).filter(char::is_ascii_alphabetic).unwrap_or('C')
}

pub struct Zone(DYNAMIC_TIME_ZONE_INFORMATION);

impl Zone {
    pub fn find(key: &str) -> Option<Zone> {
        let mut i = 0;
        loop {
            let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
                return None;
            }
            if utf16(&z.TimeZoneKeyName).eq_ignore_ascii_case(key) {
                return Some(Zone(z));
            }
            i += 1;
        }
    }

    pub fn now(&self) -> Option<SYSTEMTIME> {
        let utc = unsafe { GetSystemTime() };
        let mut local = SYSTEMTIME::default();
        unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(&self.0), &utc, &mut local) }.ok()?;
        Some(local)
    }
}

pub fn keyboard() -> Option<(String, String, String)> {
    let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) };
    let hkl = unsafe { GetKeyboardLayout(thread) };
    let lang = (hkl.0 as usize & 0xFFFF) as u32;
    let mut name = [0u16; 85];
    let n = unsafe { LCIDToLocaleName(lang, Some(&mut name), LOCALE_ALLOW_NEUTRAL_NAMES) };
    if n <= 1 {
        return None;
    }
    let locale = PCWSTR(name.as_ptr());
    let info = |kind: u32| {
        let mut buf = [0u16; 128];
        let n = unsafe { GetLocaleInfoEx(locale, kind, Some(&mut buf)) };
        (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
    };
    let code = info(LOCALE_SISO639LANGNAME)?.to_uppercase();
    let native = info(LOCALE_SNATIVELANGUAGENAME).map(|s| capitalized(&s)).unwrap_or_else(|| code.clone());
    let full = info(LOCALE_SLOCALIZEDDISPLAYNAME).unwrap_or_else(|| native.clone());
    Some((code, native, full))
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn utf16(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}
