//! Magpie: a clipboard history panel for Linux.
//!
//! One background process owns the history and the panel's window. On GNOME,
//! desktop integration (watching the clipboard, the global shortcut, pasting)
//! comes from a Shell extension that talks to it over D-Bus; on other desktops
//! the `platform` module supplies what it can.

mod appearance;
mod capture;
mod cli;
mod commands;
mod config;
mod daemon;
mod panel;
mod platform;
mod selection;
mod service;
mod settings_window;
mod shell;
mod state;
mod view;

pub use cli::run;

/// Application id, D-Bus name and Wayland app id.
const APP_ID: &str = "app.magpie.Magpie";
