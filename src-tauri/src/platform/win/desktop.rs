//! The desktop behind manual conversion (FR-5.1, ADR 0003): which app is in front and its rights,
//! what's selected in it (UI Automation), the clipboard, and typed or pasted input. Used from one
//! worker thread, which [`WinDesktop::new`] initialises for COM.

use std::cell::Cell;
use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    DeleteEnhMetaFile, GetEnhMetaFileBits, HENHMETAFILE, SetEnhMetaFileBits,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DSPBITMAP, CF_DSPENHMETAFILE, CF_DSPMETAFILEPICT, CF_ENHMETAFILE, CF_GDIOBJLAST,
    CF_METAFILEPICT, CF_OWNERDISPLAY, CF_PALETTE, CF_PRIVATEFIRST, CF_UNICODETEXT,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationValuePattern, UIA_EditControlTypeId, UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
    VK_C, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SPACE, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
};
use windows::core::{Interface, PWSTR, w};

use crate::manual::{Desktop, MODIFIER_WAIT, Selection};

/// Keys that must be up before anything is sent: with a modifier down the app would see
/// Ctrl+Alt+letters, and the shortcut's own key (Space) would repeat over the selection.
const KEYS: [VIRTUAL_KEY; 6] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_SPACE];
/// How long the app gets to copy the selection after Ctrl+C (ADR 0003).
const COPY_WAIT: Duration = Duration::from_millis(300);
/// How long the app gets to read pasted text before the clipboard is put back.
const PASTE_SETTLE: Duration = Duration::from_millis(300);
/// How long to keep trying to open the clipboard, which another program can hold for a moment.
/// Putting it back tries longer: right after a paste the app, or Windows' clipboard history,
/// is likely to be reading it.
const OPEN_WAIT: Duration = Duration::from_millis(100);
const RESTORE_OPEN_WAIT: Duration = Duration::from_secs(1);
const STEP: Duration = Duration::from_millis(10);
/// UI Automation calls into a hung app give up after this, instead of Windows' default seconds.
const UIA_TIMEOUT_MS: u32 = 1000;
/// Clipboard formats holding GDI objects or app-owned handles rather than memory: they can't be
/// copied and put back. Windows re-creates bitmaps and old-style metafiles from the
/// device-independent bitmap and the enhanced metafile, which are kept.
const HANDLE_FORMATS: [u16; 7] = [
    CF_BITMAP.0,
    CF_METAFILEPICT.0,
    CF_PALETTE.0,
    CF_OWNERDISPLAY.0,
    CF_DSPBITMAP.0,
    CF_DSPMETAFILEPICT.0,
    CF_DSPENHMETAFILE.0,
];

/// The terminals listed in `data/terminal-windows.json`: by window class, and by program (its
/// lower-case file name) for terminals whose window class other apps share.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TerminalWindows {
    window_classes: HashSet<String>,
    #[serde(default)]
    process_names: HashSet<String>,
}

/// The built-in terminal list. A broken file would leave the list empty, which a test guards.
fn terminal_windows() -> TerminalWindows {
    serde_json::from_str(include_str!("../../../../data/terminal-windows.json")).unwrap_or_default()
}

/// One saved clipboard format.
enum Data {
    Memory(Vec<u8>),
    /// An enhanced metafile (Office's vector pictures), kept as its bits.
    EnhancedMetafile(Vec<u8>),
}

/// The clipboard's contents: each format Miftah can put back, and its data.
pub struct SavedClipboard(Vec<(u32, Data)>);

pub struct WinDesktop {
    automation: Option<IUIAutomation>,
    terminals: TerminalWindows,
    /// Whether Miftah changed the clipboard since saving it, and its sequence number after that
    /// change: it's put back only if still unchanged since, so a newer copy is never overwritten.
    changed: Cell<bool>,
    own_sequence: Cell<u32>,
}

