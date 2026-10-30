//! My words (FR-4.2): the user's own words that Miftah never converts, such as names and
//! abbreviations. A word matches whatever its case and the punctuation around it, so with `API`
//! listed, `api` and `(API),` stay too. Case is compared in Unicode lower case, which suits
//! English and Arabic; it isn't full case folding (`STRASSE` doesn't match `straße`).

use std::collections::HashSet;
use std::fmt;

/// The longest word, in characters. A word is one token: it has no spaces.
pub const MAX_WORD_CHARS: usize = 40;
/// How many words the list holds.
pub const MAX_WORDS: usize = 1000;

/// Why a word can't be added. The codes are what the interface shows a message for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MyWordsError {
    Empty,
    HasSpace,
    TooLong,
    Full,
}

impl fmt::Display for MyWordsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "emptyWord",
            Self::HasSpace => "wordHasSpace",
            Self::TooLong => "wordTooLong",
            Self::Full => "listFull",
        })
    }
}

impl std::error::Error for MyWordsError {}

/// The list, in the order the words were added, with a lookup that ignores case.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MyWords {
    words: Vec<String>,
    keys: HashSet<String>,
    /// The longest key, in characters (lower case can be longer than the word: İ becomes i̇).
    longest: usize,
}

impl MyWords {
    /// A list from stored words. Invalid entries and repeats (a hand-edited file) are dropped.
    pub fn new(words: impl IntoIterator<Item = String>) -> Self {
        let mut list = Self::default();
        for word in words {
            let _ = list.add(&word);
        }
        list
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// Adds a word, trimmed of surrounding spaces. Returns whether it was new; a word already
    /// listed in any case is left as it is.
    ///
    /// # Errors
    ///
    /// When the word is empty, has a space inside, is too long, or the list is full.
    pub fn add(&mut self, word: &str) -> Result<bool, MyWordsError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(MyWordsError::Empty);
        }
        if word.chars().any(char::is_whitespace) {
            return Err(MyWordsError::HasSpace);
        }
        if word.chars().count() > MAX_WORD_CHARS {
            return Err(MyWordsError::TooLong);
        }
        let key = key(word);
        if self.keys.contains(&key) {
            return Ok(false);
        }
        if self.words.len() >= MAX_WORDS {
            return Err(MyWordsError::Full);
        }
        self.longest = self.longest.max(key.chars().count());
        self.keys.insert(key);
        self.words.push(word.to_owned());
        Ok(true)
    }

    /// Removes a word, matched in any case. Returns whether it was listed.
    pub fn remove(&mut self, word: &str) -> bool {
        let key = key(word.trim());
        if !self.keys.remove(&key) {
            return false;
        }
        self.words.retain(|listed| self::key(listed) != key);
        self.longest = self
            .keys
            .iter()
            .map(|key| key.chars().count())
            .max()
            .unwrap_or(0);
        true
    }

    /// Whether a word of the text (a run without spaces) is listed, with any of the punctuation
    /// around it trimmed: with `C++` listed, `(C++),` matches by trimming `(` and `),` but not the
    /// word's own `++`.
    ///
    /// Punctuation here means anything that isn't a letter or a digit. Some of it types letters
    /// on the other keyboard (`,` is و on Arabic 101), so a listed `i` also keeps the `i,` of
    /// Arabic typed in English; a rare cost of keeping `API,` in sentences.
    pub fn contains(&self, token: &str) -> bool {
        if self.keys.is_empty() {
            return false;
        }
        let lower = key(token);
        let core_start = lower
            .find(|c: char| c.is_alphanumeric())
            .unwrap_or(lower.len());
        let core_end = lower
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_alphanumeric())
            .map_or(core_start, |(index, c)| index + c.len_utf8());
        // No listed word is longer than `longest`, which bounds the work for long tokens: only
        // that many trim points are tried on each side.
        if lower[core_start..core_end].chars().count() > self.longest {
            return false;
        }
        let leading: Vec<usize> = lower[..core_start]
            .char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(core_start))
            .collect();
        let trailing: Vec<usize> = lower[core_end..]
            .char_indices()
            .map(|(index, _)| core_end + index)
            .chain(std::iter::once(lower.len()))
            .collect();
        let starts = &leading[leading.len().saturating_sub(self.longest + 1)..];
        let ends = &trailing[..trailing.len().min(self.longest + 1)];
        starts.iter().any(|&start| {
            ends.iter()
                .any(|&end| start < end && self.keys.contains(&lower[start..end]))
        })
    }
}

