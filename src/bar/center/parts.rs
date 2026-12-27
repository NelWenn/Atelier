//! The islands' tiles, each item at its size from one cell to the full width; the transport and the footer, shared.

use super::build::*;
use super::*;

pub(super) const RADIUS: f32 = 16.0;

pub(super) fn entry(ui: &mut Ui, c: &Center, f: &Feed, e: Entry, r: D2D_RECT_F) {
    match (e.kind, e.size) {
        (Kind::Toggle(t), Size::Small | Size::Tall) => small(ui, c, t, r),
        (Kind::Toggle(t), Size::Large) => large(ui, c, f, t, r),
        (Kind::Toggle(t), _) => wide(ui, c, f, t, r),
        (Kind::Bright | Kind::Volume, Size::Tall | Size::Small | Size::Large) => tall(ui, f, e.kind, r),
        (Kind::Bright | Kind::Volume, size) => slider(ui, f, e.kind, r, size == Size::Full),
        (Kind::Media, Size::Large) => media_large(ui, f, r),
        (Kind::Media, _) => media(ui, f, r),
        (Kind::Tray, size) => tray(ui, f, r, size == Size::Full),
    }
}

// A slider's name, level, icon and control.
pub(super) fn level(f: &Feed, kind: Kind) -> (&'static str, f32, &'static str, Ctl) {
    match kind {
        Kind::Bright => (t("Luminosité"), f.brightness.unwrap_or(0.0), icon::SUN, Ctl::Bright),
        _ => (t("Volume"), if f.muted { 0.0 } else { f.volume }, icon::SPEAKER, Ctl::Volume),
    }
}

fn small(ui: &mut Ui, c: &Center, tog: Tog, r: D2D_RECT_F) {
    let (on, w, h) = (c.on(tog), r.right - r.left, r.bottom - r.top);
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, Some(Ctl::Toggle(tog)));
    if ui.look.labels {
        ui.bubble(r.left + ((w - 32.0) / 2.0).round(), r.top + 8.0, 32.0, tog.icon(), on, None);
        let name = tog.name(ui, Font::Body, w - 8.0);
        ui.text(rect(r.left + 4.0, r.top + 44.0, w - 8.0, 18.0), name, Font::Body, faded(WHITE, 0.88), Align::Center);
    } else {
        ui.bubble(r.left + ((w - 36.0) / 2.0).round(), r.top + ((h - 36.0) / 2.0).round(), 36.0, tog.icon(), on, None);
    }
}

fn wide(ui: &mut Ui, c: &Center, f: &Feed, tog: Tog, r: D2D_RECT_F) {
    let (on, h) = (c.on(tog), r.bottom - r.top);
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, Some(Ctl::Toggle(tog)));
    ui.bubble(r.left + 12.0, r.top + ((h - 34.0) / 2.0).round(), 34.0, tog.icon(), on, None);
    let tx = r.left + 56.0;
    let tw = r.right - if tog.more() { 38.0 } else { 12.0 } - tx;
    let detail = if ui.look.status { status(tog, c, f) } else { None };
    let cy = r.top + (h / 2.0).round();
    let name = tog.name(ui, Font::Title, tw);
    match detail {
        Some(d) => {
            ui.text(rect(tx, cy - 18.0, tw, 18.0), name, Font::Title, WHITE, Align::Lead);
            ui.text(rect(tx, cy + 1.0, tw, 17.0), d, Font::Body, SUB, Align::Lead);
        }
        None => ui.text(rect(tx, r.top, tw, h), name, Font::Title, WHITE, Align::Lead),
    }
    if tog.more() {
        ui.chevron(r.right - 36.0, cy - 14.0, icon::RIGHT, SUB, Some(Ctl::More(tog)));
    }
}

