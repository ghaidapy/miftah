//! Miftah desktop app: wires the Windows platform layer, settings, tray and UI around the pure
//! logic in `miftah-core`.

mod commands;
mod i18n;
mod keyboard;
mod packs;
mod platform;
mod settings;
mod tray;
mod window;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use settings::{LoadOutcome, Settings};

/// Where settings live, their current value and how they were loaded, and the word packs.
pub struct AppState {
    dir: PathBuf,
    settings: Mutex<Settings>,
    /// Loaded once at start; they never change while Miftah runs.
    packs: Vec<packs::Pack>,
    /// Reported to the UI once: a recovery notice shouldn't repeat every time the window opens.
    outcome: Mutex<LoadOutcome>,
    /// The file existed but couldn't be read, so it must never be overwritten this session.
    read_only: bool,
    /// The remembered tab changed in memory and still needs writing (done once, on close).
    tab_dirty: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    fn new(
        dir: PathBuf,
        settings: Settings,
        outcome: LoadOutcome,
        packs: Vec<packs::Pack>,
    ) -> Self {
        Self {
            dir,
            settings: Mutex::new(settings),
            packs,
            outcome: Mutex::new(outcome),
            read_only: outcome == LoadOutcome::Unavailable,
            tab_dirty: AtomicBool::new(false),
        }
    }

    fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    fn replace(&self, settings: Settings) {
        *lock(&self.settings) = settings;
    }

    fn lang(&self) -> i18n::Lang {
        i18n::current(lock(&self.settings).ui.language)
    }

    /// The load outcome for the UI. A recovery is reported only once.
    fn take_outcome(&self) -> LoadOutcome {
        let mut outcome = lock(&self.outcome);
        let current = *outcome;
        if current == LoadOutcome::Recovered {
            *outcome = LoadOutcome::Loaded;
        }
        current
    }

    /// Applies a change under the lock and writes the result if anything changed, unless the file
    /// was unreadable at start. A failed write leaves the stored settings as they were.
    fn update<T, E: ToString>(
        &self,
        change: impl FnOnce(&mut Settings) -> Result<T, E>,
    ) -> Result<T, String> {
        let mut current = lock(&self.settings);
        let mut next = current.clone();
        let result = change(&mut next).map_err(|error| error.to_string())?;
        if next != *current {
            if !self.read_only {
                settings::save(&self.dir, &next).map_err(|error| error.to_string())?;
                self.tab_dirty.store(false, Ordering::Relaxed);
            }
            *current = next;
        }
        Ok(result)
    }

    /// Writes the remembered tab if it changed. Called when the window closes and on exit, so
    /// switching tabs never touches the disk.
    fn persist_tab(&self) {
        if self.read_only || !self.tab_dirty.swap(false, Ordering::Relaxed) {
            return;
        }
        let _ = settings::save(&self.dir, &self.settings());
    }
}

/// `%APPDATA%\Miftah`, or `MIFTAH_CONFIG_DIR` when set (tests and manual QA use a scratch folder).
fn config_dir(app: &tauri::App) -> tauri::Result<PathBuf> {
    if let Some(dir) = std::env::var_os("MIFTAH_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    Ok(app.path().config_dir()?.join("Miftah"))
}

fn persist_tab(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.persist_tab();
    }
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
            commands::set_ui_settings,
            commands::remember_tab,
            commands::get_keyboard,
            commands::choose_layout,
            commands::set_key,
            commands::reset_keyboard,
            commands::mark_keyboard_reviewed,
            commands::open_language_settings,
            commands::convert_text,
            commands::get_packs,
            commands::set_pack_enabled
        ])
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Destroyed) {
                persist_tab(window.app_handle());
            }
        })
        .setup(|app| {
            let dir = config_dir(app)?;
            let (mut settings, outcome) = settings::load(&dir);
            // Pick (or re-find) the two layouts to convert between (FR-2) before anything else.
            let installed = platform::installed_layouts();
            let paired = keyboard::ensure_pair(&mut settings.keyboard, &installed);
            let keyboard_missing = keyboard::needs_attention(&settings.keyboard, &installed);
            if outcome == LoadOutcome::FirstRun || (paired && outcome != LoadOutcome::Unavailable) {
                // One write: marks the first run as done and stores the pair. If it fails, the
                // window just opens again next time.
                let _ = settings::save(&dir, &settings);
            }
            // Memory-mapped, so even large packs cost almost no private memory (F1, ADR 0004).
            // Without them conversion still works, only without word lists (S82).
            let packs = app
                .path()
                .resource_dir()
                .map(|dir| packs::load(&dir.join("packs")))
                .unwrap_or_default();
            let lang = i18n::current(settings.ui.language);
            app.manage(AppState::new(dir, settings, outcome, packs));
            tray::create(app.handle(), lang)?;
            // Open on first run, after a recovery or read failure so the notice is seen, and when
            // a chosen keyboard was removed from Windows (F1, S81).
            if outcome != LoadOutcome::Loaded || keyboard_missing {
                window::show(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Miftah failed to start");

    app.run(|app, event| match event {
        // Closing the window keeps Miftah in the tray; only Quit (an explicit exit code) ends it.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Exit => persist_tab(app),
        _ => {}
    });
}
