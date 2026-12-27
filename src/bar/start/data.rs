//! The menu's content, kept from one opening to the next and refreshed in the background.

use super::*;
use crate::sys::start::{self as source, Account, Entry, News, Recent};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

// The largest icon any style draws, in DIPs.
const ICON: f32 = 52.0;

pub(in crate::bar) fn icon_px(scale: f32) -> u32 {
    (ICON * scale).ceil() as u32
}

#[derive(Default)]
pub(in crate::bar) struct Data {
    pub(in crate::bar) apps: Vec<Entry>,
    pub(super) recents: Vec<Recent>,
    pub(super) name: String,
    pub(super) picture: Option<Rc<Icon>>,
    // By app ID or file path.
    icons: HashMap<String, (Rc<str>, Rc<Icon>)>,
    pins: Vec<String>,
    // The pins that are installed, as indices into `apps`.
    pub(in crate::bar) pinned: Vec<usize>,
    px: u32,
    inbox: Option<Receiver<News>>,
}

impl Data {
    pub(in crate::bar) fn refresh(&mut self, px: u32, ping: Box<dyn Fn() + Send>) {
        if px != self.px {
            self.icons.clear();
            (self.px, self.inbox) = (px, None);
        }
        if self.inbox.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.inbox = Some(rx);
        source::load(px, self.icons.keys().cloned().collect(), tx, ping);
    }

    // Whether anything arrived.
    pub(in crate::bar) fn take(&mut self) -> bool {
        let mut any = false;
        while let Some(rx) = &self.inbox {
            match rx.try_recv() {
                Ok(news) => {
                    any = true;
                    match news {
                        News::Apps(apps, pins) => {
                            (self.apps, self.pins) = (apps, pins);
                            self.resolve();
                        }
                        News::Recents(files) => self.recents = files,
                        News::Account(Account { name, picture }) => {
                            (self.name, self.picture) = (name, picture.map(Rc::new));
                        }
                        News::Icon(key, icon) => {
                            self.icons.insert(key.clone(), (key.into(), Rc::new(icon)));
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.inbox = None,
            }
        }
        any
    }

    fn resolve(&mut self) {
        self.pinned = self.pins.iter().filter_map(|id| self.apps.iter().position(|a| a.id == *id)).collect();
    }

    pub(in crate::bar) fn icon(&self, key: &str) -> Option<&(Rc<str>, Rc<Icon>)> {
        self.icons.get(key)
    }

    pub(super) fn of(&self, cat: Category) -> Vec<usize> {
        self.apps.iter().enumerate().filter(|(_, a)| a.cat == cat).map(|(i, _)| i).collect()
    }

    // The categories that hold something, in order.
    pub(super) fn cats(&self) -> Vec<Category> {
        Category::ALL.into_iter().filter(|c| self.apps.iter().any(|a| a.cat == *c)).collect()
    }

    pub(in crate::bar) fn is_pinned(&self, i: usize) -> bool {
        self.pinned.contains(&i)
    }

    pub(in crate::bar) fn toggle_pin(&mut self, id: &str) {
        match self.pins.iter().position(|p| p == id) {
            Some(i) => _ = self.pins.remove(i),
            None => self.pins.push(id.to_owned()),
        }
        source::save_pins(&self.pins);
        self.resolve();
    }

    // Pins of apps gone for now stay in the file, after the others.
    pub(super) fn set_order(&mut self, order: &[usize]) {
        let mut pins: Vec<String> = order.iter().filter_map(|&i| self.apps.get(i)).map(|a| a.id.clone()).collect();
        pins.extend(self.pins.iter().filter(|p| !pins.contains(p)).cloned().collect::<Vec<_>>());
        self.pins = pins;
        source::save_pins(&self.pins);
        self.resolve();
    }
}
