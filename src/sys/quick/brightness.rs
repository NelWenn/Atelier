//! The built-in screen's brightness through WMI (WmiMonitorBrightness): absent on desktops and in VMs.

use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Variant::{VARENUM, VARIANT, VT_I4, VT_UI1, VariantClear, VariantToUInt32};
use windows::Win32::System::Wmi::{
    IEnumWbemClassObject, IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE, WbemLocator,
};
use windows::core::{BSTR, w};

// 0: not known yet, 1: no brightness control, else 2 + the level in thousandths.
static LAST: AtomicU32 = AtomicU32::new(0);

pub fn last_brightness() -> Option<f32> {
    LAST.load(Ordering::Relaxed).checked_sub(2).map(|v| v as f32 / 1000.0)
}

pub(super) fn remember(level: Option<f32>) {
    LAST.store(level.map_or(1, |v| 2 + (v.clamp(0.0, 1.0) * 1000.0) as u32), Ordering::Relaxed);
}

// Once at start, so the centre opens at its final size.
pub fn probe_brightness() {
    let _ = std::thread::Builder::new().name("brightness".into()).spawn(|| {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        remember(Wmi::connect().as_ref().and_then(Wmi::get));
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

pub struct Wmi {
    services: IWbemServices,
}

impl Wmi {
    pub fn connect() -> Option<Wmi> {
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
            let empty = BSTR::new();
            let services = locator.ConnectServer(&BSTR::from("ROOT\\WMI"), &empty, &empty, &empty, 0, &empty, None).ok()?;
            CoSetProxyBlanket(
                &services,
                10, // RPC_C_AUTHN_WINNT
                0,  // RPC_C_AUTHZ_NONE
                None,
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
            .ok()?;
            Some(Wmi { services })
        }
    }

    pub fn get(&self) -> Option<f32> {
        let obj = self.first("SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE")?;
        let level = unsafe {
            let mut v = VARIANT::default();
            obj.Get(w!("CurrentBrightness"), 0, &mut v, None, None).ok()?;
            let level = VariantToUInt32(&v).ok();
            let _ = VariantClear(&mut v);
            level?
        };
        Some(level.min(100) as f32 / 100.0)
    }

    pub fn set(&self, level: f32) {
        let _ = self.try_set((level.clamp(0.0, 1.0) * 100.0).round() as u8);
    }

    fn try_set(&self, level: u8) -> Option<()> {
        let target = self.first("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")?;
        unsafe {
            let mut path = VARIANT::default();
            target.Get(w!("__PATH"), 0, &mut path, None, None).ok()?;
            let path_text = BSTR::from(variant_text(&path)?);
            let _ = VariantClear(&mut path);
            let mut class = None;
            self.services
                .GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None)
                .ok()?;
            let mut input: Option<IWbemClassObject> = None;
            class?.GetMethod(w!("WmiSetBrightness"), 0, &mut input, std::ptr::null_mut()).ok()?;
            let args = input?.SpawnInstance(0).ok()?;
            args.Put(w!("Timeout"), 0, &number(VT_I4, 0), 0).ok()?;
            args.Put(w!("Brightness"), 0, &number(VT_UI1, level as i32), 0).ok()?;
            self.services.ExecMethod(&path_text, &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &args, None, None).ok()
        }
    }

    fn first(&self, query: &str) -> Option<IWbemClassObject> {
        unsafe {
            let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
            let found: IEnumWbemClassObject = self.services.ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), flags, None).ok()?;
            let mut row = [None];
            let mut n = 0;
            found.Next(WBEM_INFINITE, &mut row, &mut n).ok().ok()?;
            row[0].take()
        }
    }
}

fn number(vt: VARENUM, v: i32) -> VARIANT {
    let mut out = VARIANT::default();
    unsafe {
        let inner = &mut out.Anonymous.Anonymous;
        inner.vt = vt;
        if vt == VT_UI1 {
            inner.Anonymous.bVal = v as u8;
        } else {
            inner.Anonymous.lVal = v;
        }
    }
    out
}

fn variant_text(v: &VARIANT) -> Option<String> {
    let mut buf = [0u16; 1024];
    unsafe { windows::Win32::System::Variant::VariantToString(v, &mut buf).ok()? };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}
