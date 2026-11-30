//! Speed budget (NFR-2): Auto mode decides a word on Space in the keyboard hook, which must take
//! well under 50 µs. A word the pack doesn't hold is tried with its pieces (ADR 0011).

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use miftah_core::convert::Lexicon;
use miftah_core::lexicon::{Manifest, WordList};

fn look_up_arabic_words(criterion: &mut Criterion) {
    let pack = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/ar");
    let manifest: Manifest = serde_json::from_str(
        &std::fs::read_to_string(format!("{pack}/manifest.json")).expect("manifest"),
    )
    .expect("manifest parses");
    let bytes = std::fs::read(format!("{pack}/words.fst")).expect("word file");
    let list = WordList::new(manifest.normalization, bytes).expect("intact word file");
    criterion.bench_function("look up a listed Arabic word", |bench| {
        bench.iter(|| list.rank(black_box("مرحبا")));
    });
    criterion.bench_function("look up an Arabic word by its pieces", |bench| {
        bench.iter(|| list.rank(black_box("وحلالكم")));
    });
    // Pieces at both ends and no word between them: every pair is tried.
    criterion.bench_function("look up an unknown Arabic word", |bench| {
        bench.iter(|| list.rank(black_box("وبالقثصضكما")));
    });
}

criterion_group!(benches, look_up_arabic_words);
criterion_main!(benches);
