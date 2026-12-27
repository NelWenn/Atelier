//! Wi-Fi and Bluetooth radios (Windows.Devices.Radios), the connected Bluetooth device, the mobile hotspot.

use std::sync::mpsc::Sender;

use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio as WinRadio, RadioAccessStatus, RadioKind, RadioState};
use windows::Foundation::TypedEventHandler;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager, TetheringCapability, TetheringOperationalState};

use super::{Msg, Radio};

pub struct Radios {
    wifi: Option<(WinRadio, i64)>,
    bluetooth: Option<(WinRadio, i64)>,
}

impl Radios {
    pub fn open(tx: Sender<Msg>) -> Option<Radios> {
        if WinRadio::RequestAccessAsync().ok()?.join().ok()? != RadioAccessStatus::Allowed {
            return None;
        }
        let all = WinRadio::GetRadiosAsync().ok()?.join().ok()?;
        let watch = |kind: RadioKind| {
            let radio = (&all).into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind))?;
            let tx = tx.clone();
            let token = radio
                .StateChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = tx.send(Msg::Radios);
                    Ok(())
                }))
                .ok()?;
            Some((radio, token))
        };
        Some(Radios { wifi: watch(RadioKind::WiFi), bluetooth: watch(RadioKind::Bluetooth) })
    }

    pub fn states(&self) -> (Option<bool>, Option<bool>) {
        let on = |r: &Option<(WinRadio, i64)>| r.as_ref().and_then(|(r, _)| r.State().ok()).map(|s| s == RadioState::On);
        (on(&self.wifi), on(&self.bluetooth))
    }

    pub fn set(&self, which: Radio, on: bool) {
        let radio = match which {
            Radio::Wifi => &self.wifi,
            Radio::Bluetooth => &self.bluetooth,
        };
        if let Some((r, _)) = radio {
            let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|op| op.join());
        }
    }
}

impl Drop for Radios {
    fn drop(&mut self) {
        for (r, token) in [&self.wifi, &self.bluetooth].into_iter().flatten() {
            let _ = r.RemoveStateChanged(*token);
        }
    }
}

pub fn bluetooth_device() -> Option<String> {
    let selector = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected).ok()?;
    let found = DeviceInformation::FindAllAsyncAqsFilter(&selector).ok()?.join().ok()?;
    let first = found.GetAt(0).ok()?;
    Some(first.Name().ok()?.to_string_lossy()).filter(|n| !n.is_empty())
}

pub struct Hotspot(NetworkOperatorTetheringManager);

impl Hotspot {
    pub fn find() -> Option<Hotspot> {
        let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
        let able = NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&profile).ok()?;
        (able == TetheringCapability::Enabled)
            .then(|| NetworkOperatorTetheringManager::CreateFromConnectionProfile(&profile).ok().map(Hotspot))?
    }

    pub fn on(&self) -> bool {
        self.0.TetheringOperationalState().is_ok_and(|s| s == TetheringOperationalState::On)
    }

    pub fn set(&mut self, on: bool) -> bool {
        let op = if on { self.0.StartTetheringAsync() } else { self.0.StopTetheringAsync() };
        let _ = op.and_then(|op| op.join());
        self.on()
    }
}
