//! Puts history entries back on the system clipboard.

use gtk::{TargetEntry, TargetFlags, gdk};
use magpie_core::Clip;

/// Tells the desktop integration that a selection comes from the history.
pub const OWN_MARKER: &str = "application/x-magpie-selection";

/// Names applications use for plain text, on Wayland and X11.
const TEXT_TARGETS: [&str; 5] =
    ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];

#[derive(Clone, Copy)]
#[repr(u32)]
enum Format {
    Text,
    Html,
    Image,
    Marker,
}

/// Takes ownership of the clipboard, offering every format in `clip`.
///
/// Must run on the main thread. On Wayland the compositor only accepts this
/// from the focused client, so the panel must still be open.
pub fn offer(clip: Clip) -> bool {
    let target =
        |name: &str, format: Format| TargetEntry::new(name, TargetFlags::empty(), format as u32);
    let mut targets = vec![target(OWN_MARKER, Format::Marker)];
    if clip.html.is_some() {
        targets.push(target("text/html", Format::Html));
    }
    if clip.text.is_some() {
        targets.extend(TEXT_TARGETS.map(|name| target(name, Format::Text)));
    }
    if clip.image.is_some() {
        targets.push(target("image/png", Format::Image));
    }

    let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
    let accepted = clipboard.set_with_data(&targets, move |_, request, format| {
        let is = |candidate: Format| format == candidate as u32;
        let data = if is(Format::Text) {
            clip.text.as_deref().map(str::as_bytes)
        } else if is(Format::Html) {
            clip.html.as_deref().map(str::as_bytes)
        } else if is(Format::Image) {
            clip.image.as_deref()
        } else {
            Some(&b"1"[..])
        };
        if let Some(data) = data {
            request.set(&request.target(), 8, data);
        }
    });
    if let Some(display) = gdk::Display::default() {
        display.flush();
    }
    accepted
}
