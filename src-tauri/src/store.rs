//! Miftah's own small files (`settings.json`, `my-words.json`): versioned JSON, written atomically
//! and only when something changes, and never overwritten when they can't be read.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// A stored file's name, the name a damaged copy is kept under, and the transient name a save
/// writes before renaming.
pub struct Files {
    pub name: &'static str,
    pub backup: &'static str,
    pub temp: &'static str,
}

/// A file format with a version, so a file written by a newer Miftah is never misread.
pub trait Versioned {
    const CURRENT: u32;
    fn version(&self) -> u32;
}

/// How loading went, so the app can react: open the window on first run, explain a recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoadOutcome {
    Loaded,
    FirstRun,
    /// The file was damaged or from an unknown version: it was kept under its backup name (S80).
    Recovered,
    /// The file exists but couldn't be read (for example locked by another program). Defaults are
    /// used in memory and nothing is saved this session, so the file is never overwritten.
    Unavailable,
}

/// Loads a file from `dir`. Never fails: problems fall back to defaults with an outcome.
pub fn load<T: DeserializeOwned + Default + Versioned>(
    dir: &Path,
    files: &Files,
) -> (T, LoadOutcome) {
    // A crash between writing and renaming can leave the transient file behind.
    let _ = fs::remove_file(dir.join(files.temp));
    let path = dir.join(files.name);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (T::default(), LoadOutcome::FirstRun);
        }
        Err(_) => return (T::default(), LoadOutcome::Unavailable),
    };
    // Some editors (Windows PowerShell 5.1, older Notepad) start UTF-8 files with a byte-order
    // mark; a hand-edited file must still load rather than count as damaged.
    let parsed = String::from_utf8(bytes).ok().and_then(|text| {
        serde_json::from_str::<T>(text.strip_prefix('\u{feff}').unwrap_or(&text)).ok()
    });
    match parsed {
        Some(value) if value.version() <= T::CURRENT => (value, LoadOutcome::Loaded),
        _ => match fs::rename(&path, dir.join(files.backup)) {
            Ok(()) => (T::default(), LoadOutcome::Recovered),
            // Without a backup the damaged (or newer) file must never be overwritten, so it's
            // treated like an unreadable one: defaults in memory, nothing saved this session.
            Err(_) => (T::default(), LoadOutcome::Unavailable),
        },
    }
}

/// Writes a file to `dir`: a transient file is flushed to disk, then renamed over the real one,
/// so neither a crash nor a power cut can leave a half-written file. A failed save removes the
/// transient file rather than leaving it until the next start.
pub fn save<T: Serialize>(dir: &Path, files: &Files, value: &T) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let temp = dir.join(files.temp);
    let written = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(&json)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, dir.join(files.name))
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}
