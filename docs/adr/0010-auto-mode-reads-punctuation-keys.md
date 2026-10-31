# 10. Auto mode reads punctuation keys as letters

- Status: accepted
- Date: 2026-10-31
- Extends the word decision of [ADR 0009](0009-auto-mode-keeps-up-with-typing.md)

## Context

In the second tryout of FR-8.3, Arabic words with `ك` were almost never fixed. Arabic 101 types
eight letters on keys that type punctuation on US: `ج` `[`, `د` `]`, `ك` `;`, `ط` `'`, `و` `,`,
`ز` `.`, `ظ` `/` and `ذ` `` ` ``. Typed on US, `لك` is `g;` and `هذا` is ``i`h``.

The F8 decision keeps a word that its own pack knows. The packs split text at punctuation, as their
frequency lists do (`night's` is `night` and `s`). A lookup of `g;` therefore found the English
`g`, and one of ``i`h`` found `i` and `h`, so these words were kept as typed. Measured on the
shipped packs, Arabic words with one of those eight letters were fixed for 50% of their uses,
against 89% for the others. The ones missed include the most common Arabic words: `هذا`, `ذلك`,
`كان`, `هو`, `كل`, `لكن`, `لك` and `إذا`. Many of them start sentences, which is likely part of
what the maintainer saw as first words not converting.

Word also turns a typed `'` into `’` as it's typed, so the screen check never found a word typed
with the `ط` key there.

## Decision

- **The typed text is read as typed.** It's a word of its own language only as its letters
  alone (`id`) or its letters followed by punctuation (`yes,`). Punctuation before or among the
  letters (`;hk`, ``i`h``), or after a single letter (`g;`, `i,`), makes it no word.
- **Letters followed by punctuation are weighed with a smaller margin.** Letters alone keep ADR
  0009's rule: fixed only when the other reading is at least 1,000 times more common. Letters
  followed by punctuation that the other keyboard reads as letters are fixed when the other
  reading is at least 10 times more common: `uk;` (English rank 7,368) becomes `عنك` (Arabic
  rank 391).
- **The screen check accepts `‘` or `’` where `'` was typed.** One character stands for one, so
  the Backspace count can't change.

The measurement drove the engine with the shipped packs and the US and Arabic 101 key maps. It
used the 30,000 most common Arabic words of the source list, and the 50,000 English words, each
with `,` `.` `;` `'` `/` `]` after it and `'` `[` before it. Shares are weighted by how often each
word is used in the source.

| Rule                                         | Arabic words with those letters fixed | English typed correctly that flips                                  |
| -------------------------------------------- | ------------------------------------- | ------------------------------------------------------------------- |
| Before                                       | 50%                                   | none with punctuation                                               |
| Any punctuation makes no word                | 95%                                   | real words: `of.` → `خبز`, `hi,` → `اهو`, `in,`, `oh,`, `dog,`      |
| Letters followed by punctuation, margin 1000 | 91%                                   | a single letter: `i,` → `هو`, `a,` → `شو`; a quote before: `'hi`    |
| The same, margin 10 (chosen)                 | 94%                                   | as above, plus abbreviations and stray tokens: `tm,`, `gd,`, `dvd]` |
| The same, margin 5                           | 94%                                   | as above, plus more chat words: `mhm,` → `ةاةو`, `gd.` → `ليز`      |

Among the Arabic words whose letters on US are a known English token (`fu]` for `بعد`, `uk]` for
`عند`, `tr'` for `فقط`), a margin of 1,000 fixes 29% of uses, 100 fixes 64%, 10 fixes 87% and 5
fixes 91%.

## Consequences

- `لك`, `هذا`, `كان`, `بعد`, `عند`, `فقط`, `لقد` and the like are fixed. Typed on US, all
  Arabic words are now fixed for 91% of their uses, up from 71%. Most of the rest have harakat
  (`جداً`, `شكراً`), which Auto mode leaves alone (ADR 0008).
- English contractions and abbreviations never flip (`don't`, `it's`, `e.g.`): their Arabic
  readings aren't words. Words followed by punctuation stay as typed.
- A lone small letter followed by punctuation can flip: `i,` becomes `هو`, `a,` becomes `شو`.
  A capital `I` can't, since Shift with `i` types `÷` on Arabic 101. So can a quote or bracket
  typed before a word, where the rest reads as an Arabic word (`'hi` → `طاه`). Both are rare in
  English, and adding the word to My words keeps it.
- A word followed directly by punctuation that the other keyboard doesn't read as letters is
  still left as typed: `lvpfh!`, or `مرحبا،` typed on US (`lvpfhK`).
- The decision stays in the pure core. The packs, and how they split words, don't change.
