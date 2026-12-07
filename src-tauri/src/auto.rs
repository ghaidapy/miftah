//! Auto mode (FR-8.3): fixes a word typed in the wrong layout as soon as Space follows it. The
//! keyboard hook runs only while Auto mode is on and Miftah is on (ADR 0002); it tells
//! [`Engine`](miftah_core::auto::Engine) about each key (F7) and returns at once. A fix the engine
//! asks for is carried out on Miftah's worker thread, with every check of ADR 0008; keys typed
//! meanwhile go out with it, and Caps Lock is read from the app (ADR 0009). The shortcut with
//! nothing selected undoes or converts the last word the same way (F9).
//!
//! The rules here are pure and tested with fakes; the Windows calls are in `platform`.

use std::cell::Cell;
use std::convert::Infallible;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use miftah_core::auto::{Context, Engine, Key, Replace, Tail};
use miftah_core::convert::{Layout, NoLexicon};
use miftah_core::keymap::{self, Layer, ScanCode};
use tauri::{AppHandle, Manager};

use crate::platform::{self, HookHandle};
use crate::settings::Settings;
use crate::{AppState, keyboard, lock, packs, shortcut};

/// How long the screen gets to show the word before a fix, and the fix after it (ADR 0008).
const CHECK_WAIT: Duration = Duration::from_millis(250);
/// How long the app gets to take the keyboard switch.
const SWITCH_WAIT: Duration = Duration::from_millis(200);
/// How often the screen is read again while waiting.
const STEP: Duration = Duration::from_millis(15);

/// The modifier keys held with a key.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one key, held or not"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub win: bool,
}

/// What kind of key the hook saw, as far as a word is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// Shift, Ctrl, Alt or Win.
    Modifier,
    CapsLock,
    Backspace,
    Space,
    /// Any other key: a letter, a digit, Enter, an arrow and so on.
    Other,
}

/// A key press the hook saw (not a release, nor a key Miftah sent itself).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub kind: KeyKind,
    pub scan: ScanCode,
    /// One of the keys that share a scan code with another (the arrows, the numeric keypad).
    pub extended: bool,
    pub modifiers: Modifiers,
    /// The window in front and the window with the keyboard focus, and the focus window's
    /// keyboard (Windows' handle).
    pub windows: (isize, isize),
    pub keyboard: isize,
}

/// What the hook saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    Key(KeyEvent),
    /// A mouse button went down: the cursor may have moved.
    Click,
    /// A key another program sent (an on-screen keyboard, a password manager's auto-type): what
    /// it types can't be followed.
    Sent,
    /// Alt pressed and let go alone: the app may be in menu mode (Office's key tips), where keys
    /// typed or sent next go to its menu.
    AltTapped,
}

/// What a key press means for the word being typed (F7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Pass,
    Key(Key, Option<usize>),
    Backspace,
    Space,
    /// A key pressed with Ctrl, Alt or Win, named by [`shortcut_id`].
    Shortcut(u32),
    Reset,
}

/// F7, for a key press: modifiers pass; any other key with Ctrl, Alt or Win held is a shortcut,
/// which ends the word but sets the last word aside in case it's Miftah's own (F9). Keys outside
/// the key map (Enter, Tab, arrows and the like) and Caps Lock end the word. Whether Caps Lock is
/// on is asked of the app when a fix is carried out (S39): this thread's own view of it is never
/// updated.
fn classify(event: &KeyEvent, pair: [isize; 2]) -> Step {
    let modifiers = event.modifiers;
    match event.kind {
        KeyKind::Modifier => Step::Pass,
        KeyKind::CapsLock => Step::Reset,
        _ if modifiers.ctrl || modifiers.alt || modifiers.win => Step::Shortcut(shortcut_id(event)),
        KeyKind::Backspace => Step::Backspace,
        KeyKind::Space => Step::Space,
        KeyKind::Other
            if !event.extended && keymap::scan_codes().any(|scan| scan == event.scan) =>
        {
            let key = Key {
                scan: event.scan,
                layer: if modifiers.shift {
                    Layer::Shift
                } else {
                    Layer::Normal
                },
            };
            Step::Key(key, pair.iter().position(|&hkl| hkl == event.keyboard))
        }
        KeyKind::Other => Step::Reset,
    }
}

/// Names a shortcut for the engine: the key's scan code (with `0xE000` for an extended key, so
/// Ctrl+Right isn't Ctrl+Numpad 6) and the modifiers held with it. Only the same shortcut, held
/// down, keeps the last word aside: the app's Ctrl+Z before Miftah's Ctrl+Alt+Z drops it.
fn shortcut_id(event: &KeyEvent) -> u32 {
    let key = if event.extended {
        0xE000 | event.scan
    } else {
        event.scan
    };
    let held = event.modifiers;
    let modifiers = [held.shift, held.ctrl, held.alt, held.win]
        .into_iter()
        .enumerate()
        .fold(0, |bits, (place, down)| bits | (u32::from(down) << place));
    u32::from(key) | modifiers << 16
}

/// A fix to carry out: the engine's [`Replace`], the keyboard to type it on (Windows' handle),
/// the window and focus window in front when Space was pressed, whether to leave it while Caps
/// Lock is on (the setting, S39) or in a password field (the setting, S45), and whether the app
/// drops keys Miftah sends, so the fix is pasted (ADR 0008, S48).
#[derive(Debug, Clone)]
pub struct Fix {
    pub replace: Replace,
    pub keyboard: isize,
    pub windows: (isize, isize),
    pub caps_lock_pause: bool,
    pub password_pause: bool,
    pub paste: bool,
}

/// What carrying out a fix needs from Windows (ADR 0008). Implemented in `platform`; a fake here.
pub trait Screen {
    /// The `chars` characters before the caret, or fewer at the start of the text; `None` when
    /// they can't be read or text is selected. A read that hangs ends at UI Automation's timeout.
    fn before_caret(&self, chars: usize) -> Option<String>;
    /// Asks the app in front to switch to `keyboard`, and waits until its focus window's thread
    /// has it.
    fn switch_keyboard(&self, keyboard: isize, wait: Duration) -> bool;
    /// The window in front and the window with the keyboard focus.
    fn windows(&self) -> (isize, isize);
    /// The modifier keys held now.
    fn modifiers(&self) -> Modifiers;
    /// The keyboard the focus window's thread has now (Windows' handle).
    fn keyboard(&self) -> isize;
    /// Whether the app in front is in menu mode (Alt tapped, a menu open): keys sent now would go
    /// to its menu.
    fn menu_open(&self) -> bool;
    /// Whether Caps Lock is on for the app being typed in; `None` when that can't be read.
    fn caps_lock(&self) -> Option<bool>;
    /// Whether the field with the keyboard focus is a password field, as UI Automation tells;
    /// `None` when that can't be read.
    fn password_field(&self) -> Option<bool>;
    /// One `SendInput`: `erase` Backspaces, then on `keyboard` (Shift for the Shift layer) `keys`,
    /// a space, and `tail`, the keys typed since (ADR 0009).
    fn send(&self, erase: usize, keys: &[Key], tail: &[Key], keyboard: isize) -> bool;
    /// Keeps the clipboard's contents to put back after a paste; `false` when the clipboard can't
    /// be opened, and then nothing is pasted.
    fn take_clipboard(&self) -> bool;
    /// Puts `text` on the clipboard, then, if `ready` still holds, one `SendInput`: `erase`
    /// Backspaces and Ctrl+V. Nothing comes between `ready` and the send. Switches the app to
    /// `keyboard` once it has read the paste, and returns once it has taken it.
    fn paste(&self, erase: usize, text: &str, keyboard: isize, ready: &dyn Fn() -> bool) -> Pasted;
    /// Puts back what [`Screen::take_clipboard`] kept, unless the clipboard changed since.
    fn put_back_clipboard(&self);
    /// Waits, answering the window's messages meanwhile.
    fn wait(&self, duration: Duration);
}

