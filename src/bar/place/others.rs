//! The bars of the other screens, one child process each.

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
use windows::core::{HSTRING, PCWSTR, w};

const PARENT: &str = "ATELIER_PARENT";

const MAX_STARTS: u8 = 3;
const STEADY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Others {
    bars: Vec<(String, Child, Instant)>,
    starts: Vec<(String, u8)>,
}

impl Others {
    pub fn update(&mut self, wanted: &[String], again: bool) {
        if !again {
            self.starts.clear();
        }
        let mut steady = Vec::new();
        self.bars.retain_mut(|(d, c, since)| {
            let alive = matches!(c.try_wait(), Ok(None));
            if !alive && since.elapsed() >= STEADY {
                steady.push(d.clone());
            }
            alive
        });
        self.starts.retain(|(d, _)| !steady.iter().any(|s| s.eq_ignore_ascii_case(d)));
        let running: Vec<String> = self.bars.iter().map(|(d, ..)| d.clone()).collect();
        let (start, close) = plan(&running, wanted);
        for device in close {
            if let Some(i) = self.bars.iter().position(|(d, ..)| *d == device) {
                let (_, child, _) = self.bars.remove(i);
                stop(child);
            }
        }
        let (Ok(exe), pid) = (std::env::current_exe(), std::process::id()) else { return };
        for device in start {
            let n = match self.starts.iter_mut().find(|(d, _)| d.eq_ignore_ascii_case(&device)) {
                Some((_, n)) => n,
                None => {
                    self.starts.push((device.clone(), 0));
                    &mut self.starts.last_mut().expect("just pushed").1
                }
            };
            if *n >= MAX_STARTS {
                continue;
            }
            *n += 1;
            if let Ok(child) = Command::new(&exe).arg("--monitor").arg(&device).env(PARENT, pid.to_string()).spawn() {
                self.bars.push((device, child, Instant::now()));
            }
        }
    }

    pub fn close_all(&mut self) {
        self.bars.drain(..).for_each(|(_, c, _)| stop(c));
    }
}

fn plan(running: &[String], wanted: &[String]) -> (Vec<String>, Vec<String>) {
    let has = |list: &[String], d: &String| list.iter().any(|x| x.eq_ignore_ascii_case(d));
    let start = wanted.iter().filter(|d| !has(running, d)).cloned().collect();
    let close = running.iter().filter(|d| !has(wanted, d)).cloned().collect();
    (start, close)
}

fn stop(mut child: Child) {
    let pid = child.id();
    let mut after = None;
    while let Ok(hwnd) = unsafe { FindWindowExW(None, after, w!("AtelierBar"), PCWSTR::null()) } {
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
        if owner == pid {
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            return;
        }
        after = Some(hwnd);
    }
    let _ = child.kill();
}

pub fn main_window() -> Option<HWND> {
    unsafe { FindWindowW(w!("AtelierBar"), w!("Atelier")) }.ok()
}

pub fn mutex_name(device: Option<&str>) -> HSTRING {
    match device {
        None => HSTRING::from("Local\\Atelier.Bar"),
        Some(d) => HSTRING::from(format!("Local\\Atelier.Bar.{}", d.trim_start_matches(['\\', '.']).replace('\\', "_"))),
    }
}

pub struct Parent(HANDLE);

impl Parent {
    pub fn from_env() -> Result<Option<Parent>, ()> {
        let Ok(pid) = std::env::var(PARENT) else { return Ok(None) };
        let pid: u32 = pid.parse().map_err(|_| ())?;
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.map(|h| Some(Parent(h))).map_err(|_| ())
    }

    pub fn gone(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Parent {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn plans_only_what_changes() {
        let (d2, d3) = (r"\\.\DISPLAY2", r"\\.\DISPLAY3");
        assert_eq!(plan(&[], &names(&[d2, d3])), (names(&[d2, d3]), vec![]));
        assert_eq!(plan(&names(&[d2, d3]), &names(&[d3])), (vec![], names(&[d2])));
        assert_eq!(plan(&names(&[d2]), &names(&[r"\\.\display2", d3])), (names(&[d3]), vec![]), "same screen, other case");
        assert_eq!(plan(&names(&[d2]), &[]), (vec![], names(&[d2])), "back to one screen: all closed");
        assert_eq!(plan(&[], &[]), (vec![], vec![]));
    }

    #[test]
    fn one_mutex_per_screen() {
        assert_eq!(mutex_name(None), HSTRING::from("Local\\Atelier.Bar"));
        assert_eq!(mutex_name(Some(r"\\.\DISPLAY2")), HSTRING::from("Local\\Atelier.Bar.DISPLAY2"));
        assert_ne!(mutex_name(Some(r"\\.\DISPLAY2")), mutex_name(Some(r"\\.\DISPLAY12")));
    }
}
