//! Typed IPC between the UI and the Rust side.

#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri hands command arguments over by value"
)]

use std::convert::Infallible;
use std::sync::atomic::Ordering;

use miftah_core::convert::{self, NoLexicon};
use miftah_core::keymap::{self, Keymap, Layer, Overrides, ScanCode};
use miftah_core::my_words;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::i18n::{self, Lang};
use crate::keyboard::{self, KeyboardError, KeyboardView};
use crate::packs::{self, PackView};
use crate::platform::{self, InstalledLayout};
use crate::settings::{
    self, AutoSettings, ConvertSettings, LoadOutcome, Settings, UiSettings, UpdateSettings,
};
use crate::shortcut::{self, Notice};
use crate::updates;
use crate::{AppState, auto, digits, lock};
use crate::{tray, window};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    ui: UiSettings,
    outcome: LoadOutcome,
    resolved_language: Lang,
    version: String,
    /// Home asks the user to check their keys until they've opened the Keyboard tab (S02), and
    /// whenever the keyboards need attention (S03, S81).
    keyboard_reviewed: bool,
    keyboard_status: keyboard::Status,
    shortcut: ShortcutView,
    /// Miftah is turned off (FR-6.2).
    paused: bool,
    /// Auto mode (FR-8.3).
    auto: AutoSettings,
    /// Windows starts this copy at sign-in (S73), as its Run key says.
    start_with_windows: bool,
    /// Updates: the setting, and where they stand (F11).
    updates: UpdateSettings,
    update: updates::Status,
}

/// The conversion shortcut as Home shows it (FR-5.1, FR-6).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutView {
    /// The keys, for example `["Ctrl", "Alt", "Space"]`.
    keys: Vec<String>,
    /// Windows gave it to Miftah; otherwise another app holds it.
    registered: bool,
    /// The keys Reset brings back.
    default_keys: Vec<&'static str>,
}

fn shortcut_view(state: &AppState) -> ShortcutView {
    ShortcutView {
        keys: shortcut::current_text(state)
            .split('+')
            .map(str::to_owned)
            .collect(),
        registered: state.shortcut.registered.load(Ordering::Acquire),
        default_keys: shortcut::keys::DEFAULT.split('+').collect(),
    }
}

/// Home starts recording a new shortcut: the current one stops working until it ends (F6).
#[tauri::command]
pub fn start_shortcut_recording(app: AppHandle) {
    shortcut::start_recording(&app);
}

/// Recording ended without a new shortcut: the current one works again (S33).
#[tauri::command]
pub fn stop_shortcut_recording(app: AppHandle, state: State<'_, AppState>) -> ShortcutView {
    shortcut::stop_recording(&app);
    shortcut_view(&state)
}

/// Turns Auto mode on or off and sets its shortest word (FR-8.3); the keyboard hook follows.
#[tauri::command]
pub fn set_auto_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    auto: AutoSettings,
) -> Result<AutoSettings, String> {
    state.update(|settings| {
        settings.auto = auto;
        Ok::<_, Infallible>(())
    })?;
    auto::apply(&app);
    Ok(state.settings().auto)
}

