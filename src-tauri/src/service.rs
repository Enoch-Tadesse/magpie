//! The daemon's D-Bus interface.

#![expect(
    clippy::needless_pass_by_value,
    clippy::unused_self,
    reason = "zbus dictates these signatures"
)]

use tauri::{AppHandle, Manager};
use zbus::{fdo, interface, proxy, zvariant};

use crate::{
    panel, settings_window, shell,
    state::{State, commit},
};

/// Where the daemon's object lives.
pub const OBJECT_PATH: &str = "/app/magpie/Magpie";

/// Serves `app.magpie.Magpie1`.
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

#[interface(name = "app.magpie.Magpie1")]
impl Service {
    /// Opens the panel, or closes it if it is open.
    async fn toggle(&self) -> fdo::Result<()> {
        panel::toggle(&self.app).await.map_err(failed)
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
        let (token, writers) =
            self.app.state::<State>().start_capture(&mime_types).map_err(failed)?;
        let writers = writers.into_iter().map(|(mime_type, fd)| (mime_type, fd.into())).collect();
        Ok((token, writers))
    }

    /// Records the change offered under `token`, now that all data was sent.
    fn commit(&self, token: u64) {
        commit(&self.app, token);
    }

    /// Version of this interface.
    #[zbus(property(emits_changed_signal = "const"))]
    fn protocol_version(&self) -> u32 {
        shell::PROTOCOL_VERSION
    }
}

/// What the command line needs from a running daemon.
#[proxy(
    interface = "app.magpie.Magpie1",
    default_service = "app.magpie.Magpie",
    default_path = "/app/magpie/Magpie",
    gen_blocking = false
)]
pub trait Daemon {
    /// Opens or closes the panel.
    fn toggle(&self) -> zbus::Result<()>;

    /// Opens the settings window.
    fn open_settings(&self) -> zbus::Result<()>;
}
