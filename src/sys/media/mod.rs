//! Now playing from Windows' media sessions (Spotify and YouTube only), on a worker thread.

mod art;
mod players;

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Foundation::{AsyncOperationCompletedHandler, DateTime, IAsyncOperation, TimeSpan};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Props, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::core::RuntimeType;

use crate::sys::Icon;

// Longest wait for one WinRT call: a hung player must not stall the worker.
const LIMIT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Player {
    Spotify,
    YouTube,
}

#[derive(Clone, Debug)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub player: Player,
    pub window: Option<isize>,
    pub timeline: Option<Timeline>,
}

// Equal unless the bar cannot foresee the change: playback is not one, a seek is.
impl PartialEq for NowPlaying {
    fn eq(&self, o: &Self) -> bool {
        (&self.title, &self.artist, self.playing, self.player, self.window) == (&o.title, &o.artist, o.playing, o.player, o.window)
            && match (&self.timeline, &o.timeline) {
                (Some(a), Some(b)) => !a.seeked(b, self.playing),
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
}

impl Timeline {
    pub fn position_at(&self, now: Instant, playing: bool) -> f64 {
        let ran = if playing { now.saturating_duration_since(self.at).as_secs_f64() } else { 0.0 };
        // Not clamp: it panics on a NaN or negative duration.
        (self.position + ran).min(self.duration).max(0.0)
    }

    fn seeked(&self, new: &Timeline, playing: bool) -> bool {
        let at = self.at.max(new.at);
        (self.duration - new.duration).abs() > 0.5 || (self.position_at(at, playing) - new.position_at(at, playing)).abs() > 1.5
    }
}

#[derive(Clone, Copy)]
pub enum Command {
    TogglePlayPause,
    Next,
    Previous,
}

#[derive(Default)]
struct Snapshot {
    now: Option<NowPlaying>,
    thumb: Option<Arc<Icon>>,
    tint: Option<[u8; 3]>,
}

pub struct Media {
    tx: Option<Sender<Command>>,
    done: Receiver<()>,
    shared: Arc<Mutex<Snapshot>>,
}

impl Media {
    pub fn start(notify: Box<dyn Fn() + Send + 'static>) -> Media {
        let (tx, rx) = mpsc::channel();
        let (done_tx, done) = mpsc::channel::<()>();
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let worker_shared = shared.clone();
        let _ = std::thread::Builder::new().name("media".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            run(&rx, &worker_shared, &*notify);
            if com {
                unsafe { CoUninitialize() };
            }
            // Only now: Media::drop waits for it, so the COM objects are released by then.
            drop(done_tx);
        });
        Media { tx: Some(tx), done, shared }
    }

    pub fn now(&self) -> Option<NowPlaying> {
        self.shared.lock().ok()?.now.clone()
    }

    pub fn thumbnail(&self) -> Option<Arc<Icon>> {
        self.shared.lock().ok()?.thumb.clone()
    }

    pub fn art_tint(&self) -> Option<[u8; 3]> {
        self.shared.lock().ok()?.tint
    }

    pub fn send(&self, cmd: Command) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(cmd);
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        self.tx = None; // wakes the idle worker, which exits
        let _ = self.done.recv_timeout(Duration::from_secs(1));
    }
}

#[derive(Default)]
struct Memory {
    last: Option<String>,
    youtube: Option<(String, String, Option<isize>)>,
    seen: Option<([i64; 4], bool, Timeline)>,
}

impl Memory {
    fn reading(&mut self, [start, end, position]: [i64; 3], updated: i64, wall: i64, now: Instant, playing: bool) -> Option<Timeline> {
        let secs = |ticks: i64| ticks as f64 / 1e7;
        let duration = secs(end) - secs(start);
        if duration < 1.0 {
            return None;
        }
        let key = [start, end, position, updated];
        let t = match self.seen {
            // Same reading: keep its mapping, but carry on from where it was shown if paused or resumed.
            Some((seen, was, t)) if seen == key => {
                let stale = was != playing && secs(wall.saturating_sub(updated)).abs() > 1.5;
                if stale { Timeline { position: t.position_at(now, was), at: now, ..t } } else { t }
            }
            _ => {
                // A negative or absurd age means the wall clock moved: read as fresh.
                let age = secs(wall.saturating_sub(updated));
                let sane = (0.0..=duration.max(3600.0)).contains(&age);
                let at = sane.then(|| now.checked_sub(Duration::from_secs_f64(age))).flatten().unwrap_or(now);
                Timeline { position: secs(position) - secs(start), duration, at }
            }
        };
        self.seen = Some((key, playing, t));
        Some(t)
    }
}

