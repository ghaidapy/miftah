//! Manual conversion (FR-5.1, flow F3): select text in any app, press the shortcut, and the
//! selection is replaced by its conversion. The app's keyboard then switches to the result's
//! language, unless the user turned that off (FR-5.2).
//!
//! This module is the flow. The Windows calls behind it live in `platform`, behind [`Desktop`], so
//! every branch is tested here with a fake desktop. Rules that keep it safe:
//!
//! - nothing is sent while the shortcut's keys are down;
//! - apps running as administrator and terminals are left alone (in a terminal Ctrl+C stops the
//!   running program and a paste lands at the prompt);
//! - the result is pasted, never typed. Typed characters arrive one by one, and an app that reads
//!   them late (Windows 11 Notepad does) repeats the last one instead; a paste arrives whole, is
//!   one undo step, and does nothing where nothing can be edited;
//! - a clipboard Miftah used is put back on every path, a panic included.

use std::time::Duration;

use miftah_core::convert::Conversion;

/// The shortcut, until FR-6 lets the user record another.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+Space";
/// How long to wait for the shortcut's keys to be let go before giving up (S23).
pub const MODIFIER_WAIT: Duration = Duration::from_millis(1500);

/// What reading the selection found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Text(String),
    /// The app reports that nothing is selected.
    Empty,
    /// The app has no UI Automation text support: the clipboard is used instead.
    Unknown,
    /// UI Automation failed (a hung app, a vanished element): nothing is tried, not even Ctrl+C.
    Unreadable,
}

/// How a press of the shortcut ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The selection was replaced. `target` is the keyboard (0 or 1) the text now belongs to.
    Converted {
        target: Option<usize>,
    },
    /// The conversion is the same text, so nothing was sent.
    Unchanged,
    NothingSelected,
    /// The app runs with higher rights than Miftah, so Windows won't let Miftah read or paste (S24).
    AdminApp,
    /// A terminal window: nothing was sent (S29).
    Terminal,
    /// The shortcut's keys were still held after [`MODIFIER_WAIT`]: nothing was sent (S23).
    KeysHeld,
    /// No pair of keyboards to convert between yet: nothing was read or sent.
    NoKeyboards,
    /// Reading or writing failed. Nothing more was sent, and a used clipboard was put back.
    Failed,
}

/// The parts of the desktop the flow needs. Implemented with Win32 and UI Automation in
/// `platform`, and by a fake in the tests below.
pub trait Desktop {
    /// The clipboard's contents, kept to be put back after Miftah used the clipboard.
    type Saved;

    /// Waits until Ctrl, Alt, Shift, Win and the shortcut's own key are all up; `false` if any is
    /// still down at the end.
    fn wait_for_keys(&self, timeout: Duration) -> bool;
    /// Whether the app in front runs with higher rights than Miftah.
    fn target_is_elevated(&self) -> bool;
    /// Whether the window in front is a terminal.
    fn target_is_terminal(&self) -> bool;
    fn read_selection(&self) -> Selection;
    /// `None` when the clipboard can't be opened: then Miftah doesn't touch it.
    fn save_clipboard(&self) -> Option<Self::Saved>;
    /// Copies the selection with Ctrl+C and returns it, if the app copied text in time.
    fn copy_selection(&self) -> Option<String>;
    /// Pastes over the selection, kept out of clipboard history; `false` if a key is down again
    /// or the clipboard or input was refused. Once the app reads the paste (or after a while, if
    /// no read shows), asks it to switch its keyboard to `switch_to` (Windows' handle), as Windows
    /// does when the user switches; never when nothing was sent.
    fn paste_text(&self, text: &str, switch_to: Option<isize>) -> bool;
    /// Puts saved contents back, unless something other than Miftah's own text is on the
    /// clipboard by now.
    fn restore_clipboard(&self, saved: Self::Saved);
}

