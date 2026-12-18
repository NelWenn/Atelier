//! How many Windows notifications wait, counted on a worker thread (silent without access).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc;

use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::NotificationKinds;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub struct Notifications {
    tx: mpsc::Sender<bool>, // false: count again, true: stop
    count: Arc<AtomicI64>,  // -1 while unknown
    evented: Arc<AtomicBool>,
}

impl Notifications {
    pub fn start(changed: Box<dyn Fn() + Send + 'static>) -> Notifications {
        let (tx, rx) = mpsc::channel();
        let (count, evented) = (Arc::new(AtomicI64::new(-1)), Arc::new(AtomicBool::new(false)));
        let (c, e, again) = (count.clone(), evented.clone(), tx.clone());
        let _ = std::thread::Builder::new().name("notifications".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let _ = watch(&rx, again, &c, &e, &changed);
            if com {
                unsafe { CoUninitialize() };
            }
        });
        Notifications { tx, count, evented }
    }

    pub fn count(&self) -> Option<u32> {
        u32::try_from(self.count.load(Ordering::Relaxed)).ok()
    }

    pub fn recount(&self) {
        if !self.evented.load(Ordering::Relaxed) {
            let _ = self.tx.send(false);
        }
    }
}

impl Drop for Notifications {
    fn drop(&mut self) {
        let _ = self.tx.send(true);
    }
}

fn watch(
    rx: &mpsc::Receiver<bool>,
    again: mpsc::Sender<bool>,
    count: &AtomicI64,
    evented: &AtomicBool,
    changed: &dyn Fn(),
) -> windows::core::Result<()> {
    let listener = UserNotificationListener::Current()?;
    if listener.RequestAccessAsync()?.join()? != UserNotificationListenerAccessStatus::Allowed {
        return Ok(());
    }
    let token = listener.NotificationChanged(&TypedEventHandler::new(move |_, _| {
        let _ = again.send(false);
        Ok(())
    }));
    evented.store(token.is_ok(), Ordering::Relaxed);
    loop {
        let n = listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()).and_then(|list| list.Size());
        count.store(n.map_or(-1, i64::from), Ordering::Relaxed);
        changed();
        let mut quit = !matches!(rx.recv(), Ok(false));
        while !quit {
            match rx.try_recv() {
                Ok(false) => {}
                Ok(true) => quit = true,
                Err(_) => break,
            }
        }
        if quit {
            break;
        }
    }
    if let Ok(t) = token {
        let _ = listener.RemoveNotificationChanged(t);
    }
    Ok(())
}
