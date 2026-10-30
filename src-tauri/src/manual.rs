//! Manual conversion (FR-5.1, flow F3): select text in any app, press the shortcut, and the
//! selection is replaced by its conversion.
//!
//! This module is the flow. The Windows calls behind it live in `platform`, behind [`Desktop`], so
//! every branch is tested here with a fake desktop. Two rules keep it safe: nothing is sent while
//! the shortcut's keys are still down, and text is only typed into a field the app reports as
//! editable. Anywhere else the result is pasted, which does nothing where nothing can be edited,
//! while typed letters could trigger the app's own keyboard shortcuts.

use std::time::Duration;

use miftah_core::convert::Conversion;

/// The shortcut, until FR-6 lets the user record another.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+Space";
/// How long to wait for the shortcut's keys to be let go before giving up (S23).
pub const MODIFIER_WAIT: Duration = Duration::from_millis(1500);
/// Results longer than this (in UTF-16 units, what typing sends) are pasted: one paste is one
/// undo step and quicker than typing (S22).
pub const MAX_TYPED_UNITS: usize = 200;

/// What reading the selection found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// The selected text, and whether it's in a field Miftah may type into.
    Text { text: String, editable: bool },
    /// The app reports that nothing is selected.
    Empty,
    /// The app can't say (it has no UI Automation text support): the clipboard is used instead.
    Unknown,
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
    /// The app runs with higher rights than Miftah, so Windows won't let Miftah read or type (S24).
    AdminApp,
    /// The shortcut's keys were still held after [`MODIFIER_WAIT`]: nothing was sent (S23).
    KeysHeld,
    /// No pair of keyboards to convert between yet.
    NoKeyboards,
    /// Reading or writing failed. Nothing was typed, and a used clipboard was put back.
    Failed,
}

/// The parts of the desktop the flow needs. Implemented with Win32 and UI Automation in
/// `platform`, and by a fake in the tests below.
pub trait Desktop {
    /// The clipboard's contents, kept to be put back after Miftah used the clipboard.
    type Saved;

    /// Waits until Ctrl, Alt, Shift and Win are all up; `false` if they're still down at the end.
    fn wait_for_modifiers(&self, timeout: Duration) -> bool;
    /// Whether the app in front runs with higher rights than Miftah.
    fn target_is_elevated(&self) -> bool;
    fn read_selection(&self) -> Selection;
    /// `None` when the clipboard can't be opened: then Miftah doesn't touch it.
    fn save_clipboard(&self) -> Option<Self::Saved>;
    /// Copies the selection with Ctrl+C and returns it, if the app copied text in time.
    fn copy_selection(&self) -> Option<String>;
    /// Types over the selection; `false` if Windows refused the input.
    fn type_text(&self, text: &str) -> bool;
    /// Pastes over the selection, kept out of clipboard history.
    fn paste_text(&self, text: &str) -> bool;
    /// Puts saved contents back, unless something newer than Miftah's own use is on the clipboard.
    fn restore_clipboard(&self, saved: Self::Saved);
}

/// Whether a result can be typed: short, and without line breaks or tabs, which typing would
/// send as Enter or Tab key presses.
pub fn types_cleanly(text: &str) -> bool {
    text.encode_utf16().count() <= MAX_TYPED_UNITS && !text.chars().any(char::is_control)
}

/// Runs the flow once. `convert` turns the selected text into its conversion, or `None` when no
/// pair of keyboards is chosen.
pub fn convert_selection<D: Desktop>(
    desktop: &D,
    convert: impl FnOnce(&str) -> Option<Conversion>,
) -> Outcome {
    if !desktop.wait_for_modifiers(MODIFIER_WAIT) {
        return Outcome::KeysHeld;
    }
    if desktop.target_is_elevated() {
        return Outcome::AdminApp;
    }
    let mut saved = None;
    let outcome = replace_selection(desktop, convert, &mut saved);
    if let Some(saved) = saved {
        desktop.restore_clipboard(saved);
    }
    outcome
}

