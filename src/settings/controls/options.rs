//! A widget's own options from its schema: toggles, segments, menus, text fields, sounds.

use super::*;
use crate::sys::config::{Opt, OptKind, options_of};

const TEXT_MAX: usize = 40;

pub(crate) struct Edit {
    pub(crate) owner: &'static str,
    pub(crate) key: &'static str,
    text: String,
    was: String,
}

fn find(owner: &str, key: &str) -> Option<&'static Opt> {
    options_of(owner).iter().find(|o| o.key == key)
}

fn is_drive(owner: &str, key: &str) -> bool {
    (owner, key) == ("disk", "drive")
}

pub(crate) fn count(owner: &str, key: &str, s: &State) -> usize {
    if is_drive(owner, key) { s.drives.len() } else { values(owner, key).len() }
}

pub(crate) fn value(owner: &str, key: &str, i: usize, s: &State) -> Option<Cow<'static, str>> {
    if is_drive(owner, key) {
        s.drives.get(i).map(|d| Cow::Owned(d.to_string()))
    } else {
        values(owner, key).get(i).map(|&(v, _)| Cow::Borrowed(v))
    }
}

pub(crate) fn name(owner: &str, key: &str, i: usize, s: &State) -> Cow<'static, str> {
    if is_drive(owner, key) {
        return s.drives.get(i).map_or(Cow::Borrowed(""), |d| Cow::Owned(format!("{d}:")));
    }
    values(owner, key).get(i).map_or(Cow::Borrowed(""), |&(_, name)| Cow::Borrowed(t(name)))
}

pub(crate) fn chosen(owner: &str, key: &str, s: &State) -> Option<usize> {
    let value = s.cfg.opt(owner, key);
    if is_drive(owner, key) {
        let mut c = value.chars();
        let (d, rest) = (c.next(), c.next());
        return rest.is_none().then_some(()).and(d).and_then(|d| s.drives.iter().position(|v| v.eq_ignore_ascii_case(&d)));
    }
    values(owner, key).iter().position(|(v, _)| v.eq_ignore_ascii_case(value))
}

pub(crate) fn drives() -> Vec<char> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    let bits = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| bits & (1 << i) != 0).map(|i| char::from(b'A' + i)).collect()
}

pub(crate) fn range(owner: &str, key: &str) -> Option<(f32, f32, f32, &'static str)> {
    match find(owner, key)?.kind {
        OptKind::Range(min, max, step, unit) => Some((min, max, step, unit)),
        _ => None,
    }
}

pub(crate) fn is_tone(key: &str) -> bool {
    key.starts_with("tone_")
}

pub(crate) fn owner(item: Item) -> Option<&'static str> {
    match item {
        Item::Widget(w) => Some(w.key()),
        Item::Clock => Some("clock"),
        Item::Start => Some("start"),
        Item::Apps | Item::Separator(_) => None,
    }
}

pub(crate) fn lines(l: &mut Layout, s: &State, item: Item, skip: &[&str]) {
    let opts = match item {
        Item::Widget(w) => w.options(),
        other => owner(other).map_or(&[][..], options_of),
    };
    if let Some(owner) = owner(item) {
        lines_of(l, s, owner, opts.iter().filter(|o| !skip.contains(&o.key)));
    }
}

pub(crate) fn values(owner: &str, key: &str) -> &'static [(&'static str, &'static str)] {
    match find(owner, key).map(|o| &o.kind) {
        Some(OptKind::Choice(v)) => v,
        _ => &[],
    }
}

