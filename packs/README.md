# Word packs

Each folder is one word pack (FR-4, [ADR 0004](../docs/adr/0004-word-packs-as-fst.md)). Miftah
loads every folder that has a `manifest.json`; a new language is a new folder, with no code change.

- `manifest.json`: the pack's description.
  - `id`: the folder name. `language`: the primary language it serves (`en`, `ar`); a keyboard of
    that language uses it.
  - `name`: the pack's name in each interface language.
  - `normalization`: how words are compared, applied alike when building and looking up.
    - `lowercase`: compare in lower case.
    - `remove`: characters dropped wherever they appear (Arabic diacritics, tatweel).
    - `replace`: characters replaced by another (أ إ آ by ا).
    - `letters`: the letters words are made of. Anything else that isn't a letter (punctuation,
      digits) splits a word into parts, and every part must be known. A letter outside this set
      makes the text unknown.

    Characters are single characters or ranges such as `"a-z"`. Escapes such as `"ً"` keep
    invisible marks readable, so Prettier leaves this folder alone.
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