impl WinDesktop {
    /// Prepares UI Automation on the calling thread, initialising COM for it. Without UI
    /// Automation every selection is read through the clipboard.
    pub fn new() -> Self {
        // SAFETY: initialises COM for this worker thread only, before any COM call on it.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // SAFETY: creates the in-process UI Automation client; failure is handled as `None`.
        let automation: Option<IUIAutomation> =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.ok();
        if let Some(automation) = automation
            .as_ref()
            .and_then(|automation| automation.cast::<IUIAutomation2>().ok())
        {
            // SAFETY: plain setters on a valid interface.
            unsafe {
                let _ = automation.SetConnectionTimeout(UIA_TIMEOUT_MS);
                let _ = automation.SetTransactionTimeout(UIA_TIMEOUT_MS);
            }
        }
        Self {
            automation,
            terminals: terminal_windows(),
            changed: Cell::new(false),
            own_sequence: Cell::new(0),
        }
    }

    /// Marks the clipboard as changed by Miftah, now: it's put back only if it stays like this.
    fn mark_changed(&self) {
        self.changed.set(true);
        self.own_sequence.set(sequence());
    }
}

impl Desktop for WinDesktop {
    type Saved = SavedClipboard;

    fn wait_for_keys(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        loop {
            if !KEYS.into_iter().any(is_down) {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            thread::sleep(STEP);
        }
    }

    fn target_is_elevated(&self) -> bool {
        let mut process_id = 0u32;
        // SAFETY: plain queries; without a foreground window the process id stays 0.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&raw mut process_id)) };
        if process_id == 0 {
            return false;
        }
        // SAFETY: the pseudo-handle of this process needs no closing.
        let Some(own) = integrity(unsafe { GetCurrentProcess() }) else {
            return false;
        };
        // SAFETY: limited query rights, granted even for elevated processes; closed below.
        let Ok(process) =
            (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) })
        else {
            return true;
        };
        let target = integrity(process);
        // SAFETY: opened above.
        unsafe {
            let _ = CloseHandle(process);
        }
        // A token Miftah may not read belongs to a process with higher rights.
        target.is_none_or(|level| level > own)
    }

    fn target_is_terminal(&self) -> bool {
        // SAFETY: plain query.
        let window = unsafe { GetForegroundWindow() };
        let mut name = [0u16; 256];
        // SAFETY: the buffer's length is passed with it; a null window gives 0 characters.
        let length = unsafe { GetClassNameW(window, &mut name) };
        let length = usize::try_from(length).unwrap_or_default().min(name.len());
        if self
            .terminals
            .window_classes
            .contains(&String::from_utf16_lossy(&name[..length]))
        {
            return true;
        }
        !self.terminals.process_names.is_empty()
            && program_name(window)
                .is_some_and(|program| self.terminals.process_names.contains(&program))
    }

    fn read_selection(&self) -> Selection {
        let Some(automation) = &self.automation else {
            return Selection::Unknown;
        };
        // SAFETY: COM calls on this thread's apartment; every result is checked.
        unsafe {
            let Ok(element) = automation.GetFocusedElement() else {
                return Selection::Unreadable;
            };
            // An unsupported pattern comes back as a null interface, which `windows` reports as
            // an empty error (code 0). Any other error is a failure, such as a hung app: then
            // nothing is tried, as Ctrl+C would land late and overwrite the clipboard.
            let pattern =
                match element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
                    Ok(pattern) => pattern,
                    Err(error) if error.code().is_ok() => return Selection::Unknown,
                    Err(_) => return Selection::Unreadable,
                };
            let Ok(ranges) = pattern.GetSelection() else {
                return Selection::Unreadable;
            };
            let mut text = String::new();
            for index in 0..ranges.Length().unwrap_or(0) {
                if let Ok(part) = ranges.GetElement(index).and_then(|range| range.GetText(-1)) {
                    text.push_str(&part.to_string());
                }
            }
            if text.is_empty() {
                return Selection::Empty;
            }
            Selection::Text {
                text,
                editable: is_editable(&element),
            }
        }
    }

    fn save_clipboard(&self) -> Option<SavedClipboard> {
        let _open = ClipboardOpen::within(OPEN_WAIT)?;
        let mut formats = Vec::new();
        let mut format = 0;
        loop {
            // SAFETY: the clipboard is open; 0 ends the list.
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            if let Some(data) = read_format(format) {
                formats.push((format, data));
            }
        }
        self.changed.set(false);
        self.own_sequence.set(sequence());
        Some(SavedClipboard(formats))
    }

    fn copy_selection(&self) -> Option<String> {
        let before = sequence();
        if !self.send_shortcut(VK_C) {
            return None;
        }
        let deadline = Instant::now() + COPY_WAIT;
        let mut seen = before;
        loop {
            thread::sleep(STEP);
            let now = sequence();
            // Copied, and no further formats arrived in the last step.
            if now != before && now == seen {
                break;
            }
            if Instant::now() >= deadline {
                if now == before {
                    return None;
                }
                break;
            }
            seen = now;
        }
        let text = read_text();
        self.mark_changed();
        text
    }

    fn type_text(&self, text: &str) -> bool {
        let inputs: Vec<INPUT> = text
            .encode_utf16()
            .flat_map(|unit| [unicode_key(unit, false), unicode_key(unit, true)])
            .collect();
        self.wait_for_keys(MODIFIER_WAIT) && send(&inputs)
    }

    fn paste_text(&self, text: &str) -> bool {
        let written = {
            let Some(_open) = ClipboardOpen::within(OPEN_WAIT) else {
                return false;
            };
            // SAFETY: the clipboard is open.
            unsafe {
                let _ = EmptyClipboard();
            }
            let bytes: Vec<u8> = text
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            let written = set_memory(u32::from(CF_UNICODETEXT.0), &bytes);
            keep_out_of_history();
            written
        };
        // Emptied, so changed even if the write failed: the user's contents must go back.
        self.mark_changed();
        if !written || !self.send_shortcut(VK_V) {
            return false;
        }
        // The app reads the clipboard after it handles Ctrl+V: let it, before the user's
        // contents go back.
        thread::sleep(PASTE_SETTLE);
        true
    }

    /// Must not panic: it also runs while unwinding from a panic, where a second panic would end
    /// Miftah.
    fn restore_clipboard(&self, saved: SavedClipboard) {
        if !self.changed.get() || sequence() != self.own_sequence.get() {
            return;
        }
        let Some(_open) = ClipboardOpen::within(RESTORE_OPEN_WAIT) else {
            return;
        };
        // SAFETY: the clipboard is open.
        unsafe {
            let _ = EmptyClipboard();
        }
        for (format, data) in &saved.0 {
            match data {
                Data::Memory(bytes) => {
                    set_memory(*format, bytes);
                }
                Data::EnhancedMetafile(bits) => set_enhanced_metafile(bits),
            }
        }
        // The original is already in clipboard history; putting it back mustn't add it again.
        keep_out_of_history();
    }
}

