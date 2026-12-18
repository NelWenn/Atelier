//! Atelier's own settings panel: language, saving, startup, about, quit.

use super::*;
use windows::Win32::System::Registry::{REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::core::HSTRING;

pub(crate) const SHEET_W: f32 = 380.0;
pub(crate) const GITHUB: &str = "https://github.com/NelWenn/Atelier";
const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_NAME: PCWSTR = w!("Atelier");
pub(crate) const SHEET: Spring = Spring { response: 0.36, damping: 0.92 };

pub(crate) fn arch_label() -> (&'static str, &'static str) {
    let exe = if cfg!(target_arch = "aarch64") { "ARM64" } else { "x64" };
    let (mut process, mut native) = (IMAGE_FILE_MACHINE::default(), IMAGE_FILE_MACHINE::default());
    let _ = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, Some(&mut native)) };
    let os = match native {
        IMAGE_FILE_MACHINE_ARM64 => "ARM64",
        IMAGE_FILE_MACHINE_AMD64 => "x64",
        _ => "?",
    };
    (exe, os)
}

pub(crate) fn sheet(left: f32, h: f32, s: &State) -> Layout {
    let top = TOP + PAD;
    let mut l = Layout {
        items: Vec::new(),
        x0: left + PAD + 4.0,
        x1: left + SHEET_W - PAD - 4.0,
        y: top,
        line: (0.0, 0.0, 0.0, 0.0),
        panel: None,
        grid: None,
    };
    let x1 = l.x1;
    l.heading("Réglages", "");
    l.items.push((rect(x1 - 34.0, top, x1, top + 34.0), El::Ctl(Ctl::CloseSheet)));
    l.panel("langue");
    l.line(Line::Caption("LANGUE"), 28.0);
    l.line(Line::Row("language"), 40.0);
    l.segs(Seg::Language, s);
    if Seg::Language.chosen(s) == Some(0) {
        l.line(Line::Says(Seg::Language, 0), 30.0);
    }
    l.panel("general");
    l.line(Line::Caption("GÉNÉRAL"), 28.0);
    l.line(Line::Text("Enregistrer immédiatement", "", false), 40.0);
    l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Instant));
    l.line(Line::Note("Chaque changement s'applique tout de suite à la barre"), 34.0);
    l.ruled(Line::Text("Lancer Atelier au démarrage de Windows", "", false), 44.0, true);
    l.ctl(40.0, 28.0, 0.0, Ctl::Toggle(Flag::Startup));
    l.panel("apropos");
    l.line(Line::Caption("À PROPOS"), 28.0);
    l.line(Line::About, 66.0);
    l.line(Line::Text("by NelWenn", "", false), 30.0);
    l.line(Line::Row("github"), 36.0);
    l.full(30.0, Ctl::Link);
    l.close();
    l.y = (h - PAD - 44.0).max(l.y);
    l.line(Line::Row("quit"), 44.0);
    l.full(38.0, Ctl::Quit);
    l
}

pub(crate) fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}

pub(crate) fn start_with_windows(on: bool) {
    unsafe {
        if !on {
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME);
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let command: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain([0]).collect();
        _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, REG_SZ.0, Some(command.as_ptr() as _), (command.len() * 2) as u32);
    }
}

pub(crate) fn open_github() {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(GITHUB), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
}

pub(crate) fn quit(window: HWND) {
    let mut after = None;
    while let Ok(bar) = unsafe { FindWindowExW(None, after, w!("AtelierBar"), PCWSTR::null()) } {
        unsafe { _ = PostMessageW(Some(bar), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        after = Some(bar);
    }
    unsafe { _ = DestroyWindow(window) };
}

impl App {
    pub(crate) fn open_sheet(&mut self, open: bool) {
        if self.sheet_open != open && self.carry.is_none() && self.pressed.is_none() {
            self.sheet_open = open;
            if open {
                self.startup = starts_with_windows();
                self.end_edit(false);
                self.s.menu = None;
                self.open_panel(false);
            }
            self.update_hover();
            self.changed();
        }
    }

    pub(crate) fn sheet_hit(&self, x: f32, y: f32) -> Option<Hit> {
        if x < self.dims().0 - SHEET_W {
            return Some(Hit::Scrim);
        }
        let l = self.prefs_laid.as_ref()?;
        l.items.iter().find(|(r, el)| matches!(el, El::Ctl(_)) && inside(r, x, y)).and_then(|&(_, el)| match el {
            El::Ctl(c) => Some(Hit::Ctl(c)),
            _ => None,
        })
    }

    pub(crate) fn draw_sheet(&self, p: &Paint) {
        let k = self.sheet.get();
        let (w, h) = self.dims();
        let left = w - SHEET_W * k;
        let px = self.dpi / 96.0;
        let glass = rect(left, TOP, w + 20.0, h + 20.0);
        let pal = self.pal();
        let frosted = self.frost.as_ref().is_some_and(|_| k > 0.002);
        if let Some(frost) = &self.frost {
            let r = rect(glass.left * px, glass.top * px, glass.right * px, glass.bottom * px);
            frost.sheet(r, 16.0 * px, pal.sheet, k > 0.002);
        }
        if k <= 0.002 {
            return;
        }
        p.transform(Matrix3x2::identity());
        p.fill(rect(0.0, TOP, w, h), 0.0, rgba(0.0, 0.0, 0.0, 0.3 * k.clamp(0.0, 1.0)));
        unsafe { p.ctx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY) };
        p.fill(glass, 16.0, if frosted { rgba(0.0, 0.0, 0.0, 0.0) } else { pal.sheet_solid });
        unsafe { p.ctx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER) };
        p.outline(glass, 16.0, pal.border);
        let Some(l) = &self.prefs_laid else { return };
        let dx = left - (w - SHEET_W);
        let mut i = 0;
        while i < l.items.len() {
            let n = 1 + l.items[i + 1..].iter().take_while(|(_, e)| matches!(e, El::Ctl(_))).count();
            let block = &l.items[i..i + n];
            if let El::Ctl(c) = block[0].1 {
                self.draw_ctl(p, c, block[0].0, (dx, 0.0), self.accent());
            } else {
                self.draw_block(p, (dx, 0.0), block, None, false);
            }
            i += n;
        }
        p.transform(Matrix3x2::identity());
    }
}
