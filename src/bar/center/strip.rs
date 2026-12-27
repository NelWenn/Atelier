//! Strip: a band unfolding along the bar, one column per section; a section's header opens more of it in place.

use super::build::*;
use super::parts::{foot_button, level, source, transport};
use super::*;

const H: f32 = 312.0;
const P: f32 = 10.0;
const G: f32 = 8.0;
const HEAD: f32 = 52.0;
const SIDE_W: f32 = 300.0;
const CARD: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.06);
const CARD_LINE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.08);

// Connexion, sound and screen, focus, background apps, system: natural width, what opening adds, height beside a vertical bar.
const NATURAL: [f32; 5] = [200.0, 230.0, 176.0, 166.0, 212.0];
const MORE: [f32; 5] = [180.0, 160.0, 0.0, 0.0, 150.0];
const TALL: [f32; 5] = [240.0, 290.0, 226.0, 124.0, 282.0];
const TITLES: [&str; 5] = ["Connexion", "Son et image", "Concentration", "Arrière-plan", "Système"];
const ICONS: [&str; 5] = [icon::GLOBE, icon::SPEAKER, icon::FOCUS, icon::UP, icon::LAPTOP];

// Which section shows an item.
fn section_of(kind: Kind) -> usize {
    match kind {
        Kind::Toggle(Tog::Wifi | Tog::Bluetooth | Tog::Airplane | Tog::Hotspot) => 0,
        Kind::Bright | Kind::Volume | Kind::Media | Kind::Toggle(Tog::Night | Tog::Cast) => 1,
        Kind::Toggle(Tog::Focus) => 2,
        Kind::Tray => 3,
        Kind::Toggle(Tog::Energy | Tog::Access | Tog::Edit) => 4,
    }
}

fn sections(c: &Center) -> Vec<usize> {
    (0..5).filter(|&s| c.entries.iter().any(|e| section_of(e.kind) == s) || (s == 4 && !c.footer.is_empty())).collect()
}

pub(super) fn strip(ui: &mut Ui, c: &Center, f: &Feed) -> (f32, f32) {
    let secs = sections(c);
    let n = secs.len() as f32;
    if f.vertical {
        return beside(ui, c, f, &secs);
    }
    let natural: f32 = secs.iter().map(|&s| NATURAL[s]).sum();
    let widest = secs.iter().map(|&s| MORE[s]).fold(0.0, f32::max);
    let w = f.span.max(natural + widest + 2.0 * P + (n - 1.0) * G).min(f.room.0.max(natural));
    let grown: Vec<f32> = secs.iter().map(|&s| NATURAL[s] + MORE[s] * c.expand[s].get()).collect();
    let k = (w - 2.0 * P - (n - 1.0) * G) / grown.iter().sum::<f32>();
    let mut x = P;
    for (&s, g) in secs.iter().zip(&grown) {
        let r = rect(x, P, g * k, H - 2.0 * P);
        section(ui, c, f, s, r, NATURAL[s] * k, false);
        x += g * k + G;
        ui.next();
    }
    (w, H)
}

// Beside a vertical bar: the sections in columns as tall as the screen allows; opening swaps a section's content.
fn beside(ui: &mut Ui, c: &Center, f: &Feed, secs: &[usize]) -> (f32, f32) {
    let limit = f.room.1.max(TALL.iter().fold(0.0, |a: f32, &b| a.max(b)) + 2.0 * P);
    let mut columns: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = P;
    for &s in secs {
        if used + TALL[s] + P > limit && columns.last().is_some_and(|col| !col.is_empty()) {
            columns.push(Vec::new());
            used = P;
        }
        used += TALL[s] + G;
        if let Some(col) = columns.last_mut() {
            col.push(s);
        }
    }
    let h = columns.iter().map(|col| P + col.iter().map(|&s| TALL[s] + G).sum::<f32>() - G + P).fold(0.0, f32::max);
    for (i, col) in columns.iter().enumerate() {
        let mut y = P;
        for &s in col {
            section(ui, c, f, s, rect(P + i as f32 * (SIDE_W + G), y, SIDE_W, TALL[s]), SIDE_W, true);
            y += TALL[s] + G;
            ui.next();
        }
    }
    (2.0 * P + columns.len() as f32 * (SIDE_W + G) - G, h)
}

