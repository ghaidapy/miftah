//! User settings: one versioned JSON file, written atomically and only when something changes.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FILE_NAME: &str = "settings.json";
pub const BACKUP_NAME: &str = "settings.bak.json";
const TEMP_NAME: &str = "settings.json.tmp";
pub const CURRENT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    En,
    Ar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiSettings {
    pub language: Language,
    pub theme: Theme,
    pub last_tab: String,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            language: Language::System,
            theme: Theme::System,
            last_tab: "home".to_owned(),
        }
    }
}

/// Unknown fields are ignored and missing ones take their defaults, so older and newer files load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub ui: UiSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            ui: UiSettings::default(),
        }
    }
}

/// How loading went, so the app can react: open the window on first run, explain a recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoadOutcome {
    Loaded,
    FirstRun,
    /// The file was damaged or from an unknown version: it was kept as `settings.bak.json` (S80).
    Recovered,
}

/// Loads settings from `dir`. Never fails: problems fall back to defaults with an outcome.
pub fn load(dir: &Path) -> (Settings, LoadOutcome) {
    let path = dir.join(FILE_NAME);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (Settings::default(), LoadOutcome::FirstRun);
        }
        Err(_) => return (Settings::default(), LoadOutcome::Recovered),
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(settings) if settings.version <= CURRENT_VERSION => (settings, LoadOutcome::Loaded),
        _ => {
            // Best effort: if even the rename fails, the next save overwrites the damaged file.
            let _ = fs::rename(&path, dir.join(BACKUP_NAME));
            (Settings::default(), LoadOutcome::Recovered)
        }
    }
}

/// Writes settings to `dir` through a temporary file, so a crash can't leave a half-written file.
pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(TEMP_NAME);
    let json = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    fs::write(&temp, json)?;
    fs::rename(&temp, dir.join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("create temp dir")
    }

    #[test]
    fn missing_file_is_a_first_run_with_defaults() {
        let dir = temp_dir();
        assert_eq!(
            load(dir.path()),
            (Settings::default(), LoadOutcome::FirstRun)
        );
    }

    #[test]
    fn saved_settings_load_back_unchanged() {
        let dir = temp_dir();
        let mut settings = Settings::default();
        settings.ui.language = Language::Ar;
        settings.ui.theme = Theme::Dark;
        settings.ui.last_tab = "general".to_owned();
        save(dir.path(), &settings).expect("save");
        assert_eq!(load(dir.path()), (settings, LoadOutcome::Loaded));
        assert!(
            !dir.path().join(TEMP_NAME).exists(),
            "no temp file is left behind"
        );
    }

    #[test]
    fn s80_damaged_file_is_backed_up_and_defaults_load() {
        let dir = temp_dir();
        fs::write(dir.path().join(FILE_NAME), "{ not json").expect("write");
        assert_eq!(
            load(dir.path()),
            (Settings::default(), LoadOutcome::Recovered)
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(BACKUP_NAME)).expect("backup kept"),
            "{ not json"
        );
        assert!(!dir.path().join(FILE_NAME).exists());
    }

    #[test]
    fn s80_file_from_a_newer_version_is_backed_up() {
        let dir = temp_dir();
        fs::write(dir.path().join(FILE_NAME), r#"{ "version": 99 }"#).expect("write");
        assert_eq!(load(dir.path()).1, LoadOutcome::Recovered);
        assert!(dir.path().join(BACKUP_NAME).exists());
    }

    #[test]
    fn missing_and_unknown_fields_are_tolerated() {
        let dir = temp_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{ "version": 1, "ui": { "language": "ar" }, "futureOption": true }"#,
        )
        .expect("write");
        let (settings, outcome) = load(dir.path());
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(settings.ui.language, Language::Ar);
        assert_eq!(settings.ui.theme, Theme::System);
        assert_eq!(settings.ui.last_tab, "home");
    }
}
