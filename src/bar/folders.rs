//! Icons of the pinned folders and the bin, the Start picture, the folder picker.

use super::*;

pub(in crate::bar) struct IconsRead {
    pub(in crate::bar) px: u32,
    pub(in crate::bar) icons: Vec<(String, Option<Icon>)>,
    pub(in crate::bar) trash: Option<(Icon, Icon)>,
}

impl Bar {
    pub(in crate::bar) fn refresh_folders(&mut self) {
        let folders = pins::folders();
        if folders.iter().map(|f| (&f.lnk, f.downloads)).ne(self.folders.iter().map(|f| (&f.lnk, f.downloads))) {
            self.folders = folders;
            self.load_folder_icons();
            self.sync(true);
        }
    }

    pub(in crate::bar) fn load_folder_icons(&mut self) {
        let px = ((self.styles.look.icon * 1.3).min(BTN - 2.0) * self.place.size * self.scale()).ceil() as u32;
        let looks = &self.styles.folder_looks;
        let name = |lnk: &str| std::path::Path::new(lnk).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let want: Vec<(String, Option<(String, String)>)> =
            self.folders.iter().map(|f| (f.lnk.clone(), looks.get(&name(&f.lnk)).cloned())).collect();
        if self.icons_for.as_ref().is_some_and(|(w, p)| *w == want && *p == px) {
            return;
        }
        self.icons_for = Some((want.clone(), px));
        let (out, bar) = (self.icons_box.clone(), self.hwnd.0 as isize);
        let _ = std::thread::Builder::new().name("folder icons".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            let icons = want
                .iter()
                .map(|(lnk, look)| (lnk.clone(), pins::folder_icon(lnk, look.as_ref().map(|(i, c)| (i.as_str(), c.as_str())), px)))
                .collect();
            let trash = shell::recycle_bin_icons(px);
            if let Ok(mut b) = out.lock() {
                *b = Some(IconsRead { px, icons, trash });
            }
            unsafe { _ = PostMessageW(Some(HWND(bar as _)), WM_FOLDER_ICONS, WPARAM(0), LPARAM(0)) };
            if com {
                unsafe { CoUninitialize() };
            }
        });
    }

    pub(in crate::bar) fn take_folder_icons(&mut self) {
        let Some(read) = self.icons_box.lock().ok().and_then(|mut b| b.take()) else { return };
        if self.icons_for.as_ref().is_none_or(|(_, px)| *px != read.px) {
            return;
        }
        self.folder_icons = read.icons.into_iter().filter_map(|(lnk, icon)| Some((lnk, Rc::new(icon?)))).collect();
        if let Some((empty, full)) = read.trash {
            self.trash_icons = Some((Rc::new(empty), Rc::new(full)));
        }
        self.redraw();
    }

    pub(in crate::bar) fn load_start_picture(&mut self) {
        let path = &self.styles.start_image;
        if self.styles.look.start != paint::StartIcon::Custom || path.is_empty() {
            self.start_pic = None;
            return;
        }
        let (px, stamp) = (icon_px(self.place), picture::stamp(path));
        if self.start_pic.as_ref().is_some_and(|(p, s, x, _)| p == path && Some(*s) == stamp && *x == px) {
            return;
        }
        self.start_pic = stamp.zip(picture::picture(path, px)).map(|(s, icon)| (path.clone(), s, px, Rc::new(icon)));
        self.redraw();
    }

    pub(in crate::bar) fn on_trash(&self, x: f32, y: f32) -> bool {
        self.targets.iter().filter(|s| self.scene.elem(s).key == Key::Trash).any(|s| x >= s.x && x < s.x + s.w) && {
            let (top, bottom) = self.styles.look.body();
            (top..bottom).contains(&y)
        }
    }

    pub(in crate::bar) fn hover_trash(&mut self, on: bool) {
        if on == self.trash_drop {
            return;
        }
        self.trash_drop = on;
        let h = self.hover_fx.entry(Hover::Elem(Key::Trash)).or_insert_with(|| Value::new(0.0, Spring::HOVER));
        h.set(if on { 1.0 } else { 0.0 });
        self.kick();
    }

    pub(in crate::bar) fn pick_folder(&self) {
        let bar = self.hwnd.0 as isize;
        let title = t("Épingler un dossier");
        let _ = std::thread::Builder::new().name("pick folder".into()).spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            if pins::pick_folder(title) {
                unsafe { _ = PostMessageW(Some(HWND(bar as _)), WM_PICKED, WPARAM(0), LPARAM(0)) };
            }
            if com {
                unsafe { CoUninitialize() };
            }
        });
    }
}
