//! The Miftah window exists only while it's open (F2): it's created on demand and destroyed on
//! close, so `WebView2` isn't kept in memory while Miftah sits in the tray.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::AppState;
use crate::{i18n, updates};

pub const LABEL: &str = "main";

/// Brings the window to the front, creating it if it isn't open.
pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // Opening it (not bringing an open one forward) asks again if no check worked in the last
    // day (F11): no timer runs.
    updates::on_window_open(app);
    // A second launch can call this before setup has stored the state; fall back to English.
    let lang = app
        .try_state::<AppState>()
        .map_or(i18n::Lang::En, |state| state.lang());
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title(i18n::text(lang, "app.name"))
        .inner_size(600.0, 520.0)
        .min_inner_size(480.0, 440.0)
        .center()
        .build();
    if let Ok(window) = built {
        let _ = window.set_focus();
    }
}

/// Retitles the open window after a language change.
pub fn retitle(app: &AppHandle, lang: i18n::Lang) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.set_title(&i18n::text(lang, "app.name"));
    }
}
