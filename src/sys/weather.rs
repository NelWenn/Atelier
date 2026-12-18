//! The weather from Open-Meteo (no key needed), refreshed on a worker thread every 30 minutes.

use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
use windows::Foundation::TimeSpan;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Weather {
    pub temp: Option<f32>,
    pub code: Option<u8>,
    pub day: bool,
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub place: String,
}

const EVERY: Duration = Duration::from_secs(30 * 60);
const RETRY: Duration = Duration::from_secs(5 * 60);

enum Msg {
    Now,
    Set(String, bool, bool),
}

pub struct Feed {
    tx: mpsc::Sender<Msg>,
    latest: Arc<Mutex<Option<Weather>>>,
}

impl Feed {
    pub fn start(city: String, fahrenheit: bool, english: bool, changed: Box<dyn Fn() + Send + 'static>) -> Feed {
        let (tx, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let out = latest.clone();
        let _ = std::thread::Builder::new().name("weather".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            run(&rx, (city, fahrenheit, english), &out, &*changed);
            if com {
                unsafe { CoUninitialize() };
            }
        });
        Feed { tx, latest }
    }

    pub fn latest(&self) -> Option<Weather> {
        self.latest.lock().ok()?.clone()
    }

    pub fn refresh(&self) {
        let _ = self.tx.send(Msg::Now);
    }

    pub fn set(&self, city: &str, fahrenheit: bool, english: bool) {
        let _ = self.tx.send(Msg::Set(city.to_owned(), fahrenheit, english));
    }
}

fn run(rx: &mpsc::Receiver<Msg>, mut settings: (String, bool, bool), out: &Mutex<Option<Weather>>, changed: &dyn Fn()) {
    let mut place: Option<(f64, f64, String)> = None;
    loop {
        if place.is_none() {
            place = locate(&settings.0, settings.2);
        }
        let reading =
            place.as_ref().and_then(|(lat, lon, name)| forecast(*lat, *lon, settings.1).map(|w| Weather { place: name.clone(), ..w }));
        let ok = reading.is_some();
        if let Ok(mut l) = out.lock() {
            if ok || l.is_none() {
                *l = Some(reading.unwrap_or_default());
            }
        }
        changed();
        loop {
            let wait = if ok || (place.is_none() && settings.0.is_empty()) { EVERY } else { RETRY };
            match rx.recv_timeout(wait) {
                Ok(Msg::Set(city, f, en)) => {
                    let new = (city, f, en);
                    if new == settings {
                        continue;
                    }
                    if new.0 != settings.0 || new.2 != settings.2 {
                        place = None;
                    }
                    settings = new;
                }
                Ok(Msg::Now) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            break;
        }
    }
}

fn locate(city: &str, english: bool) -> Option<(f64, f64, String)> {
    if city.is_empty() {
        if Geolocator::RequestAccessAsync().ok()?.join().ok()? != GeolocationAccessStatus::Allowed {
            return None;
        }
        let timeout = TimeSpan { duration: 10 * 10_000_000 };
        let age = TimeSpan { duration: 30 * 60 * 10_000_000 };
        let p = Geolocator::new()
            .ok()?
            .GetGeopositionAsyncWithAgeAndTimeout(age, timeout)
            .ok()?
            .join()
            .ok()?
            .Coordinate()
            .ok()?
            .Point()
            .ok()?
            .Position()
            .ok()?;
        return Some((p.Latitude, p.Longitude, String::new()));
    }
    let lang = if english { "en" } else { "fr" };
    let json = get("geocoding-api.open-meteo.com", &format!("/v1/search?name={}&count=1&language={lang}&format=json", encode(city)))?;
    let first = &json[json.find("\"results\"")?..];
    Some((number(first, "latitude")?, number(first, "longitude")?, text(first, "name").unwrap_or_else(|| city.to_owned())))
}

fn forecast(lat: f64, lon: f64, fahrenheit: bool) -> Option<Weather> {
    let unit = if fahrenheit { "&temperature_unit=fahrenheit" } else { "" };
    let path = format!(
        "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1{unit}"
    );
    let json = get("api.open-meteo.com", &path)?;
    let now = &json[json.find("\"current\":{")?..];
    let daily = json.find("\"daily\":{").map_or("", |i| &json[i..]);
    Some(Weather {
        temp: Some(number(now, "temperature_2m")? as f32),
        code: number(now, "weather_code").map(|c| c as u8),
        day: number(now, "is_day").is_none_or(|d| d != 0.0),
        min: number(daily, "temperature_2m_min").map(|v| v as f32),
        max: number(daily, "temperature_2m_max").map(|v| v as f32),
        place: String::new(),
    })
}

fn number(json: &str, key: &str) -> Option<f64> {
    let at = json.find(&format!("\"{key}\":"))? + key.len() + 3;
    let rest = json[at..].trim_start_matches(['[', ' ']);
    let end = rest.find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | 'E' | '+'))).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn text(json: &str, key: &str) -> Option<String> {
    let at = json.find(&format!("\"{key}\":\""))? + key.len() + 4;
    let rest = &json[at..];
    Some(rest[..rest.find('"')?].to_owned())
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn get(host: &str, path: &str) -> Option<String> {
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }
    let handle = |h: *mut core::ffi::c_void| (!h.is_null()).then_some(Handle(h));
    unsafe {
        let session = handle(WinHttpOpen(w!("Atelier"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 15_000);
        let connect = handle(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = handle(WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        if status != 200 {
            return None;
        }
        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut avail).ok()?;
            if avail == 0 || body.len() > 1 << 20 {
                break;
            }
            let at = body.len();
            body.resize(at + avail as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(request.0, body[at..].as_mut_ptr().cast(), avail, &mut read).ok()?;
            body.truncate(at + read as usize);
        }
        String::from_utf8(body).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_open_meteo_answers() {
        let json = r#"{"current_units":{"temperature_2m":"°C"},"current":{"time":"2026-12-17T10:00","temperature_2m":-3.4,"weather_code":71,"is_day":0},"daily":{"temperature_2m_max":[2.5],"temperature_2m_min":[-6.0]}}"#;
        let now = &json[json.find("\"current\":{").unwrap()..];
        assert_eq!(number(now, "temperature_2m"), Some(-3.4));
        assert_eq!(number(now, "weather_code"), Some(71.0));
        assert_eq!(number(json, "temperature_2m_min"), Some(-6.0));
        assert_eq!(text(r#"{"results":[{"name":"Saint-Étienne","latitude":45.4}]}"#, "name").as_deref(), Some("Saint-Étienne"));
        assert_eq!(encode("Saint-Étienne d'Été"), "Saint-%C3%89tienne%20d%27%C3%89t%C3%A9");
    }
}
