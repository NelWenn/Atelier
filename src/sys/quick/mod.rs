//! The control centre's live system state: read and changed on a worker that exists only while it is open.

mod brightness;
mod radios;
mod wifi;

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub use brightness::{last_brightness, probe_brightness};

#[derive(Clone, Default, PartialEq)]
pub struct Network {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
}

#[derive(Clone, Default)]
pub struct State {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub device: Option<String>,
    pub networks: Vec<Network>,
    pub scanning: bool,
    pub hotspot: Option<bool>,
    pub brightness: Option<f32>,
}

impl State {
    pub fn ssid(&self) -> Option<&str> {
        self.networks.iter().find(|n| n.connected).map(|n| n.ssid.as_str())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Radio {
    Wifi,
    Bluetooth,
}

pub enum Ask {
    Radio(Radio, bool),
    Hotspot(bool),
    Connect(String),
    Disconnect,
    Scan,
    Brightness(f32),
}

enum Msg {
    Ask(Ask),
    Radios,
    Wifi,
    Stop,
}

pub struct Quick {
    tx: Sender<Msg>,
    shared: Arc<Mutex<State>>,
}

impl Quick {
    pub fn start(changed: Box<dyn Fn() + Send + 'static>) -> Quick {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(State::default()));
        let (state, me) = (shared.clone(), tx.clone());
        let _ = std::thread::Builder::new().name("quick".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            run(&rx, me, &state, &*changed);
            if com {
                unsafe { CoUninitialize() };
            }
        });
        Quick { tx, shared }
    }

    pub fn state(&self) -> Option<MutexGuard<'_, State>> {
        self.shared.lock().ok()
    }

    pub fn ask(&self, a: Ask) {
        let _ = self.tx.send(Msg::Ask(a));
    }
}

impl Drop for Quick {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

fn run(rx: &Receiver<Msg>, me: Sender<Msg>, shared: &Mutex<State>, changed: &dyn Fn()) {
    let publish = |f: &mut dyn FnMut(&mut State)| {
        if let Ok(mut s) = shared.lock() {
            f(&mut s);
        }
        changed();
    };
    // The slider's value first, then the radios, the networks and the slower lookups.
    let screen = brightness::Wmi::connect();
    let level = screen.as_ref().and_then(brightness::Wmi::get);
    brightness::remember(level);
    publish(&mut |s| s.brightness = level);
    let radios = radios::Radios::open(me.clone());
    let states = radios.as_ref().map(radios::Radios::states).unwrap_or_default();
    publish(&mut |s| (s.wifi, s.bluetooth) = states);
    let wlan = wifi::Wlan::open(me);
    if let Some(w) = &wlan {
        let list = w.networks();
        publish(&mut |s| (s.networks, s.scanning) = (list.clone(), true));
        w.scan();
    }
    let mut hotspot = radios::Hotspot::find();
    let on = hotspot.as_ref().map(radios::Hotspot::on);
    publish(&mut |s| s.hotspot = on);
    if states.1 == Some(true) {
        let device = radios::bluetooth_device();
        publish(&mut |s| s.device = device.clone());
    }

    let mut queue = VecDeque::new();
    loop {
        let msg = match queue.pop_front() {
            Some(m) => m,
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => break,
            },
        };
        match msg {
            Msg::Stop => break,
            Msg::Radios => {
                let states = radios.as_ref().map(radios::Radios::states).unwrap_or_default();
                let device = if states.1 == Some(true) { radios::bluetooth_device() } else { None };
                publish(&mut |s| (s.wifi, s.bluetooth, s.device) = (states.0, states.1, device.clone()));
            }
            Msg::Wifi => {
                if let Some(w) = &wlan {
                    let list = w.networks();
                    publish(&mut |s| (s.networks, s.scanning) = (list.clone(), false));
                }
            }
            Msg::Ask(Ask::Brightness(mut v)) => {
                // Only the latest value of a drag matters.
                while let Ok(m) = rx.try_recv() {
                    match m {
                        Msg::Ask(Ask::Brightness(w)) => v = w,
                        other => queue.push_back(other),
                    }
                }
                if let Some(s) = &screen {
                    s.set(v);
                    brightness::remember(Some(v));
                }
            }
            // Shown as asked at once, then as the system settles.
            Msg::Ask(Ask::Radio(which, on)) => {
                if let Some(r) = &radios {
                    publish(&mut |s| match which {
                        Radio::Wifi => s.wifi = Some(on),
                        Radio::Bluetooth => s.bluetooth = Some(on),
                    });
                    r.set(which, on);
                }
            }
            Msg::Ask(Ask::Hotspot(on)) => {
                if let Some(h) = hotspot.as_mut() {
                    publish(&mut |s| s.hotspot = Some(on));
                    let now = h.set(on);
                    publish(&mut |s| s.hotspot = Some(now));
                }
            }
            Msg::Ask(Ask::Connect(ssid)) => {
                if let Some(w) = &wlan {
                    w.connect(&ssid);
                }
            }
            Msg::Ask(Ask::Disconnect) => {
                if let Some(w) = &wlan {
                    w.disconnect();
                }
            }
            Msg::Ask(Ask::Scan) => {
                if let Some(w) = &wlan {
                    publish(&mut |s| s.scanning = true);
                    w.scan();
                }
            }
        }
    }
}