fn section(ui: &mut Ui, c: &Center, f: &Feed, s: usize, r: D2D_RECT_F, main_w: f32, stacked: bool) {
    let e = c.expand[s].get();
    let w = r.right - r.left;
    ui.card(r, 18.0, mix(rgba(1.0, 1.0, 1.0, 0.045), CARD, e), mix(CARD_LINE, rgba(0.51, 0.69, 1.0, 0.3), e), 0.0, None);
    if e > 0.01 {
        ui.card(rect(r.left + 18.0, r.top - 1.0, w - 36.0, 2.0), 1.0, NONE, NONE, e, None);
    }
    let opens = MORE[s] > 0.0;
    if opens {
        ui.hit(rect(r.left, r.top, w, HEAD - 6.0), Ctl::Head(s as u8));
    }
    ui.icon(ICONS[s], r.left + 12.0, r.top + 18.0, 16.0, faded(WHITE, 0.72));
    ui.text(rect(r.left + 35.0, r.top + 12.0, w - 85.0, 28.0), t(TITLES[s]), Font::Title, WHITE, Align::Lead);
    if opens {
        let b = rect(r.right - 40.0, r.top + 12.0, 28.0, 28.0);
        ui.card(b, 9.0, CARD, CARD_LINE, e, None);
        ui.icon(if e > 0.5 { icon::LEFT } else { icon::RIGHT }, b.left + 7.0, b.top + 7.0, 14.0, mix(faded(WHITE, 0.72), f.ink, e));
    }
    let body = rect(r.left + 12.0, r.top + HEAD, main_w - 24.0, r.bottom - r.top - HEAD - 12.0);
    ui.clip(Some(r));
    let alpha = ui.alpha;
    if stacked {
        ui.alpha = alpha * (1.0 - e);
    }
    body_of(ui, c, f, s, body);
    if opens && e > 0.01 {
        let extra = if stacked { body } else { rect(r.left + main_w, body.top, w - main_w - 12.0, body.bottom - body.top) };
        ui.alpha = alpha * e;
        match s {
            0 => networks(ui, c, extra),
            1 => outputs(ui, f, extra),
            _ => power(ui, extra),
        }
    }
    ui.alpha = alpha;
    ui.clip(None);
}

// A section's items in the chosen order: rows, small tiles two by two, sliders, the player, the rest.
fn body_of(ui: &mut Ui, c: &Center, f: &Feed, s: usize, r: D2D_RECT_F) {
    let w = r.right - r.left;
    let mut y = r.top;
    if s == 4 {
        y = battery(ui, c, f, r);
    }
    let shown = c.entries.iter().copied().filter(|e| section_of(e.kind) == s && (e.kind != Kind::Bright || f.brightness.is_some()));
    // Small tiles share one row, where the first of them comes.
    let mut minis: Vec<Tog> = shown
        .clone()
        .filter_map(|e| match e.kind {
            Kind::Toggle(Tog::Focus | Tog::Wifi | Tog::Bluetooth | Tog::Edit) => None,
            Kind::Toggle(tog) => Some(tog),
            _ => None,
        })
        .collect();
    for e in shown {
        match e.kind {
            Kind::Toggle(Tog::Focus) => {
                let area = rect(r.left, y, w, r.bottom - y);
                ui.item(Tog::Focus.key(), area, 13.0, |ui| focus(ui, f, area));
                y = r.bottom;
            }
            Kind::Toggle(tog @ (Tog::Wifi | Tog::Bluetooth)) => {
                let row = rect(r.left, y, w, 46.0);
                ui.item(tog.key(), row, 13.0, |ui| wide(ui, c, f, tog, row));
                y += 52.0;
            }
            Kind::Toggle(Tog::Edit) => {
                let row = rect(r.left, y, w, 32.0);
                ui.item(Tog::Edit.key(), row, 10.0, |ui| edit(ui, row));
                y += 38.0;
            }
            Kind::Toggle(_) if minis.is_empty() => {}
            Kind::Toggle(_) => {
                let mw = ((w - (minis.len() as f32 - 1.0) * G) / minis.len() as f32).floor();
                for (i, tog) in minis.drain(..).enumerate() {
                    let tile = rect(r.left + i as f32 * (mw + G), y, mw, 72.0);
                    ui.item(tog.key(), tile, 13.0, |ui| mini(ui, c, tog, tile));
                }
                y += 78.0;
            }
            Kind::Bright | Kind::Volume => {
                let row = rect(r.left, y, w, 44.0);
                ui.item(e.kind.key(), row, 10.0, |ui| slim(ui, f, e.kind, row));
                y += 48.0;
            }
            Kind::Media => {
                let row = rect(r.left, y, w, 46.0);
                ui.item(Kind::Media.key(), row, 14.0, |ui| player(ui, f, row));
                y += 52.0;
            }
            Kind::Tray => {
                let area = rect(r.left, y, w, r.bottom - y);
                ui.item(Kind::Tray.key(), area, 13.0, |ui| tray_icons(ui, f, area, 40.0, true));
                y = r.bottom;
            }
        }
    }
    if s == 4 {
        buttons(ui, c, r, y);
    }
}

