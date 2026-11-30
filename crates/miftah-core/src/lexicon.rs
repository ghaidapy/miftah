//! Word packs (FR-4): which words are real and how common they are, so conversion can keep the
//! reading of an ambiguous word that is a real word (`ىهلاف` becomes `night`, not `nibt`).
//!
//! A pack is data. Its manifest says how words are normalized (case, characters to drop or
//! replace) and which letters they're made of; its word file is a finite-state map from each
//! normalized word to its frequency rank, 0 being the most common. [`build`] makes that map from a
//! frequency list and [`WordList`] looks words up in it, both with the same normalization, so
//! `Night,` finds `night` and `حسناً` finds `حسنا`.
//!
//! A text is split into runs of the pack's letters; punctuation, digits and symbols separate
//! runs. It's a known word when every run is (`night's` is `night` and `s`, as the frequency
//! lists split contractions), ranked as its rarest run. A letter of another script makes it
//! unknown.
//!
//! A run the list doesn't hold may still be a word made of a common one and the pieces the
//! language attaches to it ([`Pieces`]): Arabic writes `حلالك` for `حلال` + `ك`. It ranks just
//! past every listed word (ADR 0011).

use std::collections::BTreeMap;
use std::fmt;

use fst::{Map, MapBuilder};
use serde::{Deserialize, Serialize};

use crate::convert::Lexicon;

/// A pack's description, from its `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// Also the name of the pack's folder, for example `en`.
    pub id: String,
    /// The language it covers (`en`, `ar`). A keyboard uses the pack whose letters it types the
    /// most ([`Normalization::count_letters`]), not the pack of the language Windows lists it under.
    pub language: String,
    /// The pack's name in each interface language.
    pub name: BTreeMap<String, String>,
    pub normalization: Normalization,
    pub source: Source,
}

/// Where a pack's words come from. Shown in the Words tab: the data's license asks for credit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub name: String,
    pub author: String,
    pub url: String,
    pub license: String,
}

/// How words are compared, applied alike when a pack is built and when it's looked up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Normalization {
    /// Compare in lower case.
    pub lowercase: bool,
    /// Characters dropped wherever they appear, such as Arabic diacritics and tatweel.
    pub remove: Vec<Chars>,
    /// Characters replaced by another, such as أ, إ and آ by ا.
    pub replace: BTreeMap<char, char>,
    /// The letters words are made of, after the steps above.
    pub letters: Vec<Chars>,
    /// What a word may carry attached around a known word.
    pub pieces: Pieces,
}

/// The pieces a language attaches to a word, written as they're typed: Arabic's `و`, `ب` and
/// `ال` before it, `ك`, `ها` and `هم` after it. None for a language that writes them apart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pieces {
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// The fewest letters the known word between them may have.
    pub shortest: usize,
    /// How far down the list the known word between them may rank, so a rare word can't make a
    /// typo read as a word. 0 for anywhere.
    pub within: u64,
    /// A last letter that changes when a piece follows it, and what it is on its own: `ت` is `ة`
    /// in `مدرستك`, from `مدرسة`.
    pub changes: BTreeMap<char, char>,
}

/// One character or an inclusive range of them, written `"x"` or `"a-z"` in a manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Chars {
    first: char,
    last: char,
}

impl Chars {
    fn contains(self, c: char) -> bool {
        (self.first..=self.last).contains(&c)
    }
}

impl TryFrom<String> for Chars {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        match text.chars().collect::<Vec<_>>()[..] {
            [c] => Ok(Self { first: c, last: c }),
            [first, '-', last] if first <= last => Ok(Self { first, last }),
            _ => Err(format!(
                "expected a character or a range such as a-z, found {text:?}"
            )),
        }
    }
}

impl Normalization {
    /// The form a text is stored and looked up in.
    pub fn apply(&self, text: &str) -> String {
        let mut normalized = String::with_capacity(text.len());
        for c in text.chars() {
            if self.remove.iter().any(|set| set.contains(c)) {
                continue;
            }
            if self.lowercase {
                normalized.extend(c.to_lowercase().map(|lower| self.replaced(lower)));
            } else {
                normalized.push(self.replaced(c));
            }
        }
        normalized
    }

