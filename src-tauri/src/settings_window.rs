use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, window::Color};

use crate::{appearance, panel};

const LABEL: &str = "settings";

/// `--background` of the light and the dark theme in `index.css`.
const LIGHT_BACKGROUND: Color = Color(246, 247, 249, 255);
const DARK_BACKGROUND: Color = Color(28, 30, 34, 255);

/// Opens the settings window, or brings it to the front. A new window stays
/// hidden until its page calls [`show`]: it would flash while loading.
pub fn open(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(LABEL).is_some() {
        return show(app);
    }
    let background = if appearance::current(app).dark { DARK_BACKGROUND } else { LIGHT_BACKGROUND };
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title("Magpie Settings")
        .inner_size(520.0, 600.0)
        .min_inner_size(400.0, 420.0)
        .background_color(background)
        .visible(false)
        .build()?;
    Ok(())
}

/// Shows the window in place of the panel.
pub fn show(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_webview_window(LABEL).ok_or(tauri::Error::WindowNotFound)?;
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    panel::hide(app)
}