fn wide(ui: &mut Ui, c: &Center, f: &Feed, tog: Tog, r: D2D_RECT_F) {
    let on = c.on(tog);
    ui.card(r, 13.0, CARD, mix(CARD_LINE, rgba(0.49, 0.73, 1.0, 0.32), on), on * 0.22, Some(Ctl::Toggle(tog)));
    ui.bubble(r.left + 8.0, r.top + 9.0, 28.0, tog.icon(), on, None);
    let tw = r.right - r.left - 54.0;
    match status(tog, c, f).filter(|_| ui.look.status) {
        Some(s) => {
            ui.text(rect(r.left + 46.0, r.top + 6.0, tw, 17.0), tog.label(), Font::Title, WHITE, Align::Lead);
            ui.text(rect(r.left + 46.0, r.top + 23.0, tw, 16.0), s, Font::Body, SUB, Align::Lead);
        }
        None => ui.text(rect(r.left + 46.0, r.top, tw, 46.0), tog.label(), Font::Title, WHITE, Align::Lead),
    }
}

fn mini(ui: &mut Ui, c: &Center, tog: Tog, r: D2D_RECT_F) {
    let (on, w) = (c.on(tog), r.right - r.left);
    ui.card(r, 13.0, CARD, CARD_LINE, on * 0.22, Some(Ctl::Toggle(tog)));
    if ui.look.labels {
        ui.bubble(r.left + 8.0, r.top + 8.0, 24.0, tog.icon(), on, None);
        ui.wrap(rect(r.left + 8.0, r.top + 36.0, w - 14.0, 32.0), tog.label(), Font::Body, faded(WHITE, 0.9), Align::Lead);
    } else {
        ui.bubble(r.left + ((w - 32.0) / 2.0).round(), r.top + 20.0, 32.0, tog.icon(), on, None);
    }
}

fn edit(ui: &mut Ui, e: D2D_RECT_F) {
    let w = e.right - e.left;
    ui.card(e, 10.0, rgba(1.0, 1.0, 1.0, 0.04), rgba(1.0, 1.0, 1.0, 0.18), 0.0, Some(Ctl::Toggle(Tog::Edit)));
    ui.icon(icon::PENCIL, e.left + 10.0, e.top + 9.0, 14.0, faded(WHITE, 0.86));
    ui.text(rect(e.left + 32.0, e.top, w - 56.0, 32.0), Tog::Edit.label(), Font::Body, faded(WHITE, 0.86), Align::Lead);
    ui.icon(icon::RIGHT, e.right - 22.0, e.top + 10.0, 12.0, DIM);
}

fn networks(ui: &mut Ui, c: &Center, r: D2D_RECT_F) {
    let w = r.right - r.left;
    let caption = if c.state.scanning { "Recherche des réseaux…" } else { "Réseaux" };
    ui.text(rect(r.left + 4.0, r.top, w - 34.0, 20.0), t(caption), Font::Body, SUB, Align::Lead);
    ui.chevron(r.right - 28.0, r.top - 4.0, icon::RESTART, SUB, Some(Ctl::Rescan));
    let mut y = r.top + 24.0;
    for (i, n) in c.state.networks.iter().enumerate() {
        if y + 30.0 > r.bottom - 30.0 {
            break;
        }
        let row = rect(r.left, y, w, 30.0);
        ui.card(row, 9.0, NONE, NONE, if n.connected { 0.2 } else { 0.0 }, Some(Ctl::Net(i as u8)));
        ui.icon(icon::WIFI, row.left + 7.0, y + 7.0, 15.0, faded(WHITE, 0.45 + 0.55 * n.signal as f32 / 100.0));
        ui.text(rect(row.left + 30.0, y, w - 54.0, 30.0), n.ssid.clone(), Font::Body, WHITE, Align::Lead);
        let mark = if n.connected { icon::CHECK } else { icon::PADLOCK };
        if n.connected || n.secure {
            ui.icon(mark, row.right - 22.0, y + 8.0, 14.0, if n.connected { WHITE } else { DIM });
        }
        y += 32.0;
    }
    let more = rect(r.left, r.bottom - 28.0, w, 28.0);
    ui.card(more, 9.0, NONE, NONE, 0.0, Some(Ctl::WifiSettings));
    ui.text(rect(more.left + 6.0, more.top, w - 30.0, 28.0), t("Plus de paramètres Wi-Fi"), Font::Body, faded(WHITE, 0.75), Align::Lead);
    ui.icon(icon::RIGHT, more.right - 20.0, more.top + 7.0, 14.0, SUB);
}

