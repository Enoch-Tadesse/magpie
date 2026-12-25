use std::path::PathBuf;

use crate::EntryId;

/// Result alias used throughout this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Failures while reading or changing the history.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The entry was removed or never existed.
    #[error("clipboard entry {0} does not exist")]
    NotFound(EntryId),

    /// A file or directory could not be read or written.
    #[error("cannot access {path}")]
    Io {
        /// The path being accessed.
        path: PathBuf,
        /// The underlying failure.
        source: std::io::Error,
    },

    /// Entry metadata could not be encoded or decoded.
    #[error("invalid entry metadata in {path}")]
    Metadata {
        /// The metadata file.
        path: PathBuf,
        /// The underlying failure.
        source: serde_json::Error,
    },

    /// A copied image could not be decoded or re-encoded.
    #[error("cannot process copied image")]
    Image(#[from] image::ImageError),
}

/// Attaches the path to an I/O error, which `std` leaves out.
pub(crate) trait IoContext<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T> {
        self.map_err(|source| Error::Io { path: path.into(), source })
    }
}
