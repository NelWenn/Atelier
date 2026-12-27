//! Wi-Fi networks through the WLAN API: the list, scans and connections, with its notifications as events.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::core::{GUID, PCWSTR};

use super::{Msg, Network};

// The WLAN service calls back on its own thread: one centre at a time, so one sender.
// Keyed by the handle: a closing centre's worker must not silence the next one's.
static NOTIFY: Mutex<Option<(isize, Sender<Msg>)>> = Mutex::new(None);

pub struct Wlan {
    h: HANDLE,
    guid: GUID,
}

impl Wlan {
    pub fn open(tx: Sender<Msg>) -> Option<Wlan> {
        unsafe {
            let (mut version, mut h) = (0u32, HANDLE::default());
            if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
                return None;
            }
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
            let found = WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() && (*list).dwNumberOfItems > 0;
            let guid = if found { Some((*list).InterfaceInfo[0].InterfaceGuid) } else { None };
            if !list.is_null() {
                WlanFreeMemory(list as *const c_void);
            }
            let Some(guid) = guid else {
                WlanCloseHandle(h, None);
                return None;
            };
            if let Ok(mut n) = NOTIFY.lock() {
                *n = Some((h.0 as isize, tx));
            }
            WlanRegisterNotification(h, WLAN_NOTIFICATION_SOURCE_ACM, true, Some(on_note), None, None, None);
            Some(Wlan { h, guid })
        }
    }

    pub fn networks(&self) -> Vec<Network> {
        let mut out: Vec<Network> = Vec::new();
        unsafe {
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
            if WlanGetAvailableNetworkList(self.h, &self.guid, 0, None, &mut list) != 0 || list.is_null() {
                return Vec::new();
            }
            let n = (*list).dwNumberOfItems as usize;
            let all = std::slice::from_raw_parts((*list).Network.as_ptr(), n);
            for a in all {
                let len = (a.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&a.dot11Ssid.ucSSID[..len]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let net = Network {
                    ssid,
                    signal: a.wlanSignalQuality.min(100) as u8,
                    secure: a.bSecurityEnabled.as_bool(),
                    known: a.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
                    connected: a.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                };
                // One row per name: the connected or known entry wins.
                match out.iter_mut().find(|o| o.ssid == net.ssid) {
                    Some(o) if (net.connected, net.known) > (o.connected, o.known) => *o = net,
                    Some(_) => {}
                    None => out.push(net),
                }
            }
            WlanFreeMemory(list as *const c_void);
        }
        out.sort_by(|a, b| (b.connected, b.known, b.signal).cmp(&(a.connected, a.known, a.signal)));
        out.truncate(24);
        out
    }

    pub fn scan(&self) {
        unsafe { WlanScan(self.h, &self.guid, None, None, None) };
    }

    // Saved networks only: a new one needs its password, which Windows' own flyout asks for.
    pub fn connect(&self, ssid: &str) {
        let Some(profile) = self.profile(ssid) else { return };
        let name: Vec<u16> = profile.encode_utf16().chain([0]).collect();
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(name.as_ptr()),
            pDot11Ssid: null_mut(),
            pDesiredBssidList: null_mut(),
            dot11BssType: dot11_BSS_type_infrastructure,
            dwFlags: 0,
        };
        unsafe { WlanConnect(self.h, &self.guid, &params, None) };
    }

    pub fn disconnect(&self) {
        unsafe { WlanDisconnect(self.h, &self.guid, None) };
    }

    fn profile(&self, ssid: &str) -> Option<String> {
        unsafe {
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
            if WlanGetAvailableNetworkList(self.h, &self.guid, 0, None, &mut list) != 0 || list.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts((*list).Network.as_ptr(), (*list).dwNumberOfItems as usize);
            let found = all
                .iter()
                .filter(|a| a.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0)
                .find(|a| {
                    let len = (a.dot11Ssid.uSSIDLength as usize).min(32);
                    a.dot11Ssid.ucSSID[..len] == *ssid.as_bytes()
                })
                .map(|a| String::from_utf16_lossy(&a.strProfileName[..a.strProfileName.iter().position(|&c| c == 0).unwrap_or(0)]));
            WlanFreeMemory(list as *const c_void);
            found
        }
    }
}

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanRegisterNotification(self.h, WLAN_NOTIFICATION_SOURCE_NONE, true, None, None, None, None);
            WlanCloseHandle(self.h, None);
        }
        if let Ok(mut n) = NOTIFY.lock()
            && n.as_ref().is_some_and(|(id, _)| *id == self.h.0 as isize)
        {
            *n = None;
        }
    }
}

unsafe extern "system" fn on_note(data: *mut L2_NOTIFICATION_DATA, _: *mut c_void) {
    let Some(d) = (unsafe { data.as_ref() }) else { return };
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    let wanted = [
        wlan_notification_acm_scan_complete,
        wlan_notification_acm_scan_fail,
        wlan_notification_acm_connection_complete,
        wlan_notification_acm_disconnected,
        wlan_notification_acm_interface_arrival,
        wlan_notification_acm_interface_removal,
    ];
    if d.NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM
        && wanted.contains(&code)
        && let Ok(n) = NOTIFY.lock()
        && let Some((_, tx)) = n.as_ref()
    {
        let _ = tx.send(Msg::Wifi);
    }
}
