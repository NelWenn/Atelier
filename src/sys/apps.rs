//! Installed apps (the Start menu's AppsFolder), and opening the chosen file and task managers.

use std::path::Path;

use super::Icon;
use super::pins::{file_description, item_name};
use super::shell::shell_icon;
use super::tasks::apps_item;
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IBindCtx,
};
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, BHID_EnumItems, IApplicationActivationManager, IEnumShellItems, IShellItem, IShellItem2,
    SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    FileManager,
    TaskManager,
}

impl Role {
    pub fn default_name(self) -> &'static str {
        crate::sys::i18n::t(match self {
            Role::FileManager => "Explorateur de fichiers",
            Role::TaskManager => "Gestionnaire des tâches",
        })
    }

    fn system_exe(self) -> String {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        match self {
            Role::FileManager => format!(r"{windir}\explorer.exe"),
            Role::TaskManager => format!(r"{windir}\System32\Taskmgr.exe"),
        }
    }
}

// App IDs: an AppsFolder ID or an exe path; "" means Windows' own app.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    pub exe: Option<String>,
}

pub fn list() -> Vec<App> {
    let mut apps = Vec::new();
    let folder = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None::<&IBindCtx>) };
    let Ok(items) = folder.and_then(|f| unsafe { f.BindToHandler::<_, IEnumShellItems>(None::<&IBindCtx>, &BHID_EnumItems) }) else {
        return apps;
    };
    loop {
        let mut got = [None];
        if unsafe { items.Next(&mut got, None) }.is_err() {
            break;
        }
        let Some(item) = got[0].take() else { break };
        let (Some(id), Some(name)) = (item_name(&item, SIGDN_PARENTRELATIVEPARSING), item_name(&item, SIGDN_NORMALDISPLAY)) else {
            continue;
        };
        if apps.iter().any(|a: &App| a.id == id) {
            continue;
        }
        let exe = exe_of(&item);
        apps.push(App { id, name, exe });
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

pub fn suggested(role: Role, apps: &[App]) -> Vec<&App> {
    let system = role.system_exe().to_lowercase();
    apps.iter()
        .filter(|a| {
            fits(role, &a.name, &a.id) && a.exe.as_ref().is_none_or(|e| e.to_lowercase() != system) && a.id != "Microsoft.Windows.Explorer"
        })
        .collect()
}

fn fits(role: Role, name: &str, id: &str) -> bool {
    let (name, id) = (name.to_lowercase(), id.to_lowercase());
    // A Mac app shared by Parallels can neither open Windows folders nor watch Windows.
    if name.ends_with("(mac)") {
        return false;
    }
    match role {
        Role::FileManager => {
            name.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "file" | "files" | "fichier" | "fichiers"))
                || ["commander", "explorer++", "opus", "xyplorer", "q-dir", "tablacus", "salamander", "xplorer²", "xplorer2"]
                    .iter()
                    .any(|k| name.contains(k))
                || id.contains("filemanager")
        }
        Role::TaskManager => {
            [
                "argus",
                "task manager",
                "gestionnaire des tâches",
                "system informer",
                "process explorer",
                "process hacker",
                "moniteur de ressources",
                "resource monitor",
                "process lasso",
            ]
            .iter()
            .any(|k| name.contains(k))
                || ["taskmanager", "systeminformer"].iter().any(|k| id.contains(k))
        }
    }
}

pub fn name(role: Role, id: &str) -> String {
    if id.is_empty() {
        return role.default_name().into();
    }
    if Path::new(id).is_absolute() {
        let stem = || Path::new(id).file_stem().map(|s| s.to_string_lossy().into_owned());
        return file_description(id).or_else(stem).unwrap_or_else(|| id.into());
    }
    apps_item::<IShellItem>(id).ok().and_then(|i| item_name(&i, SIGDN_NORMALDISPLAY)).unwrap_or_else(|| id.into())
}

pub fn icon(role: Role, id: &str, px: u32) -> Option<Icon> {
    let path = |p: &str| unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None::<&IBindCtx>) };
    match id {
        "" => shell_icon(path(&role.system_exe()), px),
        id if Path::new(id).is_absolute() => shell_icon(path(id), px),
        id => shell_icon(apps_item(id), px),
    }
}

pub fn open_folder(id: &str, folder: impl FnOnce() -> Option<String> + Send + 'static) {
    let id = id.to_owned();
    spawn(move || {
        let Some(folder) = folder() else { return };
        if id.is_empty() || !start(&id, Some(&folder)) {
            execute(&folder, None);
        }
    });
}

