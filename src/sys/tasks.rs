//! The bar's app list: pinned apps and running windows grouped by app, with icons and window actions.

use super::Icon;
use super::shell::shell_icon;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, PROPERTYKEY, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath};
use windows::Win32::Storage::Packaging::Appx::{APPLICATION_USER_MODEL_ID_MAX_LENGTH, GetApplicationUserModelId};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize, IBindCtx};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC};
use windows::Win32::UI::Shell::PropertiesSystem::{
    GPS_DEFAULT, IPropertyStore, SHGetPropertyStoreForWindow, SHGetPropertyStoreFromParsingName,
};
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, IShellItem, IShellItemImageFactory, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHCreateItemInKnownFolder,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DeregisterShellHookWindow, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND,
    EnumWindows, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, PostMessageW, RegisterShellHookWindow,
    RegisterWindowMessageW, SC_CLOSE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindowAsync, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_SYSCOMMAND, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_VISIBLE,
};
use windows::core::{BOOL, HSTRING, Interface, Owned, PCWSTR, PWSTR, Result, w};

pub struct AppEntry {
    pub key: String, // explicit AppUserModelID, else the lowercase exe path
    pub name: String,
    pub windows: Vec<isize>, // most recently active first; empty when not running
    pub pinned: Option<String>,
    pub icon: Option<Rc<Icon>>,
    pub aumid: Option<String>,
    pub exe: Option<String>,
}

pub struct TaskList {
    pub apps: Vec<AppEntry>,
    pub active: Option<usize>,
}

struct Pin {
    lnk: String,
    key: String,
    // Lowercased link target: windows keyed by exe still join a pin keyed by AUMID.
    target: Option<String>,
    name: String,
    aumid: Option<String>,
    path: Option<String>,
}

impl Pin {
    fn owns(&self, g: &Group) -> bool {
        g.key.eq_ignore_ascii_case(&self.key) || self.target.as_deref() == Some(g.key.as_str())
    }
}

struct Group {
    key: String,
    aumid: Option<String>,
    exe: Option<String>,
    title: String,
    windows: Vec<isize>,
}

pub struct Tasks {
    icon_px: u32,
    icons: HashMap<String, Option<Rc<Icon>>>,
    pins: Vec<Pin>,
    pin_sig: Vec<(PathBuf, Option<SystemTime>)>,
    order: Vec<String>,
    names: HashMap<String, String>,
}

impl Tasks {
    pub fn new(icon_px: u32) -> Tasks {
        Tasks { icon_px, icons: HashMap::new(), pins: Vec::new(), pin_sig: Vec::new(), order: Vec::new(), names: HashMap::new() }
    }

    pub fn set_icon_px(&mut self, icon_px: u32) {
        self.icon_px = icon_px;
        self.icons.clear();
    }

    pub fn refresh(&mut self, exclude_pid: u32) -> TaskList {
        self.load_pins();
        let px = self.icon_px;
        let mut running = running_groups(exclude_pid);
        let mut apps = Vec::new();
        for pin in &self.pins {
            let g = running.iter().position(|g| pin.owns(g)).map(|i| running.remove(i));
            let icon = cached(&mut self.icons, &pin.key, || shell_icon(parse_item(&pin.lnk), px));
            apps.push(AppEntry {
                key: pin.key.clone(),
                name: pin.name.clone(),
                aumid: pin.aumid.clone().or_else(|| g.as_ref()?.aumid.clone()),
                exe: g.as_ref().and_then(|g| g.exe.clone()).or_else(|| pin.path.clone()),
                windows: g.map(|g| g.windows).unwrap_or_default(),
                pinned: Some(pin.lnk.clone()),
                icon,
            });
        }
        self.order.retain(|k| running.iter().any(|g| g.key == *k));
        for g in &running {
            if !self.order.contains(&g.key) {
                self.order.push(g.key.clone());
            }
        }
        running.sort_by_key(|g| self.order.iter().position(|k| *k == g.key));
        for g in running {
            let icon = cached(&mut self.icons, &g.key, || {
                // Some AUMIDs (browser profiles) are missing from AppsFolder: fall back to the exe.
                g.aumid.as_deref().and_then(|id| shell_icon(apps_item(id), px)).or_else(|| shell_icon(parse_item(g.exe.as_deref()?), px))
            });
            let name = self
                .names
                .entry(g.key.clone())
                .or_insert_with(|| app_name(g.aumid.as_deref(), g.exe.as_deref()).unwrap_or(g.title))
                .clone();
            apps.push(AppEntry { key: g.key, name, windows: g.windows, pinned: None, icon, aumid: g.aumid, exe: g.exe });
        }
        self.icons.retain(|k, _| apps.iter().any(|a| a.key == *k));
        self.names.retain(|k, _| apps.iter().any(|a| a.key == *k));

        let fg = unsafe { GetForegroundWindow() };
        let root = unsafe { GetAncestor(fg, GA_ROOTOWNER) };
        let active = apps.iter().position(|a| a.windows.iter().any(|&w| w == fg.0 as isize || w == root.0 as isize));
        TaskList { apps, active }
    }

