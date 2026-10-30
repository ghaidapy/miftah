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
    UnknownKey,
}

impl KeyboardError {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoPair => "noPair",
            Self::NotInstalled => "notInstalled",
            Self::SameLayout => "sameLayout",
            Self::InvalidText => "invalidText",
            Self::UnknownKey => "unknownKey",
        }
    }
}

impl std::fmt::Display for KeyboardError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

/// The keyboard part of a layout id (its KLID), without the language: `00000409` for US whether
/// it's installed under English or Arabic. Two layouts with the same KLID type the same.
pub fn klid(id: &str) -> &str {
    id.split(':').next().unwrap_or(id)
}

fn distinct_keyboards(installed: &[InstalledLayout]) -> usize {
    let mut klids: Vec<&str> = installed.iter().map(|layout| klid(&layout.id)).collect();
    klids.sort_unstable();
    klids.dedup();
    klids.len()
}

/// The first two installed layouts that are different keyboards, preferring different languages
/// (for example US and Arabic 101). None when every layout is the same keyboard, because
/// converting between identical keyboards changes nothing.
pub fn default_pair(installed: &[InstalledLayout]) -> Option<[LayoutChoice; 2]> {
    let first = installed.first()?;
    let different = |layout: &&InstalledLayout| klid(&layout.id) != klid(&first.id);
    let second = installed
        .iter()
        .filter(different)
        .find(|layout| layout.primary_language() != first.primary_language())
        .or_else(|| installed.iter().find(different))?;
    Some([LayoutChoice::new(&first.id), LayoutChoice::new(&second.id)])
}

/// Finds a chosen layout again when Windows gave it a new id: languages without a fixed LCID get
/// temporary ones that change when the language list is reordered. The keyboard (KLID) and the
/// user's edits stay. Returns whether anything changed.
fn reconcile(settings: &mut KeyboardSettings, installed: &[InstalledLayout]) -> bool {
    let mut changed = false;
    for choice in settings.pair.iter_mut().flatten() {
        if installed.iter().any(|layout| layout.id == choice.id) {
            continue;
        }
        if let Some(same) = installed
            .iter()
            .find(|layout| klid(&layout.id) == klid(&choice.id))
        {
            choice.id.clone_from(&same.id);
            changed = true;
        }
    }
    changed
}

/// Keeps the chosen pair in step with Windows: re-finds layouts whose id changed, drops a pair of
/// two identical keyboards (it converts nothing), and picks the default pair when none is chosen.
/// Returns whether anything changed.
pub fn ensure_pair(settings: &mut KeyboardSettings, installed: &[InstalledLayout]) -> bool {
    let mut changed = reconcile(settings, installed);
    if let Some([first, second]) = &settings.pair
        && klid(&first.id) == klid(&second.id)
    {
        settings.pair = None;
        changed = true;
    }
    if settings.pair.is_none() {
        settings.pair = default_pair(installed);
        changed |= settings.pair.is_some();
    }
    changed
}

/// Puts `id` in one of the two slots. A different keyboard drops that slot's edits (they belonged
/// to the old keyboard); the same keyboard under another language keeps them.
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
        .is_some_and(|other| klid(&other.id) == klid(id))
    {
        return Err(KeyboardError::SameLayout);
    }
    let choice = pair.get_mut(slot).ok_or(KeyboardError::NoPair)?;
    if klid(&choice.id) == klid(id) {
        id.clone_into(&mut choice.id);
    } else {
        *choice = LayoutChoice::new(id);
    }
    Ok(())
}

/// Whether a saved pair can no longer be used (a keyboard was removed, or it's down to one), so
/// startup should open the window and ask for a new choice (S81). Users who never had two
/// keyboards aren't asked at every start.
pub fn needs_attention(settings: &KeyboardSettings, installed: &[InstalledLayout]) -> bool {
    settings.pair.is_some() && status(settings, installed) != Status::Ready
}

/// What both chosen layouts type, with the user's edits applied: the maps conversion uses.
pub fn effective_keymaps(
    settings: &KeyboardSettings,
    installed: &[InstalledLayout],
    detect: impl Fn(&InstalledLayout) -> Keymap,
) -> Result<[Keymap; 2], KeyboardError> {
    Ok(
        chosen(settings, installed)?
            .map(|(choice, layout)| choice.overrides.apply(&detect(layout))),
    )
}

