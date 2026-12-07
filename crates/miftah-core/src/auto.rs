//! Auto mode's engine (FR-8; flows F7 to F9 and the Auto engine states). It follows the word being
//! typed, decides on Space whether it was typed in the wrong layout, and remembers the last word
//! so the shortcut can undo or convert it.
//!
//! Pure: the app's keyboard hook sorts each key (F7) and tells the engine about it, in the order
//! the keys come (each call takes microseconds); the engine returns a [`Replace`] for the app to
//! carry out once the hook has returned. It works with the keys that were pressed, not
//! with text, so a fix types exactly what those keys type on the other keyboard. Whenever it can't
//! be sure what's on screen (the keyboard changed mid-word, a Backspace split لا), it
//! skips the word rather than guess: it never deletes text it didn't see typed.

use crate::convert::{Layout, Lexicon};
use crate::keymap::{Layer, ScanCode};

/// A key pressed while typing a word: the physical key, and the layer it typed on (Shift, or Caps
/// Lock for letters, gives the other one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub scan: ScanCode,
    pub layer: Layer,
}

/// Everything a decision needs, as it is at that moment.
pub struct Context<'a> {
    /// The two keyboards of the pair, as Windows types them (what reached the screen).
    pub layouts: &'a [Layout; 2],
    /// The word list of each keyboard's language.
    pub lexicons: [&'a dyn Lexicon; 2],
    /// My words: never fixed (S47).
    pub keep: &'a dyn Fn(&str) -> bool,
    /// The shortest word that's fixed, in characters (2 by default).
    pub shortest: usize,
}

/// A change to the text just before the cursor: if it ends with `expect` (a word and the space
/// after it), delete that, switch to keyboard `layout`, and type `keys` there followed by a space.
/// `text` is what that types, space included.
///
/// The app checks `expect` against the screen first. When they differ (an app's autocorrect
/// changed the word, say) it applies nothing, My words included, and calls [`Engine::abandon`].
/// Right before sending anything it also asks [`Engine::tail`] what was typed since: keys of the
/// next word are deleted and typed again with the fix, and anything else lets the fix go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replace {
    /// Which word this is about, for [`Engine::tail`] and [`Engine::last_word`].
    pub word: u64,
    pub expect: String,
    pub layout: usize,
    pub keys: Vec<Key>,
    pub text: String,
    /// A word to add to My words: an undone fix, so it isn't fixed again (S42).
    pub remember: Option<String>,
    /// A word to take out of My words: that undo, flipped back.
    pub forget: Option<String>,
}

impl Replace {
    /// How many characters to delete: the code points of `expect`. Deleting must remove exactly
    /// those; an app that deletes a letter and its marks with one Backspace needs another way
    /// (FR-8.2).
    pub fn erase(&self) -> usize {
        self.expect.chars().count()
    }
}

/// The word just before the cursor, followed by one space.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one fact about the word's history, independent of the others"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct LastWord {
    /// Counts words, so a Replace can be matched to the word it's about.
    serial: u64,
    keys: Vec<Key>,
    /// The keyboard the word was typed on, and the one whose text is on screen now.
    typed: usize,
    shown: usize,
    /// It was fixed on Space; then undoing the fix adds the typed word to My words (S42).
    fixed: bool,
    /// Its fix is still on its way: keys typed now are carried into it (ADR 0009).
    pending: bool,
    /// The typed word is in My words because the shortcut put it there.
    remembered: bool,
    /// The shortcut changed it: what shows is the user's choice, never fixed again on its own.
    chosen: bool,
}

/// A word typed while the last word's fix is still on its way: `on` is the keyboard each key
/// was typed on, since the fix switches keyboards meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Following {
    word: u64,
    on: Vec<usize>,
}

/// The keys typed after a word whose fix is still on its way. The fix deletes them too and types
/// them again on its keyboard, so typing on doesn't stop it (ADR 0009).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tail {
    pub keys: Vec<Key>,
    /// What they show now, each on the keyboard it was typed on.
    pub shown: String,
    /// What they show once typed again on the fix's keyboard.
    pub retyped: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum State {
    /// Nothing typed since a word boundary.
    #[default]
    Empty,
    /// A word being typed on one keyboard of the pair. `settled`: a word the shortcut chose,
    /// typed on after a Backspace; Space keeps it as it is. `reopened`: the serial of the last
    /// word, when Backspace took it back to type on. `following`: typed while that word's fix
    /// was on its way; `layout` is then the fix's keyboard, which the keys will show on.
    Typing {
        keys: Vec<Key>,
        layout: usize,
        settled: bool,
        reopened: Option<u64>,
        following: Option<Following>,
    },
    /// What's on screen is uncertain until the next word boundary: nothing is fixed.
    Skip,
    After(LastWord),
}

/// Follows what's typed; one per keyboard hook.
#[derive(Debug, Default)]
pub struct Engine {
    state: State,
    /// The serial of the last word that reached After.
    words: u64,
    /// The last word, set aside by the key of a shortcut pressed right after it, which may be
    /// Miftah's own (F9), with the shortcut that set it aside.
    aside: Option<(u32, LastWord)>,
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// A key that types something, on keyboard `layout` of the pair (`None` when the keyboard on
    /// is neither). It starts a word or adds to it; the last word is no longer next to the cursor
    /// after it. A word typed on two keyboards is skipped: its screen text can't be known. Keys
    /// typed while the last word's fix is on its way are the exception: the fix types them again
    /// on its own keyboard, whichever keyboard they were typed on.
    pub fn key(&mut self, key: Key, layout: Option<usize>) {
        self.aside = None;
        let Some(layout) = layout else {
            self.state = State::Skip;
            return;
        };
        match &mut self.state {
            State::Typing {
                keys,
                following: Some(following),
                ..
            } => {
                keys.push(key);
                following.on.push(layout);
            }
            State::Typing {
                keys, layout: word, ..
            } if *word == layout => keys.push(key),
            State::Typing { .. } | State::Skip => self.state = State::Skip,
            State::After(last) if last.pending => {
                let (word, shown) = (last.serial, last.shown);
                self.state = State::Typing {
                    keys: vec![key],
                    layout: shown,
                    settled: false,
                    reopened: None,
                    following: Some(Following {
                        word,
                        on: vec![layout],
                    }),
                };
            }
            State::Empty | State::After(_) => {
                self.state = State::Typing {
                    keys: vec![key],
                    layout,
                    settled: false,
                    reopened: None,
                    following: None,
                }
            }
        }
    }

