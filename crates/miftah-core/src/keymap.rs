//! Keyboard maps: what each physical key types in a layout.
//!
//! Keys are identified by scan code (their physical position), not by letter, so a map holds for
//! any layout: US, Arabic 101, AZERTY, and so on. Windows is the source of truth for what a key
//! types; the user's edits are stored separately as overrides on top of it (FR-2).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A physical key, identified by its set-1 scan code.
pub type ScanCode = u16;

/// The physical keys Miftah maps, row by row as they sit on the keyboard, left to right.
/// `0x56` is the extra key next to left Shift that only ISO keyboards have.
pub const ROWS: [&[ScanCode]; 4] = [
    &[
        0x29, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D,
    ],
    &[
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x2B,
    ],
    &[
        0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
    ],
    &[
        0x56, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35,
    ],
];

/// Every mapped key, in row order.
pub fn scan_codes() -> impl Iterator<Item = ScanCode> {
    ROWS.iter().flat_map(|row| row.iter().copied())
}

/// Without or with Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    Normal,
    Shift,
}

/// What a key types on each layer. Empty when it types nothing (or only starts a dead key).
/// Some keys type more than one character, such as لا on Arabic 101.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyOutput {
    pub normal: String,
    pub shift: String,
}

impl KeyOutput {
    pub fn get(&self, layer: Layer) -> &str {
        match layer {
            Layer::Normal => &self.normal,
            Layer::Shift => &self.shift,
        }
    }

    fn get_mut(&mut self, layer: Layer) -> &mut String {
        match layer {
            Layer::Normal => &mut self.normal,
            Layer::Shift => &mut self.shift,
        }
    }
}

/// What every key of one layout types.
pub type Keymap = BTreeMap<ScanCode, KeyOutput>;

/// The user's edits for one layout: only the layers that differ from Windows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Overrides(BTreeMap<ScanCode, KeyOverride>);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<String>,
}

impl KeyOverride {
    fn slot(&mut self, layer: Layer) -> &mut Option<String> {
        match layer {
            Layer::Normal => &mut self.normal,
            Layer::Shift => &mut self.shift,
        }
    }

    pub fn get(&self, layer: Layer) -> Option<&str> {
        match layer {
            Layer::Normal => self.normal.as_deref(),
            Layer::Shift => self.shift.as_deref(),
        }
    }
}

impl Overrides {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the user changed this key's layer.
    pub fn is_edited(&self, key: ScanCode, layer: Layer) -> bool {
        self.0
            .get(&key)
            .is_some_and(|edit| edit.get(layer).is_some())
    }

    /// Records an edit. Setting a key back to what Windows reports removes the override, so the
    /// stored edits only ever hold real differences.
    pub fn set(&mut self, detected: &Keymap, key: ScanCode, layer: Layer, value: &str) {
        let windows_value = detected.get(&key).map_or("", |output| output.get(layer));
        let edit = self.0.entry(key).or_default();
        *edit.slot(layer) = (value != windows_value).then(|| value.to_owned());
        if edit.normal.is_none() && edit.shift.is_none() {
            self.0.remove(&key);
        }
    }

    /// What the layout types once the edits are applied on top of Windows' map.
    pub fn apply(&self, detected: &Keymap) -> Keymap {
        let mut keymap = detected.clone();
        for (&key, edit) in &self.0 {
            let output = keymap.entry(key).or_default();
            for layer in [Layer::Normal, Layer::Shift] {
                if let Some(value) = edit.get(layer) {
                    value.clone_into(output.get_mut(layer));
                }
            }
        }
        keymap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detected() -> Keymap {
        let mut keymap = Keymap::new();
        keymap.insert(
            0x23,
            KeyOutput {
                normal: "ا".into(),
                shift: "أ".into(),
            },
        );
        keymap.insert(
            0x30,
            KeyOutput {
                normal: "لا".into(),
                shift: "لآ".into(),
            },
        );
        keymap
    }

    #[test]
    fn rows_cover_48_unique_keys() {
        let keys: Vec<_> = scan_codes().collect();
        assert_eq!(keys.len(), 48);
        let unique: std::collections::BTreeSet<_> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len());
    }

    #[test]
    fn an_edit_changes_only_that_key_and_layer() {
        let detected = detected();
        let mut overrides = Overrides::default();
        overrides.set(&detected, 0x23, Layer::Shift, "آ");
        let keymap = overrides.apply(&detected);
        assert_eq!(keymap[&0x23].normal, "ا");
        assert_eq!(keymap[&0x23].shift, "آ");
        assert_eq!(keymap[&0x30], detected[&0x30]);
        assert!(overrides.is_edited(0x23, Layer::Shift));
        assert!(!overrides.is_edited(0x23, Layer::Normal));
    }

    #[test]
    fn setting_a_key_back_to_windows_removes_the_edit() {
        let detected = detected();
        let mut overrides = Overrides::default();
        overrides.set(&detected, 0x23, Layer::Normal, "x");
        overrides.set(&detected, 0x23, Layer::Normal, "ا");
        assert!(overrides.is_empty());
    }

    #[test]
    fn a_key_windows_leaves_empty_can_be_filled_in() {
        let detected = detected();
        let mut overrides = Overrides::default();
        overrides.set(&detected, 0x56, Layer::Normal, "<");
        assert_eq!(overrides.apply(&detected)[&0x56].normal, "<");
        assert_eq!(overrides.apply(&detected)[&0x56].shift, "");
    }

    #[test]
    fn overrides_store_only_the_differences() {
        let detected = detected();
        let mut overrides = Overrides::default();
        overrides.set(&detected, 0x23, Layer::Shift, "آ");
        let json = serde_json::to_string(&overrides).expect("serialize");
        assert_eq!(json, r#"{"35":{"shift":"آ"}}"#);
        let back: Overrides = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, overrides);
    }
}
