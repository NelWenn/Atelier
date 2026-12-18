//! Entry point: the bar, or --settings, --open (bar + settings), --uninstall [--quiet], --restore, --monitor <device> (another screen).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bar;
mod gfx;
mod motion;
mod settings;
mod sys;

fn main() -> windows::core::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--settings") => settings::run(),
        Some("--open") => {
            sys::install::open();
            Ok(())
        }
        Some("--uninstall") => {
            sys::install::uninstall(args.next().as_deref() == Some("--quiet"));
            Ok(())
        }
        Some("--restore") => {
            sys::shell::restore_native_taskbar();
            Ok(())
        }
        Some("--monitor") => args.next().map_or(Ok(()), |device| bar::run(Some(device))),
        _ => bar::run(None),
    }
}
