//! The panel's window. It is created once and then shown and hidden, so that
//! it appears instantly.

use std::time::Duration;

use gtk::prelude::WidgetExt;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tokio::{sync::watch, time::timeout};
use tracing::{debug, warn};

use crate::platform::{self, Platform};

/// Label of the panel's window.
const LABEL: &str = "panel";

/// The GNOME Shell extension recognises the window by this title.
const TITLE: &str = "Magpie Clipboard";

const WIDTH: f64 = 392.0;
const HEIGHT: f64 = 484.0;

/// How long to wait for the page before showing the window regardless.
const LOADING_TIMEOUT: Duration = Duration::from_secs(3);

/// Whether the page has loaded and reacts to keys.
#[derive(Debug, Default)]
pub struct Page(watch::Sender<bool>);

impl Page {
    pub fn loaded(&self) {
        self.0.send_replace(true);
    }

    async fn wait_until_loaded(&self) {
        let mut loaded = self.0.subscribe();
        if timeout(LOADING_TIMEOUT, loaded.wait_for(|loaded| *loaded)).await.is_err() {
            warn!("the panel is slow to load");
        }
    }
}

/// Creates the hidden window.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Page::default());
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

pub async fn toggle(app: &AppHandle) -> tauri::Result<()> {
    // The shortcut may be what started the service. Keys pressed before the
    // page has loaded would be lost.
    app.state::<Page>().wait_until_loaded().await;
    let window = window(app)?;
    let visible = window.is_visible()?;
    debug!(visible, "toggling the panel");
    if visible {
        return window.hide();
    }
    if app.state::<Platform>().just_dismissed_panel() {
        return Ok(());
    }
    platform::place_panel(&window, LogicalSize::new(WIDTH, HEIGHT));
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
    app.state::<Platform>().drag_started();
    window(app)?.start_dragging()
}

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL).ok_or(tauri::Error::WindowNotFound)
}