    /// Backspace takes back the last key of the word. Right after a word, it deletes the space
    /// and the word is being typed again, as it shows. With no word in progress, it deletes text
    /// the engine didn't see: the next word is decided as usual, and the screen check makes sure
    /// it starts at a word start before anything is deleted (S40). Part of a key that typed
    /// several characters, like لا, leaves the screen uncertain, so the word is skipped; so does
    /// a Backspace while the last word's fix is on its way.
    pub fn backspace(&mut self, context: &Context<'_>) {
        self.aside = None;
        if matches!(self.state, State::Empty) {
            return;
        }
        if let State::After(last) = &mut self.state {
            self.state = State::Typing {
                keys: std::mem::take(&mut last.keys),
                layout: last.shown,
                settled: last.chosen,
                reopened: Some(last.serial),
                following: None,
            };
            return;
        }
        if let State::Typing {
            keys,
            layout,
            following: None,
            ..
        } = &mut self.state
        {
            let popped = keys.pop();
            let whole = popped.is_some_and(|key| {
                context.layouts[*layout]
                    .output(key.scan, key.layer)
                    .chars()
                    .count()
                    == 1
            });
            if whole {
                if keys.is_empty() {
                    self.state = State::Empty;
                }
                return;
            }
        }
        self.state = State::Skip;
    }

    /// Something ended the word other than Space: a click, another window, Enter, Tab, Esc, an
    /// arrow key or a lone Alt tap (S43, S44). Nothing is fixed, and nothing is undone later.
    pub fn reset(&mut self) {
        self.state = State::Empty;
        self.aside = None;
    }

    /// A key pressed with Ctrl, Alt or Win: a shortcut, maybe Miftah's own. `shortcut` names the
    /// key and the modifiers held with it. It ends the word like [`Engine::reset`], but the last
    /// word, if it's next to the cursor and no fix of it is on its way, is set aside: Miftah's
    /// shortcut, if that's what it was, finds it there (F9). The same shortcut again, held down,
    /// keeps it aside; anything else drops it.
    pub fn shortcut_key(&mut self, shortcut: u32) {
        if self.aside.as_ref().is_some_and(|(key, _)| *key == shortcut) {
            return;
        }
        self.aside = match std::mem::take(&mut self.state) {
            State::After(last) if !last.pending => Some((shortcut, last)),
            _ => None,
        };
    }

    /// A fix for `word` wasn't made, or not as expected: what the engine took to be on screen for
    /// that word is wrong, so it's dropped, and so is that word taken back with Backspace (its
    /// keys are uncertain until the next word boundary). A word typed while the fix was on its way
    /// shows as it was typed: on one keyboard, it goes on as any word; on both (the keyboard
    /// switched meanwhile), it's skipped.
    pub fn abandon(&mut self, word: u64) {
        match &mut self.state {
            State::After(last) if last.serial == word => self.state = State::Empty,
            State::Typing { reopened, .. } if *reopened == Some(word) => self.state = State::Skip,
            State::Typing {
                layout, following, ..
            } if following
                .as_ref()
                .is_some_and(|following| following.word == word) =>
            {
                let on = following
                    .take()
                    .map(|following| following.on)
                    .unwrap_or_default();
                match on.first() {
                    Some(&first) if on.iter().all(|&keyboard| keyboard == first) => *layout = first,
                    _ => self.state = State::Skip,
                }
            }
            _ => {}
        }
    }

    /// The fix of `word` went out but didn't show as expected (or went out only in part): what's
    /// on screen around it is unknown until the next word boundary, so that word is dropped and a
    /// word typed after it is skipped.
    pub fn unsure(&mut self, word: u64) {
        match &self.state {
            State::After(last) if last.serial == word => self.state = State::Empty,
            State::Typing {
                reopened,
                following,
                ..
            } if *reopened == Some(word)
                || following
                    .as_ref()
                    .is_some_and(|following| following.word == word) =>
            {
                self.state = State::Skip;
            }
            _ => {}
        }
    }

    /// The fix of `word` went out: its keys, and any typed since, show on its keyboard now.
    pub fn done(&mut self, word: u64) {
        match &mut self.state {
            State::After(last) if last.serial == word => last.pending = false,
            State::Typing { following, .. }
                if following
                    .as_ref()
                    .is_some_and(|following| following.word == word) =>
            {
                *following = None;
            }
            _ => {}
        }
    }

    /// Space (F8): decides on the word just typed, and returns the fix to make, if any. The fix is
    /// carried out once the space has reached the app: after the keyboard hook has returned. A
    /// word finished while the last word's fix is still on its way is mixed: both are let go.
    pub fn space(&mut self, context: &Context<'_>) -> Option<Replace> {
        self.aside = None;
        let State::Typing {
            keys,
            layout,
            settled,
            following: None,
            ..
        } = std::mem::take(&mut self.state)
        else {
            return None;
        };
        let other = 1 - layout;
        let typed = text(&keys, &context.layouts[layout]);
        let converted = text(&keys, &context.layouts[other]);
        let fix = !settled && should_fix(&keys, &typed, &converted, layout, context);
        self.words += 1;
        let word = self.words;
        self.state = State::After(LastWord {
            serial: word,
            keys: keys.clone(),
            typed: layout,
            shown: if fix { other } else { layout },
            fixed: fix,
            pending: fix,
            remembered: false,
            chosen: settled,
        });
        fix.then(|| Replace {
            word,
            expect: typed + " ",
            layout: other,
            keys,
            text: converted + " ",
            remember: None,
            forget: None,
        })
    }

    /// The shortcut with nothing selected (F9), while the last word is still next to the cursor:
    /// it flips the word to the other keyboard. A fix that's undone puts the typed word in My
    /// words, so it isn't fixed again (S42); flipping it back takes it out again. It works only on
    /// the word its own key set aside ([`Engine::shortcut_key`]), and only if nothing happened
    /// since: never on a word typed after it.
    pub fn shortcut(&mut self, context: &Context<'_>) -> Option<Replace> {
        let (_, aside) = self.aside.take()?;
        if !matches!(self.state, State::Empty) {
            return None;
        }
        self.state = State::After(aside);
        let State::After(last) = &mut self.state else {
            return None;
        };
        let from = last.shown;
        let to = 1 - from;
        let shown = text(&last.keys, &context.layouts[from]);
        let new = text(&last.keys, &context.layouts[to]);
        // Deleting or typing a mark past the first character wasn't tested (ADR 0008): the word
        // is left for the user to select and convert, and nothing here changes.
        if has_inner_mark(&shown) || has_inner_mark(&new) {
            return None;
        }
        let typed = text(&last.keys, &context.layouts[last.typed]);
        let showing_typed = to == last.typed;
        let (remember, forget) = match (last.fixed, showing_typed, last.remembered) {
            (true, true, false) => (Some(typed), None),
            (true, false, true) => (None, Some(typed)),
            _ => (None, None),
        };
        last.remembered = last.fixed && showing_typed;
        last.shown = to;
        last.chosen = true;
        last.pending = true;
        Some(Replace {
            word: last.serial,
            expect: shown + " ",
            layout: to,
            keys: last.keys.clone(),
            text: new + " ",
            remember,
            forget,
        })
    }
}

impl Engine {
    /// The word just before the cursor, if it's still there: a [`Replace`] about another word, or
    /// one made before a key moved the cursor on, must not be sent.
    pub fn last_word(&self) -> Option<u64> {
        match &self.state {
            State::After(last) => Some(last.serial),
            _ => None,
        }
    }