/// Turns Miftah off or on (FR-6.2): the shortcut is let go or taken back.
#[tauri::command]
pub fn set_paused(
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<ShortcutView, String> {
    shortcut::set_paused(&app, paused)?;
    Ok(shortcut_view(&state))
}

/// Makes `keys` (as Home writes them, `Ctrl+Shift+K`) the conversion shortcut (S30). Refused
/// with a code the UI translates, and the current shortcut kept (S31, S32).
#[tauri::command]
pub fn set_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    keys: String,
) -> Result<ShortcutView, String> {
    shortcut::change(&app, &keys).map_err(|error| error.code().to_owned())?;
    Ok(shortcut_view(&state))
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsView {
    let settings = state.settings();
    SettingsView {
        resolved_language: i18n::current(settings.ui.language),
        keyboard_reviewed: settings.keyboard.reviewed,
        keyboard_status: keyboard::status(&settings.keyboard, &platform::installed_layouts()),
        ui: settings.ui,
        outcome: state.take_outcome(),
        version: app.package_info().version.to_string(),
        shortcut: shortcut_view(&state),
        paused: settings.paused,
        auto: settings.auto.clone(),
        start_with_windows: platform::starts_with_windows(),
        updates: settings.updates.clone(),
        update: updates::status(&app),
    }
}

/// Turns automatic update checks on or off and saves it (S63); returns what's stored.
#[tauri::command]
pub fn set_update_settings(
    state: State<'_, AppState>,
    updates: UpdateSettings,
) -> Result<UpdateSettings, String> {
    state.update(|settings| {
        settings.updates = updates;
        Ok::<_, Infallible>(())
    })?;
    Ok(state.settings().updates)
}

/// Check now (F11): asks for a newer version in the background; General hears when it's done.
#[tauri::command]
pub fn check_for_updates(app: AppHandle) {
    updates::check(&app);
}

/// Restart to update (S70): installs the downloaded update and exits.
#[tauri::command]
pub fn restart_to_update(app: AppHandle) -> Result<(), String> {
    updates::restart(&app)
}

/// Turns Start with Windows on or off (S73) and says whether it's on now; an error if Windows
/// refused the change.
#[tauri::command]
pub fn set_start_with_windows(on: bool) -> Result<bool, String> {
    if !platform::set_start_with_windows(on) {
        // The window says so in its own language (general.startWithWindows.refused).
        return Err("startup list refused".to_owned());
    }
    Ok(platform::starts_with_windows())
}

/// A notice from the last press of the shortcut, handed over once (F3).
#[tauri::command]
pub fn take_notice(state: State<'_, AppState>) -> Option<Notice> {
    state.shortcut.take_notice()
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

fn detect(layout: &InstalledLayout) -> Keymap {
    platform::detect_keymap(layout.hkl, keymap::scan_codes())
}

/// What the Keyboard tab shows. Layouts are read from Windows each time, so the view always
/// matches what Windows would type.
fn keyboard_view(state: &AppState) -> KeyboardView {
    keyboard::view(
        &state.settings().keyboard,
        platform::installed_layouts(),
        detect,
    )
}

#[tauri::command]
pub fn get_keyboard(state: State<'_, AppState>) -> KeyboardView {
    // Layouts may have been added (S03 → Check again) or re-numbered since startup.
    let installed = platform::installed_layouts();
    let saved = state.update(|settings| {
        Ok::<_, Infallible>(keyboard::ensure_pair(&mut settings.keyboard, &installed))
    });
    if saved.is_err() {
        // The pair couldn't be written (for example the file is locked): use it for this session
        // anyway, so the tab still works; the next successful save stores it.
        let mut settings = state.settings();
        keyboard::ensure_pair(&mut settings.keyboard, &installed);
        state.replace(settings);
    }
    keyboard_view(&state)
}

#[tauri::command]
pub fn choose_layout(
    state: State<'_, AppState>,
    slot: usize,
    id: String,
) -> Result<KeyboardView, String> {
    let installed = platform::installed_layouts();
    state.update(|settings| keyboard::choose(&mut settings.keyboard, &installed, slot, &id))?;
    Ok(keyboard_view(&state))
}

#[tauri::command]
pub fn set_key(
    state: State<'_, AppState>,
    slot: usize,
    key: ScanCode,
    layer: Layer,
    text: String,
) -> Result<KeyboardView, String> {
    let choice = state
        .settings()
        .keyboard
        .pair
        .and_then(|pair| pair.into_iter().nth(slot))
        .ok_or_else(|| KeyboardError::NoPair.to_string())?;
    let layout = platform::installed_layouts()
        .into_iter()
        .find(|layout| layout.id == choice.id)
        .ok_or_else(|| KeyboardError::NotInstalled.to_string())?;
    let detected = detect(&layout);
    state.update(|settings| {
        keyboard::edit_key(&mut settings.keyboard, &detected, slot, key, layer, &text)
    })?;
    Ok(keyboard_view(&state))
}

/// Drops every edit, so both layouts type exactly what Windows says.
#[tauri::command]
pub fn reset_keyboard(state: State<'_, AppState>) -> Result<KeyboardView, String> {
    state.update(|settings| {
        for choice in settings.keyboard.pair.iter_mut().flatten() {
            choice.overrides = Overrides::default();
        }
        Ok::<_, Infallible>(())
    })?;
    Ok(keyboard_view(&state))
}

#[tauri::command]
pub fn mark_keyboard_reviewed(state: State<'_, AppState>) -> Result<(), String> {
    state.update(|settings| {
        settings.keyboard.reviewed = true;
        Ok::<_, Infallible>(())
    })
}

#[tauri::command]
pub fn open_language_settings() {
    platform::open_language_settings();
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertView {
    text: String,
    changed: bool,
    /// The keyboard (layout id) the text was converted into: the one to switch to afterwards.
    target: Option<String>,
}

/// Prepares converting text to the other keyboard of the pair, with the user's key edits (FR-3).
/// The word pack of the letters each keyboard types, if it's on, settles ambiguous keys (FR-4.1);
/// without one the one-key reading wins. My words stay as typed (FR-4.2). Used by the Try it box
/// and the shortcut alike; fails when there's no pair of keyboards to convert between.
pub fn converter(
    state: &AppState,
) -> Result<impl Fn(&str) -> convert::Conversion + '_, KeyboardError> {
    converter_from(state, &state.settings(), &platform::installed_layouts())
}

/// [`converter`] from settings and keyboards already read, so a press of the shortcut reads them
/// once for everything it needs.
pub fn converter_from<'s>(
    state: &'s AppState,
    settings: &Settings,
    installed: &[InstalledLayout],
) -> Result<impl Fn(&str) -> convert::Conversion + use<'s>, KeyboardError> {
    let keymaps = keyboard::effective_keymaps(&settings.keyboard, installed, detect)?;
    let lexicons = [&keymaps[0], &keymaps[1]].map(|keymap| {
        packs::lexicon_for(&state.packs, keymap, &settings.words).unwrap_or(&NoLexicon)
    });
    let layouts = keymaps.map(convert::Layout::new);
    // Numbers follow the converted text when that's on (FR-7).
    let layouts = if settings.convert.swap_numbers {
        let [first, second] = layouts;
        let [first_language, second_language] = keyboard::locales(&settings.keyboard, installed)?;
        let numbered = |layout: convert::Layout, language: &str| match digits::for_locale(language)
        {
            Some(digits) => layout.with_digits(digits),
            None => layout,
        };
        [
            numbered(first, &first_language),
            numbered(second, &second_language),
        ]
    } else {
        layouts
    };
    let mine = state.my_words();
    Ok(move |text: &str| {
        convert::convert_keeping(text, &layouts, lexicons, &|token| mine.contains(token))
    })
}