impl WinDesktop {
    /// Ctrl plus a letter key, pressed and released, once no key is down any more.
    fn send_shortcut(&self, letter: VIRTUAL_KEY) -> bool {
        let key = |key: VIRTUAL_KEY, up: bool| {
            // SAFETY: plain conversion.
            let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) };
            let flags = if up {
                KEYEVENTF_KEYUP
            } else {
                KEYBD_EVENT_FLAGS(0)
            };
            keyboard_input(key, u16::try_from(scan).unwrap_or(0), flags)
        };
        // Checked again here: the user may press a key while the app copies, and Ctrl+Shift+V
        // means something else in many apps.
        self.wait_for_keys(MODIFIER_WAIT)
            && send(&[
                key(VK_CONTROL, false),
                key(letter, false),
                key(letter, true),
                key(VK_CONTROL, true),
            ])
    }
}

/// The lower-case file name of the program that owns a window, such as `alacritty.exe`.
fn program_name(window: HWND) -> Option<String> {
    let mut process_id = 0u32;
    // SAFETY: plain query; without a window the process id stays 0.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process_id)) };
    if process_id == 0 {
        return None;
    }
    // SAFETY: limited query rights; closed below.
    let process =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
    let mut path = [0u16; 1024];
    let mut length = u32::try_from(path.len()).unwrap_or(u32::MAX);
    // SAFETY: the buffer and its length in characters go together; Windows updates the length.
    let queried = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
    };
    // SAFETY: opened above.
    unsafe {
        let _ = CloseHandle(process);
    }
    queried.ok()?;
    let length = usize::try_from(length).ok()?.min(path.len());
    let path = String::from_utf16_lossy(&path[..length]);
    Some(path.rsplit(['\\', '/']).next()?.to_lowercase())
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: plain query. The high bit (a negative value) means the key is down now.
    let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
    state < 0
}

