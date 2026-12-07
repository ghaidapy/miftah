# 11. Arabic words are known by their pieces

- Status: accepted
- Date: 2026-11-30
- Extends the word packs of [ADR 0004](0004-word-packs-as-fst.md)

## Context

Arabic writes small words joined to the word they belong to: `و` and `ف` (and), `ب` (with), `ل`
(for), `ك` (like), `س` (will) and `ال` (the) before it; `ك` (your), `ه` (his), `ها` (her), `نا`
(our), `هم` (their) and the like after it. `حلالك` is `حلال` + `ك`, `وحلالكم` is `و` + `حلال` +
`كم`.

The Arabic pack holds the 150,000 most common forms of its frequency list, each as written. A
form past that cut is unknown even when the word inside it is common, and F8 fixes a word only
when its other reading is a known word. In the FR-8.4 tryout, `pghg;` typed for `حلالك` stayed as
typed. The forms ranked 150,001 to 550,000 are 3.2% of the Arabic words people write (all the
forms past the cut, about 5%). Most of their uses are forms the pack already finds once
normalized: spellings like `أ` written `ا` or `ة` written `ه`, and forms it lists itself, as its
150,000 normalized forms reach further down the source list. The rest, 1.1% of Arabic words (about
2.2% for all the forms past the cut), were never fixed when typed on US.

A bigger pack doesn't solve it: every word takes dozens of forms, the list's tail is mostly
names, typos and chat spellings, and the pack would grow with each one.

## Decision

- **A run the pack doesn't hold is known when it's pieces around a common word.** It's pieces
  before, a listed word, and pieces after, with at least one piece. The pieces are data in the
  pack's manifest (`normalization.pieces`), so a language that writes them apart lists none, and
  the English pack doesn't.
  - Before: `وال` `فال` `بال` `كال` `لل` `ال` `وب` `ول` `وس` `فب` `فل` `فس` `و` `ف` `ب` `ل` `ك`
    `س`.
  - After: `كما` `هما` `كم` `كن` `هم` `هن` `ها` `نا` `ني` `ك` `ه` `ي`.
  - The word between them has at least **4 letters** (`shortest`) and is among the **50,000**
    most common (`within`).
  - A last letter may change before a piece after it: `ت` is `ة` (`changes`), so `بمدرستكم` is
    `ب` + `مدرسة` + `كم`.
- **It ranks just past every listed word.** A word known only by its pieces is never more common
  than a listed one, whatever its word's rank. It can make a reading a known word, but it never
  outweighs one: F8 fixes `pghg;` because `pghg;` is no English word, while an English word
  typed on purpose still needs an Arabic reading 1,000 times more common (ADR 0009).
- **Every pair of pieces the run starts and ends with is tried**, with a lookup or two each. The
  pieces are normalized like the words when the pack loads.

### Measurement

The engine was driven with the shipped packs and the US and Arabic 101 key maps:

- **Arabic long tail:** the forms ranked 150,001 to 550,000 in the source list (letters only, at
  least 2), typed on US. Shares are weighted by how often each form is used. 64% of these uses are
  forms the pack finds once normalized, which this rule doesn't change (48.6% of them are fixed,
  before and now); the rest, the forms the pack doesn't hold, go from none fixed to 35.7%.
- **English typos:** every string made by dropping a letter of, or swapping two letters in, the
  10,000 most common English words of 4 letters or more, that isn't an English word itself:
  105,308 strings, typed on US. "Of uses" weighs each by how common its word is.
- **Random letters:** 199,534 strings of 4 to 7 random letters that aren't English words.

An English word the pack lists can't flip because of pieces: the pieces make a reading known, but
past every listed word. Text the pack doesn't list, a typo, a name or a code word, can: it reads
as no word, so an Arabic reading that's a known word fixes it. That's where the cost is.

