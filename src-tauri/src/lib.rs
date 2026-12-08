//! Miftah desktop app: wires the Windows platform layer, settings, tray and UI around the pure
//! logic in `miftah-core`.

mod auto;
mod commands;
mod digits;
mod i18n;
mod keyboard;
mod manual;
mod my_words;
mod packs;
mod platform;
mod settings;
mod shortcut;
mod store;
mod tray;
mod updates;
mod window;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use miftah_core::my_words::MyWords;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use settings::{LoadOutcome, Settings};

/// Where settings live, their current value and how they were loaded, the word packs, and the
/// user's My words.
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
    /// My words (FR-4.2) live in their own file, with their own load outcome and read-only rule.
    /// Readers take a snapshot, so a long conversion never holds up adding or removing a word.
    my_words: Mutex<Arc<MyWords>>,
    /// Held while My words change and are written, one change at a time. The snapshot lock above
    /// is only taken for an instant, so the keyboard hook never waits for the disk.
    my_words_change: Mutex<()>,
    my_words_outcome: Mutex<LoadOutcome>,
    my_words_read_only: bool,
    /// The conversion shortcut (FR-5.1).
    shortcut: shortcut::Shortcut,
    /// Auto mode (FR-8.3).
    auto: auto::Auto,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A load outcome for the UI. A recovery is reported only once.
fn take_once(outcome: &Mutex<LoadOutcome>) -> LoadOutcome {
    let mut outcome = lock(outcome);
    let current = *outcome;
    if current == LoadOutcome::Recovered {
        *outcome = LoadOutcome::Loaded;
    }
    current
}

impl AppState {
    fn new(
        dir: PathBuf,
        (settings, outcome): (Settings, LoadOutcome),
        packs: Vec<packs::Pack>,
        (my_words, my_words_outcome): (MyWords, LoadOutcome),
    ) -> Self {
        Self {
            dir,
            settings: Mutex::new(settings),
            packs,
            outcome: Mutex::new(outcome),
            read_only: outcome == LoadOutcome::Unavailable,
            tab_dirty: AtomicBool::new(false),
            my_words: Mutex::new(Arc::new(my_words)),
            my_words_change: Mutex::new(()),
            my_words_outcome: Mutex::new(my_words_outcome),
            my_words_read_only: my_words_outcome == LoadOutcome::Unavailable,
            shortcut: shortcut::Shortcut::default(),
            auto: auto::Auto::default(),
        }
    }

    fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    fn replace(&self, settings: Settings) {
        let mut current = lock(&self.settings);
        *current = settings;
        auto::refresh(self, &current);
    }

    fn lang(&self) -> i18n::Lang {
        i18n::current(lock(&self.settings).ui.language)
    }

    /// The settings' load outcome for the UI. A recovery is reported only once.
    fn take_outcome(&self) -> LoadOutcome {
        take_once(&self.outcome)
    }

    /// My words' load outcome for the Words tab. A recovery is reported only once.
    fn take_my_words_outcome(&self) -> LoadOutcome {
        take_once(&self.my_words_outcome)
    }

    /// The current My words, as a snapshot that stays valid while the list changes.
    fn my_words(&self) -> Arc<MyWords> {
        Arc::clone(&lock(&self.my_words))
    }

