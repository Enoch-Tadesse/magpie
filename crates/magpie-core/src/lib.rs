//! Clipboard history for Magpie: what gets recorded, how long it is kept and
//! where it is stored.
//!
//! This crate knows nothing about windows, D-Bus or any desktop environment.

mod clip;
mod error;
mod history;
mod picture;
mod storage;

pub use clip::{Clip, Rejection};
pub use error::{Error, Result};
pub use history::{Entry, EntryId, History, Limits, Payload, PreparedClip};
pub use picture::PictureInfo;
