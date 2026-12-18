//! Master volume of the default output device (Core Audio).

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Variant::VT_LPWSTR;

// Not Send: use it on the COM thread that created it.
pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    endpoint: IAudioEndpointVolume,
    id: Vec<u16>,
    name: String,
}

impl Audio {
    pub fn new() -> Option<Audio> {
        let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }.ok()?;
        let endpoint = unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }.ok()?;
        let id = device_id(&device)?;
        let name = friendly_name(&device).unwrap_or_default();
        Some(Audio { enumerator, endpoint, id, name })
    }

    pub fn device_name(&self) -> &str {
        &self.name
    }

    pub fn volume(&self) -> f32 {
        unsafe { self.endpoint.GetMasterVolumeLevelScalar() }.unwrap_or(0.0)
    }

    pub fn set_volume(&self, v: f32) {
        // clamp keeps a NaN, which Windows rejects (E_INVALIDARG): ignored.
        let _ = unsafe { self.endpoint.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null()) };
    }

    pub fn muted(&self) -> bool {
        unsafe { self.endpoint.GetMute() }.is_ok_and(|b| b.as_bool())
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = unsafe { self.endpoint.SetMute(muted, std::ptr::null()) };
    }

    pub fn is_default(&self) -> bool {
        unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }
            .ok()
            .and_then(|d| device_id(&d))
            .is_some_and(|id| id == self.id)
    }
}

fn device_id(device: &IMMDevice) -> Option<Vec<u16>> {
    let p = unsafe { device.GetId() }.ok()?;
    if p.is_null() {
        return None;
    }
    let id = unsafe { p.as_wide() }.to_vec();
    unsafe { CoTaskMemFree(Some(p.as_ptr() as _)) };
    Some(id)
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    let mut pv = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }.ok()?;
    let name = unsafe {
        let inner = &pv.Anonymous.Anonymous;
        let s = inner.Anonymous.pwszVal;
        (inner.vt == VT_LPWSTR && !s.is_null()).then(|| String::from_utf16_lossy(s.as_wide()))
    };
    let _ = unsafe { PropVariantClear(&mut pv) };
    name
}
