//! The panel's window. It is created once and then shown and hidden, so that
//! it appears instantly.

use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

use crate::platform::{self, Platform};

/// Label of the panel's window.
const LABEL: &str = "panel";

/// The GNOME Shell extension recognises the window by this title.
const TITLE: &str = "Cpy Clipboard";

const WIDTH: f64 = 392.0;
const HEIGHT: f64 = 484.0;

/// Creates the hidden window.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("panel.html".into()))
        .title(TITLE)
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .skip_taskbar(true)
        .visible(false)
        .build()?;

    let handle = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            // Closing only fails if the window is gone, which is fine too.
            let _ = handle.hide();
        }
    });
    platform::manage_panel(&window)
}

pub fn toggle(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app)?;
    if window.is_visible()? {
        return window.hide();
    }
    if app.state::<Platform>().just_dismissed_panel() {
        return Ok(());
    }
    platform::place_panel(&window, LogicalSize::new(WIDTH, HEIGHT));
    // Lets the page go back to its initial state before it can be seen.
    window.emit("panel-shown", ())?;
    window.show()?;
    window.set_focus()
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    window(app)?.hide()
}

pub fn start_drag(app: &AppHandle) -> tauri::Result<()> {
    app.state::<Platform>().drag_started();
    window(app)?.start_dragging()
}

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL).ok_or(tauri::Error::WindowNotFound)
}
