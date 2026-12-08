//! User settings: one versioned JSON file, written atomically and only when something changes.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use miftah_core::keymap::Overrides;
use serde::{Deserialize, Serialize};

use crate::shortcut;
pub use crate::store::LoadOutcome;
use crate::store::{self, Files, Versioned};

pub const FILE_NAME: &str = "settings.json";
pub const BACKUP_NAME: &str = "settings.bak.json";
const TEMP_NAME: &str = "settings.json.tmp";
pub const CURRENT_VERSION: u32 = 1;
const FILES: Files = Files {
    name: FILE_NAME,
    backup: BACKUP_NAME,
    temp: TEMP_NAME,
};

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

/// Manual conversion (FR-5.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ManualSettings {
    /// The "select text first" hint was shown; it appears only once (S20).
    pub hint_shown: bool,
    /// The conversion shortcut as Home shows it, such as `Ctrl+Alt+Space` (FR-6).
    pub shortcut: String,
}

impl Default for ManualSettings {
    fn default() -> Self {
        Self {
            hint_shown: false,
            shortcut: shortcut::keys::DEFAULT.to_owned(),
        }
    }
}

/// The Convert tab (FR-5.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConvertSettings {
    /// After the shortcut converts text, the app's keyboard switches to the result's language.
    pub switch_keyboard: bool,
    /// Numbers follow the converted text: 2026 ⇄ ٢٠٢٦ (FR-7).
    pub swap_numbers: bool,
}

impl Default for ConvertSettings {
    fn default() -> Self {
        Self {
            switch_keyboard: true,
            swap_numbers: false,
        }
    }
}

/// Auto mode (FR-8): off by default; Manual mode is the default (ADR 0002).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoSettings {
    /// Fix each word typed in the wrong layout on Space.
    pub enabled: bool,
    /// The shortest word, in letters, that's fixed.
    pub shortest: u8,
    /// Leave words alone while Caps Lock is on (S39). Turned off, they're fixed as the keys
    /// typed them, small letters and all.
    pub caps_lock_pause: bool,
    /// Never change what's typed in a password field (S45). Asked of UI Automation right before
    /// a fix, before anything there is read (ADR 0012).
    pub password_pause: bool,
}

impl Default for AutoSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            shortest: 2,
            caps_lock_pause: true,
            password_pause: true,
        }
    }
}

/// Updates (FR-12.2, F11): checked automatically by default. Off, Miftah makes no network request
/// unless you press Check now (S63).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSettings {
    pub automatic: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { automatic: true }
    }
}

/// Unknown fields are ignored and missing ones take their defaults, so older and newer files load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub ui: UiSettings,
    pub keyboard: KeyboardSettings,
    pub words: WordsSettings,
    pub manual: ManualSettings,
    pub convert: ConvertSettings,
    /// Miftah is turned off (FR-6.2): its shortcut goes back to other apps until it's on again.
    pub paused: bool,
    pub auto: AutoSettings,
    pub updates: UpdateSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            ui: UiSettings::default(),
            keyboard: KeyboardSettings::default(),
            words: WordsSettings::default(),
            manual: ManualSettings::default(),
            convert: ConvertSettings::default(),
            paused: false,
            auto: AutoSettings::default(),
            updates: UpdateSettings::default(),
        }
    }
}

impl Versioned for Settings {
    const CURRENT: u32 = CURRENT_VERSION;

    fn version(&self) -> u32 {
        self.version
    }
}

/// Loads settings from `dir`. Never fails: problems fall back to defaults with an outcome (S80).
pub fn load(dir: &Path) -> (Settings, LoadOutcome) {
    store::load(dir, &FILES)
}

/// Writes settings to `dir` atomically.
pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    store::save(dir, &FILES, settings)
}

#[cfg(test)]
mod tests {
    use std::fs;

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
        assert!(
            settings.convert.switch_keyboard,
            "a file from before FR-5.2 gets the switch on"
        );
        assert_eq!(
            settings.manual.shortcut, "Ctrl+Alt+Space",
            "a file from before FR-6 gets the default shortcut"
        );
        assert!(!settings.paused, "a file from before FR-6.2 is on");
        assert_eq!(
            settings.auto,
            AutoSettings::default(),
            "Manual mode, as before FR-8"
        );
        assert!(
            settings.auto.caps_lock_pause,
            "Auto mode pauses with Caps Lock on"
        );
        assert!(
            settings.auto.password_pause,
            "a file without Auto mode settings pauses in password fields"
        );
        assert!(
            settings.updates.automatic,
            "a file from before FR-12.2 checks for updates"
        );
    }

    #[test]
    fn s45_auto_settings_from_before_fr9_pause_in_password_fields() {
        let dir = temp_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{ "version": 1, "auto": { "enabled": true, "shortest": 3, "capsLockPause": false } }"#,
        )
        .expect("write");
        let (settings, outcome) = load(dir.path());
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert!(settings.auto.enabled);
        assert_eq!(settings.auto.shortest, 3);
        assert!(!settings.auto.caps_lock_pause);
        assert!(
            settings.auto.password_pause,
            "on, though Auto mode was set up"
        );
    }
}
