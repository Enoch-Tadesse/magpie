use gtk::{gdk, glib};
use tauri::{AppHandle, Manager, RunEvent, async_runtime};
use tracing::{info, warn};
use zbus::{Connection, connection, fdo::RequestNameFlags};

use crate::{
    APP_ID, appearance, commands, panel,
    service::{OBJECT_PATH, Service},
    shell::{PROTOCOL_VERSION, ShellProxy},
    state::State,
};

/// Runs the background service until it is told to quit.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    glib::set_prgname(Some(APP_ID));

    tauri::Builder::default()
        .manage(State::load()?)
        .manage(appearance::Desktop::default())
        .register_uri_scheme_protocol("cpy-thumbnail", |context, request| {
            commands::thumbnail(context.app_handle(), request.uri().path())
        })
        .invoke_handler(tauri::generate_handler![
            commands::appearance,
            commands::clear_history,
            commands::hide_panel,
            commands::insert_text,
            commands::open_settings,
            commands::panel_state,
            commands::paste_entry,
            commands::recent_symbols,
            commands::remove_entry,
            commands::set_pinned,
            commands::set_shortcut,
            commands::settings,
            commands::shortcut,
            commands::start_drag,
            commands::update_settings,
        ])
        .setup(|app| start(app.handle()))
        .build(tauri::generate_context!())?
        .run(|_, event| {
            // Closing the settings window must not end the service.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
    Ok(())
}

fn start(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // The Wayland app id, by which the desktop recognises the windows.
    gdk::set_program_class(APP_ID);
    panel::create(app)?;
    let bus = match async_runtime::block_on(connect(app)) {
        Err(zbus::Error::NameTaken) => {
            // Autostart and D-Bus activation may both start it at login.
            info!("already running");
            std::process::exit(0);
        }
        result => result?,
    };
    app.manage(bus.clone());
    async_runtime::spawn(appearance::follow(app.clone(), bus.clone()));
    async_runtime::spawn(check_extension(bus));
    info!("ready");
    Ok(())
}

/// Claims the service's name, which fails if it is already running.
async fn connect(app: &AppHandle) -> zbus::Result<Connection> {
    let bus = connection::Builder::session()?
        .serve_at(OBJECT_PATH, Service::new(app.clone()))?
        .build()
        .await?;
    bus.request_name_with_flags(APP_ID, RequestNameFlags::DoNotQueue.into()).await?;
    Ok(bus)
}

/// GNOME keeps running an old extension until the next login.
async fn check_extension(bus: Connection) {
    let version = async { ShellProxy::new(&bus).await?.protocol_version().await }.await;
    match version {
        Ok(PROTOCOL_VERSION) => {}
        Ok(version) => warn!(
            version,
            expected = PROTOCOL_VERSION,
            "the GNOME Shell extension has a different version; log out to update it"
        ),
        Err(error) => warn!(%error, "the GNOME Shell extension is not running"),
    }
}
