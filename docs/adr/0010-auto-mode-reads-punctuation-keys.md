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

Reviews of earlier versions of this change found four more cases:

- Capitals with punctuation flipped: `A.` became `ِز`, a kasra and `ز`.
- Punctuation before a word flipped real words: `` `if `` became `ذهب`.
- Arabic with its own punctuation flipped: `م/` (Eng.) became `lL`.
- Letters joined by punctuation flipped in code: `k,v` became `نور`.

The rules below cover all four.

Word also turns a typed `'` into `’` as it's typed, so the screen check never found a word typed
with the `ط` key there.

## Decision

- **The typed text is read as typed.** Its letters, with any punctuation before or after them
  stripped, must be a known word of its own language:
  - Letters alone (`id`) keep ADR 0009's rule. They are fixed only when the other reading is at
    least **1,000 times** more common.
  - Letters with punctuation before or after them, where the other keyboard reads that
    punctuation as letters, are fixed when the other reading is at least **10 times** more
    common. `uk;` (English rank 7,368) becomes `عنك` (Arabic rank 391). `of.`, `hi,` and
    `` `if `` stay as typed.
  - A single letter with punctuation (`g;`), punctuation alone, and letters joined by
    punctuation (``i`h``, `g;k`, `k,v`) are no word as such. They're weighed as the packs split
    them, but never as more common than rank **5,000**: they're fixed only into a word more
    common than their rarest part, or than rank 5,000 when every part is more common. The packs
    hold rare short words (`أز`, rank 82,186; `نور`, 9,625) that would otherwise turn initials
    like `H.` or code like `k,v` into Arabic. The words meant are among the most common: `هو` 19,
    `لك` 35, `أو` 54, `هذا` 4.
  - Letters joined by punctuation that the pack doesn't all know (`ugd;l`, for `عليكم`) make no
    word.
  - This is for punctuation typed without Shift: those are the keys where Arabic 101 has letters
    on US. Punctuation typed with Shift, like Arabic 101's `،`, `؛`, `/` and `’`, types a capital
    on US, which no word ends with. Text with it is looked up as the packs split it, with the
    1,000 times of ADR 0009, as before this change: `م/` stays.
- **The other reading can't start with a haraka, nor hold a tatweel.** The packs drop both in
  lookups. On Arabic 101, Shift with `A`, `E`, `Q`, `R`, `S`, `W` or `X` types a haraka, and Shift
  with `J` types a tatweel. `A.` would otherwise read as `ز`, `J.` as `ـز` and `,J` as `و`.
- **The screen check accepts `‘` or `’` where `'` was typed.** One character stands for one, so
  the Backspace count can't change.

### Measurement

The engine was driven with the shipped packs and the US and Arabic 101 key maps:

- **Arabic:** the 30,000 most common Arabic words of the source list, typed on US. Shares are
  weighted by how often each word is used.
- **English:** the 50,000 English words, in small letters and with a capital, typed on US. Each
  appears alone, in quotes and in backticks, with `,` `.` `;` `'` `/` `]` after it, and with
  `'` `[` `,` `;` `]` `` ` `` `.` `/` before it. Then every pair of letters, and of the 200 most
  common words, joined by `,` `.` `/` `;` `'` (203,380 forms, `k,v` and `and/or` among them). The
  counts are of forms that flip.

| Rule                                                                               | Arabic words with those letters fixed | English forms that flip                                                                                                                                                                                                                                        |
| ---------------------------------------------------------------------------------- | ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Before                                                                             | 50%                                   | none with punctuation                                                                                                                                                                                                                                          |
| Any punctuation makes no word                                                      | 95%                                   | real words: `of.` → `خبز`, `hi,` → `اهو`, `in,`, `oh,`, `dog,`                                                                                                                                                                                                 |
| Punctuation after only, margin 10; one letter is no word                           | 94%                                   | 424 with one letter (`A.` → `ِز`, `J.` → `ـز`, `i,` → `هو`); 1,246 with punctuation before (`` `if `` → `ذهب`, `,so` → `وسخ`); 163 others                                                                                                                       |
| The same, with punctuation before and the haraka rule                              | 93%                                   | 351 with one letter (`H.` → `أز`, `T.` → `لإز`); 75 with punctuation before; 62 others                                                                                                                                                                         |
| The same, with one letter as rank 5,000                                            | 92%                                   | 70 with one letter (`i,` → `هو`, `H,` → `أو`); 75 with punctuation before; 62 others                                                                                                                                                                           |
| The same, with Shift-typed punctuation as before and no tatweel anywhere           | 92%                                   | 65 with one letter; 67 with punctuation before; 62 others; 621 joined                                                                                                                                                                                          |
| **Chosen:** the same, with joined letters weighed as split and at least rank 5,000 | **90%**                               | 65 with one letter (`i,` → `هو`, `a,` → `شو`, `H,` → `أو`, `g,` → `لو`); 66 with punctuation before, and 59 others, all stray tokens (`,hk` → `وان`, `tm,`, `gd,`, `dvd]`); 76 joined, all of them pairs of letters in this set (`s,t` → `سوف`, `p,q` → `حوض`) |

- **The one-letter rank.** Caps of 1,000, 5,000 and 10,000 fix 91.6%, 92.4% and 92.7%, with 41,
  70 and 96 one-letter forms flipping. Weighing the letter by its own rank instead fixes 89%:
  `i` and `l` are too common for `هو` and `كم` to ever win.
- **The margin of 10.** It was measured on the Arabic words whose letters on US are a known
  English token (`fu]` for `بعد`, `uk]` for `عند`, `tr'` for `فقط`). Margins of 1,000, 100, 10
  and 5 fix 29%, 64%, 87% and 91% of their uses. At 5, chat words flip too: `mhm,` → `ةاةو`,
  `gd.` → `ليز`.
