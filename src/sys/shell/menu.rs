//! A file's own shell context menu, and dragging it out of the bar.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{IBindCtx, IDataObject};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropSource};
use windows::Win32::UI::Shell::{
    BHID_DataObject, BHID_SFUIObject, CMF_NORMAL, CMINVOKECOMMANDINFO, IContextMenu, IContextMenu2, IContextMenu3, IShellItem,
    SHCreateItemFromParsingName, SHDoDragDrop,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_DRAWITEM, WM_INITMENUPOPUP,
    WM_MEASUREITEM, WM_MENUCHAR,
};
use windows::core::{HSTRING, Interface, PCSTR};

fn item(path: &str) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None::<&IBindCtx>) }.ok()
}

// Runs until the drop, in its own loop: OLE must be initialized.
pub fn drag_out(path: &str) {
    let Some(data) = item(path).and_then(|i| unsafe { i.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject) }.ok()) else {
        return;
    };
    let _ = unsafe { SHDoDragDrop(None, &data, None::<&IDropSource>, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK) };
}

// The shell menu being shown: its owner-drawn parts need the owner's menu messages (menu_message).
thread_local! {
    static MENU: std::cell::RefCell<Option<IContextMenu2>> = const { std::cell::RefCell::new(None) };
}

pub fn context_menu(owner: HWND, path: &str, x: i32, y: i32) -> bool {
    let Some(menu) = item(path).and_then(|i| unsafe { i.BindToHandler::<_, IContextMenu>(None::<&IBindCtx>, &BHID_SFUIObject) }.ok())
    else {
        return false;
    };
    let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else { return false };
    let ran = unsafe {
        if menu.QueryContextMenu(hmenu, 0, 1, 0x7FFF, CMF_NORMAL).is_err() {
            false
        } else {
            MENU.with(|m| *m.borrow_mut() = menu.cast::<IContextMenu2>().ok());
            let cmd = TrackPopupMenuEx(hmenu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, owner, None).0;
            MENU.with(|m| m.borrow_mut().take());
            cmd > 0 && {
                let info = CMINVOKECOMMANDINFO {
                    cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                    hwnd: owner,
                    lpVerb: PCSTR((cmd - 1) as usize as *const u8), // MAKEINTRESOURCE: the command's offset
                    nShow: SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                menu.InvokeCommand(&info).is_ok()
            }
        }
    };
    unsafe { _ = DestroyMenu(hmenu) };
    ran
}

pub fn menu_message(msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(msg, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
        return None;
    }
    MENU.with(|m| {
        let m = m.borrow();
        let menu = m.as_ref()?;
        match menu.cast::<IContextMenu3>() {
            Ok(m3) => {
                let mut r = LRESULT(0);
                unsafe { m3.HandleMenuMsg2(msg, wp, lp, Some(&mut r)) }.ok()?;
                Some(r)
            }
            Err(_) => unsafe { menu.HandleMenuMsg(msg, wp, lp) }.ok().map(|()| LRESULT(0)),
        }
    })
}
