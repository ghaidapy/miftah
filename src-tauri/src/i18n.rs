//! Text for the parts of Miftah drawn by Rust (tray menu, window title). It reads the same locale
//! files as the UI, so every string lives in exactly one place.

use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

use crate::settings::Language;

/// A concrete interface language, after "System" has been resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Ar,
}

/// "System" follows the Windows display language: Arabic for any `ar` locale, otherwise English.
pub fn resolve(setting: Language, system_locale: Option<&str>) -> Lang {
    match setting {
        Language::En => Lang::En,
        Language::Ar => Lang::Ar,
        Language::System => match system_locale {
            Some(locale) if locale.to_ascii_lowercase().starts_with("ar") => Lang::Ar,
            _ => Lang::En,
        },
    }
}

/// The interface language for a setting on this machine.
pub fn current(setting: Language) -> Lang {
    resolve(setting, sys_locale::get_locale().as_deref())
}

fn table(lang: Lang) -> &'static Value {
    static EN: OnceLock<Value> = OnceLock::new();
    static AR: OnceLock<Value> = OnceLock::new();
    let (cell, source) = match lang {
        Lang::En => (&EN, include_str!("../../src/locales/en.json")),
        Lang::Ar => (&AR, include_str!("../../src/locales/ar.json")),
    };
    cell.get_or_init(|| serde_json::from_str(source).unwrap_or(Value::Null))
}

/// Looks up a dotted key such as `tray.open`, falling back to English, then to the key itself.
pub fn text(lang: Lang, key: &str) -> String {
    let lookup = |lang| {
        key.split('.')
            .try_fold(table(lang), |node, part| node.get(part))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    lookup(lang)
        .or_else(|| lookup(Lang::En))
        .unwrap_or_else(|| key.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_languages_ignore_the_system() {
        assert_eq!(resolve(Language::En, Some("ar-SA")), Lang::En);
        assert_eq!(resolve(Language::Ar, Some("en-US")), Lang::Ar);
    }

    #[test]
    fn s52_system_follows_the_windows_display_language() {
        assert_eq!(resolve(Language::System, Some("ar-EG")), Lang::Ar);
        assert_eq!(resolve(Language::System, Some("AR")), Lang::Ar);
        assert_eq!(resolve(Language::System, Some("en-US")), Lang::En);
        assert_eq!(resolve(Language::System, Some("fr-FR")), Lang::En);
        assert_eq!(resolve(Language::System, None), Lang::En);
    }

    #[test]
    fn reads_both_locale_files() {
        assert_eq!(text(Lang::En, "app.name"), "Miftah");
        assert_eq!(text(Lang::Ar, "app.name"), "مفتاح");
    }

    #[test]
    fn unknown_keys_fall_back_to_the_key() {
        assert_eq!(text(Lang::Ar, "no.such.key"), "no.such.key");
    }
}
