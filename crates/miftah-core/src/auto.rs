//! Auto mode's engine (FR-8; flows F7 to F9 and the Auto engine states). It follows the word being
//! typed, decides on Space whether it was typed in the wrong layout, and remembers the last word
//! so the shortcut can undo or convert it.
//!
//! Pure: the app's keyboard hook sorts each key (F7) and tells the engine about it; the engine
//! returns a [`Replace`] for the app to carry out. It works with the keys that were pressed, not
//! with text, so a fix types exactly what those keys type on the other keyboard.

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
    /// The two keyboards of the pair.
    pub layouts: &'a [Layout; 2],
    /// The word list of each keyboard's language.
    pub lexicons: [&'a dyn Lexicon; 2],
    /// Which of the two keyboards is on; `None` when it's neither, and then nothing is fixed.
    pub current: Option<usize>,
    /// My words: never fixed (S47).
    pub keep: &'a dyn Fn(&str) -> bool,
    /// The shortest word that's fixed, in characters (2 by default).
    pub shortest: usize,
}

/// A change to the text just before the cursor: delete `erase` characters (a word and the space
/// after it), switch to keyboard `layout`, and type `keys` there followed by a space. `text` is
/// what that types, space included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replace {
    pub erase: usize,
    pub layout: usize,
    pub keys: Vec<Key>,
    pub text: String,
    /// A word to add to My words: an undone fix, so it isn't fixed again (S42).
    pub remember: Option<String>,
    /// A word to take out of My words: that undo, flipped back.
    pub forget: Option<String>,
}

/// How the last word came to be what's on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    /// Left as typed on Space.
    Kept,
    /// Fixed on Space.
    Fixed,
    /// Changed by the shortcut; `added` is the My words entry that change made, if any.
    Toggled { added: Option<String> },
}

/// The word just before the cursor, followed by one space.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LastWord {
    keys: Vec<Key>,
    /// The keyboard whose text for `keys` is on screen.
    shown: usize,
    change: Change,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum State {
    #[default]
    Empty,
    Typing(Vec<Key>),
    After(LastWord),
}

/// Follows what's typed; one per keyboard hook.
#[derive(Debug, Default)]
pub struct Engine {
    state: State,
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// A key that types something. It starts a word or adds to it; the last word is no longer
    /// next to the cursor after it.
    pub fn key(&mut self, key: Key) {
        match &mut self.state {
            State::Typing(keys) => keys.push(key),
            _ => self.state = State::Typing(vec![key]),
        }
    }

    /// Backspace takes back the last key; on an empty word, or right after Space, it ends the word.
    pub fn backspace(&mut self) {
        if let State::Typing(keys) = &mut self.state {
            keys.pop();
            if !keys.is_empty() {
                return;
            }
        }
        self.state = State::Empty;
    }

    /// Something ended the word other than Space: a click, another window, Enter, Tab, Esc, an
    /// arrow key or another shortcut (S43, S44). Nothing is fixed, and nothing is undone later.
    pub fn reset(&mut self) {
        self.state = State::Empty;
    }

    /// Space (F8): decides on the word just typed, and returns the fix to make, if any. The space
    /// itself has already reached the app.
    pub fn space(&mut self, context: &Context<'_>) -> Option<Replace> {
        let State::Typing(keys) = std::mem::take(&mut self.state) else {
            return None;
        };
        let current = context.current?;
        let other = 1 - current;
        let typed = text(&keys, &context.layouts[current]);
        let converted = text(&keys, &context.layouts[other]);
        let fix = should_fix(&typed, &converted, current, context);
        self.state = State::After(LastWord {
            keys: keys.clone(),
            shown: if fix { other } else { current },
            change: if fix { Change::Fixed } else { Change::Kept },
        });
        fix.then(|| Replace {
            erase: typed.chars().count() + 1,
            layout: other,
            keys,
            text: converted + " ",
            remember: None,
            forget: None,
        })
    }

    /// The shortcut with nothing selected (F9), while the last word is still next to the cursor:
    /// a kept word is converted, a fix is undone and its word joins My words (S42), and a word
    /// the shortcut changed is flipped back (taking that word out of My words again).
    pub fn shortcut(&mut self, context: &Context<'_>) -> Option<Replace> {
        let State::After(last) = &mut self.state else {
            return None;
        };
        let from = last.shown;
        let to = 1 - from;
        let shown = text(&last.keys, &context.layouts[from]);
        let new = text(&last.keys, &context.layouts[to]);
        let (remember, forget) = match &last.change {
            Change::Kept => (None, None),
            Change::Fixed => (Some(new.clone()), None),
            Change::Toggled { added } => (None, added.clone()),
        };
        last.shown = to;
        last.change = Change::Toggled {
            added: remember.clone(),
        };
        Some(Replace {
            erase: shown.chars().count() + 1,
            layout: to,
            keys: last.keys.clone(),
            text: new + " ",
            remember,
            forget,
        })
    }
}

/// What `keys` type on `layout`.
fn text(keys: &[Key], layout: &Layout) -> String {
    keys.iter()
        .map(|key| layout.output(key.scan, key.layer))
        .collect()
}

