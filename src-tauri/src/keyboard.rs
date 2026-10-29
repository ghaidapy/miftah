//! The two layouts Miftah converts between, and the Keyboard tab's view of them (FR-2).
//! Windows access is passed in, so everything here is unit-tested with fake layouts.

use std::collections::BTreeMap;

use miftah_core::keymap::{self, Keymap, Layer, ScanCode};
use serde::Serialize;

use crate::platform::InstalledLayout;
use crate::settings::{KeyboardSettings, LayoutChoice};

/// The longest text one key may type after an edit (Arabic 101's لا is two characters).
pub const MAX_KEY_CHARS: usize = 4;

/// Why a keyboard change was refused. Sent to the UI as a code it translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardError {
    NoPair,
    NotInstalled,
    SameLayout,
    InvalidText,
}

impl KeyboardError {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoPair => "noPair",
            Self::NotInstalled => "notInstalled",
            Self::SameLayout => "sameLayout",
            Self::InvalidText => "invalidText",
        }
    }
}

impl std::fmt::Display for KeyboardError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

/// The first two installed layouts in different languages (for example US and Arabic 101), or
/// simply the first two when every layout shares a language.
pub fn default_pair(installed: &[InstalledLayout]) -> Option<[LayoutChoice; 2]> {
    let first = installed.first()?;
    let second = installed
        .iter()
        .skip(1)
        .find(|layout| layout.primary_language() != first.primary_language())
        .or_else(|| installed.get(1))?;
    Some([LayoutChoice::new(&first.id), LayoutChoice::new(&second.id)])
}

/// Picks the default pair when none is chosen yet. Returns whether anything changed.
pub fn ensure_pair(settings: &mut KeyboardSettings, installed: &[InstalledLayout]) -> bool {
    if settings.pair.is_some() {
        return false;
    }
    settings.pair = default_pair(installed);
    settings.pair.is_some()
}

/// Puts `id` in one of the two slots, dropping that slot's edits (they belonged to the old layout).
pub fn choose(
    settings: &mut KeyboardSettings,
    installed: &[InstalledLayout],
    slot: usize,
    id: &str,
) -> Result<(), KeyboardError> {
    if !installed.iter().any(|layout| layout.id == id) {
        return Err(KeyboardError::NotInstalled);
    }
    let pair = settings.pair.as_mut().ok_or(KeyboardError::NoPair)?;
    if pair
        .get(1 - slot.min(1))
        .is_some_and(|other| other.id == id)
    {
        return Err(KeyboardError::SameLayout);
    }
    let choice = pair.get_mut(slot).ok_or(KeyboardError::NoPair)?;
    if choice.id != id {
        *choice = LayoutChoice::new(id);
    }
    Ok(())
}