pub(crate) fn lines_of<'a>(l: &mut Layout, s: &State, owner: &'static str, opts: impl Iterator<Item = &'a Opt>) {
    for (n, o) in opts.enumerate() {
        let (key, rule) = (o.key, n > 0);
        match &o.kind {
            OptKind::Toggle => {
                l.ruled(Line::Opt(owner, key), 44.0, rule);
                l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Opt(owner, key)));
            }
            OptKind::Range(..) => {
                l.ruled(Line::Value(o.label, Slide::Opt(owner, key)), 32.0, rule);
                l.line(Line::Track(Slide::Opt(owner, key)), 36.0);
                l.full(30.0, Ctl::Slider(Slide::Opt(owner, key)));
            }
            OptKind::Choice(values) if is_tone(key) => {
                l.ruled(Line::Opt(owner, key), 34.0, rule);
                l.line(Line::Field(owner, key), 44.0);
                l.ctl(32.0, 32.0, 8.0, Ctl::Play(owner, key, None));
                l.full(32.0, Ctl::Menu(owner, key));
                if s.menu == Some((owner, key)) {
                    for (i, (value, _)) in values.iter().enumerate() {
                        l.line(Line::Choice(owner, key, i), 38.0);
                        if *value != "none" {
                            l.ctl(30.0, 30.0, 0.0, Ctl::Play(owner, key, Some(i)));
                        }
                        l.cover(Ctl::Choose(owner, key, i));
                    }
                }
            }
            OptKind::Choice(values) if values.len() > 3 || values.iter().any(|&(_, n)| t(n).chars().count() > 14) => {
                l.ruled(Line::Opt(owner, key), 34.0, rule);
                l.line(Line::Field(owner, key), 44.0);
                l.full(32.0, Ctl::Menu(owner, key));
                if s.menu == Some((owner, key)) {
                    for i in 0..values.len() {
                        l.line(Line::Choice(owner, key, i), 34.0);
                        l.cover(Ctl::Choose(owner, key, i));
                    }
                }
            }
            OptKind::Text if !is_drive(owner, key) => {
                l.ruled(Line::Opt(owner, key), 34.0, rule);
                l.line(Line::Field(owner, key), 44.0);
                l.full(32.0, Ctl::Field(owner, key));
            }
            _ => {
                l.ruled(Line::Opt(owner, key), 34.0, rule);
                l.line(Line::Field(owner, key), 40.0);
                l.segs(Seg::Opt(owner, key), s);
            }
        }
    }
}

impl App {
    pub(crate) fn draw_opt(&self, p: &Paint, owner: &str, key: &str, r: D2D_RECT_F, free: f32, shown: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let Some(o) = find(owner, key) else { return };
        let top = if matches!(o.kind, OptKind::Toggle) { r.top } else { r.top + 10.0 };
        p.text(t(o.label), &f.line, rect(r.left + CARD_PAD, top, free, r.bottom), fade(pal.text, shown));
    }

    pub(crate) fn draw_menu(&self, p: &Paint, owner: &str, key: &str, r: D2D_RECT_F, hover: f32, open: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        p.fill(r, 8.0, pal.button);
        if hover > 0.002 {
            p.fill(r, 8.0, fade(pal.hover, hover));
        }
        p.outline(r, 8.0, pal.button_border);
        let name = chosen(owner, key, &self.s).map_or(Cow::Borrowed(""), |i| self::name(owner, key, i, &self.s));
        p.text(&name, &f.line, rect(r.left + 12.0, r.top, r.right - 36.0, r.bottom), pal.text);
        let c = Vector2::new(r.right - 18.0, (r.top + r.bottom) / 2.0);
        p.turned(180.0 * open, c, || p.text(G_CHEVRON, &f.icon, rect(c.x - 10.0, c.y - 10.0, c.x + 10.0, c.y + 10.0), pal.muted));
    }

    pub(crate) fn draw_choice(&self, p: &Paint, owner: &'static str, key: &'static str, i: usize, r: D2D_RECT_F, shown: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let a = self.anim(Ctl::Choose(owner, key, i));
        let hover = a.hover.get();
        if hover > 0.002 {
            p.fill(rect(r.left + 4.0, r.top + 2.0, r.right - 4.0, r.bottom - 2.0), 8.0, fade(pal.hover, hover * shown));
        }
        let name = self::name(owner, key, i, &self.s);
        let cy = (r.top + r.bottom) / 2.0;
        if is_tone(key) {
            self.check(p, r.left + CARD_PAD + 14.0, cy, a.on.get(), shown);
            p.text(&name, &f.line, rect(r.left + CARD_PAD + 36.0, r.top, r.right - CARD_PAD - 44.0, r.bottom), fade(pal.text, shown));
        } else {
            p.text(&name, &f.line, rect(r.left + CARD_PAD + 12.0, r.top, r.right - CARD_PAD - 32.0, r.bottom), fade(pal.text, shown));
            self.check(p, r.right - CARD_PAD - 12.0, cy, a.on.get(), shown);
        }
    }

