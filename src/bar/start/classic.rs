//! "Classique": pinned apps over the library, everything else in the footer.

use super::ui::Ui;
use super::*;
use crate::bar::center::{ISLAND, ISLAND_LINE, LINE, NONE, SUB, WHITE};

const X: f32 = 24.0;
const RIGHT: f32 = 696.0;

pub(super) fn draw(ui: &mut Ui) {
    ui.search(rect(X, 24.0, RIGHT - X, 48.0));
    ui.group = 1;
    let area = rect(X, 92.0, RIGHT - X, 462.0);
    if ui.s.query.is_empty() {
        ui.arriving(|ui| match ui.s.view {
            View::Home => home(ui),
            view => ui.inside(area, view, 5),
        });
    } else {
        ui.results(area);
    }
    ui.group = 2;
    footer(ui);
    ui.sheet();
}

fn home(ui: &mut Ui) {
    ui.heading(X, 94.0, 300.0, "Épinglées");
    ui.dots(RIGHT, 106.0, false);
    ui.pins(X, 126.0);
    ui.heading(X, 344.0, 300.0, "Bibliothèque");
    let w = (ui.f.measure)(t("Tout voir"), Font::Title);
    let all = rect(RIGHT - w - 36.0, 342.0, w + 40.0, 28.0);
    ui.spot(all, 14.0, Ctl::All);
    ui.text(rect(all.left + 12.0, all.top, w + 2.0, 28.0), t("Tout voir"), Font::Title, SUB, Align::Lead);
    ui.glyph(icon::RIGHT, all.right - 14.0, all.top + 14.0, 15.0, SUB);

    const SIDE: f32 = 120.0;
    let files = ui.s.look.show.recents && !ui.d.recents.is_empty();
    let step = (RIGHT - X - SIDE) / 4.0;
    let spot = |i: usize| rect(X + i as f32 * step, 380.0, SIDE, SIDE);
    let name = |ui: &mut Ui, r: D2D_RECT_F, s: &'static str| {
        ui.text(rect(r.left, r.bottom + 8.0, SIDE, 18.0), s, Font::Menu, WHITE, Align::Center);
    };
    let cats = ui.d.cats();
    let shown = cats.len().min(if files { 4 } else { 5 });
    for (i, &cat) in cats[..shown].iter().enumerate() {
        ui.boxed(spot(i), cat, 36.0);
        name(ui, spot(i), cat.label());
    }
    if files {
        let (r, d) = (spot(shown), ui.d);
        ui.card(r, 18.0, ISLAND, ISLAND_LINE, Some(Ctl::Files));
        let keys = d.recents.iter().map(|f| (f.path.as_str(), f.name.as_str()));
        ui.four((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, keys, 36.0);
        name(ui, r, t("Récents"));
    }
}

// The account at one end, the power button at the other; the date, the weather and the song before it.
fn footer(ui: &mut Ui) {
    const CY: f32 = 604.0;
    ui.card(rect(0.0, 568.0, 720.0, 1.0), 0.0, LINE, NONE, None);
    ui.account(18.0, CY, 42.0, 150.0);
    ui.round(RIGHT - 16.0, CY, 40.0, icon::POWER, Ctl::Power);
    let (show, mut x) = (ui.s.look.show, RIGHT - 44.0);
    if show.agenda {
        let date = paint::date(&ui.f.now, false, false);
        let w = (ui.f.measure)(&date, Font::Menu) + 24.0;
        x -= w;
        ui.spot(rect(x, CY - 18.0, w, 36.0), 18.0, Ctl::Date);
        ui.text(rect(x, CY - 18.0, w, 36.0), date, Font::Menu, WHITE, Align::Center);
    }
    if let Some(sky) = ui.f.weather {
        let temp = format!("{}°", sky.temp.unwrap_or_default().round() as i32);
        let w = (ui.f.measure)(&temp, Font::Menu) + 48.0;
        x -= w;
        ui.spot(rect(x, CY - 18.0, w, 36.0), 18.0, Ctl::Weather);
        ui.glyph(paint::weather_glyph(sky.code, sky.day), x + 21.0, CY, 18.0, WHITE);
        ui.text(rect(x + 36.0, CY - 18.0, w - 36.0, 36.0), temp, Font::Menu, WHITE, Align::Lead);
    }
    if ui.f.media.is_some() {
        if show.agenda || ui.f.weather.is_some() {
            ui.card(rect(x - 8.0, CY - 12.0, 1.0, 24.0), 0.0, LINE, NONE, None);
            x -= 16.0;
        }
        let r = rect(x - 226.0, CY - 24.0, 226.0, 48.0);
        ui.spot(r, 14.0, Ctl::Player);
        ui.track_name(rect(r.left + 6.0, CY - 18.0, 36.0, 36.0), r.left + 54.0, r.right - 44.0);
        ui.spot(rect(r.right - 40.0, CY - 17.0, 34.0, 34.0), 17.0, Ctl::Play);
        ui.play_glyph(r.right - 23.0, CY, 15.0, WHITE);
    }
}