fn player(ui: &mut Ui, f: &Feed, m: D2D_RECT_F) {
    let w = m.right - m.left;
    ui.card(m, 14.0, CARD, CARD_LINE, 0.0, None);
    ui.art(rect(m.left + 7.0, m.top + 6.0, 34.0, 34.0), 9.0, f.media.map(|_| Ctl::Player));
    let Some(n) = f.media else {
        ui.text(rect(m.left + 48.0, m.top, w - 56.0, 46.0), t("Rien en lecture"), Font::Body, SUB, Align::Lead);
        return;
    };
    let tw = w - 48.0 - 104.0;
    ui.text(rect(m.left + 48.0, m.top + 5.0, tw, 18.0), n.title.clone(), Font::Title, WHITE, Align::Lead);
    ui.text(rect(m.left + 48.0, m.top + 23.0, tw, 16.0), source(n), Font::Body, SUB, Align::Lead);
    ui.card(rect(m.left, m.bottom - 2.0, (w * f.progress.clamp(0.0, 1.0)).round(), 2.0), 1.0, NONE, NONE, 1.0, None);
    transport(ui, m.right - 100.0, m.top + 23.0, n.playing, 30.0, 32.0, None);
}

fn slim(ui: &mut Ui, f: &Feed, kind: Kind, r: D2D_RECT_F) {
    let (label, v, d, ctl) = level(f, kind);
    let w = r.right - r.left;
    ui.icon(d, r.left, r.top + 1.0, 14.0, faded(WHITE, 0.72));
    ui.text(rect(r.left + 20.0, r.top, w - 70.0, 16.0), label, Font::Body, faded(WHITE, 0.8), Align::Lead);
    ui.text(rect(r.right - 50.0, r.top, 50.0, 16.0), paint::percent(v * 100.0), Font::Body, SUB, Align::Trail);
    let track = if ui.look.thick { rect(r.left, r.top + 21.0, w, 20.0) } else { rect(r.left, r.top + 16.0, w, 28.0) };
    ui.track(track, v, ui.look.thick, false, ctl);
}

fn outputs(ui: &mut Ui, f: &Feed, r: D2D_RECT_F) {
    let w = r.right - r.left;
    ui.card(r, 14.0, rgba(0.02, 0.03, 0.06, 0.3), rgba(1.0, 1.0, 1.0, 0.07), 0.0, None);
    ui.text(rect(r.left + 12.0, r.top + 6.0, w - 24.0, 20.0), t("Sortie audio"), Font::Body, SUB, Align::Lead);
    let cur = rect(r.left + 6.0, r.top + 30.0, w - 12.0, 30.0);
    let name = if f.device.is_empty() { t("Son") } else { f.device };
    ui.card(cur, 9.0, NONE, rgba(0.49, 0.73, 1.0, 0.3), 0.22, Some(Ctl::Output));
    ui.icon(icon::SPEAKER, cur.left + 7.0, cur.top + 7.0, 15.0, WHITE);
    ui.text(rect(cur.left + 30.0, cur.top, w - 66.0, 30.0), name.to_owned(), Font::Body, WHITE, Align::Lead);
    ui.icon(icon::CHECK, cur.right - 22.0, cur.top + 8.0, 14.0, WHITE);
    let rows = [(Ctl::Mixer, icon::MIXER, "Mélangeur de volume"), (Ctl::Sound, icon::GEAR, "Paramètres du son")];
    for (i, (ctl, d, label)) in rows.into_iter().enumerate() {
        let row = rect(r.left + 6.0, r.bottom - 6.0 - (2 - i) as f32 * 32.0, w - 12.0, 30.0);
        ui.card(row, 9.0, NONE, NONE, 0.0, Some(ctl));
        ui.icon(d, row.left + 7.0, row.top + 7.0, 15.0, faded(WHITE, 0.72));
        ui.text(rect(row.left + 30.0, row.top, w - 48.0, 30.0), t(label), Font::Body, faded(WHITE, 0.8), Align::Lead);
    }
}

