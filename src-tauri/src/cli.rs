use std::process::ExitCode;

use tauri::async_runtime::block_on;
use tracing_subscriber::EnvFilter;

use crate::{daemon, service::DaemonProxy};

const USAGE: &str = "\
Clipboard history panel

Usage: magpie [COMMAND]

Commands:
  settings   Open the settings window (default)
  toggle     Open the panel, or close it if it is open
  daemon     Run the background service; normally started automatically

Options:
  -h, --help     Show this help
  -V, --version  Show the version";

/// Runs the command given on the command line.
#[must_use]
pub fn run() -> ExitCode {
    let filter = EnvFilter::try_from_env("MAGPIE_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).init();

    let argument = std::env::args().nth(1);
    let result = match argument.as_deref() {
        None | Some("settings") => block_on(call_daemon(Request::OpenSettings)),
        Some("toggle") => block_on(call_daemon(Request::Toggle)),
        Some("daemon") => daemon::run().map_err(|error| error.to_string()),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            Ok(())
        }
        Some("-V" | "--version") => {
            println!("magpie {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(unknown) => {
            eprintln!("magpie: unknown command '{unknown}'\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("magpie: {error}");
            ExitCode::FAILURE
        }
    }
}

enum Request {
    OpenSettings,
    Toggle,
}

/// Calls the running daemon; the session bus starts it if necessary.
async fn call_daemon(request: Request) -> Result<(), String> {
    let call = async {
        let daemon = DaemonProxy::new(&zbus::Connection::session().await?).await?;
        match request {
            Request::OpenSettings => daemon.open_settings().await,
            Request::Toggle => daemon.toggle().await,
        }
    };
    call.await.map_err(|error: zbus::Error| format!("cannot reach the background service: {error}"))
}
