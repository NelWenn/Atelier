//! The screens, and the ones that get a bar.

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;

use super::config::Screens;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Screen {
    pub device: String,
    pub name: String,
    pub rect: RECT,
    pub work: RECT,
    pub dpi: u32,
    pub primary: bool,
    pub handle: isize,
}

pub fn list() -> Vec<Screen> {
    let mut screens = monitors();
    let names = friendly_names();
    for (i, s) in screens.iter_mut().enumerate() {
        s.name = names
            .iter()
            .find(|(d, _)| d.eq_ignore_ascii_case(&s.device))
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| format!("{} {}", crate::sys::i18n::t("Écran"), i + 1));
    }
    screens
}

pub fn find(device: &str) -> Option<Screen> {
    monitors().into_iter().find(|s| s.device.eq_ignore_ascii_case(device))
}

fn monitors() -> Vec<Screen> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Vec<Screen>) };
        let mut mi = MONITORINFOEXW {
            monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() },
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut mi.monitorInfo) }.as_bool() {
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
            let (mut x, mut y) = (96, 96);
            let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
            out.push(Screen {
                device: String::from_utf16_lossy(&mi.szDevice[..n]),
                name: String::new(),
                rect: mi.monitorInfo.rcMonitor,
                work: mi.monitorInfo.rcWork,
                dpi: x.max(96),
                primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                handle: monitor.0 as isize,
            });
        }
        BOOL(1)
    }
    let mut screens: Vec<Screen> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut screens as isize)) };
    screens.sort_by_key(|s| (!s.primary, s.rect.left, s.rect.top));
    screens
}

pub fn chosen(choice: &Screens) -> Vec<Screen> {
    pick(list(), choice)
}

fn pick(all: Vec<Screen>, choice: &Screens) -> Vec<Screen> {
    let wanted: Vec<Screen> = match choice {
        Screens::All => all.clone(),
        Screens::Primary => Vec::new(),
        Screens::Only(names) => all.iter().filter(|s| names.iter().any(|n| n.eq_ignore_ascii_case(&s.device))).cloned().collect(),
    };
    if wanted.is_empty() { all.into_iter().take(1).collect() } else { wanted }
}

// GDI device name to the monitor's own name (EDID), from the display configuration.
fn friendly_names() -> Vec<(String, String)> {
    let (mut np, mut nm) = (0u32, 0u32);
    if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
    if unsafe { QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None) } != ERROR_SUCCESS
    {
        return Vec::new();
    }
    paths.truncate(np as usize);
    let utf16 = |s: &[u16]| String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]);
    paths
        .iter()
        .filter_map(|p| {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: p.sourceInfo.adapterId,
                id: p.sourceInfo.id,
            };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: p.targetInfo.adapterId,
                id: p.targetInfo.id,
            };
            let ok = unsafe { DisplayConfigGetDeviceInfo(&mut source.header) == 0 && DisplayConfigGetDeviceInfo(&mut target.header) == 0 };
            let name = utf16(&target.monitorFriendlyDeviceName);
            (ok && !name.trim().is_empty()).then(|| (utf16(&source.viewGdiDeviceName), name.trim().to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(device: &str, primary: bool) -> Screen {
        Screen { device: device.into(), name: String::new(), rect: RECT::default(), work: RECT::default(), dpi: 96, primary, handle: 0 }
    }

    #[test]
    fn a_choice_never_leaves_the_bar_nowhere() {
        let all = vec![screen(r"\\.\DISPLAY2", true), screen(r"\\.\DISPLAY1", false)];
        let devices = |c: &Screens| pick(all.clone(), c).into_iter().map(|s| s.device).collect::<Vec<_>>();
        assert_eq!(devices(&Screens::Primary), [r"\\.\DISPLAY2"]);
        assert_eq!(devices(&Screens::All), [r"\\.\DISPLAY2", r"\\.\DISPLAY1"]);
        assert_eq!(devices(&Screens::Only(vec![r"\\.\display1".into()])), [r"\\.\DISPLAY1"]);
        assert_eq!(devices(&Screens::Only(vec![r"\\.\DISPLAY7".into()])), [r"\\.\DISPLAY2"]);
        assert!(pick(Vec::new(), &Screens::All).is_empty());
        let one = vec![screen(r"\\.\DISPLAY1", true)];
        for c in [Screens::Only(vec![r"\\.\DISPLAY1".into()]), Screens::All, Screens::Primary] {
            assert_eq!(pick(one.clone(), &c).len(), 1, "{c:?}");
        }
    }
}
