//! Per-widget options, stored as "owner.key=value", and the bar's theme presets.

use super::Config;
use super::file::line;
use OptKind::*;

pub struct Opt {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: OptKind,
    pub default: &'static str,
}

pub enum OptKind {
    Choice(&'static [(&'static str, &'static str)]),
    Toggle,
    Text,
    Range(f32, f32, f32, &'static str), // min, max, step, unit
}

const fn opt(key: &'static str, label: &'static str, kind: OptKind, default: &'static str) -> Opt {
    Opt { key, label, kind, default }
}

const METRICS: &[(&str, &str)] = &[
    ("gpu_temp", "Température GPU"),
    ("cpu", "Processeur"),
    ("ram", "Mémoire"),
    ("gpu", "Charge GPU"),
    ("disk", "Disque"),
    ("net", "Réseau"),
    ("none", "Aucune"),
];

const CLOCK_OPTS: &[Opt] = &[
    opt(
        "date",
        "Date",
        Choice(&[("short", "Courte (jeu. 17 déc.)"), ("long", "Longue (jeudi 17 décembre)"), ("none", "Sans date")]),
        "short",
    ),
    opt("h12", "Format 12 heures", Toggle, "false"),
];
const MUSIC_OPTS: &[Opt] = &[
    opt("style", "Affichage", Choice(&[("art", "Pochette"), ("mini", "Mini"), ("wide", "Étendu")]), "art"),
    opt("hover", "S'ouvre au survol", Toggle, "true"),
    opt("progress", "Barre de progression", Toggle, "true"),
];
const USAGE_OPTS: &[Opt] = &[
    opt(
        "style",
        "Affichage",
        Choice(&[("rings", "Anneaux"), ("bars", "Barres"), ("text", "Texte en ligne"), ("column", "Texte en colonne")]),
        "rings",
    ),
    opt("m1", "Mesure 1", Choice(METRICS), "gpu_temp"),
    opt("m2", "Mesure 2", Choice(METRICS), "cpu"),
    opt("m3", "Mesure 3", Choice(METRICS), "ram"),
];
const SOUND_OPTS: &[Opt] = &[opt("percent", "Afficher le pourcentage", Toggle, "false")];
const CONTROLS_OPTS: &[Opt] = &[
    opt("desktop", "Bouton Afficher le bureau", Toggle, "false"),
    opt("tray", "Chevron des tâches de fond", Toggle, "true"),
    opt(
        "center",
        "Centre de contrôle",
        Choice(&[("islands", "Îlots"), ("fluent", "Panneau Fluent"), ("strip", "Bande déroulante")]),
        "islands",
    ),
    // Ordered "key:size" pairs (CC_ITEMS); absent ones are hidden. Sizes only shape the islands grid.
    opt("items", "Éléments", Text, CC_DEFAULT),
    opt("footer", "Pied de panneau", Text, "battery,taskmanager,settings,lock,power"),
    opt(
        "place",
        "Position",
        Choice(&[("island", "Au-dessus de Contrôles"), ("bar", "Au centre de la barre"), ("corner", "Dans le coin de l'écran")]),
        "island",
    ),
    opt("scale", "Taille du panneau", Range(80.0, 120.0, 5.0, "%"), "100"),
    opt("opacity", "Opacité du fond", Range(20.0, 100.0, 1.0, "%"), "62"),
    opt("corner", "Arrondi du panneau", Range(8.0, 36.0, 1.0, "px"), "24"),
    opt("active", "Tuile active", Choice(&[("accent", "Accent"), ("soft", "Teinte légère"), ("white", "Blanc")]), "accent"),
    opt("sliders", "Curseurs", Choice(&[("thick", "Épais"), ("thin", "Fins")]), "thick"),
    opt("labels", "Noms sous les petites tuiles", Toggle, "true"),
    opt("status", "Détails sous les noms", Toggle, "true"),
];

/// One element of the control centre: what it is, what it does, and the sizes it can take in the islands grid.
pub struct CcItem {
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub sizes: &'static [&'static str],
}

const fn cc(key: &'static str, label: &'static str, about: &'static str, sizes: &'static [&'static str]) -> CcItem {
    CcItem { key, label, about, sizes }
}

// Grid cells (columns x rows) out of 4 columns: small 1x1, wide 2x1, large 2x2, tall 1x2, full 4x1.
const TOGGLE_SIZES: &[&str] = &["small", "wide", "large"];
const SLIDER_SIZES: &[&str] = &["full", "wide", "tall"];

pub const CC_ITEMS: &[CcItem] = &[
    cc("wifi", "Wi-Fi", "Active le Wi-Fi et liste les réseaux", TOGGLE_SIZES),
    cc("bluetooth", "Bluetooth", "Active le Bluetooth et montre l'appareil connecté", TOGGLE_SIZES),
    cc("airplane", "Mode avion", "Ouvre la page Mode avion de Windows", TOGGLE_SIZES),
    cc("hotspot", "Partage de connexion", "Partage la connexion avec d'autres appareils", TOGGLE_SIZES),
    cc("focus", "Concentration", "Lance une session du Pomodoro", TOGGLE_SIZES),
    cc("nightlight", "Éclairage nocturne", "Ouvre la page Éclairage nocturne de Windows", TOGGLE_SIZES),
    cc("energy", "Économiseur d'énergie", "Indique son état et ouvre sa page dans Windows", TOGGLE_SIZES),
    cc("accessibility", "Accessibilité", "Ouvre les options d'accessibilité de Windows", TOGGLE_SIZES),
    cc("cast", "Projeter", "Diffuse l'écran vers un autre appareil", TOGGLE_SIZES),
    cc("editbar", "Modifier la barre", "Ouvre les réglages d'Atelier", TOGGLE_SIZES),
    cc("brightness", "Luminosité", "Règle l'écran, s'il le permet", SLIDER_SIZES),
    cc("volume", "Volume", "Règle le son et la sortie audio", SLIDER_SIZES),
    cc("media", "Lecture en cours", "Titre, pochette et commandes de lecture", &["full", "large"]),
    cc("tray", "Applications en arrière-plan", "Les icônes de la zone de notification", &["full", "wide"]),
];

pub const CC_DEFAULT: &str = "wifi:wide,focus:large,bluetooth:wide,airplane:small,hotspot:small,nightlight:wide,\
     energy:small,accessibility:small,cast:wide,brightness:full,volume:full,media:full,tray:full";

/// The footer's elements, shown in the order of `controls.footer`.
pub const CC_FOOTER: &[(&str, &str, &str)] = &[
    ("battery", "Batterie", "Pourcentage et temps restant"),
    ("taskmanager", "Gestionnaire des tâches", "L'application choisie dans Applications"),
    ("settings", "Paramètres", "Les paramètres de Windows"),
    ("lock", "Verrouiller", "Verrouille la session"),
    ("power", "Alimentation", "Veille, redémarrer, arrêter"),
];
const FOLDERS_OPTS: &[Opt] = &[
    opt("trash", "Corbeille", Toggle, "true"),
    opt(
        "open",
        "Ouverture",
        Choice(&[("stack", "Éventail (derniers fichiers)"), ("grid", "Menu au-dessus"), ("manager", "Gestionnaire de fichiers")]),
        "stack",
    ),
    opt("sort", "Trier le contenu par", Choice(&[("date", "Date"), ("name", "Nom"), ("kind", "Type")]), "date"),
    opt("count", "Éléments affichés", Choice(&[("8", "8"), ("12", "12"), ("20", "20")]), "12"),
    opt("add", "Bouton « Ajouter un dossier »", Toggle, "true"),
];
const BAR_OPTS: &[Opt] = &[
    opt(
        "theme",
        "Thème",
        Choice(&[
            ("atelier", "Atelier"),
            ("clear", "Verre clair"),
            ("graphite", "Graphite"),
            ("midnight", "Minuit"),
            ("aurora", "Aurore"),
            ("flat", "Plat"),
        ]),
        "atelier",
    ),
    opt("blur", "Givre", Range(0.0, 60.0, 1.0, "px"), "30"),
    opt("saturation", "Saturation", Range(100.0, 200.0, 5.0, "%"), "170"),
    opt("border", "Bordure", Choice(&[("none", "Aucune"), ("subtle", "Discrète"), ("strong", "Marquée")]), "none"),
    opt("radius", "Arrondi des coins", Range(0.0, 31.0, 1.0, "px"), "18"),
    opt("thickness", "Épaisseur de la barre", Range(48.0, 80.0, 1.0, "px"), "62"),
    opt("icon", "Taille des icônes", Range(20.0, 40.0, 1.0, "px"), "28"),
    opt("padding", "Marges intérieures", Range(2.0, 14.0, 1.0, "px"), "6"),
    opt(
        "selection",
        "Style de sélection",
        Choice(&[
            ("glow", "Halo"),
            ("pill", "Pastille"),
            ("underline", "Soulignement"),
            ("lift", "Élévation seule"),
            ("ring", "Contour"),
            ("dot", "Point"),
            ("spotlight", "Projecteur"),
            ("tile", "Tuile"),
        ]),
        "glow",
    ),
    opt("islands", "Cadres des widgets ouverts", Toggle, "true"),
];
const START_OPTS: &[Opt] = &[
    opt(
        "icon",
        "Icône",
        Choice(&[
            ("windows", "Windows moderne"),
            ("win11", "Windows 11 d'origine"),
            ("atelier", "Compas Atelier"),
            ("grid", "Grille"),
            ("spark", "Étincelle"),
            ("dot", "Point"),
            ("ring", "Anneau"),
            ("hex", "Hexagone"),
            ("petals", "Pétales"),
            ("custom", "Image importée"),
        ]),
        "windows",
    ),
    opt("image", "Image importée", Text, ""),
    opt(
        "color",
        "Couleur",
        Choice(&[
            ("white", "Blanc"),
            ("accent", "Accent"),
            ("gradient", "Dégradé accent"),
            ("atelier", "Atelier"),
            ("orange", "Orange"),
            ("gold", "Or"),
            ("lime", "Citron vert"),
            ("green", "Vert"),
            ("mint", "Menthe"),
            ("teal", "Sarcelle"),
            ("sky", "Ciel"),
            ("softblue", "Bleu doux"),
            ("blue", "Bleu Windows"),
            ("indigo", "Indigo"),
            ("lavender", "Lavande"),
            ("purple", "Violet"),
            ("pink", "Rose"),
            ("red", "Rouge"),
            ("graphite", "Graphite"),
            ("g_windows", "Windows 11"),
            ("g_ocean", "Océan"),
            ("g_aurora", "Aurore"),
            ("g_candy", "Bonbon"),
            ("g_sunset", "Coucher de soleil"),
            ("g_fire", "Braise"),
            ("g_mint", "Menthe glaciale"),
            ("g_atelier", "Atelier"),
            ("g_rose", "Rose poudré"),
            ("g_silver", "Argent"),
        ]),
        "blue",
    ),
];
const STARTMENU_OPTS: &[Opt] = &[
    opt(
        "style",
        "Style",
        Choice(&[("classic", "Classique"), ("panes", "Deux volets"), ("pages", "Pages"), ("islands", "Îlots")]),
        "islands",
    ),
    opt(
        "place",
        "Position",
        Choice(&[("bar", "Au centre de la barre"), ("start", "Au-dessus du bouton Démarrer"), ("corner", "Dans le coin de l'écran")]),
        "bar",
    ),
    opt("scale", "Taille du menu", Range(80.0, 120.0, 5.0, "%"), "100"),
    opt("opacity", "Opacité du fond", Range(20.0, 100.0, 1.0, "%"), "62"),
    opt("corner", "Arrondi du menu", Range(8.0, 36.0, 1.0, "px"), "28"),
    opt("recents", "Fichiers récents", Toggle, "true"),
    opt("media", "Lecture en cours", Toggle, "true"),
    opt("agenda", "Calendrier", Toggle, "true"),
    opt("weather", "Météo", Toggle, "true"),
    opt("replace", "Remplacer le menu de Windows", Toggle, "true"),
    opt("winkey", "Ouvrir avec la touche Windows", Toggle, "true"),
];
const LAUNCHER_OPTS: &[Opt] = &[
    opt("on", "Barre de recherche", Toggle, "true"),
    opt("keys", "Raccourci", Choice(&[("win", "Win + Espace"), ("alt", "Alt + Espace"), ("ctrl", "Ctrl + Espace")]), "win"),
    opt("width", "Largeur", Range(560.0, 840.0, 20.0, "px"), "680"),
    opt("opacity", "Opacité du fond", Range(20.0, 100.0, 1.0, "%"), "62"),
    opt("corner", "Arrondi", Range(8.0, 32.0, 1.0, "px"), "24"),
    opt("suggest", "Suggestions à l'ouverture", Toggle, "true"),
    opt("files", "Fichiers et dossiers", Toggle, "true"),
    opt("where", "Où chercher", Choice(&[("home", "Dossiers personnels"), ("all", "Tous les disques")]), "home"),
    opt("calc", "Calculs et conversions", Toggle, "true"),
    opt("actions", "Actions et réglages de Windows", Toggle, "true"),
    opt("online", "Recherche sur le Web", Toggle, "true"),
    opt(
        "web",
        "Moteur de recherche",
        Choice(&[("google", "Google"), ("duckduckgo", "DuckDuckGo"), ("bing", "Bing"), ("qwant", "Qwant")]),
        "google",
    ),
];
const BATTERY_OPTS: &[Opt] = &[
    opt("style", "Affichage", Choice(&[("icon", "Pile"), ("ring", "Anneau"), ("percent", "Pourcentage")]), "icon"),
    opt("percent", "Afficher le pourcentage", Toggle, "true"),
    opt("hide_full", "Masquer une fois chargée sur secteur", Toggle, "false"),
];
const NETWORK_OPTS: &[Opt] = &[opt("style", "Affichage", Choice(&[("icon", "Icône"), ("speeds", "Débits montant et descendant")]), "icon")];
const DISK_OPTS: &[Opt] = &[
    opt("drive", "Lecteur", Text, "C"),
    opt("style", "Affichage", Choice(&[("ring", "Anneau"), ("bar", "Jauge"), ("text", "Espace libre")]), "ring"),
];
const TIMER_OPTS: &[Opt] = &[
    opt("style", "Affichage", Choice(&[("ring", "Anneau"), ("buddy", "Compagnon"), ("minimal", "Minimal")]), "ring"),
    opt(
        "work",
        "Travail",
        Choice(&[("15", "15 min"), ("20", "20 min"), ("25", "25 min"), ("30", "30 min"), ("45", "45 min"), ("50", "50 min")]),
        "25",
    ),
    opt("short", "Pause courte", Choice(&[("3", "3 min"), ("5", "5 min"), ("10", "10 min")]), "5"),
    opt("long", "Pause longue", Choice(&[("10", "10 min"), ("15", "15 min"), ("20", "20 min"), ("30", "30 min")]), "15"),
    opt("rounds", "Sessions avant la pause longue", Choice(&[("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6")]), "4"),
    opt("auto", "Enchaîner automatiquement", Toggle, "false"),
];
const NOTIFICATIONS_OPTS: &[Opt] = &[opt("badge", "Afficher le nombre", Toggle, "true")];
const WEATHER_OPTS: &[Opt] = &[
    opt(
        "style",
        "Affichage",
        Choice(&[("full", "Icône et température"), ("temp", "Température"), ("icon", "Icône"), ("scene", "Scène animée")]),
        "full",
    ),
    opt("animate", "Icônes animées", Toggle, "true"),
    opt("unit", "Unité", Choice(&[("c", "°C"), ("f", "°F")]), "c"),
    opt("city", "Ville (vide : position de Windows)", Text, ""),
];
const SEARCH_OPTS: &[Opt] = &[opt("style", "Affichage", Choice(&[("icon", "Icône"), ("pill", "Champ « Rechercher »")]), "icon")];
const WORLDCLOCK_OPTS: &[Opt] = &[
    opt(
        "zone",
        "Ville",
        Choice(&[
            ("Pacific Standard Time", "Los Angeles"),
            ("Eastern Standard Time", "New York"),
            ("GMT Standard Time", "Londres"),
            ("Romance Standard Time", "Paris"),
            ("Arabian Standard Time", "Dubaï"),
            ("India Standard Time", "Bombay"),
            ("China Standard Time", "Pékin"),
            ("Tokyo Standard Time", "Tokyo"),
            ("AUS Eastern Standard Time", "Sydney"),
        ]),
        "Eastern Standard Time",
    ),
    opt("label", "Nom affiché (vide : la ville)", Text, ""),
];
const KEYBOARD_OPTS: &[Opt] = &[opt("style", "Affichage", Choice(&[("code", "Code (FR)"), ("name", "Nom (Français)")]), "code")];

pub fn options_of(owner: &str) -> &'static [Opt] {
    match owner {
        "clock" => CLOCK_OPTS,
        "music" => MUSIC_OPTS,
        "usage" => USAGE_OPTS,
        "sound" => SOUND_OPTS,
        "controls" => CONTROLS_OPTS,
        "folders" => FOLDERS_OPTS,
        "battery" => BATTERY_OPTS,
        "network" => NETWORK_OPTS,
        "disk" => DISK_OPTS,
        "pomodoro" => TIMER_OPTS,
        "bar" => BAR_OPTS,
        "start" => START_OPTS,
        "startmenu" => STARTMENU_OPTS,
        "launcher" => LAUNCHER_OPTS,
        "notifications" => NOTIFICATIONS_OPTS,
        "weather" => WEATHER_OPTS,
        "search" => SEARCH_OPTS,
        "worldclock" => WORLDCLOCK_OPTS,
        "keyboard" => KEYBOARD_OPTS,
        _ => &[],
    }
}

pub fn theme_preset(theme: &str) -> &'static [(&'static str, &'static str)] {
    match theme {
        "clear" => {
            &[("blur", "40"), ("saturation", "140"), ("border", "subtle"), ("radius", "20"), ("selection", "pill"), ("glass", "0.05")]
        }
        "graphite" => {
            &[("blur", "24"), ("saturation", "110"), ("border", "subtle"), ("radius", "12"), ("selection", "underline"), ("glass", "0.5")]
        }
        "midnight" => {
            &[("blur", "36"), ("saturation", "180"), ("border", "strong"), ("radius", "22"), ("selection", "glow"), ("glass", "0.4")]
        }
        "aurora" => {
            &[("blur", "50"), ("saturation", "200"), ("border", "subtle"), ("radius", "26"), ("selection", "glow"), ("glass", "0.12")]
        }
        "flat" => &[("blur", "0"), ("saturation", "100"), ("border", "none"), ("radius", "6"), ("selection", "pill"), ("glass", "0.6")],
        _ => &[("blur", "30"), ("saturation", "170"), ("border", "none"), ("radius", "18"), ("selection", "glow"), ("glass", "0.2")],
    }
}