fn focus(ui: &mut Ui, f: &Feed, r: D2D_RECT_F) {
    let (cx, w) = ((r.left + r.right) / 2.0, r.right - r.left);
    let p = f.focus;
    let cy = r.top + 48.0;
    ui.ring(cx, cy, 44.0, 6.0, if p.total > 0.0 { p.left / p.total } else { 0.0 });
    ui.text(rect(cx - 44.0, cy - 16.0, 88.0, 24.0), clock(p.left), Font::Big, WHITE, Align::Center);
    let state = if p.running { "restantes" } else { "en pause" };
    ui.text(rect(cx - 44.0, cy + 8.0, 88.0, 16.0), t(state), Font::Body, SUB, Align::Center);
    let round = (p.done + 1).min(p.rounds).to_string();
    let note = match p.phase {
        Phase::Work => paint::fill_in(t("Séance {} sur {}"), &[&round, &p.rounds.to_string()]),
        _ => t("Pause").to_owned(),
    };
    ui.text(rect(r.left, r.top + 104.0, w, 16.0), note, Font::Body, faded(WHITE, 0.66), Align::Center);
    let by = r.top + 130.0;
    let bw = (w - 8.0) / 2.0;
    let go = if p.running { "Pause" } else { "Reprendre" };
    for (i, (ctl, label)) in [(Ctl::Pause, go), (Ctl::Extend, "+5 min")].into_iter().enumerate() {
        let b = rect(r.left + i as f32 * (bw + 8.0), by, bw, 32.0);
        ui.card(b, 10.0, BUTTON, rgba(1.0, 1.0, 1.0, 0.09), 0.0, Some(ctl));
        ui.text(b, t(label), Font::Body, WHITE, Align::Center);
    }
}

// The footer's battery, atop the system section; returns where the items start.
fn battery(ui: &mut Ui, c: &Center, f: &Feed, r: D2D_RECT_F) -> f32 {
    let w = r.right - r.left;
    let (Some(b), Some((pct, left)), true) = (f.battery, battery_text(f), c.footer.contains(&Foot::Battery)) else { return r.top };
    let card = rect(r.left, r.top, w, 56.0);
    ui.item(Foot::Battery.key(), card, 13.0, |ui| {
        ui.card(card, 13.0, rgba(1.0, 1.0, 1.0, 0.05), rgba(1.0, 1.0, 1.0, 0.07), 0.0, None);
        ui.ring(card.left + 28.0, card.top + 28.0, 17.0, 4.0, b.percent as f32 / 100.0);
        ui.icon(icon::BATTERY, card.left + 20.0, card.top + 20.0, 16.0, WHITE);
        ui.text(rect(card.left + 56.0, card.top + 7.0, w - 64.0, 24.0), pct, Font::Big, WHITE, Align::Lead);
        ui.text(rect(card.left + 56.0, card.top + 31.0, w - 64.0, 16.0), left, Font::Body, SUB, Align::Lead);
    });
    r.top + 62.0
}

// The footer's buttons, in the chosen order, under the system section's items.
fn buttons(ui: &mut Ui, c: &Center, r: D2D_RECT_F, y: f32) {
    let feet: Vec<Foot> = c.footer.iter().copied().filter(|&f| f != Foot::Battery).collect();
    if feet.is_empty() {
        return;
    }
    let n = feet.len() as f32;
    let bw = ((r.right - r.left - (n - 1.0) * 6.0) / n).floor();
    for (i, foot) in feet.into_iter().enumerate() {
        let (ctl, d) = foot_button(foot);
        let b = rect(r.left + i as f32 * (bw + 6.0), y.min(r.bottom - 36.0), bw, 36.0);
        let glow = if ctl == Ctl::Power { c.expand[4].get() * 0.3 } else { 0.0 };
        ui.item(foot.key(), b, 10.0, |ui| {
            ui.card(b, 10.0, CARD, CARD_LINE, glow, Some(ctl));
            ui.icon(d, b.left + ((bw - 18.0) / 2.0).round(), b.top + 9.0, 18.0, if ctl == Ctl::Power { RED } else { faded(WHITE, 0.88) });
        });
    }
}

fn power(ui: &mut Ui, r: D2D_RECT_F) {
    let rows = [
        (Ctl::Sleep, icon::MOON, "Mettre en veille", WHITE),
        (Ctl::Restart, icon::RESTART, "Redémarrer", WHITE),
        (Ctl::ShutDown, icon::POWER, "Arrêter", RED),
    ];
    for (i, (ctl, d, label, color)) in rows.into_iter().enumerate() {
        let row = rect(r.left, r.top + i as f32 * 40.0, r.right - r.left, 36.0);
        ui.card(row, 10.0, CARD, CARD_LINE, 0.0, Some(ctl));
        ui.icon(d, row.left + 10.0, row.top + 9.0, 18.0, color);
        ui.text(rect(row.left + 38.0, row.top, row.right - row.left - 44.0, 36.0), t(label), Font::Body, color, Align::Lead);
    }
}