fn large(ui: &mut Ui, c: &Center, f: &Feed, tog: Tog, r: D2D_RECT_F) {
    let (on, w) = (c.on(tog), r.right - r.left);
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, Some(Ctl::Toggle(tog)));
    ui.bubble(r.left + 14.0, r.top + 14.0, 40.0, tog.icon(), on, None);
    if tog.more() {
        ui.chevron(r.right - 40.0, r.top + 20.0, icon::RIGHT, SUB, Some(Ctl::More(tog)));
    } else if tog == Tog::Focus && f.focus.running {
        ui.text(rect(r.left + 60.0, r.top + 18.0, w - 74.0, 32.0), clock(f.focus.left), Font::Big, WHITE, Align::Trail);
    }
    let mut lines: Vec<(Cow<'static, str>, Font, D2D1_COLOR_F)> = vec![(Cow::Borrowed(tog.label()), Font::Title, WHITE)];
    if ui.look.status {
        let detail = if tog == Tog::Focus && f.focus.running {
            Some(Cow::Owned(paint::fill_in(t("Fin à {}"), &[&f.end])))
        } else {
            status(tog, c, f)
        };
        lines.extend(detail.map(|d| (d, Font::Body, SUB)));
        if let Some(n) = c.state.networks.iter().find(|n| n.connected).filter(|_| tog == Tog::Wifi && c.on(tog) > 0.5) {
            lines.push((Cow::Owned(paint::fill_in(t("Signal {} %"), &[&n.signal.to_string()])), Font::Body, SUB));
        }
    }
    let mut y = r.bottom - 14.0 - 17.0 * lines.len() as f32 - 1.0;
    for (s, font, color) in lines {
        let h = if font == Font::Title { 18.0 } else { 17.0 };
        ui.text(rect(r.left + 14.0, y, w - 28.0, h), s, font, color, Align::Lead);
        y += h;
    }
}

fn slider(ui: &mut Ui, f: &Feed, kind: Kind, r: D2D_RECT_F, full: bool) {
    let w = r.right - r.left;
    let (label, v, d, ctl) = level(f, kind);
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, None);
    let lw = ui.width(label, Font::Title).min(w * 0.55).ceil();
    ui.text(rect(r.left + 12.0, r.top + 6.0, lw + 2.0, 26.0), label, Font::Title, WHITE, Align::Lead);
    ui.text(rect(r.left + 20.0 + lw, r.top + 6.0, 52.0, 26.0), paint::percent(v * 100.0), Font::Body, SUB, Align::Lead);
    if full && kind == Kind::Volume {
        let name = if f.device.is_empty() { t("Son") } else { f.device };
        let cw = (ui.width(name, Font::Body) + 34.0).min(w * 0.4).round();
        let chip = rect(r.right - 12.0 - cw, r.top + 5.0, cw, 28.0);
        ui.card(chip, 14.0, BUTTON, BUTTON, 0.0, Some(Ctl::Output));
        ui.text(rect(chip.left + 12.0, chip.top, cw - 30.0, 28.0), name.to_owned(), Font::Body, faded(WHITE, 0.88), Align::Lead);
        ui.icon(icon::RIGHT, chip.right - 20.0, chip.top + 7.0, 14.0, SUB);
    }
    if ui.look.thick {
        let track = rect(r.left + 12.0, r.top + 36.0, w - 24.0, 24.0);
        ui.track(track, v, true, false, ctl);
        ui.icon(d, track.left + 8.0, track.top + 5.0, 14.0, WHITE);
    } else {
        ui.track(rect(r.left + 12.0, r.top + 34.0, w - 24.0, 28.0), v, false, false, ctl);
    }
}

// The whole tile is the slider, filling from the bottom as on a phone.
fn tall(ui: &mut Ui, f: &Feed, kind: Kind, r: D2D_RECT_F) {
    let (_, v, d, ctl) = level(f, kind);
    let w = r.right - r.left;
    ui.track(r, v, true, true, ctl);
    ui.text(rect(r.left + 4.0, r.top + 10.0, w - 8.0, 18.0), paint::percent(v * 100.0), Font::Body, faded(WHITE, 0.9), Align::Center);
    ui.icon(d, r.left + ((w - 20.0) / 2.0).round(), r.bottom - 32.0, 20.0, WHITE);
}

