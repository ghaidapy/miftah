//! Converting text typed in the wrong keyboard layout (FR-3, flow F5).
//!
//! Each word is turned back into the key strokes that typed it on one keyboard, then retyped on
//! the other. Which keyboard typed a word is read from the word itself: characters only one of the
//! two keyboards can type decide it, so this works for any pair of layouts, not just English and
//! Arabic. A word with nothing telling (numbers, or symbols both keyboards type) follows the
//! nearest word that has something telling.
//!
//! Keys that type several characters make some words ambiguous: Arabic 101's لا is B, but also G
//! then H (likewise لأ, لإ, لآ: G then Shift+H, Y or N). Readings are tried from the most likely
//! (the fewest strokes) outward, and a [`Lexicon`] picks the one that is a real word; when none
//! is, the fewest strokes win.
//!
//! Some text can't be converted back exactly: text made only of characters both keyboards type
//! has nothing to tell which keyboard typed it, and a G then H that became لا reads back as B
//! unless the word list knows the longer reading. With number swapping on (FR-7), numbers come
//! back in the target keyboard's digits: Arabic 101 types Western digits, so `اثممخ 2026` turns
//! into `hello 2026`, and back into `اثممخ ٢٠٢٦`.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::digits::Digits;
use crate::keymap::{Keymap, Layer, ScanCode};

/// At most this many readings of one word are compared, so even a pathological word stays fast.
pub const MAX_READINGS: usize = 64;

/// The longest key output considered, in characters. Windows layouts type at most four (لا is
/// two) and user edits are limited to four; longer outputs are only matched up to this length.
const MAX_KEY_OUTPUT: usize = 8;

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
    /// How converted text writes its numbers, when number swapping is on (FR-7).
    digits: Option<Digits>,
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
            digits: None,
        }
    }

    /// Text converted into this keyboard writes its numbers with `digits` (FR-7).
    #[must_use]
    pub fn with_digits(mut self, digits: Digits) -> Self {
        self.digits = Some(digits);
        self
    }

    fn types(&self, stroke: Stroke) -> &str {
        self.output(stroke.key, stroke.layer)
    }

    /// What a key types on one layer of this keyboard; empty when it types nothing.
    pub fn output(&self, key: ScanCode, layer: Layer) -> &str {
        self.keymap.get(&key).map_or("", |output| output.get(layer))
    }

    /// Whether some key of this keyboard types `c`.
    pub fn can_type(&self, c: char) -> bool {
        self.typeable.contains(&c)
    }

    /// The keys that type `text`, longest outputs first; `None` if some character can't be typed.
    #[cfg(test)]
    pub(crate) fn keys_for(&self, text: &str) -> Option<Vec<(ScanCode, Layer)>> {
        let mut keys = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let (stroke, end) = self.longest_key(rest, self.longest)?;
            keys.push((stroke.key, stroke.layer));
            rest = &rest[end..];
        }
        Some(keys)
    }

    /// The longest output of at most `max` characters that `rest` starts with: its stroke and
    /// its length in bytes.
    fn longest_key(&self, rest: &str, max: usize) -> Option<(Stroke, usize)> {
        // Keys type at most a few characters, so the candidate ends fit on the stack: this runs
        // once per character and must not allocate.
        let mut ends = [0usize; MAX_KEY_OUTPUT];
        let mut count = 0;
        for (index, c) in rest.char_indices().take(max.min(MAX_KEY_OUTPUT)) {
            ends[count] = index + c.len_utf8();
            count += 1;
        }
        ends[..count]
            .iter()
            .rev()
            .find_map(|&end| self.reverse.get(&rest[..end]).map(|&stroke| (stroke, end)))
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
/// types (emoji, symbols), are kept exactly; only digits change, when the target layout has
/// [`Digits`]. Work is linear in the text's length.
pub fn convert(text: &str, layouts: &[Layout; 2], lexicons: [&dyn Lexicon; 2]) -> Conversion {
    convert_keeping(text, layouts, lexicons, &|_| false)
}

/// Like [`convert`], but every word (a run without spaces) that `keep` accepts stays exactly as
/// typed: My words (FR-4.2). A kept word doesn't count toward which keyboard its neighbours came
/// from, nor toward the keyboard to switch to.
pub fn convert_keeping(
    text: &str,
    layouts: &[Layout; 2],
    lexicons: [&dyn Lexicon; 2],
    keep: &dyn Fn(&str) -> bool,
) -> Conversion {
    let tokens = split_words(text);
    let kept: Vec<bool> = tokens
        .iter()
        .map(|token| !is_space(token) && keep(token))
        .collect();
    let telling: Vec<Option<usize>> = tokens
        .iter()
        .zip(&kept)
        .map(|(token, &kept)| {
            if kept || is_space(token) {
                None
            } else {
                source_of(token, layouts)
            }
        })
        .collect();
    let sources = with_neighbours(&tokens, &telling);

    let mut converted = String::with_capacity(text.len());
    let mut into = [0usize; 2];
    for ((token, source), kept) in tokens.iter().zip(sources).zip(kept) {
        let Some(source) = source.filter(|_| !kept) else {
            converted.push_str(token);
            continue;
        };
        let target = 1 - source;
        let word = convert_word(token, &layouts[source], &layouts[target], lexicons[target]);
        match &layouts[target].digits {
            Some(digits) => converted.push_str(&digits.apply(&word)),
            None => converted.push_str(&word),
        }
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

/// Gives each word with nothing telling the keyboard of the nearest telling word before it, or
/// after it when there's none before. Whitespace stays unconverted (`None`), and so does text
/// with nothing telling at all.
fn with_neighbours(tokens: &[&str], telling: &[Option<usize>]) -> Vec<Option<usize>> {
    let first = telling.iter().flatten().next().copied();
    let mut previous = None;
    tokens
        .iter()
        .zip(telling)
        .map(|(token, &source)| {
            if is_space(token) {
                return None;
            }
            if source.is_some() {
                previous = source;
            }
            source.or(previous).or(first)
        })
        .collect()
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

/// A word read as key strokes: the reading with the fewest strokes (longest outputs first), and
/// the places where a several-character output could also have been typed as shorter keys.
struct Reading<'w> {
    pieces: Vec<Piece<'w>>,
    /// Index into `pieces`, and the shorter pieces that type the same text.
    choices: Vec<(usize, Vec<Piece<'w>>)>,
}

fn read<'w>(word: &'w str, layout: &Layout) -> Reading<'w> {
    let mut pieces = Vec::new();
    let mut choices = Vec::new();
    let mut rest = word;
    while !rest.is_empty() {
        if let Some((stroke, end)) = layout.longest_key(rest, layout.longest) {
            let text = &rest[..end];
            if let Some(shorter) = shorter_keys(text, layout) {
                choices.push((pieces.len(), shorter));
            }
            pieces.push(Piece::Key { stroke, text });
            rest = &rest[end..];
        } else {
            let end = rest.chars().next().map_or(rest.len(), char::len_utf8);
            pieces.push(Piece::Literal(&rest[..end]));
            rest = &rest[end..];
        }
    }
    Reading { pieces, choices }
}

/// The same text typed with keys that each type fewer characters (لا as G then H), if possible.
fn shorter_keys<'w>(text: &'w str, layout: &Layout) -> Option<Vec<Piece<'w>>> {
    let length = text.chars().count();
    if length < 2 {
        return None;
    }
    let mut pieces = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (stroke, end) = layout.longest_key(rest, length - 1)?;
        pieces.push(Piece::Key {
            stroke,
            text: &rest[..end],
        });
        rest = &rest[end..];
    }
    Some(pieces)
}

