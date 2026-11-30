//! The conversion shortcut (FR-5.1): registered with Windows at start, so no keyboard hook is
//! needed (ADR 0002). Each press goes to one worker thread, started on the first press, which
//! runs the manual-conversion flow (F3) and reports what the user needs to know. The user can
//! record another shortcut on Home (FR-6, F6); its rules are in [`keys`]. While Miftah is turned
//! off (FR-6.2) the shortcut is let go, so its keys reach other apps.

pub mod keys;

use std::convert::Infallible;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut as Hotkey, ShortcutState};

use self::keys::ShortcutError;
use crate::manual::{self, Outcome};
use crate::platform::{self, InstalledLayout, SystemDesktop};
use crate::settings::Settings;
use crate::{AppState, auto, commands, keyboard, lock, tray, window};

/// What the window tells the user after a press of the shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notice {
    /// Nothing was selected; shown the first time only (S20).
    SelectFirst,
    /// The app runs as administrator (S24).
    AdminApp,
    /// A terminal window (S29).
    Terminal,
    ChooseKeyboards,
    ConvertFailed,
    /// A key was still down after the wait, so nothing was sent (S23).
    KeysHeld,
}

/// The shortcut's state, kept in [`AppState`].
#[derive(Default)]
pub struct Shortcut {
    /// Windows gave Miftah the shortcut; when another app holds it, Home says so.
    pub registered: AtomicBool,
    /// Home is recording a new shortcut: the current one is let go meanwhile, so its keys reach
    /// the window.
    recording: AtomicBool,
    /// A conversion is running: a press meanwhile is ignored.
    converting: AtomicBool,
    worker: OnceLock<Sender<Job>>,
    /// The worker's thread id, to wake it for a press; 0 until it has started.
    worker_thread: AtomicU32,
    /// A notice waiting for the window to show it.
    notice: Mutex<Option<Notice>>,
}

impl Shortcut {
    /// Hands the waiting notice to the window, once.
    pub fn take_notice(&self) -> Option<Notice> {
        lock(&self.notice).take()
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                pressed(app);
            }
        })
        .build()
}

/// Windows' shortcuts, behind a trait so the rules for changing Miftah's are tested with a fake.
trait Hotkeys {
    /// Takes `hotkey` for Miftah; `false` when Windows or another app holds it.
    fn take(&self, hotkey: Hotkey) -> bool;
    fn release(&self, hotkey: Hotkey);
}

impl Hotkeys for AppHandle {
    fn take(&self, hotkey: Hotkey) -> bool {
        self.global_shortcut().register(hotkey).is_ok()
    }

    fn release(&self, hotkey: Hotkey) {
        let _ = self.global_shortcut().unregister(hotkey);
    }
}

/// The shortcut in the settings, or the default when the file holds one Miftah wouldn't accept.
fn current(state: &AppState) -> Option<Hotkey> {
    keys::check(&state.settings().manual.shortcut)
        .or_else(|_| keys::check(keys::DEFAULT))
        .ok()
}

/// The shortcut as Home shows it.
pub fn current_text(state: &AppState) -> String {
    current(state).map_or_else(|| keys::DEFAULT.to_owned(), |hotkey| keys::text(&hotkey))
}

/// The shortcut Miftah holds right now: none while recording, or when another app has it.
fn held(state: &AppState) -> Option<Hotkey> {
    let shortcut = &state.shortcut;
    (shortcut.registered.load(Ordering::Acquire) && !shortcut.recording.load(Ordering::Acquire))
        .then(|| current(state))
        .flatten()
}

/// Takes the shortcut from Windows at start, unless Miftah is off. Fails when another app
/// already holds it.
pub fn register(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let registered =
        !state.settings().paused && current(&state).is_some_and(|hotkey| app.take(hotkey));
    state
        .shortcut
        .registered
        .store(registered, Ordering::Release);
}

/// Home starts recording a new shortcut (F6): the current one is let go, so pressing it reaches
/// the window instead of converting.
pub fn start_recording(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let held = held(&state);
    if state.shortcut.recording.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Some(hotkey) = held {
        app.release(hotkey);
    }
}

