//! Typed IPC between the UI and the Rust side.

#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri hands command arguments over by value"
)]

use std::sync::atomic::Ordering;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::AppState;
use crate::i18n::{self, Lang};
use crate::settings::{self, LoadOutcome, UiSettings};
use crate::{tray, window};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    ui: UiSettings,
    outcome: LoadOutcome,
    resolved_language: Lang,
    version: String,
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsView {
    let settings = state.settings();
    SettingsView {
        resolved_language: i18n::current(settings.ui.language),
        ui: settings.ui,
        outcome: state.take_outcome(),
        version: app.package_info().version.to_string(),
    }
}

/// Applies interface settings and saves them (only when they changed); returns the resolved
/// language. While the settings file is unreadable (`read_only`), changes last for the session
/// in memory but are never written, so the unreadable file can't be overwritten.
#[tauri::command]
pub fn set_ui_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    ui: UiSettings,
) -> Result<Lang, String> {
    let lang = i18n::current(ui.language);
    let mut settings = state.settings();
    if settings.ui == ui {
        return Ok(lang);
    }
    let language_changed = settings.ui.language != ui.language;
    settings.ui = ui;
    if !state.read_only {
        settings::save(&state.dir, &settings).map_err(|error| error.to_string())?;
        state.tab_dirty.store(false, Ordering::Relaxed);
    }
    state.replace(settings);
    if language_changed {
        tray::relabel(&app, lang);
        window::retitle(&app, lang);
    }
    Ok(lang)
}

/// Remembers the open tab in memory only; it's written once, when the window closes.
#[tauri::command]
pub fn remember_tab(state: State<'_, AppState>, tab: String) {
    let mut settings = state.settings();
    if settings.ui.last_tab != tab {
        settings.ui.last_tab = tab;
        state.replace(settings);
        state.tab_dirty.store(true, Ordering::Relaxed);
    }
}
