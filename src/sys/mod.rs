//! System services behind the bar: each one degrades to None or empty data, never panics.

pub mod apps;
pub mod audio;
pub mod config;
pub mod drop;
pub mod i18n;
pub mod install;
pub mod jumplist;
pub mod media;
pub mod notify;
pub mod picture;
pub mod pins;
pub mod screens;
pub mod shell;
pub mod sounds;
pub mod status;
pub mod tasks;
pub mod usage;
pub mod weather;

// Premultiplied BGRA, top-down rows, stride = width * 4.
#[derive(Clone)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