    /// How many of a text's characters are the pack's letters once normalized. Summed over what a
    /// keyboard's keys type, it picks the keyboard's pack by what it types, whatever language
    /// Windows lists it under.
    pub fn count_letters(&self, text: &str) -> usize {
        self.apply(text)
            .chars()
            .filter(|&c| self.is_letter(c))
            .count()
    }

    fn replaced(&self, c: char) -> char {
        self.replace.get(&c).copied().unwrap_or(c)
    }

    fn is_letter(&self, c: char) -> bool {
        self.letters.iter().any(|set| set.contains(c))
    }

    /// The runs of letters in a normalized text, or `None` when it has a letter that isn't one of
    /// the pack's (another script's).
    fn runs<'t>(&self, normalized: &'t str) -> Option<Vec<&'t str>> {
        let mut runs = Vec::new();
        let mut start = None;
        for (index, c) in normalized.char_indices() {
            if self.is_letter(c) {
                start.get_or_insert(index);
                continue;
            }
            if c.is_alphabetic() {
                return None;
            }
            if let Some(begin) = start.take() {
                runs.push(&normalized[begin..index]);
            }
        }
        if let Some(begin) = start {
            runs.push(&normalized[begin..]);
        }
        Some(runs)
    }
}

/// A word file that failed its check: cut short, altered or not a word file at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Damaged;

impl fmt::Display for Damaged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the word file is damaged")
    }
}

impl std::error::Error for Damaged {}

/// A pack's words, ready for lookups. `D` holds the word file's bytes; the app memory-maps it.
pub struct WordList<D> {
    normalization: Normalization,
    map: Map<D>,
    /// The pack's pieces, normalized as lookups are.
    pieces: Pieces,
}

impl<D: AsRef<[u8]>> WordList<D> {
    /// Opens a word file. Its checksum is verified here, so a damaged file is refused at once
    /// instead of giving wrong answers later.
    ///
    /// # Errors
    ///
    /// [`Damaged`] when the bytes aren't an intact word file.
    pub fn new(normalization: Normalization, bytes: D) -> Result<Self, Damaged> {
        let map = Map::new(bytes).map_err(|_| Damaged)?;
        map.as_fst().verify().map_err(|_| Damaged)?;
        let given = &normalization.pieces;
        let normalize = |pieces: &[String]| {
            let mut normalized: Vec<String> = pieces
                .iter()
                .map(|piece| normalization.apply(piece))
                .collect();
            // The longest first. Every pair is tried, so the order only changes how soon a match
            // is found.
            normalized.sort_by_key(|piece| std::cmp::Reverse(piece.chars().count()));
            normalized
        };
        let one = |c: char| normalization.apply(&c.to_string()).chars().next();
        let pieces = Pieces {
            before: normalize(&given.before),
            after: normalize(&given.after),
            shortest: given.shortest,
            within: given.within,
            changes: given
                .changes
                .iter()
                .filter_map(|(&from, &to)| Some((one(from)?, one(to)?)))
                .collect(),
        };
        Ok(Self {
            normalization,
            map,
            pieces,
        })
    }

    /// How many words the pack knows.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

impl<D: AsRef<[u8]>> WordList<D> {
    /// A run's rank: from the list, or just past every listed word when it's a known word with
    /// pieces attached.
    fn run_rank(&self, run: &str) -> Option<u64> {
        self.map.get(run).or_else(|| {
            self.has_pieces_around_a_word(run)
                .then(|| self.map.len() as u64)
        })
    }

