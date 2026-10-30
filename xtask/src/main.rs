//! Maintenance tasks, run with `cargo xtask <task>`.
//!
//! `build-packs` rebuilds every word pack's `words.fst` (FR-4) from the frequency list pinned in
//! its manifest. The packs are committed, so this only runs when a manifest changes. Sources are
//! downloaded once into `target/pack-sources` and checked against their SHA-256 before use.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

use miftah_core::lexicon::{self, Normalization, WordList};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The parts of a pack manifest the build needs; the app ignores `build`.
#[derive(Deserialize)]
struct Manifest {
    id: String,
    normalization: Normalization,
    build: Option<Build>,
}

#[derive(Deserialize)]
struct Build {
    /// A frequency list, one `word count` line per word, most common first.
    url: String,
    sha256: String,
    limit: usize,
}

type Result<T = ()> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let result = match env::args().nth(1).as_deref() {
        Some("build-packs") => build_packs(),
        _ => Err("usage: cargo xtask build-packs".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace")
        .to_owned()
}

fn build_packs() -> Result {
    let root = workspace_root();
    let sources = root.join("target").join("pack-sources");
    fs::create_dir_all(&sources).map_err(|error| format!("{}: {error}", sources.display()))?;
    let mut folders: Vec<PathBuf> = fs::read_dir(root.join("packs"))
        .map_err(|error| format!("packs: {error}"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join("manifest.json").is_file())
        .collect();
    folders.sort();
    for folder in folders {
        build_pack(&folder, &sources)?;
    }
    Ok(())
}

fn build_pack(folder: &Path, sources: &Path) -> Result {
    let path = folder.join("manifest.json");
    let manifest: Manifest = fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    // The app only loads a pack whose id is its folder's name.
    if folder.file_name().and_then(|name| name.to_str()) != Some(manifest.id.as_str()) {
        return Err(format!(
            "{}: id {:?} must be the folder's name",
            path.display(),
            manifest.id
        ));
    }
    let Some(build) = manifest.build else {
        println!("{}: no build source, skipped", manifest.id);
        return Ok(());
    };
    if build.sha256.len() != 64
        || !build
            .sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(format!(
            "{}: build.sha256 must be 64 lowercase hex digits",
            manifest.id
        ));
    }

    let source = sources.join(format!("{}-{}.txt", manifest.id, &build.sha256[..12]));
    if !source.exists() {
        download(&build.url, &source)?;
    }
    let bytes = fs::read(&source).map_err(|error| format!("{}: {error}", source.display()))?;
    let digest = hex(&Sha256::digest(&bytes));
    if digest != build.sha256 {
        let _ = fs::remove_file(&source);
        return Err(format!(
            "{}: the source's SHA-256 is {digest}, but the manifest pins {}",
            manifest.id, build.sha256
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{}: not UTF-8", manifest.id))?;
    let words = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| line.split_whitespace().next());
    let fst = lexicon::build(&manifest.normalization, words, build.limit)
        .map_err(|error| format!("{}: {error}", manifest.id))?;
    let count = WordList::new(manifest.normalization, fst.as_slice())
        .map_err(|error| format!("{}: {error}", manifest.id))?
        .len();

    // Written beside the old file and renamed over it, so an interrupted build leaves no half file;
    // a failed one removes its partial file, which would otherwise ship with the packs.
    let target = folder.join("words.fst");
    let partial = folder.join("words.fst.partial");
    if let Err(error) = fs::write(&partial, &fst).and_then(|()| fs::rename(&partial, &target)) {
        let _ = fs::remove_file(&partial);
        return Err(format!("{}: {error}", target.display()));
    }
    println!(
        "{}: {count} words, {} KiB",
        manifest.id,
        fst.len().div_ceil(1024)
    );
    Ok(())
}

/// Downloads with the system's curl (part of Windows 10 and later), so the task needs no HTTP
/// library of its own.
fn download(url: &str, to: &Path) -> Result {
    println!("downloading {url}");
    let partial = to.with_extension("partial");
    let status = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--retry",
            "3",
        ])
        .arg("--output")
        .arg(&partial)
        .arg(url)
        .status()
        .map_err(|error| format!("couldn't run curl: {error}"))?;
    if !status.success() {
        let _ = fs::remove_file(&partial);
        return Err(format!("downloading {url} failed ({status})"));
    }
    fs::rename(&partial, to).map_err(|error| format!("{}: {error}", to.display()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}
