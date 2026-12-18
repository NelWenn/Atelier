//! Light and dark palettes, and the accent colour.

use super::*;

pub(crate) const WARNING: D2D1_COLOR_F = rgba(0.86, 0.32, 0.22, 1.0);

#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub(crate) text: D2D1_COLOR_F,
    pub(crate) muted: D2D1_COLOR_F,
    pub(crate) card: D2D1_COLOR_F,
    pub(crate) border: D2D1_COLOR_F,
    pub(crate) rule: D2D1_COLOR_F,
    pub(crate) hover: D2D1_COLOR_F,
    pub(crate) track: D2D1_COLOR_F,
    pub(crate) knob: D2D1_COLOR_F,
    pub(crate) knob_ring: D2D1_COLOR_F,
    pub(crate) toggle_off: D2D1_COLOR_F,
    pub(crate) knob_off: D2D1_COLOR_F,
    pub(crate) knob_on: D2D1_COLOR_F,
    pub(crate) seg_track: D2D1_COLOR_F,
    pub(crate) seg_thumb: D2D1_COLOR_F,
    pub(crate) seg_shadow: D2D1_COLOR_F,
    pub(crate) drawer: D2D1_COLOR_F,
    pub(crate) surface: D2D1_COLOR_F,
    pub(crate) tile: D2D1_COLOR_F,
    pub(crate) grid: D2D1_COLOR_F,
    pub(crate) dimension: D2D1_COLOR_F,
    pub(crate) danger: D2D1_COLOR_F,
    pub(crate) danger_bg: D2D1_COLOR_F,
    pub(crate) danger_border: D2D1_COLOR_F,
    pub(crate) button: D2D1_COLOR_F,
    pub(crate) button_border: D2D1_COLOR_F,
    pub(crate) well: D2D1_COLOR_F,
    pub(crate) sheet: D2D1_COLOR_F,
    pub(crate) sheet_solid: D2D1_COLOR_F,
}

pub(crate) const LIGHT: Pal = Pal {
    text: rgba(0.106, 0.106, 0.106, 1.0),
    muted: rgba(0.36, 0.36, 0.36, 1.0),
    card: rgba(1.0, 1.0, 1.0, 0.72),
    border: rgba(0.0, 0.0, 0.0, 0.075),
    rule: rgba(0.0, 0.0, 0.0, 0.07),
    hover: rgba(0.0, 0.0, 0.0, 0.045),
    track: rgba(0.0, 0.0, 0.0, 0.2),
    knob: rgba(1.0, 1.0, 1.0, 1.0),
    knob_ring: rgba(0.0, 0.0, 0.0, 0.14),
    toggle_off: rgba(0.0, 0.0, 0.0, 0.55),
    knob_off: rgba(0.0, 0.0, 0.0, 0.62),
    knob_on: rgba(1.0, 1.0, 1.0, 1.0),
    seg_track: rgba(0.0, 0.0, 0.0, 0.06),
    seg_thumb: rgba(1.0, 1.0, 1.0, 1.0),
    seg_shadow: rgba(0.0, 0.0, 0.0, 0.10),
    drawer: rgba(0.925, 0.933, 0.945, 1.0),
    surface: rgba(1.0, 1.0, 1.0, 1.0),
    tile: rgba(0.0, 0.0, 0.0, 0.03),
    grid: rgba(0.55, 0.7, 1.0, 0.13),
    dimension: rgba(0.184, 0.435, 0.839, 1.0),
    danger: rgba(0.706, 0.255, 0.059, 1.0),
    danger_bg: rgba(1.0, 0.965, 0.949, 1.0),
    danger_border: rgba(0.89, 0.761, 0.71, 1.0),
    button: rgba(1.0, 1.0, 1.0, 1.0),
    button_border: rgba(0.0, 0.0, 0.0, 0.13),
    well: rgba(0.0, 0.0, 0.0, 0.035),
    sheet: rgba(0.96, 0.96, 0.97, 0.7),
    sheet_solid: rgba(0.97, 0.97, 0.98, 0.98),
};

pub(crate) const DARK: Pal = Pal {
    text: rgba(1.0, 1.0, 1.0, 1.0),
    muted: rgba(0.773, 0.773, 0.773, 1.0),
    card: rgba(1.0, 1.0, 1.0, 0.055),
    border: rgba(1.0, 1.0, 1.0, 0.075),
    rule: rgba(1.0, 1.0, 1.0, 0.07),
    hover: rgba(1.0, 1.0, 1.0, 0.06),
    track: rgba(1.0, 1.0, 1.0, 0.3),
    knob: rgba(0.27, 0.27, 0.27, 1.0),
    knob_ring: rgba(1.0, 1.0, 1.0, 0.1),
    toggle_off: rgba(1.0, 1.0, 1.0, 0.6),
    knob_off: rgba(1.0, 1.0, 1.0, 0.8),
    knob_on: rgba(0.0, 0.0, 0.0, 0.9),
    seg_track: rgba(1.0, 1.0, 1.0, 0.05),
    seg_thumb: rgba(1.0, 1.0, 1.0, 0.13),
    seg_shadow: rgba(0.0, 0.0, 0.0, 0.25),
    drawer: rgba(0.118, 0.133, 0.145, 1.0),
    surface: rgba(0.153, 0.173, 0.184, 1.0),
    tile: rgba(1.0, 1.0, 1.0, 0.035),
    grid: rgba(0.55, 0.7, 1.0, 0.13),
    dimension: rgba(0.48, 0.65, 0.94, 1.0),
    danger: rgba(1.0, 0.62, 0.5, 1.0),
    danger_bg: rgba(1.0, 0.45, 0.3, 0.1),
    danger_border: rgba(1.0, 0.5, 0.35, 0.3),
    button: rgba(1.0, 1.0, 1.0, 0.06),
    button_border: rgba(1.0, 1.0, 1.0, 0.1),
    well: rgba(0.0, 0.0, 0.0, 0.18),
    sheet: rgba(0.13, 0.13, 0.14, 0.72),
    sheet_solid: rgba(0.15, 0.15, 0.16, 0.98),
};

pub(crate) fn apps_dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    read == ERROR_SUCCESS && light == 0
}

pub(crate) fn on_accent(c: D2D1_COLOR_F) -> D2D1_COLOR_F {
    if 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b > 0.6 { rgba(0.11, 0.05, 0.02, 1.0) } else { rgba(1.0, 1.0, 1.0, 1.0) }
}

impl App {
    pub(crate) fn set_theme(&mut self, dark: bool) {
        self.dark = dark;
        let on = i32::from(dark);
        unsafe { _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const i32 as _, 4) };
        self.chrome.get_mut().clear();
        self.arts.get_mut().clear();
    }

    pub(crate) fn pal(&self) -> &'static Pal {
        if self.dark { &DARK } else { &LIGHT }
    }

    pub(crate) fn accent(&self) -> D2D1_COLOR_F {
        if self.baking.get() {
            return rgb8(self.s.cfg.accent);
        }
        let [r, g, b] = self.accent.map(|v| v.get());
        rgba(r, g, b, 1.0)
    }

    pub(crate) fn accent_ink(&self) -> D2D1_COLOR_F {
        if self.dark { self.accent() } else { mix(self.accent(), rgba(0.0, 0.0, 0.0, 1.0), 0.3) }
    }
}