pub(super) fn valid(o: &Opt, value: &str) -> bool {
    match o.kind {
        OptKind::Choice(values) => values.iter().any(|(v, _)| *v == value),
        OptKind::Toggle => matches!(value, "true" | "false"),
        OptKind::Text => value.chars().count() <= 400,
        OptKind::Range(min, max, ..) => value.parse::<f32>().is_ok_and(|v| (min..=max).contains(&v)),
    }
}

impl Config {
    pub fn opt(&self, owner: &str, key: &str) -> &str {
        // The "owner.key" lookup key is built on the stack: options are read every frame.
        let n = owner.len() + 1 + key.len();
        let mut b = [0u8; 64];
        let hit = if n <= b.len() {
            b[..owner.len()].copy_from_slice(owner.as_bytes());
            b[owner.len()] = b'.';
            b[owner.len() + 1..n].copy_from_slice(key.as_bytes());
            self.opts.get(std::str::from_utf8(&b[..n]).unwrap_or(""))
        } else {
            self.opts.get(&format!("{owner}.{key}"))
        };
        match hit {
            Some(v) => v,
            None => options_of(owner).iter().find(|o| o.key == key).map_or("", |o| o.default),
        }
    }

    pub fn flag(&self, owner: &str, key: &str) -> bool {
        self.opt(owner, key) == "true"
    }

    pub fn set_opt(&mut self, owner: &str, key: &str, value: &str) {
        let Some(o) = options_of(owner).iter().find(|o| o.key == key) else { return };
        if value == o.default || !valid(o, value) {
            self.opts.remove(&format!("{owner}.{key}"));
        } else {
            self.opts.insert(format!("{owner}.{key}"), line(value));
        }
    }
}