    /// While the fix of `word` is on its way, the keys typed since its Space (none yet, or the
    /// word being typed after it); `None` once anything else happened, which lets the fix go.
    ///
    /// Two kinds of key let it go too. A key that types a mark: deleting marks wasn't tested
    /// (ADR 0008). And a key that types a different number of characters on the two keyboards
    /// (`b`: `لا` or `b`): which keyboard the app typed it on can't be known for sure (it may
    /// read the key only after a switch, Miftah's or the user's Alt+Shift), and with it how many
    /// characters it left (ADR 0009).
    pub fn tail(&self, word: u64, layouts: &[Layout; 2]) -> Option<Tail> {
        match &self.state {
            State::After(last) if last.serial == word && last.pending => Some(Tail::default()),
            State::Typing {
                keys,
                layout,
                following: Some(following),
                ..
            } if following.word == word => {
                let mut shown = String::new();
                for (key, &on) in keys.iter().zip(&following.on) {
                    let [first, second] = layouts
                        .each_ref()
                        .map(|layout| layout.output(key.scan, key.layer));
                    if first.chars().count() != second.chars().count() {
                        return None;
                    }
                    shown.push_str(layouts[on].output(key.scan, key.layer));
                }
                let retyped = text(keys, &layouts[*layout]);
                (!shown.chars().chain(retyped.chars()).any(is_mark)).then(|| Tail {
                    keys: keys.clone(),
                    shown,
                    retyped,
                })
            }
            _ => None,
        }
    }
}

/// Whether `c` is a combining mark: Arabic harakat and the like, which apps may delete together
/// with the letter before them (ADR 0008).
pub fn is_mark(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0300..=0x036F
            | 0x0483..=0x0489
            | 0x0591..=0x05BD
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0670
            | 0x06D6..=0x06DC
            | 0x06DF..=0x06E4
            | 0x06E7..=0x06E8
            | 0x06EA..=0x06ED
            | 0x08D3..=0x08FF
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE20..=0xFE2F
    )
}

/// Whether `text` has a mark past its first character.
pub fn has_inner_mark(text: &str) -> bool {
    text.chars().skip(1).any(is_mark)
}

/// What `keys` type on `layout`.
fn text(keys: &[Key], layout: &Layout) -> String {
    keys.iter()
        .map(|key| layout.output(key.scan, key.layer))
        .collect()
}

/// How many times more common the other reading of a known word must be for it to be fixed:
/// `ه` (rank 3,395 in Arabic) typed for `i` (rank 1). Measured on the shipped packs (ADR 0009):
/// at 1,000 only words of three letters or fewer flip, and those are slips; below it, real words
/// like `uk` and `id` would turn into Arabic. Ranks count from 0, so each is taken one higher.
const FAR_MORE_COMMON: u64 = 1000;

/// How many times more common the other reading must be when the typed letters have punctuation
/// before or after them that types letters on the other keyboard: `uk;` (rank 7,368 in English)
/// typed for `عنك` (rank 391). Measured on the shipped packs (ADR 0010): at 10 only abbreviations
/// and stray tokens flip (`tm,`, `dvd]`), while words with punctuation around them (`of.`, `hi,`,
/// `` `if ``) stay as typed.
const MORE_COMMON: u64 = 10;

/// A single letter with punctuation, punctuation alone, or letters joined by it, is weighed as no
/// more common than this rank, however common its parts: it's fixed only into a word more common
/// than that. The packs hold rare short words (`أز`, rank 82,186) that would turn initials like
/// `H.` into Arabic, and code like `k,v` into `نور`, while the words meant are among the most
/// common (`هو` 19, `لك` 35, `أو` 54). Measured on the shipped packs (ADR 0010).
const MOST_COMMON: u32 = 5000;

/// Stretches the letter before it. The packs drop it in lookups, so a reading with one could
/// match a word it isn't.
const TATWEEL: char = '\u{0640}';

/// The typed text as a word of its own language: the rank of its letters, and how many times more
/// common the other reading must be to fix it anyway. Letters alone (`id`) take
/// [`FAR_MORE_COMMON`], and letters with punctuation before or after them (`uk;`, `yes,`) take
/// [`MORE_COMMON`]. A single letter with punctuation (`g;`, typed for `لك`), punctuation alone, and
/// letters joined by punctuation (`` i`h ``, for `هذا`, or `k,v`) are no word as such: they're
/// weighed as the packs split them (`i` and `h`), but never as more common than rank
/// [`MOST_COMMON`]. Joined letters that the pack doesn't all know make no word (`ugd;l`, for
/// `عليكم`).
///
/// That's for punctuation typed without Shift, the keys where Arabic 101 has letters on US.
/// Punctuation typed with Shift, like Arabic 101's `،` and `/`, reads as a capital on US, which
/// no word ends with (`م/` would read as `lL`): the text is then looked up as the packs split it,
/// with [`FAR_MORE_COMMON`] (ADR 0009).
fn as_typed(
    keys: &[Key],
    typed: &str,
    layout: &Layout,
    lexicon: &dyn Lexicon,
) -> Option<(u32, u64)> {
    let shifted_punctuation = keys.iter().any(|key| {
        key.layer == Layer::Shift
            && !layout
                .output(key.scan, key.layer)
                .chars()
                .all(char::is_alphabetic)
    });
    if shifted_punctuation {
        return lexicon.rank(typed).map(|rank| (rank, FAR_MORE_COMMON));
    }
    let letters = typed.trim_matches(|c: char| !c.is_alphabetic());
    let joined = !letters.chars().all(char::is_alphabetic);
    if !joined && letters.len() == typed.len() {
        return lexicon.rank(letters).map(|rank| (rank, FAR_MORE_COMMON));
    }
    if !joined && letters.chars().count() >= 2 {
        return lexicon.rank(letters).map(|rank| (rank, MORE_COMMON));
    }
    match lexicon.rank(letters) {
        Some(rank) => Some((rank.max(MOST_COMMON), 1)),
        None if !joined => Some((MOST_COMMON, 1)),
        None => None,
    }
}

