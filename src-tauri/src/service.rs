//! The daemon's D-Bus interface.

#![expect(
    clippy::needless_pass_by_value,
    clippy::unused_self,
    reason = "zbus dictates these signatures"
)]

use std::os::fd::OwnedFd;

use tauri::{AppHandle, Manager, async_runtime::spawn};
use zbus::{fdo, interface, proxy, zvariant};

use crate::{
    panel, settings_window, shell,
    state::{State, record},
};

/// Where the daemon's object lives.
pub const OBJECT_PATH: &str = "/app/cpy/Cpy";

/// Serves `app.cpy.Cpy1`.
#[derive(Debug)]
pub struct Service {
    app: AppHandle,
}

impl Service {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

fn failed(error: impl std::fmt::Display) -> fdo::Error {
    fdo::Error::Failed(error.to_string())
}

#[interface(name = "app.cpy.Cpy1")]
impl Service {
    /// Opens the panel, or closes it if it is open.
    fn toggle(&self) -> fdo::Result<()> {
        panel::toggle(&self.app).map_err(failed)
    }

    /// Closes the panel.
    fn dismiss(&self) -> fdo::Result<()> {
        panel::hide(&self.app).map_err(failed)
    }

    /// Opens the settings window.
    fn open_settings(&self) -> fdo::Result<()> {
        settings_window::open(&self.app).map_err(failed)
    }

    /// Announces a clipboard change. Returns a token for `commit` and, for
    /// each format to be sent, the pipe to write it to.
    fn offer(
        &self,
        mime_types: Vec<String>,
    ) -> fdo::Result<(u64, Vec<(String, zvariant::OwnedFd)>)> {
        let state = self.app.state::<State>();
        if !state.settings().get().history_enabled {
            return Ok((0, Vec::new()));
        }
        let limits = *state.history().limits();
        let (token, writers) = state.captures().start(&mime_types, &limits).map_err(failed)?;
        let writers = writers
            .into_iter()
            .map(|(mime_type, fd): (String, OwnedFd)| (mime_type, fd.into()))
            .collect();
        Ok((token, writers))
    }

    /// Records the change offered under `token`, now that all data was sent.
    fn commit(&self, token: u64) {
        let capture = self.app.state::<State>().captures().finish(token);
        if let Some(capture) = capture {
            spawn(record(self.app.clone(), capture));
        }
    }

    /// Version of this interface.
    #[zbus(property(emits_changed_signal = "const"))]
    fn protocol_version(&self) -> u32 {
        shell::PROTOCOL_VERSION
    }
}

/// What the command line needs from a running daemon.
#[proxy(
    interface = "app.cpy.Cpy1",
    default_service = "app.cpy.Cpy",
    default_path = "/app/cpy/Cpy",
    gen_blocking = false
)]
pub trait Daemon {
    /// Opens or closes the panel.
    fn toggle(&self) -> zbus::Result<()>;

    /// Opens the settings window.
    fn open_settings(&self) -> zbus::Result<()>;
}
