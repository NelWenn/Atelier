//! Windows shell integration: the native taskbar, shell shortcuts, icons, the Recycle Bin, file menus.

mod actions;
mod icons;
mod menu;
mod recycle_bin;
mod taskbar;
mod winkey;

pub use actions::{
    claim_foreground, next_keyboard_layout, open_cast, open_notification_center, open_quick_settings, open_search, open_settings_app,
    open_start, open_tray_overflow, open_uri, open_volume_mixer, open_widgets, show_desktop,
};
pub use icons::{icon_pixels, known_icon, recycle_bin_icons, shell_icon, tint_icon};
pub use menu::{context_menu, drag_out, menu_message};
pub use recycle_bin::{empty_recycle_bin, open_recycle_bin, recycle_bin_items, recycle_bin_target, unwatch, watch_recycle_bin};
pub use taskbar::{
    AppBar, TaskbarGuard, enforce_hidden, guard_native_taskbar, hide_native_taskbar, install_crash_guard, restore_native_taskbar, strip,
    taskbar_created_message,
};
pub use winkey::WinKey;
