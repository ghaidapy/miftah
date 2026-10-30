//! User settings: one versioned JSON file, written atomically and only when something changes.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use miftah_core::keymap::Overrides;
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

/// One of the two layouts Miftah converts between, and the user's edits to it. What the layout
/// types is read from Windows at every start; only the edits are stored (FR-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutChoice {
    /// `InstalledLayout::id`, for example `00000401:0c01`.
    pub id: String,
    #[serde(default, skip_serializing_if = "Overrides::is_empty")]
    pub overrides: Overrides,
}

impl LayoutChoice {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            overrides: Overrides::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeyboardSettings {
    /// Unset until two layouts are installed.
    pub pair: Option<[LayoutChoice; 2]>,
    /// The user has looked at the Keyboard tab, so Home stops asking them to check their keys.
    pub reviewed: bool,
}

/// Word packs the user turned off (FR-4). Every other pack is on, including ones added later.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WordsSettings {
    pub disabled_packs: BTreeSet<String>,
}

/// Unknown fields are ignored and missing ones take their defaults, so older and newer files load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub ui: UiSettings,
    pub keyboard: KeyboardSettings,
    pub words: WordsSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            ui: UiSettings::default(),
            keyboard: KeyboardSettings::default(),
            words: WordsSettings::default(),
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
    /// The file exists but couldn't be read (for example locked by another program). Defaults are
    /// used in memory and nothing is saved this session, so the file is never overwritten.
    Unavailable,
}

/// Loads settings from `dir`. Never fails: problems fall back to defaults with an outcome.
pub fn load(dir: &Path) -> (Settings, LoadOutcome) {
    // A crash between writing and renaming can leave the temporary file behind.
    let _ = fs::remove_file(dir.join(TEMP_NAME));
    let path = dir.join(FILE_NAME);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (Settings::default(), LoadOutcome::FirstRun);
        }
        Err(_) => return (Settings::default(), LoadOutcome::Unavailable),
    };
    // Some editors (Windows PowerShell 5.1, older Notepad) start UTF-8 files with a byte-order
    // mark; a hand-edited file must still load rather than count as damaged.
    let parsed = String::from_utf8(bytes).ok().and_then(|text| {
        serde_json::from_str::<Settings>(text.strip_prefix('\u{feff}').unwrap_or(&text)).ok()
    });
    match parsed {
        Some(settings) if settings.version <= CURRENT_VERSION => (settings, LoadOutcome::Loaded),
        _ => match fs::rename(&path, dir.join(BACKUP_NAME)) {
            Ok(()) => (Settings::default(), LoadOutcome::Recovered),
            // Without a backup the damaged (or newer) file must never be overwritten, so it's
            // treated like an unreadable one: defaults in memory, nothing saved this session.
            Err(_) => (Settings::default(), LoadOutcome::Unavailable),
        },
    }
}

/// Writes settings to `dir`: a transient file is flushed to disk, then renamed over the real one,
/// so neither a crash nor a power cut can leave a half-written `settings.json`.
pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(TEMP_NAME);
    let json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    let mut file = fs::File::create(&temp)?;
    file.write_all(&json)?;
    file.sync_all()?;
    drop(file);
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
    fn s80_invalid_utf8_counts_as_damaged() {
        let dir = temp_dir();
        fs::write(dir.path().join(FILE_NAME), [0xff, 0xfe, 0x00]).expect("write");
        assert_eq!(load(dir.path()).1, LoadOutcome::Recovered);
        assert!(dir.path().join(BACKUP_NAME).exists());
    }

    #[test]
    #[allow(
        clippy::permissions_set_readonly_false,
        reason = "the test makes its backup writable again so the temp dir can be removed"
    )]
    fn s80_a_damaged_file_that_cant_be_backed_up_is_never_overwritten() {
        let dir = temp_dir();
        let path = dir.path().join(FILE_NAME);
        let backup = dir.path().join(BACKUP_NAME);
        fs::write(&path, "{ damaged").expect("write");
        // A read-only backup from an earlier recovery makes the rename fail.
        fs::write(&backup, "older backup").expect("write backup");
        let mut permissions = fs::metadata(&backup).expect("metadata").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&backup, permissions.clone()).expect("read-only");

        assert_eq!(load(dir.path()).1, LoadOutcome::Unavailable);
        assert_eq!(fs::read_to_string(&path).expect("kept"), "{ damaged");

        permissions.set_readonly(false);
        fs::set_permissions(&backup, permissions).expect("writable again for cleanup");
    }

    #[test]
    fn a_file_saved_with_a_utf8_byte_order_mark_loads() {
        let dir = temp_dir();
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(br#"{ "version": 1, "ui": { "language": "ar" } }"#);
        fs::write(dir.path().join(FILE_NAME), bytes).expect("write");
        let (settings, outcome) = load(dir.path());
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(settings.ui.language, Language::Ar);
        assert!(!dir.path().join(BACKUP_NAME).exists());
    }

    #[test]
    fn a_leftover_temp_file_is_removed_on_load() {
        let dir = temp_dir();
        fs::write(dir.path().join(TEMP_NAME), "partial").expect("write");
        load(dir.path());
        assert!(!dir.path().join(TEMP_NAME).exists());
    }

    /// A file another program holds open without sharing (antivirus, sync clients) must not be
    /// treated as damaged, renamed or overwritten.
    #[cfg(windows)]
    #[test]
    fn a_locked_file_is_unavailable_and_left_alone() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = temp_dir();
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, r#"{ "version": 1 }"#).expect("write");
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("lock");
        assert_eq!(
            load(dir.path()),
            (Settings::default(), LoadOutcome::Unavailable)
        );
        drop(lock);
        assert!(path.exists());
        assert!(!dir.path().join(BACKUP_NAME).exists());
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
