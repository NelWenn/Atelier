//! Disposition sheets: each bar item's styles, options and looks.

use super::*;
use crate::sys::config::{FOLDER_COLORS, FOLDER_ICONS, Swatch, swatch};
use std::sync::OnceLock;

pub(crate) fn pinned() -> Vec<(String, String)> {
    let file = |lnk: &str| std::path::Path::new(lnk).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    crate::sys::pins::folders().into_iter().map(|f| (f.name, file(&f.lnk))).collect()
}

pub(crate) fn info(item: Item) -> (&'static str, &'static str) {
    let about = match item {
        Item::Widget(w) => match w {
            Widget::Music => "Pochette du morceau ; commandes au survol",
            Widget::Usage => "Processeur, mémoire, GPU : anneaux, barres ou texte",
            Widget::Sound => "Volume et sortie audio ; molette pour régler",
            Widget::Controls => "Centre de contrôle et tâches de fond",
            Widget::Folders => "Dossiers épinglés et Corbeille",
            Widget::Battery => "Charge et branchement",
            Widget::Network => "Connexion et débits",
            Widget::Disk => "Espace libre d'un lecteur",
            Widget::Timer => "Sessions de travail et pauses, lancées d'un clic",
            Widget::WorldClock => "L'heure d'une autre ville",
            Widget::Keyboard => "Langue du clavier ; clic pour changer",
            Widget::Notifications => "Notifications de Windows ; clic pour les ouvrir",
            Widget::Weather => "La météo de Windows ; clic pour les widgets",
            Widget::Search => "La recherche de Windows",
        },
        Item::Start => "Le menu Démarrer ; glissez-le où vous voulez sur la barre",
        Item::Apps => "Vos applications épinglées et ouvertes, en un bloc à placer où vous voulez",
        Item::Clock => "Date et heure ; glissez-la où vous voulez sur la barre",
        Item::Separator(_) => "Une fine ligne entre deux groupes ; autant que vous voulez",
    };
    (if item == Item::Apps { "Applications épinglées" } else { item.label() }, about)
}

pub(crate) fn glyph(w: Widget) -> &'static str {
    match w {
        Widget::Music => "\u{E8D6}",
        Widget::Usage => "\u{E9D9}",
        Widget::Sound => "\u{E767}",
        Widget::Controls => "\u{E9E9}",
        Widget::Folders => "\u{E8B7}",
        Widget::Battery => "\u{E83F}",
        Widget::Network => "\u{E701}",
        Widget::Disk => "\u{EDA2}",
        Widget::Timer => "\u{E916}",
        Widget::WorldClock => "\u{E909}",
        Widget::Keyboard => "\u{E765}",
        Widget::Notifications => "\u{EA8F}",
        Widget::Weather => "\u{E706}",
        Widget::Search => "\u{E721}",
    }
}

pub(crate) fn restore(cfg: &mut Config, item: Item) {
    let d = dock::defaults();
    let prefix = format!("{}.", item.key());
    // Start's picture stays to be picked again; the control centre's settings are its module's.
    let keep = |k: &str| k == "start.image" || k.strip_prefix("controls.").is_some_and(|c| dock::CENTRE_KEYS.contains(&c));
    cfg.opts.retain(|k, _| !k.starts_with(&prefix) || keep(k));
    if let Some(i) = d.layout.iter().position(|&k| k == item) {
        cfg.place_item(item, i);
    }
    match item {
        Item::Apps => {
            for key in ["selection", "icon"] {
                cfg.set_opt("bar", key, d.opt("bar", key));
            }
        }
        Item::Clock => cfg.clock_seconds = d.clock_seconds,
        Item::Widget(Widget::Sound) => cfg.sound_compact = d.sound_compact,
        Item::Widget(Widget::Folders) => cfg.folder_looks.clear(),
        _ => {}
    }
}