/// A process's integrity level (its token's mandatory label), or `None` if its token can't be
/// read.
fn integrity(process: HANDLE) -> Option<u32> {
    let mut token = HANDLE::default();
    // SAFETY: valid out-pointer; the token is closed below.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }.ok()?;
    let level = token_integrity(token);
    // SAFETY: opened above.
    unsafe {
        let _ = CloseHandle(token);
    }
    level
}

fn token_integrity(token: HANDLE) -> Option<u32> {
    let mut length = 0u32;
    // SAFETY: with no buffer the call only reports the size it needs.
    let _ = unsafe { GetTokenInformation(token, TokenIntegrityLevel, None, 0, &raw mut length) };
    if length == 0 {
        return None;
    }
    // u64s keep the buffer aligned for the label's pointer.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer holds `length` bytes.
    unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &raw mut length,
        )
    }
    .ok()?;
    // SAFETY: Windows wrote a TOKEN_MANDATORY_LABEL at the start of the aligned buffer, and its SID
    // points into the same buffer, which outlives these reads.
    unsafe {
        let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let sid = label.Label.Sid;
        let count = *GetSidSubAuthorityCount(sid);
        Some(*GetSidSubAuthority(sid, u32::from(count.checked_sub(1)?)))
    }
}

/// Whether Miftah may type into an element: one with an editable value, or an edit box.
fn is_editable(element: &IUIAutomationElement) -> bool {
    // SAFETY: COM calls on this thread's apartment; every result is checked.
    unsafe {
        if let Ok(value) =
            element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        {
            return value
                .CurrentIsReadOnly()
                .is_ok_and(|read_only| !read_only.as_bool());
        }
        element
            .CurrentControlType()
            .is_ok_and(|kind| kind == UIA_EditControlTypeId)
    }
}

/// Holds the clipboard open; closes it when dropped, also while unwinding.
struct ClipboardOpen;

impl ClipboardOpen {
    /// Opens the clipboard, retrying while another program holds it, for up to `wait`.
    fn within(wait: Duration) -> Option<Self> {
        let deadline = Instant::now() + wait;
        loop {
            // SAFETY: no owner window; closed by `Drop`.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Self);
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(STEP);
        }
    }
}

