//! Receives clipboard contents from the desktop through pipes.

use std::{
    io::{self, PipeReader, Read},
    os::fd::OwnedFd,
    time::Duration,
};

use magpie_core::{Clip, Limits, Rejection};
use tauri::async_runtime::{JoinHandle, spawn_blocking};
use tokio::time::timeout;
use tracing::debug;

/// How long to wait for data after the desktop said all of it was sent.
const FINISH_TIMEOUT: Duration = Duration::from_secs(5);

/// Contents being received for one clipboard change.
#[derive(Debug)]
pub struct Capture {
    token: u64,
    formats: Vec<(String, JoinHandle<io::Result<Vec<u8>>>)>,
}

/// The capture in progress. A new offer replaces an unfinished one.
#[derive(Debug, Default)]
pub struct Captures {
    last_token: u64,
    current: Option<Capture>,
}

impl Captures {
    /// Starts receiving what is worth keeping of an offer. Returns the token
    /// for [`Self::finish`] and where to write each format.
    pub fn start(
        &mut self,
        offered: &[String],
        limits: &Limits,
    ) -> io::Result<(u64, Vec<(String, OwnedFd)>)> {
        self.last_token += 1;
        self.current = None;

        let wanted = Clip::choose_formats(offered).unwrap_or_else(|reason| {
            debug!(%reason, "not recording clipboard change");
            Vec::new()
        });
        let mut formats = Vec::with_capacity(wanted.len());
        let mut writers = Vec::with_capacity(wanted.len());
        for mime_type in wanted {
            let limit = if mime_type.starts_with("image/") {
                limits.max_image_bytes
            } else {
                limits.max_text_bytes
            };
            let (reader, writer) = io::pipe()?;
            formats.push((mime_type.clone(), spawn_blocking(move || read_up_to(reader, limit))));
            writers.push((mime_type, writer.into()));
        }
        if !formats.is_empty() {
            self.current = Some(Capture { token: self.last_token, formats });
        }
        Ok((self.last_token, writers))
    }

    /// Takes the capture started with `token` unless a newer one replaced it.
    pub fn finish(&mut self, token: u64) -> Option<Capture> {
        self.current.take_if(|capture| capture.token == token)
    }
}

impl Capture {
    /// Waits for the data and assembles it.
    pub async fn into_clip(self) -> io::Result<Result<Clip, Rejection>> {
        let mut formats = Vec::with_capacity(self.formats.len());
        for (mime_type, reader) in self.formats {
            let data = timeout(FINISH_TIMEOUT, reader)
                .await
                .map_err(io::Error::from)?
                .map_err(io::Error::other)??;
            formats.push((mime_type, data));
        }
        Ok(Clip::from_formats(formats))
    }
}

/// Keeps one byte more than `limit` so that excess is noticed later, and
/// discards the rest: the sender must never see a broken pipe.
fn read_up_to(mut reader: PipeReader, limit: usize) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader.by_ref().take(limit as u64 + 1).read_to_end(&mut data)?;
    io::copy(&mut reader, &mut io::sink())?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn offer(types: &[&str]) -> Vec<String> {
        types.iter().map(ToString::to_string).collect()
    }

    #[tokio::test]
    async fn receives_the_chosen_formats() {
        let mut captures = Captures::default();
        let (token, writers) =
            captures.start(&offer(&["text/plain", "text/html"]), &Limits::default()).unwrap();
        for (mime_type, fd) in writers {
            io::PipeWriter::from(fd).write_all(mime_type.as_bytes()).unwrap();
        }
        let clip = captures.finish(token).unwrap().into_clip().await.unwrap().unwrap();
        assert_eq!(clip.text.as_deref(), Some("text/plain"));
        assert_eq!(clip.html.as_deref(), Some("text/html"));
    }

    #[tokio::test]
    async fn drains_oversized_content() {
        let limits = Limits { max_text_bytes: 10, ..Limits::default() };
        let mut captures = Captures::default();
        let (token, mut writers) = captures.start(&offer(&["text/plain"]), &limits).unwrap();
        let mut writer = io::PipeWriter::from(writers.remove(0).1);
        // More than a pipe buffer: blocks forever unless someone reads it all.
        writer.write_all(&vec![b'a'; 1 << 20]).unwrap();
        drop(writer);
        let clip = captures.finish(token).unwrap().into_clip().await.unwrap().unwrap();
        assert_eq!(clip.text.unwrap().len(), 11);
    }

    #[tokio::test]
    async fn a_new_offer_replaces_the_previous_one() {
        let mut captures = Captures::default();
        let (first, _) = captures.start(&offer(&["text/plain"]), &Limits::default()).unwrap();
        let (second, _) = captures.start(&offer(&["text/plain"]), &Limits::default()).unwrap();
        assert!(captures.finish(first).is_none());
        assert!(captures.finish(second).is_some());
    }

    #[tokio::test]
    async fn requests_nothing_for_sensitive_content() {
        let mut captures = Captures::default();
        let offered = offer(&["text/plain", "x-kde-passwordManagerHint"]);
        let (token, writers) = captures.start(&offered, &Limits::default()).unwrap();
        assert!(writers.is_empty());
        assert!(captures.finish(token).is_none());
    }
}
