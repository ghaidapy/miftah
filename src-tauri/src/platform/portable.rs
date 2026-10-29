//! Stand-ins for non-Windows builds, so the crate still compiles and its pure logic can be tested
//! anywhere. Miftah itself only runs on Windows.

use miftah_core::keymap::{Keymap, ScanCode};

use super::InstalledLayout;

pub fn installed_layouts() -> Vec<InstalledLayout> {
    Vec::new()
}

pub fn detect_keymap(_hkl: isize, _keys: impl Iterator<Item = ScanCode>) -> Keymap {
    Keymap::new()
}

pub fn open_language_settings() {}