fn media(ui: &mut Ui, f: &Feed, r: D2D_RECT_F) {
    let w = r.right - r.left;
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, None);
    ui.art(rect(r.left + 8.0, r.top + 8.0, 52.0, 52.0), 12.0, f.media.map(|_| Ctl::Player));
    let tw = w - 70.0 - if f.media.is_some() { 116.0 } else { 12.0 };
    let Some(n) = f.media else {
        ui.text(rect(r.left + 70.0, r.top, tw, r.bottom - r.top), t("Rien en lecture"), Font::Title, SUB, Align::Lead);
        return;
    };
    ui.text(rect(r.left + 70.0, r.top + 11.0, tw, 18.0), n.title.clone(), Font::Title, WHITE, Align::Lead);
    ui.text(rect(r.left + 70.0, r.top + 29.0, tw, 16.0), source(n), Font::Body, SUB, Align::Lead);
    progress(ui, f, rect(r.left + 70.0, r.top + 53.0, tw, 3.0));
    transport(ui, r.right - 112.0, r.top + 34.0, n.playing, 30.0, 36.0, None);
}

fn media_large(ui: &mut Ui, f: &Feed, r: D2D_RECT_F) {
    let w = r.right - r.left;
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, None);
    ui.art(rect(r.left + 12.0, r.top + 12.0, 56.0, 56.0), 12.0, f.media.map(|_| Ctl::Player));
    let tw = w - 88.0;
    let Some(n) = f.media else {
        ui.wrap(rect(r.left + 78.0, r.top + 12.0, tw, 56.0), t("Rien en lecture"), Font::Title, SUB, Align::Lead);
        return;
    };
    ui.text(rect(r.left + 78.0, r.top + 20.0, tw, 18.0), n.title.clone(), Font::Title, WHITE, Align::Lead);
    ui.text(rect(r.left + 78.0, r.top + 39.0, tw, 16.0), source(n), Font::Body, SUB, Align::Lead);
    progress(ui, f, rect(r.left + 12.0, r.top + 82.0, w - 24.0, 3.0));
    transport(ui, r.left + ((w - 106.0) / 2.0).round(), r.bottom - 30.0, n.playing, 32.0, 38.0, None);
}

fn progress(ui: &mut Ui, f: &Feed, bar: D2D_RECT_F) {
    ui.card(bar, 1.5, faded(WHITE, 0.14), NONE, 0.0, None);
    let w = ((bar.right - bar.left) * f.progress.clamp(0.0, 1.0)).round();
    ui.card(rect(bar.left, bar.top, w, bar.bottom - bar.top), 1.5, NONE, NONE, 1.0, None);
}

// Previous, play or pause, next: the middle one a solid disc.
pub(super) fn transport(ui: &mut Ui, x: f32, cy: f32, playing: bool, small: f32, big: f32, ink: Option<D2D1_COLOR_F>) {
    let glyph = (small * 0.47).round();
    let top = |size: f32| (cy - size / 2.0).round();
    ui.card(rect(x, top(small), small, small), small / 2.0, NONE, NONE, 0.0, Some(Ctl::Prev));
    ui.solid(icon::PREV, x + ((small - glyph) / 2.0).round(), top(glyph), glyph, faded(WHITE, 0.9));
    let px = x + small + 2.0;
    let (fill, glow, dark) = match ink {
        Some(ink) => (NONE, 1.0, ink),
        None => (WHITE, 0.0, DARK),
    };
    ui.card(rect(px, top(big), big, big), big / 2.0, fill, NONE, glow, Some(Ctl::Play));
    let g = (big * 0.4).round();
    ui.solid(if playing { icon::PAUSE } else { icon::PLAY }, px + ((big - g) / 2.0).round(), top(g), g, dark);
    let nx = px + big + 2.0;
    ui.card(rect(nx, top(small), small, small), small / 2.0, NONE, NONE, 0.0, Some(Ctl::Next));
    ui.solid(icon::NEXT, nx + ((small - glyph) / 2.0).round(), top(glyph), glyph, faded(WHITE, 0.9));
}