    pub(crate) fn draw_play(&self, p: &Paint, r: D2D_RECT_F, hover: f32, on: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let (cx, cy) = mid(r);
        let k = 1.0 + 0.1 * on;
        let radius = (r.right - r.left) / 2.0 * k;
        let lit = on.clamp(0.0, 1.0);
        p.circle(cx, cy, radius, mix(pal.button, self.accent(), lit), 0.0);
        p.circle(cx, cy, radius - 0.5, fade(pal.button_border, 1.0 - lit), 1.0);
        if hover > 0.002 {
            p.circle(cx, cy, radius, fade(pal.hover, hover), 0.0);
        }
        let ink = mix(pal.text, rgba(1.0, 1.0, 1.0, 1.0), lit);
        let glyph = rect(cx - 12.0, cy - 12.0, cx + 12.0, cy + 12.0);
        p.text(G_PLAY, &f.icon, glyph, fade(ink, 1.0 - lit));
        p.text(G_WAVES, &f.icon, glyph, fade(ink, lit));
    }

    pub(crate) fn play(&mut self, owner: &'static str, key: &'static str, which: Option<usize>) {
        let value = match which {
            Some(i) => value(owner, key, i, &self.s).unwrap_or_default().into_owned(),
            None => self.s.cfg.opt(owner, key).to_owned(),
        };
        crate::sys::sounds::play(&value);
        if value != "none" {
            self.playing = Some(Ctl::Play(owner, key, which));
            unsafe { SetTimer(Some(self.hwnd), TIMER_TONE, 1500, None) };
        }
    }

    pub(crate) fn draw_field(&self, p: &Paint, owner: &str, key: &str, r: D2D_RECT_F, focus: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        p.fill(r, 8.0, pal.well);
        p.outline(r, 8.0, pal.button_border);
        if focus > 0.002 {
            p.outline(inflate(r, 1.0), 9.0, fade(self.accent_ink(), focus));
        }
        let typing = self.edit.as_ref().filter(|e| (e.owner, e.key) == (owner, key));
        let search = (owner, key) == library::SEARCH;
        let kept = if search { self.s.query.as_str() } else { self.s.cfg.opt(owner, key) };
        let text = typing.map_or(kept, |e| e.text.as_str());
        let mut inner = rect(r.left + 10.0, r.top, r.right - 10.0, r.bottom);
        if search {
            let cy = (r.top + r.bottom) / 2.0;
            p.text(G_FIND, &f.icon, rect(inner.left, cy - 8.0, inner.left + 16.0, cy + 8.0), pal.muted);
            inner.left += 24.0;
        }
        if text.is_empty() {
            let instead = match owner {
                "worldclock" => chosen(owner, "zone", &self.s).map(|i| name(owner, "zone", i, &self.s)),
                "weather" => Some(Cow::Borrowed(t("Position de Windows"))),
                "" => Some(Cow::Borrowed(t("Rechercher un widget"))),
                _ => None,
            };
            p.text(&instead.unwrap_or_default(), &f.line, inner, pal.muted);
        } else {
            p.text(text, &f.line, inner, pal.text);
        }
        if typing.is_some() && self.caret {
            let x = (inner.left + f.width(text, &f.line)).min(inner.right);
            let cy = (r.top + r.bottom) / 2.0;
            p.fill(rect(x, cy - 9.0, x + 1.5, cy + 9.0), 0.0, self.accent_ink());
        }
    }

