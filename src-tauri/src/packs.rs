//! The word packs installed with Miftah (FR-4): one folder each, found at start, memory-mapped
//! and checked once. A pack whose word file is missing or damaged stays listed with the reason,
//! and conversion goes on without it (S82).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use memmap2::Mmap;
use miftah_core::convert::Lexicon;
use miftah_core::keymap::{Keymap, Layer};
use miftah_core::lexicon::{Manifest, Source, WordList};
use serde::Serialize;

use crate::settings::WordsSettings;

const MANIFEST_FILE: &str = "manifest.json";
const WORDS_FILE: &str = "words.fst";

/// Why a pack's words can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    Missing,
    Damaged,
}

pub struct Pack {
    pub manifest: Manifest,
    pub words: Result<WordList<Mmap>, Problem>,
}

/// Every pack in `dir`, in folder order. A folder is a pack when it has a readable manifest whose
/// id is the folder's name, so ids are unique.
pub fn load(dir: &Path) -> Vec<Pack> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut folders: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    folders.sort();
    folders
        .into_iter()
        .filter_map(|folder| {
            let manifest: Manifest =
                serde_json::from_slice(&fs::read(folder.join(MANIFEST_FILE)).ok()?).ok()?;
            if folder.file_name()? != manifest.id.as_str() {
                return None;
            }
            let words = open(&folder.join(WORDS_FILE), &manifest);
            Some(Pack { manifest, words })
        })
        .collect()
}

fn open(path: &Path, manifest: &Manifest) -> Result<WordList<Mmap>, Problem> {
    let file = File::open(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => Problem::Missing,
        _ => Problem::Damaged,
    })?;
    // SAFETY: the pack is part of Miftah's installation and nothing writes to it while Miftah
    // runs (updates replace it after Miftah exits). The checksum is verified before any lookup.
    let bytes = unsafe { Mmap::map(&file) }.map_err(|_| Problem::Damaged)?;
    WordList::new(manifest.normalization.clone(), bytes).map_err(|_| Problem::Damaged)
}

/// The words for a keyboard: those of the pack whose letters its keys type the most, if that
/// pack is on and intact. Chosen by what the keys type, not by the language Windows lists the
/// keyboard under, so a US keyboard added under Arabic still gets English, and key edits count.
pub fn lexicon_for<'p>(
    packs: &'p [Pack],
    keymap: &Keymap,
    settings: &WordsSettings,
) -> Option<&'p dyn Lexicon> {
    lexicon_at(packs, lexicon_index(packs, keymap, settings)?)
}

/// Like [`lexicon_for`], as the pack's place in `packs`, for callers that keep the choice.
pub fn lexicon_index(packs: &[Pack], keymap: &Keymap, settings: &WordsSettings) -> Option<usize> {
    let typed = |pack: &Pack| -> usize {
        keymap
            .values()
            .flat_map(|output| [output.get(Layer::Normal), output.get(Layer::Shift)])
            .map(|text| pack.manifest.normalization.count_letters(text))
            .sum()
    };
    // The first pack wins a tie, so the choice doesn't depend on anything but folder order.
    let mut best: Option<(usize, usize)> = None;
    for (index, pack) in packs.iter().enumerate() {
        let count = typed(pack);
        if count > best.map_or(0, |(_, most)| most) {
            best = Some((index, count));
        }
    }
    let (index, _) = best?;
    let pack = &packs[index];
    (!settings.disabled_packs.contains(&pack.manifest.id) && pack.words.is_ok()).then_some(index)
}

/// The words of the pack at `index` in `packs`, from [`lexicon_index`].
pub fn lexicon_at(packs: &[Pack], index: usize) -> Option<&dyn Lexicon> {
    packs
        .get(index)?
        .words
        .as_ref()
        .ok()
        .map(|words| words as &dyn Lexicon)
}

