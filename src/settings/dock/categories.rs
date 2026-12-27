//! Each section's categories, their pending changes and tile summaries.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Set {
    Theme,
    Glass,
    Accent,
    Edge,
    Centering,
    Size,
    Margin,
    Screens,
    Visibility,
    FileManager,
    TaskManager,
    Spotify,
    Youtube,
    Opt(&'static str, &'static str),
}

impl Set {
    fn changes(self, a: &Config, b: &Config) -> usize {
        let d = usize::from;
        match self {
            Set::Theme => d(a.opt("bar", "theme") != b.opt("bar", "theme")),
            Set::Glass => d(a.glass != b.glass),
            Set::Accent => d((a.accent, a.accent2) != (b.accent, b.accent2)),
            Set::Edge => d(a.edge != b.edge),
            Set::Centering => d(a.centering != b.centering),
            Set::Size => d(a.size != b.size),
            Set::Margin => d(a.margin != b.margin),
            Set::Screens => d(a.screens != b.screens),
            Set::Visibility => d(a.visibility != b.visibility),
            Set::FileManager => d(a.file_manager != b.file_manager),
            Set::TaskManager => d(a.task_manager != b.task_manager),
            Set::Spotify => d(a.spotify != b.spotify),
            Set::Youtube => d(a.youtube != b.youtube),
            Set::Opt(owner, key) => d(a.opt(owner, key) != b.opt(owner, key)),
        }
    }

    fn reset(self, cfg: &mut Config) {
        let d = defaults();
        match self {
            Set::Theme => looks::apply_theme(cfg, d.opt("bar", "theme")),
            Set::Glass => cfg.glass = d.glass,
            Set::Accent => (cfg.accent, cfg.accent2) = (d.accent, d.accent2),
            Set::Edge => cfg.edge = d.edge,
            Set::Centering => cfg.centering = d.centering,
            Set::Size => cfg.size = d.size,
            Set::Margin => cfg.margin = d.margin,
            Set::Screens => cfg.screens = d.screens.clone(),
            Set::Visibility => cfg.visibility = d.visibility,
            Set::FileManager => cfg.file_manager.clone_from(&d.file_manager),
            Set::TaskManager => cfg.task_manager.clone_from(&d.task_manager),
            Set::Spotify => cfg.spotify = d.spotify,
            Set::Youtube => cfg.youtube = d.youtube,
            Set::Opt(owner, key) => cfg.set_opt(owner, key, d.opt(owner, key)),
        }
    }
}

pub(crate) struct Cat {
    pub(crate) name: &'static str,
    pub(crate) about: &'static str,
    pub(crate) glyph: &'static str,
    sets: &'static [Set],
}

const fn cat(name: &'static str, about: &'static str, glyph: &'static str, sets: &'static [Set]) -> Cat {
    Cat { name, about, glyph, sets }
}

