//! The panel's window. It is created once and then shown and hidden, so that
//! it appears instantly.

use gtk::prelude::WidgetExt;
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tracing::debug;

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
    Ok(())
}

pub fn toggle(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app)?;
    let visible = window.is_visible()?;
    debug!(visible, "toggling the panel");
    if visible {
        return window.hide();
    }
    // Lets the page go back to its initial state before it can be seen.
    window.emit("panel-shown", ())?;
    window.show()?;
    window.with_webview(|webview| webview.inner().grab_focus())
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    debug!("hiding the panel");
    window(app)?.hide()
}

pub fn start_drag(app: &AppHandle) -> tauri::Result<()> {
    window(app)?.start_dragging()
}

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL).ok_or(tauri::Error::WindowNotFound)
}