    /// Whether `run` is pieces before, a known word of [`Pieces::shortest`] letters or more
    /// that ranks [`Pieces::within`], and pieces after, with at least one piece. Up to a few
    /// lookups for each pair of pieces the run starts and ends with.
    fn has_pieces_around_a_word(&self, run: &str) -> bool {
        let pieces = &self.pieces;
        let known = |word: &str| {
            self.map
                .get(word)
                .is_some_and(|rank| pieces.within == 0 || rank < pieces.within)
        };
        let before = std::iter::once("").chain(pieces.before.iter().map(String::as_str));
        before
            .filter_map(|piece| run.strip_prefix(piece).map(|rest| (piece, rest)))
            .any(|(first, rest)| {
                let after = std::iter::once("").chain(pieces.after.iter().map(String::as_str));
                after.into_iter().any(|last| {
                    if first.is_empty() && last.is_empty() {
                        return false;
                    }
                    let Some(word) = rest.strip_suffix(last) else {
                        return false;
                    };
                    if word.chars().count() < pieces.shortest.max(1) {
                        return false;
                    }
                    if known(word) {
                        return true;
                    }
                    // The word's last letter may change before a piece: مدرست is مدرسة.
                    let changed = word.chars().last().and_then(|end| {
                        let own = pieces.changes.get(&end)?;
                        Some(format!("{}{own}", &word[..word.len() - end.len_utf8()]))
                    });
                    !last.is_empty() && changed.is_some_and(|word| known(&word))
                })
            })
    }
}

impl<D: AsRef<[u8]>> Lexicon for WordList<D> {
    fn rank(&self, text: &str) -> Option<u32> {
        let normalized = self.normalization.apply(text);
        let mut rarest = None;
        for run in self.normalization.runs(&normalized)? {
            rarest = rarest.max(Some(self.run_rank(run)?));
        }
        rarest.and_then(|rank| u32::try_from(rank).ok())
    }
}

/// Builds a word file from a frequency list, most common word first. Each word is normalized and
/// split into runs like a lookup, and a run keeps the rank of its first appearance; words with a
/// letter of another script are skipped. At most `limit` words are kept.
///
/// # Errors
///
/// Only if the finite-state map can't be written, which doesn't happen in memory.
pub fn build<'w>(
    normalization: &Normalization,
    words: impl IntoIterator<Item = &'w str>,
    limit: usize,
) -> Result<Vec<u8>, fst::Error> {
    let mut ranks = BTreeMap::new();
    'words: for word in words {
        let normalized = normalization.apply(word);
        let Some(runs) = normalization.runs(&normalized) else {
            continue;
        };
        for run in runs {
            if ranks.len() == limit {
                break 'words;
            }
            let next = u64::try_from(ranks.len()).unwrap_or(u64::MAX);
            ranks.entry(run.to_owned()).or_insert(next);
        }
    }
    let mut builder = MapBuilder::memory();
    for (word, rank) in ranks {
        builder.insert(word, rank)?;
    }
    builder.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &str) -> Manifest {
        serde_json::from_str(json).expect("manifest parses")
    }

    fn english() -> Manifest {
        manifest(include_str!("../../../packs/en/manifest.json"))
    }

    fn arabic() -> Manifest {
        manifest(include_str!("../../../packs/ar/manifest.json"))
    }

    fn words(normalization: &Normalization, list: &[&str]) -> WordList<Vec<u8>> {
        let bytes = build(normalization, list.iter().copied(), usize::MAX).expect("build");
        WordList::new(normalization.clone(), bytes).expect("valid word file")
    }

    #[test]
    fn the_shipped_manifests_parse() {
        let (en, ar) = (english(), arabic());
        assert_eq!((en.id.as_str(), en.language.as_str()), ("en", "en"));
        assert_eq!((ar.id.as_str(), ar.language.as_str()), ("ar", "ar"));
        assert_eq!(ar.name["ar"], "العربية");
        assert!(en.source.license.contains("CC BY-SA"));
    }

    #[test]
    fn english_lookups_ignore_case_and_punctuation() {
        let list = words(&english().normalization, &["you", "night", "the"]);
        assert_eq!(list.rank("night"), Some(1));
        assert_eq!(list.rank("Night,"), Some(1));
        assert_eq!(list.rank("(NIGHT)"), Some(1));
        assert_eq!(list.rank("nibt"), None);
    }

    #[test]
    fn arabic_lookups_ignore_diacritics_tatweel_and_letter_variants() {
        let list = words(&arabic().normalization, &["حسناً", "أنا", "مدرسة", "على"]);
        assert_eq!(list.rank("حسنا"), Some(0));
        assert_eq!(list.rank("حســناً"), Some(0), "tatweel and tanween");
        assert_eq!(list.rank("انا"), Some(1), "أ is compared as ا");
        assert_eq!(list.rank("إنا"), Some(1));
        assert_eq!(list.rank("مدرسه"), Some(2), "ة is compared as ه");
        assert_eq!(list.rank("علي"), Some(3), "ى is compared as ي");
        assert_eq!(list.rank("،"), None, "punctuation alone isn't a word");
    }

    #[test]
    fn s40_arabic_words_are_known_by_the_pieces_around_a_known_word() {
        let list = words(
            &arabic().normalization,
            &["حلال", "كتاب", "مدرسة", "من", "بيت"],
        );
        // Just past every listed word: rarer than any of them.
        let past_the_list = Some(5);
        assert_eq!(list.rank("حلالك"), past_the_list, "حلال + ك");
        assert_eq!(list.rank("وكتابك"), past_the_list, "و + كتاب + ك");
        assert_eq!(list.rank("بالكتاب"), past_the_list, "بال + كتاب");
        assert_eq!(
            list.rank("مدرستك"),
            past_the_list,
            "ة is written ت before ك"
        );
        assert_eq!(list.rank("كتاب"), Some(1), "a listed word keeps its rank");
        assert_eq!(list.rank("منك"), None, "the word needs four letters");
        assert_eq!(list.rank("بيتك"), None, "the word needs four letters");
        assert_eq!(list.rank("حلالكتاب"), None, "two words aren't pieces");
        assert_eq!(list.rank("مدرست"), None, "ت changes only before a piece");
        assert_eq!(list.rank("بمدرست"), None, "before a piece after the word");
    }

    #[test]
    fn s40_a_pack_without_pieces_knows_only_its_words() {
        let list = words(&english().normalization, &["night"]);
        assert_eq!(list.rank("nights"), None);
    }

    #[test]
    fn s41_pieces_go_only_around_a_common_word() {
        let mut normalization = arabic().normalization;
        normalization.pieces.within = 2;
        let list = words(&normalization, &["كتاب", "مدرسة", "حلال", "جامعة"]);
        assert_eq!(list.rank("كتابك"), Some(4));
        assert_eq!(list.rank("مدرستك"), Some(4), "with a changed letter");
        assert_eq!(list.rank("حلالك"), None, "حلال ranks past the first 2");
        assert_eq!(list.rank("جامعتك"), None, "with a changed letter too");
        normalization.pieces.within = 0;
        let anywhere = words(&normalization, &["كتاب", "مدرسة", "حلال", "جامعة"]);
        assert_eq!(anywhere.rank("حلالك"), Some(4), "0 is anywhere");
    }

    #[test]
    fn s40_the_shipped_arabic_pack_knows_words_by_their_pieces() {
        let arabic = shipped_arabic();
        let past_the_list = Some(150_000);
        assert_eq!(arabic.rank("حلالك"), past_the_list, "حلال + ك");
        assert_eq!(arabic.rank("بجامعتكم"), past_the_list, "ب + جامعة + كم");
        assert_eq!(
            arabic.rank("مردودك"),
            None,
            "مردود ranks past the first 50,000"
        );
        assert_eq!(arabic.rank("سفخي"), None, "stod typed on US is no word");
    }

    #[test]
    fn a_word_is_known_when_every_part_is_and_ranks_as_the_rarest() {
        let list = words(&english().normalization, &["it", "s", "night"]);
        assert_eq!(list.rank("night's"), Some(2));
        assert_eq!(list.rank("it's"), Some(1));
        assert_eq!(list.rank("night-light"), None, "light isn't known");
    }

    #[test]
    fn letters_are_counted_after_normalization() {
        let (en, ar) = (english().normalization, arabic().normalization);
        assert_eq!(
            en.count_letters("Q"),
            1,
            "Shift letters count once lower-cased"
        );
        assert_eq!(en.count_letters("ض"), 0);
        assert_eq!(ar.count_letters("لا"), 2);
        assert_eq!(ar.count_letters("أ"), 1, "أ counts as ا");
        assert_eq!(
            ar.count_letters("\u{64e}"),
            0,
            "a diacritic alone isn't a letter"
        );
        assert_eq!(ar.count_letters("q;"), 0);
    }

    #[test]
    fn a_letter_of_another_script_makes_a_word_unknown() {
        let list = words(&english().normalization, &["nit", "ni", "t"]);
        assert_eq!(list.rank("niبt"), None);
        assert_eq!(
            list.rank("caf\u{e9}"),
            None,
            "é isn't one of the pack's letters"
        );
    }

    #[test]
    fn text_without_letters_is_unknown() {
        let list = words(&english().normalization, &["a"]);
        assert_eq!(list.rank(""), None);
        assert_eq!(list.rank("123"), None);
        assert_eq!(list.rank("?!"), None);
        assert_eq!(list.rank("a1"), Some(0), "digits separate like punctuation");
    }

    #[test]
    fn building_keeps_each_word_once_with_its_first_rank_up_to_the_limit() {
        let normalization = english().normalization;
        let source = ["You", "'s", "you", "it's", "naïve", "night", "light"];
        let list = WordList::new(
            normalization.clone(),
            build(&normalization, source, 4).expect("build"),
        )
        .expect("valid");
        // you, s, it, night: "naïve" has a letter outside a-z, and the limit stops before light.
        assert_eq!(list.len(), 4);
        assert_eq!(list.rank("you"), Some(0));
        assert_eq!(list.rank("s"), Some(1));
        assert_eq!(list.rank("it"), Some(2));
        assert_eq!(list.rank("night"), Some(3));
        assert_eq!(list.rank("light"), None);
    }

    #[test]
    fn a_damaged_word_file_is_refused() {
        let normalization = english().normalization;
        let bytes = build(&normalization, ["you", "night", "the"], 10).expect("build");
        let mut altered = bytes.clone();
        let middle = altered.len() / 2;
        altered[middle] ^= 0xFF;
        assert_eq!(
            WordList::new(normalization.clone(), altered).err(),
            Some(Damaged)
        );
        let cut = bytes[..bytes.len() - 3].to_vec();
        assert_eq!(
            WordList::new(normalization.clone(), cut).err(),
            Some(Damaged)
        );
        assert_eq!(
            WordList::new(normalization, b"not a word file".to_vec()).err(),
            Some(Damaged)
        );
    }

    fn shipped_english() -> WordList<&'static [u8]> {
        let bytes: &[u8] = include_bytes!("../../../packs/en/words.fst");
        WordList::new(english().normalization, bytes).expect("the shipped pack is intact")
    }

    fn shipped_arabic() -> WordList<&'static [u8]> {
        let bytes: &[u8] = include_bytes!("../../../packs/ar/words.fst");
        WordList::new(arabic().normalization, bytes).expect("the shipped pack is intact")
    }

    /// Converts with US and Arabic 101, using the shipped English pack for text typed in Arabic.
    fn convert_with_english_pack(text: &str) -> String {
        let layouts = crate::convert::tests::us_and_arabic();
        let english = shipped_english();
        crate::convert::convert(text, &layouts, [&english, &crate::convert::NoLexicon]).text
    }

    #[test]
    fn the_shipped_packs_know_common_words() {
        let (en, ar) = (shipped_english(), shipped_arabic());
        assert!(en.len() > 40_000, "{} English words", en.len());
        assert_eq!(ar.len(), 150_000);
        for word in ["the", "night", "able", "through", "Hello"] {
            assert!(en.rank(word).is_some(), "{word}");
        }
        for word in ["مرحبا", "السلام", "عليكم", "شكراً", "أنا"] {
            assert!(ar.rank(word).is_some(), "{word}");
        }
        assert!(en.rank("the") < en.rank("night"), "ranked by frequency");
    }

    #[test]
    fn s14_lam_alef_reads_as_g_h_with_the_shipped_english_pack() {
        assert_eq!(convert_with_english_pack("ىهلاف"), "night");
        assert_eq!(convert_with_english_pack("مهلاف"), "light");
        assert_eq!(convert_with_english_pack("فاقخعلا"), "through");
    }

    #[test]
    fn s15_lam_alef_reads_as_b_with_the_shipped_english_pack() {
        assert_eq!(convert_with_english_pack("شلامث"), "able");
        assert_eq!(convert_with_english_pack("لاعف"), "but");
    }

    #[test]
    fn s16_with_no_known_reading_the_one_key_reading_stays() {
        // "qbz" and "qghz" are both unknown, so the fewest strokes win.
        assert_eq!(convert_with_english_pack("ضلائ"), "qbz");
    }

    #[test]
    fn character_sets_are_one_character_or_a_range() {
        let parse = |text: &str| Chars::try_from(text.to_owned());
        assert_eq!(
            parse("a-z"),
            Ok(Chars {
                first: 'a',
                last: 'z'
            })
        );
        assert_eq!(
            parse("-"),
            Ok(Chars {
                first: '-',
                last: '-'
            })
        );
        assert!(parse("z-a").is_err());
        assert!(parse("abc").is_err());
        assert!(parse("").is_err());
    }
}
