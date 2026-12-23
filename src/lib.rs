#![forbid(unsafe_code)]

mod cache;
pub mod clipboard;
pub mod config;
mod icons;
mod image;
pub mod wallpaper;

/// The desktop-entry and icon searches must see the same XDG exports. A Nix
/// session may put the system profile after many package-specific prefixes.
fn data_dirs() -> Vec<std::path::PathBuf> {
    use std::{env, path::PathBuf};
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    let extra = env::var_os("XDG_DATA_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs = Vec::new();
    for dir in home
        .into_iter()
        .chain(env::split_paths(&extra))
        .filter(|p| p.is_absolute())
    {
        if !dirs.contains(&dir) {
            dirs.push(dir);
            if dirs.len() == 64 {
                break;
            }
        }
    }
    dirs
}

pub mod launcher;
pub mod layout;

pub mod backend;
pub mod ipc;
pub mod preview;
pub mod render;
pub mod theme;
pub mod ui;
pub mod wayland;
