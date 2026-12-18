//! Drag and drop onto the bar, with the shell's drag image; the trash hands drops to the Recycle Bin.

use super::pins::{is_folder, item_name};
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, DVASPECT_CONTENT, FORMATETC, IBindCtx, IDataObject, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop,
    ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{
    CLSID_DragDropHelper, DragQueryFileW, HDROP, IDropTargetHelper, IShellItem, IShellItemArray, SHCreateItemFromParsingName,
    SHCreateShellItemArrayFromDataObject, SIGDN_DESKTOPABSOLUTEPARSING,
};
use windows::core::{HSTRING, Ref, Result, implement};

const MAX_ITEMS: u32 = 64; // a huge drop must not stall the UI thread

pub struct DroppedItem {
    pub parsing_name: String,
    pub is_folder: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    No,
    Pin,
    Bin,
}

pub enum DragEvent {
    Over { x: i32, y: i32, folders: bool },
    Leave,
    Drop { x: i32, y: i32, items: Vec<DroppedItem> }, // keep the handler short: the source waits for it
}

pub struct DropTarget {
    hwnd: HWND,
}

impl Drop for DropTarget {
    fn drop(&mut self) {
        let _ = unsafe { RevokeDragDrop(self.hwnd) };
    }
}

// The UI thread must call OleInitialize first.
pub fn register(hwnd: HWND, handler: Box<dyn Fn(DragEvent) -> Answer>) -> Option<DropTarget> {
    let helper = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok();
    let ui = Ui {
        hwnd,
        handler,
        helper,
        items: Cell::new(false),
        folders: Cell::new(false),
        data: RefCell::new(None),
        bin: RefCell::new(None),
        in_bin: Cell::new(false),
    };
    let target: IDropTarget = Target(ui).into();
    unsafe { RegisterDragDrop(hwnd, &target) }.ok()?;
    Some(DropTarget { hwnd })
}

#[implement(IDropTarget, Agile = false)]
struct Target(Ui);

struct Ui {
    hwnd: HWND,
    handler: Box<dyn Fn(DragEvent) -> Answer>,
    helper: Option<IDropTargetHelper>,
    items: Cell<bool>,
    folders: Cell<bool>,
    data: RefCell<Option<IDataObject>>,
    bin: RefCell<Option<IDropTarget>>,
    in_bin: Cell<bool>,
}
// SAFETY: OLE calls a non-agile target only on the thread that registered it, and releases it there.
unsafe impl Send for Ui {}
unsafe impl Sync for Ui {}

