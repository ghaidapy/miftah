//! Updates (FR-12.2, F11, ADR 0014). Miftah asks GitHub Releases for a newer version when it
//! starts, and again when its window opens if no check has worked in the last day: no timer runs
//! in between. A newer version is offered in General and the tray as "Restart to update" (S70).
//! Only then is it downloaded and its signature checked (the updater refuses one that doesn't
//! verify, S71), and its installer run. With automatic checks off, Miftah makes no network request
//! unless you press Check now (S63).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{AppState, lock, persist_tab, tray, window};

/// How long after a check that worked opening the window asks again.
const AGAIN_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// How long the reply's first bytes (connecting and the redirect included), or a later pause in
/// the data, may take before the check or the download counts as failed: a stalled connection (a
/// proxy, a captive portal) mustn't leave "Checking" or "Downloading" for good. A slow download
/// that keeps arriving isn't cut off.
const STALLED_AFTER: Duration = Duration::from_secs(30);

/// Where updates stand, as General shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Status {
    /// Not checked yet in this run.
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// The check failed (offline, or no release to read).
    Failed,
    /// A newer version: "Restart to update" downloads and installs it.
    Available {
        version: String,
    },
    /// Downloading it and checking its signature; then its installer runs and Miftah exits.
    Installing {
        version: String,
    },
    /// The download, its signature or its installer failed (S71). This version keeps running and
    /// "Restart to update" tries again.
    InstallFailed {
        version: String,
    },
}

impl Status {
    /// A newer version is known and not being installed, so "Restart to update" is offered.
    pub fn offers_restart(&self) -> bool {
        self.start_install().is_some()
    }

    /// Check now, or a check that's due: it starts unless one runs or a newer version is known.
    fn start_check(&self) -> Option<Self> {
        matches!(self, Self::Idle | Self::UpToDate | Self::Failed).then_some(Self::Checking)
    }

    /// How a check ended: the newer version it found, none, or it failed.
    fn checked(found: Result<Option<String>, ()>) -> Self {
        match found {
            Ok(Some(version)) => Self::Available { version },
            Ok(None) => Self::UpToDate,
            Err(()) => Self::Failed,
        }
    }

    /// "Restart to update": installs the offered version, unless none is offered or it's already
    /// installing (pressed twice, or in the tray while General's press downloads).
    fn start_install(&self) -> Option<Self> {
        match self {
            Self::Available { version } | Self::InstallFailed { version } => {
                Some(Self::Installing {
                    version: version.clone(),
                })
            }
            _ => None,
        }
    }

    /// The install failed and Miftah is still running: the same version is offered again (S71).
    fn install_failed(self) -> Self {
        match self {
            Self::Installing { version } => Self::InstallFailed { version },
            other => other,
        }
    }
}

/// The updater's state for this run. Nothing of it is written to disk, and the newer version is
/// only its details until "Restart to update" downloads it (S60).
#[derive(Default)]
pub struct Updates {
    status: Mutex<Status>,
    /// When a check last worked.
    last_check: Mutex<Option<Instant>>,
    available: Mutex<Option<Update>>,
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
    if checks_by_itself(automatic(app), cfg!(debug_assertions)) {
        check(app);
    }
}

/// When the window opens: check again unless a check worked in the last day.
pub fn on_window_open(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    let last = *lock(&updates.last_check);
    if checks_by_itself(automatic(app), cfg!(debug_assertions)) && due(last, Instant::now()) {
        check(app);
    }
}

/// Asks for a newer version, in the background. Does nothing while a check or an install runs,
/// or once a newer version is known.
pub fn check(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    {
        let mut status = lock(&updates.status);
        let Some(checking) = status.start_check() else {
            return;
        };
        *status = checking;
    }
    changed(app, false);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let found = find(&app).await;
        let Some(updates) = app.try_state::<Updates>() else {
            return;
        };
        let found = match found {
            Ok(found) => {
                *lock(&updates.last_check) = Some(Instant::now());
                let version = found.as_ref().map(|update| update.version.clone());
                *lock(&updates.available) = found;
                Ok(version)
            }
            Err(_) => Err(()),
        };
        let status = Status::checked(found);
        let offer = status.offers_restart();
        *lock(&updates.status) = status;
        changed(&app, offer);
    });
}

/// The newer version on GitHub Releases, if there is one: one request for `latest.json`.
async fn find(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    let handle = app.clone();
    app.updater_builder()
        // The client settings reach the download too; the updater's own `timeout` doesn't.
        .configure_client(|client| {
            client
                .connect_timeout(STALLED_AFTER)
                .read_timeout(STALLED_AFTER)
        })
        .on_before_exit(move || before_exit(&handle))
        .build()?
        .check()
        .await
}

