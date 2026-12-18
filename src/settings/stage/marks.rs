//! Edit marks on the stage: the wobble and the remove badges.

use super::*;
const BADGE: f32 = 9.0;
const WOBBLE: f32 = 1.6;
pub(crate) const WOBBLY: Spring = Spring { response: 0.3, damping: 0.32 };

impl App {
    pub(crate) fn wobble(&mut self) {
        let layout = self.s.cfg.layout.clone();
        self.wobbles.retain(|(i, _)| layout.contains(i));
        for (k, item) in layout.into_iter().enumerate() {
            let push = if k % 2 == 0 { 1.0 } else { -1.0 } * (0.75 + 0.25 * (k as f32 * 1.7).sin()) * WOBBLE * 30.0;
            match self.wobbles.iter_mut().find(|(i, _)| *i == item) {
                Some((_, v)) => v.kick(push),
                None => {
                    let mut v = Value::new(0.0, WOBBLY);
                    v.kick(push);
                    self.wobbles.push((item, v));
                }
            }
        }
    }

    fn tilt(&self, item: Item) -> f32 {
        self.wobbles.iter().find(|(i, _)| *i == item).map_or(0.0, |(_, v)| v.get().clamp(-2.0 * WOBBLE, 2.0 * WOBBLE))
    }

    fn badge_at(&self, item: Item) -> Option<Vector2> {
        if !matches!(item, Item::Widget(_) | Item::Separator(_)) {
            return None;
        }
        let r = seam::part(item).and_then(|p| self.preview.borrow().part_rect(p))?;
        Some(Vector2::new(r.left + 2.0, r.top + 2.0))
    }

    pub(crate) fn badge_hot(&self) -> Option<Item> {
        let (x, y) = self.mouse?;
        if self.page != WIDGETS || self.module != 0 || self.carry.is_some() || self.panel_open || self.sheet_open || self.dialog {
            return None;
        }
        if let Some(i) = self.badge.filter(|_| self.badge_in.target() > 0.0)
            && let Some(at) = self.badge_at(i)
            && (x - at.x).hypot(y - at.y) <= BADGE + 4.0
        {
            return Some(i);
        }
        let item = self.preview.borrow().part_at(x, y).map(stage::item)?;
        self.badge_at(item).map(|_| item)
    }

    pub(crate) fn badge_hit(&self, x: f32, y: f32) -> Option<Hit> {
        let i = self.badge.filter(|_| self.badge_in.target() > 0.0)?;
        let at = self.badge_at(i)?;
        ((x - at.x).hypot(y - at.y) <= BADGE + 5.0).then_some(Hit::Ctl(Ctl::Unplace(i)))
    }

    pub(crate) fn aim_badge(&mut self) -> bool {
        let hot = self.badge_hot();
        if hot == self.badge && (hot.is_some() == (self.badge_in.target() > 0.0)) {
            return false;
        }
        match hot {
            Some(i) => {
                if self.badge != Some(i) {
                    self.badge_in.snap(0.0);
                }
                self.badge = Some(i);
                self.badge_in.set(1.0);
            }
            None => self.badge_in.set(0.0),
        }
        true
    }

    pub(crate) fn draw_edit_marks(&self, p: &Paint) {
        if self.page != WIDGETS {
            return;
        }
        if let Some(Carry::Bar(item)) = self.carry
            && let Some(r) = seam::part(item).and_then(|p| self.preview.borrow().part_rect(p))
        {
            self.chrome(p.ctx, |c| unsafe {
                p.brush.SetColor(&rgba(1.0, 1.0, 1.0, 0.55));
                p.ctx.DrawRoundedRectangle(&rounded(inflate(r, 5.0), 9.0), p.brush, 2.0, c.dash.as_ref());
            });
        }
        let a = self.badge_in.get().clamp(0.0, 1.0);
        let Some(item) = self.badge.filter(|_| a > 0.002 && self.carry.is_none()) else { return };
        let Some(at) = self.badge_at(item) else { return };
        let hover = self.anim(Ctl::Unplace(item)).hover.get();
        let r = rect(at.x - BADGE, at.y - BADGE, at.x + BADGE, at.y + BADGE);
        let centre = seam::part(item).and_then(|p| self.preview.borrow().part_rect(p)).map_or(at, |r| Vector2::new(mid(r).0, mid(r).1));
        p.turned(self.tilt(item), centre, || {
            let k = (0.8 + 0.2 * self.badge_in.get()) * (1.0 + 0.15 * hover);
            p.transform({
                let mut m = Matrix3x2::identity();
                unsafe { p.ctx.GetTransform(&mut m) };
                Matrix3x2::scale_around(k, k, at) * m
            });
            p.circle(at.x, at.y + 1.0, BADGE, rgba(0.0, 0.0, 0.0, 0.3 * a), 0.0);
            p.circle(at.x, at.y, BADGE, rgba(0.945, 0.949, 0.961, a), 0.0);
            p.text(G_CLOSE, &self.fonts.badge, r, rgba(0.2, 0.2, 0.2, a));
        });
        p.transform(Matrix3x2::identity());
    }
}
