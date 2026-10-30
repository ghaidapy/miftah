//! Pure, platform-independent logic for Miftah.
//!
//! Nothing in this crate talks to Windows. The app crate (`src-tauri`) feeds it
//! key maps and text, and applies the results. Modules arrive with their
//! features: `keymap` (FR-2), `convert` (FR-3), `lexicon` (FR-4.1),
//! `my_words` (FR-4.2), `digits` (FR-7) and `auto` (FR-8).

#![forbid(unsafe_code)]

pub mod auto;
pub mod convert;
pub mod digits;
pub mod keymap;
pub mod lexicon;
pub mod my_words;