pub(crate) const CATS: [&[Cat]; SECTS] = [
    &[],
    &[
        cat("Thème", "Un ensemble de réglages tout prêt pour la barre", "\u{E790}", &[Set::Theme]),
        cat(
            "Verre",
            "La transparence, le givre et la bordure du fond",
            "\u{E81E}",
            &[Set::Glass, Set::Opt("bar", "blur"), Set::Opt("bar", "saturation"), Set::Opt("bar", "border")],
        ),
        cat(
            "Forme",
            "Les coins, l'épaisseur, les marges et les cadres",
            "\u{E740}",
            &[Set::Opt("bar", "radius"), Set::Opt("bar", "thickness"), Set::Opt("bar", "padding"), Set::Opt("bar", "islands")],
        ),
        cat("Dimensions", "La taille de la barre et sa marge au bord", "\u{E73F}", &[Set::Size, Set::Margin]),
        cat("Accent", "Colore l'élément actif, les jauges et les badges", "\u{E706}", &[Set::Accent]),
    ],
    &[
        cat(
            "Ouverture des dossiers",
            "L'application qui ouvre les dossiers épinglés et les Téléchargements",
            "\u{E8B7}",
            &[Set::FileManager],
        ),
        cat("Gestionnaire des tâches", "L'application ouverte depuis le widget Utilisation et les menus", "\u{E9D9}", &[Set::TaskManager]),
        cat("Médias", "Les applications que suit le lecteur de musique", "\u{E8D6}", &[Set::Spotify, Set::Youtube]),
    ],
    &[
        cat("Position", "Le bord de l'écran et ce qui reste centré", "\u{E718}", &[Set::Edge, Set::Centering]),
        cat("Écrans", "Les écrans qui ont une barre", "\u{E7F4}", &[Set::Screens]),
        cat("Visibilité", "Quand la barre se montre", "\u{E7B3}", &[Set::Visibility]),
    ],
    &[
        cat(
            "Style",
            "La disposition du panneau, sa taille et sa place",
            "\u{E80A}",
            &[Set::Opt("controls", "center"), Set::Opt("controls", "scale"), Set::Opt("controls", "place")],
        ),
        cat("Éléments", "Ce que contient le panneau, dans l'ordre où il s'affiche", "\u{F0E2}", &[Set::Opt("controls", "items")]),
        cat(
            "Apparence",
            "Le fond du panneau, ses tuiles et ses curseurs",
            "\u{E790}",
            &[
                Set::Opt("controls", "opacity"),
                Set::Opt("controls", "corner"),
                Set::Opt("controls", "active"),
                Set::Opt("controls", "sliders"),
                Set::Opt("controls", "labels"),
                Set::Opt("controls", "status"),
            ],
        ),
        cat("Pied de panneau", "Les boutons sous le panneau, dans leur ordre", "\u{E8FD}", &[Set::Opt("controls", "footer")]),
    ],
    &[
        cat(
            "Style",
            "La disposition du menu, sa place et sa taille",
            "\u{E80A}",
            &[Set::Opt("startmenu", "style"), Set::Opt("startmenu", "place"), Set::Opt("startmenu", "scale")],
        ),
        cat(
            "Contenu",
            "Ce que le menu montre en plus de vos applications",
            "\u{E8FD}",
            &[
                Set::Opt("startmenu", "recents"),
                Set::Opt("startmenu", "media"),
                Set::Opt("startmenu", "agenda"),
                Set::Opt("startmenu", "weather"),
            ],
        ),
        cat("Apparence", "Le fond du menu et ses coins", "\u{E790}", &[Set::Opt("startmenu", "opacity"), Set::Opt("startmenu", "corner")]),
        cat(
            "Ouverture",
            "Ce qui ouvre le menu d'Atelier",
            "\u{E8A7}",
            &[Set::Opt("startmenu", "replace"), Set::Opt("startmenu", "winkey")],
        ),
    ],
    &[
        cat(
            "Fonctions",
            "Ce que la recherche trouve en plus de vos applications",
            "\u{E8FD}",
            &[
                Set::Opt("launcher", "suggest"),
                Set::Opt("launcher", "files"),
                Set::Opt("launcher", "where"),
                Set::Opt("launcher", "calc"),
                Set::Opt("launcher", "actions"),
                Set::Opt("launcher", "online"),
                Set::Opt("launcher", "web"),
            ],
        ),
        cat(
            "Apparence",
            "Sa largeur, son fond et ses coins",
            "\u{E790}",
            &[Set::Opt("launcher", "width"), Set::Opt("launcher", "opacity"), Set::Opt("launcher", "corner")],
        ),
        cat("Raccourci", "Les touches qui ouvrent la barre de recherche", "\u{E765}", &[Set::Opt("launcher", "keys")]),
    ],
];

pub(crate) fn defaults() -> &'static Config {
    static DEFAULTS: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
    DEFAULTS.get_or_init(Config::default)
}

// The control centre's own settings belong to its module, not to the Contrôles item.
pub(crate) const CENTRE_KEYS: [&str; 11] =
    ["center", "items", "footer", "place", "scale", "opacity", "corner", "active", "sliders", "labels", "status"];

fn owner_changes(owner: &str, a: &Config, b: &Config) -> usize {
    let own = |key: &str| !(owner == "controls" && CENTRE_KEYS.contains(&key));
    config::options_of(owner).iter().filter(|o| own(o.key) && a.opt(owner, o.key) != b.opt(owner, o.key)).count()
}

