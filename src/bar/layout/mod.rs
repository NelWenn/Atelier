//! The bar's two rows: what they hold, their widths, the hit areas.

pub(in crate::bar) mod scene;

use super::*;

pub(in crate::bar) fn music<'a>(now: &'a Option<NowPlaying>, config: &Config) -> Option<&'a NowPlaying> {
    now.as_ref().filter(|n| match n.player {
        Player::Spotify => config.spotify,
        Player::YouTube => config.youtube,
    })
}

pub(in crate::bar) fn key_of(w: Widget) -> Option<Key> {
    Some(match w {
        Widget::Music => Key::Music,
        Widget::Usage => Key::Usage,
        Widget::Sound => Key::Sound,
        Widget::Controls => Key::Controls,
        Widget::Battery => Key::Battery,
        Widget::Network => Key::Network,
        Widget::Disk => Key::Disk,
        Widget::Timer => Key::Timer,
        Widget::WorldClock => Key::WorldClock,
        Widget::Keyboard => Key::Keyboard,
        Widget::Notifications => Key::Notifications,
        Widget::Weather => Key::Weather,
        Widget::Search => Key::Search,
        Widget::Folders => return None,
    })
}

pub(in crate::bar) fn rows(
    config: &Config,
    styles: &Styles,
    apps: &[Key],
    folders: &[Key],
    width: impl Fn(Widget) -> Option<f32>,
) -> [Vec<(Key, f32)>; 2] {
    let mut folders = folders.to_vec();
    if styles.folder_add {
        folders.push(Key::AddFolder);
    }
    if styles.trash {
        folders.push(Key::Trash);
    }
    let tile = |k: &Key| (k.clone(), if *k == Key::AddFolder { ADD_W } else { BTN });
    let block = |row: &mut Vec<(Key, f32)>, keys: &[Key], side: Side| match side {
        Side::Right => row.extend(keys.iter().map(tile)),
        Side::Left => row.extend(keys.iter().rev().map(tile)),
    };
    let row = |items: &[Item], side: Side| {
        let mut row = Vec::new();
        for &item in items {
            match item {
                Item::Start => row.push((Key::Start, START_W)),
                Item::Clock => {}
                Item::Apps if apps.is_empty() => row.push((Key::AppsMark, 0.0)),
                Item::Apps => block(&mut row, apps, side),
                Item::Widget(w) => match key_of(w) {
                    Some(k) => row.extend(width(w).map(|w| (k, w))),
                    None => block(&mut row, &folders, side),
                },
                Item::Separator(n) => row.push((Key::Sep(n), SEP_W)),
            }
        }
        row
    };
    let (before, after) = config.sides();
    [row(&before, Side::Left), row(&after, Side::Right)]
}

impl Bar {
    pub(in crate::bar) fn clock_w(&self) -> f32 {
        self.styles.clock_width(self.vertical())
    }

    pub(in crate::bar) fn music(&self) -> Option<&NowPlaying> {
        music(&self.now, &self.config)
    }

    pub(in crate::bar) fn music_target(&self) -> Option<f32> {
        self.music().map(|_| if self.music_open { MUSIC_FULL } else { self.styles.music_rest(self.vertical()) })
    }

    pub(in crate::bar) fn sound_folded(&self) -> bool {
        if self.vertical() {
            return true;
        }
        match self.config.sound_compact {
            Compact::Always => true,
            Compact::Never => false,
            Compact::Auto => {
                let [l, r] = self.wanted(SOUND_FULL, self.music().map(|_| self.styles.music_rest(false)));
                let width = scene::span(&l, self.scene.pad) + scene::span(&r, self.scene.pad) + self.clock_w() + 2.0 * self.scene.pad;
                width > self.screen_len() * MAX_BAR
            }
        }
    }

    pub(in crate::bar) fn sound_target(&self) -> f32 {
        if self.sound_folded() && !self.sound_open && !self.dragging { self.styles.sound_rest(self.vertical()) } else { SOUND_FULL }
    }

