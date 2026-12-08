//! Everything that talks to Windows. The rest of the app stays portable and unit-testable.

use serde::Serialize;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::desktop::WinDesktop as SystemDesktop;
#[cfg(windows)]
pub use win::{
    HookHandle, current_thread, detect_keymap, installed_layouts, open_language_settings,
    paste_app_in_front, set_start_with_windows, start_hook, starts_with_windows, wait_for_press,
    wake,
};

#[cfg(not(windows))]
mod portable;
#[cfg(not(windows))]
pub use portable::{
    HookHandle, NoDesktop as SystemDesktop, current_thread, detect_keymap, installed_layouts,
    open_language_settings, paste_app_in_front, set_start_with_windows, start_hook,
    starts_with_windows, wait_for_press, wake,
};

/// A keyboard layout installed in Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledLayout {
    /// Stable across restarts: the layout's KLID plus its language, e.g. `00000401:0c01`.
    pub id: String,
    /// The layout's name as Windows lists it, e.g. "Arabic (101)".
    pub name: String,
    /// The language Windows lists the layout under, e.g. "ar-EG". The US keyboard can be listed
    /// under Arabic.
    pub locale: String,
    /// The language the layout itself is made for, from its id: "en-US" for the US keyboard
    /// whatever it's listed under.
    #[serde(skip)]
    pub layout_locale: String,
    /// Windows' handle for the layout. Not stable across restarts, so never stored.
    #[serde(skip)]
    pub hkl: isize,
}

impl InstalledLayout {
    /// The primary language (for example Arabic for both ar-EG and ar-SA).
    pub fn primary_language(&self) -> &str {
        self.locale.split('-').next().unwrap_or_default()
    }
}