/// The Try it box (FR-3). Async, so it runs off the main thread and a long paste can't stall the
/// window.
#[tauri::command]
pub async fn convert_text(state: State<'_, AppState>, text: String) -> Result<ConvertView, String> {
    let settings = state.settings();
    let result = converter(&state).map_err(|error| error.to_string())?(&text);
    let target = result
        .target
        .and_then(|index| settings.keyboard.pair.as_ref()?.get(index))
        .map(|choice| choice.id.clone());
    Ok(ConvertView {
        changed: result.text != text,
        text: result.text,
        target,
    })
}

/// The word packs for the Words tab (FR-4).
#[tauri::command]
pub fn get_packs(state: State<'_, AppState>) -> Vec<PackView> {
    packs::view(&state.packs, &state.settings().words)
}

#[tauri::command]
pub fn set_pack_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<Vec<PackView>, String> {
    state.update(|settings| packs::set_enabled(&state.packs, &mut settings.words, &id, enabled))?;
    Ok(packs::view(&state.packs, &state.settings().words))
}

/// The Convert tab's settings (FR-5.2).
#[tauri::command]
pub fn get_convert_settings(state: State<'_, AppState>) -> ConvertSettings {
    state.settings().convert
}

/// Saves the Convert tab's settings (only when they changed) and returns them as stored.
#[tauri::command]
pub fn set_convert_settings(
    state: State<'_, AppState>,
    convert: ConvertSettings,
) -> Result<ConvertSettings, String> {
    state.update(|settings| {
        settings.convert = convert;
        Ok::<_, std::convert::Infallible>(())
    })?;
    Ok(state.settings().convert)
}

/// My words as the Words tab shows them (FR-4.2), with the limits its messages name.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyWordsView {
    words: Vec<String>,
    /// How the file loaded: a recovery is reported once; `unavailable` means changes aren't saved.
    outcome: LoadOutcome,
    max_word_chars: usize,
    max_words: usize,
}

fn my_words_view(state: &AppState) -> MyWordsView {
    MyWordsView {
        words: state.my_words().words().to_vec(),
        outcome: state.take_my_words_outcome(),
        max_word_chars: my_words::MAX_WORD_CHARS,
        max_words: my_words::MAX_WORDS,
    }
}

#[tauri::command]
pub fn get_my_words(state: State<'_, AppState>) -> MyWordsView {
    my_words_view(&state)
}

/// Adds a word; one already listed (in any case) changes nothing and writes nothing.
#[tauri::command]
pub fn add_my_word(state: State<'_, AppState>, word: String) -> Result<MyWordsView, String> {
    state.update_my_words(|mine| mine.add(&word))?;
    Ok(my_words_view(&state))
}

#[tauri::command]
pub fn remove_my_word(state: State<'_, AppState>, word: String) -> Result<MyWordsView, String> {
    state.update_my_words(|mine| Ok::<_, Infallible>(mine.remove(&word)))?;
    Ok(my_words_view(&state))
}

/// Remembers the open tab in memory only; it's written once, when the window closes. Nothing else
/// depends on the tab, so nothing is rebuilt for it.
#[tauri::command]
pub fn remember_tab(state: State<'_, AppState>, tab: String) {
    let mut settings = lock(&state.settings);
    if settings.ui.last_tab != tab {
        settings.ui.last_tab = tab;
        state.tab_dirty.store(true, Ordering::Relaxed);
    }
}
