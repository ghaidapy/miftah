//! My words (FR-4.2): the user's own words that Miftah never converts, such as names and
//! abbreviations. A word matches whatever its case and the punctuation around it, so with `API`
//! listed, `api` and `(API),` stay too.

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
        true
    }

    /// Whether a word of the text (a run without spaces) is listed, as it is or without the
    /// punctuation around it.
    pub fn contains(&self, token: &str) -> bool {
        if self.keys.is_empty() {
            return false;
        }
        let trimmed = token.trim_matches(|c: char| !c.is_alphanumeric());
        self.keys.contains(&key(token))
            || (!trimmed.is_empty() && self.keys.contains(&key(trimmed)))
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
