use std::{
    cmp::Reverse,
    fmt,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::warn;

use crate::{
    Clip, Error, PictureInfo, Rejection, Result,
    picture::Picture,
    storage::{Blobs, Storage},
};

/// Identifies an entry for as long as the history exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntryId(pub u64);

impl fmt::Display for EntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// What an entry holds, without the parts that are only read on demand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Payload {
    /// Text, possibly with markup.
    Text {
        /// The full plain text.
        text: String,
        /// Whether HTML was copied along with it.
        has_html: bool,
    },
    /// An image.
    Image(PictureInfo),
}

/// One item of the clipboard history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Stable identifier.
    pub id: EntryId,
    /// When it was last copied, in milliseconds since the Unix epoch.
    pub copied_at: u64,
    /// Whether it is exempt from eviction, clearing and logout.
    pub pinned: bool,
    /// The content.
    pub payload: Payload,
    digest: String,
    size: u64,
}

/// Bounds on what is recorded and kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Most entries kept, pinned ones included.
    pub max_entries: usize,
    /// Largest text, markup included, that is recorded.
    pub max_text_bytes: usize,
    /// Largest encoded image that is recorded.
    pub max_image_bytes: usize,
    /// Most storage used by unpinned entries together.
    pub max_total_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        const MIB: usize = 1024 * 1024;
        Self {
            max_entries: 25,
            max_text_bytes: 4 * MIB,
            max_image_bytes: 32 * MIB,
            max_total_bytes: 128 * MIB as u64,
        }
    }
}

/// A clip that passed the limits and is ready to be recorded.
///
/// Decoding a large image takes a while, so this is separate from
/// [`History::record`] and can run without holding a lock on the history.
#[derive(Debug)]
pub struct PreparedClip {
    payload: Payload,
    digest: String,
    blobs: Blobs,
}

impl PreparedClip {
    /// Checks `clip` against `limits` and decodes its image, if any.
    ///
    /// The inner result says whether the clip is one the history accepts.
    pub fn prepare(clip: Clip, limits: &Limits) -> Result<Result<Self, Rejection>> {
        if let Some(text) = clip.text {
            let html_len = clip.html.as_ref().map_or(0, String::len);
            if text.len() > limits.max_text_bytes {
                return Ok(Err(Rejection::TooLarge));
            }
            // Oversized markup is dropped rather than losing the text with it.
            let html = clip.html.filter(|_| text.len() + html_len <= limits.max_text_bytes);
            return Ok(Ok(Self {
                digest: digest("text", &[text.as_str(), html.as_deref().unwrap_or_default()]),
                payload: Payload::Text { text, has_html: html.is_some() },
                blobs: Blobs { html: html.map(String::into_bytes), ..Blobs::default() },
            }));
        }
        let Some(image) = clip.image else { return Ok(Err(Rejection::Empty)) };
        if image.len() > limits.max_image_bytes {
            return Ok(Err(Rejection::TooLarge));
        }
        let picture = Picture::decode(image)?;
        Ok(Ok(Self {
            payload: Payload::Image(picture.info),
            // Hashing the PNG makes a converted image match its own copy later.
            digest: digest("image", &[&picture.png]),
            blobs: Blobs {
                html: None,
                image: Some(picture.png),
                thumbnail: Some(picture.thumbnail),
            },
        }))
    }
}