- **Arabic typed correctly.** The 30,000 Arabic words were also typed on Arabic, alone, in `«»`
  and with `،` `؛` `؟` `/` `’` after them. Without the Shift rule, real words flipped: `م/` →
  `lL`, `ش/` → `aL`, `اه’` → `hiM`, `يشق،` → `darK`. With it, only `فخ` → `to` (ADR 0009) flips,
  besides punctuation alone or a lone haraka with punctuation (`،،` → `KK`), which flipped
  before this change too.

## Consequences

- `لك`, `هذا`, `كان`, `بعد`, `عند`, `فقط`, `لقد` and the like are fixed. Typed on US, all
  Arabic words are now fixed for 89.3% of their uses, up from 71%. Most of the rest have harakat
  (`جداً`, `شكراً`), which Auto mode leaves alone (ADR 0008). Words written with a tatweel (`مـن`,
  0.6% of uses in the source) are left as typed too.
- English contractions, abbreviations, and words with punctuation around them or between them
  don't flip (`don't`, `it's`, `e.g.`, `of.`, `and/or`). Nor do initials (`A.`, `J.`, `W.`,
  `H.`), or code such as `k,v` and `a,b`.
- Some correctly typed forms still flip, all rare in English. Adding the word to My words keeps
  it.
  - A lone letter with punctuation: `i,` → `هو`, `a,` → `شو`, `;d` → `كي`, and `H,`, which is
    also how `أو` is typed on US. That includes units after a number followed by a comma
    (`200 g,` → `لو`, `3 h,` → `او`) and bracketed markers (`[s]` → `جسد`). Punctuation alone is
    weighed the same way (`,,` → `وو`, `[]` → `جد`).
  - Two letters joined by punctuation, into a common word: `s,t` → `سوف`, `p,q` → `حوض`, and
    shorthand like `k/v` → `نظر` and `j/k` → `تظن`.
  - In code, a single letter before or after punctuation: `int a;` → `شك`, `x = f;` → `بك`,
    `[a, b, d]` → `يد`.
  - Prompts like `[Y]` and `[N]`, which read as `جإد` and `جآد` and match `جاد` (see the next
    point).
  - Tokens that aren't English words, with punctuation before or after them: `,hk`, `tm,`.
- Lookups ignore the hamza and madda on alef, so readings that aren't words can match one that
  is: `N,` → `آو` and `Y,` → `إو` match `أو`, and `m,` → `ةو` matches `هو`. The same happens without punctuation, and already did before this
  change: `B` alone becomes `لآ`, matching `لا`, and `mg` becomes `ةل` (ADR 0009). Telling these
  apart belongs to the packs' normalization, and is left for later.
- Editors that close brackets and quotes as you type (VS Code) delete the pair together. A
  fixed word that started with `[`, `'` or `` ` `` can then take the closing character the editor
  added after the cursor with it: `[ldg` + Space becomes `جميل`, and the `]` goes too. That
  character came from the same key typed on the wrong keyboard, and words like `[ldg` were
  already fixed before this change; this change fixes more of them (`[d`, `` `g; ``). It is the
  one case where a fix deletes something the user didn't type, and the manual checks watch it.
- A word followed directly by punctuation that the other keyboard doesn't read as letters is
  still left as typed: `lvpfh!`, or `مرحبا،` typed on US (`lvpfhK`).
- The decision stays in the pure core. The packs, and how they split words, don't change.