/// Reads, converts and writes. Anything saved from the clipboard is left in `saved` for the
/// caller to put back, whatever happens here.
fn replace_selection<D: Desktop>(
    desktop: &D,
    convert: impl FnOnce(&str) -> Option<Conversion>,
    saved: &mut Option<D::Saved>,
) -> Outcome {
    let (text, editable) = match desktop.read_selection() {
        Selection::Text { text, editable } if !text.is_empty() => (text, editable),
        Selection::Text { .. } | Selection::Empty => return Outcome::NothingSelected,
        Selection::Unknown => {
            let Some(clipboard) = desktop.save_clipboard() else {
                return Outcome::Failed;
            };
            *saved = Some(clipboard);
            match desktop.copy_selection() {
                // Nothing says the field is editable, so the result is pasted.
                Some(text) if !text.is_empty() => (text, false),
                _ => return Outcome::NothingSelected,
            }
        }
    };
    let Some(conversion) = convert(&text) else {
        return Outcome::NoKeyboards;
    };
    if conversion.text == text {
        return Outcome::Unchanged;
    }
    let written = if editable && types_cleanly(&conversion.text) {
        desktop.type_text(&conversion.text)
    } else {
        if saved.is_none() {
            let Some(clipboard) = desktop.save_clipboard() else {
                return Outcome::Failed;
            };
            *saved = Some(clipboard);
        }
        desktop.paste_text(&conversion.text)
    };
    if written {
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

    use super::*;

    /// A desktop whose answers are set per test, recording what Miftah did to it.
    #[allow(
        clippy::struct_excessive_bools,
        reason = "each flag is one independent answer the test sets"
    )]
    struct Fake {
        released: bool,
        elevated: bool,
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
                selection: Selection::Text {
                    text: "lvpfh".to_owned(),
                    editable: true,
                },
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

        fn wait_for_modifiers(&self, timeout: Duration) -> bool {
            assert_eq!(timeout, MODIFIER_WAIT);
            self.released
        }
        fn target_is_elevated(&self) -> bool {
            self.elevated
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
        fn type_text(&self, text: &str) -> bool {
            self.log(format!("type {text}"));
            self.writes_succeed
        }
        fn paste_text(&self, text: &str) -> bool {
            self.log(format!("paste {text}"));
            self.writes_succeed
        }
        fn restore_clipboard(&self, saved: &'static str) {
            self.log(format!("restore {saved}"));
        }
    }

    /// Stands in for the real conversion: Arabic for "lvpfh", otherwise the text upside down.
    #[allow(
        clippy::unnecessary_wraps,
        reason = "it stands in for a conversion that can find no keyboards"
    )]
    fn convert(text: &str) -> Option<Conversion> {
        let converted = match text {
            "lvpfh" => "مرحبا".to_owned(),
            "same" => "same".to_owned(),
            other => other.chars().rev().collect(),
        };
        Some(Conversion {
            text: converted,
            target: Some(1),
        })
    }

    fn text(text: &str, editable: bool) -> Selection {
        Selection::Text {
            text: text.to_owned(),
            editable,
        }
    }

    #[test]
    fn s10_a_selection_in_an_editable_field_is_typed_over_without_the_clipboard() {
        let desktop = Fake::default();
        assert_eq!(
            convert_selection(&desktop, convert),
            Outcome::Converted { target: Some(1) }
        );
        assert_eq!(desktop.calls(), ["read", "type مرحبا"]);
    }

    #[test]
    fn a_selection_that_may_not_be_editable_is_pasted_and_the_clipboard_put_back() {
        let desktop = Fake {
            selection: text("lvpfh", false),
            ..Fake::default()
        };
        assert_eq!(
            convert_selection(&desktop, convert),
            Outcome::Converted { target: Some(1) }
        );
        assert_eq!(
            desktop.calls(),
            ["read", "save", "paste مرحبا", "restore original clipboard"]
        );
    }

    #[test]
    fn s22_long_results_and_line_breaks_are_pasted() {
        // The fake conversion reverses these, so they do change.
        for selected in [
            "ab".repeat(MAX_TYPED_UNITS / 2 + 1),
            "two\nlines".to_owned(),
        ] {
            let desktop = Fake {
                selection: text(&selected, true),
                ..Fake::default()
            };
            convert_selection(&desktop, convert);
            let calls = desktop.calls();
            assert_eq!(calls[1], "save");
            assert!(calls[2].starts_with("paste "), "{calls:?}");
            assert_eq!(calls[3], "restore original clipboard");
        }
    }

    #[test]
    fn types_cleanly_counts_utf16_units_and_rejects_control_characters() {
        assert!(types_cleanly(&"م".repeat(MAX_TYPED_UNITS)));
        assert!(!types_cleanly(&"😀".repeat(MAX_TYPED_UNITS / 2 + 1)));
        assert!(!types_cleanly("tab\there"));
        assert!(!types_cleanly("line\r\n"));
    }

    #[test]
    fn s20_nothing_selected_sends_nothing() {
        for selection in [Selection::Empty, text("", true)] {
            let desktop = Fake {
                selection,
                ..Fake::default()
            };
            assert_eq!(
                convert_selection(&desktop, convert),
                Outcome::NothingSelected
            );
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
        assert_eq!(
            convert_selection(&desktop, convert),
            Outcome::Converted { target: Some(1) }
        );
        assert_eq!(
            desktop.calls(),
            [
                "read",
                "save",
                "copy",
                "paste مرحبا",
                "restore original clipboard"
            ]
        );
    }

    #[test]
    fn s21_when_the_copy_finds_nothing_the_clipboard_is_still_put_back() {
        let desktop = Fake {
            selection: Selection::Unknown,
            copied: None,
            ..Fake::default()
        };
        assert_eq!(
            convert_selection(&desktop, convert),
            Outcome::NothingSelected
        );
        assert_eq!(
            desktop.calls(),
            ["read", "save", "copy", "restore original clipboard"]
        );
    }

    #[test]
    fn a_clipboard_that_cant_be_opened_is_never_used() {
        for selection in [Selection::Unknown, text("lvpfh", false)] {
            let desktop = Fake {
                selection,
                clipboard_opens: false,
                copied: Some("lvpfh".to_owned()),
                ..Fake::default()
            };
            assert_eq!(convert_selection(&desktop, convert), Outcome::Failed);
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
        assert_eq!(convert_selection(&desktop, convert), Outcome::KeysHeld);
        assert_eq!(desktop.calls(), Vec::<String>::new());
    }

    #[test]
    fn s24_an_admin_app_is_left_alone() {
        let desktop = Fake {
            elevated: true,
            ..Fake::default()
        };
        assert_eq!(convert_selection(&desktop, convert), Outcome::AdminApp);
        assert_eq!(desktop.calls(), Vec::<String>::new());
    }

    #[test]
    fn unchanged_text_sends_nothing() {
        let desktop = Fake {
            selection: text("same", true),
            ..Fake::default()
        };
        assert_eq!(convert_selection(&desktop, convert), Outcome::Unchanged);
        assert_eq!(desktop.calls(), ["read"]);
    }

    #[test]
    fn without_keyboards_nothing_is_sent() {
        let desktop = Fake {
            selection: Selection::Unknown,
            copied: Some("lvpfh".to_owned()),
            ..Fake::default()
        };
        assert_eq!(convert_selection(&desktop, |_| None), Outcome::NoKeyboards);
        assert_eq!(
            desktop.calls(),
            ["read", "save", "copy", "restore original clipboard"]
        );
    }

    #[test]
    fn a_refused_write_is_reported_and_the_clipboard_put_back() {
        let desktop = Fake {
            selection: text("lvpfh", false),
            writes_succeed: false,
            ..Fake::default()
        };
        assert_eq!(convert_selection(&desktop, convert), Outcome::Failed);
        assert_eq!(
            desktop.calls(),
            ["read", "save", "paste مرحبا", "restore original clipboard"]
        );
    }
}