fn run(rx: &Receiver<Command>, shared: &Mutex<Snapshot>, notify: &dyn Fn()) {
    let wic: Option<IWICImagingFactory> = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok();
    let mut mgr: Option<Manager> = None;
    let mut mem = Memory::default();
    let mut now: Option<NowPlaying> = None;
    let mut thumb: Option<Arc<Icon>> = None;
    let mut art_tint: Option<[u8; 3]> = None;
    let mut thumb_fetches = 0u8;
    loop {
        // Retried every tick: at logon the media service may not be up yet.
        if mgr.is_none() {
            mgr = wait(Manager::RequestAsync());
        }
        let sessions: Vec<Session> = match mgr.as_ref().map(|m| m.GetSessions()) {
            Some(Ok(list)) => list.into_iter().collect(),
            Some(Err(_)) => {
                mgr = None;
                Vec::new()
            }
            None => Vec::new(),
        };
        let cur = select(sessions, &mut mem);
        let next = cur.as_ref().map(|(_, n, _)| n.clone());
        let mut changed = next != now;
        if track(&next) != track(&now) {
            // Players often publish the new art a moment after the title: fetch it twice.
            thumb_fetches = 2;
        }
        if thumb_fetches > 0 {
            thumb_fetches -= 1;
            let t = cur.as_ref().zip(wic.as_ref()).and_then(|((_, _, p), f)| art::decode(f, p));
            if pixels(&t) != pixels(&thumb) {
                art_tint = t.as_deref().and_then(|i| art::tint(&i.pixels, i.width, i.height));
                thumb = t;
                changed = true;
            }
        }
        if changed {
            now = next;
            if let Ok(mut s) = shared.lock() {
                s.now = now.clone();
                s.thumb = thumb.clone();
                s.tint = art_tint;
            }
            notify();
        }
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(cmd) => {
                if let Some((s, _, _)) = &cur {
                    let op = match cmd {
                        Command::TogglePlayPause => s.TryTogglePlayPauseAsync(),
                        Command::Next => s.TrySkipNextAsync(),
                        Command::Previous => s.TrySkipPreviousAsync(),
                    };
                    let _ = wait(op);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn wait<T: RuntimeType + 'static>(op: windows::core::Result<IAsyncOperation<T>>) -> Option<T> {
    let op = op.ok()?;
    let (tx, rx) = mpsc::channel();
    op.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
        let _ = tx.send(());
        Ok(())
    }))
    .ok()?;
    if rx.recv_timeout(LIMIT).is_err() {
        let _ = op.Cancel();
        return None;
    }
    op.GetResults().ok()
}

fn select(sessions: Vec<Session>, mem: &mut Memory) -> Option<(Session, NowPlaying, Props)> {
    if sessions.is_empty() {
        return None;
    }
    let wins = players::windows();
    let (_, s, aumid, mut now, props) = sessions
        .into_iter()
        .filter_map(|s| {
            let aumid = s.SourceAppUserModelId().ok()?.to_string_lossy();
            let found = players::pick(&aumid, &wins);
            // A YouTube session stays while its track is unchanged: the user only switched tabs.
            let kept = mem.youtube.as_ref().filter(|(id, ..)| *id == aumid);
            if found.is_none() && kept.is_none() {
                return None;
            }
            let (props, title) = media(&s)?;
            let (player, window) = found.or_else(|| {
                let (_, t, w) = kept?;
                (*t == title).then(|| (Player::YouTube, w.filter(|w| wins.iter().any(|x| x.hwnd == *w))))
            })?;
            let artist = props.Artist().map(|a| a.to_string_lossy()).unwrap_or_default();
            let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).ok() == Some(Status::Playing);
            let rank = (!playing, mem.last.as_ref() != Some(&aumid));
            Some((rank, s, aumid, NowPlaying { title, artist, playing, player, window, timeline: None }, props))
        })
        .min_by_key(|c| c.0)?;
    now.timeline = timeline(&s, now.playing, mem);
    if now.player == Player::YouTube {
        mem.youtube = Some((aumid.clone(), now.title.clone(), now.window));
    }
    mem.last = Some(aumid);
    Some((s, now, props))
}