/// The F8 decision. Only a word that would be fixed for certain: long enough, not in My words,
/// not a word in its own language, and on the other keyboard a known word made only of letters
/// the current keyboard can't type.
fn should_fix(typed: &str, converted: &str, current: usize, context: &Context<'_>) -> bool {
    let other = 1 - current;
    converted.chars().count() >= context.shortest
        && !(context.keep)(typed)
        && context.lexicons[current].rank(typed).is_none()
        && converted
            .chars()
            .all(|c| c.is_alphabetic() && !context.layouts[current].can_type(c))
        && context.lexicons[other].rank(converted).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::tests::us_and_arabic;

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

    const ENGLISH: Words = Words(&["hello", "the"]);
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

        fn context(&self, current: Option<usize>) -> Context<'_> {
            Context {
                layouts: &self.layouts,
                lexicons: [&ENGLISH, &ARABIC],
                current,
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

        /// Types `text` on keyboard `layout`, then Space.
        fn type_word(&self, engine: &mut Engine, text: &str, layout: usize) -> Option<Replace> {
            for key in self.keys(text, layout) {
                engine.key(key);
            }
            engine.space(&self.context(Some(layout)))
        }
    }

    #[test]
    fn s40_a_word_typed_in_the_wrong_layout_is_fixed_on_space() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(fix.erase, 6, "the word and its space");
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
    fn words_shorter_than_the_setting_and_words_with_digits_are_left_alone() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        for key in setup.keys("lvpfh", 0) {
            engine.key(key);
        }
        let context = Context {
            shortest: 6,
            ..setup.context(Some(0))
        };
        assert_eq!(engine.space(&context), None, "مرحبا has 5 letters");
        assert_eq!(setup.type_word(&mut Engine::new(), "lvpfh1", 0), None);
    }

    #[test]
    fn nothing_is_fixed_on_a_keyboard_outside_the_pair() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        for key in setup.keys("lvpfh", 0) {
            engine.key(key);
        }
        assert_eq!(engine.space(&setup.context(None)), None);
        assert_eq!(
            engine.shortcut(&setup.context(Some(0))),
            None,
            "nothing to undo"
        );
    }

    #[test]
    fn s43_a_reset_mid_word_starts_a_new_word() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        for key in setup.keys("xyz", 0) {
            engine.key(key);
        }
        engine.reset();
        let fix = setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        assert_eq!(fix.erase, 6, "only the word typed after the reset");
    }

    #[test]
    fn s44_a_word_ended_by_enter_is_not_fixed() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        for key in setup.keys("lvpfh", 0) {
            engine.key(key);
        }
        engine.reset();
        assert_eq!(engine.space(&setup.context(Some(0))), None);
    }

    #[test]
    fn backspace_edits_the_word_being_typed() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        for key in setup.keys("lvpfx", 0) {
            engine.key(key);
        }
        engine.backspace();
        let fix = setup.type_word(&mut engine, "h", 0).expect("lvpfh fixed");
        assert_eq!(fix.text, "مرحبا ");

        engine.backspace();
        assert_eq!(
            engine.shortcut(&setup.context(Some(1))),
            None,
            "the space was deleted"
        );
        engine.backspace();
        assert_eq!(engine.space(&setup.context(Some(1))), None);
    }

    #[test]
    fn s42_the_shortcut_undoes_a_fix_and_flips_it_back() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        let context = setup.context(Some(1));

        let undo = engine.shortcut(&context).expect("undo");
        assert_eq!(
            (undo.erase, undo.layout, undo.text.as_str()),
            (6, 0, "lvpfh ")
        );
        assert_eq!(
            undo.remember.as_deref(),
            Some("lvpfh"),
            "won't be fixed again"
        );

        let again = engine.shortcut(&context).expect("flip back");
        assert_eq!((again.layout, again.text.as_str()), (1, "مرحبا "));
        assert_eq!(
            again.forget.as_deref(),
            Some("lvpfh"),
            "taken out of My words"
        );

        let third = engine.shortcut(&context).expect("flip");
        assert_eq!(
            (third.layout, third.remember, third.forget),
            (0, None, None)
        );
    }

    #[test]
    fn the_shortcut_converts_a_word_that_was_kept() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        assert_eq!(setup.type_word(&mut engine, "hello", 0), None);
        let convert = engine.shortcut(&setup.context(Some(0))).expect("convert");
        assert_eq!(
            (convert.erase, convert.layout, convert.text.as_str()),
            (6, 1, "اثممخ ")
        );
        assert_eq!((convert.remember, convert.forget), (None, None));
    }

    #[test]
    fn the_shortcut_does_nothing_once_typing_moved_on() {
        let setup = Setup::new();
        let mut engine = Engine::new();
        setup.type_word(&mut engine, "lvpfh", 0).expect("fixed");
        engine.key(setup.keys("x", 0)[0]);
        assert_eq!(engine.shortcut(&setup.context(Some(1))), None);
    }
}
