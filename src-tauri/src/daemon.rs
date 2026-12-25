use gtk::{gdk, glib};
use tauri::{AppHandle, Manager, RunEvent, async_runtime};
use tracing::info;
use zbus::{Connection, connection, fdo::RequestNameFlags};

use crate::{
    APP_ID, appearance, commands, panel,
    platform::{self, Platform},
    service::{OBJECT_PATH, Service},
    state::State,
};

/// Runs the background service until it is told to quit.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    glib::set_prgname(Some(APP_ID));

    tauri::Builder::default()
        .manage(State::load()?)
        .manage(appearance::Desktop::default())
        .register_uri_scheme_protocol("magpie-thumbnail", |context, request| {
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
            commands::show_settings,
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
    async_runtime::spawn(appearance::follow(app.clone(), bus));
    async_runtime::spawn(platform::run(app.clone()));
    info!("ready");
    Ok(())
}

/// Claims the service's name, which fails if it is already running.
async fn connect(app: &AppHandle) -> zbus::Result<Connection> {
    let bus = connection::Builder::session()?
        .serve_at(OBJECT_PATH, Service::new(app.clone()))?
        .build()
        .await?;
    app.manage(Platform::new(&bus).await?);
    bus.request_name_with_flags(APP_ID, RequestNameFlags::DoNotQueue.into()).await?;
    Ok(bus)
}
