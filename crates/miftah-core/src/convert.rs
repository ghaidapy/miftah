//! Converting text typed in the wrong keyboard layout (FR-3, flow F5).
//!
//! Each word is turned back into the key strokes that typed it on one keyboard, then retyped on
//! the other. Which keyboard typed a word is read from the word itself: characters only one of the
//! two keyboards can type decide it, so this works for any pair of layouts, not just English and
//! Arabic. Keys that type several characters make some words ambiguous (Arabic 101's لا is B, but
//! also G then H), so every reading is tried and a [`Lexicon`] picks the real word; when no
//! reading is a known word, the one with the fewest strokes wins.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::keymap::{Keymap, Layer, ScanCode};

/// At most this many readings of one word are compared, so even a pathological word stays fast.
pub const MAX_READINGS: usize = 64;

/// Knows which words are real and how common they are (the word packs of FR-4).
pub trait Lexicon {
    /// The word's frequency rank (0 is the most common), or `None` if it isn't a known word.
    fn rank(&self, word: &str) -> Option<u32>;
}

/// No word list: every reading is unknown, so the one with the fewest strokes wins.
pub struct NoLexicon;

impl Lexicon for NoLexicon {
    fn rank(&self, _word: &str) -> Option<u32> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stroke {
    key: ScanCode,
    layer: Layer,
}

/// One keyboard, ready for converting: what each key types, and which key types a given text.
pub struct Layout {
    keymap: Keymap,
    /// Text → the stroke that types it. An unshifted key is preferred when several type the same.
    reverse: HashMap<String, Stroke>,
    /// Every character any key types, alone or as part of a longer output.
    typeable: HashSet<char>,
    /// The longest output, in characters (2 for لا).
    longest: usize,
}

impl Layout {
    pub fn new(keymap: Keymap) -> Self {
        let mut reverse = HashMap::new();
        for layer in [Layer::Normal, Layer::Shift] {
            for (&key, output) in &keymap {
                let text = output.get(layer);
                if !text.is_empty() {
                    reverse
                        .entry(text.to_owned())
                        .or_insert(Stroke { key, layer });
                }
            }
        }
        let typeable = reverse.keys().flat_map(|text| text.chars()).collect();
        let longest = reverse
            .keys()
            .map(|text| text.chars().count())
            .max()
            .unwrap_or(1);
        Self {
            keymap,
            reverse,
            typeable,
            longest,
        }
    }

    fn types(&self, stroke: Stroke) -> &str {
        self.keymap
            .get(&stroke.key)
            .map_or("", |output| output.get(stroke.layer))
    }
}

/// What converting a text produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    pub text: String,
    /// The layout (0 or 1) most of the text was converted into: the keyboard to switch to
    /// afterwards. `None` when nothing was converted or it's evenly split.
    pub target: Option<usize>,
}

/// Converts every word of `text` to the other of the two layouts.
///
/// `lexicons[i]` holds the words of `layouts[i]`'s language; it's used to pick between readings
/// of an ambiguous word converted into that layout. Spacing, and characters neither keyboard
/// types (emoji, symbols), are kept exactly.
pub fn convert(text: &str, layouts: &[Layout; 2], lexicons: [&dyn Lexicon; 2]) -> Conversion {
    let tokens = split_words(text);
    let sources: Vec<Option<usize>> = tokens
        .iter()
        .map(|token| source_of(token, layouts))
        .collect();
    // Words with no telling characters (numbers, punctuation) follow the rest of the text.
    let majority = majority(sources.iter().flatten().copied());

    let mut converted = String::with_capacity(text.len());
    let mut into = [0usize; 2];
    for (token, source) in tokens.iter().zip(sources) {
        let Some(source) = source.or(majority).filter(|_| !is_space(token)) else {
            converted.push_str(token);
            continue;
        };
        let target = 1 - source;
        converted.push_str(&convert_word(
            token,
            &layouts[source],
            &layouts[target],
            lexicons[target],
        ));
        into[target] += 1;
    }
    Conversion {
        text: converted,
        target: majority_of_counts(into),
    }
}

fn is_space(token: &str) -> bool {
    token.chars().all(char::is_whitespace)
}

/// Splits text into alternating runs of whitespace and non-whitespace, keeping every character.
fn split_words(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut in_space = None;
    for (index, c) in text.char_indices() {
        let space = c.is_whitespace();
        if in_space.is_some_and(|previous| previous != space) {
            tokens.push(&text[start..index]);
            start = index;
        }
        in_space = Some(space);
    }
    if start < text.len() {
        tokens.push(&text[start..]);
    }
    tokens
}

/// The layout that typed a word: the one that can type more of its characters that the other
/// can't. `None` when nothing tells them apart.
fn source_of(word: &str, layouts: &[Layout; 2]) -> Option<usize> {
    let (mut first, mut second) = (0usize, 0usize);
    for c in word.chars() {
        match (
            layouts[0].typeable.contains(&c),
            layouts[1].typeable.contains(&c),
        ) {
            (true, false) => first += 1,
            (false, true) => second += 1,
            _ => {}
        }
    }
    majority_of_counts([first, second])
}

