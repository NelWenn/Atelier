//! Live readings, the pomodoro's course, value formatting.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Work,
    Short,
    Long,
}

impl Phase {
    pub fn label(self) -> &'static str {
        t(match self {
            Phase::Work => "Travail",
            Phase::Short => "Pause courte",
            Phase::Long => "Pause longue",
        })
    }
}

#[derive(Clone, Debug)]
pub struct Pomodoro {
    pub phase: Phase,
    pub done: u32,
    pub(in crate::bar) left: f32,
    pub(in crate::bar) since: Option<Instant>,
}

impl Pomodoro {
    pub fn new(st: &Styles) -> Pomodoro {
        Pomodoro { phase: Phase::Work, done: 0, left: st.seconds(Phase::Work), since: None }
    }

    pub fn left(&self) -> f32 {
        self.since.map_or(self.left, |t| (self.left - t.elapsed().as_secs_f32()).max(0.0))
    }

    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn toggle(&mut self) {
        if self.running() {
            self.left = self.left();
            self.since = None;
        } else {
            self.since = Some(Instant::now());
        }
    }

    pub fn next(&mut self, st: &Styles) {
        self.phase = match self.phase {
            Phase::Work => {
                self.done += 1;
                if self.done >= st.rounds { Phase::Long } else { Phase::Short }
            }
            Phase::Long => {
                self.done = 0;
                Phase::Work
            }
            Phase::Short => Phase::Work,
        };
        self.left = st.seconds(self.phase);
        self.since = st.auto.then(Instant::now);
    }

    pub fn over(&self) -> bool {
        self.running() && self.left() <= 0.0
    }

    pub fn view(&self, st: &Styles) -> Pomo {
        Pomo {
            phase: self.phase,
            left: self.left(),
            total: st.seconds(self.phase),
            running: self.running(),
            done: self.done,
            rounds: st.rounds,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pomo {
    pub phase: Phase,
    pub left: f32,
    pub total: f32,
    pub running: bool,
    pub done: u32,
    pub rounds: u32,
}

impl Default for Pomo {
    fn default() -> Pomo {
        Pomo { phase: Phase::Work, left: 1500.0, total: 1500.0, running: false, done: 0, rounds: 4 }
    }
}

impl Pomo {
    pub fn tip(&self) -> String {
        let n = if self.phase == Phase::Work { self.done + 1 } else { self.done.max(1) };
        let session = fill_in(t("session {}/{}"), &[&n.min(self.rounds).to_string(), &self.rounds.to_string()]);
        format!("{} · {} · {session}", self.phase.label(), countdown(self.left))
    }
}

pub fn date(t: &SYSTEMTIME, long: bool, year: bool) -> String {
    const DAYS: [&str; 7] = ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."];
    const MONTHS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    const DAYS_LONG: [&str; 7] = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
    const DAYS_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    const DAYS_LONG_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let (day, month, d) = (usize::from(t.wDayOfWeek) % 7, usize::from(t.wMonth.clamp(1, 12)) - 1, t.wDay);
    let s = match (english(), long) {
        (false, false) => format!("{} {d} {}", DAYS[day], MONTHS[month]),
        (false, true) => format!("{} {d} {}", DAYS_LONG[day], month_name(t)),
        (true, false) => format!("{}, {} {d}", DAYS_EN[day], MONTHS_EN[month]),
        (true, true) => format!("{}, {} {d}", DAYS_LONG_EN[day], month_name(t)),
    };
    match (year, english()) {
        (false, _) => s,
        (true, false) => format!("{s} {}", t.wYear),
        (true, true) => format!("{s}, {}", t.wYear),
    }
}

pub fn month_name(t: &SYSTEMTIME) -> &'static str {
    const FR: [&str; 12] =
        ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    const EN: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    (if english() { EN } else { FR })[usize::from(t.wMonth.clamp(1, 12)) - 1]
}

pub fn weekday(t: &SYSTEMTIME) -> &'static str {
    const FR: [&str; 7] = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
    const EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    (if english() { EN } else { FR })[usize::from(t.wDayOfWeek) % 7]
}

pub(in crate::bar) fn nbsp() -> &'static str {
    if english() { "" } else { "\u{202f}" }
}

pub fn percent(v: f32) -> String {
    format!("{}{}%", v.round() as i32, nbsp())
}

pub fn fill_in(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    for a in args {
        let Some(i) = rest.find("{}") else { break };
        out.push_str(&rest[..i]);
        out.push_str(a);
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

pub(in crate::bar) fn t_owned(s: &str) -> String {
    options_of("worldclock")
        .iter()
        .find_map(|o| match o.kind {
            crate::sys::config::OptKind::Choice(list) => list.iter().find(|(_, l)| *l == s).map(|(_, l)| t(l).to_owned()),
            _ => None,
        })
        .unwrap_or_else(|| s.to_owned())
}

pub fn hm(t: &SYSTEMTIME, h12: bool) -> (String, &'static str) {
    if !h12 {
        return (format!("{:02}:{:02}", t.wHour, t.wMinute), "");
    }
    let h = match t.wHour % 12 {
        0 => 12,
        h => h,
    };
    (format!("{h}:{:02}", t.wMinute), if t.wHour < 12 { " AM" } else { " PM" })
}

pub(in crate::bar) fn choice_label(owner: &str, key: &str, value: &str) -> Option<&'static str> {
    match options_of(owner).iter().find(|o| o.key == key)?.kind {
        crate::sys::config::OptKind::Choice(list) => list.iter().find(|(v, _)| *v == value).map(|(_, l)| *l),
        _ => None,
    }
}

pub(in crate::bar) fn decimal(v: f64) -> String {
    let s = format!("{v:.1}");
    if english() { s } else { s.replace('.', ",") }
}

pub(in crate::bar) fn unit(i: usize) -> &'static str {
    (if english() { ["KB", "MB", "GB", "TB"] } else { ["Ko", "Mo", "Go", "To"] })[i]
}

pub fn rate(bps: f32, short: bool) -> String {
    let (v, u) = match bps {
        b if b >= 1e9 => (b / 1e9, 2),
        b if b >= 1e6 => (b / 1e6, 1),
        b => (b / 1e3, 0),
    };
    let n = if v < 10.0 && u > 0 { decimal(v as f64) } else { format!("{}", v.round() as i64) };
    if short { format!("{n}{}", &unit(u)[..1]) } else { format!("{n}\u{202f}{}/s", unit(u)) }
}

pub fn bytes(b: u64) -> String {
    let b = b as f64;
    let (v, u) = if b >= 1e12 {
        (b / 1e12, 3)
    } else if b >= 1e9 {
        (b / 1e9, 2)
    } else {
        (b / 1e6, 1)
    };
    let n = if v < 10.0 { decimal(v) } else { format!("{}", v.round() as i64) };
    format!("{n}\u{202f}{}", unit(u))
}

pub fn countdown(secs: f32) -> String {
    let s = secs.ceil().max(0.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

#[derive(Clone, Default, Debug)]
pub struct Live {
    pub metrics: [Option<f32>; 3],
    pub battery: Option<Battery>,
    pub traffic: Traffic,
    pub disk: Option<(u64, u64)>,
    pub pomodoro: Pomo,
    pub notifications: Option<u32>,
    pub weather: Option<Weather>,
    pub anim: f32,
    /// The companion is painted here, not run by the compositor.
    pub still: bool,
    pub world: (String, String),
    pub keyboard: (String, String, String),
}
