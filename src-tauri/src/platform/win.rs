//! Windows keyboard layouts: which are installed, what they're called, and what each physical key
//! types in them (FR-2). Nothing here changes any keyboard state.

use std::ffi::c_void;

use miftah_core::keymap::{KeyOutput, Keymap, ScanCode};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Globalization::LCIDToLocaleName;
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayoutList, HKL, MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW, ToUnicodeEx, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use super::InstalledLayout;

mod delayed;
pub mod desktop;
mod hook;
mod startup;

pub use delayed::{current_thread, wait_for_press, wake};
pub use desktop::paste_app_in_front;
pub use hook::{HookHandle, start_hook};
pub use startup::{set_start_with_windows, starts_with_windows};

const LAYOUTS_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";
/// `ToUnicodeEx` flag: don't change the keyboard state, so dead keys typed elsewhere aren't
/// disturbed (Windows 10 1607 and later).
const KEEP_KEYBOARD_STATE: u32 = 0x4;

/// The keyboard layouts installed for the current user, in Windows' order.
pub fn installed_layouts() -> Vec<InstalledLayout> {
    // SAFETY: called with no buffer, GetKeyboardLayoutList only returns the count.
    let count = unsafe { GetKeyboardLayoutList(None) };
    let mut handles = vec![HKL::default(); usize::try_from(count).unwrap_or_default()];
    // SAFETY: the buffer has room for `count` handles.
    let filled = unsafe { GetKeyboardLayoutList(Some(&mut handles)) };
    handles.truncate(usize::try_from(filled).unwrap_or_default());
    handles.into_iter().filter_map(describe).collect()
}

fn describe(hkl: HKL) -> Option<InstalledLayout> {
    // An HKL packs the language in its low word and the layout ("device") in its high word.
    let raw = hkl.0 as usize;
    let lang_id = u16::try_from(raw & 0xFFFF).ok()?;
    let device = u16::try_from((raw >> 16) & 0xFFFF).ok()?;
    let klid = klid_for(device)?;
    let name = registry_string(
        HKEY_LOCAL_MACHINE,
        &format!(r"{LAYOUTS_KEY}\{klid}"),
        "Layout Text",
    )
    .unwrap_or_else(|| klid.clone());
    // A layout id ends with the language the layout is made for (00000401: Arabic).
    let layout_lang = u32::from_str_radix(&klid, 16)
        .ok()
        .and_then(|id| u16::try_from(id & 0xFFFF).ok())
        .unwrap_or(lang_id);
    Some(InstalledLayout {
        id: format!("{klid}:{lang_id:04x}"),
        name,
        locale: locale_name(lang_id),
        layout_locale: locale_name(layout_lang),
        hkl: raw.cast_signed(),
    })
}

/// The registry id of a layout. Variant layouts (high nibble F) are looked up by their
/// "Layout Id"; input method editors (high nibble E) aren't keyboard layouts and are skipped.
fn klid_for(device: u16) -> Option<String> {
    match device & 0xF000 {
        0xE000 => None,
        0xF000 => klid_by_layout_id(device & 0x0FFF),
        _ => Some(format!("{device:08X}")),
    }
}