fn majority(sources: impl Iterator<Item = usize>) -> Option<usize> {
    let mut counts = [0usize; 2];
    for source in sources {
        counts[source] += 1;
    }
    majority_of_counts(counts)
}

fn majority_of_counts([first, second]: [usize; 2]) -> Option<usize> {
    match first.cmp(&second) {
        Ordering::Greater => Some(0),
        Ordering::Less => Some(1),
        Ordering::Equal => None,
    }
}

/// One piece of a reading: a key stroke (with the text it typed), or a character no key types.
#[derive(Debug, Clone, Copy)]
enum Piece<'w> {
    Key { stroke: Stroke, text: &'w str },
    Literal(&'w str),
}

fn convert_word(word: &str, from: &Layout, to: &Layout, lexicon: &dyn Lexicon) -> String {
    let readings = readings(word, from);
    let render = |reading: &[Piece<'_>]| -> String {
        reading
            .iter()
            .map(|piece| match *piece {
                // A key that types nothing on the other keyboard keeps its original text.
                Piece::Key { stroke, text } => match to.types(stroke) {
                    "" => text,
                    typed => typed,
                },
                Piece::Literal(text) => text,
            })
            .collect()
    };
    let strokes = |reading: &[Piece<'_>]| {
        reading
            .iter()
            .filter(|piece| matches!(piece, Piece::Key { .. }))
            .count()
    };

    if let [only] = readings.as_slice() {
        return render(only);
    }
    // A known word wins (the most common first); otherwise the fewest strokes. Readings are
    // generated longest-output-first, so on a full tie the first is also the fewest strokes.
    readings
        .iter()
        .map(|reading| {
            let text = render(reading);
            let rank = lexicon.rank(&text).unwrap_or(u32::MAX);
            (rank, strokes(reading), text)
        })
        .min_by_key(|(rank, strokes, _)| (*rank, *strokes))
        .map(|(_, _, text)| text)
        .unwrap_or_default()
}

/// Every way the word could have been typed on `layout`, longest outputs first, up to
/// [`MAX_READINGS`]. Characters no key types become literals, so every reading covers the word.
fn readings<'w>(word: &'w str, layout: &Layout) -> Vec<Vec<Piece<'w>>> {
    let mut found = Vec::new();
    walk(word, layout, &mut Vec::new(), &mut found);
    found
}

