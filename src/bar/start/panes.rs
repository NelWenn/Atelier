//! "Deux volets": every app on the left; the search, the pinned apps and the modules on the right.

use super::modules::Module;
use super::ui::Ui;
use super::*;
use crate::bar::center::{LINE, NONE, rgba};

const LEFT: f32 = 272.0;
const X: f32 = 296.0;
const W: f32 = 544.0;

pub(super) fn draw(ui: &mut Ui) {
    ui.card(rect(0.0, 0.0, LEFT, 632.0), 0.0, rgba(0.0, 0.0, 0.0, 0.16), NONE, None);
    ui.card(rect(LEFT - 1.0, 0.0, 1.0, 632.0), 0.0, LINE, NONE, None);
    ui.heading(24.0, 22.0, 220.0, "Applications");
    ui.segments(rect(16.0, 58.0, LEFT - 33.0, 34.0), &["A à Z", "Par catégorie"], ui.s.sort_at.get(), Ctl::Sort);
    let list = rect(12.0, 102.0, LEFT - 28.0, 460.0);
    if ui.s.sort == 0 {
        ui.letters(list, 1)
    } else {
        ui.folds(list)
    }
    ui.account(14.0, 598.0, 42.0, 140.0);
    ui.round(LEFT - 34.0, 598.0, 40.0, icon::POWER, Ctl::Power);

    ui.group = 1;
    ui.search(rect(X, 24.0, W, 44.0));
    if ui.s.query.is_empty() {
        ui.arriving(home);
    } else {
        ui.results(rect(X - 8.0, 84.0, W + 16.0, 524.0));
    }
    ui.sheet();
}

fn home(ui: &mut Ui) {
    ui.heading(X, 84.0, 300.0, "Épinglées");
    ui.dots(X + W, 96.0, false);
    ui.pins(X - 8.0, 114.0);
    ui.group = 2;
    const TOP: f32 = 424.0;
    let show = ui.s.look.show;
    let mut briefs: Vec<Module> = show.list();
    briefs.retain(|m| *m != Module::Recents && (*m != Module::Media || ui.f.media.is_some()));
    // The song first, and beside the files only two fit.
    briefs.sort_by_key(|m| *m != Module::Media);
    if show.recents {
        briefs.truncate(2);
        let w = if briefs.is_empty() { W } else { W - 276.0 };
        ui.heading(X, TOP, 200.0, "Récents");
        ui.recents(rect(X - 8.0, TOP + 32.0, w + 8.0, 152.0), 48.0, 32.0);
        let (x, h) = (X + W - 252.0, 81.0);
        for (i, m) in briefs.into_iter().enumerate() {
            ui.brief(m, rect(x, TOP + 6.0 + i as f32 * (h + 12.0), 252.0, h));
        }
    } else {
        let n = briefs.len() as f32;
        let w = (W - 12.0 * (n - 1.0)) / n.max(1.0);
        for (i, m) in briefs.into_iter().enumerate() {
            ui.brief(m, rect(X + i as f32 * (w + 12.0), TOP + 60.0, w, 96.0));
        }
    }
}
