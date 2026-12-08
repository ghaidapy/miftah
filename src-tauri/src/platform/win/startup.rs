//! Start with Windows (FR-12.1, S73): the value Windows' Run key holds for Miftah. The installer
//! adds it on the first install, so it's on by default; the General tab's switch reads and changes
//! it; the uninstaller removes it (ADR 0013). It isn't kept in `settings.json` as well, so the two
//! can never disagree.

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
};
use windows::core::HSTRING;

use super::registry_string;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The name the installer and uninstaller use too: the product name.
const VALUE: &str = "Miftah";

/// Whether Windows starts this copy of Miftah when you sign in.
pub fn starts_with_windows() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    registry_string(HKEY_CURRENT_USER, RUN_KEY, VALUE).is_some_and(|value| launches(&value, &exe))
}

/// Adds this copy to the Run key, or takes Miftah out of it. `false` if Windows refused.
pub fn set_start_with_windows(on: bool) -> bool {
    let (key, value) = (HSTRING::from(RUN_KEY), HSTRING::from(VALUE));
    if !on {
        // SAFETY: valid key path and value name.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &value) };
        return status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let command: Vec<u16> = format!("\"{}\"", exe.display())
        .encode_utf16()
        .chain([0])
        .collect();
    let Ok(size) = u32::try_from(command.len() * 2) else {
        return false;
    };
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
    status == ERROR_SUCCESS
}

/// Whether a Run value starts `exe`: the program it names, quoted or not, is that file. Windows
/// paths ignore case.
fn launches(value: &str, exe: &Path) -> bool {
    let value = value.trim();
    let program = match value.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap_or_default(),
        None => value,
    };
    let normalize = |path: &str| path.replace('/', "\\").to_lowercase();
    !program.is_empty() && normalize(program) == normalize(&exe.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::launches;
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
            r#""c:\users\ali\appdata\local\miftah\MIFTAH.EXE" "#,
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
}
