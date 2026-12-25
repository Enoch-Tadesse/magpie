//! What the user interface gets to see of the history.

use magpie_core::{Entry, EntryId, History, Payload};
use serde::Serialize;

/// Cards show a few lines, so there is no point in sending megabytes.
const MAX_PREVIEW_CHARS: usize = 1000;

/// The clipboard tab's content.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelState {
    history_enabled: bool,
    entries: Vec<EntryView>,
}

impl PanelState {
    pub fn new(history_enabled: bool, history: &History) -> Self {
        let entries = history.entries().iter().map(EntryView::from).collect();
        Self { history_enabled, entries }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct EntryView {
    id: EntryId,
    pinned: bool,
    #[serde(flatten)]
    content: ContentView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum ContentView {
    Text { preview: String },
    Image { width: u32, height: u32 },
}

impl From<&Entry> for EntryView {
    fn from(entry: &Entry) -> Self {
        let content = match &entry.payload {
            Payload::Text { text, .. } => ContentView::Text { preview: preview(text) },
            Payload::Image(info) => ContentView::Image { width: info.width, height: info.height },
        };
        Self { id: entry.id, pinned: entry.pinned, content }
    }
}

/// The start of `text`, without the blank lines that would hide the rest.
fn preview(text: &str) -> String {
    let start = text.find(|c: char| !c.is_whitespace()).unwrap_or(0);
    // Keep the indentation of the first line.
    let line = text[..start].rfind('\n').map_or(0, |newline| newline + 1);
    text[line..].chars().take(MAX_PREVIEW_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_skips_blank_lines_but_keeps_indentation() {
        assert_eq!(preview("\n  \n    let x;\n"), "    let x;\n");
    }

    #[test]
    fn preview_keeps_whitespace_only_text() {
        assert_eq!(preview("  "), "  ");
    }

    #[test]
    fn preview_cuts_between_characters() {
        assert_eq!(preview(&"é".repeat(2000)).chars().count(), MAX_PREVIEW_CHARS);
    }
}