impl Ui {
    fn over(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> DROPEFFECT {
        let said =
            if self.items.get() { (self.handler)(DragEvent::Over { x: pt.x, y: pt.y, folders: self.folders.get() }) } else { Answer::No };
        if said == Answer::Bin
            && let Some(e) = self.to_bin(keys, pt, effect, false)
        {
            return e;
        }
        self.leave_bin();
        answer(effect, said == Answer::Pin)
    }

    fn to_bin(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT, drop: bool) -> Option<DROPEFFECT> {
        if self.bin.borrow().is_none() {
            *self.bin.borrow_mut() = super::shell::recycle_bin_target();
        }
        let bin = self.bin.borrow().clone()?;
        let data = self.data.borrow().clone()?;
        unsafe {
            if !self.in_bin.replace(true) {
                bin.DragEnter(&data, keys, *pt, effect).ok()?;
            } else if !drop {
                bin.DragOver(keys, *pt, effect).ok()?;
            }
            if drop {
                self.in_bin.set(false);
                bin.Drop(&data, keys, *pt, effect).ok()?;
            }
        }
        Some(if effect.is_null() { DROPEFFECT_NONE } else { unsafe { *effect } })
    }

    fn leave_bin(&self) {
        if self.in_bin.replace(false)
            && let Some(bin) = self.bin.borrow().as_ref()
        {
            let _ = unsafe { bin.DragLeave() };
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ui = &self.0;
        let items = data.as_ref().map(read).unwrap_or_default();
        ui.items.set(!items.is_empty());
        ui.folders.set(items.iter().any(|i| i.is_folder));
        *ui.data.borrow_mut() = data.as_ref().cloned();
        let e = ui.over(keys, pt, effect);
        if let (Some(h), Some(d)) = (&ui.helper, data.as_ref()) {
            let _ = unsafe { h.DragEnter(ui.hwnd, d, &point(pt), e) };
        }
        Ok(())
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ui = &self.0;
        let e = ui.over(keys, pt, effect);
        if let Some(h) = &ui.helper {
            let _ = unsafe { h.DragOver(&point(pt), e) };
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        let ui = &self.0;
        ui.leave_bin();
        ui.data.borrow_mut().take();
        (ui.handler)(DragEvent::Leave);
        if let Some(h) = &ui.helper {
            let _ = unsafe { h.DragLeave() };
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ui = &self.0;
        let items = data.as_ref().map(read).unwrap_or_default();
        let any = !items.is_empty();
        let said = (ui.handler)(DragEvent::Drop { x: pt.x, y: pt.y, items });
        let e = match said {
            Answer::Bin if any => ui.to_bin(keys, pt, effect, true).unwrap_or_else(|| answer(effect, false)),
            _ => {
                ui.leave_bin();
                answer(effect, said == Answer::Pin && any)
            }
        };
        ui.data.borrow_mut().take();
        if let (Some(h), Some(d)) = (&ui.helper, data.as_ref()) {
            let _ = unsafe { h.Drop(d, &point(pt), e) };
        }
        Ok(())
    }
}

fn shell_array(data: &IDataObject) -> Option<IShellItemArray> {
    unsafe { SHCreateShellItemArrayFromDataObject(data) }.ok()
}

fn file_paths(data: &IDataObject) -> Vec<String> {
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let Ok(mut medium) = (unsafe { data.GetData(&format) }) else { return Vec::new() };
    let drop = HDROP(unsafe { medium.u.hGlobal.0 });
    let n = unsafe { DragQueryFileW(drop, u32::MAX, None) }.min(MAX_ITEMS);
    let paths = (0..n)
        .filter_map(|i| {
            let mut buf = vec![0u16; unsafe { DragQueryFileW(drop, i, None) } as usize + 1];
            let len = unsafe { DragQueryFileW(drop, i, Some(&mut buf)) } as usize;
            (len > 0).then(|| String::from_utf16_lossy(&buf[..len]))
        })
        .collect();
    unsafe { ReleaseStgMedium(&mut medium) };
    paths
}

fn read(data: &IDataObject) -> Vec<DroppedItem> {
    let items: Vec<IShellItem> = match shell_array(data) {
        Some(array) => {
            (0..unsafe { array.GetCount() }.unwrap_or(0).min(MAX_ITEMS)).filter_map(|i| unsafe { array.GetItemAt(i) }.ok()).collect()
        }
        None => file_paths(data)
            .iter()
            .filter_map(|p| unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None::<&IBindCtx>) }.ok())
            .collect(),
    };
    items
        .iter()
        .filter_map(|item| Some(DroppedItem { parsing_name: item_name(item, SIGDN_DESKTOPABSOLUTEPARSING)?, is_folder: is_folder(item) }))
        .collect()
}

// effect holds what the source allows on the way in, and our answer on the way out.
fn answer(effect: *mut DROPEFFECT, accept: bool) -> DROPEFFECT {
    if effect.is_null() {
        return DROPEFFECT_NONE;
    }
    let e = pick(unsafe { *effect }, accept);
    unsafe { *effect = e };
    e
}

fn pick(allowed: DROPEFFECT, accept: bool) -> DROPEFFECT {
    match accept {
        false => DROPEFFECT_NONE,
        true if allowed.0 & DROPEFFECT_LINK.0 != 0 => DROPEFFECT_LINK,
        true => DROPEFFECT(allowed.0 & DROPEFFECT_COPY.0),
    }
}

fn point(pt: &POINTL) -> POINT {
    POINT { x: pt.x, y: pt.y }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Ole::DROPEFFECT_MOVE;

    #[test]
    fn effects() {
        let all = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
        assert_eq!(pick(all, true), DROPEFFECT_LINK);
        assert_eq!(pick(all, false), DROPEFFECT_NONE);
        assert_eq!(pick(DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0), true), DROPEFFECT_COPY);
        assert_eq!(pick(DROPEFFECT_MOVE, true), DROPEFFECT_NONE);

        let mut e = all;
        assert_eq!(answer(&mut e, true), DROPEFFECT_LINK);
        assert_eq!(e, DROPEFFECT_LINK);
        assert_eq!(answer(std::ptr::null_mut(), true), DROPEFFECT_NONE);
    }
}
