//! Fluent: toggles as pills in three columns, the other items as full rows, in the chosen order; a footer band.

use super::build::*;
use super::parts::{self, level, source, transport};
use super::*;

const W: f32 = 456.0;
const P: f32 = 14.0;
const GAP: f32 = 8.0;
const TILE_H: f32 = 84.0;
const FOOT: f32 = 60.0;
const PILL: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.07);
const PILL_LINE: D2D1_COLOR_F = rgba(1.0, 1.0, 1.0, 0.09);

pub(super) fn fluent(ui: &mut Ui, c: &Center, f: &Feed) -> (f32, f32) {
    let k = c.page.get();
    let (dx, alpha) = (ui.dx, ui.alpha);
    (ui.dx, ui.alpha) = (dx - k * 40.0, alpha * (1.0 - k));
    let bottom = main(ui, c, f);
    (ui.dx, ui.alpha) = (dx, alpha);
    if k > 0.001 {
        (ui.dx, ui.alpha) = (dx + (1.0 - k) * W, alpha * k.min(1.0));
        wifi_page(ui, c, rect(P, P, W - 2.0 * P, (bottom - 12.0 - P).max(220.0)));
        (ui.dx, ui.alpha) = (dx, alpha);
    }
    if c.footer.is_empty() {
        return (W, bottom);
    }
    ui.next();
    ui.card(rect(0.0, bottom, W, FOOT + 40.0), 0.0, SHADE, NONE, 0.0, None);
    ui.line(0.0, bottom, W);
    parts::footer(ui, c, f, 18.0, W - 12.0, bottom + (FOOT - 34.0) / 2.0, (34.0, 11.0, NONE));
    (W, bottom + FOOT)
}

// Returns where the footer starts.
fn main(ui: &mut Ui, c: &Center, f: &Feed) -> f32 {
    let iw = W - 2.0 * P;
    let tw = ((iw - 2.0 * GAP) / 3.0).floor();
    let (mut y, mut col) = (P, 0);
    let close = |y: &mut f32, col: &mut usize| {
        if *col > 0 {
            (*y, *col) = (*y + TILE_H + 12.0, 0);
        }
    };
    for e in c.entries.iter().copied().filter(|e| e.kind != Kind::Bright || f.brightness.is_some()) {
        if let Kind::Toggle(tog) = e.kind {
            let r = rect(P + col as f32 * (tw + GAP), y, if col == 2 { iw - 2.0 * (tw + GAP) } else { tw }, TILE_H);
            ui.item(tog.key(), r, 18.0, |ui| pill(ui, c, f, tog, r));
            col += 1;
            if col == 3 {
                (y, col) = (y + TILE_H + GAP, 0);
                ui.next();
            }
            continue;
        }
        close(&mut y, &mut col);
        let h = match e.kind {
            Kind::Media => 68.0,
            Kind::Tray => 46.0,
            _ => 40.0,
        };
        let r = rect(P, y, iw, h);
        ui.item(e.kind.key(), r, 14.0, |ui| match e.kind {
            Kind::Media => media(ui, f, r),
            Kind::Tray => tray(ui, f, r),
            kind => slider(ui, f, kind, r),
        });
        y += h + 12.0;
        ui.next();
    }
    close(&mut y, &mut col);
    y - 12.0 + P
}

fn pill(ui: &mut Ui, c: &Center, f: &Feed, tog: Tog, r: D2D_RECT_F) {
    let (on, w) = (c.on(tog), r.right - r.left);
    let (glow, white, ink) = ui.tone(on);
    let lit = glow.max(white);
    ui.card(r, 18.0, mix(PILL, WHITE, white), mix(PILL_LINE, rgba(1.0, 1.0, 1.0, 0.24), lit), glow, Some(Ctl::Toggle(tog)));
    ui.icon(tog.icon(), r.left + 12.0, r.top + 14.0, 20.0, ink);
    if tog.more() {
        let b = rect(r.right - 38.0, r.top + 10.0, 28.0, 28.0);
        ui.card(b, 14.0, mix(rgba(1.0, 1.0, 1.0, 0.08), rgba(0.03, 0.07, 0.12, 0.13), lit), NONE, 0.0, Some(Ctl::More(tog)));
        ui.icon(icon::RIGHT, b.left + 7.0, b.top + 7.0, 14.0, ink);
    }
    let detail = if ui.look.status { status(tog, c, f) } else { None };
    match detail {
        Some(s) => {
            let name = tog.name(ui, Font::Title, w - 22.0);
            ui.text(rect(r.left + 12.0, r.bottom - 42.0, w - 22.0, 17.0), name, Font::Title, ink, Align::Lead);
            ui.text(rect(r.left + 12.0, r.bottom - 25.0, w - 22.0, 16.0), s, Font::Body, faded(ink, 0.7), Align::Lead);
        }
        None => ui.wrap(rect(r.left + 12.0, r.bottom - 44.0, w - 22.0, 34.0), tog.label(), Font::Title, ink, Align::Lead),
    }
}

