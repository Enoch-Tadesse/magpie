/// Offered by password managers alongside sensitive copies. The value is
/// always `secret`, so its presence is enough and nothing needs to be read.
const PASSWORD_HINT: &str = "x-kde-passwordManagerHint";

/// Formats only offered when files, rather than their contents, were copied.
const FILE_LIST_TYPES: [&str; 2] =
    ["x-special/gnome-copied-files", "application/x-kde-cutselection"];

const URI_LIST: &str = "text/uri-list";
const HTML: &str = "text/html";

/// Plain-text formats, best first.
const TEXT_TYPES: [&str; 5] =
    ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];

/// Image formats, best first.
const IMAGE_TYPES: [&str; 6] =
    ["image/png", "image/webp", "image/jpeg", "image/tiff", "image/bmp", "image/gif"];

/// One copy operation: the same content in every format worth keeping.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clip {
    /// Plain text.
    pub text: Option<String>,
    /// HTML markup accompanying the text.
    pub html: Option<String>,
    /// An encoded image in any supported format.
    pub image: Option<Vec<u8>>,
}

/// Why a copy operation is not recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    /// The source application marked the content as sensitive.
    #[error("marked as sensitive by the source application")]
    Sensitive,
    /// Files were copied; like Windows, only their contents would be recorded.
    #[error("file copies are not recorded")]
    Files,
    /// No supported format, or nothing in it.
    #[error("no supported content")]
    Empty,
    /// The content exceeds the size limit.
    #[error("content is too large")]
    TooLarge,
}

impl Clip {
    /// A clip holding only plain text.
    pub fn from_text(text: impl Into<String>) -> Self {
        Self { text: Some(text.into()), ..Self::default() }
    }

    /// Chooses which of the `offered` formats to read, or rejects the offer
    /// outright so that nothing is read at all.
    pub fn choose_formats(offered: &[String]) -> Result<Vec<String>, Rejection> {
        let find = |types: &[&str]| {
            types.iter().find_map(|wanted| {
                offered.iter().find(|offer| offer.eq_ignore_ascii_case(wanted)).cloned()
            })
        };
        if find(&[PASSWORD_HINT]).is_some() {
            return Err(Rejection::Sensitive);
        }
        if find(&FILE_LIST_TYPES).is_some() {
            return Err(Rejection::Files);
        }
        // Office suites offer text plus a rendering of it, and text is what
        // Windows records. Browsers offer images without any text.
        let formats: Vec<String> = match find(&TEXT_TYPES) {
            Some(text) => {
                [find(&[URI_LIST]), find(&[HTML]), Some(text)].into_iter().flatten().collect()
            }
            None => find(&IMAGE_TYPES).into_iter().collect(),
        };
        if formats.is_empty() { Err(Rejection::Empty) } else { Ok(formats) }
    }

    /// Builds a clip from the `(mime type, data)` pairs that were read.
    pub fn from_formats(formats: Vec<(String, Vec<u8>)>) -> Result<Self, Rejection> {
        let mut formats = Formats(formats);
        if formats.take(&[URI_LIST]).is_some_and(|uris| uris.starts_with(b"file://")) {
            return Err(Rejection::Files);
        }
        let non_empty = |text: &String| !text.is_empty();
        let text = formats.take(&TEXT_TYPES).map(into_text).filter(non_empty);
        let image = formats.take(&IMAGE_TYPES).filter(|data| !data.is_empty());
        match (text, image) {
            (Some(text), _) => {
                let html = formats.take(&[HTML]).map(into_text).filter(non_empty);
                Ok(Self { text: Some(text), html, image: None })
            }
            (None, Some(image)) => Ok(Self { image: Some(image), ..Self::default() }),
            (None, None) => Err(Rejection::Empty),
        }
    }
}

struct Formats(Vec<(String, Vec<u8>)>);

