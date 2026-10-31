use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    errors::ReplyError,
    properties::WmClass,
    protocol::{
        xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask, Window},
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

use super::{Error, Result};
use crate::platform::{self, typist::Focus};

/// Key symbols from `X11/keysymdef.h`.
const XK_CONTROL_L: u32 = 0xffe3;
const XK_SHIFT_L: u32 = 0xffe1;
const XK_V: u32 = 0x76;

/// Where these keys are on a PC keyboard, for layouts without the symbol.
/// Applications then go by the position of the key.
const CONTROL_L: u8 = 37;
const SHIFT_L: u8 = 50;
const V: u8 = 55;

/// `GetInputFocus` answers with this or less if no particular window has the
/// focus.
const PARENT_FOCUS: Window = 1;

/// How long to wait for the user to let go of modifier keys, which would turn
/// Ctrl+V into something else.
const MODIFIER_TIMEOUT: Duration = Duration::from_millis(500);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

pub struct Keyboard {
    connection: RustConnection,
    root: Window,
}

impl Keyboard {
    pub fn connect() -> Result<Self> {
        let (connection, screen) = x11rb::connect(None)?;
        connection.xtest_get_version(2, 2)?.reply()?;
        let root = connection.setup().roots[screen].root;
        Ok(Self { connection, root })
    }

    /// The window class of the application with the focus.
    fn focused_class(&self) -> Result<Option<String>, ReplyError> {
        let mut window = self.connection.get_input_focus()?.reply()?.focus;
        // The focus may be on a window inside the one with the class. Without
        // a class it is one of the window manager's, which some focus while no
        // application has it.
        while window > PARENT_FOCUS && window != self.root {
            if let Some(class) = WmClass::get(&self.connection, window)?.reply()?
                && !class.class().is_empty()
            {
                return Ok(Some(String::from_utf8_lossy(class.class()).into_owned()));
            }
            window = self.connection.query_tree(window)?.reply()?.parent;
        }
        Ok(None)
    }

    fn wait_for_modifiers(&self) -> Result {
        let held = KeyButMask::SHIFT | KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4;
        let deadline = Instant::now() + MODIFIER_TIMEOUT;
        while self.connection.query_pointer(self.root)?.reply()?.mask.intersects(held)
            && Instant::now() < deadline
        {
            sleep(POLL_INTERVAL);
        }
        Ok(())
    }

    fn press(&self, modifiers: &[u8], key: u8) -> Result {
        let send = |kind: u8, key: u8| -> Result {
            self.connection.xtest_fake_input(kind, key, CURRENT_TIME, NONE, 0, 0, 0)?.check()?;
            Ok(())
        };
        for modifier in modifiers {
            send(KEY_PRESS_EVENT, *modifier)?;
        }
        send(KEY_PRESS_EVENT, key)?;
        send(KEY_RELEASE_EVENT, key)?;
        for modifier in modifiers.iter().rev() {
            send(KEY_RELEASE_EVENT, *modifier)?;
        }
        Ok(())
    }
}

impl platform::typist::Keyboard for Keyboard {
    fn focus(&mut self) -> platform::Result<Focus> {
        match self.focused_class() {
            Ok(Some(class)) => Ok(Focus::App(class)),
            // The window may be gone by the time its class is requested.
            Ok(None) | Err(ReplyError::X11Error(_)) => Ok(Focus::Nothing),
            Err(error) => Err(Error::from(error).into()),
        }
    }

    fn press_paste(&mut self, shift: bool) -> platform::Result {
        self.wait_for_modifiers()?;
        let keymap = Keymap::read(&self.connection)?;
        let control = keymap.find(XK_CONTROL_L).unwrap_or(CONTROL_L);
        let shift_key = keymap.find(XK_SHIFT_L).unwrap_or(SHIFT_L);
        let modifiers = [control, shift_key];
        let used = if shift { &modifiers[..] } else { &modifiers[..1] };
        Ok(self.press(used, keymap.find(XK_V).unwrap_or(V))?)
    }
}

/// The symbols on each key.
struct Keymap {
    first: u8,
    symbols_per_key: usize,
    symbols: Vec<u32>,
}

impl Keymap {
    fn read(connection: &RustConnection) -> Result<Self> {
        let setup = connection.setup();
        let first = setup.min_keycode;
        let reply =
            connection.get_keyboard_mapping(first, setup.max_keycode - first + 1)?.reply()?;
        Ok(Self {
            first,
            symbols_per_key: usize::from(reply.keysyms_per_keycode),
            symbols: reply.keysyms,
        })
    }

    /// The key that produces `symbol` without modifiers.
    fn find(&self, symbol: u32) -> Option<u8> {
        let index = self
            .symbols
            .chunks(self.symbols_per_key.max(1))
            .position(|symbols| symbols.first() == Some(&symbol))?;
        self.first.checked_add(u8::try_from(index).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYMAP_START: u8 = 8;

    fn keymap(symbols: &[u32]) -> Keymap {
        Keymap { first: KEYMAP_START, symbols_per_key: 2, symbols: symbols.to_vec() }
    }

    #[test]
    fn find_returns_the_key_code() {
        assert_eq!(keymap(&[0x61, 0x41, XK_V, 0x56]).find(XK_V), Some(KEYMAP_START + 1));
    }

    #[test]
    fn find_skips_keys_that_need_a_modifier() {
        assert_eq!(keymap(&[0x61, XK_V]).find(XK_V), None);
    }
}
