//! The pinned apps' grid: its pages, and pins gliding to their place as one is dragged.

use super::*;

pub(super) struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub cell: (f32, f32),
    pub icon: f32,
}

impl Grid {
    pub fn per_page(&self) -> usize {
        self.cols * self.rows
    }

    pub fn size(&self) -> (f32, f32) {
        (self.cols as f32 * self.cell.0, self.rows as f32 * self.cell.1)
    }
}

pub(super) struct Drag {
    pub app: usize,
    pub slot: usize,
    pub active: bool,
    // Where the press began, and the pointer now.
    pub from: (f32, f32),
    pub at: (f32, f32),
}

impl Start {
    pub(super) fn grid(&self) -> Grid {
        let grid = |cols, rows, w, h, icon| Grid { cols, rows, cell: (w, h), icon };
        match self.look.style {
            Style::Classic => grid(6, 2, 112.0, 96.0, 48.0),
            Style::Panes => {
                let s = self.look.show;
                grid(5, if s.recents || s.media || s.agenda || s.weather { 3 } else { 5 }, 112.0, 96.0, 48.0)
            }
            Style::Pages => grid(5, 3, 118.4, 108.0, 52.0),
            Style::Islands => grid(6, 3, 556.0 / 6.0, 116.0, 52.0),
        }
    }

    pub(super) fn pages(&self, data: &Data) -> usize {
        data.pinned.len().div_ceil(self.grid().per_page()).max(1)
    }

    pub(super) fn go_page(&mut self, page: usize, data: &Data) {
        self.page = page.min(self.pages(data) - 1);
        self.page_at.set(self.page as f32);
    }

    // The pins as they stand, the dragged one moved to the slot under it.
    pub(super) fn order(&self, data: &Data) -> Vec<usize> {
        let mut order = data.pinned.clone();
        if let Some(d) = self.drag.as_ref().filter(|d| d.active)
            && let Some(i) = order.iter().position(|&a| a == d.app)
        {
            order.remove(i);
            order.insert(d.slot.min(order.len()), d.app);
        }
        order
    }

    pub(super) fn place_pins(&mut self, data: &Data) {
        let g = self.grid();
        for (slot, app) in self.order(data).into_iter().enumerate() {
            let (page, i) = (slot / g.per_page(), slot % g.per_page());
            let x = page as f32 * g.size().0 + (i % g.cols) as f32 * g.cell.0;
            let y = (i / g.cols) as f32 * g.cell.1;
            let [vx, vy] = self.places.entry(app).or_insert_with(|| [x, y].map(|v| Value::dip(v, Spring::LAYOUT)));
            vx.set(x);
            vy.set(y);
        }
    }

    // The slot under a point of the menu.
    pub(super) fn slot_at(&self, (x, y): (f32, f32), data: &Data) -> usize {
        let g = self.grid();
        let col = ((x - self.grid_at.0) / g.cell.0).clamp(0.0, g.cols as f32 - 1.0) as usize;
        let row = ((y - self.grid_at.1) / g.cell.1).clamp(0.0, g.rows as f32 - 1.0) as usize;
        (self.page * g.per_page() + row * g.cols + col).min(data.pinned.len().saturating_sub(1))
    }
}

impl Ui<'_> {
    pub(super) fn pins(&mut self, x: f32, y: f32) {
        let s = self.s;
        let (g, (w, h)) = (s.grid(), s.grid().size());
        self.grid_at = (x, y);
        if self.d.pinned.is_empty() {
            let note =
                if self.d.apps.is_empty() { "Chargement des applications" } else { "Clic droit sur une application pour l'épingler" };
            return self.text(rect(x, y, w, h), t(note), Font::Menu, center::SUB, Align::Center);
        }
        self.clip(rect(x, y - 4.0, w, h + 8.0));
        let held = s.drag.as_ref().filter(|d| d.active);
        for &app in &self.d.pinned {
            let Some([vx, vy]) = s.places.get(&app) else { continue };
            let at = (x + vx.get() - s.page_at.get() * w, y + vy.get());
            if held.is_none_or(|d| d.app != app) && at.0 > x - g.cell.0 && at.0 < x + w {
                self.tile(rect(at.0, at.1, g.cell.0, g.cell.1), app, g.icon, Ctl::Pin(app as u16));
            }
        }
        self.unclip();
        if let Some(d) = held {
            let icon = g.icon * 1.12;
            let app = &self.d.apps[d.app];
            self.app_icon(rect(d.at.0 - icon / 2.0, d.at.1 - icon / 2.0, icon, icon), &app.id, &app.name);
        }
    }

    // Page dots ending at `right`, or centred on it.
    pub(super) fn dots(&mut self, right: f32, cy: f32, centred: bool) {
        let n = self.s.pages(self.d);
        if n < 2 {
            return;
        }
        let at = self.s.page_at.get();
        let long = |i: usize| (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
        let whole = n as f32 * 14.0 + 10.0;
        let mut x = if centred { right - whole / 2.0 } else { right - whole + 6.0 };
        for i in 0..n {
            let k = long(i);
            let w = 8.0 + 12.0 * k;
            self.touch(rect(x - 3.0, cy - 14.0, w + 6.0, 28.0), Ctl::Page(i as u8));
            let lit = 0.32 + 0.28 * self.s.lit(Ctl::Page(i as u8)) * (1.0 - k) + 0.68 * k;
            self.card(rect(x, cy - 4.0, w, 8.0), 4.0, center::faded(center::WHITE, lit), center::NONE, None);
            x += w + 6.0;
        }
    }
}