    pub(crate) fn begin_edit(&mut self, owner: &'static str, key: &'static str) {
        if self.edit.as_ref().is_some_and(|e| (e.owner, e.key) == (owner, key)) {
            return;
        }
        let text = if (owner, key) == library::SEARCH { self.s.query.clone() } else { self.s.cfg.opt(owner, key).to_owned() };
        self.edit = Some(Edit { owner, key, was: text.clone(), text });
        self.blink();
    }

    fn blink(&mut self) {
        self.caret = true;
        self.caret_ticks = 0;
        let ms = unsafe { GetCaretBlinkTime() };
        if ms > 0 && ms != u32::MAX {
            unsafe { SetTimer(Some(self.hwnd), TIMER_CARET, ms, None) };
        }
    }

    pub(crate) fn end_edit(&mut self, cancel: bool) {
        let Some(e) = self.edit.take() else { return };
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_CARET) };
        if (e.owner, e.key) == library::SEARCH {
            if cancel {
                self.s.query = e.was;
            }
            return;
        }
        if cancel && self.s.cfg.opt(e.owner, e.key) != e.was {
            self.s.cfg.set_opt(e.owner, e.key, &e.was);
        }
        self.commit();
    }

    pub(crate) fn type_char(&mut self, c: u32) {
        let Some(e) = &mut self.edit else { return };
        match c {
            0x0D | 0x1B => {
                self.end_edit(c == 0x1B);
                return self.changed();
            }
            0x08 => {
                if e.text.pop().is_none() {
                    return;
                }
            }
            _ => match char::from_u32(c).filter(|c| !c.is_control()) {
                Some(c) if e.text.chars().count() < TEXT_MAX => e.text.push(c),
                _ => return,
            },
        }
        let (owner, key, text) = (e.owner, e.key, e.text.clone());
        self.blink();
        if (owner, key) == library::SEARCH {
            self.s.query = text;
            self.gallery_scroll.snap(0.0);
        } else {
            self.s.cfg.set_opt(owner, key, &text);
            self.commit_soon();
        }
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_lay_out_as_their_kind() {
        let mut s = State {
            cfg: Config::default(),
            selected: None,
            screens: Vec::new(),
            others: false,
            apps: None,
            suggested: [Vec::new(), Vec::new()],
            menu: None,
            drives: vec!['C', 'E'],
            folders: Vec::new(),
            saved: Config::default(),
            query: String::new(),
        };
        let ctls = |s: &State, w: Widget| {
            let mut l = Layout::new(rect(PAD, TOP, WIDTH - PAD, HEIGHT));
            l.grid(l.x0, l.x1, 1, false);
            l.card("reglages", "", 1);
            lines(&mut l, s, Item::Widget(w), &[]);
            l.items.iter().filter_map(|&(_, el)| if let El::Ctl(c) = el { Some(c) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(ctls(&s, Widget::Notifications), [Ctl::Toggle(Flag::Opt("notifications", "badge"))]);
        let pomodoro = ctls(&s, Widget::Timer);
        assert_eq!((pomodoro[0], pomodoro[1]), (Ctl::Menu("pomodoro", "work"), Ctl::Seg(Seg::Opt("pomodoro", "short"), 0)));
        s.menu = Some(("pomodoro", "work"));
        assert_eq!(ctls(&s, Widget::Timer).len(), pomodoro.len() + 6);
        assert!(ctls(&s, Widget::Weather).contains(&Ctl::Field("weather", "city")));
        assert_eq!(ctls(&s, Widget::Disk)[..2], [Ctl::Seg(Seg::Opt("disk", "drive"), 0), Ctl::Seg(Seg::Opt("disk", "drive"), 1)]);
        assert_eq!(ctls(&s, Widget::WorldClock)[1], Ctl::Field("worldclock", "label"));
        assert_eq!(chosen("disk", "drive", &s), Some(0));
        Seg::Opt("disk", "drive").choose(1, &mut s);
        assert_eq!((s.cfg.opt("disk", "drive"), chosen("disk", "drive", &s)), ("E", Some(1)));
        s.drives = vec!['C'];
        assert_eq!(chosen("disk", "drive", &s), None);
    }
}