fn klid_by_layout_id(layout_id: u16) -> Option<String> {
    let wanted = format!("{layout_id:04x}");
    let mut key = HKEY::default();
    // SAFETY: valid key path and out-pointer; the key is closed below.
    if unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(LAYOUTS_KEY),
            None,
            KEY_READ,
            &raw mut key,
        )
    } != ERROR_SUCCESS
    {
        return None;
    }
    let mut found = None;
    for index in 0.. {
        // KLIDs are 8 characters; 16 leaves room for anything unexpected.
        let mut name = [0u16; 16];
        let mut length = 16u32;
        // SAFETY: `name` and `length` describe a valid buffer.
        let status = unsafe {
            RegEnumKeyExW(
                key,
                index,
                Some(windows::core::PWSTR(name.as_mut_ptr())),
                &raw mut length,
                None,
                None,
                None,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let klid = String::from_utf16_lossy(&name[..length as usize]);
        let id = registry_string(
            HKEY_LOCAL_MACHINE,
            &format!(r"{LAYOUTS_KEY}\{klid}"),
            "Layout Id",
        );
        if id.is_some_and(|id| id.eq_ignore_ascii_case(&wanted)) {
            found = Some(klid);
            break;
        }
    }
    // SAFETY: `key` was opened above.
    unsafe {
        let _ = RegCloseKey(key);
    }
    found
}

/// A string value under `root`, if it's there.
fn registry_string(root: HKEY, path: &str, value: &str) -> Option<String> {
    let (path, value) = (HSTRING::from(path), HSTRING::from(value));
    let mut size = 0u32;
    // SAFETY: first call with no buffer only reports the size in bytes.
    let status = unsafe {
        RegGetValueW(
            root,
            &path,
            &value,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: `buffer` holds `size` bytes.
    let status = unsafe {
        RegGetValueW(
            root,
            &path,
            &value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let text = String::from_utf16_lossy(&buffer);
    Some(text.trim_end_matches('\0').to_owned())
}

fn locale_name(lang_id: u16) -> String {
    let mut buffer = [0u16; 86]; // LOCALE_NAME_MAX_LENGTH
    // SAFETY: valid buffer; returns the length including the terminating null, or 0.
    let length = unsafe { LCIDToLocaleName(u32::from(lang_id), Some(&mut buffer), 0) };
    let length = usize::try_from(length)
        .unwrap_or_default()
        .saturating_sub(1);
    String::from_utf16_lossy(&buffer[..length])
}

/// What every given physical key types in a layout, without and with Shift.
pub fn detect_keymap(hkl: isize, keys: impl Iterator<Item = ScanCode>) -> Keymap {
    let hkl = HKL(hkl as *mut c_void);
    keys.map(|key| {
        let output = KeyOutput {
            normal: type_key(hkl, key, false),
            shift: type_key(hkl, key, true),
        };
        (key, output)
    })
    .collect()
}

fn type_key(hkl: HKL, scan_code: ScanCode, shift: bool) -> String {
    // SAFETY: plain value conversion.
    let virtual_key =
        unsafe { MapVirtualKeyExW(u32::from(scan_code), MAPVK_VSC_TO_VK_EX, Some(hkl)) };
    if virtual_key == 0 {
        return String::new();
    }
    let mut state = [0u8; 256];
    if shift {
        state[usize::from(VK_SHIFT.0)] = 0x80;
    }
    let mut buffer = [0u16; 8];
    // SAFETY: valid state and output buffers; KEEP_KEYBOARD_STATE leaves Windows' state alone.
    let written = unsafe {
        ToUnicodeEx(
            virtual_key,
            u32::from(scan_code),
            &state,
            &mut buffer,
            KEEP_KEYBOARD_STATE,
            Some(hkl),
        )
    };
    // A negative result is a dead key (an accent key, as on US-International). Windows still
    // writes its standalone character first: what typing it then Space produces.
    let length = match usize::try_from(written) {
        Ok(length) => length.min(buffer.len()),
        Err(_) => usize::from(buffer[0] != 0),
    };
    let text = String::from_utf16_lossy(&buffer[..length]);
    if text.chars().any(char::is_control) {
        String::new()
    } else {
        text
    }
}

/// Opens Windows Settings → Time & language → Language & region (S03).
pub fn open_language_settings() {
    // SAFETY: constant, null-terminated strings.
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:regionlanguage"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(klid: &str) -> Option<InstalledLayout> {
        installed_layouts()
            .into_iter()
            .find(|layout| layout.id.starts_with(klid))
    }

    #[test]
    fn s02_detects_us_keys_when_installed() {
        let Some(us) = layout("00000409") else {
            eprintln!("US layout not installed; skipped");
            return;
        };
        let keymap = detect_keymap(us.hkl, [0x10, 0x23, 0x27].into_iter());
        assert_eq!(keymap[&0x10].normal, "q");
        assert_eq!(keymap[&0x10].shift, "Q");
        assert_eq!(keymap[&0x23].normal, "h");
        assert_eq!(keymap[&0x27].normal, ";");
        assert_eq!(us.name, "US");
        assert_eq!(us.layout_locale, "en-US", "whatever it's listed under");
    }

    #[test]
    fn s02_detects_arabic_101_keys_when_installed() {
        let Some(arabic) = layout("00000401") else {
            eprintln!("Arabic (101) layout not installed; skipped");
            return;
        };
        let keymap = detect_keymap(arabic.hkl, [0x23, 0x30, 0x27].into_iter());
        assert_eq!(keymap[&0x23].normal, "ا");
        assert_eq!(keymap[&0x23].shift, "أ");
        assert_eq!(keymap[&0x30].normal, "لا", "B types two characters");
        assert_eq!(keymap[&0x27].normal, "ك");
        assert_eq!(arabic.primary_language(), "ar");
        assert!(
            arabic.layout_locale.starts_with("ar-"),
            "{}",
            arabic.layout_locale
        );
    }
}
