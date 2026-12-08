//! Updates (FR-12.2, F11, ADR 0014). Miftah asks GitHub Releases for a newer version when it
//! starts, and again when its window opens a day or more after the last check: no timer runs in
//! between. A newer version is downloaded in the background and its signature checked (the
//! updater refuses one that doesn't verify, S71); then General and the tray offer "Restart to
//! update" (S70). With automatic checks off, Miftah makes no network request unless you press
//! Check now (S63).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{AppState, lock, tray, window};

/// How long after a check opening the window asks again.
const AGAIN_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// Where updates stand, as General shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Status {
    /// Not checked yet in this run.
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// Downloaded and verified: a restart installs it.
    Ready {
        version: String,
    },
    /// The check or the download failed (offline, or no release to read).
    Failed,
}

/// The updater's state for this run. Nothing of it is written to disk.
#[derive(Default)]
pub struct Updates {
    status: Mutex<Status>,
    last_check: Mutex<Option<Instant>>,
    ready: Mutex<Option<(Update, Vec<u8>)>>,
}

/// Where updates stand now.
pub fn status(app: &AppHandle) -> Status {
    app.try_state::<Updates>()
        .map(|updates| lock(&updates.status).clone())
        .unwrap_or_default()
}

/// At startup: tidy what an earlier update left, then check, unless automatic checks are off or
/// this is a development build.
pub fn on_startup(app: &AppHandle) {
    std::thread::spawn(remove_leftovers);
    if automatic(app) && !cfg!(debug_assertions) {
        check(app);
    }
}

/// When the window opens: check again if the last check was a day or more ago.
pub fn on_window_open(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    let last = *lock(&updates.last_check);
    if automatic(app) && !cfg!(debug_assertions) && due(last, Instant::now()) {
        check(app);
    }
}

/// Asks for a newer version and downloads it, in the background. Does nothing while a check runs
/// or once an update is ready.
pub fn check(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    {
        let mut status = lock(&updates.status);
        if matches!(*status, Status::Checking | Status::Ready { .. }) {
            return;
        }
        *status = Status::Checking;
    }
    *lock(&updates.last_check) = Some(Instant::now());
    changed(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let found = fetch(&app).await;
        let Some(updates) = app.try_state::<Updates>() else {
            return;
        };
        let status = match found {
            Ok(Some((update, bytes))) => {
                let version = update.version.clone();
                *lock(&updates.ready) = Some((update, bytes));
                Status::Ready { version }
            }
            Ok(None) => Status::UpToDate,
            Err(_) => Status::Failed,
        };
        *lock(&updates.status) = status;
        changed(&app);
    });
}

/// The newer version, downloaded and verified, if there is one.
async fn fetch(app: &AppHandle) -> tauri_plugin_updater::Result<Option<(Update, Vec<u8>)>> {
    let Some(update) = app.updater()?.check().await? else {
        return Ok(None);
    };
    let bytes = update.download(|_, _| {}, || {}).await?;
    Ok(Some((update, bytes)))
}

/// Installs the ready update: the installer runs quietly (`/UPDATE`, passive) and starts the new
/// version, and this one exits. `Err` if nothing is ready or the installer couldn't start.
pub fn restart(app: &AppHandle) -> Result<(), String> {
    let updates = app.try_state::<Updates>().ok_or("no updater")?;
    let (update, bytes) = lock(&updates.ready).take().ok_or("no update is ready")?;
    update.install(bytes).map_err(|error| error.to_string())
}

/// Shows a new status in the tray and the window.
fn changed(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        tray::relabel(app, state.lang());
    }
    let _ = app.emit_to(window::LABEL, "state", ());
}

fn automatic(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|state| state.settings().updates.automatic)
}

/// Whether a check is due: never checked in this run, or a day or more ago.
fn due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= AGAIN_AFTER)
}

/// Removes the folders the updater leaves in the temp folder: it unpacks the installer into
/// `Miftah-<version>-updater-…`, which outlives the update it ran.
fn remove_leftovers() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        if is_leftover(&entry.file_name().to_string_lossy()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn is_leftover(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with("miftah-") && name.contains("-updater-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s70_a_check_is_due_at_first_and_a_day_after_the_last() {
        let checked = Instant::now();
        assert!(due(None, checked));
        let hour = Duration::from_secs(60 * 60);
        assert!(!due(Some(checked), checked + hour));
        assert!(!due(Some(checked), checked + hour * 23));
        assert!(due(Some(checked), checked + AGAIN_AFTER));
        assert!(due(Some(checked), checked + AGAIN_AFTER + hour));
        // A clock that seems to run back (sleep, a changed time) isn't a day later.
        assert!(!due(Some(checked + hour), checked));
    }

    #[test]
    fn s70_only_the_updaters_own_folders_are_tidied() {
        assert!(is_leftover("Miftah-0.1.1-updater-a1B2c3"));
        assert!(is_leftover("miftah-0.2.0-updater-zz"));
        assert!(!is_leftover("Miftah"));
        assert!(!is_leftover("miftah-settings"));
        assert!(!is_leftover("Other-0.1.1-updater-x"));
    }

    #[test]
    fn s70_the_status_reads_as_the_window_expects() {
        let ready = Status::Ready {
            version: "0.1.1".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(&ready).expect("json"),
            serde_json::json!({ "kind": "ready", "version": "0.1.1" })
        );
        assert_eq!(
            serde_json::to_value(Status::UpToDate).expect("json"),
            serde_json::json!({ "kind": "upToDate" })
        );
    }
}
