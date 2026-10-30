//! The My words file (FR-4.2): `my-words.json` beside the settings, written only when the list
//! changes. Like the settings, a damaged file is kept as `my-words.bak.json` and an unreadable one
//! is never overwritten. Entries a hand edit made invalid (with a space, too long, past the
//! limit) are dropped when the file loads, so the next change saves the list without them.

use std::io;
use std::path::Path;

use miftah_core::my_words::MyWords;
use serde::{Deserialize, Serialize};

use crate::store::{self, Files, LoadOutcome, Versioned};

const FILES: Files = Files {
    name: "my-words.json",
    backup: "my-words.bak.json",
    temp: "my-words.json.tmp",
};
const CURRENT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct MyWordsFile {
    version: u32,
    words: Vec<String>,
}

impl Default for MyWordsFile {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            words: Vec::new(),
        }
    }
}

impl Versioned for MyWordsFile {
    const CURRENT: u32 = CURRENT_VERSION;

    fn version(&self) -> u32 {
        self.version
    }
}

/// Loads the list. A missing file is an empty list, and nothing is written until a word is added.
pub fn load(dir: &Path) -> (MyWords, LoadOutcome) {
    let (file, outcome) = store::load::<MyWordsFile>(dir, &FILES);
    (MyWords::new(file.words), outcome)
}

pub fn save(dir: &Path, words: &MyWords) -> io::Result<()> {
    let file = MyWordsFile {
        version: CURRENT_VERSION,
        words: words.words().to_vec(),
    };
    store::save(dir, &FILES, &file)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn s28_my_words_load_back_and_leave_no_temp_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (empty, outcome) = load(dir.path());
        assert_eq!(outcome, LoadOutcome::FirstRun);
        assert_eq!(empty, MyWords::default());
        assert!(
            !dir.path().join(FILES.name).exists(),
            "loading doesn't create the file"
        );

        let words = MyWords::new(["API".to_owned(), "مفتاح".to_owned()]);
        save(dir.path(), &words).expect("save");
        assert_eq!(load(dir.path()), (words, LoadOutcome::Loaded));
        let names: Vec<_> = fs::read_dir(dir.path())
            .expect("list")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names, ["my-words.json"]);
    }

    #[test]
    fn s28_a_damaged_file_is_backed_up_and_the_list_starts_empty() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(dir.path().join(FILES.name), "[ not my words").expect("write");
        let (words, outcome) = load(dir.path());
        assert_eq!(outcome, LoadOutcome::Recovered);
        assert_eq!(words, MyWords::default());
        assert_eq!(
            fs::read_to_string(dir.path().join(FILES.backup)).expect("backup kept"),
            "[ not my words"
        );
    }

    #[test]
    fn a_hand_edited_file_keeps_its_valid_words() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(
            dir.path().join(FILES.name),
            r#"{ "version": 1, "words": ["API", "two words", "api", "Miftah"] }"#,
        )
        .expect("write");
        let (words, outcome) = load(dir.path());
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(words.words(), ["API", "Miftah"]);
    }
}
