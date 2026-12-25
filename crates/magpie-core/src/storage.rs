use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use tracing::warn;

use crate::{Entry, EntryId, Error, Result, error::IoContext};

const METADATA: &str = "entry.json";
const HTML: &str = "content.html";
const IMAGE: &str = "image.png";
const THUMBNAIL: &str = "thumbnail.png";
/// Marks directories still being written; leftovers are deleted on load.
const PARTIAL_PREFIX: &str = ".partial-";

/// The parts of an entry too large to keep in memory.
#[derive(Debug, Default)]
pub(crate) struct Blobs {
    pub html: Option<Vec<u8>>,
    pub image: Option<Vec<u8>>,
    pub thumbnail: Option<Vec<u8>>,
}

impl Blobs {
    pub fn len(&self) -> u64 {
        [&self.html, &self.image, &self.thumbnail]
            .into_iter()
            .flatten()
            .map(|blob| blob.len() as u64)
            .sum()
    }
}

/// A directory holding one private subdirectory per entry.
#[derive(Debug)]
pub(crate) struct Storage {
    root: PathBuf,
}

impl Storage {
    pub fn open(root: PathBuf) -> Result<Self> {
        create_private_dir(&root)?;
        Ok(Self { root })
    }

    /// Reads every entry, discarding any that are incomplete or damaged.
    pub fn load(&self) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for item in fs::read_dir(&self.root).at(&self.root)? {
            let path = item.at(&self.root)?.path();
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            if name.starts_with(PARTIAL_PREFIX) {
                remove_dir(&path)?;
                continue;
            }
            let Ok(id) = name.parse().map(EntryId) else { continue };
            match read_metadata(&path) {
                Ok(entry) if entry.id == id => entries.push(entry),
                Ok(_) => warn!(%id, "ignoring clipboard entry stored under the wrong id"),
                Err(error) => {
                    warn!(%id, %error, "discarding damaged clipboard entry");
                    remove_dir(&path)?;
                }
            }
        }
        Ok(entries)
    }

    /// Stores an entry so that a crash leaves either all of it or none.
    pub fn save(&self, entry: &Entry, blobs: &Blobs) -> Result<()> {
        let partial = self.root.join(format!("{PARTIAL_PREFIX}{}", entry.id));
        remove_dir(&partial)?;
        create_private_dir(&partial)?;
        for (name, blob) in
            [(HTML, &blobs.html), (IMAGE, &blobs.image), (THUMBNAIL, &blobs.thumbnail)]
        {
            if let Some(blob) = blob {
                write_private(&partial.join(name), blob)?;
            }
        }
        write_metadata(&partial, entry)?;

        let target = self.dir(entry.id);
        remove_dir(&target)?;
        fs::rename(&partial, &target).at(target)
    }

    pub fn remove(&self, id: EntryId) -> Result<()> {
        remove_dir(&self.dir(id))
    }

    pub fn blobs(&self, id: EntryId) -> Result<Blobs> {
        let dir = self.dir(id);
        Ok(Blobs {
            html: read_optional(&dir.join(HTML))?,
            image: read_optional(&dir.join(IMAGE))?,
            thumbnail: read_optional(&dir.join(THUMBNAIL))?,
        })
    }

    pub fn thumbnail(&self, id: EntryId) -> Result<Vec<u8>> {
        read_optional(&self.dir(id).join(THUMBNAIL))?.ok_or(Error::NotFound(id))
    }

    fn dir(&self, id: EntryId) -> PathBuf {
        self.root.join(id.to_string())
    }
}

fn read_metadata(dir: &Path) -> Result<Entry> {
    let path = dir.join(METADATA);
    let json = fs::read(&path).at(&path)?;
    serde_json::from_slice(&json).map_err(|source| Error::Metadata { path, source })
}

fn write_metadata(dir: &Path, entry: &Entry) -> Result<()> {
    let path = dir.join(METADATA);
    let json = serde_json::to_vec(entry)
        .map_err(|source| Error::Metadata { path: path.clone(), source })?;
    write_private(&path, &json)
}

fn create_private_dir(path: &Path) -> Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(path).at(path)
}

fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .at(path)?;
    file.write_all(data).at(path)
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).at(path),
    }
}

fn remove_dir(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error).at(path),
        _ => Ok(()),
    }
}
