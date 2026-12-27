//! "Pages": home, library and modules side by side, one at a time.

use super::ui::Ui;
use super::*;
use crate::bar::center::{SUB, WHITE};

const X: f32 = 24.0;
const W: f32 = 592.0;
const TOP: f32 = 90.0;
const H: f32 = 392.0;

// How many pages: the modules' one goes when none is on.
pub(super) fn count(show: Show) -> usize {
    if show.list().is_empty() { 2 } else { 3 }
}

pub(super) fn draw(ui: &mut Ui) {
    ui.search(rect(X, 24.0, W, 46.0));
    ui.group = 1;
    if ui.s.query.is_empty() {
        ui.clip(rect(1.0, TOP - 6.0, 638.0, H + 12.0));
        for i in 0..count(ui.s.look.show) {
            let off = i as f32 - ui.s.tab_at.get();
            if off.abs() < 0.995 {
                ui.shift.0 = off * 638.0;
                match i {
                    0 => home(ui),
                    1 => ui.arriving(library),
                    _ => modules(ui),
                }
                ui.shift.0 = 0.0;
            }
        }
        ui.unclip();
    } else {
        ui.results(rect(X - 8.0, TOP, W + 16.0, H));
    }
    ui.group = 2;
    const CY: f32 = 529.0;
    ui.account(X - 4.0, CY, 44.0, 0.0);
    ui.round(X + W - 18.0, CY, 44.0, icon::POWER, Ctl::Power);
    let n = count(ui.s.look.show);
    let w = n as f32 * 116.0 + 8.0;
    ui.segments(rect(320.0 - w / 2.0, CY - 23.0, w, 46.0), &["Accueil", "Bibliothèque", "Modules"][..n], ui.s.tab_at.get(), Ctl::Tab);
    ui.sheet();
}

fn home(ui: &mut Ui) {
    ui.pins(X, TOP);
    ui.dots(320.0, 422.0, true);
    let d = ui.d;
    if let Some(f) = d.recents.first().filter(|_| ui.s.look.show.recents) {
        let r = rect(X, 430.0, W, 52.0);
        ui.plate(r, None);
        ui.row(r, &f.path, &paint::fill_in(t("Reprendre {}"), &[&f.name]), 28.0, Some(modules::ago(f.when).into()), Ctl::File(0));
    }
}

fn library(ui: &mut Ui) {
    if ui.s.view != View::Home {
        return ui.inside(rect(X, TOP, W, H), ui.s.view, 5);
    }
    const GAP: f32 = 12.0;
    let (w, h) = ((W - 2.0 * GAP) / 3.0, (H - GAP) / 2.0);
    for (i, cat) in ui.d.cats().into_iter().enumerate() {
        let r = rect(X + (i % 3) as f32 * (w + GAP), TOP + (i / 3) as f32 * (h + GAP), w, h);
        ui.boxed(D2D_RECT_F { bottom: r.bottom - 46.0, ..r }, cat, 44.0);
        let apps = ui.d.of(cat).len();
        let many = paint::fill_in(t(if apps > 1 { "{} applications" } else { "{} application" }), &[&apps.to_string()]);
        ui.text(rect(r.left, r.bottom - 40.0, w, 18.0), cat.label(), Font::Title, WHITE, Align::Center);
        ui.text(rect(r.left, r.bottom - 22.0, w, 16.0), many, Font::Body, SUB, Align::Center);
    }
}

// Two by two; the last one alone takes the whole row.
fn modules(ui: &mut Ui) {
    use super::modules::Module;
    const GAP: f32 = 12.0;
    let list = ui.s.look.show.list();
    let (w, rows) = ((W - GAP) / 2.0, list.len().div_ceil(2) as f32);
    let h = (H - GAP * (rows - 1.0)) / rows;
    for (i, &m) in list.iter().enumerate() {
        let alone = i % 2 == 0 && i + 1 == list.len();
        let r = rect(X + (i % 2) as f32 * (w + GAP), TOP + (i / 2) as f32 * (h + GAP), if alone { W } else { w }, h);
        ui.plate(
            r,
            match m {
                Module::Agenda => Some(Ctl::Date),
                Module::Weather => Some(Ctl::Weather),
                _ => None,
            },
        );
        ui.full(m, r);
    }
}