/// Runs the flow once. `convert` turns the selected text into its conversion; it's `None` when
/// no pair of keyboards is chosen, which is checked before anything is read. `switch_to` holds
/// the keyboards to switch to after converting, in pair order; `None` leaves the keyboard alone.
pub fn convert_selection<D: Desktop>(
    desktop: &D,
    convert: Option<impl FnOnce(&str) -> Conversion>,
    switch_to: Option<[isize; 2]>,
) -> Outcome {
    if !desktop.wait_for_keys(MODIFIER_WAIT) {
        return Outcome::KeysHeld;
    }
    if desktop.target_is_elevated() {
        return Outcome::AdminApp;
    }
    if desktop.target_is_terminal() {
        return Outcome::Terminal;
    }
    let Some(convert) = convert else {
        return Outcome::NoKeyboards;
    };
    let mut restore = Restore {
        desktop,
        saved: None,
    };
    let outcome = replace_selection(desktop, convert, switch_to, &mut restore.saved);
    drop(restore);
    outcome
}

/// Puts a used clipboard back when dropped: after the flow, and also while unwinding from a panic.
struct Restore<'d, D: Desktop> {
    desktop: &'d D,
    saved: Option<D::Saved>,
}

impl<D: Desktop> Drop for Restore<'_, D> {
    fn drop(&mut self) {
        if let Some(saved) = self.saved.take() {
            self.desktop.restore_clipboard(saved);
        }
    }
}

