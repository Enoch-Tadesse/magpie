//! X11 with any window manager, through the XFIXES and XTEST extensions.

mod clipboard;
mod keyboard;

use x11rb::errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError};

pub use clipboard::watch as watch_clipboard;
pub use keyboard::Keyboard;

/// Why the X server cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot connect to the X server: {0}")]
    Connect(#[from] ConnectError),
    #[error("lost the X server: {0}")]
    Connection(#[from] ConnectionError),
    #[error("the X server refused a request: {0}")]
    Reply(#[from] ReplyOrIdError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<ReplyError> for Error {
    fn from(error: ReplyError) -> Self {
        Self::Reply(error.into())
    }
}

type Result<T = (), E = Error> = std::result::Result<T, E>;
