//! Islands: glass tiles on a 4-column grid, each item at the size chosen for it, packed in the chosen order.

use super::build::*;
use super::parts::{self, RADIUS};
use super::*;

const W: f32 = 396.0;
const P: f32 = 14.0;
const G: f32 = 8.0;
const ROW: f32 = 68.0;
const COL: f32 = (W - 2.0 * P - 3.0 * G) / 4.0;

pub(super) fn islands(ui: &mut Ui, c: &Center, f: &Feed) -> (f32, f32) {
    let k = c.page.get();
    let (dx, alpha) = (ui.dx, ui.alpha);
    (ui.dx, ui.alpha) = (dx - k * 40.0, alpha * (1.0 - k));
    let bottom = main(ui, c, f);
    (ui.dx, ui.alpha) = (dx, alpha);
    if k > 0.001 {
        (ui.dx, ui.alpha) = (dx + (1.0 - k) * W, alpha * k.min(1.0));
        wifi_page(ui, c, rect(P, P, W - 2.0 * P, (bottom - G - P).max(220.0)));
        (ui.dx, ui.alpha) = (dx, alpha);
    }
    if c.footer.is_empty() {
        return (W, bottom - G + P);
    }
    ui.group = ui.group.saturating_add(1);
    ui.line(P, bottom, W - 2.0 * P);
    parts::footer(ui, c, f, P, W - P, bottom + 10.0, (32.0, 16.0, BUTTON));
    (W, bottom + 10.0 + 32.0 + P)
}

// The tiles' grid; returns where the footer starts.
fn main(ui: &mut Ui, c: &Center, f: &Feed) -> f32 {
    // Brightness where the screen has some; the settings' sample always has.
    let shown: Vec<Entry> = c.entries.iter().copied().filter(|e| e.kind != Kind::Bright || f.brightness.is_some()).collect();
    let (spots, rows) = pack(&shown);
    for (e, (col, row)) in shown.into_iter().zip(spots) {
        let (cw, rh) = e.size.cells();
        let r = rect(
            P + col as f32 * (COL + G),
            P + row as f32 * (ROW + G),
            cw as f32 * COL + (cw - 1) as f32 * G,
            rh as f32 * ROW + (rh - 1) as f32 * G,
        );
        ui.group = row as u8;
        ui.item(e.kind.key(), r, RADIUS, |ui| parts::entry(ui, c, f, e, r));
    }
    ui.group = rows as u8;
    P + rows as f32 * (ROW + G)
}

// Each item, in order, at the first place it fits: rows top to bottom, columns left to right.
pub(super) fn pack(entries: &[Entry]) -> (Vec<(usize, usize)>, usize) {
    let mut grid: Vec<[bool; 4]> = Vec::new();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let (w, h) = e.size.cells();
        let w = w.min(4);
        let mut row = 0;
        let spot = loop {
            while grid.len() < row + h {
                grid.push([false; 4]);
            }
            if let Some(col) = (0..=4 - w).find(|&col| (row..row + h).all(|r| (col..col + w).all(|c| !grid[r][c]))) {
                break (col, row);
            }
            row += 1;
        };
        for r in grid.iter_mut().skip(spot.1).take(h) {
            r[spot.0..spot.0 + w].iter_mut().for_each(|cell| *cell = true);
        }
        out.push(spot);
    }
    let rows = grid.iter().rposition(|r| r.iter().any(|&b| b)).map_or(0, |i| i + 1);
    (out, rows)
}
