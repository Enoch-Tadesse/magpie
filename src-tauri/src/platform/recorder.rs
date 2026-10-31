use std::os::fd::OwnedFd;

use tauri::{AppHandle, Manager};
use tracing::error;

use super::Platform;
use crate::{
    selection::OWN_MARKER,
    state::{State, commit},
};

/// Hands clipboard changes to the history.
#[derive(Debug)]
pub struct Recorder {
    app: AppHandle,
}

/// A clipboard change being recorded.
#[derive(Debug)]
pub struct Recording {
    token: u64,
    /// The formats to transfer completely, and the pipes to write them to.
    pub formats: Vec<(String, OwnedFd)>,
}

impl Recorder {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    /// Starts recording a change, unless it is of no interest.
    pub fn start(&self, mime_types: &[String]) -> Option<Recording> {
        if self.app.state::<Platform>().has_extension()
            || mime_types.iter().any(|mime_type| mime_type == OWN_MARKER)
        {
            return None;
        }
        match self.app.state::<State>().start_capture(mime_types) {
            Ok((token, formats)) if !formats.is_empty() => Some(Recording { token, formats }),
            Ok(_) => None,
            Err(error) => {
                error!(%error, "cannot receive clipboard contents");
                None
            }
        }
    }

    /// Records a change whose formats were written, or are about to be by the
    /// application that owns the clipboard.
    pub fn finish(&self, recording: Recording) {
        // Closes the pipes: the daemon reads them to their end.
        drop(recording.formats);
        commit(&self.app, recording.token);
    }
}