    fn load_pins(&mut self) {
        let sig = super::pins::list();
        if sig != self.pin_sig {
            self.pins = sig.iter().map(|(p, _)| read_pin(p)).collect();
            self.pin_sig = sig;
        }
    }
}

fn app_name(aumid: Option<&str>, exe: Option<&str>) -> Option<String> {
    aumid
        .and_then(|id| apps_item::<IShellItem>(id).ok())
        .and_then(|item| super::pins::display_name(&item))
        .or_else(|| super::pins::file_description(exe?))
        .or_else(|| Some(Path::new(exe?).file_stem()?.to_string_lossy().into_owned()))
}

// Minimizes the app if in front, else brings it up: the bar must never take activation.
pub fn activate(app: &AppEntry) {
    let Some(&first) = app.windows.first() else {
        if let Some(lnk) = app.pinned.clone() {
            shell_open(move || Some(lnk));
        }
        return;
    };
    let hwnd = HWND(first as *mut c_void);
    if unsafe { !IsIconic(hwnd).as_bool() && GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) == hwnd } {
        let _ = unsafe { ShowWindowAsync(hwnd, SW_MINIMIZE) }; // async: a hung app must not freeze the bar
    } else {
        focus_window(first);
    }
}

pub fn focus_window(hwnd: isize) {
    let hwnd = HWND(hwnd as *mut c_void);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn launch_new(app: &AppEntry) {
    let (lnk, aumid, exe) = (app.pinned.clone(), app.aumid.clone(), app.exe.clone());
    shell_open(move || {
        let apps = || aumid.filter(|id| apps_item::<IShellItem>(id).is_ok()).map(|id| format!(r"shell:AppsFolder\{id}"));
        lnk.or_else(apps).or(exe)
    });
}

pub fn close_window(hwnd: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut c_void)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)) };
}

pub fn close_all(app: &AppEntry) {
    app.windows.iter().for_each(|&w| close_window(w));
}

pub fn window_title(hwnd: isize) -> String {
    text(|b| unsafe { GetWindowTextW(HWND(hwnd as *mut c_void), b) })
}

// ShellExecute can block (slow targets, error dialogs): run it on its own STA thread.
pub(super) fn shell_open(target: impl FnOnce() -> Option<String> + Send + 'static) {
    let _ = std::thread::Builder::new().spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        if let Some(t) = target() {
            unsafe { ShellExecuteW(None, PCWSTR::null(), &HSTRING::from(t), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
        }
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
    });
}

pub fn register_shell_hook(hwnd: HWND) -> u32 {
    let _ = unsafe { RegisterShellHookWindow(hwnd) };
    unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) }
}

pub fn unregister_shell_hook(hwnd: HWND) {
    let _ = unsafe { DeregisterShellHookWindow(hwnd) };
}