/// Reads, converts and pastes. Anything saved from the clipboard is left in `saved`, to be put
/// back whatever happens here.
fn replace_selection<D: Desktop>(
    desktop: &D,
    convert: impl FnOnce(&str) -> Conversion,
    switch_to: Option<[isize; 2]>,
    saved: &mut Option<D::Saved>,
) -> Outcome {
    let text = match desktop.read_selection() {
        Selection::Text(text) if !text.is_empty() => text,
        Selection::Text(_) | Selection::Empty => return Outcome::NothingSelected,
        Selection::Unreadable => return Outcome::Failed,
        Selection::Unknown => {
            let Some(clipboard) = desktop.save_clipboard() else {
                return Outcome::Failed;
            };
            *saved = Some(clipboard);
            match desktop.copy_selection() {
                Some(text) if !text.is_empty() => text,
                _ => return Outcome::NothingSelected,
            }
        }
    };
    let conversion = convert(&text);
    if conversion.text == text {
        return Outcome::Unchanged;
    }
    if saved.is_none() {
        let Some(clipboard) = desktop.save_clipboard() else {
            return Outcome::Failed;
        };
        *saved = Some(clipboard);
    }
    // The keyboard follows the result, so typing carries on in its language. A result split
    // evenly between the two has no target, and the keyboard stays.
    let layout = conversion
        .target
        .zip(switch_to)
        .and_then(|(target, layouts)| layouts.get(target).copied());
    if desktop.paste_text(&conversion.text, layout) {
        Outcome::Converted {
            target: conversion.target,
        }
    } else {
        Outcome::Failed
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::panic::{self, AssertUnwindSafe};

    use super::*;

    /// A desktop whose answers are set per test, recording what Miftah did to it.
    #[allow(
        clippy::struct_excessive_bools,
        reason = "each flag is one independent answer the test sets"
    )]
    struct Fake {
        released: bool,
        elevated: bool,
        terminal: bool,
        selection: Selection,
        clipboard_opens: bool,
        copied: Option<String>,
        writes_succeed: bool,
        calls: RefCell<Vec<String>>,
    }

    impl Default for Fake {
        fn default() -> Self {
            Self {
                released: true,
                elevated: false,
                terminal: false,
                selection: Selection::Text("lvpfh".to_owned()),
                clipboard_opens: true,
                copied: None,
                writes_succeed: true,
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Fake {
        fn log(&self, call: impl Into<String>) {
            self.calls.borrow_mut().push(call.into());
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl Desktop for Fake {
        type Saved = &'static str;

        fn wait_for_keys(&self, timeout: Duration) -> bool {
            assert_eq!(timeout, MODIFIER_WAIT);
            self.released
        }
        fn target_is_elevated(&self) -> bool {
            self.elevated
        }
        fn target_is_terminal(&self) -> bool {
            self.terminal
        }
        fn read_selection(&self) -> Selection {
            self.log("read");
            self.selection.clone()
        }
        fn save_clipboard(&self) -> Option<&'static str> {
            self.log("save");
            self.clipboard_opens.then_some("original clipboard")
        }
        fn copy_selection(&self) -> Option<String> {
            self.log("copy");
            self.copied.clone()
        }
        fn paste_text(&self, text: &str, switch_to: Option<isize>) -> bool {
            self.log(format!("paste {text}"));
            if let Some(layout) = switch_to.filter(|_| self.writes_succeed) {
                self.log(format!("switch {layout:#x}"));
            }
            self.writes_succeed
        }
        fn restore_clipboard(&self, saved: &'static str) {
            self.log(format!("restore {saved}"));
        }
    }

    /// Stands in for the real conversion: Arabic for "lvpfh", English for "اثممخ", one word each
    /// way for the mixed text, otherwise the text upside down (into Arabic).
    fn convert(text: &str) -> Conversion {
        let (converted, target) = match text {
            "lvpfh" => ("مرحبا".to_owned(), Some(1)),
            "اثممخ" => ("hello".to_owned(), Some(0)),
            "hello اثممخ" => ("اثممخ hello".to_owned(), None),
            "same" => ("same".to_owned(), Some(1)),
            other => (other.chars().rev().collect(), Some(1)),
        };
        Conversion {
            text: converted,
            target,
        }
    }

    /// Windows' handles for the pair: US English, then Arabic (101).
    const KEYBOARDS: [isize; 2] = [0x0409_0409, 0x0401_0401];

    fn run(desktop: &Fake) -> Outcome {
        convert_selection(desktop, Some(convert), Some(KEYBOARDS))
    }

    const NOTHING: [&str; 0] = [];

    #[test]
    fn s10_a_selection_is_pasted_over_the_keyboard_switched_and_the_clipboard_put_back() {
        let desktop = Fake::default();
        assert_eq!(run(&desktop), Outcome::Converted { target: Some(1) });
        assert_eq!(
            desktop.calls(),
            [
                "read",
                "save",
                "paste مرحبا",
                "switch 0x4010401",
                "restore original clipboard"
            ]
        );
    }

    #[test]
    fn s11_english_text_switches_to_the_english_keyboard() {
        let desktop = Fake {
            selection: Selection::Text("اثممخ".to_owned()),
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::Converted { target: Some(0) });
        assert!(desktop.calls().contains(&"switch 0x4090409".to_owned()));
    }

    #[test]
    fn s13_an_evenly_mixed_result_leaves_the_keyboard_alone() {
        let desktop = Fake {
            selection: Selection::Text("hello اثممخ".to_owned()),
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::Converted { target: None });
        assert_eq!(
            desktop.calls(),
            [
                "read",
                "save",
                "paste اثممخ hello",
                "restore original clipboard"
            ]
        );
    }

    #[test]
    fn s35_with_switching_turned_off_the_keyboard_stays() {
        let desktop = Fake::default();
        assert_eq!(
            convert_selection(&desktop, Some(convert), None),
            Outcome::Converted { target: Some(1) }
        );
        assert_eq!(
            desktop.calls(),
            ["read", "save", "paste مرحبا", "restore original clipboard"]
        );
    }

    #[test]
    fn s22_long_text_and_line_breaks_are_pasted_whole() {
        // The fake conversion reverses these, so they do change.
        for selected in ["ab".repeat(300), "two\r\nlines".to_owned()] {
            let desktop = Fake {
                selection: Selection::Text(selected.clone()),
                ..Fake::default()
            };
            run(&desktop);
            let reversed: String = selected.chars().rev().collect();
            assert_eq!(
                desktop.calls(),
                [
                    "read".to_owned(),
                    "save".to_owned(),
                    format!("paste {reversed}"),
                    "switch 0x4010401".to_owned(),
                    "restore original clipboard".to_owned()
                ]
            );
        }
    }

    #[test]
    fn s20_nothing_selected_sends_nothing() {
        for selection in [Selection::Empty, Selection::Text(String::new())] {
            let desktop = Fake {
                selection,
                ..Fake::default()
            };
            assert_eq!(run(&desktop), Outcome::NothingSelected);
            assert_eq!(desktop.calls(), ["read"]);
        }
    }

    #[test]
    fn s21_without_ui_automation_the_clipboard_is_used_and_put_back() {
        let desktop = Fake {
            selection: Selection::Unknown,
            copied: Some("lvpfh".to_owned()),
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::Converted { target: Some(1) });
        assert_eq!(
            desktop.calls(),
            [
                "read",
                "save",
                "copy",
                "paste مرحبا",
                "switch 0x4010401",
                "restore original clipboard"
            ]
        );
    }

    #[test]
    fn s21_the_clipboard_is_put_back_whatever_the_copy_finds() {
        for (copied, outcome) in [
            (None, Outcome::NothingSelected),
            (Some("same"), Outcome::Unchanged),
        ] {
            let desktop = Fake {
                selection: Selection::Unknown,
                copied: copied.map(str::to_owned),
                ..Fake::default()
            };
            assert_eq!(run(&desktop), outcome);
            assert_eq!(
                desktop.calls(),
                ["read", "save", "copy", "restore original clipboard"]
            );
        }
    }

    #[test]
    fn a_failed_ui_automation_read_sends_nothing_not_even_ctrl_c() {
        let desktop = Fake {
            selection: Selection::Unreadable,
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::Failed);
        assert_eq!(desktop.calls(), ["read"]);
    }

    #[test]
    fn a_clipboard_that_cant_be_opened_is_never_used() {
        for selection in [Selection::Unknown, Selection::Text("lvpfh".to_owned())] {
            let desktop = Fake {
                selection,
                clipboard_opens: false,
                copied: Some("lvpfh".to_owned()),
                ..Fake::default()
            };
            assert_eq!(run(&desktop), Outcome::Failed);
            assert_eq!(
                desktop.calls(),
                ["read", "save"],
                "no copy, paste or restore"
            );
        }
    }

    #[test]
    fn s23_keys_still_held_send_nothing() {
        let desktop = Fake {
            released: false,
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::KeysHeld);
        assert_eq!(desktop.calls(), NOTHING);
    }

    #[test]
    fn s24_an_admin_app_is_left_alone() {
        let desktop = Fake {
            elevated: true,
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::AdminApp);
        assert_eq!(desktop.calls(), NOTHING);
    }

    #[test]
    fn s29_a_terminal_is_left_alone() {
        let desktop = Fake {
            terminal: true,
            selection: Selection::Unknown,
            copied: Some("lvpfh".to_owned()),
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::Terminal);
        assert_eq!(desktop.calls(), NOTHING, "no Ctrl+C, no paste");
    }

    #[test]
    fn unchanged_text_sends_nothing() {
        let desktop = Fake {
            selection: Selection::Text("same".to_owned()),
            ..Fake::default()
        };
        assert_eq!(run(&desktop), Outcome::Unchanged);
        assert_eq!(desktop.calls(), ["read"]);
    }

    #[test]
    fn without_keyboards_nothing_is_read_or_sent() {
        let desktop = Fake {
            selection: Selection::Unknown,
            copied: Some("lvpfh".to_owned()),
            ..Fake::default()
        };
        assert_eq!(
            convert_selection(&desktop, None::<fn(&str) -> Conversion>, None),
            Outcome::NoKeyboards
        );
        assert_eq!(desktop.calls(), NOTHING);
    }

    #[test]
    fn a_refused_paste_is_reported_and_the_clipboard_put_back() {
        for selection in [Selection::Text("lvpfh".to_owned()), Selection::Unknown] {
            let desktop = Fake {
                selection,
                copied: Some("lvpfh".to_owned()),
                writes_succeed: false,
                ..Fake::default()
            };
            assert_eq!(run(&desktop), Outcome::Failed);
            let calls = desktop.calls();
            assert_eq!(
                calls.last().map(String::as_str),
                Some("restore original clipboard")
            );
            assert!(calls.iter().any(|call| call == "paste مرحبا"), "{calls:?}");
            assert!(
                !calls.iter().any(|call| call.starts_with("switch")),
                "no switch without a paste: {calls:?}"
            );
        }
    }

    #[test]
    fn s83_the_clipboard_is_put_back_even_when_the_conversion_panics() {
        let desktop = Fake {
            selection: Selection::Unknown,
            copied: Some("lvpfh".to_owned()),
            ..Fake::default()
        };
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            convert_selection(
                &desktop,
                Some(|_: &str| -> Conversion { panic!("bug") }),
                Some(KEYBOARDS),
            )
        }));
        assert!(result.is_err());
        assert_eq!(
            desktop.calls(),
            ["read", "save", "copy", "restore original clipboard"]
        );
    }
}
