use std::{collections::HashMap, fs::File, io::Write, os::fd::AsFd, time::Instant};

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::ObjectId,
    delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_keyboard::{KeyState, KeymapFormat},
        wl_registry::WlRegistry,
        wl_seat::WlSeat,
    },
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, State, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

use super::{Error, Result, unsupported};
use crate::platform::{self, typist::Focus};

/// Key codes from `linux/input-event-codes.h`.
const KEY_LEFTCTRL: u32 = 29;
const KEY_LEFTSHIFT: u32 = 42;
const KEY_V: u32 = 47;

/// Modifier bits in every XKB keymap.
const SHIFT_MASK: u32 = 1 << 0;
const CONTROL_MASK: u32 = 1 << 2;

/// Virtual keyboards bring their own keymap, so Ctrl+V works no matter which
/// layout the user types with.
const KEYMAP: &str = include_str!("keymap.xkb");

/// A keyboard that exists only while it is used: compositors switch the
/// keymap to that of the keyboard that was added last.
pub struct Keyboard {
    connection: Connection,
    queue: EventQueue<Windows>,
    windows: Windows,
    manager: ZwpVirtualKeyboardManagerV1,
    seat: WlSeat,
    tracks_windows: bool,
}

impl Keyboard {
    pub fn connect() -> Result<Self> {
        let connection = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<Windows>(&connection)?;
        let handle = queue.handle();
        let seat = globals.bind(&handle, 1..=1, ()).map_err(unsupported("wl_seat"))?;
        let manager =
            globals.bind(&handle, 1..=1, ()).map_err(unsupported("zwp_virtual_keyboard_v1"))?;
        let tracks_windows =
            globals.bind::<ZwlrForeignToplevelManagerV1, _, _>(&handle, 1..=3, ()).is_ok();
        let mut windows = Windows::default();
        queue.roundtrip(&mut windows)?;
        Ok(Self { connection, queue, windows, manager, seat, tracks_windows })
    }

    fn press(&mut self, modifiers: &[(u32, u32)], key: u32) -> Result {
        let keyboard = self.manager.create_virtual_keyboard(&self.seat, &self.queue.handle(), ());
        let result = self.press_on(&keyboard, modifiers, key);
        keyboard.destroy();
        self.connection.flush()?;
        result
    }

    /// Presses `key` while holding `modifiers`, which are key codes with the
    /// bit each stands for.
    fn press_on(
        &mut self,
        keyboard: &ZwpVirtualKeyboardV1,
        modifiers: &[(u32, u32)],
        key: u32,
    ) -> Result {
        let mut file = File::from(
            memfd_create("magpie-keymap", MemfdFlags::CLOEXEC).map_err(std::io::Error::from)?,
        );
        file.write_all(KEYMAP.as_bytes())?;
        file.write_all(b"\0")?;
        let size = u32::try_from(KEYMAP.len() + 1).map_err(std::io::Error::other)?;
        keyboard.keymap(KeymapFormat::XkbV1.into(), file.as_fd(), size);

        let started = Instant::now();
        let send = |key: u32, state: KeyState| {
            let time = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
            keyboard.key(time, key, state.into());
        };
        let mut mask = 0;
        for (modifier, bit) in modifiers {
            mask |= bit;
            send(*modifier, KeyState::Pressed);
            keyboard.modifiers(mask, 0, 0, 0);
        }
        send(key, KeyState::Pressed);
        send(key, KeyState::Released);
        for (modifier, bit) in modifiers.iter().rev() {
            mask &= !bit;
            send(*modifier, KeyState::Released);
            keyboard.modifiers(mask, 0, 0, 0);
        }
        // The compositor must have seen all of it before the keyboard goes.
        self.queue.roundtrip(&mut self.windows)?;
        Ok(())
    }
}

impl platform::typist::Keyboard for Keyboard {
    fn focus(&mut self) -> platform::Result<Focus> {
        if !self.tracks_windows {
            return Ok(Focus::Unknown);
        }
        self.queue.roundtrip(&mut self.windows).map_err(Error::from)?;
        Ok(self.windows.focus())
    }

    fn press_paste(&mut self, shift: bool) -> platform::Result {
        let modifiers = [(KEY_LEFTCTRL, CONTROL_MASK), (KEY_LEFTSHIFT, SHIFT_MASK)];
        let used = if shift { &modifiers[..] } else { &modifiers[..1] };
        Ok(self.press(used, KEY_V)?)
    }
}

/// Every open window.
#[derive(Debug, Default)]
struct Windows(HashMap<ObjectId, Window>);

#[derive(Debug, Default)]
struct Window {
    app_id: String,
    active: bool,
}

impl Windows {
    fn focus(&self) -> Focus {
        self.0
            .values()
            .find(|window| window.active)
            .map_or(Focus::Nothing, |window| Focus::App(window.app_id.clone()))
    }
}

/// Whether a `state` event, an array of native-endian integers, says that the
/// window is active.
fn is_active(states: &[u8]) -> bool {
    let (states, _) = states.as_chunks();
    states.iter().any(|state| u32::from_ne_bytes(*state) == u32::from(State::Activated))
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for Windows {
    fn event(
        windows: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event;

        let window = windows.0.entry(handle.id()).or_default();
        match event {
            Event::AppId { app_id } => window.app_id = app_id,
            Event::State { state } => window.active = is_active(&state),
            Event::Closed => {
                windows.0.remove(&handle.id());
                handle.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for Windows {
    fn event(
        _: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        _: zwlr_foreign_toplevel_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(Self, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<WlRegistry, GlobalListContents> for Windows {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Windows: ignore WlSeat);
delegate_noop!(Windows: ZwpVirtualKeyboardManagerV1);
delegate_noop!(Windows: ZwpVirtualKeyboardV1);

#[cfg(test)]
mod tests {
    use super::*;

    fn states(states: &[State]) -> Vec<u8> {
        states.iter().flat_map(|state| u32::from(*state).to_ne_bytes()).collect()
    }

    #[test]
    fn is_active_finds_the_activated_state_among_others() {
        assert!(is_active(&states(&[State::Maximized, State::Activated])));
    }

    #[test]
    fn is_active_ignores_other_states() {
        assert!(!is_active(&states(&[State::Maximized, State::Minimized])));
    }
}