/// Windows' handles for both chosen layouts: the keyboards to switch to after converting (FR-5.2).
pub fn handles(
    settings: &KeyboardSettings,
    installed: &[InstalledLayout],
) -> Result<[isize; 2], KeyboardError> {
    Ok(chosen(settings, installed)?.map(|(_, layout)| layout.hkl))
}

/// The language tag each chosen layout is made for (`ar-SA` for Arabic 101), for what's data per
/// language, such as how numbers are written (FR-7). It's the keyboard's own language, not the one
/// Windows lists it under: a US keyboard added under Arabic still writes English.
pub fn locales(
    settings: &KeyboardSettings,
    installed: &[InstalledLayout],
) -> Result<[String; 2], KeyboardError> {
    Ok(chosen(settings, installed)?.map(|(_, layout)| layout.layout_locale.clone()))
}

/// The pair and the installed layout each of its choices names.
fn chosen<'a>(
    settings: &'a KeyboardSettings,
    installed: &'a [InstalledLayout],
) -> Result<[(&'a LayoutChoice, &'a InstalledLayout); 2], KeyboardError> {
    let [first, second] = settings.pair.as_ref().ok_or(KeyboardError::NoPair)?;
    let find = |choice: &'a LayoutChoice| {
        installed
            .iter()
            .find(|layout| layout.id == choice.id)
            .map(|layout| (choice, layout))
            .ok_or(KeyboardError::NotInstalled)
    };
    Ok([find(first)?, find(second)?])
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
    if !keymap::scan_codes().any(|known| known == key) {
        return Err(KeyboardError::UnknownKey);
    }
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
    /// Two different keyboards are chosen and installed.
    Ready,
    /// Fewer than two different keyboards are installed (S03).
    NeedTwo,
    /// A chosen layout isn't installed any more (S81).
    Missing,
}