fn walk<'w>(
    rest: &'w str,
    layout: &Layout,
    current: &mut Vec<Piece<'w>>,
    found: &mut Vec<Vec<Piece<'w>>>,
) {
    if found.len() >= MAX_READINGS {
        return;
    }
    if rest.is_empty() {
        found.push(current.clone());
        return;
    }
    let mut matched = false;
    for length in (1..=layout.longest).rev() {
        let Some(end) = rest.char_indices().nth(length).map_or(
            (rest.chars().count() == length).then_some(rest.len()),
            |(index, _)| Some(index),
        ) else {
            continue;
        };
        let text = &rest[..end];
        if let Some(&stroke) = layout.reverse.get(text) {
            matched = true;
            current.push(Piece::Key { stroke, text });
            walk(&rest[end..], layout, current, found);
            current.pop();
        }
    }
    if !matched {
        let end = rest.chars().next().map_or(rest.len(), char::len_utf8);
        current.push(Piece::Literal(&rest[..end]));
        walk(&rest[end..], layout, current, found);
        current.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::KeyOutput;

    /// US and Arabic 101 exactly as Windows reports them (tests/fixtures/us-ar101.json).
    pub(crate) fn us_and_arabic() -> [Layout; 2] {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/us-ar101.json"))
                .expect("fixture is valid JSON");
        let (mut us, mut arabic) = (Keymap::new(), Keymap::new());
        for row in fixture["keys"].as_array().expect("keys") {
            let key = u16::try_from(row[0].as_u64().expect("scan code")).expect("u16");
            let text = |index: usize| row[index].as_str().expect("text").to_owned();
            us.insert(
                key,
                KeyOutput {
                    normal: text(1),
                    shift: text(2),
                },
            );
            arabic.insert(
                key,
                KeyOutput {
                    normal: text(3),
                    shift: text(4),
                },
            );
        }
        [Layout::new(us), Layout::new(arabic)]
    }

    /// A tiny English word list; lookups ignore case and surrounding punctuation like FR-4's.
    struct Words(&'static [&'static str]);

    impl Lexicon for Words {
        fn rank(&self, word: &str) -> Option<u32> {
            let word = word
                .trim_matches(|c: char| c.is_ascii_punctuation())
                .to_lowercase();
            self.0
                .iter()
                .position(|known| *known == word)
                .and_then(|index| u32::try_from(index).ok())
        }
    }

    fn convert_plain(text: &str) -> Conversion {
        convert(text, &us_and_arabic(), [&NoLexicon, &NoLexicon])
    }

    #[test]
    fn s10_arabic_typed_on_the_english_keyboard() {
        let result = convert_plain("lvpfh");
        assert_eq!(result.text, "مرحبا");
        assert_eq!(result.target, Some(1), "switch to Arabic");
    }

    #[test]
    fn s11_english_typed_on_the_arabic_keyboard() {
        let result = convert_plain("اثممخ");
        assert_eq!(result.text, "hello");
        assert_eq!(result.target, Some(0), "switch to English");
    }

    #[test]
    fn s12_a_whole_sentence() {
        assert_eq!(convert_plain("hgsghl ugd;l").text, "السلام عليكم");
    }

    #[test]
    fn s13_mixed_text_flips_word_by_word() {
        let result = convert_plain("hello اثممخ");
        assert_eq!(result.text, "اثممخ hello");
        assert_eq!(result.target, None, "evenly split: don't switch");
    }

    #[test]
    fn s14_lam_alef_reads_as_g_h_when_that_is_the_real_word() {
        let english = Words(&["the", "night", "able"]);
        let result = convert("ىهلاف", &us_and_arabic(), [&english, &NoLexicon]);
        assert_eq!(result.text, "night");
    }

    #[test]
    fn s15_lam_alef_reads_as_b() {
        assert_eq!(convert_plain("شلامث").text, "able");
    }

    #[test]
    fn s16_ambiguous_with_no_known_word_uses_the_one_key_reading() {
        assert_eq!(convert_plain("ىهلاف").text, "nibt");
    }

    #[test]
    fn shift_letters_keep_their_case() {
        assert_eq!(convert_plain("أثممخ").text, "Hello");
        assert_eq!(convert_plain("Hello").text, "أثممخ");
    }

    #[test]
    fn s25_characters_on_neither_keyboard_stay() {
        assert_eq!(convert_plain("lvpfh 😀 € ©").text, "مرحبا 😀 € ©");
    }

    #[test]
    fn spacing_and_line_breaks_are_kept_exactly() {
        assert_eq!(
            convert_plain("  lvpfh\n\thgsghl ").text,
            "  مرحبا\n\tالسلام "
        );
    }

    #[test]
    fn text_with_nothing_telling_is_left_alone() {
        let result = convert_plain("2026 - 10");
        assert_eq!(result.text, "2026 - 10");
        assert_eq!(result.target, None);
    }

    #[test]
    fn words_without_telling_characters_follow_the_rest() {
        // "[" is typed by both keyboards (Arabic needs Shift); in an English-looking text it's
        // the US key, so it becomes the Arabic letter on that key.
        assert_eq!(convert_plain("lvpfh [").text, "مرحبا ج");
    }

    #[test]
    fn many_ambiguous_parts_stay_bounded() {
        let word = "لا".repeat(20);
        assert_eq!(convert_plain(&word).text, "b".repeat(20));
    }

    mod properties {
        use proptest::prelude::*;

        use super::*;

        /// Letter keys typed without Shift: they type letters on both keyboards.
        const LETTER_KEYS: &[ScanCode] = &[
            0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1E, 0x1F, 0x20, 0x21,
            0x22, 0x23, 0x24, 0x25, 0x26, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32,
        ];

        fn typed(layout: &Layout, keys: &[ScanCode]) -> String {
            keys.iter()
                .map(|&key| {
                    layout.types(Stroke {
                        key,
                        layer: Layer::Normal,
                    })
                })
                .collect()
        }

        proptest! {
            /// Converting what the English keyboard typed gives exactly what the same keys type
            /// on the Arabic keyboard.
            #[test]
            fn converting_english_gives_the_arabic_of_the_same_keys(
                keys in prop::collection::vec(prop::sample::select(LETTER_KEYS), 1..12)
            ) {
                let layouts = us_and_arabic();
                let english = typed(&layouts[0], &keys);
                let result = convert(&english, &layouts, [&NoLexicon, &NoLexicon]);
                prop_assert_eq!(result.text, typed(&layouts[1], &keys));
            }

            /// S19: converting twice gives the original back, except where G then H made a
            /// لا that, with no word list, reads back as B.
            #[test]
            fn s19_converting_twice_gives_the_original(
                keys in prop::collection::vec(prop::sample::select(LETTER_KEYS), 1..12)
            ) {
                prop_assume!(!keys.windows(2).any(|pair| pair == [0x22, 0x23]));
                let layouts = us_and_arabic();
                let english = typed(&layouts[0], &keys);
                let once = convert(&english, &layouts, [&NoLexicon, &NoLexicon]).text;
                let twice = convert(&once, &layouts, [&NoLexicon, &NoLexicon]).text;
                prop_assert_eq!(twice, english);
            }
        }
    }
}