pub(crate) fn leaf(l: &mut Layout, s: &State, item: Item) {
    match item {
        Item::Start => return items::start(l, s),
        Item::Apps => return items::apps(l),
        Item::Widget(Widget::Controls) => return control_center::item_sheet(l, s),
        _ => {}
    }
    l.groups(3);
    let owner = options::owner(item);
    let styles = owner.map_or(&[][..], |o| options::values(o, "style"));
    if let Some(o) = owner.filter(|_| !styles.is_empty()) {
        l.card("style", "STYLE", 1);
        looks::strip(l, "styles", styles.len(), looks::CARD, GAP, true, |i| Ctl::Look(Look::Style(o, i)));
    }
    let opts = owner.is_some_and(|o| config::options_of(o).iter().any(|opt| opt.key != "style"));
    if opts || item == Item::Clock {
        l.card("options", "OPTIONS", 1);
        let first = l.items.len();
        options::lines(l, s, item, &["style"]);
        if item == Item::Clock {
            l.ruled(Line::Text("Afficher les secondes", "", false), 44.0, l.items.len() > first);
            l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Seconds));
        }
    }
    match item {
        Item::Widget(Widget::Sound) => {
            l.card("compact", "MODE COMPACT", 1);
            l.line(Line::Row("compact"), 40.0);
            l.segs(Seg::Compact, s);
            if let Some(i) = Seg::Compact.chosen(s) {
                l.line(Line::Says(Seg::Compact, i), 36.0);
            }
        }
        Item::Widget(Widget::Folders) => items::folders(l, s),
        _ => {}
    }
}

pub(crate) fn start(l: &mut Layout, s: &State) {
    let cols = l.groups(3);
    l.card("icone", "ICÔNE", (cols - 1).max(1));
    let icons = looks::values("start", "icon");
    let picture = !s.cfg.opt("start", "image").is_empty();
    let shown: Vec<usize> = (0..icons.len()).filter(|&i| icons[i].0 != "custom" || picture).collect();
    looks::strip(l, "start icons", shown.len() + 1, looks::CARD, GAP, true, |k| {
        Ctl::Look(shown.get(k).map_or(Look::StartImport, |&i| Look::StartIcon(i)))
    });
    l.card("couleur", "COULEUR", 1);
    let (discs, pills): (Vec<usize>, Vec<usize>) =
        (0..looks::values("start", "color").len()).partition(|&i| !start_pill(looks::values("start", "color")[i].0));
    looks::strip(l, "start discs", discs.len(), (looks::SWATCH, looks::SWATCH), looks::SWATCH_GAP, false, |k| {
        Ctl::Look(Look::StartColor(discs[k]))
    });
    looks::strip(l, "start pills", pills.len(), (looks::PILL, looks::SWATCH), looks::SWATCH_GAP, false, |k| {
        Ctl::Look(Look::StartColor(pills[k]))
    });
    if own_picture(&s.cfg) {
        l.line(Line::Note("Une image importée garde ses propres couleurs."), 32.0);
    }
}

pub(crate) fn own_picture(cfg: &Config) -> bool {
    cfg.opt("start", "icon") == "custom"
}

pub(crate) fn apps(l: &mut Layout) {
    let cols = l.groups(3);
    l.card("selection", "STYLE DE SÉLECTION", (cols - 1).max(1));
    looks::strip(l, "selections", looks::values("bar", "selection").len(), looks::CARD, GAP, true, |i| Ctl::Look(Look::Selection(i)));
    l.card("icones", "ICÔNES", 1);
    slider::slider(l, "Taille des icônes", Slide::Opt("bar", "icon"));
}

fn start_pill(value: &str) -> bool {
    value == "gradient" || matches!(swatch(value), Some(Swatch::Gradient(..)))
}

pub(crate) fn folders(l: &mut Layout, s: &State) {
    l.card("folder looks", "DOSSIERS ÉPINGLÉS", 1);
    if s.folders.is_empty() {
        l.line(Line::Note("Aucun dossier épinglé : glissez-en un sur la barre."), 28.0);
    }
    let tile = (folder_size(&s.cfg) + 16.0).round();
    let icons = known_icons();
    for f in 0..s.folders.len() {
        let (names, colours) = FOLDER_STRIPS[f.min(FOLDER_STRIPS.len() - 1)];
        l.ruled(Line::Folder(f), 36.0, f > 0);
        looks::strip(l, names, icons.len(), (tile, tile), looks::SWATCH_GAP, false, |i| Ctl::Look(Look::FolderIcon(f, icons[i])));
        looks::strip(l, colours, FOLDER_COLORS.len(), (looks::SWATCH, looks::SWATCH), looks::SWATCH_GAP, false, |i| {
            Ctl::Look(Look::FolderColor(f, i))
        });
    }
}

