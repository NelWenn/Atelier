//! Loads installed apps, their names and icons on a background thread.

use super::*;
use crate::sys::Icon;
use crate::sys::apps::{self, App as Installed};
use std::sync::mpsc;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::Com::CoUninitialize;

const ICON: f32 = 32.0;

#[derive(PartialEq)]
pub(crate) enum Job {
    List,
    Icon(Role, String, u32),
    Name(Role, String),
}

enum Done {
    List(Vec<Installed>),
    Icon(String, u32, Option<Icon>),
    Name(String, String),
}

pub(crate) struct Loader {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<Done>,
}

impl Loader {
    fn new(hwnd: HWND) -> Option<Loader> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (outbox, done) = mpsc::channel();
        let hwnd = hwnd.0 as isize;
        let work = move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let (mut queue, mut last) = (Vec::new(), None);
            while let Some(job) = next(&mut queue, &inbox, last.take()) {
                let out = match &job {
                    Job::List => Done::List(apps::list()),
                    Job::Icon(role, id, px) => Done::Icon(key(*role, id).to_owned(), *px, apps::icon(*role, id, *px)),
                    Job::Name(role, id) => Done::Name(id.clone(), apps::name(*role, id)),
                };
                if outbox.send(out).is_err() {
                    break;
                }
                unsafe { _ = PostMessageW(Some(HWND(hwnd as _)), WM_APPS, WPARAM(0), LPARAM(0)) };
                last = Some(job);
            }
            if com.is_ok() {
                unsafe { CoUninitialize() };
            }
        };
        std::thread::Builder::new().name("atelier-apps".into()).spawn(work).ok()?;
        Some(Loader { jobs, done })
    }
}

fn next<T: PartialEq>(queue: &mut Vec<T>, inbox: &mpsc::Receiver<T>, done: Option<T>) -> Option<T> {
    for job in inbox.try_iter() {
        if done.as_ref() != Some(&job) {
            queue.retain(|j| *j != job);
            queue.push(job);
        }
    }
    queue.pop().or_else(|| inbox.recv().ok())
}

pub(crate) enum Pic {
    Asked,
    None,
    Pixels(Icon),
    Bitmap(ID2D1Bitmap),
}

fn key(role: Role, id: &str) -> &str {
    match (id, role) {
        ("", Role::FileManager) => "\0explorer",
        ("", Role::TaskManager) => "\0taskmgr",
        (id, _) => id,
    }
}

pub(crate) fn to_bitmap(ctx: &ID2D1DeviceContext, icon: &Icon) -> Option<ID2D1Bitmap> {
    if icon.width == 0 || icon.height == 0 || icon.pixels.len() < (icon.width * icon.height * 4) as usize {
        return None;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let size = D2D_SIZE_U { width: icon.width, height: icon.height };
    unsafe { ID2D1RenderTarget::CreateBitmap(ctx, size, Some(icon.pixels.as_ptr().cast()), icon.width * 4, &props).ok() }
}

impl App {
    fn loader(&self) -> Option<&Loader> {
        self.loader.get_or_init(|| Loader::new(self.hwnd)).as_ref()
    }

    fn ask(&self, job: Job) {
        if let Some(l) = self.loader() {
            _ = l.jobs.send(job);
        }
    }

    fn icon_px(&self) -> u32 {
        (ICON * self.dpi / 96.0).ceil() as u32
    }

    pub(crate) fn load_apps(&mut self) {
        if !std::mem::replace(&mut self.listing, true) {
            self.ask(Job::List);
        }
    }

    pub(crate) fn take_loaded(&mut self) -> bool {
        let px = self.icon_px();
        let Some(loader) = self.loader.get().and_then(Option::as_ref) else { return false };
        let mut any = false;
        while let Ok(done) = loader.done.try_recv() {
            any = true;
            match done {
                Done::List(list) => {
                    self.s.suggested = [Role::FileManager, Role::TaskManager].map(|role| applications::suggested(role, &list));
                    self.s.apps = Some(list);
                }
                Done::Icon(key, at, icon) if at == px => _ = self.icons.get_mut().insert(key, icon.map_or(Pic::None, Pic::Pixels)),
                Done::Icon(..) => {}
                Done::Name(id, name) => _ = self.names.get_mut().insert(id, Some(name)),
            }
        }
        if any {
            self.arts.get_mut().clear();
        }
        any
    }

    pub(crate) fn bitmap(&self, ctx: &ID2D1DeviceContext, role: Role, id: &str) -> Option<ID2D1Bitmap> {
        let k = key(role, id);
        let mut icons = self.icons.borrow_mut();
        match icons.get_mut(k) {
            None => {
                icons.insert(k.to_owned(), Pic::Asked);
                self.ask(Job::Icon(role, id.to_owned(), self.icon_px()));
                None
            }
            Some(pic) => match pic {
                Pic::Pixels(icon) => {
                    let b = to_bitmap(ctx, icon);
                    if let Some(b) = &b {
                        *pic = Pic::Bitmap(b.clone());
                    }
                    b
                }
                Pic::Bitmap(b) => Some(b.clone()),
                Pic::Asked => {
                    self.ask(Job::Icon(role, id.to_owned(), self.icon_px()));
                    None
                }
                Pic::None => None,
            },
        }
    }

    pub(crate) fn app_name(&self, role: Role, id: &str) -> String {
        if id.is_empty() {
            return t(role.default_name()).into();
        }
        if let Some(a) = self.s.apps.iter().flatten().find(|a| a.id == id) {
            return a.name.clone();
        }
        let mut names = self.names.borrow_mut();
        match names.get(id) {
            Some(Some(name)) => name.clone(),
            Some(None) => "…".into(),
            None => {
                names.insert(id.to_owned(), None);
                self.ask(Job::Name(role, id.to_owned()));
                "…".into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_job_goes_first() {
        let (tx, rx) = mpsc::channel();
        let mut queue = Vec::new();
        for row in 0..3 {
            tx.send(row).unwrap();
        }
        assert_eq!(next(&mut queue, &rx, None), Some(2));
        tx.send(7).unwrap();
        assert_eq!(next(&mut queue, &rx, None), Some(7));
        assert_eq!((next(&mut queue, &rx, None), next(&mut queue, &rx, None)), (Some(1), Some(0)));
        drop(tx);
        assert_eq!(next(&mut queue, &rx, None), None);
    }

    #[test]
    fn rows_back_on_screen_jump_the_queue_once() {
        let (tx, rx) = mpsc::channel();
        let mut queue = Vec::new();
        for row in 0..4 {
            tx.send(row).unwrap();
        }
        assert_eq!(next(&mut queue, &rx, None), Some(3));
        tx.send(3).unwrap();
        tx.send(0).unwrap();
        assert_eq!(next(&mut queue, &rx, Some(3)), Some(0));
        assert_eq!((next(&mut queue, &rx, Some(0)), next(&mut queue, &rx, Some(2))), (Some(2), Some(1)));
        assert!(queue.is_empty());
    }

    #[test]
    fn the_system_apps_are_two_icons() {
        assert_ne!(key(Role::FileManager, ""), key(Role::TaskManager, ""));
        assert_eq!(key(Role::TaskManager, "dev.argus.taskmanager"), "dev.argus.taskmanager");
    }
}
