//! Hit areas and hover targets of the bar's elements.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hit {
    Start,
    MusicArt,
    MusicInfo,
    Prev,
    Play,
    Next,
    App(usize),
    Clock,
    Usage,
    SoundIcon,
    SoundMenu,
    Volume,
    ControlCenter,
    Desktop,
    Tray,
    Folder(usize),
    Trash,
    Battery,
    Network,
    Disk,
    Timer,
    WorldClock,
    Keyboard,
    Notifications,
    Weather,
    Search,
    AddFolder,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Hover {
    Elem(Key),
    Part(Hit),
}

pub(in crate::bar) fn music_open(w: f32, st: &Styles, vertical: bool) -> f32 {
    let rest = st.music_rest(vertical);
    ((w - rest) / (MUSIC_FULL - rest)).clamp(0.0, 1.0)
}

pub(in crate::bar) fn sound_open(w: f32, st: &Styles, vertical: bool) -> f32 {
    let rest = st.sound_rest(vertical);
    ((w - rest) / (SOUND_FULL - rest)).clamp(0.0, 1.0)
}

pub fn art_rect(s: &Spot, st: &Styles, vertical: bool) -> D2D_RECT_F {
    let open = music_open(s.w, st, vertical);
    let small = if st.music == MusicStyle::Mini { MUSIC_MINI - 8.0 } else { ART };
    let size = small + (ART + 4.0 - small) * open;
    rect(block(s, 4.0 + open, size), MID - size / 2.0, size, size)
}

pub fn art_lift(s: &Spot, st: &Styles, vertical: bool) -> f32 {
    if st.music == MusicStyle::Wide && !vertical { 0.0 } else { 1.0 - music_open(s.w, st, vertical) }
}

pub fn volume_at(s: &Spot, x: f32) -> f32 {
    let x0 = block(s, 50.0, 150.0) + 4.0 + THUMB / 2.0;
    ((x - x0) / (142.0 - THUMB)).clamp(0.0, 1.0)
}

pub fn hits(scene: &Scene, spots: &[Spot], st: &Styles, index: impl Fn(&Key) -> Option<usize>) -> Vec<(Hit, D2D_RECT_F)> {
    let half = scene.clock.target();
    let btn = |x: f32| rect(x, INNER_Y, BTN, BTN);
    let mut h = vec![(Hit::Clock, rect(-half + 3.0, INNER_Y, 2.0 * half - 6.0, BTN))];
    for s in spots {
        let key = &scene.elem(s).key;
        let whole = rect(s.x, INNER_Y, s.w, BTN);
        match key {
            Key::Start => h.push((Hit::Start, btn(s.x + 3.0))),
            Key::Music => {
                let head = st.music_head();
                h.push((Hit::MusicArt, rect(block(s, 0.0, head), INNER_Y, head, BTN)));
                if s.w > MUSIC_FULL - 1.0 || (st.music == MusicStyle::Wide && s.w > MUSIC_WIDE - 1.0) {
                    let tw = (s.w - 60.0).min(152.0);
                    h.push((Hit::MusicInfo, rect(block(s, 52.0, tw), INNER_Y, tw, BTN)));
                }
                if s.w > MUSIC_FULL - 1.0 {
                    let c = block(s, 210.0, 84.0);
                    h.push((Hit::Prev, rect(c, INNER_Y, 26.0, BTN)));
                    h.push((Hit::Play, rect(c + 26.0, INNER_Y, 32.0, BTN)));
                    h.push((Hit::Next, rect(c + 58.0, INNER_Y, 26.0, BTN)));
                }
            }
            Key::App(_) => h.extend(index(key).map(|i| (Hit::App(i), btn(s.x)))),
            Key::Usage => h.push((Hit::Usage, whole)),
            Key::Sound => {
                h.push((Hit::SoundIcon, btn(block(s, 0.0, BTN))));
                if s.w > SOUND_FULL - 1.0 {
                    let d = block(s, 50.0, 150.0);
                    h.push((Hit::SoundMenu, rect(d, PAD + 4.0, 108.0, 22.0)));
                    h.push((Hit::Volume, rect(d, PAD + 27.0, 150.0, 20.0)));
                }
            }
            Key::Controls => h.extend(st.controls().into_iter().map(|(hit, x, w)| (hit, rect(s.x + x, INNER_Y, w, BTN)))),
            Key::Battery => h.push((Hit::Battery, whole)),
            Key::Network => h.push((Hit::Network, whole)),
            Key::Disk => h.push((Hit::Disk, whole)),
            Key::Timer => h.push((Hit::Timer, whole)),
            Key::WorldClock => h.push((Hit::WorldClock, whole)),
            Key::Keyboard => h.push((Hit::Keyboard, whole)),
            Key::Notifications => h.push((Hit::Notifications, whole)),
            Key::Weather => h.push((Hit::Weather, whole)),
            Key::Search => h.push((Hit::Search, whole)),
            Key::Clock => {}
            Key::Folder(_) => h.extend(index(key).map(|i| (Hit::Folder(i), btn(s.x)))),
            Key::Trash => h.push((Hit::Trash, btn(s.x))),
            Key::AddFolder => h.push((Hit::AddFolder, whole)),
            Key::Sep(_) | Key::Room(_) | Key::AppsMark => {}
        }
    }
    h
}