/// Identifies content. Rich and plain copies of the same text differ, because
/// pasting them has different results.
fn digest(kind: &str, parts: &[impl AsRef<[u8]>]) -> String {
    let mut hasher = Sha256::new_with_prefix(kind);
    for part in parts {
        let part = part.as_ref();
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    format!("{:x}", hasher.finalize())
}

/// The clipboard history, newest entry first.
///
/// Unpinned entries live in a volatile directory that is expected to disappear
/// at logout; pinned ones in a persistent directory.
#[derive(Debug)]
pub struct History {
    entries: Vec<Entry>,
    volatile: Storage,
    persistent: Storage,
    limits: Limits,
    next_id: u64,
}

impl History {
    /// Opens the history stored in the two directories, creating them if needed.
    pub fn open(volatile: PathBuf, persistent: PathBuf, limits: Limits) -> Result<Self> {
        let volatile = Storage::open(volatile)?;
        let persistent = Storage::open(persistent)?;

        let mut entries = persistent.load()?;
        for entry in volatile.load()? {
            // Interrupted between copying an entry over and deleting the original.
            if entries.iter().any(|pinned| pinned.id == entry.id) {
                volatile.remove(entry.id)?;
            } else {
                entries.push(entry);
            }
        }
        let next_id = entries.iter().map(|entry| entry.id.0 + 1).max().unwrap_or(1);
        let mut history = Self { entries, volatile, persistent, limits, next_id };
        history.sort();
        history.evict()?;
        Ok(history)
    }

    /// All entries, most recently copied first.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The limits in force.
    #[must_use]
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Adds a clip at the top. If the same content is already in the history it
    /// moves there instead, unless it is pinned: pinned entries stay put.
    pub fn record(&mut self, clip: PreparedClip) -> Result<EntryId> {
        let known = self.entries.iter().find(|entry| !entry.pinned && entry.digest == clip.digest);
        let id = known.map_or(EntryId(self.next_id), |entry| entry.id);
        let text_len = match &clip.payload {
            Payload::Text { text, .. } => text.len() as u64,
            Payload::Image(_) => 0,
        };
        let entry = Entry {
            id,
            copied_at: self.next_timestamp(),
            pinned: false,
            payload: clip.payload,
            digest: clip.digest,
            size: text_len + clip.blobs.len(),
        };
        self.volatile.save(&entry, &clip.blobs)?;
        self.next_id = self.next_id.max(id.0 + 1);
        self.entries.retain(|existing| existing.id != id);
        self.entries.insert(0, entry);
        self.evict()?;
        Ok(id)
    }

    /// The full content of an entry, for putting it back on the clipboard.
    pub fn clip(&self, id: EntryId) -> Result<Clip> {
        let entry = self.get(id)?;
        let blobs = self.storage(entry.pinned).blobs(id)?;
        Ok(match &entry.payload {
            Payload::Text { text, .. } => Clip {
                text: Some(text.clone()),
                html: blobs.html.map(|html| String::from_utf8_lossy(&html).into_owned()),
                image: None,
            },
            Payload::Image(_) => {
                Clip { image: Some(blobs.image.ok_or(Error::NotFound(id))?), ..Clip::default() }
            }
        })
    }

    /// The PNG thumbnail of an image entry.
    pub fn thumbnail(&self, id: EntryId) -> Result<Vec<u8>> {
        self.storage(self.get(id)?.pinned).thumbnail(id)
    }

    /// Pins or unpins an entry. Its position does not change.
    pub fn set_pinned(&mut self, id: EntryId, pinned: bool) -> Result<()> {
        let entry = self.get(id)?;
        if entry.pinned == pinned {
            return Ok(());
        }
        let entry = Entry { pinned, ..entry.clone() };
        let blobs = self.storage(!pinned).blobs(id)?;
        self.storage(pinned).save(&entry, &blobs)?;
        self.storage(!pinned).remove(id)?;
        if let Some(existing) = self.entries.iter_mut().find(|existing| existing.id == id) {
            *existing = entry;
        }
        self.evict()
    }

    /// Deletes one entry, pinned or not.
    pub fn remove(&mut self, id: EntryId) -> Result<()> {
        self.storage(self.get(id)?.pinned).remove(id)?;
        self.entries.retain(|entry| entry.id != id);
        Ok(())
    }

    /// Deletes everything that is not pinned.
    pub fn clear(&mut self) -> Result<()> {
        let unpinned: Vec<EntryId> =
            self.entries.iter().filter(|entry| !entry.pinned).map(|entry| entry.id).collect();
        unpinned.into_iter().try_for_each(|id| self.remove(id))
    }

    fn get(&self, id: EntryId) -> Result<&Entry> {
        self.entries.iter().find(|entry| entry.id == id).ok_or(Error::NotFound(id))
    }

    fn storage(&self, pinned: bool) -> &Storage {
        if pinned { &self.persistent } else { &self.volatile }
    }

    fn sort(&mut self) {
        self.entries.sort_by_key(|entry| Reverse((entry.copied_at, entry.id)));
    }

    /// The current time, nudged forward if needed to stay after every entry.
    fn next_timestamp(&self) -> u64 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let newest = self.entries.iter().map(|entry| entry.copied_at).max().unwrap_or(0);
        u64::try_from(now).unwrap_or(u64::MAX).max(newest + 1)
    }

    /// Drops the oldest unpinned entries until the limits are met. The newest
    /// one always stays, so a copy is never lost even if everything is pinned.
    fn evict(&mut self) -> Result<()> {
        loop {
            let unpinned = || self.entries.iter().filter(|entry| !entry.pinned);
            let over_count = self.entries.len() > self.limits.max_entries;
            let over_size =
                unpinned().map(|entry| entry.size).sum::<u64>() > self.limits.max_total_bytes;
            let oldest = unpinned().next_back().map(|entry| entry.id);
            match oldest {
                Some(id) if (over_count || over_size) && unpinned().nth(1).is_some() => {
                    if let Err(error) = self.remove(id) {
                        warn!(%id, %error, "cannot evict clipboard entry");
                        return Err(error);
                    }
                }
                _ => return Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use image::ImageFormat;
    use tempfile::TempDir;

    use super::*;
    use crate::picture::tests::encoded;

    struct Fixture {
        dir: TempDir,
        limits: Limits,
    }

    impl Fixture {
        fn new(max_entries: usize) -> Self {
            let limits = Limits { max_entries, ..Limits::default() };
            Self { dir: TempDir::new().unwrap(), limits }
        }

        fn open(&self) -> History {
            let [volatile, persistent] =
                ["volatile", "persistent"].map(|name| self.dir.path().join(name));
            History::open(volatile, persistent, self.limits).unwrap()
        }

        /// What a reboot does to the volatile directory.
        fn reboot(&self) -> History {
            std::fs::remove_dir_all(self.dir.path().join("volatile")).unwrap();
            self.open()
        }
    }

    fn copy(history: &mut History, text: &str) -> EntryId {
        copy_clip(history, Clip::from_text(text))
    }

    fn copy_all(history: &mut History, texts: &[&str]) {
        for text in texts {
            copy(history, text);
        }
    }

    fn copy_clip(history: &mut History, clip: Clip) -> EntryId {
        let prepared = PreparedClip::prepare(clip, history.limits()).unwrap().unwrap();
        history.record(prepared).unwrap()
    }

    fn texts(history: &History) -> Vec<&str> {
        history
            .entries()
            .iter()
            .map(|entry| match &entry.payload {
                Payload::Text { text, .. } => text.as_str(),
                Payload::Image(_) => "<image>",
            })
            .collect()
    }

    #[test]
    fn lists_newest_first() {
        let mut history = Fixture::new(25).open();
        copy_all(&mut history, &["a", "b", "c"]);
        assert_eq!(texts(&history), ["c", "b", "a"]);
    }

    #[test]
    fn copying_known_content_moves_it_to_the_top() {
        let mut history = Fixture::new(25).open();
        let first = copy(&mut history, "a");
        copy(&mut history, "b");
        assert_eq!(copy(&mut history, "a"), first);
        assert_eq!(texts(&history), ["a", "b"]);
    }

    #[test]
    fn copying_pinned_content_leaves_the_pinned_entry_in_place() {
        let mut history = Fixture::new(25).open();
        let pinned = copy(&mut history, "a");
        history.set_pinned(pinned, true).unwrap();
        copy(&mut history, "b");
        assert_ne!(copy(&mut history, "a"), pinned);
        assert_eq!(texts(&history), ["a", "b", "a"]);
    }

    #[test]
    fn keeps_rich_and_plain_copies_apart() {
        let mut history = Fixture::new(25).open();
        copy(&mut history, "a");
        copy_clip(&mut history, Clip { html: Some("<b>a</b>".into()), ..Clip::from_text("a") });
        assert_eq!(history.entries().len(), 2);
    }

    #[test]
    fn evicts_the_oldest_unpinned_entry() {
        let mut history = Fixture::new(3).open();
        let oldest = copy(&mut history, "a");
        history.set_pinned(oldest, true).unwrap();
        copy_all(&mut history, &["b", "c", "d"]);
        assert_eq!(texts(&history), ["d", "c", "a"]);
    }

    #[test]
    fn records_new_copies_even_when_everything_is_pinned() {
        let mut history = Fixture::new(2).open();
        for text in ["a", "b"] {
            let id = copy(&mut history, text);
            history.set_pinned(id, true).unwrap();
        }
        copy(&mut history, "c");
        copy(&mut history, "d");
        assert_eq!(texts(&history), ["d", "b", "a"]);
    }

    #[test]
    fn evicts_by_total_size() {
        let mut fixture = Fixture::new(25);
        fixture.limits.max_total_bytes = 10;
        let mut history = fixture.open();
        copy_all(&mut history, &["12345", "67890", "x"]);
        assert_eq!(texts(&history), ["x", "67890"]);
    }

    #[test]
    fn clear_keeps_pinned_entries() {
        let mut history = Fixture::new(25).open();
        let id = copy(&mut history, "keep");
        history.set_pinned(id, true).unwrap();
        copy(&mut history, "drop");
        history.clear().unwrap();
        assert_eq!(texts(&history), ["keep"]);
    }

    #[test]
    fn restarting_the_daemon_keeps_everything() {
        let fixture = Fixture::new(25);
        let mut history = fixture.open();
        let id = copy(&mut history, "a");
        history.set_pinned(id, true).unwrap();
        copy(&mut history, "b");
        assert_eq!(fixture.open().entries(), history.entries());
    }

    #[test]
    fn rebooting_keeps_only_pinned_entries() {
        let fixture = Fixture::new(25);
        let mut history = fixture.open();
        let id = copy(&mut history, "keep");
        history.set_pinned(id, true).unwrap();
        copy(&mut history, "drop");
        assert_eq!(texts(&fixture.reboot()), ["keep"]);
    }

    #[test]
    fn unpinned_entries_do_not_survive_a_reboot() {
        let fixture = Fixture::new(25);
        let mut history = fixture.open();
        let id = copy(&mut history, "a");
        history.set_pinned(id, true).unwrap();
        history.set_pinned(id, false).unwrap();
        assert_eq!(texts(&history), ["a"]);
        assert!(fixture.reboot().entries().is_empty());
    }

    #[test]
    fn returns_the_full_clip() {
        let mut history = Fixture::new(25).open();
        let clip = Clip { html: Some("<b>a</b>".into()), ..Clip::from_text("a") };
        let id = copy_clip(&mut history, clip.clone());
        history.set_pinned(id, true).unwrap();
        assert_eq!(history.clip(id).unwrap(), clip);
    }

    #[test]
    fn a_converted_image_matches_its_own_copy() {
        let mut history = Fixture::new(25).open();
        let bmp = encoded(8, 8, ImageFormat::Bmp);
        let id = copy_clip(&mut history, Clip { image: Some(bmp), ..Clip::default() });
        let pasted = history.clip(id).unwrap();
        assert_eq!(copy_clip(&mut history, pasted), id);
        assert!(!history.thumbnail(id).unwrap().is_empty());
    }

    #[test]
    fn rejects_oversized_text() {
        let limits = Limits { max_text_bytes: 3, ..Limits::default() };
        let result = PreparedClip::prepare(Clip::from_text("1234"), &limits).unwrap();
        assert_eq!(result.unwrap_err(), Rejection::TooLarge);
    }

    #[test]
    fn drops_oversized_markup_but_keeps_the_text() {
        let limits = Limits { max_text_bytes: 5, ..Limits::default() };
        let clip = Clip { html: Some("<b>1234</b>".into()), ..Clip::from_text("1234") };
        let prepared = PreparedClip::prepare(clip, &limits).unwrap().unwrap();
        assert_eq!(prepared.payload, Payload::Text { text: "1234".into(), has_html: false });
    }

    #[test]
    fn discards_damaged_entries() {
        let fixture = Fixture::new(25);
        let mut history = fixture.open();
        let id = copy(&mut history, "a");
        copy(&mut history, "b");
        let metadata = fixture.dir.path().join(format!("volatile/{id}/entry.json"));
        std::fs::write(metadata, "{").unwrap();
        assert_eq!(texts(&fixture.open()), ["b"]);
    }

    #[test]
    fn stores_entries_privately() {
        use std::os::unix::fs::PermissionsExt;

        let fixture = Fixture::new(25);
        let id = copy(&mut fixture.open(), "a");
        let mode = |path: &str| {
            let path = fixture.dir.path().join("volatile").join(path);
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777
        };
        assert_eq!(mode(&id.to_string()), 0o700);
        assert_eq!(mode(&format!("{id}/entry.json")), 0o600);
    }

    #[test]
    fn reports_missing_entries() {
        let mut history = Fixture::new(25).open();
        assert!(matches!(history.remove(EntryId(7)), Err(Error::NotFound(EntryId(7)))));
    }
}