/// "Restart to update": downloads the newer version, checks its signature and runs its installer
/// as a passive update (`/UPDATE`), which starts the new version; this one exits. If a step fails,
/// this version keeps running, says so, and offers it again (S71).
pub fn restart(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    let Some(update) = lock(&updates.available).clone() else {
        return;
    };
    {
        let mut status = lock(&updates.status);
        let Some(installing) = status.start_install() else {
            return;
        };
        *status = installing;
    }
    changed(app, true);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // On success `install` doesn't return: the installer runs and Miftah exits.
        if let Ok(bytes) = update.download(|_, _| {}, || {}).await {
            let _ = update.install(bytes);
        }
        // Still here: a step failed. The installer may have failed to start after `before_exit`.
        tray::set_visible(&app, true);
        if let Some(updates) = app.try_state::<Updates>() {
            let mut status = lock(&updates.status);
            *status = std::mem::take(&mut *status).install_failed();
        }
        changed(&app, true);
    });
}

/// Just before the installer runs and Miftah exits: keep the remembered tab, and hide the tray
/// icon so none is left behind; the window closes as Miftah exits. This replaces the updater's
/// own cleanup, which removes every tray icon: hiding ours lets a failed start show it again.
fn before_exit(app: &AppHandle) {
    persist_tab(app);
    tray::set_visible(app, false);
}

/// Shows a new status in the window, and in the tray when its "Restart to update" item comes or
/// goes: rebuilding the menu for any other change could close it under the pointer.
fn changed(app: &AppHandle, offer_changed: bool) {
    if offer_changed && let Some(state) = app.try_state::<AppState>() {
        tray::relabel(app, state.lang());
    }
    let _ = app.emit_to(window::LABEL, "state", ());
}

fn automatic(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|state| state.settings().updates.automatic)
}

/// Whether Miftah checks without Check now: only with automatic checks on, and never in a
/// development build (S63).
fn checks_by_itself(automatic: bool, development: bool) -> bool {
    automatic && !development
}

/// Whether a check is due: none worked yet in this run, or the last that did was a day or more ago.
fn due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= AGAIN_AFTER)
}

/// Removes the folders the updater leaves in the temp folder: it unpacks the installer into
/// `Miftah-<version>-updater-…`, which outlives the update it ran. One the installer still held
/// at this start goes at the next.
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

    fn offered() -> Status {
        Status::Available {
            version: "0.1.1".to_owned(),
        }
    }

    fn installing() -> Status {
        Status::Installing {
            version: "0.1.1".to_owned(),
        }
    }

    fn failed_install() -> Status {
        Status::InstallFailed {
            version: "0.1.1".to_owned(),
        }
    }

    #[test]
    fn f11_a_check_is_due_at_first_and_a_day_after_the_last() {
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
    fn f11_a_check_starts_only_when_none_runs_and_nothing_newer_is_known() {
        for status in [Status::Idle, Status::UpToDate, Status::Failed] {
            assert_eq!(status.start_check(), Some(Status::Checking), "{status:?}");
        }
        for status in [Status::Checking, offered(), installing(), failed_install()] {
            assert_eq!(status.start_check(), None, "{status:?}");
        }
    }

    #[test]
    fn f11_a_check_ends_up_to_date_with_an_offer_or_failed() {
        assert_eq!(Status::checked(Ok(None)), Status::UpToDate);
        assert_eq!(Status::checked(Ok(Some("0.1.1".to_owned()))), offered());
        assert_eq!(Status::checked(Err(())), Status::Failed);
    }

    #[test]
    fn s63_off_or_in_development_nothing_checks_by_itself() {
        assert!(checks_by_itself(true, false));
        assert!(!checks_by_itself(false, false));
        assert!(!checks_by_itself(true, true));
        assert!(!checks_by_itself(false, true));
    }

    #[test]
    fn s70_restart_installs_the_offered_version_once() {
        assert!(offered().offers_restart());
        assert_eq!(offered().start_install(), Some(installing()));
        // Pressed again, or in the tray while General's press downloads: no second install.
        assert!(!installing().offers_restart());
        assert_eq!(installing().start_install(), None);
        for status in [
            Status::Idle,
            Status::Checking,
            Status::UpToDate,
            Status::Failed,
        ] {
            assert!(!status.offers_restart(), "{status:?}");
            assert_eq!(status.start_install(), None, "{status:?}");
        }
    }

    #[test]
    fn s71_a_failed_install_offers_the_same_version_again() {
        assert_eq!(installing().install_failed(), failed_install());
        assert!(failed_install().offers_restart());
        assert_eq!(failed_install().start_install(), Some(installing()));
        // Only an install can fail; any other status stays as it is.
        assert_eq!(Status::UpToDate.install_failed(), Status::UpToDate);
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
        assert_eq!(
            serde_json::to_value(offered()).expect("json"),
            serde_json::json!({ "kind": "available", "version": "0.1.1" })
        );
        assert_eq!(
            serde_json::to_value(Status::UpToDate).expect("json"),
            serde_json::json!({ "kind": "upToDate" })
        );
        assert_eq!(
            serde_json::to_value(failed_install()).expect("json"),
            serde_json::json!({ "kind": "installFailed", "version": "0.1.1" })
        );
    }
}