    pub(in crate::bar) fn battery_shown(&self) -> bool {
        self.live.battery.is_some_and(|b| !(self.styles.battery_hide_full && b.ac && b.percent >= 100))
    }

    pub(in crate::bar) fn widget_w(&self, w: Widget, sound_w: f32, music_w: Option<f32>) -> Option<f32> {
        match w {
            Widget::Music => music_w,
            Widget::Sound => Some(sound_w),
            Widget::Battery if !self.battery_shown() => None,
            w => Some(self.styles.width(w, self.vertical())),
        }
    }

    pub(in crate::bar) fn pinned_count(&self) -> usize {
        self.list.apps.iter().take_while(|a| a.pinned.is_some()).count()
    }

    pub(in crate::bar) fn is_pinned(&self, key: &str) -> bool {
        self.list.apps.iter().any(|a| a.key == key && a.pinned.is_some())
    }

    pub(in crate::bar) fn index_of(&self, key: &Key) -> Option<usize> {
        match key {
            Key::App(k) => self.list.apps.iter().position(|a| &a.key == k),
            Key::Folder(l) => self.folders.iter().position(|f| &f.lnk == l),
            _ => None,
        }
    }

    pub(in crate::bar) fn wanted(&self, sound_w: f32, music_w: Option<f32>) -> [Vec<(Key, f32)>; 2] {
        let mut apps: Vec<Key> = self.list.apps.iter().map(|a| Key::App(a.key.clone())).collect();
        let mut folders: Vec<Key> = self.folders.iter().map(|f| Key::Folder(f.lnk.clone())).collect();
        if let Some(d) = self.pin_drag.as_ref().filter(|d| d.active) {
            let row = if d.folder { &mut folders } else { &mut apps };
            if let Some(i) = row.iter().position(|k| *k == d.key) {
                let k = row.remove(i);
                row.insert(d.slot.min(row.len()), k);
            }
        }
        match self.room {
            Some((true, slot)) => apps.insert(slot.min(self.pinned_count()), Key::Room(true)),
            Some((false, slot)) => folders.insert(slot.min(folders.len()), Key::Room(false)),
            None => {}
        }
        rows(&self.config, &self.styles, &apps, &folders, |w| self.widget_w(w, sound_w, music_w))
    }

    pub(in crate::bar) fn sync(&mut self, animate: bool) {
        let [left, right] = self.wanted(self.sound_target(), self.music_target());
        self.scene.sync_both([&left, &right], animate);
        let half = self.clock_w() / 2.0;
        if animate {
            self.scene.clock.set(half);
        } else {
            self.scene.clock.snap(half);
        }
        self.targets = self.scene.place(true);
        let hits = paint::hits(&self.scene, &self.targets, &self.styles, |k| self.index_of(k));
        self.hits = hits;
        let (tl, tr) = self.scene.extents(true);
        let zoom = ((self.screen_len() - 2.0 * EDGE) / (tr - tl)).min(self.place.size);
        if animate {
            self.zoom.set(zoom);
            self.kick();
        } else {
            self.zoom.snap(zoom);
        }
    }

    pub(in crate::bar) fn elem_rect(&self, key: &Key) -> Option<D2D_RECT_F> {
        let (top, bottom) = self.styles.look.body();
        self.targets.iter().find(|s| &self.scene.elem(s).key == key).map(|s| D2D_RECT_F { left: s.x, top, right: s.x + s.w, bottom })
    }

    pub(in crate::bar) fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(h, _)| *h)
    }

    pub(in crate::bar) fn hit_rect(&self, hit: Hit) -> Option<D2D_RECT_F> {
        self.hits.iter().find(|(h, _)| *h == hit).map(|(_, r)| *r)
    }

    pub(in crate::bar) fn hit_center(&self, hit: Hit) -> f32 {
        self.hit_rect(hit).map_or(0.0, |r| (r.left + r.right) / 2.0)
    }
}
