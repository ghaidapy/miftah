# 4. Word packs as data: manifest plus memory-mapped FST

- Status: accepted
- Date: 2026-10-29

## Context

Miftah needs dictionaries to tell real words from mistyped ones (Auto mode) and to resolve
ambiguous keys such as لا, which can come from B or from G then H. The lists are large (about
150,000 Arabic words), must load instantly and use little memory, and must be easy to extend with
new languages or a Franco/عربيزي pack later without code changes.

## Decision

- Each dictionary is a **word pack**: a folder `packs/<id>/` with a `manifest.json` (id, names in
  English and Arabic, language, normalization rules and letters, source, license) and a
  `words.fst` file, a finite-state map from normalized word to frequency rank. A keyboard uses the
  pack whose letters its keys type the most (format: [packs/README.md](../../packs/README.md)).
- Packs are built by `cargo xtask build-packs` from the FrequencyWords lists (OpenSubtitles 2018,
  CC BY-SA 4.0) and committed, so builds are reproducible offline.
- At runtime packs are **memory-mapped**, not read into the heap.
- The user's "My words" list is a small JSON file kept in a hash set.

## Consequences

- Lookups take about a microsecond, and loading takes milliseconds with almost no private memory.
- A new language is a new folder plus a manifest; normalization rules are data, not code.
- The word data carries a CC BY-SA 4.0 notice (`packs/NOTICE`), separate from the MIT code license.