fn media(s: &Session) -> Option<(Props, String)> {
    let props = wait(s.TryGetMediaPropertiesAsync())?;
    let title = props.Title().ok()?.to_string_lossy();
    (!title.is_empty()).then_some((props, title))
}

fn timeline(s: &Session, playing: bool, mem: &mut Memory) -> Option<Timeline> {
    let t = s.GetTimelineProperties().ok()?;
    let span = [t.StartTime().ok()?, t.EndTime().ok()?, t.Position().ok()?].map(TimeSpan::ticks);
    mem.reading(span, t.LastUpdatedTime().ok()?.ticks(), DateTime::now().ticks(), Instant::now(), playing)
}

fn track(n: &Option<NowPlaying>) -> Option<(Player, &str, &str)> {
    n.as_ref().map(|n| (n.player, n.title.as_str(), n.artist.as_str()))
}

fn pixels(t: &Option<Arc<Icon>>) -> Option<(u32, u32, &[u8])> {
    t.as_deref().map(|i| (i.width, i.height, i.pixels.as_slice()))
}

#[cfg(test)]
mod tests {
    use super::{Memory, NowPlaying, Player, Timeline};
    use std::time::{Duration, Instant};

    #[test]
    fn position_runs_while_playing_within_the_track() {
        let t0 = Instant::now();
        let after = |s: f64| t0 + Duration::from_secs_f64(s);
        let t = Timeline { position: 30.0, duration: 180.0, at: t0 };
        assert_eq!(t.position_at(after(2.5), true), 32.5);
        assert_eq!(t.position_at(after(2.5), false), 30.0);
        assert_eq!(t.position_at(after(600.0), true), 180.0);
        assert_eq!(Timeline { at: after(10.0), ..t }.position_at(t0, true), 30.0);
        assert_eq!(Timeline { position: -3.0, ..t }.position_at(t0, true), 0.0);
        assert_eq!(Timeline { position: 200.0, ..t }.position_at(t0, false), 180.0);
        assert_eq!(Timeline { duration: f64::NAN, ..t }.position_at(after(1.0), true), 31.0);
        assert_eq!(Timeline { duration: -1.0, ..t }.position_at(t0, true), 0.0);
    }

    #[test]
    fn only_seeks_and_new_lengths_are_news() {
        let t0 = Instant::now();
        let tl = |position: f64, duration: f64, s: u64| Timeline { position, duration, at: t0 + Duration::from_secs(s) };
        let a = tl(10.0, 200.0, 0);
        assert!(!a.seeked(&tl(15.0, 200.0, 5), true));
        assert!(!a.seeked(&tl(16.2, 200.0, 5), true));
        assert!(!a.seeked(&tl(13.8, 200.0, 5), true));
        assert!(!tl(15.0, 200.0, 5).seeked(&a, true));
        assert!(a.seeked(&tl(40.0, 200.0, 5), true));
        assert!(a.seeked(&tl(12.0, 200.0, 5), true));
        assert!(a.seeked(&tl(0.0, 200.0, 60), true));
        assert!(!a.seeked(&tl(10.0, 200.0, 50), false));
        assert!(a.seeked(&tl(15.0, 200.0, 5), false));
        assert!(a.seeked(&tl(15.0, 201.0, 5), true));
        assert!(!a.seeked(&tl(15.0, 200.4, 5), true));
        assert!(!a.seeked(&tl(200.0, 200.0, 400), true));

        let np = |timeline: Option<Timeline>| NowPlaying {
            title: "One More Time".into(),
            artist: "Daft Punk".into(),
            playing: true,
            player: Player::Spotify,
            window: Some(2),
            timeline,
        };
        assert_eq!(np(Some(a)), np(Some(tl(15.2, 200.0, 5))));
        assert_ne!(np(Some(a)), np(Some(tl(40.0, 200.0, 5))));
        assert_ne!(np(Some(a)), np(None));
        assert_eq!(np(None), np(None));
        assert_ne!(np(None), NowPlaying { playing: false, ..np(None) });
        assert_ne!(np(None), NowPlaying { window: None, ..np(None) });
        assert_ne!(np(None), NowPlaying { title: "Aerodynamic".into(), ..np(None) });
    }

