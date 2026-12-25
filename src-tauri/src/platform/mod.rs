//! What Magpie needs from the desktop besides its windows: news of clipboard
//! changes, a way to paste into other applications, and a panel that opens in
//! the right place and closes at the right time.
//!
//! On GNOME the Shell extension does all of this. Elsewhere this module uses
//! what the compositor or the X server offers. A capability the desktop does
//! not have is logged once and then done without.

mod panel;
mod recorder;
mod typist;
mod wayland;
mod x11;

use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

use futures_util::StreamExt;
use tauri::{AppHandle, Manager, async_runtime::spawn_blocking};
use tracing::{debug, info, warn};
use zbus::{Connection, fdo::DBusProxy};

pub use panel::{manage_panel, place_panel};

use crate::shell::{PROTOCOL_VERSION, ShellProxy};
use panel::Dismissal;
use recorder::Recorder;
use typist::Typist;

/// Why the desktop did not do what it was asked to.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the desktop integration did not respond: {0}")]
    Extension(#[from] zbus::Error),
    #[error(transparent)]
    Wayland(#[from] wayland::Error),
    #[error(transparent)]
    X11(#[from] x11::Error),
    #[error("no other application took the focus")]
    NoTarget,
}

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// The desktop Magpie is running on.
#[derive(Debug)]
pub struct Platform {
    extension: ShellProxy<'static>,
    extension_running: AtomicBool,
    typist: OnceLock<Typist>,
    dismissal: Dismissal,
}

impl Platform {
    pub async fn new(bus: &Connection) -> zbus::Result<Self> {
        Ok(Self {
            extension: ShellProxy::new(bus).await?,
            extension_running: AtomicBool::new(false),
            typist: OnceLock::new(),
            dismissal: Dismissal::default(),
        })
    }

    /// Pastes the clipboard into the application that has the focus once the
    /// panel is hidden. Does nothing if this desktop has no way to do that:
    /// the user can still press Ctrl+V.
    pub async fn paste(&self) -> Result {
        if self.has_extension() {
            return Ok(self.extension.paste().await?);
        }
        match self.typist.get() {
            Some(typist) => typist.paste().await,
            None => Ok(()),
        }
    }

    /// Whether [`Self::insert_text`] is available.
    pub fn can_insert_text(&self) -> bool {
        self.has_extension()
    }

    /// Types into the application behind the panel, which stays open.
    pub async fn insert_text(&self, text: &str) -> Result {
        Ok(self.extension.insert_text(text).await?)
    }

    /// The shortcut that opens the panel, if this desktop lets Magpie manage it.
    pub async fn shortcut(&self) -> Option<String> {
        self.extension.shortcut().await.ok()
    }

    pub async fn set_shortcut(&self, accelerator: &str) -> Result {
        Ok(self.extension.set_shortcut(accelerator).await?)
    }

    /// Finds out whether the extension is running.
    async fn look_for_extension(&self) -> zbus::Result<()> {
        let extension = self.extension.inner();
        let name = extension.destination().clone();
        let running = DBusProxy::new(extension.connection()).await?.name_has_owner(name).await?;
        self.extension_running.store(running, Ordering::Relaxed);
        Ok(())
    }

    fn has_extension(&self) -> bool {
        self.extension_running.load(Ordering::Relaxed)
    }
}

/// Connects to the desktop, and keeps track of the extension from then on.
pub async fn run(app: AppHandle) {
    let platform = app.state::<Platform>();
    let mut owners = match platform.extension.inner().receive_owner_changed().await {
        Ok(owners) => owners,
        Err(error) => return warn!(%error, "cannot follow the GNOME Shell extension"),
    };
    if let Err(error) = platform.look_for_extension().await {
        warn!(%error, "cannot look for the GNOME Shell extension");
    }
    if platform.has_extension() {
        check_version(&platform.extension).await;
    } else {
        // Only GNOME has the extension, and there nothing can replace it. So
        // if it stops later there is no point in trying this.
        info!("the GNOME Shell extension is not running; using what the desktop offers");
        let app = app.clone();
        if let Err(error) = spawn_blocking(move || connect(&app)).await {
            warn!(%error, "connecting to the desktop failed");
        }
    }
    while let Some(owner) = owners.next().await {
        let running = owner.is_some();
        debug!(running, "the GNOME Shell extension changed");
        platform.extension_running.store(running, Ordering::Relaxed);
        if running {
            check_version(&platform.extension).await;
        }
    }
}

/// GNOME keeps running an old extension until the next login.
async fn check_version(extension: &ShellProxy<'_>) {
    match extension.protocol_version().await {
        Ok(PROTOCOL_VERSION) => {}
        Ok(version) => warn!(
            version,
            expected = PROTOCOL_VERSION,
            "the GNOME Shell extension has a different version; log out to update it"
        ),
        Err(error) => warn!(%error, "the GNOME Shell extension does not respond"),
    }
}

fn connect(app: &AppHandle) {
    // X11 is usually there under Wayland as well, but knows little about what
    // happens outside its own applications.
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();

    let recorder = Recorder::new(app.clone());
    let watching = if wayland {
        wayland::watch_clipboard(recorder).map_err(Error::from)
    } else {
        x11::watch_clipboard(recorder).map_err(Error::from)
    };
    if let Err(error) = watching {
        warn!(%error, "cannot record what is copied on this desktop");
    }

    let typist = if wayland {
        wayland::Keyboard::connect().map(Typist::new).map_err(Error::from)
    } else {
        x11::Keyboard::connect().map(Typist::new).map_err(Error::from)
    };
    match typist {
        Ok(typist) => {
            let _ = app.state::<Platform>().typist.set(typist);
        }
        Err(error) => {
            warn!(%error, "cannot paste on this desktop; press Ctrl+V after choosing an entry");
        }
    }
}
