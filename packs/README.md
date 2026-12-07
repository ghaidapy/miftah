# Word packs

Each folder is one word pack (FR-4, [ADR 0004](../docs/adr/0004-word-packs-as-fst.md)). Miftah
loads every folder that has a `manifest.json` whose `id` is the folder's name; a new language is a
new folder, with no code change. Each keyboard uses the pack whose `letters` its keys type the
most, whatever language Windows lists the keyboard under.

- `manifest.json`: the pack's description.
  - `id`: the folder's name. `language`: the language it covers (`en`, `ar`).
  - `name`: the pack's name in each interface language.
  - `normalization`: how words are compared, applied alike when building and looking up.
    - `lowercase`: compare in lower case.
    - `remove`: characters dropped wherever they appear (Arabic diacritics, tatweel).
    - `replace`: characters replaced by another (أ إ آ by ا).
    - `letters`: the letters words are made of. Anything else that isn't a letter (punctuation,
      digits) splits a word into parts, and every part must be known. A letter outside this set
      makes the text unknown.
    - `pieces` (optional): what the language writes joined to a word, so a form the list doesn't
      hold is still known when it's pieces around a listed word (ADR 0011). `before` and `after`
      list the pieces as typed; `shortest` is the fewest letters the word between them may have;
      `within` is how far down the list that word may rank (0 for anywhere); `changes` maps a
      last letter that changes before a piece after it to the letter it is alone (`ت` to `ة`,
      as in `مدرستك`). Such a form ranks just past every listed word.

    Characters are single characters or ranges such as `"a-z"`. Invisible marks are written as
    JSON escapes (a backslash, `u` and the code point, as in the Arabic manifest) so they stay
    readable; Prettier leaves this folder alone because it would turn them back into raw marks.
  - `source`: shown in the Words tab, which the data's license requires.
  - `build`: used only by `cargo xtask build-packs`. It holds the pinned frequency list (`url`,
    `sha256`) and how many words to keep (`limit`).
- `words.fst`: a finite-state map from each normalized word to its frequency rank (0 is the most
  common). It's generated, so don't edit it.

Rebuild after changing a manifest:

```sh
cargo xtask build-packs
```

The sources are downloaded once into `target/pack-sources` and checked against `sha256`. The data
is CC BY-SA 4.0; see [NOTICE](NOTICE).
