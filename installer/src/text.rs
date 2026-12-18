//! The installer's texts, in French or English after Windows' display language.

pub struct Text {
    pub window: &'static str,
    pub tagline: &'static str,
    pub note: &'static str,
    pub startup: &'static str,
    pub install: &'static str,
    pub installing: &'static str,
    pub cancel: &'static str,
    pub failed: &'static str,
    pub busy: &'static str,
}

const FR: Text = Text {
    window: "Installation d'Atelier",
    tagline: "Une barre des tâches flottante et entièrement personnalisable pour Windows 11",
    note: "Atelier remplace la barre des tâches tant qu'il est lancé. Vous pouvez le quitter depuis ses réglages.",
    startup: "Lancer Atelier au démarrage de Windows",
    install: "Installer",
    installing: "Installation…",
    cancel: "Annuler",
    failed: "L'installation d'Atelier a échoué.",
    busy: "est encore utilisé",
};

const EN: Text = Text {
    window: "Atelier Setup",
    tagline: "A floating, fully customisable taskbar for Windows 11",
    note: "Atelier replaces the taskbar while it runs. You can quit it from its settings.",
    startup: "Start Atelier with Windows",
    install: "Install",
    installing: "Installing…",
    cancel: "Cancel",
    failed: "Atelier Setup failed.",
    busy: "is still in use",
};

pub fn text() -> &'static Text {
    if french() { &FR } else { &EN }
}

fn french() -> bool {
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    id & 0x3FF == 0x0C // LANG_FRENCH
}
