//! Wayland compositors with the data-control protocols (KDE Plasma, Sway,
//! Hyprland, COSMIC), and for pasting also `zwp_virtual_keyboard_v1`, which
//! KDE Plasma does not have.

mod clipboard;
mod keyboard;

use wayland_client::{
    ConnectError, DispatchError,
    backend::WaylandError,
    globals::{BindError, GlobalError},
};

pub use clipboard::watch as watch_clipboard;
pub use keyboard::Keyboard;

/// Why the compositor cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot connect to the Wayland compositor: {0}")]
    Connect(#[from] ConnectError),
    #[error("cannot list what the Wayland compositor supports: {0}")]
    Globals(#[from] GlobalError),
    #[error("the Wayland compositor does not support {protocol}: {source}")]
    Unsupported { protocol: &'static str, source: BindError },
    #[error("lost the Wayland compositor: {0}")]
    Dispatch(#[from] DispatchError),
    #[error("lost the Wayland compositor: {0}")]
    Connection(#[from] WaylandError),
    #[error("the Wayland compositor stopped reporting clipboard changes")]
    Finished,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

type Result<T = ()> = std::result::Result<T, Error>;

/// Names the protocol that turned out to be missing.
fn unsupported(protocol: &'static str) -> impl FnOnce(BindError) -> Error {
    move |source| Error::Unsupported { protocol, source }
}