// Alt-Tab rules.
fn eligible(style: u32, exstyle: u32, has_owner: bool, cloaked: bool, title_len: usize, class: &str) -> bool {
    let app_window = exstyle & WS_EX_APPWINDOW.0 != 0;
    style & WS_VISIBLE.0 != 0
        && !cloaked
        && title_len > 0
        && (app_window || (!has_owner && exstyle & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0))
        // Top-level CoreWindows are shell flyouts; UWP apps show through ApplicationFrameWindow.
        && !matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow")
}

fn top_level() -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe { (*(lparam.0 as *mut Vec<HWND>)).push(hwnd) };
        true.into()
    }
    let mut hwnds: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut hwnds as isize)) };
    hwnds
}

fn app_window(hwnd: HWND, exclude_pid: u32) -> Option<(u32, String)> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    if pid == exclude_pid || style & WS_VISIBLE.0 == 0 {
        return None;
    }
    let exstyle = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    let has_owner = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok();
    let mut cloaked = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32) };
    let title = text(|b| unsafe { GetWindowTextW(hwnd, b) });
    let class = text(|b| unsafe { GetClassNameW(hwnd, b) });
    eligible(style, exstyle, has_owner, cloaked != 0, title.len(), &class).then_some((pid, title))
}

pub fn covered(area: RECT, exclude_pid: u32) -> bool {
    top_level().into_iter().any(|hwnd| {
        let mut r = RECT::default();
        let framed = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32) };
        if framed.is_err() && unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
            return false;
        }
        overlap(&r, &area) && !unsafe { IsIconic(hwnd) }.as_bool() && app_window(hwnd, exclude_pid).is_some()
    })
}

fn overlap(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

// Moves are only followed for one process: the pointer raises one per mouse move.
pub struct Watch {
    hooks: Vec<HWINEVENTHOOK>,
    moves: Option<(u32, HWINEVENTHOOK)>,
    proc: WINEVENTPROC,
}

const WATCH_FLAGS: u32 = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;

pub fn watch_windows(proc: WINEVENTPROC) -> Option<Watch> {
    let ranges = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ];
    let hooks: Vec<HWINEVENTHOOK> = ranges.iter().map(|&(a, b)| unsafe { SetWinEventHook(a, b, None, proc, 0, 0, WATCH_FLAGS) }).collect();
    let watch = Watch { hooks: hooks.into_iter().filter(|h| !h.0.is_null()).collect(), moves: None, proc };
    (watch.hooks.len() == ranges.len()).then_some(watch)
}

impl Watch {
    pub fn follow(&mut self, pid: u32) {
        if self.moves.is_some_and(|(p, _)| p == pid) {
            return;
        }
        if let Some((_, h)) = self.moves.take() {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        if pid != 0 {
            let h =
                unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, self.proc, pid, 0, WATCH_FLAGS) };
            self.moves = (!h.0.is_null()).then_some((pid, h));
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        for &h in self.hooks.iter().chain(self.moves.as_ref().map(|(_, h)| h)) {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
}

pub fn foreground_pid() -> u32 {
    let mut pid = 0;
    let fg = unsafe { GetForegroundWindow() };
    if !fg.is_invalid() {
        unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    }
    pid
}

fn running_groups(exclude_pid: u32) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for hwnd in top_level() {
        let Some((pid, title)) = app_window(hwnd, exclude_pid) else { continue };
        // Packaged apps carry their AUMID on the process, not the window.
        let aumid = window_aumid(hwnd).or_else(|| package_aumid(pid));
        let exe = exe_path(pid);
        let key = match (&aumid, &exe) {
            (Some(id), _) => id.clone(),
            (None, Some(p)) => p.to_lowercase(),
            (None, None) => format!("pid:{pid}"),
        };
        match groups.iter_mut().find(|g| g.key == key) {
            Some(g) => g.windows.push(hwnd.0 as isize),
            None => groups.push(Group { key, aumid, exe, title, windows: vec![hwnd.0 as isize] }),
        }
    }
    groups
}

fn text(get: impl FnOnce(&mut [u16]) -> i32) -> String {
    let mut buf = [0u16; 256];
    let n = get(&mut buf).clamp(0, buf.len() as i32) as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn window_aumid(hwnd: HWND) -> Option<String> {
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    prop_string(&store, &PKEY_AppUserModel_ID)
}

pub(super) fn prop_string(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    let s = unsafe { store.GetValue(key) }.ok()?.to_string();
    (!s.is_empty()).then_some(s)
}

fn exe_path(pid: u32) -> Option<String> {
    let process = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?) };
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    Some(String::from_utf16_lossy(buf.get(..len as usize)?))
}

