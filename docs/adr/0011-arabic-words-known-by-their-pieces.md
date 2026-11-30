# 11. Arabic words are known by their pieces

- Status: accepted
- Date: 2026-11-30
- Extends the word packs of [ADR 0004](0004-word-packs-as-fst.md)

## Context

Arabic writes small words joined to the word they belong to: `و` and `ف` (and), `ب` (with), `ل`
(for), `ك` (like), `س` (will) and `ال` (the) before it; `ك` (your), `ه` (his), `ها` (her), `نا`
(our), `هم` (their) and the like after it. `حلالك` is `حلال` + `ك`, `وكتابك` is `و` + `كتاب` + `ك`.

The Arabic pack holds the 150,000 most common forms of its frequency list, each as written. A
form past that cut is unknown even when the word inside it is common, and F8 fixes a word only
when its other reading is a known word. In the FR-8.4 tryout, the maintainer typed `pghg;` for
`حلالك` and it stayed as typed. Measured on the source list, the Arabic forms past the cut
were fixed for 30.8% of their uses when typed on US.

A bigger pack doesn't solve it: every word takes dozens of forms, the list's tail is mostly
names, typos and chat spellings, and the pack would grow with each one.

## Decision

- **A run the pack doesn't hold is known when it's pieces around a known word.** It's pieces
  before, a listed word, and pieces after, with at least one piece. The pieces are data in the
  pack's manifest (`normalization.pieces`), so a language that writes them apart lists none, and
  the English pack doesn't.
  - Before: `وال` `فال` `بال` `كال` `لل` `ال` `وب` `ول` `وس` `فب` `فل` `فس` `و` `ف` `ب` `ل` `ك`
    `س`.
  - After: `كما` `هما` `كم` `كن` `هم` `هن` `ها` `نا` `ني` `ك` `ه` `ي`.
  - The word between them has at least **3 letters** (`shortest`).
  - A last letter may change before a piece after it: `ت` is `ة` (`changes`), so `مدرستك` is
    `مدرسة` + `ك`.
- **It ranks just past every listed word.** A word known only by its pieces is never more common
  than a listed one, whatever its word's rank. It can make a reading a known word, but it never
  outweighs one: F8 fixes `pghg;` because `pghg;` is no English word, while an English word
  typed on purpose still needs an Arabic reading 1,000 times more common (ADR 0009).
- **Every pair of pieces the run starts and ends with is tried**, longest first, with a lookup
  or two each. The pieces are normalized like the words when the pack loads.

### Measurement

The engine was driven with the shipped packs and the US and Arabic 101 key maps:

- **Arabic long tail:** the forms ranked 150,001 to 550,000 in the source list (letters only, at
  least 2), typed on US. Shares are weighted by how often each form is used.
- **English:** the 50,000 English words, in small letters and with a capital, alone and with
  `,` `.` `;` after them (400,000 forms). The counts are of forms that flip.
- **Arabic typed correctly:** the 30,000 most common Arabic words, and the long tail, typed on
  Arabic.

| Rule                                                | Arabic long tail fixed | English forms that flip |
| --------------------------------------------------- | ---------------------- | ----------------------- |
| Before                                              | 30.8%                  | 55                      |
| Pieces, ranked as the word between them, 3 letters  | 49.7%                  | 136                     |
| Pieces, ranked past the list, 2 letters             | 49.1%                  | 55                      |
| **Chosen:** pieces, ranked past the list, 3 letters | **49.0%**              | **55**                  |
| Pieces, ranked past the list, 4 letters             | 47.8%                  | 55                      |

- **The rank.** Ranked as the word between them, pieces made 81 more English forms flip into
  common Arabic words with a piece attached. Ranked past the list, none.
- **The shortest word.** Two letters fix 0.1 point more, but a two-letter word between pieces
  matches many more strings of letters that aren't words, which this measurement can't see.
- **Arabic typed correctly.** The 30,000 common words flip in 2 cases, before and after. Of the
  long tail, 219 forms flipped to English before, and 198 with the chosen rule.

A lookup in the real Arabic pack (`cargo bench -p miftah-core --bench lexicon`):

| Word                                      | Time    |
| ----------------------------------------- | ------- |
| Listed (`مرحبا`)                          | 0.50 µs |
| Known by its pieces (`وحلالكم`)           | 1.41 µs |
| Unknown, every pair tried (`وبالقثصضكما`) | 2.52 µs |

That's once per word on Space, well inside NFR-2's 50 µs.

## Consequences

- `حلالك`, `وكتابك`, `بالكتاب` and `مدرستك` typed on US are fixed. Of the Arabic forms past the
  pack's cut, 49% of uses are fixed, up from 31%, with no new English words flipping.
- Arabic typed correctly is left alone more often: a long-tail form that its pieces make known
  no longer reads as an unknown word, so 21 fewer of them flip to English.
- Manual conversion uses the same lookups, so a لا reading that is pieces around a word now
  counts as a word too.
- The pieces are a short list, not Arabic grammar: a form they don't cover stays unknown. A
  longer list can come later as data, measured the same way.
- The pack file doesn't change, and nor does `cargo xtask build-packs`.
