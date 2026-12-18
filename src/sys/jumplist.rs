//! Per-app jump lists in the native taskbar's order, from the shell's undocumented destination lists.

use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_IsDestListSeparator, PKEY_Link_Arguments, PKEY_Title};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IBindCtx, IPersistStream, STREAM_SEEK_CUR, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, ITEMIDLIST};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    ADLT_FREQUENT, ADLT_RECENT, ApplicationDocumentLists, CMF_DEFAULTONLY, CMINVOKECOMMANDINFO, DestinationList, IApplicationDocumentLists,
    IContextMenu, ILFree, ILGetSize, IShellItem, IShellLinkW, SEE_MASK_IDLIST, SEE_MASK_NOASYNC, SHCreateItemFromParsingName,
    SHCreateMemStream, SHELLEXECUTEINFOW, SHGetIDListFromObject, SHGetNameFromIDList, SHLoadIndirectString, SIGDN,
    SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, ShellExecuteExW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, GET_MENU_DEFAULT_ITEM_FLAGS, GetMenuDefaultItem, SW_SHOWNORMAL,
};
use windows::core::{BOOL, GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCSTR, PCWSTR, PWSTR};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Section {
    Pinned,
    Custom(String),
    Recent,
    Frequent,
    Tasks,
}

#[derive(Clone)]
pub struct JumpItem {
    pub title: String,
    pub section: Section,
    target: Target,
}

// Bytes, not COM objects: invoke runs on another thread.
#[derive(Clone)]
enum Target {
    Link(Vec<u8>),
    Item(Vec<u8>),
}

// app_id: an AUMID, or the exe path of an app without one.
pub fn load(app_id: &str, max_recent: usize) -> Vec<JumpItem> {
    let id = HSTRING::from(resolve(app_id));
    let auto = auto_list(&id);
    let docs = if auto.is_none() { doc_lists(&id) } else { None };
    // IAutomaticDestinationList list types: 0 pinned, 1 recent, 2 frequent.
    let fetch = |kind: i32, max: u32| match (&auto, &docs) {
        (Some(list), _) => list.get(kind, max),
        (None, Some(docs)) if kind != 0 => unsafe { docs.GetList(if kind == 2 { ADLT_FREQUENT } else { ADLT_RECENT }, max) }.ok(),
        _ => None,
    };

    let (mut out, mut seen, mut unlimited) = (Vec::new(), Vec::new(), usize::MAX);
    add(&mut out, &mut seen, &mut unlimited, fetch(0, i32::MAX as u32), Section::Pinned);
    // Recent and Frequent still hold the pinned items: ask for that many more.
    let max = u32::try_from(max_recent.saturating_add(out.len())).unwrap_or(u32::MAX);
    let mut budget = max_recent;

    let custom = custom_list(&id);
    let (mut own, mut tasks) = (false, None);
    if let Some(list) = &custom {
        for i in 0..list.count() {
            let mut cat = Category::default();
            if unsafe { (list.vtable().category)(list.as_raw(), i, 1, &mut cat) }.is_err() {
                continue;
            }
            match cat.kind {
                0 => {
                    own = true;
                    // The union holds the name, ours to free.
                    if let Some(name) = take(PWSTR(cat.name_or_known as *mut u16)) {
                        add(&mut out, &mut seen, &mut budget, list.items(i), Section::Custom(indirect(name)));
                    }
                }
                1 => {
                    own = true;
                    if let Some((kind, section)) = known(cat.name_or_known as u32 as i32) {
                        add(&mut out, &mut seen, &mut budget, fetch(kind, max), section);
                    }
                }
                2 => {
                    tasks.get_or_insert(i);
                }
                _ => {}
            }
        }
    }
    // No category of its own: Recent, as Explorer shows it.
    if !own {
        add(&mut out, &mut seen, &mut budget, fetch(1, max), Section::Recent);
    }
    if let (Some(list), Some(i)) = (&custom, tasks) {
        add(&mut out, &mut Vec::new(), &mut unlimited, list.items(i), Section::Tasks);
    }
    out
}

pub fn invoke(item: &JumpItem) {
    let target = item.target.clone();
    let _ = std::thread::Builder::new().spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        match target {
            Target::Link(bytes) => {
                let _ = open_link(&bytes);
            }
            Target::Item(mut pidl) => open_item(&mut pidl),
        }
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
    });
}

