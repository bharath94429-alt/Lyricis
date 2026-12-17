#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]
#![allow(dead_code)]

pub mod fonts;
pub mod shared;

#[cfg(target_os = "windows")]
mod apple_ui;
#[cfg(target_os = "windows")]
mod audio_wasapi;
#[cfg(target_os = "windows")]
mod control_panel;
#[cfg(target_os = "windows")]
mod gfx_d3d11;
#[cfg(target_os = "windows")]
mod glyph_atlas;
#[cfg(target_os = "windows")]
mod lyrics_fetcher;
#[cfg(target_os = "windows")]
mod lyrics_stage;
#[cfg(target_os = "windows")]
mod media_smtc;
#[cfg(target_os = "windows")]
mod video_mf;
#[cfg(target_os = "windows")]
mod win_app;
#[cfg(target_os = "windows")]
mod win_state;
#[cfg(target_os = "windows")]
mod win_windows;

#[cfg(target_os = "windows")]
fn main() {
    win_app::run();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    println!("needle-win tests compiled cleanly on host OS; build Lyricis.exe targeting x86_64-pc-windows-msvc.");
}
