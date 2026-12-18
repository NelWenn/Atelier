//! Colour swatches and gradients, and the looks of pinned folders.

pub const FOLDER_ICONS: &[(&str, &str)] = &[
    ("folder", "Dossier"),
    ("documents", "Documents"),
    ("downloads", "Téléchargements"),
    ("pictures", "Images"),
    ("music", "Musique"),
    ("videos", "Vidéos"),
    ("desktop", "Bureau"),
    ("onedrive", "OneDrive"),
    ("objects3d", "Objets 3D"),
    ("contacts", "Partagé"),
    ("searches", "Recherches"),
    ("zip", "Archive"),
    ("fonts", "Polices"),
    ("network", "Réseau"),
    ("history", "Historique"),
    ("done", "Terminé"),
    ("stack", "Collection"),
    ("explorer", "Explorateur"),
    ("favorites", "Favoris"),
    ("user", "Dossier personnel"),
    ("gallery", "Galerie"),
    ("computer", "Ce PC"),
    ("drive", "Disque"),
    ("cloud", "Nuage"),
    ("work", "Travail"),
    ("console", "Console"),
    ("private", "Privé"),
];

pub const FOLDER_COLORS: &[(&str, &str)] = &[
    ("auto", "Automatique"),
    ("blue", "Bleu"),
    ("orange", "Orange"),
    ("green", "Vert"),
    ("purple", "Violet"),
    ("pink", "Rose"),
    ("yellow", "Jaune"),
    ("gray", "Gris"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swatch {
    Solid([u8; 3]),
    Gradient([u8; 3], [u8; 3]),
}

pub const SWATCHES: &[(&str, &str, Swatch)] = &[
    ("atelier", "Atelier", Swatch::Solid([0xFF, 0x8A, 0x5C])),
    ("orange", "Orange", Swatch::Solid([0xFF, 0x9F, 0x1C])),
    ("gold", "Or", Swatch::Solid([0xF2, 0xC1, 0x4E])),
    ("lime", "Citron vert", Swatch::Solid([0xA3, 0xE0, 0x48])),
    ("green", "Vert", Swatch::Solid([0x4C, 0xC3, 0x8A])),
    ("mint", "Menthe", Swatch::Solid([0x5E, 0xE0, 0xB5])),
    ("teal", "Sarcelle", Swatch::Solid([0x00, 0xB7, 0xC3])),
    ("sky", "Ciel", Swatch::Solid([0x4C, 0xC2, 0xFF])),
    ("softblue", "Bleu doux", Swatch::Solid([0x7F, 0xB2, 0xFF])),
    ("blue", "Bleu Windows", Swatch::Solid([0x00, 0x78, 0xD4])),
    ("indigo", "Indigo", Swatch::Solid([0x63, 0x66, 0xF1])),
    ("lavender", "Lavande", Swatch::Solid([0xB6, 0x9C, 0xFF])),
    ("purple", "Violet", Swatch::Solid([0x9D, 0x4E, 0xDD])),
    ("pink", "Rose", Swatch::Solid([0xFF, 0x6B, 0x8B])),
    ("red", "Rouge", Swatch::Solid([0xE7, 0x48, 0x56])),
    ("graphite", "Graphite", Swatch::Solid([0x9A, 0xA0, 0xA6])),
    ("g_windows", "Windows 11", Swatch::Gradient([0x4C, 0xC2, 0xFF], [0x00, 0x67, 0xC0])),
    ("g_ocean", "Océan", Swatch::Gradient([0x00, 0xC6, 0xFB], [0x00, 0x5B, 0xEA])),
    ("g_aurora", "Aurore", Swatch::Gradient([0x00, 0xD2, 0xFF], [0x9D, 0x50, 0xBB])),
    ("g_candy", "Bonbon", Swatch::Gradient([0xFF, 0x6C, 0xAB], [0x73, 0x66, 0xFF])),
    ("g_sunset", "Coucher de soleil", Swatch::Gradient([0xFF, 0x7E, 0x5F], [0xFE, 0xB4, 0x7B])),
    ("g_fire", "Braise", Swatch::Gradient([0xF1, 0x27, 0x11], [0xF5, 0xAF, 0x19])),
    ("g_mint", "Menthe glaciale", Swatch::Gradient([0x00, 0xB0, 0x9B], [0x96, 0xC9, 0x3D])),
    ("g_atelier", "Atelier", Swatch::Gradient([0xFF, 0x8A, 0x5C], [0xFF, 0x4F, 0x8B])),
    ("g_rose", "Rose poudré", Swatch::Gradient([0xF4, 0xC4, 0xF3], [0xFC, 0x67, 0xFA])),
    ("g_silver", "Argent", Swatch::Gradient([0xE0, 0xE0, 0xE0], [0x8E, 0x9E, 0xAB])),
];

pub fn swatch(key: &str) -> Option<Swatch> {
    SWATCHES.iter().find(|(k, ..)| *k == key).map(|&(_, _, s)| s)
}

pub fn accent_of(s: Swatch) -> ([u8; 3], Option<[u8; 3]>) {
    match s {
        Swatch::Solid(c) => (c, None),
        Swatch::Gradient(a, b) => (a, Some(b)),
    }
}
