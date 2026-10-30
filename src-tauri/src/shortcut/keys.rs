//! The rules for the conversion shortcut (FR-6, F6): how Home writes it and settings store it, and
//! which combinations Miftah accepts. Pure, so every rule is tested here.

use std::str::FromStr;
use std::sync::OnceLock;

use serde::Deserialize;
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

/// The shortcut Miftah starts with, and the one Reset brings back.
pub const DEFAULT: &str = "Ctrl+Alt+Space";

/// The modifiers in the order Home shows them, with their names there.
const MODIFIERS: [(Modifiers, &str); 4] = [
    (Modifiers::CONTROL, "Ctrl"),
    (Modifiers::ALT, "Alt"),
    (Modifiers::SHIFT, "Shift"),
    (Modifiers::SUPER, "Win"),
];

/// Keys the shortcut library registers as other keys: Numpad = as E, Numpad Enter as Enter, and
/// Media Pause as Pause.
const MISREAD_KEYS: [Code; 3] = [Code::NumpadEqual, Code::NumpadEnter, Code::MediaPause];

/// Why a shortcut was refused. Sent to the UI as a code it translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutError {
    /// Not one key plus modifiers, or a key Windows shortcuts can't use.
    UnknownKey,
    /// No Ctrl, Alt or Win (S32).
    NeedsModifier,
    /// A shortcut Miftah sends itself to copy and paste.
    UsedByMiftah,
    /// A shortcut Windows needs.
    UsedByWindows,
    /// A shortcut apps use everywhere, such as undo or save.
    UsedByApps,
    /// Windows or another app already holds it (S31).
    Taken,
    /// It couldn't be saved for next time, so the old one was kept.
    SaveFailed,
}

impl ShortcutError {
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownKey => "unknownKey",
            Self::NeedsModifier => "needsModifier",
            Self::UsedByMiftah => "usedByMiftah",
            Self::UsedByWindows => "usedByWindows",
            Self::UsedByApps => "usedByApps",
            Self::Taken => "taken",
            Self::SaveFailed => "saveFailed",
        }
    }
}

/// Reads a shortcut written as Home shows it: modifiers and one key, joined by `+`
/// (`Ctrl+Shift+K`). Names ignore case and modifiers may come in any order.
pub fn parse(text: &str) -> Result<Shortcut, ShortcutError> {
    let mut mods = Modifiers::empty();
    let mut key = None;
    for token in text.split('+').map(str::trim) {
        if let Some((modifier, _)) = MODIFIERS
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(token))
        {
            mods |= *modifier;
        } else if key.is_none() && !token.is_empty() {
            // One token on its own is read as a key name (K, 1, Space, F5, ArrowUp).
            let code = Shortcut::from_str(token)
                .map_err(|_| ShortcutError::UnknownKey)?
                .key;
            if MISREAD_KEYS.contains(&code) {
                return Err(ShortcutError::UnknownKey);
            }
            key = Some(code);
        } else {
            return Err(ShortcutError::UnknownKey);
        }
    }
    Ok(Shortcut::new(
        Some(mods),
        key.ok_or(ShortcutError::UnknownKey)?,
    ))
}

/// How Home shows and settings store a shortcut: Ctrl, Alt, Shift and Win in that order, then
/// the key (`Ctrl+Alt+Space`, `Ctrl+Shift+K`).
pub fn text(shortcut: &Shortcut) -> String {
    let mut parts: Vec<String> = MODIFIERS
        .iter()
        .filter(|(modifier, _)| shortcut.mods.contains(*modifier))
        .map(|(_, name)| (*name).to_owned())
        .collect();
    parts.push(key_name(shortcut.key));
    parts.join("+")
}

/// A key's name: K for `KeyK` and 1 for `Digit1`; other keys keep theirs (Space, F5, `ArrowUp`).
fn key_name(key: Code) -> String {
    let name = key.to_string();
    ["Key", "Digit"]
        .iter()
        .find_map(|prefix| {
            name.strip_prefix(prefix)
                .filter(|rest| rest.len() == 1)
                .map(str::to_owned)
        })
        .unwrap_or(name)
}

/// Checks a shortcut against Miftah's rules (S32) and returns it ready to register. It needs Ctrl,
/// Alt or Win: with Shift alone it would take a capital letter or a symbol from every app. It
/// can't be one Miftah sends itself, one Windows needs, or one apps use everywhere
/// (`data/reserved-shortcuts.json`).
pub fn check(text: &str) -> Result<Shortcut, ShortcutError> {
    let shortcut = parse(text)?;
    // With Ctrl, the Pause key reaches Windows as Break, so the shortcut would never fire.
    if shortcut.key == Code::Pause && shortcut.mods.contains(Modifiers::CONTROL) {
        return Err(ShortcutError::UnknownKey);
    }
    if !shortcut
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER)
    {
        return Err(ShortcutError::NeedsModifier);
    }
    let reserved = reserved();
    if reserved.miftah.iter().any(|taken| same(taken, &shortcut)) {
        return Err(ShortcutError::UsedByMiftah);
    }
    if reserved.windows.iter().any(|taken| same(taken, &shortcut)) {
        return Err(ShortcutError::UsedByWindows);
    }
    if reserved.apps.iter().any(|taken| same(taken, &shortcut)) {
        return Err(ShortcutError::UsedByApps);
    }
    Ok(shortcut)
}

