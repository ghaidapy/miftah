//! Auto mode (FR-8.3): fixes a word typed in the wrong layout as soon as Space follows it. The
//! keyboard hook runs only while Auto mode is on and Miftah is on (ADR 0002); it tells
//! [`Engine`](miftah_core::auto::Engine) about each key (F7) and returns at once. A fix the engine
//! asks for is carried out on Miftah's worker thread, with every check of ADR 0008.
//!
//! The rules here are pure and tested with fakes; the Windows calls are in `platform`.

use std::convert::Infallible;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use miftah_core::auto::{Context, Engine, Key, Replace};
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
    pub caps_lock: bool,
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
}

/// What a key press means for the word being typed (F7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Pass,
    Key(Key, Option<usize>),
    Backspace,
    Space,
    Reset,
}

/// F7, for a key press: modifiers pass; any other key with Ctrl, Alt or Win held is a shortcut
/// and ends the word, and so do keys outside the key map (Enter, Tab, arrows and the like). With
/// Caps Lock on a letter's case isn't known, so the word is skipped; pressing it ends the word,
/// as Windows may report its new state a key late.
fn classify(event: &KeyEvent, pair: [isize; 2]) -> Step {
    let modifiers = event.modifiers;
    match event.kind {
        KeyKind::Modifier => Step::Pass,
        KeyKind::CapsLock => Step::Reset,
        _ if modifiers.ctrl || modifiers.alt || modifiers.win => Step::Reset,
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
            let layout = pair.iter().position(|&hkl| hkl == event.keyboard);
            Step::Key(key, layout.filter(|_| !event.caps_lock))
        }
        KeyKind::Other => Step::Reset,
    }
}

/// A fix to carry out: the engine's [`Replace`], the keyboard to type it on (Windows' handle),
/// and the window and focus window in front when Space was pressed.
#[derive(Debug, Clone)]
pub struct Fix {
    pub replace: Replace,
    pub keyboard: isize,
    pub windows: (isize, isize),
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
    fn modifiers_down(&self) -> bool;
    fn caps_lock(&self) -> bool;
    /// One `SendInput`: `erase` Backspaces, `keys` on `keyboard` (Shift for the Shift layer), a
    /// space.
    fn send(&self, erase: usize, keys: &[Key], keyboard: isize) -> bool;
    /// Waits, answering the window's messages meanwhile.
    fn wait(&self, duration: Duration);
}

/// Why a fix wasn't made. Nothing was deleted in any of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The screen didn't show the word as the engine expected (S49).
    ScreenDiffers,
    /// A key came after the Space: the cursor moved on.
    KeyPressed,
    /// The app didn't take the keyboard switch in time.
    NotSwitched,
    WindowChanged,
    ModifierDown,
    CapsLock,
    SendFailed,
    /// After sending, the new word didn't show: stop for that word.
    ResultDiffers,
}