| Rule                                                | Arabic long tail fixed | English typos that flip | Random letters that flip |
| --------------------------------------------------- | ---------------------- | ----------------------- | ------------------------ |
| Before                                              | 31.1%                  | 571 (3.15% of uses)     | 1,678                    |
| 3 letters, any word                                 | 49.8%                  | 1,358 (5.79% of uses)   | 4,817                    |
| 4 letters, any word                                 | 48.5%                  | 792 (3.68% of uses)     | 2,656                    |
| 5 letters, any word                                 | 44.0%                  | 591 (3.16% of uses)     | 1,799                    |
| **Chosen:** 4 letters, among the 50,000 most common | **43.9%**              | **670 (3.34% of uses)** | **2,135**                |

- **The first version** allowed 3 letters and any listed word. Its review found the typos it
  flipped: `stod` → `سفخي`, `sukn` → `سعنى`, `drwn` → `يقصى`, `afrid` → `شبقهي`. The pack's tail
  holds rare short words, and one-letter pieces at either end make many strings read as pieces
  around one of them. The chosen rule keeps those four as typed.
- **5 letters** costs nothing in typos, but loses the four-letter words that most Arabic nouns
  are, `حلال` and `كتاب` among them. **4 letters among the 50,000 most common** keeps them, for
  99 more typos in 105,308 than before (0.64% of them flip, against 0.54%). `حلال` itself ranks
  49,424.
- **Ranked as the word between them** instead of past the list, pieces made 81 more of the
  400,000 English word forms (the 50,000 words, small and capitalized, alone and with `,` `.`
  `;` after them) flip into common Arabic words with a piece attached: 136 against 55.
- **Also measured, and not taken:** matching `ي` and `ه` after the word only as typed, not as
  `ى` and `ة` (33 fewer typos flip, measured with `س` dropped too, for new code), and dropping `س`
  (13 fewer, for 0.6 points of the long tail).
- **Arabic typed correctly** on Arabic: the 30,000 common words flip to English in 2 cases,
  before and after. Of the long tail, 211 forms flipped before, and 210 now.

A lookup in the real Arabic pack (`cargo bench -p miftah-core --bench lexicon`):

| Word                                      | Time    |
| ----------------------------------------- | ------- |
| Listed (`مرحبا`)                          | 0.60 µs |
| Known by its pieces (`وحلالكم`)           | 1.46 µs |
| Unknown, every pair tried (`وبالقثصضكما`) | 3.19 µs |

That's once per word on Space, well inside NFR-2's 50 µs.

## Consequences

- `حلالك`, `وحلالكم`, `لكتابكم`, `بمدرستكم` and `والحلال` typed on US are fixed. Of the forms the
  pack doesn't hold, ranked 150,001 to 550,000 (1.1% of Arabic words), 36% are now fixed, where
  none were: about 0.4% of all Arabic words typed on US, more counting the forms ranked further
  down.
- English text the pack doesn't list flips a little more often: 0.64% of typos of common words, up
  from 0.54%. The most frequent are typos of very common words: `shuld` → `ساعمي`, `tahnk` →
  `فشاىن`, `thign` → `فاهلى`. Such a flip is undone with the shortcut, which also adds the word to
  My words.
- The typed text is looked up the same way, when F8 asks whether it reads as a word (ADR 0010). An
  English word typed on the Arabic keyboard whose Arabic is pieces around a word now reads as a
  word, so it's fixed only into an English word 1,000 times more common than the end of the list: a
  rank under about 150. Of 49,747 English words, 42 lose their fix this way (0.013% of their uses):
  `band`, `thigh` (`فاهلا`, `ف` + `أهلا`), `sushi`, `folds` (`بخميس`, on Thursday). Many of them are
  real Arabic.
- Manual conversion asks a pack only to choose between readings of keys that type two letters
  (`لا`). With US and Arabic 101 that's the English pack, which has no pieces, so Manual conversion
  doesn't change.
- The pieces are a short list, not Arabic grammar: a form they don't cover stays unknown. A
  longer list, or other limits, can come later as data, measured the same way.
- The pack file doesn't change, and nor does `cargo xtask build-packs`.
