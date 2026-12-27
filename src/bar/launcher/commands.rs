//! What the launcher does besides opening apps and files: the session, sound, folders, Windows' own settings.

use super::*;
use crate::bar::popups::menu::{ACTIVITY, BELL, CLOCK, DESKTOP, DOC, FOLDER, GEAR, KEYBOARD, NEXT, PLAY, PREV, SPEAKER, TRASH};
use icon::{BATTERY, BLUETOOTH, GLOBE, LAPTOP, LEAF, LOCK, MIXER, MOON, PERSON, POWER, RESTART, SUN, WIFI};

#[derive(Clone, Copy)]
pub(super) enum Run {
    Do(fn(&mut Bar)),
    // Asks first.
    Sure(fn(&mut Bar)),
    Open(&'static str),
    // A page of Windows' settings.
    Page(&'static str),
}

pub(super) struct Command {
    pub id: &'static str,
    pub name: &'static str,
    // Other words that find it, in both languages.
    words: &'static str,
    pub glyph: &'static str,
    pub run: Run,
}

const fn cmd(id: &'static str, name: &'static str, words: &'static str, glyph: &'static str, run: Run) -> Command {
    Command { id, name, words, glyph, run }
}

use Run::*;

pub(super) const COMMANDS: &[Command] = &[
    cmd("lock", "Verrouiller la session", "lock", LOCK, Do(|_| power::lock())),
    cmd("sleep", "Mettre en veille", "veille sleep suspend", MOON, Do(|_| power::sleep())),
    cmd("restart", "Redémarrer le PC", "restart reboot", RESTART, Sure(|_| power::restart())),
    cmd("off", "Arrêter le PC", "eteindre shut down power off", POWER, Sure(|_| power::shut_down())),
    cmd("tasks", "Gestionnaire des tâches", "task manager processus", ACTIVITY, Do(|b| apps::open_task_manager(&b.config.task_manager))),
    cmd("desktop", "Afficher le bureau", "show desktop", DESKTOP, Do(|_| shell::show_desktop())),
    cmd("atelier", "Réglages d'Atelier", "atelier settings parametres", GEAR, Do(|_| shell::open_settings_app())),
    cmd("mute", "Couper ou rétablir le son", "mute muet volume son", SPEAKER, Do(|b| b.click(Hit::SoundIcon))),
    cmd("mixer", "Mélangeur de volume", "mixer son", MIXER, Do(|_| shell::open_volume_mixer())),
    cmd("play", "Lecture ou pause", "play pause musique music", PLAY, Do(|b| b.media.send(crate::sys::media::Command::TogglePlayPause))),
    cmd("next", "Morceau suivant", "next song musique", NEXT, Do(|b| b.media.send(crate::sys::media::Command::Next))),
    cmd("previous", "Morceau précédent", "previous song musique", PREV, Do(|b| b.media.send(crate::sys::media::Command::Previous))),
    cmd("bin", "Ouvrir la corbeille", "corbeille recycle bin trash poubelle", TRASH, Do(|_| shell::open_recycle_bin())),
    cmd("empty", "Vider la corbeille", "corbeille empty recycle bin trash poubelle", TRASH, Do(|_| post(WM_EMPTY_TRASH))),
    cmd("downloads", "Téléchargements", "downloads", FOLDER, Open("shell:Downloads")),
    cmd("documents", "Documents", "", FOLDER, Open("shell:Personal")),
    cmd("pictures", "Images", "photos pictures", FOLDER, Open("shell:My Pictures")),
    cmd("music", "Musique", "music", FOLDER, Open("shell:My Music")),
    cmd("videos", "Vidéos", "movies films", FOLDER, Open("shell:My Video")),
    cmd("files", "Fichiers du bureau", "bureau desktop", FOLDER, Open("shell:Desktop")),
    cmd("home", "Dossier personnel", "home profile user", FOLDER, Open("shell:Profile")),
    cmd("pc", "Ce PC", "this pc ordinateur computer disques drives", LAPTOP, Open("shell:MyComputerFolder")),
    cmd("startup", "Dossier de démarrage", "startup folder", FOLDER, Open("shell:Startup")),
    cmd("settings", "Paramètres de Windows", "settings reglages", GEAR, Page("")),
    cmd("display", "Écran et affichage", "display screen resolution luminosite brightness", SUN, Page("display")),
    cmd("sound", "Son", "sound audio haut parleur micro speaker", SPEAKER, Page("sound")),
    cmd("notifications", "Notifications", "focus ne pas deranger do not disturb", BELL, Page("notifications")),
    cmd("power", "Alimentation et batterie", "power battery energie veille", BATTERY, Page("powersleep")),
    cmd("storage", "Stockage", "storage disque espace disk space", DOC, Page("storagesense")),
    cmd("bluetooth", "Bluetooth et appareils", "devices casque", BLUETOOTH, Page("bluetooth")),
    cmd("printers", "Imprimantes et scanners", "printers imprimer print", DOC, Page("printers")),
    cmd("mouse", "Souris", "mouse pointeur pointer", GEAR, Page("mousetouchpad")),
    cmd("typing", "Saisie au clavier", "keyboard typing", KEYBOARD, Page("typing")),
    cmd("wifi", "Wi-Fi", "wifi reseau network internet", WIFI, Page("network-wifi")),
    cmd("network", "Réseau et Internet", "network ethernet", GLOBE, Page("network")),
    cmd("vpn", "VPN", "", LOCK, Page("network-vpn")),
    cmd("wallpaper", "Arrière-plan du bureau", "fond d ecran wallpaper background", DESKTOP, Page("personalization-background")),
    cmd("colors", "Couleurs et mode sombre", "dark mode theme clair light accent colors", MOON, Page("colors")),
    cmd("night", "Éclairage nocturne", "night light", MOON, Page("nightlight")),
    cmd("apps", "Applications installées", "installed apps desinstaller uninstall programmes", GEAR, Page("appsfeatures")),
    cmd("defaults", "Applications par défaut", "default apps navigateur browser", GEAR, Page("defaultapps")),
    cmd("autostart", "Applications au démarrage", "startup apps", GEAR, Page("startupapps")),
    cmd("account", "Votre compte", "account user utilisateur", PERSON, Page("yourinfo")),
    cmd("date", "Date et heure", "time clock horloge", CLOCK, Page("dateandtime")),
    cmd("language", "Langue et région", "language region", GLOBE, Page("regionlanguage")),
    cmd("update", "Windows Update", "mise a jour", RESTART, Page("windowsupdate")),
    cmd("privacy", "Confidentialité et sécurité", "privacy security", LOCK, Page("privacy")),
    cmd("access", "Accessibilité", "accessibility", LEAF, Page("easeofaccess")),
    cmd("about", "Informations système", "about system version nom du pc", LAPTOP, Page("about")),
];

impl Command {
    pub fn rank(&self, query: &str) -> Option<u8> {
        source::rank(&format!("{}{} ", folded(t(self.name)), self.words), query).filter(|r| *r != 3)
    }

    pub fn is_page(&self) -> bool {
        matches!(self.run, Page(_))
    }

    pub fn opens(&self) -> bool {
        matches!(self.run, Page(_) | Open(_))
    }
}
