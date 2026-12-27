//! The menu's modules: calendar, now playing, weather, recent files.

use super::*;
use crate::bar::center::{BUTTON, DIM, NONE, SUB, WHITE, faded, rgba};
use crate::sys::i18n::english;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx};

const PAD: f32 = 18.0;
const NOTE: &str = "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0a2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0a2.5 2.5 0 0 1 5 0z";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Module {
    Agenda,
    Media,
    Weather,
    Recents,
}

impl Show {
    pub(super) fn list(&self) -> Vec<Module> {
        let all =
            [(self.agenda, Module::Agenda), (self.media, Module::Media), (self.weather, Module::Weather), (self.recents, Module::Recents)];
        all.into_iter().filter(|(on, _)| *on).map(|(_, m)| m).collect()
    }
}

fn local(when: SystemTime) -> Option<SYSTEMTIME> {
    let ticks = when.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&file, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut here).ok()?;
    }
    Some(here)
}

pub(super) fn ago(when: SystemTime) -> String {
    let now = SystemTime::now();
    let secs = now.duration_since(when).unwrap_or_default().as_secs();
    let day = |t: SystemTime| local(t).map(|d| (d.wYear, d.wMonth, d.wDay));
    match secs {
        0..60 => t("À l'instant").into(),
        60..3600 => paint::fill_in(t("Il y a {} min"), &[&(secs / 60).to_string()]),
        _ if day(when) == day(now) => paint::fill_in(t("Il y a {} h"), &[&(secs / 3600).to_string()]),
        _ if day(when) == day(now - Duration::from_secs(86400)) => t("Hier").into(),
        _ => local(when).map(|d| paint::date(&d, false, false)).unwrap_or_default(),
    }
}