pub fn open_task_manager(id: &str) {
    let id = id.to_owned();
    spawn(move || {
        if id.is_empty() || !start(&id, None) {
            execute("taskmgr.exe", None);
        }
    });
}

pub fn launch(id: &str) {
    let id = id.to_owned();
    spawn(move || _ = start(&id, None));
}

pub fn open_file(path: &str) {
    let path = path.to_owned();
    spawn(move || _ = execute(&path, None));
}

pub fn launch_as_admin(id: &str) {
    let item = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
    spawn(move || unsafe { _ = ShellExecuteW(None, w!("runas"), &item, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) });
}

// The folder that holds a file, with the file selected.
pub fn show_in_folder(path: &str) {
    let arg = format!("/select,\"{path}\"");
    spawn(move || _ = execute("explorer.exe", Some(&arg)));
}

// Starting an app can block (slow disk, a dialog): done on its own STA thread.
fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        f();
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
    });
}

fn start(id: &str, arg: Option<&str>) -> bool {
    let quoted = arg.map(|a| format!("\"{a}\""));
    if Path::new(id).is_absolute() {
        return execute(id, quoted.as_deref());
    }
    // A packaged app gets its argument through activation.
    if id.contains('!')
        && let Ok(manager) =
            unsafe { CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER) }
        && unsafe { manager.ActivateApplication(&HSTRING::from(id), &HSTRING::from(quoted.as_deref().unwrap_or_default()), AO_NONE) }
            .is_ok()
    {
        return true;
    }
    if quoted.is_some()
        && let Some(exe) = apps_item::<IShellItem>(id).ok().and_then(|i| exe_of(&i))
        && execute(&exe, quoted.as_deref())
    {
        return true;
    }
    execute(&format!(r"shell:AppsFolder\{id}"), None)
}

fn execute(file: &str, params: Option<&str>) -> bool {
    let params = params.map(HSTRING::from);
    let p = params.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr()));
    let h = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(file), p, PCWSTR::null(), SW_SHOWNORMAL) };
    h.0 as usize > 32
}

fn exe_of(item: &IShellItem) -> Option<String> {
    use windows::core::Interface;
    let item2: IShellItem2 = item.cast().ok()?;
    let p = unsafe { item2.GetString(&PKEY_Link_TargetParsingPath) }.ok()?;
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s.filter(|s| s.to_lowercase().ends_with(".exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_managers_and_task_managers_by_name() {
        let fm = |n: &str, id: &str| fits(Role::FileManager, n, id);
        assert!(fm("Atlas File Manager", "CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas"));
        assert!(fm("Files", "49306atecsolution.FilesUWP_et10x9a9vyk8t!App"));
        assert!(fm("Total Commander", r"{6D809377-6AF0-444B-8957-A3773F02200E}\totalcmd\TOTALCMD64.EXE"));
        assert!(fm("Explorer++", "x"));
        assert!(!fm("Atlas", r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\AtlasDesktop"));
        assert!(!fm("Process Explorer", "procexp"));
        assert!(!fm("Firefox", "308046B0AF4A39CB"));
        assert!(!fm("FileZilla", "FileZilla"));
        assert!(!fm("Échange de fichiers Bluetooth (Mac)", "{X}\\Bluetooth File Exchange.app"));
        let tm = |n: &str, id: &str| fits(Role::TaskManager, n, id);
        assert!(tm("Argus", "dev.argus.taskmanager"));
        assert!(tm("System Informer", "x"));
        assert!(tm("Gestionnaire des tâches", "Microsoft.AutoGenerated.{F9BA49F8-6791-D89D-CCEC-71D3D9C0C7AE}"));
        assert!(!tm("Atlas File Manager", "CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas"));
    }

    #[test]
    fn the_system_app_is_not_suggested_twice() {
        let app = |id: &str, name: &str, exe: Option<String>| App { id: id.into(), name: name.into(), exe };
        let apps = [
            app("Microsoft.Windows.Explorer", "Explorateur de fichiers", None),
            app("CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas", "Atlas File Manager", None),
            app("Microsoft.AutoGenerated.{X}", "Gestionnaire des tâches", Some(Role::TaskManager.system_exe().to_uppercase())),
            app("dev.argus.taskmanager", "Argus", Some(r"C:\Program Files\Argus\argus.exe".into())),
        ];
        let ids = |role| suggested(role, &apps).iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(Role::FileManager), ["CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas"]);
        assert_eq!(ids(Role::TaskManager), ["dev.argus.taskmanager"]);
    }
}
