//! Follows the desktop's colour scheme and accent colour, which every major
//! desktop publishes through the settings portal.

use std::sync::{Mutex, PoisonError};

use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tracing::{debug, error};
use zbus::{
    Connection, proxy,
    zvariant::{OwnedValue, Value},
};

use crate::{config::Theme, state::State};

const NAMESPACE: &str = "org.freedesktop.appearance";
const COLOR_SCHEME: &str = "color-scheme";
const ACCENT_COLOR: &str = "accent-color";

/// `color-scheme` value for a dark preference.
const PREFER_DARK: u32 = 1;

/// How the windows should look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Appearance {
    pub dark: bool,
    accent: Option<String>,
}

/// What the desktop last reported.
#[derive(Debug, Default)]
pub struct Desktop(Mutex<Preferences>);

#[derive(Debug, Default, Clone)]
struct Preferences {
    dark: bool,
    accent: Option<String>,
}

impl Preferences {
    /// Applies a portal setting; returns whether it was one of interest.
    fn apply(&mut self, key: &str, value: &Value<'_>) -> bool {
        match key {
            COLOR_SCHEME => self.dark = matches!(value, Value::U32(PREFER_DARK)),
            ACCENT_COLOR => self.accent = css_color(value),
            _ => return false,
        }
        true
    }
}

/// Converts an `(ddd)` of sRGB components. Components out of range mean that
/// the desktop has no accent colour.
fn css_color(value: &Value<'_>) -> Option<String> {
    let (red, green, blue) = <(f64, f64, f64)>::try_from(value.try_clone().ok()?).ok()?;
    let components = [red, green, blue];
    if components.iter().any(|component| !(0.0..=1.0).contains(component)) {
        return None;
    }
    let [red, green, blue] = components.map(|component| (component * 255.0).round());
    Some(format!("rgb({red} {green} {blue})"))
}

#[proxy(
    interface = "org.freedesktop.portal.Settings",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop",
    gen_blocking = false
)]
trait PortalSettings {
    fn read_one(&self, namespace: &str, key: &str) -> zbus::Result<OwnedValue>;

    #[zbus(signal)]
    fn setting_changed(&self, namespace: &str, key: &str, value: Value<'_>) -> zbus::Result<()>;
}

/// The appearance to use now, taking the user's choice of theme into account.
pub fn current(app: &AppHandle) -> Appearance {
    let theme = app.state::<State>().settings().get().theme;
    let desktop = app.state::<Desktop>();
    let Preferences { dark, accent } =
        desktop.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let dark = match theme {
        Theme::System => dark,
        Theme::Light => false,
        Theme::Dark => true,
    };
    Appearance { dark, accent }
}

/// Tells the windows how to look.
pub fn announce(app: &AppHandle) {
    if let Err(error) = app.emit("appearance-changed", current(app)) {
        error!(%error, "cannot update the appearance");
    }
}

/// Keeps following the desktop until the connection closes.
pub async fn follow(app: AppHandle, bus: Connection) {
    if let Err(error) = try_follow(&app, &bus).await {
        debug!(%error, "the desktop's appearance is not available");
    }
}

async fn try_follow(app: &AppHandle, bus: &Connection) -> zbus::Result<()> {
    let portal = PortalSettingsProxy::new(bus).await?;
    let mut changes = portal.receive_setting_changed().await?;
    for key in [COLOR_SCHEME, ACCENT_COLOR] {
        // Not every desktop provides both.
        if let Ok(value) = portal.read_one(NAMESPACE, key).await {
            update(app, key, &value);
        }
    }
    while let Some(change) = changes.next().await {
        let change = change.args()?;
        if change.namespace == NAMESPACE {
            update(app, change.key, &change.value);
        }
    }
    Ok(())
}

fn update(app: &AppHandle, key: &str, value: &Value<'_>) {
    let desktop = app.state::<Desktop>();
    let relevant = desktop.0.lock().unwrap_or_else(PoisonError::into_inner).apply(key, value);
    if relevant {
        announce(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_accent_colors_to_css() {
        let color = css_color(&Value::from((1.0, 0.5, 0.0)));
        assert_eq!(color.as_deref(), Some("rgb(255 128 0)"));
    }

    #[test]
    fn out_of_range_means_no_accent_color() {
        assert_eq!(css_color(&Value::from((-1.0, -1.0, -1.0))), None);
    }

    #[test]
    fn follows_the_color_scheme() {
        let mut preferences = Preferences::default();
        assert!(preferences.apply(COLOR_SCHEME, &Value::from(PREFER_DARK)));
        assert!(preferences.dark);
        preferences.apply(COLOR_SCHEME, &Value::from(2_u32));
        assert!(!preferences.dark);
    }
}
