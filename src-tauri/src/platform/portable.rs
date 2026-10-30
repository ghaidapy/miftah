//! Stand-ins for non-Windows builds, so the crate still compiles and its pure logic can be tested
//! anywhere. Miftah itself only runs on Windows.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use miftah_core::keymap::{Keymap, ScanCode};

use super::InstalledLayout;
use crate::manual::{Desktop, Selection};

/// A desktop that can't read or write anything: manual conversion does nothing.
pub struct NoDesktop;

impl NoDesktop {
    pub fn new() -> Self {
        Self
    }
}

impl Desktop for NoDesktop {
    type Saved = ();

    fn wait_for_keys(&self, _timeout: Duration) -> bool {
        true
    }
    fn target_is_elevated(&self) -> bool {
        false
    }
    fn target_is_terminal(&self) -> bool {
        false
    }
    fn read_selection(&self) -> Selection {
        Selection::Empty
    }
    fn save_clipboard(&self) -> Option<()> {
        None
    }
    fn copy_selection(&self) -> Option<String> {
        None
    }
    fn paste_text(&self, _text: &str) -> bool {
        false
    }
    fn restore_clipboard(&self, (): ()) {}
    fn switch_keyboard(&self, _layout: isize) {}
}

pub fn installed_layouts() -> Vec<InstalledLayout> {
    Vec::new()
}

pub fn detect_keymap(_hkl: isize, _keys: impl Iterator<Item = ScanCode>) -> Keymap {
    Keymap::new()
}

pub fn open_language_settings() {}

pub fn current_thread() -> u32 {
    0
}

/// No window to answer for, so the worker simply blocks until the next press.
pub fn wait_for_press(presses: &Receiver<()>) -> Option<()> {
    presses.recv().ok()
}

pub fn wake(_thread: u32) {}
