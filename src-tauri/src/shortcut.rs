//! The conversion shortcut (FR-5.1): registered with Windows at start, so no keyboard hook is
//! needed (ADR 0002). Each press goes to one worker thread, started on the first press, which
//! runs the manual-conversion flow (F3) and reports what the user needs to know.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::manual::{self, Outcome};
use crate::platform::{self, InstalledLayout, SystemDesktop};
use crate::settings::Settings;
use crate::{AppState, commands, keyboard, lock, window};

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
}

/// The shortcut's state, kept in [`AppState`].
#[derive(Default)]
pub struct Shortcut {
    /// Windows accepted the shortcut at start; when another app holds it, Home says so.
    pub registered: AtomicBool,
    /// A conversion is running: a press meanwhile is ignored.
    converting: AtomicBool,
    worker: OnceLock<Sender<()>>,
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

/// Registers the shortcut with Windows. Fails when another app already holds it.
pub fn register(app: &AppHandle) {
    let registered = app
        .global_shortcut()
        .register(manual::DEFAULT_SHORTCUT)
        .is_ok();
    if let Some(state) = app.try_state::<AppState>() {
        state
            .shortcut
            .registered
            .store(registered, Ordering::Relaxed);
    }
}

fn pressed(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if state.shortcut.converting.swap(true, Ordering::AcqRel) {
        return;
    }
    let worker = state
        .shortcut
        .worker
        .get_or_init(|| start_worker(app.clone()));
    if worker.send(()).is_err() {
        state.shortcut.converting.store(false, Ordering::Release);
        return;
    }
    // A worker that hasn't started yet finds the press as it starts.
    platform::wake(state.shortcut.worker_thread.load(Ordering::Acquire));
}

/// A thread that sleeps until a press, with no work at all in between beyond answering requests
/// for a paste it still has on the clipboard. UI Automation and the clipboard are used from it
/// only.
fn start_worker(app: AppHandle) -> Sender<()> {
    let (sender, presses) = mpsc::channel::<()>();
    let _ = thread::Builder::new()
        .name("miftah-convert".to_owned())
        .spawn(move || {
            let desktop = SystemDesktop::new();
            app.state::<AppState>()
                .shortcut
                .worker_thread
                .store(platform::current_thread(), Ordering::Release);
            while let Some(()) = platform::wait_for_press(&presses) {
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
                app.state::<AppState>()
                    .shortcut
                    .converting
                    .store(false, Ordering::Release);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || report(&handle, outcome));
            }
        });
    sender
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
        Outcome::Converted { .. } | Outcome::Unchanged | Outcome::KeysHeld => None,
    };
    if let Some(notice) = notice {
        *lock(&state.shortcut.notice) = Some(notice);
        window::show(app);
        // An open window picks the notice up now; a new one does as it loads.
        let _ = app.emit_to(window::LABEL, "notice", ());
    }
}
