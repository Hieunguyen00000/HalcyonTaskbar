//! Parallel Rust implementation of Halcyon Taskbar v5.5.0.
//!
//! The released C# application is unchanged. This crate ports the behaviour that
//! can be tested without a desktop, and a Windows host (compiled only on Windows)
//! that draws with one reused DIB and speaks the existing TaskbarTap protocol.

pub mod analyzer;
pub mod color;
pub mod config;
pub mod cycles;
pub mod effects;
pub mod host_log;
pub mod host_logic;
pub mod hotkey;
pub mod i18n;
pub mod layout;
pub mod lifecycle;
pub mod lightning;
pub mod mixer;
pub mod net_random;
pub mod pace;
pub mod portal;
pub mod portal_catalog;
pub mod portal_view;
pub mod regions;
pub mod render;
pub mod safety;
pub mod scene;
pub mod seasons;
pub mod sounds;
pub mod store;
pub mod time;
pub mod transit;
pub mod tray;
pub mod platform;
pub mod updater;
pub mod weather;

#[cfg(windows)]
mod gdi_plus;
#[cfg(windows)]
mod win_com;
#[cfg(windows)]
pub mod tap_host;
#[cfg(windows)]
pub mod uia_win;
#[cfg(windows)]
pub mod wasapi;
#[cfg(windows)]
pub mod tray_win;
#[cfg(windows)]
pub mod portal_win;
#[cfg(windows)]
pub mod updater_win;
#[cfg(windows)]
pub mod winhost;

#[cfg(target_os = "linux")]
pub mod host_linux;
#[cfg(target_os = "macos")]
pub mod host_macos;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod host_audio;

pub const VERSION: &str = "5.5.0";
pub const APP_NAME: &str = "Halcyon Taskbar";