pub(super) fn source(n: &NowPlaying) -> String {
    let app = match n.player {
        Player::Spotify => "Spotify",
        Player::YouTube => "YouTube",
    };
    if n.artist.is_empty() { app.to_owned() } else { format!("{} · {app}", n.artist) }
}

fn tray(ui: &mut Ui, f: &Feed, r: D2D_RECT_F, full: bool) {
    let h = r.bottom - r.top;
    ui.card(r, RADIUS, ISLAND, ISLAND_LINE, 0.0, None);
    let row = |x: f32| rect(x, r.top + ((h - 36.0) / 2.0).round(), r.right - 10.0 - x, 36.0);
    if full {
        ui.text(rect(r.left + 14.0, r.top, 130.0, h), t("En arrière-plan"), Font::Body, SUB, Align::Lead);
        tray_icons(ui, f, row(r.left + 146.0), 36.0, false);
    } else {
        tray_icons(ui, f, row(r.left + 10.0), 36.0, false);
    }
}

pub(super) fn foot_button(foot: Foot) -> (Ctl, &'static str) {
    match foot {
        Foot::Tasks => (Ctl::Argus, icon::ACTIVITY),
        Foot::Settings => (Ctl::Settings, icon::GEAR),
        Foot::Lock => (Ctl::Lock, icon::LOCK),
        _ => (Ctl::Power, icon::POWER),
    }
}

// The battery at the left, the buttons at the right in the chosen order. `button`: size, radius and fill.
pub(super) fn footer(ui: &mut Ui, c: &Center, f: &Feed, x0: f32, x1: f32, y: f32, button: (f32, f32, D2D1_COLOR_F)) {
    let (size, radius, fill) = button;
    if c.footer.contains(&Foot::Battery)
        && let Some((pct, left)) = battery_text(f)
    {
        let pw = ui.width(&pct, Font::Title).ceil();
        let lw = ui.width(&left, Font::Body).ceil().min(x1 - x0 - 200.0).max(0.0);
        let r = rect(x0, y, 30.0 + pw + 8.0 + lw, size);
        ui.item(Foot::Battery.key(), r, 8.0, |ui| {
            ui.icon(icon::BATTERY, x0 + 2.0, y + ((size - 22.0) / 2.0).round(), 22.0, WHITE);
            ui.text(rect(x0 + 30.0, y, pw + 2.0, size), pct, Font::Title, WHITE, Align::Lead);
            ui.text(rect(x0 + 38.0 + pw, y, lw, size), left, Font::Body, SUB, Align::Lead);
        });
    }
    let buttons: Vec<Foot> = c.footer.iter().copied().filter(|&f| f != Foot::Battery).collect();
    let mut x = x1 - buttons.len() as f32 * (size + 4.0) + 4.0;
    let mut power = None;
    for foot in buttons {
        let (ctl, d) = foot_button(foot);
        let r = rect(x, y, size, size);
        let glow = if ctl == Ctl::Power { c.power.get() * 0.5 } else { 0.0 };
        ui.item(foot.key(), r, radius, |ui| {
            ui.card(r, radius, fill, NONE, glow, Some(ctl));
            let s = 16.0;
            ui.icon(d, x + ((size - s) / 2.0).round(), y + ((size - s) / 2.0).round(), s, faded(WHITE, 0.92));
        });
        if ctl == Ctl::Power {
            power = Some(r);
        }
        x += size + 4.0;
    }
    if let Some(p) = power {
        power_card(ui, c, p);
    }
}