/// Why a fix wasn't made. Nothing was deleted, except with `ResultDiffers` and `SendFailed`:
/// sent, or sent in part, but not shown as expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The screen didn't show the word as the engine expected (S49).
    ScreenDiffers,
    /// Something other than the next word's keys came after the Space (a Backspace, a click,
    /// another Space): the fix can't carry it.
    KeyPressed,
    /// The app didn't take the keyboard switch in time, or switched away again (Alt+Shift).
    NotSwitched,
    WindowChanged,
    ModifierDown,
    /// The app in front is in menu mode: the fix would be typed into its menu.
    MenuOpen,
    /// Caps Lock is on (or can't be read) and Auto mode pauses for it (S39).
    CapsLock,
    /// The focus is in a password field (or that can't be told) and Auto mode pauses there
    /// (S45).
    PasswordField,
    /// The clipboard couldn't be opened or set for a paste, or no longer held it at the last
    /// check (a clipboard tool replaced it).
    ClipboardBusy,
    SendFailed,
    /// After sending, the new word didn't show: stop for that word.
    ResultDiffers,
}

/// How a paste went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pasted {
    /// Nothing was sent: the clipboard couldn't be set, or the last check failed.
    NotSent,
    /// Windows took only part of the Backspaces and Ctrl+V, or none of them.
    Partly,
    Sent,
}

/// How a fix that went out ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// The screen showed the new word.
    Shown,
    /// More was typed before the screen could show just the new word. It went out in one batch,
    /// ahead of the new keys, so it stands, but unconfirmed.
    TypedOn,
}

/// Carries out a fix with the checks of ADR 0008. `tail` asks the engine what was typed since
/// the Space: the next word's keys go out with the fix (ADR 0009), and `None` lets it go.
pub fn carry_out(
    screen: &impl Screen,
    fix: &Fix,
    tail: &dyn Fn() -> Option<Tail>,
) -> Result<Sent, Stop> {
    let replace = &fix.replace;
    // First, before anything on screen is read: nothing typed in a password field is touched
    // (S45, ADR 0012).
    if fix.password_pause && screen.password_field() != Some(false) {
        return Err(Stop::PasswordField);
    }
    // With Caps Lock on, capitals show where the keys typed small letters (S39).
    let caps_lock = screen.caps_lock();
    if fix.caps_lock_pause && caps_lock != Some(false) {
        return Err(Stop::CapsLock);
    }
    let any_case = caps_lock != Some(false);

    // Checked before: the space has reached the app and the screen shows the word, followed by
    // what was typed since (or the start of it: the app may not have drawn the last keys yet).
    let shown = wait_for(screen, || {
        let Some(tail) = tail() else {
            return Some(Err(Stop::KeyPressed));
        };
        let length = replace.expect.chars().count() + tail.shown.chars().count() + 1;
        screen
            .before_caret(length)
            .filter(|before| shows_word_then(before, &replace.expect, &tail.shown, any_case))
            .map(|_| Ok(()))
    });
    shown.unwrap_or(Err(Stop::ScreenDiffers))?;

    if fix.paste {
        if !screen.take_clipboard() {
            return Err(Stop::ClipboardBusy);
        }
        // Put back however the paste ends, a panic included (S83).
        let _put_back = PutBack(screen);
        return paste(screen, fix, tail, caps_lock);
    }
    if !screen.switch_keyboard(fix.keyboard, SWITCH_WAIT) {
        return Err(Stop::NotSwitched);
    }
    let sent = ready_to_send(screen, fix, tail)?;
    let erase = replace.erase() + sent.shown.chars().count();
    if !screen.send(erase, &replace.keys, &sent.keys, fix.keyboard) {
        return Err(Stop::SendFailed);
    }
    shows_after(screen, replace, &sent, tail, any_case)
}

/// Puts the clipboard back when dropped, also while unwinding from a panic.
struct PutBack<'a, S: Screen>(&'a S);

impl<S: Screen> Drop for PutBack<'_, S> {
    fn drop(&mut self) {
        self.0.put_back_clipboard();
    }
}

/// Pasting, for apps that drop keys Miftah sends (ADR 0008): no switch first. The new word and
/// the keys typed since, read on its keyboard, go on the clipboard; then the quick checks once
/// more, and one `SendInput` with the Backspaces and Ctrl+V straight after them. Setting the
/// clipboard can take a while (another program may hold it), so it comes before the last check,
/// never between it and the send. The app switches keyboard once it has read the paste. Keys
/// typed before then come out on the old keyboard, and the screen check leaves that word as it
/// shows. With Caps Lock on, letters are pasted as the keys type them then (S39).
fn paste(
    screen: &impl Screen,
    fix: &Fix,
    tail: &dyn Fn() -> Option<Tail>,
    caps_lock: Option<bool>,
) -> Result<Sent, Stop> {
    let replace = &fix.replace;
    let any_case = caps_lock != Some(false);
    let sent = ready_to_send(screen, fix, tail)?;
    let erase = replace.erase() + sent.shown.chars().count();
    let text = format!("{}{}", replace.text, sent.retyped);
    let text = if caps_lock == Some(true) {
        swap_case(&text)
    } else {
        text
    };
    let stopped = Cell::new(Stop::ClipboardBusy);
    let ready = || {
        still_ready(screen, fix, tail, &sent)
            .map_err(|stop| stopped.set(stop))
            .is_ok()
    };
    match screen.paste(erase, &text, fix.keyboard, &ready) {
        Pasted::Sent => shows_after(screen, replace, &sent, tail, any_case),
        Pasted::NotSent => Err(stopped.get()),
        Pasted::Partly => Err(Stop::SendFailed),
    }
}

/// What keys type with Caps Lock on: capitals for small letters, and the other way round.
fn swap_case(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let swapped: Vec<char> = if c.is_lowercase() {
                c.to_uppercase().collect()
            } else {
                c.to_lowercase().collect()
            };
            swapped
        })
        .collect()
}

