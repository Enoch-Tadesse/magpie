//! The desktop's side of the D-Bus contract, implemented by the GNOME Shell
//! extension.

/// Must match `PROTOCOL_VERSION` in the extension's `service.js`.
pub const PROTOCOL_VERSION: u32 = 1;

#[zbus::proxy(
    interface = "app.magpie.Shell1",
    default_service = "app.magpie.Shell",
    default_path = "/app/magpie/Shell",
    gen_blocking = false
)]
pub trait Shell {
    /// Pastes into the window that was focused before the panel opened.
    fn paste(&self) -> zbus::Result<()>;

    /// Types into that window while the panel stays open.
    fn insert_text(&self, text: &str) -> zbus::Result<()>;

    /// Changes the shortcut that opens the panel.
    fn set_shortcut(&self, accelerator: &str) -> zbus::Result<()>;

    /// The shortcut that opens the panel, as a GTK accelerator.
    #[zbus(property(emits_changed_signal = "false"))]
    fn shortcut(&self) -> zbus::Result<String>;

    /// Version of this interface.
    #[zbus(property(emits_changed_signal = "false"))]
    fn protocol_version(&self) -> zbus::Result<u32>;
}