// The column its first day falls in, and how many days it has.
fn month(now: &SYSTEMTIME) -> (usize, usize) {
    let (dow, day, year) = (usize::from(now.wDayOfWeek), usize::from(now.wDay), now.wYear);
    let first = (dow + 36 - day) % 7;
    let days = match now.wMonth {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => 29,
        2 => 28,
        _ => 31,
    };
    (if english() { first } else { (first + 6) % 7 }, days)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl Ui<'_> {
    fn degrees(&self) -> Option<(String, &'static str, &'static str, String)> {
        let w = self.f.weather?;
        Some((format!("{}°", w.temp?.round() as i32), paint::weather_glyph(w.code, w.day), paint::conditions(w.code), w.place.clone()))
    }

    // Any module in its small form: a tile, two lines, at most one button.
    pub(super) fn brief(&mut self, m: Module, r: D2D_RECT_F) {
        let cy = (r.top + r.bottom) / 2.0;
        let tile = rect(r.left + 16.0, cy - 23.0, 46.0, 46.0);
        let (x, now) = (tile.right + 14.0, self.f.now);
        match m {
            Module::Media => {
                self.plate(r, Some(Ctl::Player));
                self.track_name(tile, x, r.right - 62.0);
                self.accent(rect(r.right - 52.0, cy - 18.0, 36.0, 36.0), 18.0, Some(Ctl::Play));
                self.play_glyph(r.right - 34.0, cy, 15.0, self.f.ink);
            }
            Module::Agenda => {
                self.plate(r, Some(Ctl::Date));
                self.card(tile, 13.0, BUTTON, NONE, None);
                self.text(tile, now.wDay.to_string(), Font::Big, WHITE, Align::Center);
                self.lines(x, r.right - 14.0, cy, capital(paint::weekday(&now)), format!("{} {}", paint::month_name(&now), now.wYear));
            }
            Module::Weather => {
                self.plate(r, Some(Ctl::Weather));
                self.card(tile, 13.0, BUTTON, NONE, None);
                let (temp, glyph, sky, place) =
                    self.degrees().unwrap_or(("—".into(), paint::weather_glyph(None, true), t("Météo"), String::new()));
                self.glyph(glyph, tile.left + 23.0, cy, 24.0, WHITE);
                self.lines(x, r.right - 14.0, cy, format!("{temp} · {sky}"), place);
            }
            Module::Recents => {}
        }
    }

    fn lines(&mut self, x: f32, right: f32, cy: f32, title: String, sub: String) {
        self.text(rect(x, cy - 19.0, right - x, 19.0), title, Font::Title, WHITE, Align::Lead);
        self.text(rect(x, cy + 1.0, right - x, 18.0), sub, Font::Body, SUB, Align::Lead);
    }

    // The cover, the title and the artist.
    pub(super) fn track_name(&mut self, cover: D2D_RECT_F, x: f32, right: f32) {
        let Some(m) = self.f.media else { return };
        self.art(cover, 11.0);
        self.lines(x, right, (cover.top + cover.bottom) / 2.0, m.title.clone(), m.artist.clone());
    }

    pub(super) fn play_glyph(&mut self, cx: f32, cy: f32, size: f32, color: D2D1_COLOR_F) {
        let playing = self.f.media.is_some_and(|m| m.playing);
        self.glyph(if playing { icon::PAUSE } else { icon::PLAY }, cx, cy, size, color);
    }

    // Any module with room for all it says.
    pub(super) fn full(&mut self, m: Module, r: D2D_RECT_F) {
        match m {
            Module::Agenda => self.agenda(r),
            Module::Media => self.player(r),
            Module::Weather => self.sky(r),
            Module::Recents => {
                self.heading(r.left + PAD, r.top + 14.0, r.right - r.left - 2.0 * PAD, "Récents");
                self.recents(rect(r.left + 10.0, r.top + 44.0, r.right - r.left - 20.0, r.bottom - r.top - 50.0), 46.0, 30.0);
            }
        }
    }

    // The date, then as many weeks of the month as fit, today's among them.
    fn agenda(&mut self, r: D2D_RECT_F) {
        let (now, x, right) = (self.f.now, r.left + PAD, r.right - PAD);
        self.text(rect(x, r.top + 12.0, 56.0, 44.0), now.wDay.to_string(), Font::Huge, WHITE, Align::Lead);
        let named = x + (self.f.measure)(&now.wDay.to_string(), Font::Huge) + 14.0;
        self.lines(named, right - 40.0, r.top + 35.0, capital(paint::weekday(&now)), format!("{} {}", paint::month_name(&now), now.wYear));
        // Beside the date when the weather has no module of its own.
        if self.s.look.style == Style::Islands
            && let Some((temp, glyph, ..)) = self.degrees()
        {
            self.glyph(glyph, right - 12.0, r.top + 26.0, 20.0, WHITE);
            self.text(rect(right - 40.0, r.top + 38.0, 40.0, 18.0), temp, Font::Body, SUB, Align::Trail);
        }
        let (first, days) = month(&now);
        let (top, day) = (r.top + 82.0, usize::from(now.wDay));
        let (weeks, this) = ((first + days).div_ceil(7), (first + day - 1) / 7);
        let room = r.bottom - 10.0 - top;
        let n = weeks.min(((room / 19.0) as usize).max(1));
        let from = if n < weeks { this.min(weeks - n) } else { 0 };
        let (cell, row) = ((right - x + 12.0) / 7.0, (room / n as f32).min(30.0));
        let names = if english() { ["S", "M", "T", "W", "T", "F", "S"] } else { ["L", "M", "M", "J", "V", "S", "D"] };
        for (i, name) in names.into_iter().enumerate() {
            self.text(rect(x - 6.0 + i as f32 * cell, top - 19.0, cell, 16.0), name, Font::Body, DIM, Align::Center);
        }
        for d in 1..=days {
            let (line, col) = ((first + d - 1) / 7, (first + d - 1) % 7);
            if line < from || line >= from + n {
                continue;
            }
            let c = rect(x - 6.0 + col as f32 * cell, top + (line - from) as f32 * row, cell, row);
            let color = if d == day { self.f.ink } else { faded(WHITE, if d < day { 0.4 } else { 0.85 }) };
            if d == day {
                let size = row.min(24.0);
                self.accent(rect((c.left + c.right - size) / 2.0, (c.top + c.bottom - size) / 2.0, size, size), size / 2.0, None);
            }
            self.text(c, d.to_string(), Font::Body, color, Align::Center);
        }
    }

    fn player(&mut self, r: D2D_RECT_F) {
        let cx = (r.left + r.right) / 2.0;
        if self.f.media.is_none() {
            let cy = (r.top + r.bottom) / 2.0;
            self.glyph(NOTE, cx, cy - 14.0, 26.0, DIM);
            return self.text(rect(r.left, cy + 6.0, r.right - r.left, 20.0), t("Aucune lecture"), Font::Menu, SUB, Align::Center);
        }
        let (x, w) = (r.left + PAD, r.right - r.left - 2.0 * PAD);
        self.spot(rect(x - 8.0, r.top + 10.0, w + 16.0, 72.0), 14.0, Ctl::Player);
        self.track_name(rect(x, r.top + 18.0, 56.0, 56.0), x + 70.0, r.right - PAD);
        let y = r.bottom - 30.0;
        let line = (r.top + 82.0 + y - 18.0) / 2.0;
        self.card(rect(x, line - 2.0, w, 4.0), 2.0, rgba(1.0, 1.0, 1.0, 0.14), NONE, None);
        self.card(rect(x, line - 2.0, w * self.f.progress.clamp(0.0, 1.0), 4.0), 2.0, faded(WHITE, 0.85), NONE, None);
        self.round(cx - 52.0, y, 36.0, icon::PREV, Ctl::Prev);
        self.round(cx + 52.0, y, 36.0, icon::NEXT, Ctl::Next);
        self.accent(rect(cx - 19.0, y - 19.0, 38.0, 38.0), 19.0, Some(Ctl::Play));
        self.play_glyph(cx, y, 16.0, self.f.ink);
    }

    fn sky(&mut self, r: D2D_RECT_F) {
        let (x, right, cy) = (r.left + PAD, r.right - PAD, (r.top + r.bottom) / 2.0);
        let Some((temp, glyph, sky, place)) = self.degrees() else {
            return self.text(r, t("Météo indisponible"), Font::Menu, SUB, Align::Center);
        };
        let deg = |v: Option<f32>| v.map(|v| format!("{}°", v.round() as i32));
        let range = self.f.weather.and_then(|w| Some(format!("{} / {}", deg(w.min)?, deg(w.max)?))).unwrap_or_default();
        self.text(rect(x, cy - 48.0, 120.0, 46.0), temp, Font::Huge, WHITE, Align::Lead);
        self.glyph(glyph, right - 22.0, cy - 25.0, 42.0, WHITE);
        self.text(rect(right - 90.0, cy + 4.0, 90.0, 19.0), range, Font::Body, SUB, Align::Trail);
        self.lines(x, right - 94.0, cy + 23.0, sky.into(), place);
    }

    pub(super) fn recents(&mut self, r: D2D_RECT_F, row: f32, icon: f32) {
        let files = &self.d.recents;
        if files.is_empty() {
            return self.text(r, t("Aucun fichier récent"), Font::Menu, SUB, Align::Center);
        }
        for (i, f) in files.iter().take(((r.bottom - r.top) / row) as usize).enumerate() {
            let line = rect(r.left, r.top + i as f32 * row, r.right - r.left, row);
            self.row(line, &f.path, &f.name, icon, Some(ago(f.when).into()), Ctl::File(i as u8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_month_starts_on_its_day() {
        // Sunday, 27 December 2026: the 1st is a Tuesday.
        let day = |y, m, d, dow| SYSTEMTIME { wYear: y, wMonth: m, wDay: d, wDayOfWeek: dow, ..Default::default() };
        let monday_first = |t: &SYSTEMTIME| (month(t).0 + if english() { 6 } else { 0 }) % 7;
        assert_eq!((monday_first(&day(2026, 12, 27, 0)), month(&day(2026, 12, 27, 0)).1), (1, 31));
        assert_eq!((monday_first(&day(2028, 2, 29, 2)), month(&day(2028, 2, 29, 2)).1), (1, 29));
    }
}