/// Whether Miftah has two keyboards to convert between.
pub fn status(settings: &KeyboardSettings, installed: &[InstalledLayout]) -> Status {
    let installed_id = |id: &str| installed.iter().any(|layout| layout.id == id);
    match &settings.pair {
        Some([first, second]) if installed_id(&first.id) && installed_id(&second.id) => {
            Status::Ready
        }
        _ if distinct_keyboards(installed) < 2 => Status::NeedTwo,
        _ => Status::Missing,
    }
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
    KeyboardView {
        status: status(settings, &installed),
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
            layout_locale: locale.into(),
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

    /// The US keyboard installed under Arabic (Saudi Arabia): same keys as plain US.
    fn us_under_arabic() -> InstalledLayout {
        InstalledLayout {
            layout_locale: "en-US".into(),
            ..layout("00000409:0401", "ar-SA")
        }
    }

    #[test]
    fn s18_numbers_follow_the_keyboard_not_the_language_windows_lists_it_under() {
        let installed = [us_under_arabic(), arabic()];
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &installed);
        assert_eq!(
            locales(&settings, &installed),
            Ok(["en-US".to_owned(), "ar-EG".to_owned()])
        );
    }

    #[test]
    fn default_pair_never_pairs_a_keyboard_with_itself() {
        let pair = default_pair(&[us(), us_under_arabic(), arabic()]).expect("pair");
        assert_eq!(pair[1].id, arabic().id, "US under Arabic types like US");
        assert!(default_pair(&[us(), us_under_arabic()]).is_none());
    }

    #[test]
    fn s03_the_same_keyboard_under_two_languages_still_needs_a_second() {
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &[us(), us_under_arabic()]);
        assert_eq!(
            status(&settings, &[us(), us_under_arabic()]),
            Status::NeedTwo
        );
    }

    #[test]
    fn s05_choose_refuses_the_same_keyboard_under_another_language() {
        let installed = [us(), us_under_arabic(), arabic()];
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &installed);
        assert_eq!(
            choose(&mut settings, &installed, 1, &us_under_arabic().id),
            Err(KeyboardError::SameLayout)
        );
    }

    #[test]
    fn a_layout_whose_id_changed_is_found_again_with_its_edits() {
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &[us(), arabic()]);
        let detected = fake_detect(&arabic());
        edit_key(&mut settings, &detected, 1, 0x23, Layer::Shift, "آ").expect("edit");
        // Windows re-numbered the language (a temporary LCID): same keyboard, new id.
        let renumbered = layout("00000401:2000", "ar-EG");
        assert!(ensure_pair(&mut settings, &[us(), renumbered.clone()]));
        let pair = settings.pair.as_ref().expect("pair");
        assert_eq!(pair[1].id, renumbered.id);
        assert!(pair[1].overrides.is_edited(0x23, Layer::Shift));
        assert_eq!(status(&settings, &[us(), renumbered]), Status::Ready);
    }

    #[test]
    fn s81_removing_one_of_two_keyboards_needs_attention_at_startup() {
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &[us(), arabic()]);
        assert!(!needs_attention(&settings, &[us(), arabic()]));
        // Arabic removed: down to one keyboard, which is NeedTwo, not Missing.
        assert_eq!(status(&settings, &[us()]), Status::NeedTwo);
        assert!(needs_attention(&settings, &[us()]));
        // Someone who never had two keyboards isn't asked at every start.
        assert!(!needs_attention(&KeyboardSettings::default(), &[us()]));
    }

    #[test]
    fn switching_a_slot_to_the_same_keyboard_in_another_language_keeps_edits() {
        let installed = [us(), us_under_arabic(), arabic()];
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &installed);
        edit_key(
            &mut settings,
            &fake_detect(&us()),
            0,
            0x23,
            Layer::Normal,
            "x",
        )
        .expect("edit");
        choose(&mut settings, &installed, 0, &us_under_arabic().id).expect("choose");
        let pair = settings.pair.as_ref().expect("pair");
        assert_eq!(pair[0].id, us_under_arabic().id);
        assert!(pair[0].overrides.is_edited(0x23, Layer::Normal));
    }

    #[test]
    fn a_saved_pair_of_two_identical_keyboards_is_replaced() {
        let installed = [us(), us_under_arabic(), arabic()];
        let mut settings = KeyboardSettings {
            pair: Some([
                LayoutChoice::new(us().id),
                LayoutChoice::new(us_under_arabic().id),
            ]),
            reviewed: true,
        };
        assert!(ensure_pair(&mut settings, &installed));
        let pair = settings.pair.expect("pair");
        assert_eq!([&pair[0].id, &pair[1].id], [&us().id, &arabic().id]);
    }

    #[test]
    fn conversion_uses_the_users_key_edits() {
        let installed = [us(), arabic()];
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &installed);
        edit_key(
            &mut settings,
            &fake_detect(&arabic()),
            1,
            0x23,
            Layer::Normal,
            "آ",
        )
        .expect("edit");
        let keymaps = effective_keymaps(&settings, &installed, fake_detect).expect("keymaps");
        assert_eq!(keymaps[0][&0x23].normal, "h");
        assert_eq!(keymaps[1][&0x23].normal, "آ");
        assert_eq!(
            effective_keymaps(&settings, &[us()], fake_detect),
            Err(KeyboardError::NotInstalled)
        );
    }

    #[test]
    fn s10_the_keyboards_to_switch_to_follow_the_pair() {
        let installed = [
            InstalledLayout {
                hkl: 0x0409_0409,
                ..us()
            },
            InstalledLayout {
                hkl: 0x0401_0c01,
                ..arabic()
            },
        ];
        let mut settings = KeyboardSettings::default();
        assert_eq!(handles(&settings, &installed), Err(KeyboardError::NoPair));
        ensure_pair(&mut settings, &installed);
        assert_eq!(
            handles(&settings, &installed),
            Ok([0x0409_0409, 0x0401_0c01])
        );
        assert_eq!(
            handles(&settings, &installed[..1]),
            Err(KeyboardError::NotInstalled)
        );
    }

    #[test]
    fn only_real_keys_can_be_edited() {
        let mut settings = KeyboardSettings::default();
        ensure_pair(&mut settings, &[us(), arabic()]);
        assert_eq!(
            edit_key(&mut settings, &Keymap::new(), 0, 0x01, Layer::Normal, "x"),
            Err(KeyboardError::UnknownKey),
            "0x01 is Esc, not on the template"
        );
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
