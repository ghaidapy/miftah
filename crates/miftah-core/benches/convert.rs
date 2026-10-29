//! Speed budget (NFR-2, S64): converting 1,000 characters must take well under 5 ms.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use miftah_core::convert::{self, Layout, NoLexicon};
use miftah_core::keymap::{KeyOutput, Keymap};

/// US and Arabic 101 exactly as Windows reports them (tests/fixtures/us-ar101.json).
fn us_and_arabic() -> [Layout; 2] {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../tests/fixtures/us-ar101.json")).expect("fixture");
    let (mut us, mut arabic) = (Keymap::new(), Keymap::new());
    for row in fixture["keys"].as_array().expect("keys") {
        let key = u16::try_from(row[0].as_u64().expect("scan code")).expect("u16");
        let text = |index: usize| row[index].as_str().expect("text").to_owned();
        us.insert(
            key,
            KeyOutput {
                normal: text(1),
                shift: text(2),
            },
        );
        arabic.insert(
            key,
            KeyOutput {
                normal: text(3),
                shift: text(4),
            },
        );
    }
    [Layout::new(us), Layout::new(arabic)]
}

fn convert_a_thousand_characters(criterion: &mut Criterion) {
    let layouts = us_and_arabic();
    // 19 characters × 53 ≈ 1,000, with the ambiguous لا in both directions.
    let english = "lvpfh hgsghl ugd;l ".repeat(53);
    let arabic = "مرحبا ىهلاف شلامث ".repeat(56);
    criterion.bench_function("convert 1,000 characters typed in English", |bench| {
        bench.iter(|| convert::convert(black_box(&english), &layouts, [&NoLexicon, &NoLexicon]));
    });
    criterion.bench_function("convert 1,000 characters typed in Arabic", |bench| {
        bench.iter(|| convert::convert(black_box(&arabic), &layouts, [&NoLexicon, &NoLexicon]));
    });
    // One 10,000-character "word" (a long link or pasted code): must stay linear.
    let long_word = "لا".repeat(5_000);
    criterion.bench_function("convert one 10,000-character word", |bench| {
        bench.iter(|| convert::convert(black_box(&long_word), &layouts, [&NoLexicon, &NoLexicon]));
    });
}

criterion_group!(benches, convert_a_thousand_characters);
criterion_main!(benches);