/// The last check of a paste, with the clipboard set: nothing changed since [`ready_to_send`].
/// No waiting here: a modifier down now (even Shift) lets the fix go.
fn still_ready(
    screen: &impl Screen,
    fix: &Fix,
    tail: &dyn Fn() -> Option<Tail>,
    sent: &Tail,
) -> Result<(), Stop> {
    let held = screen.modifiers();
    if held.shift || held.ctrl || held.alt || held.win {
        return Err(Stop::ModifierDown);
    }
    if screen.windows() != fix.windows {
        return Err(Stop::WindowChanged);
    }
    if screen.menu_open() {
        return Err(Stop::MenuOpen);
    }
    if tail().is_none_or(|now| now.keys != sent.keys) {
        return Err(Stop::KeyPressed);
    }
    Ok(())
}

/// Checked right before sending. Shift alone, held for the next word's capital, is waited out:
/// the keys typed meanwhile go out with the fix. Ctrl, Alt or Win is the user doing something
/// else (a shortcut, Alt+Shift, the Start menu), which lets the fix go. A replayed fix needs the
/// app still on the new keyboard. Neither may go to an app in menu mode: a quick Alt tap leaves
/// no modifier to see. What was typed since is taken last: for a replayed fix, that leaves only
/// the send itself for a key to slip in before; a paste checks again once the clipboard is set
/// ([`still_ready`]).
fn ready_to_send(
    screen: &impl Screen,
    fix: &Fix,
    tail: &dyn Fn() -> Option<Tail>,
) -> Result<Tail, Stop> {
    let released = wait_for(screen, || {
        let held = screen.modifiers();
        if held.ctrl || held.alt || held.win {
            return Some(Err(Stop::ModifierDown));
        }
        (!held.shift).then_some(Ok(()))
    });
    released.unwrap_or(Err(Stop::ModifierDown))?;
    if screen.windows() != fix.windows {
        return Err(Stop::WindowChanged);
    }
    if !fix.paste && screen.keyboard() != fix.keyboard {
        return Err(Stop::NotSwitched);
    }
    if screen.menu_open() {
        return Err(Stop::MenuOpen);
    }
    tail().ok_or(Stop::KeyPressed)
}

/// Checked after: the new word, and the keys typed again, show at a word start. Once more is
/// typed, the screen can't show just that any more; it all went out in one batch before the new
/// keys, so the fix stands.
fn shows_after(
    screen: &impl Screen,
    replace: &Replace,
    sent: &Tail,
    tail: &dyn Fn() -> Option<Tail>,
    any_case: bool,
) -> Result<Sent, Stop> {
    let after = format!("{}{}", replace.text, sent.retyped);
    let after_len = after.chars().count() + 1;
    wait_for(screen, || {
        if tail().is_none_or(|now| now.keys.len() != sent.keys.len()) {
            return Some(Sent::TypedOn);
        }
        screen
            .before_caret(after_len)
            .filter(|text| shows_word(text, &after, any_case))
            .map(|_| Sent::Shown)
    })
    .ok_or(Stop::ResultDiffers)
}

/// Polls `check` until it gives a value, for up to [`CHECK_WAIT`].
fn wait_for<T>(screen: &impl Screen, mut check: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        if let Some(value) = check() {
            return Some(value);
        }
        if start.elapsed() >= CHECK_WAIT {
            return None;
        }
        screen.wait(STEP);
    }
}

/// [`shows_word`] for `expect` followed by `tail`, or by the start of it.
fn shows_word_then(before: &str, expect: &str, tail: &str, any_case: bool) -> bool {
    let tail: Vec<char> = tail.chars().collect();
    (0..=tail.len()).rev().any(|drawn| {
        let shown: String = expect
            .chars()
            .chain(tail[..drawn].iter().copied())
            .collect();
        shows_word(before, &shown, any_case)
    })
}

/// Whether the text before the caret ends with `expect` at a word start: after whitespace or at
/// the start of the text. A word that starts with a mark only counts right after a space (all
/// that was tested, ADR 0008). A Latin first letter may show in either case (Word's
/// `AutoCorrect` capitalizes sentences); the rest only with `any_case` (Caps Lock on).
fn shows_word(before: &str, expect: &str, any_case: bool) -> bool {
    if !ends_with(before, expect, any_case) {
        return false;
    }
    let previous = before.chars().rev().nth(expect.chars().count());
    let starts_with_mark = expect
        .chars()
        .next()
        .is_some_and(miftah_core::auto::is_mark);
    match previous {
        None => !starts_with_mark,
        Some(c) if starts_with_mark => c == ' ',
        Some(c) => c.is_whitespace(),
    }
}

/// Whether `text` ends with `tail`. Latin letters may differ in case: the first always, the rest
/// with `any_case`. A typed `'` (`ط` on Arabic 101) may show curly, as Word's smart quotes make
/// it. One character always stands for one, so the count can't change.
fn ends_with(text: &str, tail: &str, any_case: bool) -> bool {
    let text: Vec<char> = text.chars().collect();
    let tail: Vec<char> = tail.chars().collect();
    text.len() >= tail.len()
        && text[text.len() - tail.len()..]
            .iter()
            .zip(&tail)
            .enumerate()
            .all(|(index, (a, b))| {
                a == b
                    || ((index == 0 || any_case) && a.eq_ignore_ascii_case(b))
                    || (*b == '\'' && matches!(a, '\u{2018}' | '\u{2019}'))
            })
}

/// Auto mode's state, kept in [`AppState`].
#[derive(Default)]
pub struct Auto {
    engine: Mutex<Engine>,
    /// What the hook decides with, while it runs: built on the thread that changes the settings,
    /// so the hook itself never reads the settings, the registry or the word packs' letters.
    cache: Mutex<Option<Arc<Cache>>>,
    /// The keyboard hook, while it runs.
    hook: Mutex<Option<HookHandle>>,
    /// The window in front and the focus window when the hook last saw a shortcut's key: where
    /// Miftah's shortcut was pressed (F9).
    shortcut_windows: Mutex<(isize, isize)>,
}

impl Auto {
    /// The word changed outside the engine's view (a conversion pasted over a selection).
    pub fn reset(&self) {
        lock(&self.engine).reset();
    }
}

/// Starts or stops the keyboard hook to match the settings: it runs only while Auto mode is on
/// and Miftah is on (S46).
pub fn apply(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    // The settings are read while the hook's lock is taken, in the order `refresh` takes them: a
    // change made meanwhile waits, then finds the hook running and rebuilds for it.
    let current = lock(&state.settings);
    let settings = current.clone();
    let mut hook = lock(&state.auto.hook);
    drop(current);
    let wanted = settings.auto.enabled && !settings.paused;
    if wanted == hook.is_some() {
        return;
    }
    if wanted {
        *lock(&state.auto.cache) = Some(Arc::new(Cache::new(&state, &settings)));
        let handle = app.clone();
        let mut windows = (0, 0);
        *hook = platform::start_hook(Box::new(move |event| {
            // A panic must not reach Windows, which would end Miftah: the word is dropped (S83).
            let handled =
                panic::catch_unwind(AssertUnwindSafe(|| on_event(&handle, &mut windows, event)));
            if handled.is_err()
                && let Some(state) = handle.try_state::<AppState>()
            {
                state.auto.reset();
            }
        }));
    } else {
        // Dropping the handle removes the hook and ends its thread.
        *hook = None;
        lock(&state.auto.engine).reset();
    }
    if hook.is_none() {
        *lock(&state.auto.cache) = None;
    }
}

