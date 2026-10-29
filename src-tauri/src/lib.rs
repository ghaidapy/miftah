//! Miftah desktop app: wires the Windows platform layer, settings, tray and UI around the pure
//! logic in `miftah-core`.

mod commands;
mod i18n;
mod settings;
mod tray;
mod window;

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use tauri::{Manager, RunEvent};

use settings::{LoadOutcome, Settings};

/// Where settings live, their current value and how they were loaded.
pub struct AppState {
    dir: PathBuf,
    settings: Mutex<Settings>,
    outcome: LoadOutcome,
}

impl AppState {
    fn settings(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn replace(&self, settings: Settings) {
        *self.settings.lock().unwrap_or_else(PoisonError::into_inner) = settings;
    }

    fn lang(&self) -> i18n::Lang {
        i18n::current(self.settings().ui.language)
    }
}

/// `%APPDATA%\Miftah`, or `MIFTAH_CONFIG_DIR` when set (tests and manual QA use a scratch folder).
fn config_dir(app: &tauri::App) -> tauri::Result<PathBuf> {
    if let Some(dir) = std::env::var_os("MIFTAH_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    Ok(app.path().config_dir()?.join("Miftah"))
}

/// Starts Miftah and blocks until it exits.
///
/// # Panics
///
/// Panics if the Tauri runtime cannot start, for example when the `WebView2` runtime is missing.
pub fn run() {
    let app = tauri::Builder::default()
        // Registered first: a second launch brings this copy's window forward instead (S04).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app);
        }))
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_ui_settings
        ])
        .setup(|app| {
            let dir = config_dir(app)?;
            let (settings, outcome) = settings::load(&dir);
            if outcome == LoadOutcome::FirstRun {
                // Marks the first run as done. If it fails, the window just opens again next time.
                let _ = settings::save(&dir, &settings);
            }
            let lang = i18n::current(settings.ui.language);
            app.manage(AppState {
                dir,
                settings: Mutex::new(settings),
                outcome,
            });
            tray::create(app.handle(), lang)?;
            // Open on first run, and after a recovery so the notice is seen (F1, S80).
            if outcome != LoadOutcome::Loaded {
                window::show(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Miftah failed to start");

    app.run(|_app, event| {
        // Closing the window keeps Miftah in the tray; only Quit (an explicit exit code) ends it.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