/// Whether two shortcuts are the same keys.
pub fn same(a: &Shortcut, b: &Shortcut) -> bool {
    a.mods == b.mods && a.key == b.key
}

/// The shortcuts in `data/reserved-shortcuts.json`, read once.
#[derive(Default)]
struct Reserved {
    miftah: Vec<Shortcut>,
    windows: Vec<Shortcut>,
    apps: Vec<Shortcut>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ReservedFile {
    miftah: Vec<String>,
    windows: Vec<String>,
    apps: Vec<String>,
}

fn reserved() -> &'static Reserved {
    static RESERVED: OnceLock<Reserved> = OnceLock::new();
    RESERVED.get_or_init(|| {
        let file: ReservedFile =
            serde_json::from_str(include_str!("../../../data/reserved-shortcuts.json"))
                .unwrap_or_default();
        let read = |list: Vec<String>| list.iter().filter_map(|text| parse(text).ok()).collect();
        Reserved {
            miftah: read(file.miftah),
            windows: read(file.windows),
            apps: read(file.apps),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s30_shortcuts_are_written_the_standard_way() {
        for (written, standard) in [
            ("Ctrl+Alt+Space", "Ctrl+Alt+Space"),
            ("alt+ctrl+space", "Ctrl+Alt+Space"),
            ("Shift+Ctrl+KeyK", "Ctrl+Shift+K"),
            ("Win+Shift+Digit1", "Shift+Win+1"),
            ("Ctrl+F5", "Ctrl+F5"),
            ("Ctrl+Alt+ArrowUp", "Ctrl+Alt+ArrowUp"),
        ] {
            let shortcut = parse(written).expect(written);
            assert_eq!(text(&shortcut), standard);
            assert!(same(&parse(standard).expect(standard), &shortcut));
        }
    }

    #[test]
    fn the_default_shortcut_follows_the_rules() {
        let shortcut = check(DEFAULT).expect("default");
        assert_eq!(text(&shortcut), DEFAULT);
    }

    #[test]
    fn s32_a_shortcut_needs_ctrl_alt_or_win() {
        for keys in ["K", "Shift+K", "Shift+F5", "Space"] {
            assert_eq!(
                check(keys).err(),
                Some(ShortcutError::NeedsModifier),
                "{keys}"
            );
        }
        for keys in ["Ctrl+K", "Alt+Shift+K", "Win+Shift+K", "Ctrl+Alt+Space"] {
            assert!(check(keys).is_ok(), "{keys}");
        }
    }

    #[test]
    fn s36_keys_miftah_sends_or_windows_needs_are_refused() {
        assert_eq!(check("Ctrl+V").err(), Some(ShortcutError::UsedByMiftah));
        assert_eq!(check("Ctrl+C").err(), Some(ShortcutError::UsedByMiftah));
        assert_eq!(check("Alt+F4").err(), Some(ShortcutError::UsedByWindows));
        assert_eq!(check("Alt+Tab").err(), Some(ShortcutError::UsedByWindows));
        assert_eq!(check("Ctrl+Z").err(), Some(ShortcutError::UsedByApps));
        assert_eq!(check("Ctrl+Tab").err(), Some(ShortcutError::UsedByApps));
        // Only the exact keys: Windows matches a shortcut's modifiers exactly.
        assert!(check("Ctrl+Shift+V").is_ok());
        assert_eq!(check("Ctrl+Pause").err(), Some(ShortcutError::UnknownKey));
        assert!(check("Alt+Pause").is_ok());
    }

    #[test]
    fn every_reserved_shortcut_in_the_data_file_is_read() {
        let file: ReservedFile =
            serde_json::from_str(include_str!("../../../data/reserved-shortcuts.json"))
                .expect("valid JSON");
        assert_eq!(reserved().miftah.len(), file.miftah.len());
        assert_eq!(reserved().windows.len(), file.windows.len());
        assert_eq!(reserved().apps.len(), file.apps.len());
        assert!(!file.miftah.is_empty() && !file.windows.is_empty() && !file.apps.is_empty());
    }

    #[test]
    fn malformed_shortcuts_are_refused() {
        for keys in [
            "",
            "Ctrl+",
            "Ctrl+Alt",
            "Ctrl+K+L",
            "Ctrl+NoSuchKey",
            "Ctrl++K",
            "Ctrl+NumpadEqual",
            "Ctrl+NumpadEnter",
            "Ctrl+MediaPause",
        ] {
            assert_eq!(
                parse(keys).err(),
                Some(ShortcutError::UnknownKey),
                "{keys:?}"
            );
        }
    }
}
