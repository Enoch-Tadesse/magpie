use std::sync::{Mutex, MutexGuard, PoisonError};

use cpy_core::{Clip, EntryId, History, Limits, PreparedClip};
use gtk::glib;
use tauri::{AppHandle, Emitter, Manager, async_runtime::spawn_blocking};
use tracing::{debug, error};

use crate::{
    capture::{Capture, Captures},
    config::{RecentSymbols, Settings, Stored},
    view::PanelState,
};

/// Everything the background service keeps track of.
#[derive(Debug)]
pub struct State {
    history: Mutex<History>,
    settings: Mutex<Stored<Settings>>,
    recent: Mutex<Stored<RecentSymbols>>,
    captures: Mutex<Captures>,
}

impl State {
    pub fn load() -> cpy_core::Result<Self> {
        let history = History::open(
            glib::user_runtime_dir().join("cpy/history"),
            glib::user_data_dir().join("cpy/pinned"),
            Limits::default(),
        )?;
        Ok(Self {
            history: Mutex::new(history),
            settings: Mutex::new(Stored::load(glib::user_config_dir().join("cpy/settings.json"))),
            recent: Mutex::new(Stored::load(glib::user_data_dir().join("cpy/recent.json"))),
            captures: Mutex::default(),
        })
    }

    pub fn history(&self) -> MutexGuard<'_, History> {
        lock(&self.history)
    }

    pub fn settings(&self) -> MutexGuard<'_, Stored<Settings>> {
        lock(&self.settings)
    }

    pub fn recent(&self) -> MutexGuard<'_, Stored<RecentSymbols>> {
        lock(&self.recent)
    }

    pub fn captures(&self) -> MutexGuard<'_, Captures> {
        lock(&self.captures)
    }

    pub fn panel(&self) -> PanelState {
        let enabled = self.settings().get().history_enabled;
        PanelState::new(enabled, &self.history())
    }
}

/// Nothing here is left half-changed by a panic, so a poisoned lock is usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells the windows about the current history.
pub fn announce_history(app: &AppHandle) {
    if let Err(error) = app.emit("history-changed", app.state::<State>().panel()) {
        error!(%error, "cannot update the panel");
    }
}

/// Adds a received clipboard change to the history.
pub async fn record(app: AppHandle, capture: Capture) {
    let clip = match capture.into_clip().await {
        Ok(Ok(clip)) => clip,
        Ok(Err(reason)) => return debug!(%reason, "not recording clipboard change"),
        Err(error) => return error!(%error, "cannot receive clipboard contents"),
    };
    let worker = app.clone();
    match spawn_blocking(move || store(&worker, clip)).await {
        Ok(Ok(Some(id))) => {
            debug!(%id, "recorded clipboard entry");
            announce_history(&app);
        }
        Ok(Ok(None)) => {}
        Ok(Err(error)) => error!(%error, "cannot record clipboard entry"),
        Err(error) => error!(%error, "recording a clipboard entry failed"),
    }
}

fn store(app: &AppHandle, clip: Clip) -> cpy_core::Result<Option<EntryId>> {
    let state = app.state::<State>();
    let limits = *state.history().limits();
    // Decoding images is slow, so the history is not locked meanwhile.
    match PreparedClip::prepare(clip, &limits)? {
        Ok(clip) => state.history().record(clip).map(Some),
        Err(reason) => {
            debug!(%reason, "not recording clipboard change");
            Ok(None)
        }
    }
}