fn package_aumid(pid: u32) -> Option<String> {
    let process = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?) };
    let mut buf = [0u16; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize];
    let mut len = buf.len() as u32;
    if unsafe { GetApplicationUserModelId(*process, &mut len, Some(PWSTR(buf.as_mut_ptr()))) } != ERROR_SUCCESS {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0)?;
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
}

fn read_pin(lnk: &Path) -> Pin {
    let store: Option<IPropertyStore> =
        unsafe { SHGetPropertyStoreFromParsingName(&HSTRING::from(lnk), None::<&IBindCtx>, GPS_DEFAULT) }.ok();
    let lnk_s = lnk.to_string_lossy().into_owned();
    let aumid = store.as_ref().and_then(|s| prop_string(s, &PKEY_AppUserModel_ID));
    let path = store.as_ref().and_then(|s| prop_string(s, &PKEY_Link_TargetParsingPath));
    let target = path.as_ref().map(|p| p.to_lowercase());
    let key = aumid.clone().or_else(|| target.clone()).unwrap_or_else(|| lnk_s.to_lowercase());
    let name = lnk.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // No disk check: a network target could stall the UI thread.
    let path = path.filter(|p| Path::new(p).is_absolute());
    Pin { lnk: lnk_s, key, target, name, aumid, path }
}

fn parse_item(path: &str) -> Result<IShellItemImageFactory> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None::<&IBindCtx>) }
}

pub(super) fn apps_item<T: Interface>(aumid: &str) -> Result<T> {
    unsafe { SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, &HSTRING::from(aumid)) }
}

fn cached(icons: &mut HashMap<String, Option<Rc<Icon>>>, key: &str, load: impl FnOnce() -> Option<Icon>) -> Option<Rc<Icon>> {
    icons.entry(key.to_owned()).or_insert_with(|| load().map(Rc::new)).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_tab_rules() {
        let vis = WS_VISIBLE.0;
        let (app, tool, noact) = (WS_EX_APPWINDOW.0, WS_EX_TOOLWINDOW.0, WS_EX_NOACTIVATE.0);
        assert!(eligible(vis, 0, false, false, 7, "Notepad"));
        assert!(!eligible(0, 0, false, false, 7, "Notepad"));
        assert!(!eligible(vis, 0, false, true, 7, "Notepad"));
        assert!(!eligible(vis, 0, false, false, 0, "Notepad"));
        assert!(!eligible(vis, 0, true, false, 7, "#32770"));
        assert!(eligible(vis, app, true, false, 7, "#32770"));
        assert!(!eligible(vis, tool, false, false, 7, "X"));
        assert!(!eligible(vis, noact, false, false, 7, "X"));
        assert!(eligible(vis, tool | noact | app, false, false, 7, "X"));
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let bar = r(0, 1000, 1920, 1080);
        assert!(overlap(&r(0, 0, 1920, 1040), &bar), "maximized");
        assert!(!overlap(&r(0, 0, 1920, 1000), &bar), "ends where the bar starts");
        assert!(!overlap(&r(1920, 900, 2500, 1080), &bar), "on the next screen");
        assert!(!eligible(vis, app, true, true, 7, "X"));
        for class in ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow"] {
            assert!(!eligible(vis, app, false, false, 7, class));
        }
    }
}
