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

/// How a keyboard made for `locale` (`ar-SA`, `ku-Arab-IQ`) writes numbers. The most specific
/// entry in the data wins: `ku-Arab` (Central Kurdish, Arabic script) before `ku`. `None` if the
/// data names a system it doesn't list.
pub fn for_locale(locale: &str) -> Option<Digits> {
    let table = table();
    let mut tag = locale;
    let name = loop {
        if let Some(name) = table.languages.get(tag) {
            break name;
        }
        match tag.rfind('-') {
            Some(end) => tag = &tag[..end],
            None => break &table.default,
        }
    };
    let own = table.systems.get(name)?;
    let known: Vec<[char; 10]> = table.systems.values().copied().collect();
    Some(Digits::new(*own, &known))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s18_arabic_writes_arabic_indic_digits_and_english_western_ones() {
        let arabic = for_locale("ar-SA").expect("ar");
        let english = for_locale("en-US").expect("en");
        assert_eq!(arabic.apply("2026"), "٢٠٢٦");
        assert_eq!(english.apply("٢٠٢٦"), "2026");
        assert_eq!(english.apply("۲۰۲۶"), "2026", "Persian digits are read too");
    }

    #[test]
    fn the_most_specific_language_tag_wins() {
        let digits = |locale: &str| for_locale(locale).expect(locale).apply("12");
        assert_eq!(digits("ku-Arab-IQ"), "١٢", "Central Kurdish, Arabic script");
        assert_eq!(digits("ku-Latn-TR"), "12", "Kurmanji, Latin script");
        assert_eq!(digits("fa-AF"), "۱۲", "Dari");
        assert_eq!(digits("fa-IR"), "۱۲");
        assert_eq!(digits("fr-FR"), "12", "not listed: the default");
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