fn looks_changes(a: &Config, b: &Config) -> usize {
    a.folder_looks.iter().filter(|(k, v)| b.folder_looks.get(*k) != Some(*v)).count()
        + b.folder_looks.keys().filter(|k| !a.folder_looks.contains_key(*k)).count()
}

const APPS_SETS: [Set; 2] = [Set::Opt("bar", "selection"), Set::Opt("bar", "icon")];

pub(crate) fn pending(page: usize, a: &Config, b: &Config) -> usize {
    if page != WIDGETS {
        return CATS[page].iter().flat_map(|c| c.sets).map(|s| s.changes(a, b)).sum();
    }
    let owners = Widget::ALL.iter().map(|w| w.key()).chain(["clock", "start"]).map(|o| owner_changes(o, a, b)).sum::<usize>();
    let apps = APPS_SETS.iter().map(|s| s.changes(a, b)).sum::<usize>();
    usize::from(a.layout != b.layout)
        + owners
        + apps
        + usize::from(a.clock_seconds != b.clock_seconds)
        + usize::from(a.sound_compact != b.sound_compact)
        + looks_changes(a, b)
}

fn item_pending(item: Item, a: &Config, b: &Config) -> bool {
    let own = options::owner(item).is_some_and(|o| owner_changes(o, a, b) > 0);
    own || match item {
        Item::Apps => APPS_SETS.iter().any(|s| s.changes(a, b) > 0),
        Item::Clock => a.clock_seconds != b.clock_seconds,
        Item::Widget(Widget::Sound) => a.sound_compact != b.sound_compact,
        Item::Widget(Widget::Folders) => looks_changes(a, b) > 0,
        _ => false,
    }
}

pub(crate) fn reset(cfg: &mut Config, leaf: Leaf) {
    match leaf {
        Leaf::Cat(page, i) => {
            for set in CATS[page].get(i).map_or(&[][..], |c| c.sets) {
                set.reset(cfg);
            }
        }
        Leaf::Item(item) => items::restore(cfg, item),
    }
}