// Also finds IDs set only on the process (Electron apps).
pub fn window_app_id(hwnd: isize) -> Option<String> {
    let resolver = resolver()?;
    let mut id = PWSTR::null();
    let (mut prevented, mut explicit, mut embedded) = (BOOL(0), BOOL(0), BOOL(0));
    let hr = unsafe {
        (resolver.vtable().for_window)(resolver.as_raw(), HWND(hwnd as *mut c_void), &mut id, &mut prevented, &mut explicit, &mut embedded)
    };
    take(id).filter(|_| hr.is_ok())
}

// Undocumented shell interfaces, declared by hand: `usize` fields are unused vtable slots.
const CLSID_AUTO_LIST: GUID = GUID::from_u128(0xf0ae1542_f497_484b_a175_a20db09144ba);
const CLSID_APP_RESOLVER: GUID = GUID::from_u128(0x660b90c8_73a9_4b58_8cae_355b7f55341b);
const IID_CUSTOM_LIST_1507: GUID = GUID::from_u128(0xfebd543d_1f7b_4b38_940b_5933bd2cb21b); // Windows 10 1507

// IAutomaticDestinationList (Windows 10 1511+).
#[repr(transparent)]
#[derive(Clone)]
struct AutoList(IUnknown);
unsafe impl Interface for AutoList {
    type Vtable = AutoListVtbl;
    const IID: GUID = GUID::from_u128(0xe9c5ef8d_fd41_4f72_ba87_eb03bad5817c);
}
#[repr(C)]
struct AutoListVtbl {
    base: IUnknown_Vtbl,
    initialize: unsafe extern "system" fn(*mut c_void, PCWSTR, PCWSTR, PCWSTR) -> HRESULT,
    _has_list: usize,
    get_list: unsafe extern "system" fn(*mut c_void, i32, u32, u32, *const GUID, *mut *mut c_void) -> HRESULT,
}

// IInternalCustomDestinationList.
#[repr(transparent)]
#[derive(Clone)]
struct CustomList(IUnknown);
unsafe impl Interface for CustomList {
    type Vtable = CustomListVtbl;
    const IID: GUID = GUID::from_u128(0x507101cd_f6ad_46c8_8e20_eeb9e6bac47f);
}
#[repr(C)]
struct CustomListVtbl {
    base: IUnknown_Vtbl,
    _set_min_items: usize,
    set_app_id: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
    _get_slot_count: usize,
    category_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    category: unsafe extern "system" fn(*mut c_void, u32, i32, *mut Category) -> HRESULT,
    _delete_category: usize,
    category_items: unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT,
}

// APPDESTCATEGORY. kind: 0 named by the app, 1 known (KNOWNDESTCATEGORY), 2 tasks.
#[repr(C)]
#[derive(Default)]
struct Category {
    kind: i32,
    name_or_known: usize,
    count: i32,
    _reserved: [i32; 10],
}

// IApplicationResolver (Windows 8+).
#[repr(transparent)]
#[derive(Clone)]
struct Resolver(IUnknown);
unsafe impl Interface for Resolver {
    type Vtable = ResolverVtbl;
    const IID: GUID = GUID::from_u128(0xde25675a_72de_44b4_9373_05170450c140);
}
#[repr(C)]
struct ResolverVtbl {
    base: IUnknown_Vtbl,
    _for_shortcut: usize,
    for_shortcut_object: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void, *mut PWSTR) -> HRESULT,
    for_window: unsafe extern "system" fn(*mut c_void, HWND, *mut PWSTR, *mut BOOL, *mut BOOL, *mut BOOL) -> HRESULT,
}

impl AutoList {
    fn get(&self, kind: i32, max: u32) -> Option<IObjectArray> {
        let mut raw = std::ptr::null_mut();
        // Flags 1, as the shell's jump list broker passes (skips unnamed entries).
        unsafe { (self.vtable().get_list)(self.as_raw(), kind, max, 1, &IObjectArray::IID, &mut raw) }.ok().ok()?;
        (!raw.is_null()).then(|| unsafe { IObjectArray::from_raw(raw) })
    }
}

impl CustomList {
    fn count(&self) -> u32 {
        let mut n = 0;
        unsafe { (self.vtable().category_count)(self.as_raw(), &mut n) }.ok().map_or(0, |()| n)
    }

    fn items(&self, index: u32) -> Option<IObjectArray> {
        let mut raw = std::ptr::null_mut();
        unsafe { (self.vtable().category_items)(self.as_raw(), index, &IObjectArray::IID, &mut raw) }.ok().ok()?;
        (!raw.is_null()).then(|| unsafe { IObjectArray::from_raw(raw) })
    }
}

