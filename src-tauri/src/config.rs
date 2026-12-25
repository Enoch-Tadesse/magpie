use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tracing::warn;

const MAX_RECENT_SYMBOLS: usize = 45;

/// Preferences the user can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Whether copies are recorded.
    pub history_enabled: bool,
    /// Colour scheme.
    pub theme: Theme,
    /// Emoji skin tone: 0 for the default, else 1 (light) to 5 (dark).
    pub skin_tone: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self { history_enabled: true, theme: Theme::default(), skin_tone: 0 }
    }
}

/// Which colour scheme to use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Whatever the desktop uses.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Emoji and symbols inserted lately, latest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentSymbols(Vec<String>);

impl RecentSymbols {
    pub fn add(&mut self, symbol: &str) {
        self.0.retain(|recent| recent != symbol);
        self.0.insert(0, symbol.to_owned());
        self.0.truncate(MAX_RECENT_SYMBOLS);
    }

    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

/// A value kept in a JSON file.
#[derive(Debug)]
pub struct Stored<T> {
    path: PathBuf,
    value: T,
}

impl<T: Default + Serialize + DeserializeOwned> Stored<T> {
    /// Reads the file, falling back to the default if it is missing or invalid.
    pub fn load(path: PathBuf) -> Self {
        let value = match read(&path) {
            Ok(value) => value,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    warn!(path = %path.display(), %error, "ignoring unreadable file");
                }
                T::default()
            }
        };
        Self { path, value }
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    /// Changes the value and saves it. The change applies even if saving fails.
    pub fn update(&mut self, change: impl FnOnce(&mut T)) -> io::Result<()> {
        change(&mut self.value);
        write(&self.path, &self.value)
    }
}

fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec_pretty(value)?)?;
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn remembers_changes() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("magpie/settings.json");
        let mut stored = Stored::<Settings>::load(path.clone());
        stored.update(|settings| settings.theme = Theme::Dark).unwrap();
        assert_eq!(Stored::<Settings>::load(path).get().theme, Theme::Dark);
    }

    #[test]
    fn missing_fields_get_their_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(settings, Settings { theme: Theme::Light, ..Settings::default() });
    }

    #[test]
    fn falls_back_to_defaults_for_invalid_files() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "not json").unwrap();
        assert_eq!(Stored::<Settings>::load(path).get(), &Settings::default());
    }

    #[test]
    fn recent_symbols_are_unique_and_latest_first() {
        let mut recent = RecentSymbols::default();
        for symbol in ["a", "b", "a"] {
            recent.add(symbol);
        }
        assert_eq!(recent.as_slice(), ["a", "b"]);
    }
}