fn moved(was: &[Item], now: &[Item]) -> Vec<Item> {
    let (n, m) = (was.len(), now.len());
    let mut run = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            run[i][j] = if was[i] == now[j] { run[i + 1][j + 1] + 1 } else { run[i + 1][j].max(run[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while j < m {
        if i < n && was[i] == now[j] {
            (i, j) = (i + 1, j + 1);
        } else if i < n && run[i + 1][j] >= run[i][j + 1] {
            i += 1;
        } else {
            out.push(now[j]);
            j += 1;
        }
    }
    out
}

impl App {
    fn summary(&self, tile: Tile) -> String {
        let cfg = &self.s.cfg;
        let name = |owner: &str, key: &str| t(looks::chosen_name(owner, key, cfg)).to_owned();
        let px = |key: &str| cfg.opt("bar", key).parse::<f32>().unwrap_or(0.0).round() as i32;
        let app = |role: Role| {
            self.app_name(
                role,
                match role {
                    Role::FileManager => &cfg.file_manager,
                    Role::TaskManager => &cfg.task_manager,
                },
            )
        };
        let either = |on: bool, yes: &'static str, no: &'static str| t(if on { yes } else { no }).to_owned();
        match tile {
            Tile::Add => t("Widgets et séparateurs").to_owned(),
            Tile::Item(item) => match options::owner(item).filter(|&o| !options::values(o, "style").is_empty()) {
                Some(owner) => name(owner, "style"),
                None => match item {
                    Item::Start => name("start", "icon"),
                    Item::Clock => either(cfg.clock_seconds, "Avec les secondes", "Sans les secondes"),
                    Item::Apps => format!("{} · {} px", name("bar", "selection"), px("icon")),
                    Item::Separator(_) => t("Une fine ligne").to_owned(),
                    Item::Widget(Widget::Sound) => format!(
                        "{} : {}",
                        t("Mode compact"),
                        Seg::Compact.label(Seg::Compact.chosen(&self.s).unwrap_or(0), &self.s).to_lowercase()
                    ),
                    Item::Widget(Widget::Folders) => name("folders", "open").split(" (").next().unwrap_or_default().to_owned(),
                    Item::Widget(Widget::WorldClock) => name("worldclock", "zone"),
                    Item::Widget(Widget::Notifications) => either(cfg.flag("notifications", "badge"), "Avec le nombre", "Sans le nombre"),
                    Item::Widget(Widget::Controls) => either(cfg.flag("controls", "tray"), "Avec le chevron", "Sans le chevron"),
                    Item::Widget(_) => String::new(),
                },
            },
            Tile::Cat(i) => match (self.sect(), i) {
                (CC_SECT, k) => self.cc_summary(k),
                (START_SECT, k) => self.start_summary(k),
                (LAUNCHER_SECT, k) => self.launcher_summary(k),
                (APPARENCE, 0) if looks::theme_custom(cfg) => format!("{} · {}", name("bar", "theme"), t("personnalisé")),
                (APPARENCE, 0) => name("bar", "theme"),
                (APPARENCE, 1) => {
                    format!("{} · {} {} px", Slide::Glass.label(fraction(cfg.glass, Slide::Glass.range())), t("givre"), px("blur"))
                }
                (APPARENCE, 2) => format!(
                    "{} {} · {} px{}",
                    t("Arrondi"),
                    px("radius"),
                    px("thickness"),
                    if cfg.flag("bar", "islands") { format!(" · {}", t("cadres")) } else { String::new() }
                ),
                (APPARENCE, 3) => format!("{} % · {} {} px", (cfg.size * 100.0).round() as i32, t("marge"), cfg.margin.round() as i32),
                (APPARENCE, _) => t(looks::accent_name(cfg)).to_owned(),
                (APPLICATIONS, 0) => app(Role::FileManager),
                (APPLICATIONS, 1) => app(Role::TaskManager),
                (APPLICATIONS, _) => {
                    let on: Vec<&str> =
                        [(cfg.spotify, "Spotify"), (cfg.youtube, "YouTube")].into_iter().filter_map(|(on, n)| on.then_some(n)).collect();
                    if on.is_empty() { t("Aucun lecteur").to_owned() } else { on.join(" · ") }
                }
                (_, 0) => format!(
                    "{} · {}",
                    cfg.edge.label(),
                    t(match cfg.centering {
                        Centering::Clock => "horloge au milieu",
                        Centering::Bar => "barre au milieu",
                        Centering::Smart => "centrage intelligent",
                    })
                ),
                (_, 1) => match &cfg.screens {
                    Screens::Primary => t("Écran principal").to_owned(),
                    Screens::All => t("Tous les écrans").to_owned(),
                    Screens::Only(names) => format!("{} {}", names.len(), t("écrans choisis")),
                },
                _ => cfg.visibility.label().to_owned(),
            },
        }
    }

    pub(crate) fn tally(&mut self) {
        let (cfg, saved) = (&self.s.cfg, &self.s.saved);
        for (page, n) in self.counts.iter_mut().enumerate() {
            *n = pending(page, cfg, saved);
        }
        let n = self.counts.iter().sum::<usize>();
        self.pending_all = if n == 0 && cfg != saved { 1 } else { n };
        let says = format!("{} {}", self.pending_all, if self.pending_all > 1 { t("modifications") } else { t("modification") });
        let w = self.fonts.width(&says, &self.fonts.strong_sm).ceil();
        self.says = (says, w);
        self.reset_live = self.leaf().is_some_and(|l| self.resettable(l));
        self.moved = moved(&self.s.saved.layout, &self.s.cfg.layout);
        let tiles = (0..self.tile_count()).filter_map(|i| self.tile_at(i));
        let (dots, says): (Vec<bool>, Vec<String>) = tiles
            .map(|tile| {
                let dot = match tile {
                    Tile::Add => false,
                    Tile::Item(item) => item_pending(item, &self.s.cfg, &self.s.saved) || self.moved.contains(&item),
                    Tile::Cat(i) => {
                        CATS[self.sect()].get(i).is_some_and(|c| c.sets.iter().any(|s| s.changes(&self.s.cfg, &self.s.saved) > 0))
                    }
                };
                (dot, self.summary(tile))
            })
            .unzip();
        (self.tile_dots, self.tile_says) = (dots, says);
    }
}
