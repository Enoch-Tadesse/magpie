//! What the GNOME Shell extension otherwise does for the panel's window.

use std::{
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use gtk::{glib::Propagation, prelude::*};
use tauri::{LogicalSize, Manager, PhysicalPosition, WebviewWindow, WindowEvent};
use tracing::debug;

use super::Platform;

/// Distance from the edges of the work area.
const EDGE_GAP: f64 = 12.0;

/// How long after closing the panel a request to toggle it still counts as
/// the reason for closing it. Under X11 the panel loses the focus as soon as
/// the shortcut is pressed, before the request arrives.
const DISMISSAL_GRACE: Duration = Duration::from_millis(500);

/// What decides whether the panel stays open.
#[derive(Debug, Default)]
pub struct Dismissal {
    dragging: AtomicBool,
    dismissed_at: Mutex<Option<Instant>>,
}

impl Dismissal {
    fn set_dragging(&self, dragging: bool) {
        self.dragging.store(dragging, Ordering::Relaxed);
    }

    /// Notes that the focus was lost; returns whether the panel should close.
    fn focus_lost(&self) -> bool {
        if self.dragging.load(Ordering::Relaxed) {
            return false;
        }
        *self.dismissed_at() = Some(Instant::now());
        true
    }

    /// Whether the panel closed a moment ago. True only once each time.
    fn take_recent(&self) -> bool {
        self.dismissed_at().take().is_some_and(|instant| instant.elapsed() < DISMISSAL_GRACE)
    }

    fn dismissed_at(&self) -> MutexGuard<'_, Option<Instant>> {
        self.dismissed_at.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Platform {
    /// Keeps the panel open while the user drags it: some desktops take the
    /// keyboard focus away meanwhile.
    pub fn drag_started(&self) {
        self.dismissal.set_dragging(true);
    }

    /// Whether the panel has just closed because it lost the focus, so that a
    /// request to toggle it is done already.
    pub fn just_dismissed_panel(&self) -> bool {
        self.dismissal.take_recent()
    }
}

/// Closes the panel when the user turns to another window.
pub fn manage_panel(window: &WebviewWindow) -> tauri::Result<()> {
    let panel = window.clone();
    window.on_window_event(move |event| {
        let WindowEvent::Focused(focused) = event else { return };
        let platform = panel.state::<Platform>();
        // It also loses the focus by being hidden.
        let is_open = || panel.is_visible().unwrap_or(false);
        if *focused {
            platform.dismissal.set_dragging(false);
        } else if !platform.has_extension() && is_open() && platform.dismissal.focus_lost() {
            // Hiding only fails if the window is gone, which is fine too.
            let _ = panel.hide();
        }
    });

    // The desktop owns the pointer during a drag, so its return ends the drag.
    let panel = window.clone();
    window.gtk_window()?.connect_enter_notify_event(move |_, _| {
        panel.state::<Platform>().dismissal.set_dragging(false);
        Propagation::Proceed
    });
    Ok(())
}

/// Moves the panel to the bottom right of the monitor with the pointer.
/// Wayland compositors ignore this and choose the place themselves.
///
/// Takes the panel's `size` because a window does not know its own until it
/// was shown once.
pub fn place_panel(window: &WebviewWindow, size: LogicalSize<f64>) {
    match bottom_right(window, size) {
        Ok(Some(position)) => {
            if let Err(error) = window.set_position(position) {
                debug!(%error, "cannot place the panel");
            }
        }
        Ok(None) => {}
        Err(error) => debug!(%error, "cannot find a place for the panel"),
    }
}

fn bottom_right(
    window: &WebviewWindow,
    size: LogicalSize<f64>,
) -> tauri::Result<Option<PhysicalPosition<f64>>> {
    let pointer = window.cursor_position()?;
    let Some(monitor) = window.monitor_from_point(pointer.x, pointer.y)? else {
        return Ok(None);
    };
    let area = monitor.work_area();
    let far_edge = |start: i32, length: u32, own_length: f64| {
        f64::from(start) + f64::from(length) - (own_length + EDGE_GAP) * monitor.scale_factor()
    };
    Ok(Some(PhysicalPosition::new(
        far_edge(area.position.x, area.size.width, size.width),
        far_edge(area.position.y, area.size.height, size.height),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_lost_closes_the_panel() {
        assert!(Dismissal::default().focus_lost());
    }

    #[test]
    fn take_recent_reports_a_dismissal_once() {
        let dismissal = Dismissal::default();
        dismissal.focus_lost();
        assert_eq!([dismissal.take_recent(), dismissal.take_recent()], [true, false]);
    }

    #[test]
    fn focus_lost_keeps_the_panel_open_during_a_drag() {
        let dismissal = Dismissal::default();
        dismissal.set_dragging(true);
        assert!(!dismissal.focus_lost());
        assert!(!dismissal.take_recent());
    }

    #[test]
    fn focus_lost_closes_the_panel_after_a_drag() {
        let dismissal = Dismissal::default();
        dismissal.set_dragging(true);
        dismissal.set_dragging(false);
        assert!(dismissal.focus_lost());
    }
}