fn folder_size(cfg: &Config) -> f32 {
    cfg.opt("bar", "icon").parse::<f32>().unwrap_or(28.0) * cfg.size
}

fn known_icons() -> &'static [usize] {
    static KNOWN: OnceLock<Vec<usize>> = OnceLock::new();
    KNOWN.get_or_init(|| (0..FOLDER_ICONS.len()).filter(|&i| seam::known_icon(FOLDER_ICONS[i].0, 16).is_some()).collect())
}

const FOLDER_STRIPS: [(&str, &str); 12] = [
    ("f0 icons", "f0 colours"),
    ("f1 icons", "f1 colours"),
    ("f2 icons", "f2 colours"),
    ("f3 icons", "f3 colours"),
    ("f4 icons", "f4 colours"),
    ("f5 icons", "f5 colours"),
    ("f6 icons", "f6 colours"),
    ("f7 icons", "f7 colours"),
    ("f8 icons", "f8 colours"),
    ("f9 icons", "f9 colours"),
    ("f10 icons", "f10 colours"),
    ("f11 icons", "f11 colours"),
];

impl App {
    pub(crate) fn draw_folder(&self, p: &Paint, r: D2D_RECT_F, f: usize, shown: f32) {
        let (fonts, pal) = (&self.fonts, self.pal());
        let Some((name, lnk)) = self.s.folders.get(f) else { return };
        let (icon, colour) = looks::folder_look(&self.s.cfg, lnk);
        let cy = (r.top + r.bottom) / 2.0 + 4.0;
        let x = r.left + CARD_PAD;
        self.draw_folder_icon(p, icon, colour, rect(x, cy - 12.0, x + 24.0, cy + 12.0), shown);
        p.text(name, &fonts.strong_sm, rect(x + 32.0, cy - 12.0, r.right - CARD_PAD, cy + 12.0), fade(pal.text, shown));
    }

    pub(crate) fn draw_folder_icon(&self, p: &Paint, icon: &str, colour: &str, r: D2D_RECT_F, alpha: f32) {
        let k = self.dpi / 96.0;
        let px = ((r.right - r.left).min(r.bottom - r.top) * k).round().max(16.0) as u32;
        let own = |table: &'static [(&'static str, &'static str)], v: &str| table.iter().find(|(k, _)| *k == v).map_or("", |(k, _)| *k);
        let key = (own(FOLDER_ICONS, icon), own(FOLDER_COLORS, colour), px);
        let made = self.folder_icons.borrow().get(&key).cloned();
        let bitmap = made.unwrap_or_else(|| {
            let bitmap = seam::known_icon(icon, px)
                .map(|i| if colour == "auto" { i } else { seam::tint_icon(&i, colour) })
                .and_then(|i| app_loader::to_bitmap(p.ctx, &i));
            self.folder_icons.borrow_mut().insert(key, bitmap.clone());
            bitmap
        });
        let Some(b) = bitmap else { return };
        let mut m = Matrix3x2::identity();
        unsafe { p.ctx.GetTransform(&mut m) };
        let side = px as f32 / k;
        let snap = |v: f32, off: f32| ((v + off) * k).round() / k - off;
        let (cx, cy) = mid(r);
        let (x, y) = (snap(cx - side / 2.0, m.m31), snap(cy - side / 2.0, m.m32));
        unsafe { p.ctx.DrawBitmap(&b, Some(&rect(x, y, x + side, y + side)), alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None) };
    }

    pub(crate) fn start_picture(&mut self, path: String) {
        self.s.cfg.set_opt("start", "image", &path);
        self.s.cfg.set_opt("start", "icon", "custom");
        self.commit();
    }
}