/// Recording ended without a new shortcut (Esc, or the window closed): the current one is taken
/// back (S33).
pub fn stop_recording(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if !state.shortcut.recording.swap(false, Ordering::AcqRel) {
        return;
    }
    let registered =
        !state.settings().paused && current(&state).is_some_and(|hotkey| app.take(hotkey));
    state
        .shortcut
        .registered
        .store(registered, Ordering::Release);
}

/// Makes `text` the conversion shortcut (S30): checked, taken from Windows, then saved, and it
/// works at once. When it's refused, the current one stays as it was (S31), and recording, if
/// on, goes on.
pub fn change(app: &AppHandle, text: &str) -> Result<(), ShortcutError> {
    let state = app.state::<AppState>();
    let next = keys::check(text)?;
    let held = held(&state);
    if !replace(app, held, next) {
        return Err(ShortcutError::Taken);
    }
    let saved = state.update(|settings| {
        settings.manual.shortcut = keys::text(&next);
        Ok::<_, Infallible>(())
    });
    if saved.is_err() {
        // Not kept for next time, so not used now either: the old one comes back.
        if held.is_none_or(|current| !keys::same(&current, &next)) {
            app.release(next);
            if let Some(current) = held {
                let back = app.take(current);
                state.shortcut.registered.store(back, Ordering::Release);
            }
        }
        return Err(ShortcutError::SaveFailed);
    }
    state.shortcut.recording.store(false, Ordering::Release);
    // While Miftah is off, taking it only checked that it's free.
    let paused = state.settings().paused;
    if paused {
        app.release(next);
    }
    state.shortcut.registered.store(!paused, Ordering::Release);
    Ok(())
}

/// Turns Miftah off or on (FR-6.2, S37, S38): the choice is saved, the shortcut let go or taken
/// back, and the tray and an open window follow.
pub fn set_paused(app: &AppHandle, paused: bool) -> Result<(), String> {
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    let held = held(&state);
    state.update(|settings| {
        settings.paused = paused;
        Ok::<_, Infallible>(())
    })?;
    let recording = state.shortcut.recording.load(Ordering::Acquire);
    let registered = follow_pause(app, paused, held, current(&state), recording);
    state
        .shortcut
        .registered
        .store(registered, Ordering::Release);
    tray::relabel(app, state.lang());
    // Auto mode's hook stops while Miftah is off, and comes back with it.
    auto::apply(app);
    let _ = app.emit_to(window::LABEL, "state", ());
    Ok(())
}

/// Puts Windows' side in line with `paused`: lets `held` go, or takes `current` back unless Home
/// is recording a new one. Returns whether Miftah holds the shortcut afterwards.
fn follow_pause(
    hotkeys: &impl Hotkeys,
    paused: bool,
    held: Option<Hotkey>,
    current: Option<Hotkey>,
    recording: bool,
) -> bool {
    if paused {
        if let Some(hotkey) = held {
            hotkeys.release(hotkey);
        }
        return false;
    }
    if held.is_some() {
        return true;
    }
    !recording && current.is_some_and(|hotkey| hotkeys.take(hotkey))
}

/// Puts `next` in place of `held`, the shortcut Miftah holds now, if any (F6). `false`, with
/// `held` kept, when Windows or another app has `next`.
fn replace(hotkeys: &impl Hotkeys, held: Option<Hotkey>, next: Hotkey) -> bool {
    if held.is_some_and(|current| keys::same(&current, &next)) {
        return true;
    }
    if !hotkeys.take(next) {
        return false;
    }
    if let Some(current) = held {
        hotkeys.release(current);
    }
    true
}

/// Work for the worker thread, one at a time: a press of the shortcut (which in Auto mode, with
/// nothing selected, undoes or converts the last word), or an Auto mode fix.
pub enum Job {
    Press,
    Fix(auto::Fix),
}

/// Hands a job to the worker, starting it first if needed.
fn submit(app: &AppHandle, state: &AppState, job: Job) -> bool {
    let worker = state
        .shortcut
        .worker
        .get_or_init(|| start_worker(app.clone()));
    if worker.send(job).is_err() {
        return false;
    }
    // A worker that hasn't started yet finds the job as it starts.
    platform::wake(state.shortcut.worker_thread.load(Ordering::Acquire));
    true
}

/// Auto mode's fix, carried out on the worker after the hook has returned (ADR 0008).
pub fn submit_fix(app: &AppHandle, fix: auto::Fix) {
    if let Some(state) = app.try_state::<AppState>() {
        submit(app, &state, Job::Fix(fix));
    }
}