impl Formats {
    /// Removes and returns the first of `types` on offer.
    fn take(&mut self, types: &[&str]) -> Option<Vec<u8>> {
        types.iter().find_map(|wanted| {
            let index = self.0.iter().position(|(mime, _)| mime.eq_ignore_ascii_case(wanted))?;
            Some(self.0.swap_remove(index).1)
        })
    }
}

/// Decodes text, honouring the UTF-16 byte-order mark some browsers put on
/// HTML and dropping the trailing NUL some X11 clients add.
fn into_text(data: Vec<u8>) -> String {
    let utf16 = |unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> =
            data[2..].chunks_exact(2).map(|pair| unit([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    let mut text = match data.get(..2) {
        Some([0xFF, 0xFE]) => utf16(u16::from_le_bytes),
        Some([0xFE, 0xFF]) => utf16(u16::from_be_bytes),
        _ => String::from_utf8(data)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()),
    };
    text.truncate(text.trim_end_matches('\0').len());
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formats(pairs: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
        pairs.iter().map(|(mime, data)| ((*mime).to_owned(), data.to_vec())).collect()
    }

    #[test]
    fn keeps_text_with_its_markup() {
        let clip = Clip::from_formats(formats(&[
            ("text/html", b"<b>hi</b>"),
            ("text/plain;charset=utf-8", b"hi"),
        ]));
        assert_eq!(
            clip,
            Ok(Clip { text: Some("hi".into()), html: Some("<b>hi</b>".into()), image: None })
        );
    }

    #[test]
    fn prefers_utf8_over_legacy_text_types() {
        let clip = Clip::from_formats(formats(&[
            ("STRING", b"caf\xe9"),
            ("UTF8_STRING", "café".as_bytes()),
        ]));
        assert_eq!(clip, Ok(Clip::from_text("café")));
    }

    fn choose(offered: &[&str]) -> Result<Vec<String>, Rejection> {
        Clip::choose_formats(&offered.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn reads_text_rather_than_a_rendering_of_it() {
        let chosen = choose(&["image/png", "text/html", "text/plain", "UTF8_STRING"]);
        assert_eq!(chosen.unwrap(), ["text/html", "UTF8_STRING"]);
    }

    #[test]
    fn reads_only_the_image_a_browser_offers() {
        assert_eq!(choose(&["text/html", "image/jpeg", "image/png"]).unwrap(), ["image/png"]);
    }

    #[test]
    fn rejects_password_manager_secrets_unread() {
        let chosen = choose(&["text/plain", "x-kde-passwordManagerHint"]);
        assert_eq!(chosen, Err(Rejection::Sensitive));
    }

    #[test]
    fn rejects_file_manager_copies_unread() {
        let chosen = choose(&["x-special/gnome-copied-files", "text/plain"]);
        assert_eq!(chosen, Err(Rejection::Files));
    }

    #[test]
    fn rejects_unsupported_formats() {
        assert_eq!(choose(&["application/x-custom"]), Err(Rejection::Empty));
    }

    #[test]
    fn rejects_copied_files() {
        let clip = Clip::from_formats(formats(&[
            ("text/plain", b"/home/me/a.txt"),
            ("text/uri-list", b"file:///home/me/a.txt\r\n"),
        ]));
        assert_eq!(clip, Err(Rejection::Files));
    }

    #[test]
    fn accepts_a_copied_web_link() {
        let clip = Clip::from_formats(formats(&[
            ("text/plain", b"https://example.org"),
            ("text/uri-list", b"https://example.org"),
        ]));
        assert_eq!(clip, Ok(Clip::from_text("https://example.org")));
    }

    #[test]
    fn rejects_empty_offers() {
        assert_eq!(Clip::from_formats(formats(&[("text/plain", b"")])), Err(Rejection::Empty));
        assert_eq!(Clip::from_formats(Vec::new()), Err(Rejection::Empty));
    }

    #[test]
    fn decodes_utf16_markup() {
        let mut html = vec![0xFF, 0xFE];
        html.extend("<i>é</i>".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(into_text(html), "<i>é</i>");
    }
}