/// Turns a pack on or off. Only packs that exist can be turned off, so the setting never collects
/// unknown names.
pub fn set_enabled(
    packs: &[Pack],
    settings: &mut WordsSettings,
    id: &str,
    enabled: bool,
) -> Result<(), String> {
    if !packs.iter().any(|pack| pack.manifest.id == id) {
        return Err("unknownPack".to_owned());
    }
    if enabled {
        settings.disabled_packs.remove(id);
    } else {
        settings.disabled_packs.insert(id.to_owned());
    }
    Ok(())
}

/// One pack as the Words tab shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackView {
    id: String,
    language: String,
    name: BTreeMap<String, String>,
    source: Source,
    enabled: bool,
    /// How many words it knows, when its word file loaded.
    words: Option<usize>,
    problem: Option<Problem>,
}

pub fn view(packs: &[Pack], settings: &WordsSettings) -> Vec<PackView> {
    packs
        .iter()
        .map(|pack| PackView {
            id: pack.manifest.id.clone(),
            language: pack.manifest.language.clone(),
            name: pack.manifest.name.clone(),
            source: pack.manifest.source.clone(),
            enabled: !settings.disabled_packs.contains(&pack.manifest.id),
            words: pack.words.as_ref().ok().map(WordList::len),
            problem: pack.words.as_ref().err().copied(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use miftah_core::convert::{self, Layout, NoLexicon};
    use miftah_core::keymap::KeyOutput;

    use super::*;

    fn shipped() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs")
    }

    /// A copy of the shipped English pack's manifest in a scratch folder named `folder`, with
    /// `words` as its word file (or none).
    fn english_pack_in(folder: &str, words: Option<&[u8]>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        let folder = dir.path().join(folder);
        fs::create_dir(&folder).expect("pack folder");
        fs::copy(
            shipped().join("en").join(MANIFEST_FILE),
            folder.join(MANIFEST_FILE),
        )
        .expect("copy manifest");
        if let Some(words) = words {
            fs::write(folder.join(WORDS_FILE), words).expect("write words");
        }
        dir
    }

    fn english_pack_with(words: Option<&[u8]>) -> tempfile::TempDir {
        english_pack_in("en", words)
    }

    fn keymap(keys: &[(u16, &str)]) -> Keymap {
        keys.iter()
            .map(|&(key, text)| {
                let output = KeyOutput {
                    normal: text.to_owned(),
                    shift: String::new(),
                };
                (key, output)
            })
            .collect()
    }

    /// The keys of "night" and B on US and Arabic 101: B types لا, and so do G then H.
    fn us() -> Keymap {
        keymap(&[
            (0x30, "b"),
            (0x22, "g"),
            (0x23, "h"),
            (0x31, "n"),
            (0x17, "i"),
            (0x14, "t"),
        ])
    }

    fn arabic() -> Keymap {
        keymap(&[
            (0x30, "لا"),
            (0x22, "ل"),
            (0x23, "ا"),
            (0x31, "ى"),
            (0x17, "ه"),
            (0x14, "ف"),
        ])
    }

    /// Converts with the packs each keyboard gets, as `convert_text` does.
    fn convert_with(packs: &[Pack], settings: &WordsSettings, text: &str) -> String {
        let keymaps = [us(), arabic()];
        let lexicons = [&keymaps[0], &keymaps[1]]
            .map(|keymap| lexicon_for(packs, keymap, settings).unwrap_or(&NoLexicon));
        convert::convert(text, &keymaps.clone().map(Layout::new), lexicons).text
    }

    #[test]
    fn the_shipped_packs_load() {
        let packs = load(&shipped());
        let ids: Vec<_> = packs.iter().map(|pack| pack.manifest.id.as_str()).collect();
        assert_eq!(ids, ["ar", "en"]);
        for pack in &packs {
            let words = pack.words.as_ref().expect("intact");
            assert!(words.len() > 40_000, "{}", pack.manifest.id);
        }
    }

    #[test]
    fn a_keyboard_gets_the_pack_of_the_letters_it_types() {
        let packs = load(&shipped());
        let settings = WordsSettings::default();
        let english = lexicon_for(&packs, &us(), &settings).expect("US types English letters");
        assert!(english.rank("night").is_some());
        let arabic = lexicon_for(&packs, &arabic(), &settings).expect("Arabic letters");
        assert!(arabic.rank("مرحبا").is_some());
        assert!(arabic.rank("night").is_none());
        let digits = keymap(&[(0x02, "1"), (0x03, "2")]);
        assert!(lexicon_for(&packs, &digits, &settings).is_none());
    }

    #[test]
    fn s14_converts_with_the_pack_its_keys_choose() {
        let packs = load(&shipped());
        assert_eq!(
            convert_with(&packs, &WordsSettings::default(), "ىهلاف"),
            "night"
        );
    }

    #[test]
    fn s26_a_pack_that_is_off_isnt_used() {
        let packs = load(&shipped());
        let mut settings = WordsSettings::default();
        set_enabled(&packs, &mut settings, "en", false).expect("known pack");
        assert_eq!(convert_with(&packs, &settings, "ىهلاف"), "nibt");
        assert!(
            lexicon_for(&packs, &us(), &settings).is_none(),
            "no other pack stands in"
        );
        assert!(lexicon_for(&packs, &arabic(), &settings).is_some());
        let shown = view(&packs, &settings);
        assert!(
            !shown
                .iter()
                .find(|pack| pack.id == "en")
                .expect("en")
                .enabled
        );

        set_enabled(&packs, &mut settings, "en", true).expect("known pack");
        assert!(settings.disabled_packs.is_empty());
        assert_eq!(convert_with(&packs, &settings, "ىهلاف"), "night");
        assert_eq!(
            set_enabled(&packs, &mut settings, "xx", false),
            Err("unknownPack".to_owned())
        );
    }

    #[test]
    fn s82_a_missing_word_file_is_reported() {
        let dir = english_pack_with(None);
        let packs = load(dir.path());
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].words.as_ref().err(), Some(&Problem::Missing));
        assert!(lexicon_for(&packs, &us(), &WordsSettings::default()).is_none());
    }

    #[test]
    fn s82_a_damaged_or_cut_short_word_file_is_reported() {
        let real = fs::read(shipped().join("en").join(WORDS_FILE)).expect("shipped words");
        let cut = &real[..real.len() / 2];
        for words in [b"not a word file".as_slice(), cut, &[]] {
            let dir = english_pack_with(Some(words));
            let packs = load(dir.path());
            assert_eq!(packs[0].words.as_ref().err(), Some(&Problem::Damaged));
        }
    }

    #[test]
    fn s82_conversion_goes_on_without_a_pack() {
        let dir = english_pack_with(None);
        let packs = load(dir.path());
        assert_eq!(
            convert_with(&packs, &WordsSettings::default(), "ىهلاف"),
            "nibt",
            "without words, لا is read as one key"
        );
    }

    #[test]
    fn a_folder_without_a_matching_manifest_isnt_a_pack() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::create_dir(dir.path().join("stray")).expect("folder");
        fs::write(dir.path().join("stray").join(MANIFEST_FILE), "{ damaged").expect("write");
        fs::write(dir.path().join("NOTICE"), "a file, not a pack").expect("write");
        assert!(load(dir.path()).is_empty());
        assert!(load(&dir.path().join("nowhere")).is_empty());

        // A manifest whose id isn't its folder's name: a copy can't make two packs with one id.
        let copied = english_pack_in("en-copy", None);
        assert!(load(copied.path()).is_empty());
    }

    #[test]
    fn the_view_shows_size_source_and_problems() {
        let packs = load(&shipped());
        let shown = view(&packs, &WordsSettings::default());
        let english = shown.iter().find(|pack| pack.id == "en").expect("en");
        assert!(english.enabled);
        assert!(english.words.is_some_and(|count| count > 40_000));
        assert_eq!(english.problem, None);
        assert_eq!(english.source.license, "CC BY-SA 4.0");

        let dir = english_pack_with(None);
        let missing = view(&load(dir.path()), &WordsSettings::default());
        assert_eq!(missing[0].words, None);
        assert_eq!(missing[0].problem, Some(Problem::Missing));
    }
}
