//! Applications sheets: file manager, task manager, media players.

use super::*;
use crate::sys::apps::{self, App as Installed};

const ROW_H: f32 = 44.0;
const LIST_ROW: f32 = 40.0;
const LIST_H: f32 = LIST_ROW * 6.5;

fn chosen(cfg: &Config, role: Role) -> &str {
    match role {
        Role::FileManager => &cfg.file_manager,
        Role::TaskManager => &cfg.task_manager,
    }
}

pub(crate) fn suggested(role: Role, list: &[Installed]) -> Vec<usize> {
    let ids: Vec<&str> = apps::suggested(role, list).iter().map(|a| a.id.as_str()).collect();
    (0..list.len()).filter(|&i| ids.contains(&list[i].id.as_str())).collect()
}

pub(crate) fn on(s: &State, role: Role, choice: Choice) -> bool {
    let id = chosen(&s.cfg, role);
    match choice {
        Choice::Others => s.others,
        Choice::System => id.is_empty(),
        Choice::App(i) | Choice::Listed(i) => s.apps.as_ref().and_then(|a| a.get(i)).is_some_and(|a| a.id == id),
        Choice::Chosen => true,
        Choice::List | Choice::Browse => false,
    }
}

pub(crate) fn picker(l: &mut Layout, s: &State, role: Role) {
    l.groups(2);
    let row = |l: &mut Layout, choice: Choice, h: f32, rule: bool| {
        l.ruled(Line::Pick(role, choice), h, rule);
        l.cover(Ctl::Pick(role, choice));
    };
    l.card("apps", "APPLICATION", 1);
    row(l, Choice::System, ROW_H, false);
    let suggested = &s.suggested[role as usize];
    for &i in suggested {
        row(l, Choice::App(i), ROW_H, true);
    }
    let id = chosen(&s.cfg, role);
    if !id.is_empty() {
        match s.apps.as_ref().map(|a| a.iter().position(|a| a.id == id)) {
            Some(Some(i)) if !suggested.contains(&i) => row(l, Choice::App(i), ROW_H, true),
            Some(Some(_)) => {}
            _ => row(l, Choice::Chosen, ROW_H, true),
        }
    }
    l.card("others", "AUTRE", 1);
    row(l, Choice::Others, ROW_H, false);
    if s.others {
        l.ruled(Line::Pick(role, Choice::List), LIST_H + 12.0, false);
    }
    row(l, Choice::Browse, ROW_H, true);
}

pub(crate) fn media(l: &mut Layout) {
    l.groups(3);
    l.card("lecteurs", "", 1);
    l.line(Line::Text("Spotify", "", false), 44.0);
    l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Spotify));
    l.ruled(Line::Text("YouTube", "", false), 44.0, true);
    l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Youtube));
}

fn well(r: D2D_RECT_F) -> D2D_RECT_F {
    rect(r.left + CARD_PAD, r.top, r.right - CARD_PAD, r.bottom - 12.0)
}

impl App {
    pub(crate) fn pick(&mut self, role: Role, choice: Choice) {
        match choice {
            Choice::Others => {
                self.s.others = !self.s.others;
                if self.s.others {
                    self.load_apps();
                    self.list_scroll.snap(0.0);
                    self.reveal(Key::Panel("others"));
                }
            }
            Choice::Browse => unsafe { _ = PostMessageW(Some(self.hwnd), WM_BROWSE, WPARAM(role as usize), LPARAM(0)) },
            Choice::System => self.choose(role, String::new()),
            Choice::App(i) | Choice::Listed(i) => {
                if let Some(id) = self.s.apps.as_ref().and_then(|a| a.get(i)).map(|a| a.id.clone()) {
                    self.choose(role, id);
                }
            }
            Choice::Chosen | Choice::List => {}
        }
    }

    pub(crate) fn choose(&mut self, role: Role, id: String) {
        let cfg = &mut self.s.cfg;
        *match role {
            Role::FileManager => &mut cfg.file_manager,
            Role::TaskManager => &mut cfg.task_manager,
        } = id;
        self.commit();
    }

    pub(crate) fn list_hit(&self, r: D2D_RECT_F, x: f32, y: f32) -> Option<usize> {
        let w = well(r);
        if !inside(&w, x, y) {
            return None;
        }
        let i = ((y - w.top + self.list_scroll.target()) / LIST_ROW).floor();
        (i >= 0.0 && (i as usize) < self.s.apps.as_ref()?.len()).then_some(i as usize)
    }

