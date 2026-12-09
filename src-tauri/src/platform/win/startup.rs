//! Start with Windows (FR-12.1, S73), as Windows itself keeps it (ADR 0013). Two values decide it,
//! both named after the product: the command in the Run key, and the 12 bytes Task Manager's
//! Startup tab and Settings → Startup write under `StartupApproved\Run` to turn an app off without
//! removing it (its first byte odd). The installer asks on the first install, and a Yes adds the
//! Run value and clears that "off"; the General tab's switch reads both and changes them; the
//! uninstaller removes the Run value. Nothing is kept in `settings.json` as well, so Miftah can't
//! disagree with Windows.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::HSTRING;

use super::registry_string;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The name the installer and uninstaller use too: the product name.
const VALUE: &str = "Miftah";

/// Whether Windows starts this copy of Miftah when you sign in: the Run value names it, and it
/// isn't turned off in Task Manager or Settings.
pub fn starts_with_windows() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    registry_string(HKEY_CURRENT_USER, RUN_KEY, VALUE).is_some_and(|value| launches(&value, &exe))
        && approved(approval().as_deref())
}

/// Adds this copy to the Run key and clears an "off" Task Manager left, or takes Miftah out of the
/// Run key. `false` if Windows refused.
pub fn set_start_with_windows(on: bool) -> bool {
    if !on {
        return delete(RUN_KEY);
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    // Quoted, as the installer writes it: paths can hold spaces but never a quote.
    let command: Vec<u16> = [u16::from(b'"')]
        .into_iter()
        .chain(exe.as_os_str().encode_wide())
        .chain([u16::from(b'"'), 0])
        .collect();
    let Ok(size) = u32::try_from(command.len() * 2) else {
        return false;
    };
    let (key, value) = (HSTRING::from(RUN_KEY), HSTRING::from(VALUE));
    // SAFETY: `command` is a null-terminated UTF-16 string of `size` bytes.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &key,
            &value,
            REG_SZ.0,
            Some(command.as_ptr().cast::<c_void>()),
            size,
        )
    };
    status == ERROR_SUCCESS && delete(APPROVED_KEY)
}

/// Removes Miftah's value under `key`; already gone counts as done.
fn delete(key: &str) -> bool {
    let (key, value) = (HSTRING::from(key), HSTRING::from(VALUE));
    // SAFETY: valid key path and value name.
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &value) };
    status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
}

/// The bytes Task Manager or Settings wrote for Miftah, if any.
fn approval() -> Option<Vec<u8>> {
    let (key, value) = (HSTRING::from(APPROVED_KEY), HSTRING::from(VALUE));
    let mut size = 0u32;
    // SAFETY: first call with no buffer only reports the size in bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &value,
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut bytes = vec![0u8; size as usize];
    // SAFETY: `bytes` holds `size` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &value,
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast::<c_void>()),
            Some(&raw mut size),
        )
    };
    (status == ERROR_SUCCESS).then(|| {
        bytes.truncate(size as usize);
        bytes
    })
}

/// Whether Task Manager or Settings left the app on: no value, or a first byte that's even (2 is
/// on, 3 is off, as Windows writes them).
fn approved(bytes: Option<&[u8]>) -> bool {
    bytes
        .and_then(<[u8]>::first)
        .is_none_or(|first| first % 2 == 0)
}

/// Whether a Run value starts `exe`: the program it names, quoted or not, is that file. Windows
/// paths ignore case, and the same file can be named in short form (`PROGRA~1`) or long. A
/// network path isn't looked up: an unreachable share could hold the window until it times out.
fn launches(value: &str, exe: &Path) -> bool {
    let program = program(value);
    let normalize = |path: &str| path.replace('/', "\\").to_lowercase();
    !program.is_empty()
        && (normalize(program) == normalize(&exe.to_string_lossy())
            || !program.starts_with(r"\\")
                && std::fs::canonicalize(program)
                    .ok()
                    .zip(std::fs::canonicalize(exe).ok())
                    .is_some_and(|(named, running)| named == running))
}

/// The program a Run value names: the quoted path, or the whole value without quotes.
fn program(value: &str) -> &str {
    let value = value.trim();
    match value.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap_or_default(),
        None => value,
    }
}

#[cfg(test)]
mod tests {
    use super::{approved, launches};
    use std::path::Path;

    #[test]
    fn s73_the_run_value_is_this_copys_only_when_it_names_its_exe() {
        let exe = Path::new(r"C:\Users\Ali\AppData\Local\Miftah\miftah.exe");
        // As the installer and the switch write it, and with the case or slashes changed.
        assert!(launches(
            r#""C:\Users\Ali\AppData\Local\Miftah\miftah.exe""#,
            exe
        ));
        assert!(launches(
            r#""c:\users\ali\appdata\local\miftah\MIFTAH.EXE" --flag"#,
            exe
        ));
        assert!(launches(
            "C:/Users/Ali/AppData/Local/Miftah/miftah.exe",
            exe
        ));
        // Another copy (a test build somewhere else), or nothing.
        assert!(!launches(r#""C:\Temp\tryout\miftah.exe""#, exe));
        assert!(!launches("", exe));
        assert!(!launches(r#""""#, exe));
    }

    #[test]
    fn s73_an_app_turned_off_in_task_manager_is_off() {
        // Nothing written: on. Windows writes 2 for on and 3 for off, then a timestamp.
        assert!(approved(None));
        assert!(approved(Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(!approved(Some(&[3, 0, 0, 0, 0x5a, 0x1c, 0, 0, 0, 0, 0, 0])));
        assert!(!approved(Some(&[7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(approved(Some(&[])));
    }
}
