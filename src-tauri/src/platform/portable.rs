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
    fn paste_text(&self, _text: &str, _switch_to: Option<isize>) -> bool {
        false
    }
    fn restore_clipboard(&self, (): ()) {}
}

pub fn installed_layouts() -> Vec<InstalledLayout> {
    Vec::new()
}

pub fn detect_keymap(_hkl: isize, _keys: impl Iterator<Item = ScanCode>) -> Keymap {
    Keymap::new()
}

pub fn open_language_settings() {}

pub fn starts_with_windows() -> bool {
    false
}

pub fn set_start_with_windows(_on: bool) -> bool {
    false
}

pub fn current_thread() -> u32 {
    0
}

/// No window to answer for, so the worker simply blocks until the next press.
pub fn wait_for_press<T>(presses: &Receiver<T>) -> Option<T> {
    presses.recv().ok()
}

/// No keyboard hook outside Windows.
pub struct HookHandle;

pub fn start_hook(_handler: Box<dyn FnMut(crate::auto::HookEvent) + Send>) -> Option<HookHandle> {
    None
}

pub fn paste_app_in_front() -> bool {
    false
}

impl crate::auto::Screen for NoDesktop {
    fn before_caret(&self, _chars: usize) -> Option<String> {
        None
    }
    fn switch_keyboard(&self, _keyboard: isize, _wait: Duration) -> bool {
        false
    }
    fn windows(&self) -> (isize, isize) {
        (0, 0)
    }
    fn modifiers(&self) -> crate::auto::Modifiers {
        crate::auto::Modifiers::default()
    }
    fn keyboard(&self) -> isize {
        0
    }
    fn menu_open(&self) -> bool {
        false
    }
    fn caps_lock(&self) -> Option<bool> {
        None
    }
    fn password_field(&self) -> Option<bool> {
        None
    }
    fn send(
        &self,
        _erase: usize,
        _keys: &[miftah_core::auto::Key],
        _tail: &[miftah_core::auto::Key],
        _keyboard: isize,
    ) -> bool {
        false
    }
    fn take_clipboard(&self) -> bool {
        false
    }
    fn paste(
        &self,
        _erase: usize,
        _text: &str,
        _keyboard: isize,
        _ready: &dyn Fn() -> bool,
    ) -> crate::auto::Pasted {
        crate::auto::Pasted::NotSent
    }
    fn put_back_clipboard(&self) {}
    fn wait(&self, _duration: Duration) {}
}

pub fn wake(_thread: u32) {}