    #[test]
    fn readings_map_to_our_clock_once() {
        const S: i64 = 10_000_000;
        let now = Instant::now() + Duration::from_secs(48 * 3600);
        let wall = 1_000_000 * S;
        let read = |span: [i64; 3], updated: i64| Memory::default().reading(span, updated, wall, now, true);

        let t = read([0, 180 * S, 30 * S], wall - 2 * S).unwrap();
        assert_eq!((t.position, t.duration, now - t.at), (30.0, 180.0, Duration::from_secs(2)));
        let t = read([5 * S, 65 * S, 20 * S], wall).unwrap();
        assert_eq!((t.position, t.duration, t.at), (15.0, 60.0, now));
        for [start, end] in [[0, 0], [0, S / 2], [10 * S, 5 * S]] {
            assert!(read([start, end, 0], wall).is_none());
        }
        for updated in [wall + 5 * S, wall - 7200 * S, 0, i64::MIN] {
            assert_eq!(read([0, 180 * S, 0], updated).unwrap().at, now);
        }
        assert_eq!(now - read([0, 3 * 3600 * S, 0], wall - 7200 * S).unwrap().at, Duration::from_secs(7200));

        let mut mem = Memory::default();
        let first = mem.reading([0, 180 * S, 30 * S], wall - 2 * S, wall, now, true).unwrap().at;
        let later = now + Duration::from_secs(5);
        assert_eq!(mem.reading([0, 180 * S, 30 * S], wall - 2 * S, wall + 9000 * S, later, true).unwrap().at, first);
        let fresh = mem.reading([0, 180 * S, 30 * S], wall + 60 * S, wall, now, true).unwrap().at;
        assert_eq!(mem.reading([0, 180 * S, 30 * S], wall + 60 * S, wall, later, true).unwrap().at, fresh);
    }

    #[test]
    fn pause_and_resume_whichever_the_player_sets_first() {
        const S: i64 = 10_000_000;
        let now = Instant::now() + Duration::from_secs(48 * 3600);
        let (wall, secs) = (1_000_000 * S, |s: u64| now + Duration::from_secs(s));
        let poll = |mem: &mut Memory, position: i64, stamp: i64, s: u64, playing: bool| {
            mem.reading([0, 180 * S, position * S], wall + stamp * S, wall + s as i64 * S, secs(s), playing).unwrap()
        };
        let mut mem = Memory::default();
        poll(&mut mem, 30, -2, 0, true);
        let paused = poll(&mut mem, 30, -2, 5, false);
        assert_eq!((paused.position, paused.at), (37.0, secs(5)));
        let still = poll(&mut mem, 30, -2, 65, false);
        assert_eq!((still.position, still.at), (37.0, secs(5)));
        let resumed = poll(&mut mem, 30, -2, 65, true);
        assert_eq!((resumed.position, resumed.at), (37.0, secs(65)));
        assert_eq!(resumed.position_at(secs(70), true), 42.0);
        let again = poll(&mut mem, 30, -2, 66, false);
        assert_eq!((again.position, again.at), (38.0, secs(66)));
        let stamped = poll(&mut mem, 37, 65, 66, true);
        assert_eq!((stamped.position, stamped.at), (37.0, secs(65)));
        poll(&mut mem, 50, 78, 78, true);
        let held = poll(&mut mem, 50, 78, 79, false);
        assert_eq!((held.position, held.at), (50.0, secs(78)));
    }
}