fn key(word: &str) -> String {
    word.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(words: &[&str]) -> MyWords {
        MyWords::new(words.iter().map(|&word| word.to_owned()))
    }

    #[test]
    fn words_match_in_any_case_and_with_punctuation_around() {
        let words = list(&["API", "Miftah", "C++"]);
        for token in ["API", "api", "(API),", "Miftah's", "C++", "c++"] {
            let expected = token != "Miftah's";
            assert_eq!(words.contains(token), expected, "{token}");
        }
        assert!(!words.contains("APIs"));
        assert!(!words.contains("lvpfh"));
        assert!(!MyWords::default().contains("API"));
    }

    #[test]
    fn s27_a_word_with_its_own_punctuation_matches_with_more_around_it() {
        let words = list(&["C++", ".NET", "e.g.", "C#"]);
        for token in [
            "C++", "C++,", "(C++)", "(c++).", ".NET", ".NET,", "(.net)", "e.g.,", "(e.g.", "C#,",
        ] {
            assert!(words.contains(token), "{token}");
        }
        assert!(!words.contains("C"), "the word's own ++ is part of it");
        assert!(!words.contains("NET"));
        assert!(!words.contains("C+"));
    }

    #[test]
    fn a_word_longer_in_lower_case_still_matches_itself() {
        // İ lower-cases to two characters, so this 40-character word has a 41-character key.
        let word = format!("İ{}", "x".repeat(MAX_WORD_CHARS - 1));
        let mut words = list(&[word.as_str()]);
        assert!(words.contains(&word));
        assert!(words.contains(&format!("({word}),")));
        assert!(words.remove(&word));
        assert!(!words.contains(&word));
    }

    #[test]
    fn long_tokens_are_checked_quickly() {
        let words = list(&["API"]);
        let punctuation = format!("{}API{}", "(".repeat(10_000), ")".repeat(10_000));
        assert!(
            words.contains(&punctuation),
            "the word inside is still found"
        );
        assert!(!words.contains(&"a".repeat(10_000)));
        assert!(!words.contains(&"(".repeat(20_000)));
    }

    #[test]
    fn arabic_words_match_too() {
        let words = list(&["مفتاح"]);
        assert!(words.contains("مفتاح،"));
        assert!(!words.contains("مفتاحي"));
    }

    #[test]
    fn adding_trims_keeps_order_and_ignores_repeats() {
        let mut words = MyWords::default();
        assert_eq!(words.add("  API "), Ok(true));
        assert_eq!(words.add("Miftah"), Ok(true));
        assert_eq!(
            words.add("api"),
            Ok(false),
            "already listed in another case"
        );
        assert_eq!(words.words(), ["API", "Miftah"]);
    }

    #[test]
    fn a_word_must_be_one_short_token() {
        let mut words = MyWords::default();
        assert_eq!(words.add("   "), Err(MyWordsError::Empty));
        assert_eq!(words.add("two words"), Err(MyWordsError::HasSpace));
        assert_eq!(
            words.add(&"x".repeat(MAX_WORD_CHARS + 1)),
            Err(MyWordsError::TooLong)
        );
        assert_eq!(words.add(&"x".repeat(MAX_WORD_CHARS)), Ok(true));
        assert_eq!(MyWordsError::HasSpace.to_string(), "wordHasSpace");
    }

    #[test]
    fn the_list_has_a_limit() {
        let mut words = MyWords::new((0..MAX_WORDS).map(|n| format!("w{n}")));
        assert_eq!(words.words().len(), MAX_WORDS);
        assert_eq!(words.add("one-more"), Err(MyWordsError::Full));
        assert_eq!(words.add("w5"), Ok(false), "a listed word is still fine");
    }

    #[test]
    fn removing_matches_any_case() {
        let mut words = list(&["API", "Miftah"]);
        assert!(words.remove("api"));
        assert!(!words.remove("api"));
        assert_eq!(words.words(), ["Miftah"]);
        assert!(!words.contains("API"));
    }

    #[test]
    fn stored_lists_drop_invalid_entries_and_repeats() {
        let words = list(&["API", "", "two words", "api", "Miftah"]);
        assert_eq!(words.words(), ["API", "Miftah"]);
    }
}
