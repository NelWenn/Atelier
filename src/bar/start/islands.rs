//! "Îlots": separate slabs of glass, the apps, a strip under them, the modules beside.

use super::modules::Module;
use super::ui::Ui;
use super::*;
use crate::bar::center::{ISLAND, NONE, SUB, WHITE, faded, mix, rgba};
use crate::bar::popups::menu::DOC;

const GAP: f32 = 12.0;
const MAIN: (f32, f32) = (604.0, 500.0);
const HEIGHT: f32 = 576.0;
const SIDE: f32 = 252.0;
const DOWNLOAD: &str = "M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19.5h14";
const PICTURE: &str = "M4 5.5h16v13H4zM4 15l4.5-4.5 4 4 2.5-2.5 5 5M15.5 9h.01";

// The side column: the player only while something plays, the weather apart only without the calendar.
fn column(show: Show, playing: bool) -> Vec<(Module, f32)> {
    let mut list = show.list();
    list.retain(|m| match m {
        Module::Media => playing,
        Module::Weather => !show.agenda,
        _ => true,
    });
    let size = |m: Module| match m {
        Module::Agenda => (188.0, 300.0),
        Module::Media => (148.0, 148.0),
        Module::Weather => (128.0, 160.0),
        Module::Recents => (216.0, 330.0),
    };
    let mut extra = HEIGHT - GAP * list.len().saturating_sub(1) as f32 - list.iter().map(|m| size(*m).0).sum::<f32>();
    // Spare height goes to the files first, then upwards.
    let mut out: Vec<(Module, f32)> = Vec::new();
    for m in list.into_iter().rev() {
        let (least, most) = size(m);
        let more = extra.clamp(0.0, most - least);
        extra -= more;
        out.push((m, least + more));
    }
    out.reverse();
    out
}

pub(super) fn slabs(show: Show, playing: bool) -> Vec<D2D_RECT_F> {
    let mut out = vec![rect(0.0, 0.0, MAIN.0, MAIN.1), rect(0.0, MAIN.1 + GAP, MAIN.0, HEIGHT - MAIN.1 - GAP)];
    let mut y = 0.0;
    for (_, h) in column(show, playing) {
        out.push(rect(MAIN.0 + GAP, y, SIDE, h));
        y += h + GAP;
    }
    out
}

pub(super) fn draw(ui: &mut Ui) {
    ui.search(rect(23.0, 23.0, MAIN.0 - 46.0, 48.0));
    ui.group = 1;
    if ui.s.query.is_empty() {
        tabs(ui);
        // One tab fades out before the other comes in.
        let at = ui.s.tab_at.get();
        let tab = at.round();
        ui.alpha = 1.0 - 2.0 * (at - tab).abs();
        if tab == 0.0 {
            ui.pins(24.0, 138.0);
            ui.dots(MAIN.0 - 26.0, 108.0, false);
        } else {
            library(ui);
        }
        ui.alpha = 1.0;
    } else {
        ui.results(rect(16.0, 86.0, MAIN.0 - 32.0, 400.0));
    }
    foot(ui);
    let list = column(ui.s.look.show, ui.f.media.is_some());
    let corner = (ui.s.look.corner - 6.0).max(4.0);
    for (i, (m, _)) in list.into_iter().enumerate() {
        ui.group = 1 + i as u8;
        let r = ui.s.slabs[2 + i];
        let inner = rect(r.left + 6.0, r.top + 6.0, r.right - r.left - 12.0, r.bottom - r.top - 12.0);
        match m {
            Module::Agenda => ui.spot(inner, corner, Ctl::Date),
            Module::Weather => ui.spot(inner, corner, Ctl::Weather),
            _ => {}
        }
        ui.full(m, r);
    }
    ui.sheet();
}

fn tabs(ui: &mut Ui) {
    const Y: f32 = 90.0;
    let at = ui.s.tab_at.get().clamp(0.0, 1.0);
    let names = [t("Épinglées"), t("Bibliothèque")];
    let wide = names.map(|n| (ui.f.measure)(n, Font::Section));
    let left = [26.0, 26.0 + wide[0] + 30.0];
    for (i, name) in names.into_iter().enumerate() {
        ui.spot(rect(left[i] - 10.0, Y, wide[i] + 20.0, 34.0), 12.0, Ctl::Tab(i as u8));
        let on = 1.0 - (at - i as f32).abs();
        ui.text(rect(left[i], Y, wide[i] + 4.0, 32.0), name, Font::Section, mix(SUB, WHITE, on), Align::Lead);
    }
    let lerp = |v: [f32; 2]| v[0] + (v[1] - v[0]) * at;
    ui.accent(rect(lerp(left), Y + 35.0, lerp(wide), 3.0), 1.5, None);
}

fn library(ui: &mut Ui) {
    let mut x = 24.0;
    let mut chip = |ui: &mut Ui, name: &'static str, on: bool, ctl: Ctl| {
        let w = (ui.f.measure)(name, Font::Menu) + 24.0;
        let r = rect(x, 140.0, w, 32.0);
        ui.card(r, 16.0, if on { rgba(1.0, 1.0, 1.0, 0.18) } else { ISLAND }, NONE, Some(ctl));
        ui.text(r, name, Font::Menu, if on { WHITE } else { faded(WHITE, 0.75) }, Align::Center);
        x += w + 6.0;
    };
    let view = ui.s.view;
    chip(ui, t("Tout"), view == View::Home, Ctl::Back);
    for cat in ui.d.cats() {
        let i = Category::ALL.iter().position(|c| *c == cat).unwrap_or(0);
        chip(ui, cat.label(), view == View::Cat(cat), Ctl::Cat(i as u8));
    }
    let apps = match view {
        View::Cat(c) => ui.d.of(c),
        _ => (0..ui.d.apps.len()).collect(),
    };
    ui.arriving(|ui| ui.grid(rect(24.0, 182.0, MAIN.0 - 48.0, 306.0), &apps, 6, 92.0, 44.0));
}

fn foot(ui: &mut Ui) {
    const CY: f32 = MAIN.1 + GAP + 32.0;
    const FOLDERS: [(&str, &str); 3] = [("Documents", DOC), ("Téléchargements", DOWNLOAD), ("Images", PICTURE)];
    ui.account(12.0, CY, 42.0, 110.0);
    ui.round(MAIN.0 - 33.0, CY, 40.0, icon::POWER, Ctl::Power);
    let mut right = MAIN.0 - 66.0;
    for (i, (name, glyph)) in FOLDERS.into_iter().enumerate().rev() {
        let w = (ui.f.measure)(t(name), Font::Menu) + 48.0;
        right -= w;
        let r = rect(right, CY - 19.0, w, 38.0);
        ui.card(r, 19.0, ISLAND, NONE, Some(Ctl::Folder(i as u8)));
        ui.glyph(glyph, r.left + 22.0, CY, 17.0, SUB);
        ui.text(rect(r.left + 36.0, r.top, w - 40.0, 38.0), t(name), Font::Menu, WHITE, Align::Lead);
        right -= 8.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_column_fits_whatever_shows() {
        for bits in 0..32u8 {
            let on = |i: u8| bits >> i & 1 == 1;
            let show = Show { recents: on(0), media: on(1), agenda: on(2), weather: on(3) };
            let all = slabs(show, on(4));
            assert!(all.iter().all(|r| r.bottom <= HEIGHT + 0.01 && r.bottom > r.top), "{bits:#b}");
        }
    }
}