    pub(crate) fn scroll_list(&mut self, delta: f32, direct: bool) -> bool {
        let (Some((x, y)), Some((_, page))) = (self.mouse, self.page_layout()) else { return false };
        if !inside(&self.geo().leaf, x, y) || y < self.leaf_area().top {
            return false;
        }
        let Some(r) = page.items.iter().find_map(|&(r, el)| matches!(el, El::Line(Line::Pick(_, Choice::List), _)).then_some(r)) else {
            return false;
        };
        let well = well(r);
        if !inside(&well, x, y + self.scroll.target()) {
            return false;
        }
        let n = self.s.apps.as_ref().map_or(0, Vec::len);
        let max = (n as f32 * LIST_ROW - (well.bottom - well.top)).max(0.0);
        let from = if direct { self.list_scroll.get() } else { self.list_scroll.target() };
        let to = (from + delta).clamp(0.0, max);
        if to == from {
            return false;
        }
        if direct {
            self.list_scroll.snap(to);
        } else {
            self.list_scroll.set(to);
        }
        self.update_hover();
        self.changed();
        true
    }

    pub(crate) fn app_icon(&self, p: &Paint, role: Role, id: &str, r: D2D_RECT_F, alpha: f32) {
        match self.bitmap(p.ctx, role, id) {
            Some(b) => unsafe { p.ctx.DrawBitmap(&b, Some(&r), alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) },
            None => p.fill(r, 6.0, fade(self.pal().text, 0.06 * alpha)),
        }
    }

    pub(crate) fn check(&self, p: &Paint, x: f32, cy: f32, on: f32, alpha: f32) {
        if on > 0.002 {
            let r = rect(x - 12.0, cy - 12.0, x + 12.0, cy + 12.0);
            let k = 0.6 + 0.4 * on;
            let mut m = Matrix3x2::identity();
            unsafe { p.ctx.GetTransform(&mut m) };
            p.transform(Matrix3x2::scale_around(k, k, Vector2::new(x, cy)) * m);
            p.text(G_CHECK, &self.fonts.glyph, r, fade(self.accent_ink(), on.min(1.0) * alpha));
            p.transform(m);
        }
    }

    pub(crate) fn draw_pick(&self, p: &Paint, r: D2D_RECT_F, role: Role, choice: Choice, shown: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let a = self.anim(Ctl::Pick(role, choice));
        let (hover, on) = (a.hover.get(), a.on.get());
        if hover > 0.002 && choice != Choice::List {
            p.fill(rect(r.left + 4.0, r.top + 2.0, r.right - 4.0, r.bottom - 2.0), 8.0, fade(pal.hover, hover * shown));
        }
        let cy = (r.top + r.bottom) / 2.0;
        let (icon_x, text_x, end) = (r.left + CARD_PAD + 16.0, r.left + CARD_PAD + 46.0, r.right - CARD_PAD - 30.0);
        let glyph = |g: &str| p.text(g, &f.glyph, rect(icon_x - 12.0, cy - 12.0, icon_x + 12.0, cy + 12.0), fade(pal.text, shown));
        let chevron = |turn: f32| {
            let c = Vector2::new(r.right - CARD_PAD - 12.0, cy);
            p.turned(180.0 * turn, c, || {
                p.text(G_CHEVRON, &f.icon, rect(c.x - 10.0, c.y - 10.0, c.x + 10.0, c.y + 10.0), fade(pal.muted, shown))
            });
        };
        match choice {
            Choice::System | Choice::App(_) | Choice::Listed(_) | Choice::Chosen => {
                let seen: String;
                let id = match choice {
                    Choice::App(i) | Choice::Listed(i) => self.s.apps.as_ref().and_then(|l| l.get(i)).map_or("", |a| a.id.as_str()),
                    Choice::Chosen => {
                        let now = chosen(&self.s.cfg, role);
                        let mut last = self.chosen_seen.borrow_mut();
                        if !now.is_empty() && !self.s.apps.iter().flatten().any(|a| a.id == now) && last[role as usize] != now {
                            last[role as usize] = now.to_owned();
                        }
                        seen = last[role as usize].clone();
                        &seen
                    }
                    _ => "",
                };
                self.app_icon(p, role, id, rect(icon_x - 12.0, cy - 12.0, icon_x + 12.0, cy + 12.0), shown);
                p.text(&self.app_name(role, id), &f.line, rect(text_x, r.top, end - 70.0, r.bottom), fade(pal.text, shown));
                if choice == Choice::System {
                    p.text("Windows", &f.detail, rect(end - 64.0, r.top, end, r.bottom), fade(pal.muted, shown));
                }
                self.check(p, r.right - CARD_PAD - 12.0, cy, on, shown);
            }
            Choice::Others => {
                glyph("\u{E71D}");
                p.text(t("Toutes les applications…"), &f.line, rect(text_x, r.top, end, r.bottom), fade(pal.text, shown));
                chevron(on);
            }
            Choice::List => self.draw_list(p, r, role, shown),
            Choice::Browse => {
                glyph("\u{E838}");
                p.text(t("Parcourir…"), &f.line, rect(text_x, r.top, end, r.bottom), fade(pal.text, shown));
            }
        }
    }