/// Every reading to compare, most likely first: none of the choices taken, then each one alone,
/// then every pair, and so on, up to [`MAX_READINGS`]. Each is a set of choice indices.
fn choice_sets(count: usize) -> Vec<Vec<usize>> {
    let mut sets = Vec::new();
    for size in 0..=count {
        let mut set: Vec<usize> = (0..size).collect();
        loop {
            if sets.len() == MAX_READINGS {
                return sets;
            }
            sets.push(set.clone());
            // The next set of this size, in order; stop when there is none.
            let Some(position) = (0..size).rev().find(|&i| set[i] < count - size + i) else {
                break;
            };
            set[position] += 1;
            for i in position + 1..size {
                set[i] = set[i - 1] + 1;
            }
        }
    }
    sets
}

fn convert_word(word: &str, from: &Layout, to: &Layout, lexicon: &dyn Lexicon) -> String {
    let reading = read(word, from);
    let retype = |pieces: &mut dyn Iterator<Item = &Piece<'_>>| -> (String, usize) {
        let mut text = String::with_capacity(word.len());
        let mut strokes = 0;
        for piece in pieces {
            match *piece {
                // A key that types nothing on the other keyboard keeps its original text.
                Piece::Key {
                    stroke,
                    text: typed,
                } => {
                    strokes += 1;
                    text.push_str(match to.types(stroke) {
                        "" => typed,
                        other => other,
                    });
                }
                Piece::Literal(literal) => text.push_str(literal),
            }
        }
        (text, strokes)
    };

    if reading.choices.is_empty() {
        return retype(&mut reading.pieces.iter()).0;
    }
    choice_sets(reading.choices.len())
        .into_iter()
        .map(|set| {
            let mut taken = set
                .iter()
                .map(|&choice| &reading.choices[choice])
                .peekable();
            let mut pieces = Vec::with_capacity(reading.pieces.len() + set.len());
            for (index, piece) in reading.pieces.iter().enumerate() {
                if let Some((_, shorter)) = taken.next_if(|(at, _)| *at == index) {
                    pieces.extend(shorter);
                } else {
                    pieces.push(*piece);
                }
            }
            let (text, strokes) = retype(&mut pieces.iter());
            (lexicon.rank(&text).unwrap_or(u32::MAX), strokes, text)
        })
        // A known word wins (the most common first), otherwise the fewest strokes; on a full tie
        // the earlier, more likely reading.
        .min_by_key(|(rank, strokes, _)| (*rank, *strokes))
        .map(|(_, _, text)| text)
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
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

    /// US and Arabic 101 with number swapping on: Western and Arabic-Indic digits.
    fn swapping_numbers() -> [Layout; 2] {
        let known = ["0123456789", "٠١٢٣٤٥٦٧٨٩", "۰۱۲۳۴۵۶۷۸۹"]
            .map(|text| Digits::system(text).expect(text));
        let [us, arabic] = us_and_arabic();
        [
            us.with_digits(Digits::new(known[0], &known)),
            arabic.with_digits(Digits::new(known[1], &known)),
        ]
    }

    #[test]
    fn s17_numbers_stay_as_typed_when_swapping_is_off() {
        assert_eq!(convert_plain("lvpfh 2026").text, "مرحبا 2026");
        assert_eq!(convert_plain("١٢٣ اثممخ").text, "١٢٣ hello");
    }

    #[test]
    fn s18_numbers_follow_the_text_when_swapping_is_on() {
        let layouts = swapping_numbers();
        let convert = |text| convert(text, &layouts, [&NoLexicon, &NoLexicon]).text;
        assert_eq!(convert("lvpfh 2026"), "مرحبا ٢٠٢٦");
        assert_eq!(convert("١٢٣ اثممخ"), "123 hello");
        assert_eq!(convert("۱۲۳ اثممخ"), "123 hello", "Persian digits too");
        assert_eq!(convert("lvpfh2"), "مرحبا٢", "inside a word too");
    }

    #[test]
    fn s19_swapped_numbers_convert_back() {
        let layouts = swapping_numbers();
        let convert = |text| convert(text, &layouts, [&NoLexicon, &NoLexicon]).text;
        assert_eq!(convert(&convert("lvpfh 2026")), "lvpfh 2026");
    }

    #[test]
    fn s19_numbers_typed_with_arabic_come_back_in_arabic_digits() {
        // Arabic 101 types Western digits, which swapping writes as Arabic-Indic on the way back.
        let layouts = swapping_numbers();
        let convert = |text| convert(text, &layouts, [&NoLexicon, &NoLexicon]).text;
        assert_eq!(convert("اثممخ 2026"), "hello 2026");
        assert_eq!(convert("hello 2026"), "اثممخ ٢٠٢٦");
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
    fn s27_my_words_stay_as_typed() {
        let mine = crate::my_words::MyWords::new(["API", "مفتاح", "C++"].map(str::to_owned));
        let keep = |token: &str| mine.contains(token);
        let convert_mine =
            |text: &str| convert_keeping(text, &us_and_arabic(), [&NoLexicon, &NoLexicon], &keep);
        assert_eq!(convert_mine("lvpfh API").text, "مرحبا API");
        assert_eq!(convert_mine("(API), lvpfh").text, "(API), مرحبا");
        assert_eq!(convert_mine("lvpfh (C++),").text, "مرحبا (C++),");
        assert_eq!(convert_mine("مفتاح اثممخ").text, "مفتاح hello");
        // A kept word isn't counted: the text was converted into Arabic only.
        assert_eq!(convert_mine("API lvpfh").target, Some(1));
        assert_eq!(convert_mine("API").target, None);
        // Not listed, it's converted: Shift+A, P and I on Arabic 101.
        assert_eq!(convert_plain("lvpfh API").text, "مرحبا \u{650}؛÷");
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
            convert_plain("  lvpfh\r\n\thgsghl ").text,
            "  مرحبا\r\n\tالسلام "
        );
    }

    #[test]
    fn text_with_nothing_telling_is_left_alone() {
        let result = convert_plain("2026 - 10");
        assert_eq!(result.text, "2026 - 10");
        assert_eq!(result.target, None);
    }

    #[test]
    fn words_without_telling_characters_follow_their_neighbour() {
        // "[" is typed by both keyboards (Arabic needs Shift); after an English word it's the
        // US key, so it becomes the Arabic letter on that key.
        assert_eq!(convert_plain("lvpfh [").text, "مرحبا ج");
        // Before any telling word, it follows the first one after it.
        assert_eq!(convert_plain("[ lvpfh").text, "ج مرحبا");
    }

    #[test]
    fn s19_mixed_text_with_shared_symbols_converts_back() {
        let original = "hello D اثممخ";
        let once = convert_plain(original).text;
        assert_eq!(once, "اثممخ ] hello");
        assert_eq!(convert_plain(&once).text, original);
    }

    #[test]
    fn a_word_of_only_shared_symbols_cant_be_told_apart() {
        // Shift+D twice on Arabic 101 types "]]", which the US keyboard types too: on its own
        // there's nothing to say which keyboard typed it, so it stays (documented above).
        assert_eq!(convert_plain("]]").text, "]]");
    }

    #[test]
    fn the_most_likely_readings_are_compared_first() {
        // Seven لا: the word list knows the reading with only the first one as G then H.
        let english = Words(&["ghbbbbbb"]);
        let result = convert(&"لا".repeat(7), &us_and_arabic(), [&english, &NoLexicon]);
        assert_eq!(result.text, "ghbbbbbb");
    }

    #[test]
    fn a_very_long_word_converts_without_running_out_of_stack() {
        let long = "a".repeat(10_000);
        assert_eq!(convert_plain(&long).text, "ش".repeat(10_000));
        let ambiguous = "لا".repeat(5_000);
        assert_eq!(convert_plain(&ambiguous).text, "b".repeat(5_000));
    }

    #[test]
    fn choice_sets_go_from_fewest_changes_and_stop_at_the_limit() {
        assert_eq!(choice_sets(0), vec![Vec::<usize>::new()]);
        assert_eq!(
            choice_sets(3),
            vec![
                vec![],
                vec![0],
                vec![1],
                vec![2],
                vec![0, 1],
                vec![0, 2],
                vec![1, 2],
                vec![0, 1, 2]
            ]
        );
        assert_eq!(choice_sets(40).len(), MAX_READINGS);
    }

    mod properties {
        use proptest::prelude::*;

        use super::*;

        /// The letter keys, typed with or without Shift.
        const LETTER_KEYS: &[ScanCode] = &[
            0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1E, 0x1F, 0x20, 0x21,
            0x22, 0x23, 0x24, 0x25, 0x26, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32,
        ];

        fn strokes() -> impl Strategy<Value = Vec<Stroke>> {
            prop::collection::vec(
                (prop::sample::select(LETTER_KEYS), any::<bool>()).prop_map(|(key, shift)| {
                    Stroke {
                        key,
                        layer: if shift { Layer::Shift } else { Layer::Normal },
                    }
                }),
                1..12,
            )
        }

        fn typed(layout: &Layout, strokes: &[Stroke]) -> String {
            strokes.iter().map(|&stroke| layout.types(stroke)).collect()
        }

        /// Two strokes whose texts together read as one longer key (G then H typing لا).
        fn merge_into_one_key(layout: &Layout, strokes: &[Stroke]) -> bool {
            strokes.windows(2).any(|pair| {
                let joined = typed(layout, pair);
                joined.chars().count() > 1 && layout.reverse.contains_key(&joined)
            })
        }

        proptest! {
            /// Converting what the English keyboard typed gives exactly what the same keys type
            /// on the Arabic keyboard, Shift included.
            #[test]
            fn converting_english_gives_the_arabic_of_the_same_keys(strokes in strokes()) {
                let layouts = us_and_arabic();
                let english = typed(&layouts[0], &strokes);
                let result = convert(&english, &layouts, [&NoLexicon, &NoLexicon]);
                prop_assert_eq!(result.text, typed(&layouts[1], &strokes));
            }

            /// S19: converting twice gives the original back, apart from the two documented
            /// exceptions (G then H-like pairs, and text with nothing telling).
            #[test]
            fn s19_converting_twice_gives_the_original(strokes in strokes()) {
                let layouts = us_and_arabic();
                let arabic = typed(&layouts[1], &strokes);
                prop_assume!(!merge_into_one_key(&layouts[1], &strokes));
                prop_assume!(arabic.chars().any(|c| !layouts[0].typeable.contains(&c)));
                let english = typed(&layouts[0], &strokes);
                let once = convert(&english, &layouts, [&NoLexicon, &NoLexicon]).text;
                let twice = convert(&once, &layouts, [&NoLexicon, &NoLexicon]).text;
                prop_assert_eq!(twice, english);
            }
        }
    }
}