impl Drop for ClipboardOpen {
    fn drop(&mut self) {
        // SAFETY: opened by `within`.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn sequence() -> u32 {
    // SAFETY: plain query.
    unsafe { GetClipboardSequenceNumber() }
}

/// A clipboard format's data, if it's one Miftah can put back. The clipboard must be open.
fn read_format(format: u32) -> Option<Data> {
    let private_or_gdi = u32::from(CF_PRIVATEFIRST.0)..=u32::from(CF_GDIOBJLAST.0);
    if HANDLE_FORMATS
        .iter()
        .any(|&handle| u32::from(handle) == format)
        || private_or_gdi.contains(&format)
    {
        return None;
    }
    // SAFETY: the clipboard is open; its handle is only read, never kept or freed.
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    if format == u32::from(CF_ENHMETAFILE.0) {
        let metafile = HENHMETAFILE(handle.0);
        // SAFETY: the first call reports the size; the second fills a buffer of that size.
        unsafe {
            let size = GetEnhMetaFileBits(metafile, None);
            if size == 0 {
                return None;
            }
            let mut bits = vec![0u8; usize::try_from(size).ok()?];
            GetEnhMetaFileBits(metafile, Some(&mut bits));
            return Some(Data::EnhancedMetafile(bits));
        }
    }
    read_global(HGLOBAL(handle.0)).map(Data::Memory)
}

/// Copies a clipboard memory block.
fn read_global(memory: HGLOBAL) -> Option<Vec<u8>> {
    // SAFETY: `memory` is a clipboard handle, valid while the clipboard is open; it's locked
    // only while its bytes are copied.
    unsafe {
        let size = GlobalSize(memory);
        let start = GlobalLock(memory);
        if start.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(start.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

/// The clipboard's text, up to its terminating NUL.
fn read_text() -> Option<String> {
    let _open = ClipboardOpen::within(OPEN_WAIT)?;
    // SAFETY: the clipboard is open.
    let handle = unsafe { GetClipboardData(u32::from(CF_UNICODETEXT.0)) }.ok()?;
    let bytes = read_global(HGLOBAL(handle.0))?;
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// Puts one memory format on the open clipboard, which then owns the memory.
fn set_memory(format: u32, bytes: &[u8]) -> bool {
    // SAFETY: the memory is allocated, filled and handed to the clipboard, or freed on failure.
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else {
            return false;
        };
        let start = GlobalLock(memory);
        if start.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), start.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(memory);
        if SetClipboardData(format, Some(HANDLE(memory.0))).is_err() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        true
    }
}

/// Puts an enhanced metafile back on the open clipboard, which then owns it.
fn set_enhanced_metafile(bits: &[u8]) {
    // SAFETY: the metafile is created from its bits and handed to the clipboard, or deleted.
    unsafe {
        let metafile = SetEnhMetaFileBits(bits);
        if metafile.is_invalid() {
            return;
        }
        if SetClipboardData(u32::from(CF_ENHMETAFILE.0), Some(HANDLE(metafile.0))).is_err() {
            let _ = DeleteEnhMetaFile(Some(metafile));
        }
    }
}

/// Marks what's on the open clipboard as not for Windows' clipboard history or cloud clipboard.
fn keep_out_of_history() {
    for name in [
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
    ] {
        // SAFETY: a constant, null-terminated name.
        let format = unsafe { RegisterClipboardFormatW(name) };
        if format != 0 {
            set_memory(format, &0u32.to_le_bytes());
        }
    }
}

fn keyboard_input(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode_key(unit: u16, up: bool) -> INPUT {
    let flags = if up {
        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
    } else {
        KEYEVENTF_UNICODE
    };
    keyboard_input(VIRTUAL_KEY(0), unit, flags)
}

/// Sends input in one batch, so nothing the user types can land in between.
fn send(inputs: &[INPUT]) -> bool {
    let size = i32::try_from(size_of::<INPUT>()).unwrap_or(i32::MAX);
    // SAFETY: `inputs` is a valid slice of INPUT structures of the given size.
    let sent = unsafe { SendInput(inputs, size) };
    usize::try_from(sent).is_ok_and(|sent| sent == inputs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s29_the_terminal_list_loads_and_names_the_usual_terminals() {
        let terminals = terminal_windows();
        for class in [
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "ConsoleWindowClass",
            "mintty",
            "PuTTY",
        ] {
            assert!(terminals.window_classes.contains(class), "{class}");
        }
        assert!(terminals.process_names.contains("alacritty.exe"));
        assert!(
            terminals
                .process_names
                .iter()
                .all(|name| *name == name.to_lowercase()),
            "program names are compared in lower case"
        );
    }
}
