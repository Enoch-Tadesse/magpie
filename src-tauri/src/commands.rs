//! Functions the user interface can call.

#![expect(clippy::needless_pass_by_value, reason = "Tauri passes command arguments by value")]

use magpie_core::{Clip, EntryId};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State as Managed, async_runtime::channel};
use tracing::{debug, warn};

use crate::{
    appearance::{self, Appearance},
    config::Settings,
    panel,
    platform::{self, Platform},
    selection, settings_window,
    state::{State, announce_history},
    view::PanelState,
};

type Result<T = ()> = std::result::Result<T, Error>;

/// A failure, passed to the user interface as its message.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    History(#[from] magpie_core::Error),
    #[error(transparent)]
    Window(#[from] tauri::Error),
    #[error("cannot save settings: {0}")]
    Settings(#[from] std::io::Error),
    #[error(transparent)]
    Platform(#[from] platform::Error),
    #[error("the desktop refused the clipboard change")]
    Clipboard,
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// What the panel shows. Its page asks for this once it has loaded.
#[tauri::command]
pub fn panel_state(state: Managed<'_, State>, page: Managed<'_, panel::Page>) -> PanelState {
    page.loaded();
    state.panel()
}

/// Makes an entry the current clipboard content and pastes it.
#[tauri::command]
pub async fn paste_entry(
    app: AppHandle,
    state: Managed<'_, State>,
    platform: Managed<'_, Platform>,
    id: EntryId,
    plain: bool,
) -> Result {
    debug!(%id, plain, "pasting an entry");
    let mut clip = state.history().clip(id)?;
    if plain {
        clip = Clip { text: clip.text, ..Clip::default() };
    }
    paste(&app, &platform, clip).await
}

/// Leaves `clip` on the clipboard after pasting it.
async fn paste(app: &AppHandle, platform: &Platform, clip: Clip) -> Result {
    // The compositor only accepts this while the panel has the focus.
    set_clipboard(app, clip).await?;
    panel::hide(app)?;
    if let Err(error) = platform.paste().await {
        // The entry is on the clipboard, so the user can still paste it.
        warn!(%error, "cannot paste automatically");
    }
    Ok(())
}

async fn set_clipboard(app: &AppHandle, clip: Clip) -> Result {
    let (sender, mut receiver) = channel(1);
    app.run_on_main_thread(move || {
        let _ = sender.try_send(selection::offer(clip));
    })?;
    if receiver.recv().await == Some(true) { Ok(()) } else { Err(Error::Clipboard) }
}

#[tauri::command]
pub fn set_pinned(app: AppHandle, state: Managed<'_, State>, id: EntryId, pinned: bool) -> Result {
    state.history().set_pinned(id, pinned)?;
    announce_history(&app);
    Ok(())
}

#[tauri::command]
pub fn remove_entry(app: AppHandle, state: Managed<'_, State>, id: EntryId) -> Result {
    state.history().remove(id)?;
    announce_history(&app);
    Ok(())
}

#[tauri::command]
pub fn clear_history(app: AppHandle, state: Managed<'_, State>) -> Result {
    state.history().clear()?;
    announce_history(&app);
    Ok(())
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) -> Result {
    Ok(panel::hide(&app)?)
}

#[tauri::command]
pub fn start_drag(app: AppHandle) -> Result {
    Ok(panel::start_drag(&app)?)
}

/// Types an emoji or symbol into the application behind the panel. Where that
/// is impossible, it is pasted, which replaces the clipboard content and
/// closes the panel.
#[tauri::command]
pub async fn insert_text(
    app: AppHandle,
    state: Managed<'_, State>,
    platform: Managed<'_, Platform>,
    text: String,
) -> Result {
    if let Err(error) = state.recent().update(|recent| recent.add(&text)) {
        warn!(%error, "cannot save recent symbols");
    }
    if platform.can_insert_text() {
        Ok(platform.insert_text(&text).await?)
    } else {
        paste(&app, &platform, Clip::from_text(text)).await
    }
}

#[tauri::command]
pub fn recent_symbols(state: Managed<'_, State>) -> Vec<String> {
    state.recent().get().as_slice().to_vec()
}

#[tauri::command]
pub async fn open_settings(app: AppHandle) -> Result {
    Ok(settings_window::open(&app)?)
}

/// Shows the settings window. Its page calls this once it has something to show.
#[tauri::command]
pub fn show_settings(app: AppHandle) -> Result {
    Ok(settings_window::show(&app)?)
}

#[tauri::command]
pub fn settings(state: Managed<'_, State>) -> Settings {
    state.settings().get().clone()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, state: Managed<'_, State>, settings: Settings) -> Result {
    let saved = state.settings().update(|current| *current = settings.clone());
    app.emit("settings-changed", &settings)?;
    announce_history(&app);
    appearance::announce(&app);
    Ok(saved?)
}

#[tauri::command]
pub fn appearance(app: AppHandle) -> Appearance {
    appearance::current(&app)
}

/// The panel's shortcut, if this desktop lets Magpie manage it.
#[derive(Debug, Serialize)]
pub struct Shortcut {
    accelerator: Option<String>,
}

#[tauri::command]
pub async fn shortcut(platform: Managed<'_, Platform>) -> Result<Shortcut> {
    Ok(Shortcut { accelerator: platform.shortcut().await })
}

#[tauri::command]
pub async fn set_shortcut(platform: Managed<'_, Platform>, accelerator: String) -> Result {
    Ok(platform.set_shortcut(&accelerator).await?)
}

/// Serves thumbnails as `magpie-thumbnail://localhost/<id>`.
pub fn thumbnail(app: &AppHandle, path: &str) -> tauri::http::Response<Vec<u8>> {
    use tauri::http::{Response, StatusCode, header};

    let png = path
        .trim_start_matches('/')
        .parse()
        .ok()
        .and_then(|id| app.state::<State>().history().thumbnail(EntryId(id)).ok());
    let (status, body) = match png {
        Some(png) => (StatusCode::OK, png),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, header::HeaderValue::from_static("image/png"));
    response
}