/// Carries out a fix with ADR 0008's checks. `still_last` says whether the engine's last word is
/// still the fix's word (no key since the Space).
pub fn carry_out(
    screen: &impl Screen,
    fix: &Fix,
    still_last: &dyn Fn() -> bool,
) -> Result<(), Stop> {
    let replace = &fix.replace;
    // Checked before: the space has reached the app and the screen shows the word.
    let expect_len = replace.expect.chars().count() + 1;
    let shown = wait_for(screen, || {
        if !still_last() {
            return Some(Err(Stop::KeyPressed));
        }
        screen
            .before_caret(expect_len)
            .filter(|before| shows_word(before, &replace.expect))
            .map(|_| Ok(()))
    });
    shown.unwrap_or(Err(Stop::ScreenDiffers))?;

    if !screen.switch_keyboard(fix.keyboard, SWITCH_WAIT) {
        return Err(Stop::NotSwitched);
    }
    // Checked right before sending; a key pressed since, last, which leaves only the send itself
    // for a key to slip in before.
    if screen.windows() != fix.windows {
        return Err(Stop::WindowChanged);
    }
    if screen.modifiers_down() {
        return Err(Stop::ModifierDown);
    }
    if screen.caps_lock() {
        return Err(Stop::CapsLock);
    }
    if !still_last() {
        return Err(Stop::KeyPressed);
    }
    if !screen.send(replace.erase(), &replace.keys, fix.keyboard) {
        return Err(Stop::SendFailed);
    }
    // Checked after: the new word shows at a word start. Once the user types on, the screen can't
    // show it any more; the keys went out in one batch before theirs, so the fix stands.
    let after_len = replace.text.chars().count() + 1;
    wait_for(screen, || {
        if !still_last() {
            return Some(());
        }
        screen
            .before_caret(after_len)
            .filter(|after| shows_word(after, &replace.text))
            .map(|_| ())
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

/// Whether the text before the caret ends with `expect` at a word start: after whitespace or at
/// the start of the text. A word that starts with a mark only counts right after a space (all
/// that was tested, ADR 0008). Latin letters compare ignoring case, for Word's `AutoCorrect`.
fn shows_word(before: &str, expect: &str) -> bool {
    if !ends_with(before, expect) {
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

/// Whether `text` ends with `tail`, Latin letters compared ignoring case; ASCII only, so the
/// character count can't change.
fn ends_with(text: &str, tail: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let tail: Vec<char> = tail.chars().collect();
    text.len() >= tail.len()
        && text[text.len() - tail.len()..]
            .iter()
            .zip(&tail)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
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
        Step::Key(typed, layout) => engine.key(typed, layout),
        Step::Backspace | Step::Space => {
            let my_words = state.my_words();
            let keep = |word: &str| my_words.contains(word);
            let lexicons = cache.lexicons.map(|index| {
                index
                    .and_then(|index| packs::lexicon_at(&state.packs, index))
                    .unwrap_or(&NoLexicon)
            });
            let context = Context {
                layouts,
                lexicons,
                keep: &keep,
                shortest: cache.shortest,
            };
            if step == Step::Backspace {
                engine.backspace(&context);
                return;
            }
            let Some(replace) = engine.space(&context) else {
                return;
            };
            // Apps that drop keys Miftah sends get no fix yet (FR-8.5 pastes there).
            if platform::paste_app_in_front() {
                engine.reset();
                return;
            }
            let fix = Fix {
                keyboard: cache.pair[replace.layout],
                windows: key.windows,
                replace,
            };
            drop(engine);
            shortcut::submit_fix(app, fix);
        }
    }
}

/// Carries out a fix on the worker thread. Whatever stops it makes the engine drop that word; a
/// word typed after it is kept.
pub fn run_fix(app: &AppHandle, screen: &impl Screen, fix: &Fix) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let word = fix.replace.word;
    let still_last = || lock(&state.auto.engine).last_word() == Some(word);
    match carry_out(screen, fix, &still_last) {
        Ok(()) => {
            // An undone fix joins My words, and leaves it when flipped back (S42).
            if let Some(word) = &fix.replace.remember {
                let _ = state.update_my_words(|list| list.add(word));
            }
            if let Some(word) = &fix.replace.forget {
                let _ = state.update_my_words(|list| Ok::<_, Infallible>(list.remove(word)));
            }
        }
        Err(_) => lock(&state.auto.engine).abandon(word),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const US: isize = 0x0409_0409;
    const ARABIC: isize = 0x0401_0c01;

    fn press(kind: KeyKind, scan: ScanCode) -> KeyEvent {
        KeyEvent {
            kind,
            scan,
            extended: false,
            modifiers: Modifiers::default(),
            caps_lock: false,
            windows: (1, 2),
            keyboard: US,
        }
    }

    #[test]
    fn f7_keys_are_sorted_as_the_flow_says() {
        let pair = [US, ARABIC];
        let l = press(KeyKind::Other, 0x26);
        assert_eq!(
            classify(&l, pair),
            Step::Key(
                Key {
                    scan: 0x26,
                    layer: Layer::Normal
                },
                Some(0)
            )
        );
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
            "its new state may show a key late"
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
    fn s43_another_shortcut_ends_the_word() {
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
            assert_eq!(classify(&key, pair), Step::Reset);
        }
    }

    #[test]
    fn caps_lock_and_other_keyboards_make_the_word_unknown() {
        let pair = [US, ARABIC];
        let caps = KeyEvent {
            caps_lock: true,
            ..press(KeyKind::Other, 0x26)
        };
        assert!(matches!(classify(&caps, pair), Step::Key(_, None)));
        let french = KeyEvent {
            keyboard: 0x040C_040C,
            ..press(KeyKind::Other, 0x26)
        };
        assert!(matches!(classify(&french, pair), Step::Key(_, None)));
    }

    #[test]
    fn the_word_must_show_at_a_word_start() {
        assert!(shows_word("x lvpfh ", "lvpfh "));
        assert!(shows_word("lvpfh ", "lvpfh "), "at the start of the text");
        assert!(shows_word("\nLvpfh ", "lvpfh "), "AutoCorrect's capital");
        assert!(!shows_word("hglvpfh ", "lvpfh "), "glued to earlier text");
        assert!(!shows_word("x lvpfh", "lvpfh "), "the space hasn't arrived");
        // A word starting with a mark counts only right after a space.
        assert!(shows_word("x \u{64E}عثثى ", "\u{64E}عثثى "));
        assert!(!shows_word("x\n\u{64E}عثثى ", "\u{64E}عثثى "));
        assert!(!shows_word("\u{64E}عثثى ", "\u{64E}عثثى "));
    }

    /// A screen whose answers are set per test, recording what was sent.
    struct Fake {
        before: RefCell<Vec<String>>,
        after: String,
        switches: bool,
        windows_after: (isize, isize),
        modifiers: bool,
        caps: bool,
        sent: RefCell<Vec<(usize, usize, isize)>>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                before: RefCell::new(vec!["x lvpfh ".to_owned()]),
                after: "x مرحبا ".to_owned(),
                switches: true,
                windows_after: (1, 2),
                modifiers: false,
                caps: false,
                sent: RefCell::new(Vec::new()),
            }
        }
    }

    impl Screen for Fake {
        fn before_caret(&self, chars: usize) -> Option<String> {
            let text = if self.sent.borrow().is_empty() {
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
            self.windows_after
        }
        fn modifiers_down(&self) -> bool {
            self.modifiers
        }
        fn caps_lock(&self) -> bool {
            self.caps
        }
        fn send(&self, erase: usize, keys: &[Key], keyboard: isize) -> bool {
            self.sent.borrow_mut().push((erase, keys.len(), keyboard));
            true
        }
        fn wait(&self, _duration: Duration) {}
    }

    fn fix() -> Fix {
        Fix {
            replace: Replace {
                word: 1,
                expect: "lvpfh ".to_owned(),
                layout: 1,
                keys: vec![
                    Key {
                        scan: 0x26,
                        layer: Layer::Normal
                    };
                    5
                ],
                text: "مرحبا ".to_owned(),
                remember: None,
                forget: None,
            },
            keyboard: ARABIC,
            windows: (1, 2),
        }
    }

    #[test]
    fn s40_a_checked_fix_sends_one_batch() {
        let screen = Fake::new();
        assert_eq!(carry_out(&screen, &fix(), &|| true), Ok(()));
        assert_eq!(*screen.sent.borrow(), [(6, 5, ARABIC)]);
    }

    #[test]
    fn the_space_may_reach_the_app_a_moment_after_the_hook() {
        let screen = Fake::new();
        *screen.before.borrow_mut() = vec!["x lvpfh".to_owned(), "x lvpfh ".to_owned()];
        assert_eq!(carry_out(&screen, &fix(), &|| true), Ok(()));
    }

    /// A check that fails, how to make it fail, and the stop it gives.
    type Case = (&'static str, fn(&mut Fake), Stop);

    #[test]
    fn s49_nothing_is_sent_when_any_check_fails() {
        let cases: [Case; 5] = [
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
            ("Ctrl held", |f| f.modifiers = true, Stop::ModifierDown),
            ("Caps Lock on", |f| f.caps = true, Stop::CapsLock),
        ];
        for (name, setup, stop) in cases {
            let mut screen = Fake::new();
            setup(&mut screen);
            assert_eq!(carry_out(&screen, &fix(), &|| true), Err(stop), "{name}");
            assert!(screen.sent.borrow().is_empty(), "{name}: nothing sent");
        }
        let screen = Fake::new();
        assert_eq!(carry_out(&screen, &fix(), &|| false), Err(Stop::KeyPressed));
        assert!(screen.sent.borrow().is_empty(), "a key came after Space");
    }

    #[test]
    fn s49_a_key_during_the_switch_stops_the_fix_last_thing_before_sending() {
        let screen = Fake::new();
        // True while the screen is checked; a key arrives while the keyboard switches.
        let checks = std::cell::Cell::new(0);
        let still_last = || {
            checks.set(checks.get() + 1);
            checks.get() == 1
        };
        assert_eq!(
            carry_out(&screen, &fix(), &still_last),
            Err(Stop::KeyPressed)
        );
        assert!(screen.sent.borrow().is_empty());
    }

    #[test]
    fn s49_a_fix_that_doesnt_show_stops_there() {
        for after in ["x مرح", "xمرحبا "] {
            let mut screen = Fake::new();
            screen.after = after.to_owned();
            assert_eq!(
                carry_out(&screen, &fix(), &|| true),
                Err(Stop::ResultDiffers),
                "{after}"
            );
        }
    }

    #[test]
    fn typing_on_after_a_fix_ends_the_check_after_it() {
        let mut screen = Fake::new();
        screen.after = "x مرحبا ك".to_owned();
        let sent = || screen.sent.borrow().is_empty();
        assert_eq!(carry_out(&screen, &fix(), &sent), Ok(()));
        assert_eq!(screen.sent.borrow().len(), 1);
    }

    #[test]
    fn latin_case_is_ignored_and_nothing_else() {
        assert!(ends_with("x Hello ", "hello "));
        assert!(!ends_with("x hellö ", "hello "));
        assert!(!ends_with("lo ", "hello "));
    }
}
