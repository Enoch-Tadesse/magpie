use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
    thread::sleep,
    time::{Duration, Instant},
};

use gtk::gio::{self, prelude::*};
use tauri::async_runtime::spawn_blocking;
use tracing::debug;

use super::{Error, Result};
use crate::APP_ID;

/// How long the focus may take to leave the panel.
const FOCUS_TIMEOUT: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Time for an application to notice that it has the focus.
const REACTION: Duration = Duration::from_millis(50);

/// The same if there is no telling whether the focus has moved yet.
const BLIND_REACTION: Duration = Duration::from_millis(200);

/// Which application receives key presses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    /// This desktop does not tell.
    Unknown,
    /// None at the moment.
    Nothing,
    /// The one with this Wayland app id or X11 window class.
    App(String),
}

/// A keyboard Magpie can press keys on.
pub trait Keyboard: Send {
    fn focus(&mut self) -> Result<Focus>;

    /// Presses Ctrl+V, or Ctrl+Shift+V.
    fn press_paste(&mut self, shift: bool) -> Result;
}

/// Pastes into other applications.
#[derive(Clone)]
pub struct Typist(Arc<Mutex<dyn Keyboard>>);

impl fmt::Debug for Typist {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Typist").finish_non_exhaustive()
    }
}

impl Typist {
    pub fn new(keyboard: impl Keyboard + 'static) -> Self {
        Self(Arc::new(Mutex::new(keyboard)))
    }

    /// Waits until the panel has lost the focus and pastes.
    pub async fn paste(&self) -> Result {
        let keyboard = self.0.clone();
        let task = spawn_blocking(move || {
            paste(&mut *keyboard.lock().unwrap_or_else(PoisonError::into_inner))
        });
        task.await.unwrap_or_else(|error| {
            debug!(%error, "pasting failed");
            Err(Error::NoTarget)
        })
    }
}

fn paste(keyboard: &mut dyn Keyboard) -> Result {
    let app = wait_for_target(keyboard)?;
    // Terminals pass Ctrl+V on to the program they run.
    let shift = app.as_deref().is_some_and(is_terminal);
    debug!(app, shift, "pasting");
    sleep(if app.is_some() { REACTION } else { BLIND_REACTION });
    keyboard.press_paste(shift)
}

/// The application that got the focus from the panel, if it can be known.
fn wait_for_target(keyboard: &mut dyn Keyboard) -> Result<Option<String>> {
    let deadline = Instant::now() + FOCUS_TIMEOUT;
    loop {
        match keyboard.focus()? {
            Focus::Unknown => return Ok(None),
            Focus::App(app) if app != APP_ID => return Ok(Some(app)),
            _ if Instant::now() > deadline => return Err(Error::NoTarget),
            _ => sleep(POLL_INTERVAL),
        }
    }
}

/// Whether the installed application with this id or class is a terminal.
fn is_terminal(app: &str) -> bool {
    gio::AppInfo::all()
        .into_iter()
        .filter_map(|info| info.downcast::<gio::DesktopAppInfo>().ok())
        .filter(|info| {
            info.categories().is_some_and(|categories| {
                categories.split(';').any(|category| category == "TerminalEmulator")
            })
        })
        .any(|info| {
            let id = info.id();
            let class = info.startup_wm_class();
            let executable = info.executable();
            names_app(
                app,
                id.as_deref().and_then(|id| id.strip_suffix(".desktop")),
                class.as_deref(),
                executable.file_name().and_then(|name| name.to_str()),
            )
        })
}

/// Many applications differ from their desktop file in capitalisation, and
/// some use the name of the program instead.
fn names_app(app: &str, id: Option<&str>, class: Option<&str>, program: Option<&str>) -> bool {
    [id, class, program].into_iter().flatten().any(|name| name.eq_ignore_ascii_case(app))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// Reports each focus in turn, then the last one forever.
    struct FakeKeyboard {
        focus: VecDeque<Focus>,
        presses: Vec<bool>,
    }

    impl FakeKeyboard {
        fn new(focus: impl IntoIterator<Item = Focus>) -> Self {
            Self { focus: focus.into_iter().collect(), presses: Vec::new() }
        }
    }

    impl Keyboard for FakeKeyboard {
        fn focus(&mut self) -> Result<Focus> {
            if self.focus.len() > 1 {
                return Ok(self.focus.pop_front().unwrap());
            }
            Ok(self.focus[0].clone())
        }

        fn press_paste(&mut self, shift: bool) -> Result {
            self.presses.push(shift);
            Ok(())
        }
    }

    fn app(id: &str) -> Focus {
        Focus::App(id.to_owned())
    }

    #[test]
    fn paste_waits_until_another_application_has_the_focus() {
        let mut keyboard = FakeKeyboard::new([app(APP_ID), Focus::Nothing, app("test.editor")]);
        paste(&mut keyboard).unwrap();
        assert_eq!((keyboard.focus.len(), keyboard.presses), (1, vec![false]));
    }

    #[test]
    fn paste_presses_nothing_while_the_panel_keeps_the_focus() {
        let mut keyboard = FakeKeyboard::new([app(APP_ID)]);
        assert!(matches!(paste(&mut keyboard), Err(Error::NoTarget)));
        assert!(keyboard.presses.is_empty());
    }

    #[test]
    fn paste_works_without_knowing_the_focus() {
        let mut keyboard = FakeKeyboard::new([Focus::Unknown]);
        paste(&mut keyboard).unwrap();
        assert_eq!(keyboard.presses, [false]);
    }

    #[test]
    fn names_app_ignores_capitalisation() {
        assert!(names_app("XTerm", Some("debian-xterm"), None, Some("xterm")));
    }

    #[test]
    fn names_app_rejects_other_applications() {
        assert!(!names_app("firefox", Some("foot"), None, Some("foot")));
    }
}