    /// Like [`Self::update`], for My words and their own file.
    fn update_my_words<T, E: ToString>(
        &self,
        change: impl FnOnce(&mut MyWords) -> Result<T, E>,
    ) -> Result<T, String> {
        let _changing = lock(&self.my_words_change);
        let current = self.my_words();
        let mut next = MyWords::clone(&current);
        let result = change(&mut next).map_err(|error| error.to_string())?;
        if next != *current {
            if !self.my_words_read_only {
                my_words::save(&self.dir, &next).map_err(|error| error.to_string())?;
            }
            *lock(&self.my_words) = Arc::new(next);
        }
        Ok(result)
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
            auto::refresh(self, &current);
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

/// Writes the remembered tab if it changed: when the window closes, on exit, and before an update
/// exits Miftah without one.
pub(crate) fn persist_tab(app: &AppHandle) {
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
        .plugin(shortcut::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            commands::set_pack_enabled,
            commands::get_convert_settings,
            commands::set_convert_settings,
            commands::get_my_words,
            commands::add_my_word,
            commands::remove_my_word,
            commands::take_notice,
            commands::start_shortcut_recording,
            commands::stop_shortcut_recording,
            commands::set_shortcut,
            commands::set_paused,
            commands::set_auto_settings,
            commands::set_start_with_windows,
            commands::set_update_settings,
            commands::check_for_updates,
            commands::restart_to_update
        ])
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Destroyed) {
                persist_tab(window.app_handle());
                // A window closed while recording a shortcut gives the current one back.
                shortcut::stop_recording(window.app_handle());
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
            // A missing file is an empty list; nothing is written until a word is added.
            let my_words = my_words::load(&dir);
            let lang = i18n::current(settings.ui.language);
            app.manage(AppState::new(dir, (settings, outcome), packs, my_words));
            app.manage(updates::Updates::default());
            tray::create(app.handle(), lang)?;
            // Select text anywhere, press the shortcut (FR-5.1). Registered with Windows, so no
            // keyboard hook runs; if another app holds it, Home says so.
            shortcut::register(app.handle());
            // Auto mode's keyboard hook runs only while it's on (ADR 0002).
            auto::apply(app.handle());
            // Once per start, in the background (F11, ADR 0014).
            updates::on_startup(app.handle());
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

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    fn state_in(dir: &std::path::Path, my_words: LoadOutcome) -> AppState {
        AppState::new(
            dir.to_owned(),
            (Settings::default(), LoadOutcome::Loaded),
            Vec::new(),
            (MyWords::default(), my_words),
        )
    }

    fn my_words_file(dir: &std::path::Path) -> PathBuf {
        dir.join("my-words.json")
    }

    #[test]
    fn s28_my_words_are_written_only_when_the_list_changes() {
        let dir = tempfile::tempdir().expect("temp dir");
        let state = state_in(dir.path(), LoadOutcome::FirstRun);
        state
            .update_my_words(|mine| mine.remove("API").then_some(()).ok_or("not listed"))
            .expect_err("nothing to remove");
        state
            .update_my_words(|_| Ok::<_, Infallible>(()))
            .expect("no change");
        assert!(
            !my_words_file(dir.path()).exists(),
            "nothing changed, nothing written"
        );

        state.update_my_words(|mine| mine.add("API")).expect("add");
        assert!(my_words_file(dir.path()).exists());
        let written = std::fs::metadata(my_words_file(dir.path()))
            .and_then(|meta| meta.modified())
            .expect("modified time");
        state
            .update_my_words(|mine| mine.add("api"))
            .expect("repeat");
        let after = std::fs::metadata(my_words_file(dir.path()))
            .and_then(|meta| meta.modified())
            .expect("modified time");
        assert_eq!(written, after, "a repeat in another case writes nothing");
    }

    #[test]
    fn s28_unreadable_my_words_are_never_overwritten() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(my_words_file(dir.path()), "locked elsewhere").expect("write");
        let state = state_in(dir.path(), LoadOutcome::Unavailable);
        state
            .update_my_words(|mine| mine.add("API"))
            .expect("add in memory");
        assert!(state.my_words().contains("API"), "works for this session");
        assert_eq!(
            std::fs::read_to_string(my_words_file(dir.path())).expect("read"),
            "locked elsewhere"
        );
    }

    #[test]
    fn a_snapshot_stays_as_it_was_while_the_list_changes() {
        let dir = tempfile::tempdir().expect("temp dir");
        let state = state_in(dir.path(), LoadOutcome::FirstRun);
        let before = state.my_words();
        state.update_my_words(|mine| mine.add("API")).expect("add");
        assert!(!before.contains("API"));
        assert!(state.my_words().contains("API"));
    }
}