/// Rebuilds what the hook decides with after the settings changed to `settings`, while the hook
/// runs. Called with the settings locked, so rebuilds land in the order of the changes.
pub fn refresh(state: &AppState, settings: &Settings) {
    let hook = lock(&state.auto.hook);
    if hook.is_some() {
        *lock(&state.auto.cache) = Some(Arc::new(Cache::new(state, settings)));
    }
}

/// What the hook decides with.
struct Cache {
    /// The pair's keyboards (Windows' handles), and the keys as Windows types them on each: what
    /// reached the screen (ADR 0008), without the user's edits.
    pair: [isize; 2],
    layouts: Option<[Layout; 2]>,
    /// The word pack each keyboard's words are looked up in, as its place in the packs.
    lexicons: [Option<usize>; 2],
    shortest: usize,
    caps_lock_pause: bool,
    password_pause: bool,
}

impl Cache {
    fn new(state: &AppState, settings: &Settings) -> Self {
        let installed = platform::installed_layouts();
        let chosen = keyboard::handles(&settings.keyboard, &installed).ok();
        let keymaps =
            chosen.map(|pair| pair.map(|hkl| platform::detect_keymap(hkl, keymap::scan_codes())));
        let lexicons = keymaps.as_ref().map_or([None; 2], |keymaps| {
            keymaps
                .each_ref()
                .map(|keymap| packs::lexicon_index(&state.packs, keymap, &settings.words))
        });
        Self {
            pair: chosen.unwrap_or_default(),
            layouts: keymaps.map(|keymaps| keymaps.map(Layout::new)),
            lexicons,
            shortest: usize::from(settings.auto.shortest),
            caps_lock_pause: settings.auto.caps_lock_pause,
            password_pause: settings.auto.password_pause,
        }
    }
}

/// The hook's handler: runs on the hook's thread for every key and click, and must return fast.
/// It locks nothing that's held for longer than a moment; the word lists are only looked at for
/// Space and Backspace. `windows` are those of the last key.
fn on_event(app: &AppHandle, windows: &mut (isize, isize), event: HookEvent) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let HookEvent::Key(key) = event else {
        state.auto.reset();
        return;
    };
    let Some(cache) = lock(&state.auto.cache).clone() else {
        return;
    };
    let step = classify(&key, cache.pair);
    if step == Step::Pass {
        return;
    }
    let mut engine = lock(&state.auto.engine);
    if key.windows != *windows {
        *windows = key.windows;
        engine.reset();
    }
    let Some(layouts) = &cache.layouts else {
        engine.reset();
        return;
    };
    match step {
        Step::Pass => {}
        Step::Reset => engine.reset(),
        Step::Shortcut(shortcut) => {
            *lock(&state.auto.shortcut_windows) = key.windows;
            engine.shortcut_key(shortcut);
        }
        Step::Key(typed, layout) => engine.key(typed, layout),
        Step::Backspace => decide(&state, &cache, layouts, |context| engine.backspace(context)),
        Step::Space => {
            let Some(replace) = decide(&state, &cache, layouts, |context| engine.space(context))
            else {
                return;
            };
            let fix = Fix {
                keyboard: cache.pair[replace.layout],
                windows: key.windows,
                caps_lock_pause: cache.caps_lock_pause,
                password_pause: cache.password_pause,
                paste: platform::paste_app_in_front(),
                replace,
            };
            drop(engine);
            shortcut::submit_fix(app, fix);
        }
    }
}

/// Carries out a fix on the worker thread. Whatever stops it makes the engine drop that word. A
/// word typed after it goes on as it shows, unless the fix went out: then what shows is unknown.
pub fn run_fix(app: &AppHandle, screen: &impl Screen, fix: &Fix) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let word = fix.replace.word;
    let cache = lock(&state.auto.cache).clone();
    let Some(layouts) = cache.as_ref().and_then(|cache| cache.layouts.as_ref()) else {
        lock(&state.auto.engine).abandon(word);
        return;
    };
    let tail = || lock(&state.auto.engine).tail(word, layouts);
    match carry_out(screen, fix, &tail) {
        Ok(sent) => {
            lock(&state.auto.engine).done(word);
            let (remember, forget) = my_words_changes(&fix.replace, sent);
            if let Some(word) = remember {
                let _ = state.update_my_words(|list| list.add(word));
            }
            if let Some(word) = forget {
                let _ = state.update_my_words(|list| Ok::<_, Infallible>(list.remove(word)));
            }
        }
        Err(Stop::ResultDiffers | Stop::SendFailed) => lock(&state.auto.engine).unsure(word),
        Err(_) => lock(&state.auto.engine).abandon(word),
    }
}

/// What a fix that went out changes in My words (S42): an undone fix's word joins it, and leaves
/// it when flipped back. Only once the screen showed the result.
fn my_words_changes(replace: &Replace, sent: Sent) -> (Option<&str>, Option<&str>) {
    match sent {
        Sent::Shown => (replace.remember.as_deref(), replace.forget.as_deref()),
        Sent::TypedOn => (None, None),
    }
}

/// The shortcut with nothing selected, in Auto mode (F9): undoes the last fix or converts the
/// last word, on the worker thread, with every check of a fix, in the windows where the shortcut
/// was pressed. Caps Lock doesn't pause it: it's the user's own choice. `false` when there's no
/// last word to work on, or Auto mode is off: the shortcut's hint shows instead, the first time.
pub fn shortcut(app: &AppHandle, screen: &impl Screen) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    if lock(&state.auto.hook).is_none() {
        return false;
    }
    let Some(cache) = lock(&state.auto.cache).clone() else {
        return false;
    };
    let Some(layouts) = &cache.layouts else {
        return false;
    };
    let replace = decide(&state, &cache, layouts, |context| {
        lock(&state.auto.engine).shortcut(context)
    });
    let Some(replace) = replace else {
        return false;
    };
    let windows = *lock(&state.auto.shortcut_windows);
    let fix = shortcut_fix(
        replace,
        cache.pair,
        windows,
        cache.password_pause,
        platform::paste_app_in_front(),
    );
    run_fix(app, screen, &fix);
    true
}

/// The shortcut's fix (F9): on the keyboard of the word's new language, checked against the
/// windows where the shortcut was pressed, and never paused for Caps Lock. A password field is
/// left alone even so, with the pause on (S45).
fn shortcut_fix(
    replace: Replace,
    pair: [isize; 2],
    windows: (isize, isize),
    password_pause: bool,
    paste: bool,
) -> Fix {
    Fix {
        keyboard: pair[replace.layout],
        windows,
        caps_lock_pause: false,
        password_pause,
        paste,
        replace,
    }
}