fn slider(ui: &mut Ui, f: &Feed, kind: Kind, r: D2D_RECT_F) {
    let (label, v, d, ctl) = level(f, kind);
    let (x, y, w) = (r.left, r.top, r.right - r.left);
    ui.card(rect(x, y + 2.0, 36.0, 36.0), 12.0, rgba(1.0, 1.0, 1.0, 0.06), NONE, 0.0, None);
    ui.icon(d, x + 9.0, y + 11.0, 18.0, faded(WHITE, 0.92));
    let (cx, cw) = (x + 48.0, w - 48.0);
    let lw = ui.width(label, Font::Title).min(cw * 0.5).ceil();
    ui.text(rect(cx, y, lw + 2.0, 18.0), label, Font::Title, faded(WHITE, 0.92), Align::Lead);
    ui.text(rect(cx + lw + 8.0, y, 60.0, 18.0), paint::percent(v * 100.0), Font::Body, SUB, Align::Lead);
    if kind == Kind::Volume {
        let name = if f.device.is_empty() { t("Son") } else { f.device };
        let chw = (ui.width(name, Font::Body) + 30.0).min(cw * 0.45).round();
        let chip = rect(cx + cw - chw, y - 5.0, chw, 28.0);
        ui.card(chip, 14.0, NONE, NONE, 0.0, Some(Ctl::Output));
        ui.text(rect(chip.left + 8.0, chip.top, chw - 26.0, 28.0), name.to_owned(), Font::Body, faded(WHITE, 0.8), Align::Trail);
        ui.icon(icon::RIGHT, chip.right - 18.0, chip.top + 7.0, 14.0, SUB);
    }
    let track = if ui.look.thick { rect(cx, y + 21.0, cw - 4.0, 18.0) } else { rect(cx, y + 18.0, cw - 4.0, 22.0) };
    ui.track(track, v, ui.look.thick, false, ctl);
}

fn media(ui: &mut Ui, f: &Feed, r: D2D_RECT_F) {
    let w = r.right - r.left;
    ui.card(r, 16.0, PILL, PILL_LINE, 0.0, None);
    ui.art(rect(r.left + 12.0, r.top + 12.0, 44.0, 44.0), 11.0, f.media.map(|_| Ctl::Player));
    let Some(n) = f.media else {
        ui.text(rect(r.left + 68.0, r.top, w - 80.0, 68.0), t("Rien en lecture"), Font::Title, SUB, Align::Lead);
        return;
    };
    let tw = w - 68.0 - 128.0;
    ui.text(rect(r.left + 68.0, r.top + 13.0, tw, 19.0), n.title.clone(), Font::Title, WHITE, Align::Lead);
    ui.text(rect(r.left + 68.0, r.top + 32.0, tw, 16.0), source(n), Font::Body, SUB, Align::Lead);
    let bar = rect(r.left + 68.0, r.bottom - 12.0, tw, 3.0);
    ui.card(bar, 1.5, faded(WHITE, 0.13), NONE, 0.0, None);
    ui.card(rect(bar.left, bar.top, (tw * f.progress.clamp(0.0, 1.0)).round(), 3.0), 1.5, NONE, NONE, 1.0, None);
    transport(ui, r.right - 118.0, r.top + 34.0, n.playing, 32.0, 38.0, Some(f.ink));
}

fn tray(ui: &mut Ui, f: &Feed, r: D2D_RECT_F) {
    let iw = r.right - r.left;
    ui.card(r, 14.0, rgba(1.0, 1.0, 1.0, 0.05), rgba(1.0, 1.0, 1.0, 0.07), 0.0, None);
    ui.text(rect(r.left + 14.0, r.top, 120.0, 46.0), t("En arrière-plan"), Font::Body, SUB, Align::Lead);
    tray_icons(ui, f, rect(r.left + 136.0, r.top + 6.0, iw - 144.0, 34.0), 34.0, false);
}