/// Records what a key types on one layer, as an edit on top of what Windows reports.
pub fn edit_key(
    settings: &mut KeyboardSettings,
    detected: &Keymap,
    slot: usize,
    key: ScanCode,
    layer: Layer,
    text: &str,
) -> Result<(), KeyboardError> {
    if text.chars().count() > MAX_KEY_CHARS || text.chars().any(char::is_control) {
        return Err(KeyboardError::InvalidText);
    }
    let choice = settings
        .pair
        .as_mut()
        .and_then(|pair| pair.get_mut(slot))
        .ok_or(KeyboardError::NoPair)?;
    choice.overrides.set(detected, key, layer, text);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// Two layouts are chosen and installed.
    Ready,
    /// Fewer than two layouts are installed (S03).
    NeedTwo,
    /// A chosen layout isn't installed any more (S81).
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyView {
    pub normal: String,
    pub shift: String,
    pub edited_normal: bool,
    pub edited_shift: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutView {
    pub id: String,
    pub keys: BTreeMap<ScanCode, KeyView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardView {
    pub status: Status,
    pub installed: Vec<InstalledLayout>,
    /// The chosen layout ids, also when one is missing, so the tab can show what to replace.
    pub chosen: Option<[String; 2]>,
    /// Both layouts' keys, once both are installed.
    pub layouts: Option<[LayoutView; 2]>,
    /// The physical keys, row by row.
    pub rows: Vec<Vec<ScanCode>>,
    pub reviewed: bool,
}

pub fn view(
    settings: &KeyboardSettings,
    installed: Vec<InstalledLayout>,
    detect: impl Fn(&InstalledLayout) -> Keymap,
) -> KeyboardView {
    let find = |id: &str| installed.iter().find(|layout| layout.id == id);
    let layouts = settings.pair.as_ref().and_then(|[first, second]| {
        Some([
            layout_view(first, &detect(find(&first.id)?)),
            layout_view(second, &detect(find(&second.id)?)),
        ])
    });
    let status = match (&layouts, installed.len()) {
        (Some(_), _) => Status::Ready,
        (None, count) if count < 2 => Status::NeedTwo,
        (None, _) => Status::Missing,
    };
    KeyboardView {
        status,
        chosen: settings
            .pair
            .as_ref()
            .map(|[first, second]| [first.id.clone(), second.id.clone()]),
        layouts,
        rows: keymap::ROWS.iter().map(|row| row.to_vec()).collect(),
        reviewed: settings.reviewed,
        installed,
    }
}

fn layout_view(choice: &LayoutChoice, detected: &Keymap) -> LayoutView {
    let effective = choice.overrides.apply(detected);
    let keys = keymap::scan_codes()
        .map(|key| {
            let output = effective.get(&key).cloned().unwrap_or_default();
            let view = KeyView {
                edited_normal: choice.overrides.is_edited(key, Layer::Normal),
                edited_shift: choice.overrides.is_edited(key, Layer::Shift),
                normal: output.normal,
                shift: output.shift,
            };
            (key, view)
        })
        .collect();
    LayoutView {
        id: choice.id.clone(),
        keys,
    }
}

#[cfg(test)]
mod tests {
    use miftah_core::keymap::KeyOutput;

    use super::*;

    fn layout(id: &str, locale: &str) -> InstalledLayout {
        InstalledLayout {
            id: id.into(),
            name: id.into(),
            locale: locale.into(),
            hkl: 0,
        }
    }

    fn us() -> InstalledLayout {
        layout("00000409:0409", "en-US")
    }

    fn uk() -> InstalledLayout {
        layout("00000809:0809", "en-GB")
    }

    fn arabic() -> InstalledLayout {
        layout("00000401:0c01", "ar-EG")
    }

    fn fake_detect(layout: &InstalledLayout) -> Keymap {
        let normal = if layout.locale.starts_with("ar") {
            "ا"
        } else {
            "h"
        };
        Keymap::from([(
            0x23,
            KeyOutput {
                normal: normal.into(),
                shift: normal.to_uppercase(),
            },
        )])
    }

    #[test]
    fn default_pair_prefers_two_different_languages() {
        let pair = default_pair(&[us(), uk(), arabic()]).expect("pair");
        assert_eq!(pair[0].id, us().id);
        assert_eq!(pair[1].id, arabic().id);
    }

    #[test]
    fn default_pair_falls_back_to_the_first_two() {
        let pair = default_pair(&[us(), uk()]).expect("pair");
        assert_eq!([&pair[0].id, &pair[1].id], [&us().id, &uk().id]);
        assert!(default_pair(&[us()]).is_none());
    }

    #[test]
    fn s02_first_run_picks_and_shows_both_layouts() {
        let mut settings = KeyboardSettings::default();
        assert!(ensure_pair(&mut settings, &[us(), arabic()]));
        assert!(!ensure_pair(&mut settings, &[us(), arabic()]), "only once");
        let view = view(&settings, vec![us(), arabic()], fake_detect);
        assert_eq!(view.status, Status::Ready);
        let layouts = view.layouts.expect("layouts");
        assert_eq!(layouts[0].keys[&0x23].normal, "h");
        assert_eq!(layouts[1].keys[&0x23].normal, "ا");
        assert_eq!(layouts[0].keys.len(), 48);
        assert!(!view.reviewed);
    }

    #[test]
    fn s03_one_layout_needs_a_second() {
        let mut settings = KeyboardSettings::default();
        assert!(!ensure_pair(&mut settings, &[us()]));
        assert_eq!(
            view(&settings, vec![us()], fake_detect).status,
            Status::NeedTwo
        );
    }

    #[test]
    fn s81_a_removed_layout_is_reported_missing() {
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &[us(), arabic()]);
        let view = view(&settings, vec![us(), uk()], fake_detect);
        assert_eq!(view.status, Status::Missing);
        assert_eq!(view.chosen.expect("chosen")[1], arabic().id);
        assert!(view.layouts.is_none());
    }

    #[test]
    fn s05_the_same_layout_cant_fill_both_slots() {
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &[us(), arabic()]);
        assert_eq!(
            choose(&mut settings, &[us(), arabic()], 1, &us().id),
            Err(KeyboardError::SameLayout)
        );
    }

    #[test]
    fn choosing_a_new_layout_drops_the_old_edits() {
        let installed = [us(), uk(), arabic()];
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &installed);
        let detected = fake_detect(&us());
        edit_key(&mut settings, &detected, 0, 0x23, Layer::Normal, "x").expect("edit");
        choose(&mut settings, &installed, 0, &uk().id).expect("choose");
        let pair = settings.pair.expect("pair");
        assert_eq!(pair[0].id, uk().id);
        assert!(pair[0].overrides.is_empty());
    }

    #[test]
    fn edits_show_as_edited_and_reject_bad_text() {
        let installed = vec![us(), arabic()];
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &installed);
        let detected = fake_detect(&arabic());
        edit_key(&mut settings, &detected, 1, 0x23, Layer::Shift, "آ").expect("edit");
        assert_eq!(
            edit_key(&mut settings, &detected, 1, 0x23, Layer::Shift, "toolong"),
            Err(KeyboardError::InvalidText)
        );
        let key = &view(&settings, installed, fake_detect)
            .layouts
            .expect("layouts")[1]
            .keys[&0x23];
        assert_eq!(key.shift, "آ");
        assert!(key.edited_shift);
        assert!(!key.edited_normal);
    }
}