fn auto_list(id: &HSTRING) -> Option<AutoList> {
    let list: AutoList = unsafe { CoCreateInstance(&CLSID_AUTO_LIST, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()?;
    unsafe { (list.vtable().initialize)(list.as_raw(), PCWSTR(id.as_ptr()), PCWSTR::null(), PCWSTR::null()) }.ok().ok()?;
    Some(list)
}

fn custom_list(id: &HSTRING) -> Option<CustomList> {
    let unknown: IUnknown = unsafe { CoCreateInstance(&DestinationList, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()?;
    let list = [CustomList::IID, IID_CUSTOM_LIST_1507].iter().find_map(|iid| {
        let mut raw = std::ptr::null_mut();
        let ok = unsafe { unknown.query(iid, &mut raw) }.is_ok() && !raw.is_null();
        ok.then(|| unsafe { CustomList::from_raw(raw) })
    })?;
    unsafe { (list.vtable().set_app_id)(list.as_raw(), PCWSTR(id.as_ptr())) }.ok().ok()?;
    Some(list)
}

fn doc_lists(id: &HSTRING) -> Option<IApplicationDocumentLists> {
    let docs: IApplicationDocumentLists =
        unsafe { CoCreateInstance(&ApplicationDocumentLists, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()?;
    unsafe { docs.SetAppID(id) }.ok()?;
    Some(docs)
}

fn resolver() -> Option<Resolver> {
    unsafe { CoCreateInstance(&CLSID_APP_RESOLVER, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()
}

// An exe path becomes the implicit AppID the shell derives from it, asked of its resolver.
fn resolve(app_id: &str) -> String {
    if !Path::new(app_id).is_absolute() {
        return app_id.to_owned();
    }
    let implicit = || {
        let exe = HSTRING::from(app_id);
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()?;
        unsafe { link.SetPath(&exe) }.ok()?;
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(&exe, None::<&IBindCtx>) }.ok()?;
        let resolver = resolver()?;
        let mut id = PWSTR::null();
        let hr = unsafe { (resolver.vtable().for_shortcut_object)(resolver.as_raw(), link.as_raw(), item.as_raw(), &mut id) };
        take(id).filter(|_| hr.is_ok())
    };
    implicit().unwrap_or_else(|| app_id.to_owned())
}

fn known(category: i32) -> Option<(i32, Section)> {
    match category {
        1 => Some((2, Section::Frequent)),
        2 => Some((1, Section::Recent)),
        _ => None,
    }
}

fn add(out: &mut Vec<JumpItem>, seen: &mut Vec<String>, budget: &mut usize, list: Option<IObjectArray>, section: Section) {
    let Some(list) = list else { return };
    for i in 0..unsafe { list.GetCount() }.unwrap_or(0) {
        if *budget == 0 {
            return;
        }
        let Some((title, key, target)) = unsafe { list.GetAt::<IUnknown>(i) }.ok().and_then(|o| entry(&o)) else {
            continue;
        };
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        *budget -= 1;
        out.push(JumpItem { title, section: section.clone(), target });
    }
}

fn entry(object: &IUnknown) -> Option<(String, String, Target)> {
    if let Ok(item) = object.cast::<IShellItem>() {
        let pidl = Pidl::new(unsafe { SHGetIDListFromObject(&item) }.ok()?)?;
        let title = pidl.name(SIGDN_NORMALDISPLAY)?;
        let key = format!("{title}\0{}", pidl.name(SIGDN_DESKTOPABSOLUTEPARSING).unwrap_or_default()).to_uppercase();
        return Some((title, key, Target::Item(pidl.bytes())));
    }
    let link = object.cast::<IShellLinkW>().ok()?;
    let store = link.cast::<IPropertyStore>().ok();
    let prop = |key| store.as_ref().and_then(|s| unsafe { s.GetValue(key) }.ok());
    if prop(&PKEY_AppUserModel_IsDestListSeparator).is_some_and(|v| bool::try_from(&v).unwrap_or(false)) {
        return None;
    }
    let target = unsafe { link.GetIDList() }.ok().and_then(Pidl::new);
    let title = prop(&PKEY_Title)
        .map(|v| indirect(v.to_string()))
        .filter(|t| !t.is_empty())
        .or_else(|| target.as_ref()?.name(SIGDN_NORMALDISPLAY))?;
    let path = target.as_ref().and_then(|t| t.name(SIGDN_DESKTOPABSOLUTEPARSING)).unwrap_or_default();
    let args = prop(&PKEY_Link_Arguments).map(|v| v.to_string()).unwrap_or_default();
    let key = format!("{title}\0{path}\0{args}").to_uppercase();
    Some((title, key, Target::Link(save(&link)?)))
}

struct Pidl(*mut ITEMIDLIST);

impl Pidl {
    fn new(p: *mut ITEMIDLIST) -> Option<Pidl> {
        (!p.is_null()).then_some(Pidl(p))
    }

    fn name(&self, kind: SIGDN) -> Option<String> {
        take(unsafe { SHGetNameFromIDList(self.0, kind) }.ok()?)
    }

    fn bytes(&self) -> Vec<u8> {
        let len = unsafe { ILGetSize(Some(self.0.cast_const())) } as usize;
        unsafe { std::slice::from_raw_parts(self.0.cast::<u8>(), len) }.to_vec()
    }
}

impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0.cast_const())) };
    }
}

fn save(link: &IShellLinkW) -> Option<Vec<u8>> {
    let stream = unsafe { SHCreateMemStream(None) }?;
    let mut len = 0u64;
    unsafe {
        link.cast::<IPersistStream>().ok()?.Save(&stream, false).ok()?;
        stream.Seek(0, STREAM_SEEK_CUR, Some(&mut len)).ok()?;
        stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
    }
    let mut bytes = vec![0u8; usize::try_from(len).ok()?];
    let mut read = 0u32;
    unsafe { stream.Read(bytes.as_mut_ptr().cast(), u32::try_from(len).ok()?, Some(&mut read)) }.ok().ok()?;
    bytes.truncate(read as usize);
    Some(bytes)
}

fn open_link(bytes: &[u8]) -> Option<()> {
    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()?;
    unsafe { link.cast::<IPersistStream>().ok()?.Load(&SHCreateMemStream(Some(bytes))?) }.ok()?;
    let menu: IContextMenu = link.cast().ok()?;
    let popup = unsafe { CreatePopupMenu() }.ok()?;
    if unsafe { menu.QueryContextMenu(popup, 0, 1, 0x7FFF, CMF_DEFAULTONLY) }.is_ok() {
        let id = unsafe { GetMenuDefaultItem(popup, 0, GET_MENU_DEFAULT_ITEM_FLAGS(0)) };
        if id != u32::MAX && id >= 1 {
            let info = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                fMask: SEE_MASK_NOASYNC,                                        // same bit as CMIC_MASK_NOASYNC
                lpVerb: PCSTR(std::ptr::without_provenance((id - 1) as usize)), // MAKEINTRESOURCE(id - idCmdFirst)
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let _ = unsafe { menu.InvokeCommand(&info) };
        }
    }
    let _ = unsafe { DestroyMenu(popup) };
    Some(())
}

fn open_item(pidl: &mut [u8]) {
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
        lpIDList: pidl.as_mut_ptr().cast(),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let _ = unsafe { ShellExecuteExW(&mut info) };
}

// Copies, then frees, a shell-allocated string.
fn take(s: PWSTR) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let text = unsafe { s.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(s.0.cast_const().cast())) };
    text.filter(|t| !t.is_empty())
}

