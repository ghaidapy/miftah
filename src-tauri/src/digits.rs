//! The digits each keyboard's language writes, for number swapping (FR-7): read once from
//! `data/digits.json`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use miftah_core::digits::Digits;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default)]
struct File {
    systems: BTreeMap<String, String>,
    languages: BTreeMap<String, String>,
    default: String,
}

/// The file with every digit system checked and read.
struct Table {
    systems: BTreeMap<String, [char; 10]>,
    languages: BTreeMap<String, String>,
    default: String,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let file: File =
            serde_json::from_str(include_str!("../../data/digits.json")).unwrap_or_default();
        Table {
            systems: file
                .systems
                .iter()
                .filter_map(|(name, digits)| Some((name.clone(), Digits::system(digits)?)))
                .collect(),
            languages: file.languages,
            default: file.default,
        }
    })
}

/// How a keyboard of `language` (`ar`, `en`) writes numbers; `None` if the data names a system it
/// doesn't list.
pub fn for_language(language: &str) -> Option<Digits> {
    let table = table();
    let name = table.languages.get(language).unwrap_or(&table.default);
    let own = table.systems.get(name)?;
    let known: Vec<[char; 10]> = table.systems.values().copied().collect();
    Some(Digits::new(*own, &known))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s18_arabic_writes_arabic_indic_digits_and_english_western_ones() {
        let arabic = for_language("ar").expect("ar");
        let english = for_language("en").expect("en");
        assert_eq!(arabic.apply("2026"), "٢٠٢٦");
        assert_eq!(english.apply("٢٠٢٦"), "2026");
        assert_eq!(english.apply("۲۰۲۶"), "2026", "Persian digits are read too");
    }

    #[test]
    fn every_system_and_language_in_the_data_file_is_usable() {
        let file: File =
            serde_json::from_str(include_str!("../../data/digits.json")).expect("valid JSON");
        assert_eq!(
            table().systems.len(),
            file.systems.len(),
            "ten distinct digits each"
        );
        for system in file.languages.values().chain([&file.default]) {
            assert!(table().systems.contains_key(system), "{system} is listed");
        }
    }
}