fn pressed(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    // Only while Miftah holds it: a press can't slip through while it's off or recording, even
    // if letting the shortcut go had failed.
    if !state.shortcut.registered.load(Ordering::Acquire)
        || state.shortcut.recording.load(Ordering::Acquire)
    {
        return;
    }
    if state.shortcut.converting.swap(true, Ordering::AcqRel) {
        return;
    }
    if !submit(app, &state, Job::Press) {
        state.shortcut.converting.store(false, Ordering::Release);
    }
}

/// A thread that sleeps until a job, with no work at all in between beyond answering requests
/// for a paste it still has on the clipboard. UI Automation, the clipboard and the keys Miftah
/// sends are used from it only.
fn start_worker(app: AppHandle) -> Sender<Job> {
    let (sender, presses) = mpsc::channel::<Job>();
    let _ = thread::Builder::new()
        .name("miftah-convert".to_owned())
        .spawn(move || {
            let desktop = SystemDesktop::new();
            app.state::<AppState>()
                .shortcut
                .worker_thread
                .store(platform::current_thread(), Ordering::Release);
            while let Some(job) = platform::wait_for_press(&presses) {
                if let Job::Fix(fix) = job {
                    // A failure anywhere is caught, and the engine starts over (S83).
                    let done = panic::catch_unwind(AssertUnwindSafe(|| {
                        auto::run_fix(&app, &desktop, &fix);
                    }));
                    if done.is_err() {
                        app.state::<AppState>().auto.reset();
                    }
                    continue;
                }
                // A failure anywhere is caught: nothing more is sent and Miftah keeps running
                // (S83).
                let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                    let state = app.state::<AppState>();
                    // Read once, so the conversion and the keyboards it targets always agree.
                    let settings = state.settings();
                    let installed = platform::installed_layouts();
                    manual::convert_selection(
                        &desktop,
                        commands::converter_from(&state, &settings, &installed).ok(),
                        switch_to(&settings, &installed),
                    )
                }))
                .unwrap_or(Outcome::Failed);
                let outcome = match outcome {
                    Outcome::NothingSelected if undo_or_convert(&app, &desktop) => {
                        Outcome::Unchanged
                    }
                    outcome => outcome,
                };
                let state = app.state::<AppState>();
                // A conversion changed the text around the cursor: Auto mode starts over.
                if matches!(outcome, Outcome::Converted { .. }) {
                    state.auto.reset();
                }
                state.shortcut.converting.store(false, Ordering::Release);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || report(&handle, outcome));
            }
        });
    sender
}

/// Nothing selected: in Auto mode the shortcut undoes or converts the last word instead (F9), and
/// no hint is shown. `false` when there's no last word, or in Manual mode. A failure is caught,
/// and the engine starts over (S83).
fn undo_or_convert(app: &AppHandle, desktop: &SystemDesktop) -> bool {
    panic::catch_unwind(AssertUnwindSafe(|| auto::shortcut(app, desktop))).unwrap_or_else(|_| {
        app.state::<AppState>().auto.reset();
        true
    })
}

/// The keyboards to switch to after converting, unless the user turned that off (FR-5.2).
fn switch_to(settings: &Settings, installed: &[InstalledLayout]) -> Option<[isize; 2]> {
    if !settings.convert.switch_keyboard {
        return None;
    }
    keyboard::handles(&settings.keyboard, installed).ok()
}