/// The F8 decision. Only a word that would be fixed for certain: every key types something on
/// both keyboards, it's long enough, not in My words, not a word in its own language unless the
/// other reading is more common by the margin [`as_typed`] gives, and on the other keyboard a
/// known word made only of letters the current keyboard can't type. That word can't start with a
/// mark, nor hold a tatweel, which the packs drop in lookups: Shift with `A` types a kasra on
/// Arabic 101, so `A.` would read as `ز`, and Shift with `J` a tatweel (`,J` as `و`).
fn should_fix(
    keys: &[Key],
    typed: &str,
    converted: &str,
    current: usize,
    context: &Context<'_>,
) -> bool {
    let other = 1 - current;
    let Some(other_rank) = context.lexicons[other].rank(converted) else {
        return false;
    };
    keys.iter().all(|key| {
        context
            .layouts
            .iter()
            .all(|layout| !layout.output(key.scan, key.layer).is_empty())
    }) && converted.chars().count() >= context.shortest
        && !has_inner_mark(typed)
        && !has_inner_mark(converted)
        && converted.chars().next().is_some_and(|c| !is_mark(c))
        && !converted.contains(TATWEEL)
        && !(context.keep)(typed)
        && as_typed(
            keys,
            typed,
            &context.layouts[current],
            context.lexicons[current],
        )
        .is_none_or(|(typed_rank, margin)| {
            (u64::from(other_rank) + 1) * margin < u64::from(typed_rank) + 1
        })
        && converted
            .chars()
            .all(|c| c.is_alphabetic() && !context.layouts[current].can_type(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::tests::us_and_arabic;
    use crate::lexicon::{self, Manifest, WordList};

    /// A word list that knows a few words.
    struct Words(&'static [&'static str]);

    impl Lexicon for Words {
        fn rank(&self, word: &str) -> Option<u32> {
            let word = word.to_lowercase();
            self.0
                .iter()
                .position(|known| *known == word)
                .and_then(|index| u32::try_from(index).ok())
        }
    }

    const ENGLISH: Words = Words(&["hello", "the", "but", "queen"]);
    const ARABIC: Words = Words(&["مرحبا", "السلام"]);

    struct Setup {
        layouts: [Layout; 2],
        keep: Box<dyn Fn(&str) -> bool>,
    }

    impl Setup {
        fn new() -> Self {
            Self::with_my_words(&[])
        }

        fn with_my_words(words: &'static [&'static str]) -> Self {
            Self {
                layouts: us_and_arabic(),
                keep: Box::new(move |word| words.contains(&word)),
            }
        }

        fn context(&self) -> Context<'_> {
            Context {
                layouts: &self.layouts,
                lexicons: [&ENGLISH, &ARABIC],
                keep: &*self.keep,
                shortest: 2,
            }
        }

        /// The keys that type `text` on keyboard `layout`.
        fn keys(&self, text: &str, layout: usize) -> Vec<Key> {
            self.layouts[layout]
                .keys_for(text)
                .expect(text)
                .into_iter()
                .map(|(scan, layer)| Key { scan, layer })
                .collect()
        }

        /// Presses the keys that type `text` on keyboard `layout`.
        fn press(&self, engine: &mut Engine, text: &str, layout: usize) {
            for key in self.keys(text, layout) {
                engine.key(key, Some(layout));
            }
        }

        /// Types `text` on keyboard `layout`, then Space.
        fn type_word(&self, engine: &mut Engine, text: &str, layout: usize) -> Option<Replace> {
            self.press(engine, text, layout);
            engine.space(&self.context())
        }
    }

    #[test]
    fn s40_a_word_typed_in_the_wrong_layout_is_fixed_on_space() {
        let setup = Setup::new();
        let fix = setup
            .type_word(&mut Engine::new(), "lvpfh", 0)
            .expect("fixed");
        assert_eq!(fix.expect, "lvpfh ", "checked on screen first");
        assert_eq!(fix.erase(), 6, "the word and its space");
        assert_eq!(fix.layout, 1, "Arabic");
        assert_eq!(fix.text, "مرحبا ");
        assert_eq!(fix.keys, setup.keys("lvpfh", 0), "the same keys, replayed");
        assert_eq!((fix.remember, fix.forget), (None, None));
    }

    #[test]
    fn s40_english_typed_on_the_arabic_keyboard_is_fixed_too() {
        let setup = Setup::new();
        let fix = setup
            .type_word(&mut Engine::new(), "اثممخ", 1)
            .expect("fixed");
        assert_eq!((fix.layout, fix.text.as_str()), (0, "hello "));
    }

    #[test]
    fn s40_lam_alef_and_marks_are_counted_as_typed() {
        let setup = Setup::new();
        // B types لا on Arabic 101: "but" typed there is four characters.
        let fix = setup
            .type_word(&mut Engine::new(), "لاعف", 1)
            .expect("fixed");
        assert_eq!((fix.expect.as_str(), fix.erase()), ("لاعف ", 5));
        assert_eq!(fix.text, "but ");
        // Shift+Q types a fatha there: "Queen" starts with it, and the app checks it too.
        let queen = setup.keys("Queen", 0);
        let mut engine = Engine::new();
        for key in &queen {
            engine.key(*key, Some(1));
        }
        let fix = engine.space(&setup.context()).expect("fixed");
        assert_eq!(fix.expect, text(&queen, &setup.layouts[1]) + " ");
        assert_eq!(fix.text, "Queen ");
    }

    #[test]
    fn s41_correct_words_are_left_alone() {
        let setup = Setup::new();
        assert_eq!(setup.type_word(&mut Engine::new(), "hello", 0), None);
        assert_eq!(setup.type_word(&mut Engine::new(), "مرحبا", 1), None);
        assert_eq!(
            setup.type_word(&mut Engine::new(), "qwzx", 0),
            None,
            "a word in neither language is left as typed"
        );
    }

    #[test]
    fn s47_a_word_in_my_words_is_never_fixed() {
        let setup = Setup::with_my_words(&["lvpfh"]);
        assert_eq!(setup.type_word(&mut Engine::new(), "lvpfh", 0), None);
    }

    #[test]
    fn short_words_words_with_digits_and_keys_that_type_nothing_are_left_alone() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "lvpfh", 0);
        let context = Context {
            shortest: 6,
            ..setup.context()
        };
        assert_eq!(engine.space(&context), None, "مرحبا has 5 letters");
        assert_eq!(setup.type_word(&mut Engine::new(), "lvpfh1", 0), None);

        let mut engine = Engine::new();
        setup.press(&mut engine, "lvpf", 0);
        let nothing = Key {
            scan: 0x01, // Esc: not on the key map, types nothing
            layer: Layer::Normal,
        };
        engine.key(nothing, Some(0));
        setup.press(&mut engine, "h", 0);
        assert_eq!(engine.space(&setup.context()), None);
    }

    #[test]
    fn s49_words_with_a_mark_past_the_first_character_are_left_alone() {
        let setup = Setup::new();
        // Shift+Q types a fatha on Arabic 101: lQvpfh would become مَرحبا.
        let mut engine = Engine::new();
        setup.press(&mut engine, "l", 0);
        engine.key(setup.keys("Q", 0)[0], Some(0));
        setup.press(&mut engine, "vpfh", 0);
        assert_eq!(engine.space(&setup.context()), None);

        // A kept word whose other reading has one: the shortcut does nothing and changes nothing.
        let mut engine = Engine::new();
        setup.press(&mut engine, "h", 0);
        engine.key(setup.keys("E", 0)[0], Some(0));
        setup.press(&mut engine, "llo", 0);
        assert_eq!(
            engine.space(&setup.context()),
            None,
            "hEllo is a known word"
        );
        let word = engine.last_word();
        assert_eq!(press_shortcut(&mut engine, &setup.context()), None);
        assert_eq!(engine.last_word(), word, "still the last word");

        assert!(has_inner_mark("مَرحبا") && !has_inner_mark("\u{64E}عثثى"));
    }

    #[test]
    fn a_keyboard_outside_the_pair_skips_the_word() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "lvp", 0);
        engine.key(setup.keys("f", 0)[0], None);
        setup.press(&mut engine, "h", 0);
        assert_eq!(engine.space(&setup.context()), None);
        assert_eq!(
            press_shortcut(&mut engine, &setup.context()),
            None,
            "nothing to undo"
        );
    }

    #[test]
    fn s43_a_keyboard_change_mid_word_skips_the_word() {
        // b on US, then Alt+Shift, then "est" on Arabic: the screen has bثسف, not لاثسف.
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "b", 0);
        setup.press(&mut engine, "ثسف", 1);
        assert_eq!(engine.space(&setup.context()), None);
        let fix = setup.type_word(&mut engine, "lvpfh", 0);
        assert!(fix.is_some(), "the next word is handled again");
    }

    #[test]
    fn s43_a_reset_mid_word_starts_a_new_word() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "xyz", 0);
        engine.reset();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(fix.expect, "lvpfh ", "only the word typed after the reset");
    }

    #[test]
    fn s49_a_stopped_fix_drops_its_word_and_keeps_the_next() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let first = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.abandon(first.word);
        assert_eq!(engine.last_word(), None, "the word is dropped");
        assert_eq!(
            press_shortcut(&mut engine, &setup.context()),
            None,
            "nothing to undo"
        );

        // A key came before the fix went out: the word typed after it is still followed.
        let first = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "lvpf", 0);
        engine.abandon(first.word);
        let next = setup
            .type_word(&mut engine, "h", 0)
            .expect("the next word fixed");
        assert_eq!(next.expect, "lvpfh ");
        engine.done(next.word);

        // Taken back with Backspace before the fix went out: what shows is uncertain.
        let first = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.backspace(&setup.context());
        engine.abandon(first.word);
        assert_eq!(engine.space(&setup.context()), None);

        // Stopped once the keyboard had switched: the next word is on both keyboards, so skipped.
        let first = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "l", 0);
        setup.press(&mut engine, "ر", 1);
        engine.abandon(first.word);
        assert_eq!(engine.space(&setup.context()), None);

        // A stop about an older word changes nothing.
        let second = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.abandon(first.word);
        assert_eq!(engine.last_word(), Some(second.word));
    }

    #[test]
    fn s40_keys_typed_while_a_fix_is_on_its_way_are_typed_again_with_it() {
        let setup = Setup::new();
        let layouts = &setup.layouts;
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(
            engine.tail(fix.word, layouts),
            Some(Tail::default()),
            "nothing typed yet"
        );

        // Two keys before the keyboard switched, one after.
        setup.press(&mut engine, "lv", 0);
        setup.press(&mut engine, "ح", 1);
        let tail = engine.tail(fix.word, layouts).expect("still on its way");
        assert_eq!(tail.keys, setup.keys("lvp", 0));
        assert_eq!((tail.shown.as_str(), tail.retyped.as_str()), ("lvح", "مرح"));

        // Sent: the word goes on in Arabic, and Space keeps it.
        engine.done(fix.word);
        assert_eq!(engine.tail(fix.word, layouts), None);
        setup.press(&mut engine, "با", 1);
        assert_eq!(engine.space(&setup.context()), None, "مرحبا is a word");
    }

    #[test]
    fn s49_anything_but_a_key_lets_a_fix_on_its_way_go() {
        let setup = Setup::new();
        let layouts = &setup.layouts;
        let mut engine = Engine::new();

        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "lv", 0);
        engine.backspace(&setup.context());
        assert_eq!(engine.tail(fix.word, layouts), None, "Backspace");
        engine.reset();

        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "lv", 0);
        assert_eq!(engine.space(&setup.context()), None, "both words let go");
        assert_eq!(engine.tail(fix.word, layouts), None, "Space");

        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.reset();
        assert_eq!(engine.tail(fix.word, layouts), None, "a click");

        // Shift+Q on the Arabic keyboard types a fatha: deleting marks wasn't tested.
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "\u{64E}", 1);
        assert_eq!(engine.tail(fix.word, layouts), None, "a mark");
    }

    #[test]
    fn s49_a_key_whose_length_depends_on_the_keyboard_lets_a_fix_on_its_way_go() {
        // اثممخ typed for hello, then b on the Arabic keyboard before the switch: it shows لا,
        // or b if the app reads it after the switch, so the Backspaces can't be counted.
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "اثممخ", 1).expect("fixed");
        let b = Key {
            scan: 0x30,
            layer: Layer::Normal,
        };
        engine.key(b, Some(1));
        assert_eq!(engine.tail(fix.word, &setup.layouts), None);

        // Seen on the new keyboard it's no surer: Alt+Shift may switch back meanwhile.
        engine.reset();
        let fix = setup.type_word(&mut engine, "اثممخ", 1).expect("fixed");
        engine.key(b, Some(0));
        assert_eq!(engine.tail(fix.word, &setup.layouts), None);

        // Shift with g and t too: لأ and لإ on Arabic, G and T on US.
        for scan in [0x22, 0x14] {
            engine.reset();
            let fix = setup.type_word(&mut engine, "اثممخ", 1).expect("fixed");
            let key = Key {
                scan,
                layer: Layer::Shift,
            };
            engine.key(key, Some(0));
            assert_eq!(engine.tail(fix.word, &setup.layouts), None, "{scan:#x}");
        }

        // A key of the same length on both is carried, whichever keyboard it's seen on.
        engine.reset();
        let fix = setup.type_word(&mut engine, "اثممخ", 1).expect("fixed");
        engine.key(setup.keys("t", 0)[0], Some(1));
        let tail = engine.tail(fix.word, &setup.layouts).expect("carried");
        assert_eq!((tail.shown.as_str(), tail.retyped.as_str()), ("ف", "t"));
    }

    #[test]
    fn s49_a_fix_that_went_out_wrong_skips_the_next_word() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "lv", 0);
        engine.unsure(fix.word);
        setup.press(&mut engine, "pfh", 0);
        assert_eq!(
            engine.space(&setup.context()),
            None,
            "what shows is unknown"
        );

        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.unsure(fix.word);
        assert_eq!(engine.last_word(), None, "the word is dropped");
    }

    /// A word list with set ranks.
    struct Ranked(&'static [(&'static str, u32)]);

    impl Lexicon for Ranked {
        fn rank(&self, word: &str) -> Option<u32> {
            let word = word.to_lowercase();
            self.0
                .iter()
                .find(|(known, _)| *known == word)
                .map(|&(_, rank)| rank)
        }
    }

    #[test]
    fn s41_a_known_word_is_fixed_when_the_other_reading_is_far_more_common() {
        let setup = Setup::new();
        // Ranks from the shipped packs.
        let english = Ranked(&[("i", 1), ("a", 4), ("id", 2538)]);
        let arabic = Ranked(&[("ه", 3395), ("ش", 9552), ("هي", 49)]);
        let keep = |_: &str| false;
        let context = Context {
            layouts: &setup.layouts,
            lexicons: [&english, &arabic],
            keep: &keep,
            shortest: 1,
        };
        let mut engine = Engine::new();
        for (typed, fixed) in [("ه", "i "), ("ش", "a ")] {
            setup.press(&mut engine, typed, 1);
            let fix = engine.space(&context).expect(typed);
            assert_eq!(fix.text, fixed);
            engine.done(fix.word);
        }
        // هي is only 52 times more common than id: id stays.
        setup.press(&mut engine, "id", 0);
        assert_eq!(engine.space(&context), None);
    }

    /// A word list as the packs make it, with a shipped manifest's normalization: punctuation
    /// splits words, as in the frequency lists. Each word's rank is its place in `words`.
    fn pack(manifest: &str, words: &[&str]) -> WordList<Vec<u8>> {
        let manifest: Manifest = serde_json::from_str(manifest).expect("manifest");
        let bytes = lexicon::build(&manifest.normalization, words.iter().copied(), usize::MAX)
            .expect("word file builds");
        WordList::new(manifest.normalization, bytes).expect("word file")
    }

    /// `words`, then `count` made-up words of four of `letters`, then `last`: `last` comes
    /// `count` places further down the ranks.
    fn ranked(words: &[&str], letters: &str, count: usize, last: &[&str]) -> Vec<String> {
        let letters: Vec<char> = letters.chars().collect();
        let made_up = (0..count).map(|n| {
            (0..4)
                .map(|place| letters[n / letters.len().pow(place) % letters.len()])
                .collect()
        });
        let words = words.iter().map(|&word| word.to_owned());
        let last = last.iter().map(|&word| word.to_owned());
        words.chain(made_up).chain(last).collect()
    }

    const ENGLISH_PACK: &str = include_str!("../../../packs/en/manifest.json");
    const ARABIC_PACK: &str = include_str!("../../../packs/ar/manifest.json");

    /// The F8 decision on `typed`, typed on keyboard `layout`, with these word lists.
    fn decide(
        setup: &Setup,
        lexicons: [&dyn Lexicon; 2],
        typed: &str,
        layout: usize,
    ) -> Option<String> {
        let keep = |_: &str| false;
        let context = Context {
            layouts: &setup.layouts,
            lexicons,
            keep: &keep,
            shortest: 2,
        };
        let mut engine = Engine::new();
        setup.press(&mut engine, typed, layout);
        engine.space(&context).map(|fix| fix.text)
    }

    #[test]
    fn s40_arabic_letters_on_punctuation_keys_are_fixed() {
        let setup = Setup::new();
        // The packs split words at punctuation: `g;` was looked up as `g`, a known English word,
        // and kept (ADR 0010). `hk` is a rare English token, far behind `كان`.
        let english = ranked(&["i", "g", "h", "k"], "qxzjvwpbcf", 40, &["hk"]);
        let english = pack(
            ENGLISH_PACK,
            &english.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let arabic = pack(ARABIC_PACK, &["هذا", "لك", "كان", "لكن"]);
        for (typed, fixed) in [
            ("i`h", "هذا "),
            ("g;", "لك "),
            (";hk", "كان "),
            ("g;k", "لكن "),
        ] {
            assert_eq!(
                decide(&setup, [&english, &arabic], typed, 0).as_deref(),
                Some(fixed),
                "{typed}"
            );
        }
    }

    #[test]
    fn s40_a_word_known_by_its_pieces_is_fixed() {
        // حلالك isn't in the pack; حلال + ك is (ADR 0011).
        let setup = Setup::new();
        let english = pack(ENGLISH_PACK, &["the"]);
        let arabic = pack(ARABIC_PACK, &["حلال", "كتاب", "مدرسة"]);
        let lexicons: [&dyn Lexicon; 2] = [&english, &arabic];
        for (typed, fixed) in [
            ("pghg;", "حلالك "),
            (",;jhf;", "وكتابك "),
            ("fl]vsj;l", "بمدرستكم "),
        ] {
            assert_eq!(
                decide(&setup, lexicons, typed, 0).as_deref(),
                Some(fixed),
                "{typed}"
            );
        }
    }

    #[test]
    fn s41_a_word_known_by_its_pieces_ranks_past_the_pack() {
        // `thigh;` reads as فاهلاك, ف + اهلا + ك. اهلا is far more common than thigh, but فاهلاك
        // ranks past every listed word, so thigh followed by a semicolon stays.
        let setup = Setup::new();
        let english = ranked(&[], "qxzjvwpbcf", 20, &["thigh"]);
        let english = pack(
            ENGLISH_PACK,
            &english.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let arabic = ranked(&["اهلا"], "ضصثقفغعخحج", 5000, &[]);
        let arabic = pack(
            ARABIC_PACK,
            &arabic.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        assert_eq!(decide(&setup, [&english, &arabic], "thigh;", 0), None);
        // فاهلاك is still a word: with thigh unknown, thigh; is fixed to it.
        let unknown = pack(ENGLISH_PACK, &["the"]);
        assert_eq!(
            decide(&setup, [&unknown, &arabic], "thigh;", 0).as_deref(),
            Some("فاهلاك ")
        );
    }

    #[test]
    fn s41_a_typed_word_known_by_its_pieces_reads_as_a_word() {
        // folds typed on Arabic shows بخميس (on Thursday), ب + خميس: a word, though only by its
        // pieces. folds isn't 1,000 times more common than the end of the Arabic list, so it stays
        // (ADR 0011).
        let setup = Setup::new();
        let english = ranked(&[], "qxzjvwpbcf", 20, &["folds"]);
        let english = pack(
            ENGLISH_PACK,
            &english.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let arabic = ranked(&["خميس"], "ضصثقفغعخحج", 5000, &[]);
        let arabic = pack(
            ARABIC_PACK,
            &arabic.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        assert_eq!(decide(&setup, [&english, &arabic], "بخميس", 1), None);
    }

    #[test]
    fn s41_a_word_with_punctuation_around_it_stays_unless_the_other_reading_is_more_common() {
        let setup = Setup::new();
        let english = pack(
            ENGLISH_PACK,
            &[
                "i", "of", "hi", "if", "the", "you", "and", "to", "it", "that", "uk", "we", "me",
                "he", "she", "they", "was", "for", "on", "lu",
            ],
        );
        let arabic = pack(ARABIC_PACK, &["عنك", "معك", "هو", "خبز", "اهو", "ذهب"]);
        let lexicons: [&dyn Lexicon; 2] = [&english, &arabic];
        // معك (rank 1) is only ten times more common than lu (rank 19), not more.
        for typed in ["of.", "hi,", "`if", "lu;"] {
            assert_eq!(decide(&setup, lexicons, typed, 0), None, "{typed}");
        }
        // عنك (rank 0) is eleven times more common than uk (rank 10).
        assert_eq!(decide(&setup, lexicons, "uk;", 0).as_deref(), Some("عنك "));
        // A single letter with punctuation is no word: هو is common enough.
        assert_eq!(decide(&setup, lexicons, "i,", 0).as_deref(), Some("هو "));
    }

    #[test]
    fn s41_initials_stay() {
        let setup = Setup::new();
        let english = pack(ENGLISH_PACK, &["a", "j", "w", "e", "h", "eh"]);
        // أز is a rare short word, past the most common 5,000.
        let arabic = ranked(&["ز", "او", "و"], "ضصثقفغعخحج", 5000, &["أز"]);
        let arabic = pack(
            ARABIC_PACK,
            &arabic.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let lexicons: [&dyn Lexicon; 2] = [&english, &arabic];
        // Shift types a haraka with A, W and E, and a tatweel with J: `ِز` would be looked up as ز,
        // and `وـ` as و.
        for typed in ["A.", "J.", "W.", "Eh,", "H.", ",J"] {
            assert_eq!(decide(&setup, lexicons, typed, 0), None, "{typed}");
        }
        assert_eq!(decide(&setup, lexicons, "H,", 0).as_deref(), Some("أو "));
    }

    #[test]
    fn s41_letters_joined_by_punctuation_stay_unless_the_other_reading_is_common() {
        let setup = Setup::new();
        let english = pack(ENGLISH_PACK, &["i", "j", "k", "s", "t", "v"]);
        // سوف is among the most common 5,000; نور and هوت aren't.
        let arabic = ranked(&["سوف"], "ضصثقفغعخحج", 5000, &["نور", "هوت"]);
        let arabic = pack(
            ARABIC_PACK,
            &arabic.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let lexicons: [&dyn Lexicon; 2] = [&english, &arabic];
        // `for k,v in` and `for i,j in`, in code.
        for typed in ["k,v", "i,j"] {
            assert_eq!(decide(&setup, lexicons, typed, 0), None, "{typed}");
        }
        assert_eq!(decide(&setup, lexicons, "s,t", 0).as_deref(), Some("سوف "));
    }

    #[test]
    fn s41_punctuation_alone_is_fixed_only_into_a_common_word() {
        let setup = Setup::new();
        let english = pack(ENGLISH_PACK, &["the"]);
        let arabic = ranked(&["جد"], "ضصثقفغعخحج", 4999, &["وو"]);
        let arabic = pack(
            ARABIC_PACK,
            &arabic.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let lexicons: [&dyn Lexicon; 2] = [&english, &arabic];
        assert_eq!(decide(&setup, lexicons, "[]", 0).as_deref(), Some("جد "));
        assert_eq!(decide(&setup, lexicons, ",,", 0), None);
    }

    #[test]
    fn s40_joined_letters_the_pack_doesnt_all_know_are_no_word() {
        let setup = Setup::new();
        // `ugd` isn't English, so `ugd;l` is fixed into عليكم however rare that is.
        let english = pack(ENGLISH_PACK, &["l"]);
        let arabic = ranked(&[], "ضصثقفغعخحج", 5000, &["عليكم"]);
        let arabic = pack(
            ARABIC_PACK,
            &arabic.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        assert_eq!(
            decide(&setup, [&english, &arabic], "ugd;l", 0).as_deref(),
            Some("عليكم ")
        );
    }

    #[test]
    fn s41_arabic_with_its_own_punctuation_stays() {
        let setup = Setup::new();
        let english = pack(ENGLISH_PACK, &["ll"]);
        let arabic = pack(ARABIC_PACK, &["م"]);
        // Arabic 101 types `/` with Shift, on the key of a US capital: `م/` (Eng.) reads as `lL`,
        // and is weighed as the packs read it, as `م`.
        assert_eq!(decide(&setup, [&english, &arabic], "م/", 1), None);
    }

    #[test]
    fn s44_a_word_ended_by_enter_is_not_fixed() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "lvpfh", 0);
        engine.reset();
        assert_eq!(engine.space(&setup.context()), None);
    }

    #[test]
    fn backspace_edits_the_word_being_typed() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "lvpfx", 0);
        engine.backspace(&setup.context());
        let fix = setup.type_word(&mut engine, "h", 0).expect("lvpfh fixed");
        assert_eq!(fix.expect, "lvpfh ");
    }

    #[test]
    fn backspace_into_a_key_that_typed_two_characters_skips_the_word() {
        // One Backspace leaves ل of لا on screen: اثممل, then خ. Taking back the whole key would
        // read اثممخ, hello.
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.press(&mut engine, "اثمملا", 1);
        engine.backspace(&setup.context());
        assert_eq!(setup.type_word(&mut engine, "خ", 1), None);
        assert!(
            setup.type_word(&mut engine, "lvpfh", 0).is_some(),
            "a space ends the skip"
        );
    }

    #[test]
    fn s40_a_word_typed_after_a_backspace_is_decided_as_usual() {
        // A Backspace with no word in progress (a line cleared, say) deleted text the engine
        // didn't see. The word typed next is decided as usual; before anything is deleted, the
        // screen check makes sure it starts at a word start, not glued to what's left.
        let setup = Setup::new();
        let mut engine = Engine::new();
        engine.backspace(&setup.context());
        engine.backspace(&setup.context());
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(fix.expect, "lvpfh ");
    }

    #[test]
    fn backspace_over_the_space_goes_back_into_the_word_as_it_shows() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        assert_eq!(
            setup.type_word(&mut engine, "lvpf", 0),
            None,
            "مرحب isn't a word"
        );
        engine.backspace(&setup.context());
        let fix = setup
            .type_word(&mut engine, "h", 0)
            .expect("lvpf typed on: lvpfh");
        assert_eq!(fix.expect, "lvpfh ");

        // After a fix the word shows in Arabic: Space after the Backspace finds مرحبا, a word,
        // rather than fixing lvpfh again.
        let mut engine = Engine::new();
        setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.backspace(&setup.context());
        assert_eq!(engine.space(&setup.context()), None, "مرحبا shows");

        // So it goes on in Arabic.
        let mut engine = Engine::new();
        setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.backspace(&setup.context());
        engine.key(setup.keys("x", 0)[0], Some(0));
        assert_eq!(
            engine.space(&setup.context()),
            None,
            "typed on two keyboards"
        );
    }

    #[test]
    fn a_word_the_shortcut_chose_keeps_that_choice_when_edited() {
        // hello kept, flipped to اثممخ by the shortcut, then Backspace and Space: not fixed back.
        let setup = Setup::new();
        let mut engine = Engine::new();
        assert_eq!(setup.type_word(&mut engine, "hello", 0), None);
        press_shortcut(&mut engine, &setup.context()).expect("converted");
        engine.backspace(&setup.context());
        assert_eq!(engine.space(&setup.context()), None);
        assert!(engine.last_word().is_some(), "still the last word");
        engine.backspace(&setup.context());
        assert_eq!(
            engine.space(&setup.context()),
            None,
            "still the user's choice"
        );
    }

    #[test]
    fn a_replace_names_its_word_and_goes_stale_once_typing_moves_on() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(engine.last_word(), Some(fix.word));
        // The shortcut while the fix is on its way lets it go: s49 below.
        engine.done(fix.word);
        let undo = press_shortcut(&mut engine, &setup.context()).expect("undo");
        assert_eq!(undo.word, fix.word, "the same word");
        assert_eq!(
            engine.tail(undo.word, &setup.layouts),
            Some(Tail::default()),
            "the undo is on its way like any fix"
        );
        engine.done(undo.word);
        setup.press(&mut engine, "x", 0);
        assert_eq!(engine.last_word(), None, "the cursor moved on");
        assert_eq!(engine.space(&setup.context()), None, "x is kept");
        let next = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_ne!(next.word, fix.word);
    }

    #[test]
    fn a_second_space_forgets_the_last_word() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(engine.space(&setup.context()), None);
        assert_eq!(press_shortcut(&mut engine, &setup.context()), None);
    }

    #[test]
    fn s42_the_shortcut_undoes_a_fix_and_flips_it_back() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.done(fix.word);
        let context = setup.context();

        let undo = press_shortcut(&mut engine, &context).expect("undo");
        assert_eq!(undo.expect, "مرحبا ");
        assert_eq!((undo.layout, undo.text.as_str()), (0, "lvpfh "));
        assert_eq!(
            undo.remember.as_deref(),
            Some("lvpfh"),
            "won't be fixed again"
        );
        engine.done(undo.word);

        let again = press_shortcut(&mut engine, &context).expect("flip back");
        assert_eq!((again.layout, again.text.as_str()), (1, "مرحبا "));
        assert_eq!(
            again.forget.as_deref(),
            Some("lvpfh"),
            "taken out of My words"
        );
        engine.done(again.word);

        let third = press_shortcut(&mut engine, &context).expect("flip");
        assert_eq!(third.layout, 0);
        assert_eq!(
            third.remember.as_deref(),
            Some("lvpfh"),
            "the typed word showing again is in My words again"
        );
    }

    /// Miftah's shortcut as the hook names it (Ctrl+Alt+Space, say).
    const SHORTCUT: u32 = 0x39;

    /// The shortcut pressed: the hook sees its key, then the worker asks the engine (F9).
    fn press_shortcut(engine: &mut Engine, context: &Context<'_>) -> Option<Replace> {
        engine.shortcut_key(SHORTCUT);
        engine.shortcut(context)
    }

    #[test]
    fn s42_the_shortcut_finds_the_last_word_through_its_own_key() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.done(fix.word);
        engine.shortcut_key(SHORTCUT);
        engine.shortcut_key(SHORTCUT);
        let undo = engine.shortcut(&setup.context()).expect("undo");
        assert_eq!((undo.word, undo.expect.as_str()), (fix.word, "مرحبا "));
    }

    #[test]
    fn s43_anything_after_a_shortcut_key_drops_the_word_set_aside() {
        let setup = Setup::new();
        let context = setup.context();
        let after_a_word = |engine: &mut Engine| {
            let fix = setup.type_word(engine, "lvpfh", 0).expect("fixed");
            engine.done(fix.word);
        };
        let mut engine = Engine::new();
        after_a_word(&mut engine);
        engine.shortcut_key(0x1F); // Ctrl+S, say
        engine.shortcut_key(SHORTCUT);
        assert_eq!(
            engine.shortcut(&context),
            None,
            "another shortcut came first"
        );

        after_a_word(&mut engine);
        engine.shortcut_key(SHORTCUT);
        engine.reset();
        assert_eq!(engine.shortcut(&context), None, "a click");

        after_a_word(&mut engine);
        engine.shortcut_key(SHORTCUT);
        engine.backspace(&context);
        assert_eq!(engine.shortcut(&context), None, "a Backspace");

        after_a_word(&mut engine);
        engine.shortcut_key(SHORTCUT);
        setup.press(&mut engine, "a", 0);
        assert_eq!(engine.shortcut(&context), None, "a key");
        assert_eq!(
            setup
                .type_word(&mut engine, "lvpfh", 0)
                .map(|fix| fix.expect),
            None,
            "the word typed after it goes on as any word: `alvpfh`"
        );
    }

    #[test]
    fn s42_a_word_typed_after_the_shortcut_is_never_touched() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.done(fix.word);
        engine.shortcut_key(SHORTCUT);
        // Typed on before the worker got to it.
        assert_eq!(setup.type_word(&mut engine, "is", 0), None);
        assert_eq!(engine.shortcut(&setup.context()), None);

        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.done(fix.word);
        engine.shortcut_key(SHORTCUT);
        engine.space(&setup.context());
        assert_eq!(engine.shortcut(&setup.context()), None, "a Space");
    }

    #[test]
    fn s42_the_shortcut_does_nothing_without_its_key() {
        // The hook didn't see the shortcut's key (Windows removed it, say): nothing is guessed.
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.done(fix.word);
        assert_eq!(engine.shortcut(&setup.context()), None);
    }

    #[test]
    fn s49_a_shortcut_key_lets_a_fix_on_its_way_go() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.shortcut_key(SHORTCUT);
        assert_eq!(engine.tail(fix.word, &setup.layouts), None);
        assert_eq!(engine.shortcut(&setup.context()), None, "nothing set aside");
    }

    #[test]
    fn s42_a_second_press_while_the_undo_is_on_its_way_does_nothing() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.done(fix.word);
        let undo = press_shortcut(&mut engine, &setup.context()).expect("undo");
        assert_eq!(undo.remember.as_deref(), Some("lvpfh"));
        // Pressed again before the undo showed: its key drops the word, so My words can't be
        // changed twice over.
        assert_eq!(press_shortcut(&mut engine, &setup.context()), None);
        assert_eq!(
            engine.tail(undo.word, &setup.layouts),
            None,
            "the undo is let go"
        );
    }

    #[test]
    fn s42_undoing_a_lam_alef_word_counts_what_is_shown() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "لاعف", 1).expect("fixed");
        engine.done(fix.word);
        let undo = press_shortcut(&mut engine, &setup.context()).expect("undo");
        assert_eq!((undo.expect.as_str(), undo.erase()), ("but ", 4));
        engine.done(undo.word);
        let again = press_shortcut(&mut engine, &setup.context()).expect("flip back");
        assert_eq!((again.expect.as_str(), again.erase()), ("لاعف ", 5));
    }

    #[test]
    fn the_shortcut_converts_a_word_that_was_kept_without_touching_my_words() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        assert_eq!(setup.type_word(&mut engine, "hello", 0), None);
        for expected in ["اثممخ ", "hello ", "اثممخ "] {
            let flip = press_shortcut(&mut engine, &setup.context()).expect("flip");
            assert_eq!(flip.text, expected);
            assert_eq!((flip.remember, flip.forget), (None, None));
            engine.done(flip.word);
        }
    }

    #[test]
    fn the_shortcut_does_nothing_once_typing_moved_on() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        setup.press(&mut engine, "x", 0);
        assert_eq!(press_shortcut(&mut engine, &setup.context()), None);
    }
}