    fn draw_list(&self, p: &Paint, r: D2D_RECT_F, role: Role, shown: f32) {
        let (f, pal) = (&self.fonts, self.pal());
        let w = well(r);
        p.fill(w, 8.0, fade(pal.well, shown));
        let Some(list) = &self.s.apps else {
            p.text(t("Chargement des applications…"), &f.center, w, fade(pal.muted, shown));
            return;
        };
        let id = chosen(&self.s.cfg, role);
        let scroll = self.list_scroll.get();
        p.clip(w);
        let first = (scroll / LIST_ROW).floor().max(0.0) as usize;
        for (i, app) in list.iter().enumerate().skip(first).take(((w.bottom - w.top) / LIST_ROW) as usize + 2) {
            let y = w.top + i as f32 * LIST_ROW - scroll;
            let row = rect(w.left, y, w.right, y + LIST_ROW);
            let cy = y + LIST_ROW / 2.0;
            if self.hover == Some(Hit::Ctl(Ctl::Pick(role, Choice::Listed(i)))) {
                p.fill(rect(row.left + 4.0, row.top + 2.0, row.right - 4.0, row.bottom - 2.0), 8.0, fade(pal.hover, shown));
            }
            self.app_icon(p, role, &app.id, rect(row.left + 12.0, cy - 12.0, row.left + 36.0, cy + 12.0), shown);
            p.text(&app.name, &f.line, rect(row.left + 52.0, row.top, row.right - 52.0, row.bottom), fade(pal.text, shown));
            self.check(p, row.right - 22.0, cy, lit(app.id == id), shown);
        }
        p.unclip();
        let (h, total) = (w.bottom - w.top, list.len() as f32 * LIST_ROW);
        if total > h {
            let thumb = (h * h / total).max(24.0);
            let y = w.top + scroll.clamp(0.0, total - h) / (total - h) * (h - thumb);
            p.fill(rect(w.right - 6.0, y + 3.0, w.right - 3.0, y + thumb - 3.0), 1.5, fade(pal.text, 0.25 * shown));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picker_unfolds_to_its_choices() {
        let app = |id: &str, name: &str| Installed { id: id.into(), name: name.into(), exe: None };
        let list = vec![app("CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas", "Atlas File Manager"), app("x", "Bloc-notes")];
        let mut cfg = Config { file_manager: "x".into(), ..Config::default() };
        let s = |cfg: &Config, apps: Option<Vec<Installed>>| State {
            cfg: cfg.clone(),
            selected: None,
            screens: Vec::new(),
            others: false,
            suggested: [apps.as_deref().map_or(Vec::new(), |l| suggested(Role::FileManager, l)), Vec::new()],
            apps,
            menu: None,
            drives: Vec::new(),
            folders: Vec::new(),
            saved: Config::default(),
            query: String::new(),
            cc_open: None,
        };
        let choices = |s: &State| {
            let mut l = Layout::new(rect(PAD, TOP, WIDTH - PAD, HEIGHT));
            picker(&mut l, s, Role::FileManager);
            l.items
                .iter()
                .filter_map(|&(_, el)| if let El::Line(Line::Pick(Role::FileManager, c), _) = el { Some(c) } else { None })
                .collect::<Vec<_>>()
        };
        let loaded = s(&cfg, Some(list.clone()));
        assert_eq!(choices(&loaded), [Choice::System, Choice::App(0), Choice::App(1), Choice::Others, Choice::Browse]);
        assert!(on(&loaded, Role::FileManager, Choice::App(1)) && !on(&loaded, Role::FileManager, Choice::System));
        assert_eq!(choices(&s(&cfg, None)), [Choice::System, Choice::Chosen, Choice::Others, Choice::Browse]);
        cfg.file_manager.clear();
        assert_eq!(choices(&s(&cfg, Some(list))), [Choice::System, Choice::App(0), Choice::Others, Choice::Browse]);
    }
}