/// Tells the user what they need to know about a press, in the window.
fn report(app: &AppHandle, outcome: Outcome) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let notice = match outcome {
        Outcome::NothingSelected => {
            let first = state
                .update(|settings| {
                    let first = !settings.manual.hint_shown;
                    settings.manual.hint_shown = true;
                    Ok::<_, std::convert::Infallible>(first)
                })
                .unwrap_or(false);
            first.then_some(Notice::SelectFirst)
        }
        Outcome::AdminApp => Some(Notice::AdminApp),
        Outcome::Terminal => Some(Notice::Terminal),
        Outcome::NoKeyboards => Some(Notice::ChooseKeyboards),
        Outcome::Failed => Some(Notice::ConvertFailed),
        Outcome::KeysHeld => Some(Notice::KeysHeld),
        Outcome::Converted { .. } | Outcome::Unchanged => None,
    };
    if let Some(notice) = notice {
        *lock(&state.shortcut.notice) = Some(notice);
        window::show(app);
        // An open window picks the notice up now; a new one does as it loads.
        let _ = app.emit_to(window::LABEL, "notice", ());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// Windows' shortcuts, with some held by other apps, recording what Miftah asked.
    struct Fake {
        taken_by_others: Vec<&'static str>,
        calls: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(taken_by_others: &[&'static str]) -> Self {
            Self {
                taken_by_others: taken_by_others.to_vec(),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Hotkeys for Fake {
        fn take(&self, hotkey: Hotkey) -> bool {
            let text = keys::text(&hotkey);
            self.calls.borrow_mut().push(format!("take {text}"));
            !self.taken_by_others.contains(&text.as_str())
        }

        fn release(&self, hotkey: Hotkey) {
            let text = keys::text(&hotkey);
            self.calls.borrow_mut().push(format!("release {text}"));
        }
    }

    fn hotkey(text: &str) -> Hotkey {
        keys::check(text).expect(text)
    }

    #[test]
    fn s30_the_new_shortcut_is_taken_before_the_old_one_is_let_go() {
        let windows = Fake::new(&[]);
        assert!(replace(
            &windows,
            Some(hotkey("Ctrl+Alt+Space")),
            hotkey("Ctrl+Shift+K")
        ));
        assert_eq!(
            *windows.calls.borrow(),
            ["take Ctrl+Shift+K", "release Ctrl+Alt+Space"]
        );
    }

    #[test]
    fn s31_a_shortcut_another_app_holds_leaves_the_old_one_working() {
        let windows = Fake::new(&["Ctrl+Shift+K"]);
        assert!(!replace(
            &windows,
            Some(hotkey("Ctrl+Alt+Space")),
            hotkey("Ctrl+Shift+K")
        ));
        assert_eq!(
            *windows.calls.borrow(),
            ["take Ctrl+Shift+K"],
            "nothing let go"
        );
    }

    #[test]
    fn while_recording_the_old_shortcut_is_already_let_go() {
        let windows = Fake::new(&[]);
        assert!(replace(&windows, None, hotkey("Ctrl+Shift+K")));
        assert_eq!(*windows.calls.borrow(), ["take Ctrl+Shift+K"]);
    }

    #[test]
    fn s34_reset_takes_the_default_back() {
        let windows = Fake::new(&[]);
        assert!(replace(
            &windows,
            Some(hotkey("Ctrl+Shift+K")),
            hotkey(keys::DEFAULT)
        ));
        assert_eq!(
            *windows.calls.borrow(),
            ["take Ctrl+Alt+Space", "release Ctrl+Shift+K"]
        );
    }

    #[test]
    fn s37_turning_miftah_off_lets_the_shortcut_go() {
        let windows = Fake::new(&[]);
        let held = Some(hotkey("Ctrl+Alt+Space"));
        assert!(!follow_pause(&windows, true, held, held, false));
        assert_eq!(*windows.calls.borrow(), ["release Ctrl+Alt+Space"]);
    }

    #[test]
    fn s37_turning_it_on_takes_the_shortcut_back() {
        let windows = Fake::new(&[]);
        assert!(follow_pause(
            &windows,
            false,
            None,
            Some(hotkey("Ctrl+Alt+Space")),
            false
        ));
        assert_eq!(*windows.calls.borrow(), ["take Ctrl+Alt+Space"]);
    }

    #[test]
    fn turning_it_on_while_recording_or_taken_elsewhere_holds_nothing() {
        let current = Some(hotkey("Ctrl+Alt+Space"));
        let windows = Fake::new(&[]);
        assert!(!follow_pause(&windows, false, None, current, true));
        assert!(
            windows.calls.borrow().is_empty(),
            "recording takes it back itself"
        );
        let windows = Fake::new(&["Ctrl+Alt+Space"]);
        assert!(!follow_pause(&windows, false, None, current, false));
    }

    #[test]
    fn choosing_the_shortcut_already_held_changes_nothing() {
        let windows = Fake::new(&[]);
        assert!(replace(
            &windows,
            Some(hotkey("Ctrl+Alt+Space")),
            hotkey(keys::DEFAULT)
        ));
        assert!(windows.calls.borrow().is_empty());
    }
}