/// Runs an engine decision with the word lists and My words as they are now.
fn decide<T>(
    state: &AppState,
    cache: &Cache,
    layouts: &[Layout; 2],
    decision: impl FnOnce(&Context<'_>) -> T,
) -> T {
    let my_words = state.my_words();
    let keep = |word: &str| my_words.contains(word);
    let lexicons = cache.lexicons.map(|index| {
        index
            .and_then(|index| packs::lexicon_at(&state.packs, index))
            .unwrap_or(&NoLexicon)
    });
    decision(&Context {
        layouts,
        lexicons,
        keep: &keep,
        shortest: cache.shortest,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    const US: isize = 0x0409_0409;
    const ARABIC: isize = 0x0401_0c01;
    const L: Key = Key {
        scan: 0x26,
        layer: Layer::Normal,
    };

    fn press(kind: KeyKind, scan: ScanCode) -> KeyEvent {
        KeyEvent {
            kind,
            scan,
            extended: false,
            modifiers: Modifiers::default(),
            windows: (1, 2),
            keyboard: US,
        }
    }

    #[test]
    fn f7_keys_are_sorted_as_the_flow_says() {
        let pair = [US, ARABIC];
        let l = press(KeyKind::Other, 0x26);
        assert_eq!(classify(&l, pair), Step::Key(L, Some(0)));
        let shifted = KeyEvent {
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            keyboard: ARABIC,
            ..l
        };
        assert_eq!(
            classify(&shifted, pair),
            Step::Key(
                Key {
                    scan: 0x26,
                    layer: Layer::Shift
                },
                Some(1)
            )
        );
        assert_eq!(classify(&press(KeyKind::Modifier, 0x1D), pair), Step::Pass);
        assert_eq!(
            classify(&press(KeyKind::CapsLock, 0x3A), pair),
            Step::Reset,
            "the letters' case changes"
        );
        assert_eq!(
            classify(&press(KeyKind::Backspace, 0x0E), pair),
            Step::Backspace
        );
        assert_eq!(classify(&press(KeyKind::Space, 0x39), pair), Step::Space);
        assert_eq!(
            classify(&press(KeyKind::Other, 0x1C), pair),
            Step::Reset,
            "Enter"
        );
        let numpad_slash = KeyEvent {
            extended: true,
            ..press(KeyKind::Other, 0x35)
        };
        assert_eq!(classify(&numpad_slash, pair), Step::Reset);
    }

    #[test]
    fn s43_a_shortcut_ends_the_word_and_names_its_key() {
        let pair = [US, ARABIC];
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            Modifiers {
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                win: true,
                ..Modifiers::default()
            },
        ] {
            let key = KeyEvent {
                modifiers,
                ..press(KeyKind::Other, 0x2E)
            };
            assert!(matches!(classify(&key, pair), Step::Shortcut(id) if id & 0xFFFF == 0x2E));
        }
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        let space = KeyEvent {
            modifiers: Modifiers { alt: true, ..ctrl },
            ..press(KeyKind::Space, 0x39)
        };
        assert_eq!(
            classify(&space, pair),
            Step::Shortcut(0x0006_0039),
            "Ctrl+Alt+Space"
        );
        let right = KeyEvent {
            modifiers: ctrl,
            extended: true,
            ..press(KeyKind::Other, 0x4D)
        };
        assert_eq!(
            classify(&right, pair),
            Step::Shortcut(0x0002_E04D),
            "not Numpad 6"
        );
        let z = press(KeyKind::Other, 0x2C);
        let ctrl_z = KeyEvent {
            modifiers: ctrl,
            ..z
        };
        let ctrl_alt_z = KeyEvent {
            modifiers: Modifiers { alt: true, ..ctrl },
            ..z
        };
        assert_ne!(
            classify(&ctrl_z, pair),
            classify(&ctrl_alt_z, pair),
            "the app's undo isn't Miftah's Ctrl+Alt+Z"
        );
        let ctrl_shift_z = KeyEvent {
            modifiers: Modifiers {
                shift: true,
                ..ctrl
            },
            ..z
        };
        assert_ne!(
            classify(&ctrl_z, pair),
            classify(&ctrl_shift_z, pair),
            "the app's undo isn't a Ctrl+Shift+Z shortcut"
        );
    }

    #[test]
    fn s42_the_shortcuts_fix_goes_to_its_windows_whatever_caps_lock_is() {
        let replace = Replace {
            layout: 0,
            ..fix().replace
        };
        for paste in [false, true] {
            let fix = shortcut_fix(replace.clone(), [US, ARABIC], (7, 8), true, paste);
            assert_eq!(fix.keyboard, US, "the keyboard of the word's new language");
            assert_eq!(fix.windows, (7, 8), "where the shortcut was pressed");
            assert!(
                !fix.caps_lock_pause,
                "the user's own choice, Caps Lock or not"
            );
            assert_eq!(fix.paste, paste);
            assert_eq!(fix.replace, replace);
        }
        // Carried out with Caps Lock on: not stopped for it, as a fix on Space would be.
        let screen = Fake {
            caps: Some(true),
            ..Fake::new()
        };
        let fix = shortcut_fix(fix().replace, [US, ARABIC], (1, 2), true, false);
        assert_eq!(
            carry_out(&screen, &fix, &|| Some(Tail::default())),
            Ok(Sent::Shown)
        );
    }

    #[test]
    fn s45_nothing_typed_in_a_password_field_is_touched() {
        // A password field, or a focus UI Automation can't tell about: replayed or pasted.
        for password in [Some(true), None] {
            for fix in [fix(), paste_fix()] {
                let screen = Fake {
                    password,
                    ..Fake::new()
                };
                assert_eq!(
                    carry_out(&screen, &fix, &|| Some(Tail::default())),
                    Err(Stop::PasswordField),
                    "{password:?}, paste {}",
                    fix.paste
                );
                assert!(!screen.read.get(), "nothing there is read");
                assert!(!screen.taken.get(), "the clipboard isn't touched");
                assert!(screen.nothing_sent());
            }
        }
        // The shortcut's fix too, though Caps Lock doesn't pause it.
        let screen = Fake {
            password: Some(true),
            ..Fake::new()
        };
        let fix = shortcut_fix(fix().replace, [US, ARABIC], (1, 2), true, false);
        assert_eq!(
            carry_out(&screen, &fix, &|| Some(Tail::default())),
            Err(Stop::PasswordField)
        );
        assert!(screen.nothing_sent());
    }

    #[test]
    fn s45_with_the_pause_off_a_password_field_is_fixed_as_any() {
        for password in [Some(true), None] {
            let screen = Fake {
                password,
                ..Fake::new()
            };
            let fix = Fix {
                password_pause: false,
                ..fix()
            };
            assert_eq!(
                carry_out(&screen, &fix, &|| Some(Tail::default())),
                Ok(Sent::Shown),
                "{password:?}"
            );
        }
    }

    #[test]
    fn s42_my_words_changes_only_once_the_screen_shows_the_undo() {
        let undo = Replace {
            remember: Some("lvpfh".to_owned()),
            ..fix().replace
        };
        assert_eq!(my_words_changes(&undo, Sent::Shown), (Some("lvpfh"), None));
        assert_eq!(my_words_changes(&undo, Sent::TypedOn), (None, None));
    }

    #[test]
    fn another_keyboard_makes_the_word_unknown() {
        let french = KeyEvent {
            keyboard: 0x040C_040C,
            ..press(KeyKind::Other, 0x26)
        };
        assert!(matches!(
            classify(&french, [US, ARABIC]),
            Step::Key(_, None)
        ));
    }

    #[test]
    fn the_word_must_show_at_a_word_start() {
        assert!(shows_word("x lvpfh ", "lvpfh ", false));
        assert!(
            shows_word("lvpfh ", "lvpfh ", false),
            "at the start of the text"
        );
        assert!(
            shows_word("\nLvpfh ", "lvpfh ", false),
            "AutoCorrect's capital"
        );
        assert!(
            !shows_word("hglvpfh ", "lvpfh ", false),
            "glued to earlier text"
        );
        assert!(
            !shows_word("x lvpfh", "lvpfh ", false),
            "the space hasn't arrived"
        );
        // A word starting with a mark counts only right after a space.
        assert!(shows_word("x \u{64E}عثثى ", "\u{64E}عثثى ", false));
        assert!(!shows_word("x\n\u{64E}عثثى ", "\u{64E}عثثى ", false));
        assert!(!shows_word("\u{64E}عثثى ", "\u{64E}عثثى ", false));
    }

    #[test]
    fn s39_capitals_past_the_first_letter_show_only_with_caps_lock() {
        assert!(!shows_word("x LVPFH ", "lvpfh ", false));
        assert!(shows_word("x LVPFH ", "lvpfh ", true));
        assert!(ends_with("x Hello ", "hello ", false), "the first letter");
        assert!(!ends_with("x hellö ", "hello ", true), "Latin only");
        assert!(!ends_with("lo ", "hello ", true));
    }

    #[test]
    fn s40_a_typed_apostrophe_may_show_curly() {
        // فقط typed on US, in Word: its smart quotes turn the ط key's `'` curly.
        assert!(shows_word("x tr\u{2019} ", "tr' ", false));
        assert!(shows_word("x \u{2018}hi ", "'hi ", false));
        assert!(!shows_word("x tr\" ", "tr' ", false));
        assert!(
            !shows_word("x tr' ", "tr\u{2019} ", false),
            "only a typed one"
        );
    }

    #[test]
    fn the_next_words_keys_may_not_have_reached_the_screen_yet() {
        assert!(shows_word_then("x lvpfh lv", "lvpfh ", "lv", false));
        assert!(shows_word_then("x lvpfh l", "lvpfh ", "lv", false));
        assert!(shows_word_then("x lvpfh ", "lvpfh ", "lv", false));
        assert!(!shows_word_then("x lvpfh vv", "lvpfh ", "lv", false));
        assert!(!shows_word_then("xlvpfh lv", "lvpfh ", "lv", false));
    }

    /// A screen whose answers are set per test, recording what was sent.
    struct Fake {
        before: RefCell<Vec<String>>,
        after: String,
        switches: bool,
        windows_after: (isize, isize),
        /// How many more times Shift is reported down.
        shift: Cell<u32>,
        /// How many polls with Shift alone come before Ctrl is down too, if ever.
        ctrl_after: Option<u32>,
        keyboard_after: isize,
        menu: bool,
        caps: Option<bool>,
        /// Whether the focused field is a password field, as UI Automation tells.
        password: Option<bool>,
        /// Whether the text before the caret was read.
        read: Cell<bool>,
        /// Backspaces, keys, keys typed again after the space, keyboard.
        sent: RefCell<Vec<(usize, usize, usize, isize)>>,
        /// Whether the clipboard can be taken, was taken, and was put back.
        clipboard: bool,
        taken: Cell<bool>,
        put_back: Cell<bool>,
        /// Backspaces, the text pasted, keyboard.
        pasted: RefCell<Vec<(usize, String, isize)>>,
        /// Whether the clipboard is set for a paste now, and how the paste goes.
        offering: Cell<bool>,
        paste_goes: PasteGoes,
    }

    /// How the fake's paste goes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PasteGoes {
        Whole,
        /// Windows takes only part of it.
        Partly,
        /// The clipboard can't be set, or no longer holds the paste.
        NotSet,
        /// Once the clipboard is set, these keys are down, another window is in front, or a menu
        /// is open.
        Held(Modifiers),
        WindowMoves,
        MenuOpens,
        /// A bug panics in it.
        Panics,
    }

    impl Fake {
        /// Whether `goes` is how the paste goes, and the clipboard is set for it now.
        fn once_set(&self, goes: PasteGoes) -> bool {
            self.paste_goes == goes && self.offering.get()
        }
    }

    impl Fake {
        fn new() -> Self {
            Self {
                before: RefCell::new(vec!["x lvpfh ".to_owned()]),
                after: "x مرحبا ".to_owned(),
                switches: true,
                windows_after: (1, 2),
                shift: Cell::new(0),
                ctrl_after: None,
                keyboard_after: ARABIC,
                menu: false,
                caps: Some(false),
                password: Some(false),
                read: Cell::new(false),
                sent: RefCell::new(Vec::new()),
                clipboard: true,
                taken: Cell::new(false),
                put_back: Cell::new(false),
                pasted: RefCell::new(Vec::new()),
                offering: Cell::new(false),
                paste_goes: PasteGoes::Whole,
            }
        }

        fn nothing_sent(&self) -> bool {
            self.sent.borrow().is_empty() && self.pasted.borrow().is_empty()
        }
    }

    impl Screen for Fake {
        fn before_caret(&self, chars: usize) -> Option<String> {
            self.read.set(true);
            let text = if self.nothing_sent() {
                let mut before = self.before.borrow_mut();
                if before.len() > 1 {
                    before.remove(0)
                } else {
                    before[0].clone()
                }
            } else {
                self.after.clone()
            };
            let all: Vec<char> = text.chars().collect();
            Some(all[all.len().saturating_sub(chars)..].iter().collect())
        }
        fn switch_keyboard(&self, _keyboard: isize, _wait: Duration) -> bool {
            self.switches
        }
        fn windows(&self) -> (isize, isize) {
            if self.once_set(PasteGoes::WindowMoves) {
                (5, 6)
            } else {
                self.windows_after
            }
        }
        fn modifiers(&self) -> Modifiers {
            let left = self.shift.get();
            self.shift.set(left.saturating_sub(1));
            let now = match self.paste_goes {
                PasteGoes::Held(held) if self.offering.get() => held,
                _ => Modifiers::default(),
            };
            Modifiers {
                shift: left > 0 || now.shift,
                ctrl: self.ctrl_after.is_some_and(|after| left <= after) || now.ctrl,
                ..now
            }
        }
        fn keyboard(&self) -> isize {
            self.keyboard_after
        }
        fn menu_open(&self) -> bool {
            self.menu || self.once_set(PasteGoes::MenuOpens)
        }
        fn caps_lock(&self) -> Option<bool> {
            self.caps
        }
        fn password_field(&self) -> Option<bool> {
            self.password
        }
        fn send(&self, erase: usize, keys: &[Key], tail: &[Key], keyboard: isize) -> bool {
            self.sent
                .borrow_mut()
                .push((erase, keys.len(), tail.len(), keyboard));
            true
        }
        fn take_clipboard(&self) -> bool {
            self.taken.set(self.clipboard);
            self.clipboard
        }
        fn paste(
            &self,
            erase: usize,
            text: &str,
            keyboard: isize,
            ready: &dyn Fn() -> bool,
        ) -> Pasted {
            assert!(self.paste_goes != PasteGoes::Panics, "a bug while pasting");
            if self.paste_goes == PasteGoes::NotSet {
                return Pasted::NotSent;
            }
            self.offering.set(true);
            if !ready() {
                return Pasted::NotSent;
            }
            self.pasted
                .borrow_mut()
                .push((erase, text.to_owned(), keyboard));
            if self.paste_goes == PasteGoes::Partly {
                Pasted::Partly
            } else {
                Pasted::Sent
            }
        }
        fn put_back_clipboard(&self) {
            self.put_back.set(true);
        }
        fn wait(&self, _duration: Duration) {}
    }

    fn fix() -> Fix {
        Fix {
            replace: Replace {
                word: 1,
                expect: "lvpfh ".to_owned(),
                layout: 1,
                keys: vec![L; 5],
                text: "مرحبا ".to_owned(),
                remember: None,
                forget: None,
            },
            keyboard: ARABIC,
            windows: (1, 2),
            caps_lock_pause: true,
            password_pause: true,
            paste: false,
        }
    }

    fn paste_fix() -> Fix {
        Fix {
            paste: true,
            ..fix()
        }
    }

    #[test]
    fn s48_a_fix_in_a_paste_app_is_pasted_then_the_clipboard_put_back() {
        // No switch before a paste: the app switches once it has read it.
        let screen = Fake {
            switches: false,
            keyboard_after: US,
            ..Fake::new()
        };
        assert_eq!(
            carry_out(&screen, &paste_fix(), &|| Some(Tail::default())),
            Ok(Sent::Shown)
        );
        assert_eq!(*screen.pasted.borrow(), [(6, "مرحبا ".to_owned(), ARABIC)]);
        assert!(screen.sent.borrow().is_empty(), "no keys replayed");
        assert!(screen.put_back.get());
    }

    #[test]
    fn s48_keys_typed_on_go_into_the_paste() {
        let screen = Fake {
            before: RefCell::new(vec!["x lvpfh l".to_owned()]),
            after: "x مرحبا مر".to_owned(),
            ..Fake::new()
        };
        let tail = || {
            Some(Tail {
                keys: vec![L; 2],
                shown: "lv".to_owned(),
                retyped: "مر".to_owned(),
            })
        };
        assert_eq!(carry_out(&screen, &paste_fix(), &tail), Ok(Sent::Shown));
        assert_eq!(
            *screen.pasted.borrow(),
            [(8, "مرحبا مر".to_owned(), ARABIC)]
        );
    }

    #[test]
    fn s48_a_paste_stopped_by_a_check_puts_the_clipboard_back() {
        let screen = Fake {
            windows_after: (3, 4),
            ..Fake::new()
        };
        assert_eq!(
            carry_out(&screen, &paste_fix(), &|| Some(Tail::default())),
            Err(Stop::WindowChanged)
        );
        assert!(screen.nothing_sent());
        assert!(screen.put_back.get());
    }

    #[test]
    fn s48_the_clipboard_is_taken_only_once_the_word_shows() {
        let screen = Fake::new();
        *screen.before.borrow_mut() = vec!["x Lvpfh. ".to_owned()];
        assert_eq!(
            carry_out(&screen, &paste_fix(), &|| Some(Tail::default())),
            Err(Stop::ScreenDiffers)
        );
        assert!(!screen.taken.get());

        let screen = Fake {
            clipboard: false,
            ..Fake::new()
        };
        assert_eq!(
            carry_out(&screen, &paste_fix(), &|| Some(Tail::default())),
            Err(Stop::ClipboardBusy)
        );
        assert!(screen.nothing_sent());
        assert!(!screen.put_back.get(), "nothing taken, nothing to put back");
    }

    #[test]
    fn s49_a_key_typed_while_the_clipboard_is_set_stops_the_paste() {
        let screen = Fake::new();
        let tail = || {
            Some(Tail {
                keys: if screen.offering.get() {
                    vec![L]
                } else {
                    Vec::new()
                },
                ..Tail::default()
            })
        };
        assert_eq!(
            carry_out(&screen, &paste_fix(), &tail),
            Err(Stop::KeyPressed)
        );
        assert!(screen.nothing_sent());
        assert!(screen.put_back.get());
    }

    #[test]
    fn s49_anything_else_once_the_clipboard_is_set_stops_the_paste() {
        let held = Modifiers::default();
        for (goes, stop) in [
            // No waiting once the clipboard is set: even Shift lets it go.
            (
                PasteGoes::Held(Modifiers {
                    shift: true,
                    ..held
                }),
                Stop::ModifierDown,
            ),
            (
                PasteGoes::Held(Modifiers { ctrl: true, ..held }),
                Stop::ModifierDown,
            ),
            (
                PasteGoes::Held(Modifiers { alt: true, ..held }),
                Stop::ModifierDown,
            ),
            (
                PasteGoes::Held(Modifiers { win: true, ..held }),
                Stop::ModifierDown,
            ),
            (PasteGoes::WindowMoves, Stop::WindowChanged),
            (PasteGoes::MenuOpens, Stop::MenuOpen),
            (PasteGoes::NotSet, Stop::ClipboardBusy),
        ] {
            let screen = Fake {
                paste_goes: goes,
                ..Fake::new()
            };
            assert_eq!(
                carry_out(&screen, &paste_fix(), &|| Some(Tail::default())),
                Err(stop),
                "{goes:?}"
            );
            assert!(screen.nothing_sent(), "{goes:?}");
            assert!(screen.put_back.get(), "{goes:?}");
        }
    }

    #[test]
    fn s39_with_caps_lock_on_a_paste_comes_out_as_the_keys_type() {
        // With the pause off: hello typed on Arabic with Caps Lock on would replay as HELLO, and
        // Hello (Shift for its capital, أ) as hELLO. Off, or unknown, it goes as it is.
        for (caps, typed, text, pasted) in [
            (Some(true), "اثممخ ", "hello ", "HELLO "),
            (Some(true), "أثممخ ", "Hello ", "hELLO "),
            (Some(false), "اثممخ ", "hello ", "hello "),
            (None, "اثممخ ", "hello ", "hello "),
        ] {
            let screen = Fake {
                before: RefCell::new(vec![format!("x {typed}")]),
                after: format!("x {pasted}"),
                caps,
                ..Fake::new()
            };
            let fix = Fix {
                replace: Replace {
                    expect: typed.to_owned(),
                    layout: 0,
                    text: text.to_owned(),
                    ..fix().replace
                },
                keyboard: US,
                caps_lock_pause: false,
                paste: true,
                ..fix()
            };
            assert_eq!(
                carry_out(&screen, &fix, &|| Some(Tail::default())),
                Ok(Sent::Shown),
                "{text} with Caps Lock {caps:?}"
            );
            assert_eq!(*screen.pasted.borrow(), [(6, pasted.to_owned(), US)]);
        }
    }

    #[test]
    fn s49_a_paste_windows_took_in_part_stops_there() {
        let screen = Fake {
            paste_goes: PasteGoes::Partly,
            ..Fake::new()
        };
        assert_eq!(
            carry_out(&screen, &paste_fix(), &|| Some(Tail::default())),
            Err(Stop::SendFailed)
        );
        assert!(screen.put_back.get());
    }

    #[test]
    fn s83_the_clipboard_goes_back_even_when_a_paste_panics() {
        let screen = Fake {
            paste_goes: PasteGoes::Panics,
            ..Fake::new()
        };
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            carry_out(&screen, &paste_fix(), &|| Some(Tail::default()))
        }));
        assert!(result.is_err());
        assert!(screen.put_back.get());
    }

    #[test]
    fn s40_a_checked_fix_sends_one_batch() {
        let screen = Fake::new();
        assert_eq!(
            carry_out(&screen, &fix(), &|| Some(Tail::default())),
            Ok(Sent::Shown)
        );
        assert_eq!(*screen.sent.borrow(), [(6, 5, 0, ARABIC)]);
    }

    #[test]
    fn s40_keys_typed_on_go_out_with_the_fix() {
        let screen = Fake {
            // The app hasn't drawn the second key yet.
            before: RefCell::new(vec!["x lvpfh l".to_owned()]),
            after: "x مرحبا مر".to_owned(),
            ..Fake::new()
        };
        let tail = || {
            Some(Tail {
                keys: vec![L; 2],
                shown: "lv".to_owned(),
                retyped: "مر".to_owned(),
            })
        };
        assert_eq!(carry_out(&screen, &fix(), &tail), Ok(Sent::Shown));
        assert_eq!(
            *screen.sent.borrow(),
            [(8, 5, 2, ARABIC)],
            "the word, its space and both keys"
        );
    }

    #[test]
    fn the_space_may_reach_the_app_a_moment_after_the_hook() {
        let screen = Fake::new();
        *screen.before.borrow_mut() = vec!["x lvpfh".to_owned(), "x lvpfh ".to_owned()];
        assert_eq!(
            carry_out(&screen, &fix(), &|| Some(Tail::default())),
            Ok(Sent::Shown)
        );
    }

    /// A check that fails, how to make it fail, and the stop it gives.
    type Case = (&'static str, fn(&mut Fake), Stop);

    #[test]
    fn s49_nothing_is_sent_when_any_check_fails() {
        let cases: [Case; 11] = [
            (
                "app changed the word",
                |f| {
                    *f.before.borrow_mut() = vec!["x Lvpfh. ".to_owned()];
                },
                Stop::ScreenDiffers,
            ),
            ("switch refused", |f| f.switches = false, Stop::NotSwitched),
            (
                "window changed",
                |f| f.windows_after = (3, 4),
                Stop::WindowChanged,
            ),
            (
                "Ctrl held",
                |f| f.ctrl_after = Some(u32::MAX),
                Stop::ModifierDown,
            ),
            (
                "Ctrl held with Shift: Ctrl+Shift switches keyboards",
                |f| {
                    f.ctrl_after = Some(u32::MAX);
                    f.shift = Cell::new(u32::MAX);
                },
                Stop::ModifierDown,
            ),
            (
                "Ctrl pressed while Shift alone was being waited out",
                |f| {
                    f.shift = Cell::new(5);
                    f.ctrl_after = Some(2);
                },
                Stop::ModifierDown,
            ),
            (
                "menu mode: Alt was tapped",
                |f| f.menu = true,
                Stop::MenuOpen,
            ),
            (
                "switched back by the user meanwhile",
                |f| f.keyboard_after = US,
                Stop::NotSwitched,
            ),
            ("Caps Lock on", |f| f.caps = Some(true), Stop::CapsLock),
            ("Caps Lock can't be read", |f| f.caps = None, Stop::CapsLock),
            (
                "Caps Lock misread: the capitals show",
                |f| {
                    *f.before.borrow_mut() = vec!["x LVPFH ".to_owned()];
                },
                Stop::ScreenDiffers,
            ),
        ];
        for (name, setup, stop) in cases {
            let mut screen = Fake::new();
            setup(&mut screen);
            assert_eq!(
                carry_out(&screen, &fix(), &|| Some(Tail::default())),
                Err(stop),
                "{name}"
            );
            assert!(screen.nothing_sent(), "{name}: nothing sent");
        }
        let screen = Fake::new();
        assert_eq!(carry_out(&screen, &fix(), &|| None), Err(Stop::KeyPressed));
        assert!(screen.nothing_sent(), "a Backspace came after Space");
    }

    #[test]
    fn s40_shift_held_for_the_next_word_is_waited_out() {
        let screen = Fake {
            shift: Cell::new(3),
            ..Fake::new()
        };
        assert_eq!(
            carry_out(&screen, &fix(), &|| Some(Tail::default())),
            Ok(Sent::Shown)
        );
        assert_eq!(screen.sent.borrow().len(), 1);
    }

    #[test]
    fn s39_with_the_pause_off_a_word_typed_with_caps_lock_is_fixed() {
        let screen = Fake {
            before: RefCell::new(vec!["x LVPFH ".to_owned()]),
            caps: Some(true),
            ..Fake::new()
        };
        let fix = Fix {
            caps_lock_pause: false,
            ..fix()
        };
        assert_eq!(
            carry_out(&screen, &fix, &|| Some(Tail::default())),
            Ok(Sent::Shown)
        );
        assert_eq!(*screen.sent.borrow(), [(6, 5, 0, ARABIC)]);
    }

    #[test]
    fn s49_anything_else_typed_stops_the_fix_last_thing_before_sending() {
        let screen = Fake::new();
        // The word shows; then a Backspace comes while the keyboard switches.
        let asked = Cell::new(0);
        let tail = || {
            asked.set(asked.get() + 1);
            (asked.get() == 1).then(Tail::default)
        };
        assert_eq!(carry_out(&screen, &fix(), &tail), Err(Stop::KeyPressed));
        assert!(screen.nothing_sent());
    }

    #[test]
    fn s49_a_fix_that_doesnt_show_stops_there() {
        for after in ["x مرح", "xمرحبا "] {
            let mut screen = Fake::new();
            screen.after = after.to_owned();
            assert_eq!(
                carry_out(&screen, &fix(), &|| Some(Tail::default())),
                Err(Stop::ResultDiffers),
                "{after}"
            );
        }
    }

    #[test]
    fn typing_on_after_a_fix_ends_the_check_after_it() {
        let mut screen = Fake::new();
        screen.after = "x مرحبا ك".to_owned();
        let tail = || {
            if screen.nothing_sent() {
                Some(Tail::default())
            } else {
                Some(Tail {
                    keys: vec![L],
                    ..Tail::default()
                })
            }
        };
        assert_eq!(
            carry_out(&screen, &fix(), &tail),
            Ok(Sent::TypedOn),
            "unconfirmed: My words isn't changed"
        );
        assert_eq!(screen.sent.borrow().len(), 1);
    }
}