// Resolves "@file.dll,-id" resource strings.
fn indirect(s: String) -> String {
    if !s.starts_with('@') {
        return s;
    }
    let mut buf = [0u16; 512];
    match unsafe { SHLoadIndirectString(&HSTRING::from(&s), &mut buf, None) } {
        Ok(()) => String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]),
        Err(_) => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn hand_written_abi() {
        // Slot index (after IUnknown's 3) times pointer size, as in the shell's C++ declarations.
        let p = size_of::<usize>();
        assert_eq!(offset_of!(AutoListVtbl, initialize), 3 * p);
        assert_eq!(offset_of!(AutoListVtbl, get_list), 5 * p);
        assert_eq!(offset_of!(CustomListVtbl, set_app_id), 4 * p);
        assert_eq!(offset_of!(CustomListVtbl, category_count), 6 * p);
        assert_eq!(offset_of!(CustomListVtbl, category_items), 9 * p);
        assert_eq!(offset_of!(ResolverVtbl, for_shortcut_object), 4 * p);
        assert_eq!(offset_of!(ResolverVtbl, for_window), 5 * p);
        assert_eq!(offset_of!(Category, name_or_known), p);
    }

    #[test]
    fn known_categories() {
        assert_eq!(known(1), Some((2, Section::Frequent)));
        assert_eq!(known(2), Some((1, Section::Recent)));
        assert_eq!(known(-1), None);
        assert_eq!(known(0), None);
    }
}
