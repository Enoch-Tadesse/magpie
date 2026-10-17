//! Cpy: a clipboard history panel for Linux.
//!
//! One background process owns the history and the panel's window. Desktop
//! integration (watching the clipboard, the global shortcut, pasting) comes
//! from a GNOME Shell extension that talks to it over D-Bus.

mod appearance;
mod capture;
mod cli;
mod commands;
mod config;
mod daemon;
mod panel;
mod selection;
mod service;
mod settings_window;
mod shell;
mod state;
mod view;

pub use cli::run;

/// Application id, D-Bus name and Wayland app id.
const APP_ID: &str = "app.cpy.Cpy";
