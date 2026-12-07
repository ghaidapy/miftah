//! The desktop behind manual conversion (FR-5.1, ADR 0003): which app is in front and its rights,
//! what's selected in it (UI Automation), the clipboard, and the paste. Used from one
//! worker thread, which [`WinDesktop::new`] initialises for COM.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, WPARAM};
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
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardOwner,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DSPBITMAP, CF_DSPENHMETAFILE, CF_DSPMETAFILEPICT, CF_ENHMETAFILE, CF_GDIOBJLAST,
    CF_METAFILEPICT, CF_OWNERDISPLAY, CF_PALETTE, CF_PRIVATEFIRST, CF_UNICODETEXT,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentProcess, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationTextPattern,
    TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start, TextUnit_Character,
    UIA_TextPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, HKL, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MAPVK_VSC_TO_VK_EX,
    MapVirtualKeyExW, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_BACK, VK_C, VK_CAPITAL,
    VK_CONTROL, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SPACE, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUI_INMENUMODE, GUITHREADINFO, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo,
    GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR, w};

use super::delayed::{self, Owner};
use crate::auto::{Modifiers, Pasted, Screen};
use crate::manual::{Desktop, MODIFIER_WAIT, Selection};
use miftah_core::auto::Key;
use miftah_core::keymap::Layer;

/// How long the app gets to copy the selection after Ctrl+C (ADR 0003).
const COPY_WAIT: Duration = Duration::from_millis(300);
/// How long the app in front gets to take the pasted text. One that never does (nothing editable
/// there) gets the clipboard back after this.
const PASTE_TIMEOUT: Duration = Duration::from_secs(2);
/// Even once the app read the text, it gets this long after Ctrl+V before the clipboard goes back:
/// an app may read the clipboard (to show or collect it) before it handles the paste.
const PASTE_MINIMUM: Duration = Duration::from_millis(300);
/// Without the clipboard window, the fixed time the app gets to read the paste.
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

/// Apps that drop keystrokes a program sends (ADR 0008), by the class of their edit control, from
/// `data/paste-apps.json`. Auto mode pastes its fixes there instead of replaying the keys.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PasteApps {
    window_classes: HashSet<String>,
}

/// Read once: the keyboard hook asks on every fix.
fn paste_apps() -> &'static PasteApps {
    static APPS: OnceLock<PasteApps> = OnceLock::new();
    APPS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../data/paste-apps.json")).unwrap_or_default()
    })
}

/// Whether the window with the keyboard focus belongs to an app on the paste list.
pub fn paste_app_in_front() -> bool {
    let Some(window) = focus_window() else {
        return false;
    };
    let mut name = [0u16; 256];
    // SAFETY: the buffer's length is passed with it.
    let length = unsafe { GetClassNameW(window, &mut name) };
    let length = usize::try_from(length).unwrap_or_default().min(name.len());
    paste_apps()
        .window_classes
        .contains(&String::from_utf16_lossy(&name[..length]))
}

/// The window in front and the window with the keyboard focus, as plain numbers.
pub fn front_windows() -> (isize, isize) {
    // SAFETY: plain query.
    let front = unsafe { GetForegroundWindow() };
    let focus = focus_window().unwrap_or(front);
    (front.0 as isize, focus.0 as isize)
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
    /// The window that owns the clipboard while a paste is on it (delayed rendering).
    owner: Option<Owner>,
    /// Whether Miftah changed the clipboard since saving it; its sequence number after that
    /// change; and the text it left there (its paste, or the app's copy). The clipboard is put
    /// back only while it still holds that: unchanged since, or the same text set again (some
    /// apps and clipboard tools re-set what they read). A newer copy is never overwritten.
    changed: Cell<bool>,
    own_sequence: Cell<u32>,
    own_text: RefCell<Option<String>>,
    /// The clipboard's contents, kept while Auto mode pastes a fix (S48).
    kept: RefCell<Option<SavedClipboard>>,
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
            owner: Owner::new(),
            changed: Cell::new(false),
            own_sequence: Cell::new(0),
            own_text: RefCell::new(None),
            kept: RefCell::new(None),
        }
    }

    /// Marks the clipboard as changed by Miftah, now, holding `text`: it's put back only while it
    /// still holds that.
    fn mark_changed(&self, text: Option<String>) {
        self.changed.set(true);
        self.own_sequence.set(sequence());
        self.own_text.replace(text);
    }
}

impl Desktop for WinDesktop {
    type Saved = SavedClipboard;

    fn wait_for_keys(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        loop {
            if !any_key_down() {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            delayed::pump_for(STEP);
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
            Selection::Text(text)
        }
    }

    fn save_clipboard(&self) -> Option<SavedClipboard> {
        let _open = ClipboardOpen::within(OPEN_WAIT, None)?;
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
        self.own_text.replace(None);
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
            delayed::pump_for(STEP);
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
        let (text, line) = match ClipboardOpen::within(OPEN_WAIT, None) {
            Some(_open) => (open_clipboard_text(), copied_a_line()),
            None => (None, false),
        };
        self.mark_changed(text.clone());
        // With nothing selected, VS Code and Visual Studio copy the whole line: nothing was
        // selected to convert (S20).
        if line {
            return None;
        }
        text
    }

    fn paste_text(&self, text: &str, switch_to: Option<isize>) -> bool {
        self.paste_with(text, switch_to, || self.send_shortcut(VK_V))
    }

    /// Must not panic: it also runs while unwinding from a panic, where a second panic would end
    /// Miftah.
    fn restore_clipboard(&self, saved: SavedClipboard) {
        self.put_back(&saved);
    }
}

impl WinDesktop {
    /// Offers `text` on the clipboard, pastes it with `ctrl_v`, and switches the app to
    /// `switch_to` once it has read it. Returns once the app has taken the paste.
    fn paste_with(
        &self,
        text: &str,
        switch_to: Option<isize>,
        ctrl_v: impl FnOnce() -> bool,
    ) -> bool {
        let bytes: Vec<u8> = text
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        // Anything still queued for the window (an earlier offer's end) is handled before the new
        // offer, so it can't clear it.
        delayed::pump();
        let written = {
            let owner = self.owner.as_ref().map(Owner::window);
            let Some(_open) = ClipboardOpen::within(OPEN_WAIT, owner) else {
                return false;
            };
            // SAFETY: the clipboard is open.
            unsafe {
                let _ = EmptyClipboard();
            }
            keep_out(Keep::Paste);
            match &self.owner {
                // Offered without its data: the app's read tells Miftah it took the paste.
                Some(owner) => owner.offer(bytes),
                None => set_memory(u32::from(CF_UNICODETEXT.0), &bytes),
            }
        };
        // Emptied, so changed even if the write failed: the user's contents must go back. Marked
        // before Ctrl+V, so a copy the user makes while the app pastes is theirs.
        self.mark_changed(Some(text.to_owned()));
        let pasted = written && ctrl_v();
        let sent = Instant::now();
        // The paste's app, found now: while a slow app pastes, the user may move to another.
        let keyboard_window = keyboard_window();
        let switch = || {
            if let (Some(layout), Some(window)) = (switch_to, keyboard_window) {
                switch_keyboard(window, layout);
            }
        };
        match &self.owner {
            Some(_) if pasted => {
                delayed::expect_paste();
                // The keyboard switches as soon as the app reads the paste, so typing straight
                // after goes in the new language; the clipboard waits a little longer. Text a
                // clipboard tool took before Ctrl+V is already there, so the app's read won't
                // show: it gets the fixed time instead.
                if delayed::handed_over() {
                    delayed::pump_for(PASTE_SETTLE);
                } else {
                    delayed::wait_until_read(sent, PASTE_TIMEOUT);
                }
                switch();
                delayed::wait_until_taken(sent, PASTE_MINIMUM, PASTE_TIMEOUT);
            }
            // Without the window, the app gets a fixed time to read the clipboard.
            None if pasted => {
                delayed::pump_for(PASTE_SETTLE);
                switch();
            }
            _ => {}
        }
        if let Some(owner) = &self.owner {
            owner.settle();
        }
        pasted
    }

    /// Puts `saved` back, unless the clipboard changed since Miftah's own change. Must not panic.
    fn put_back(&self, saved: &SavedClipboard) {
        if !self.changed.get() {
            return;
        }
        let Some(_open) = ClipboardOpen::within(RESTORE_OPEN_WAIT, None) else {
            return;
        };
        let own_text = self.own_text.borrow();
        // SAFETY: plain query on the open clipboard.
        let owner = unsafe { GetClipboardOwner() }.ok();
        if !should_restore(
            sequence() == self.own_sequence.get(),
            owner.is_some_and(|owner| self.owner.as_ref().map(Owner::window) == Some(owner)),
            own_text.as_deref(),
            open_clipboard_text,
        ) {
            return;
        }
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
        // Set last, so these markers win over any the original carried.
        keep_out(Keep::Restored);
    }
}

/// Where a keyboard switch for the app in front goes: where Windows sends it when the user
/// switches, the window with the keyboard focus, or else the app's own window.
fn keyboard_window() -> Option<HWND> {
    // SAFETY: plain query.
    focus_window().or_else(|| Some(unsafe { GetForegroundWindow() }).filter(|w| !w.is_invalid()))
}

/// Asks `window`'s app to switch its keyboard to `layout` (Windows' handle). With Windows'
/// default input setting the switch then applies everywhere.
fn switch_keyboard(window: HWND, layout: isize) {
    // SAFETY: a posted message; a window that's gone never gets it.
    unsafe {
        let _ = PostMessageW(
            Some(window),
            WM_INPUTLANGCHANGEREQUEST,
            WPARAM(0),
            LPARAM(layout),
        );
    }
}

/// The window with the keyboard focus in the app in front, if Windows reports one.
pub(super) fn focus_window() -> Option<HWND> {
    let info = front_thread_info()?;
    (!info.hwndFocus.is_invalid()).then_some(info.hwndFocus)
}

/// What Windows reports about the input of the app in front's thread.
fn front_thread_info() -> Option<GUITHREADINFO> {
    // SAFETY: plain queries; the info's size is set as Windows requires.
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let mut info = GUITHREADINFO {
            cbSize: u32::try_from(size_of::<GUITHREADINFO>()).ok()?,
            ..GUITHREADINFO::default()
        };
        GetGUIThreadInfo(thread, &raw mut info).ok()?;
        Some(info)
    }
}

/// Whether to put the user's clipboard back, given that Miftah changed it: only while it still
/// holds what Miftah left there. That's when it's unchanged since, still owned by Miftah's window
/// (handing the text over to the app changes it), or holds the same text set again (some apps and
/// clipboard tools re-set what they read). A newer copy is never overwritten.
fn should_restore(
    unchanged: bool,
    owned: bool,
    own_text: Option<&str>,
    current_text: impl FnOnce() -> Option<String>,
) -> bool {
    unchanged || owned || own_text.is_some_and(|own| current_text().as_deref() == Some(own))
}

impl WinDesktop {
    /// Ctrl plus a letter key, pressed and released, once no key is down any more. `true` once the
    /// letter went down: the app acts on the shortcut even if Windows took only part of it.
    fn send_shortcut(&self, letter: VIRTUAL_KEY) -> bool {
        // Checked again here: the user may press a key while the app copies, and Ctrl+Shift+V
        // means something else in many apps.
        if !self.wait_for_keys(MODIFIER_WAIT) {
            return false;
        }
        // Reads that came before the keys (apps that read every new clipboard) are answered
        // first, so they can't pass for the paste.
        delayed::pump();
        let inputs = with_ctrl(0, letter);
        let taken = send_taking(&inputs);
        went_down(&inputs[..taken], letter)
    }
}

/// `erase` Backspaces, then Ctrl plus a letter key, pressed and released.
fn with_ctrl(erase: usize, letter: VIRTUAL_KEY) -> Vec<INPUT> {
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
    let mut inputs = Vec::with_capacity(erase * 2 + 4);
    for _ in 0..erase {
        inputs.extend(press(VK_BACK, 0x0E));
    }
    inputs.extend([
        key(VK_CONTROL, false),
        key(letter, false),
        key(letter, true),
        key(VK_CONTROL, true),
    ]);
    inputs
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

/// Whether any key is down, mouse buttons aside: the shortcut's own, whichever it is (FR-6), and
/// any other, since a key held while Miftah presses Ctrl would make a Ctrl shortcut of its own
/// (Ctrl+A, say). Input-method and lock keys don't count, as some stay "down" while their mode is
/// on (Kana), and nor do Windows' stand-ins for typed characters.
fn any_key_down() -> bool {
    (0x08..=0xFE)
        .filter(|&code| !matches!(code, 0x15..=0x1A | 0x1C..=0x1F | 0xE5 | 0xE7 | 0xF0..=0xF5))
        .any(|code| is_down(VIRTUAL_KEY(code)))
}

/// The modifier keys held now.
pub(super) fn held() -> Modifiers {
    Modifiers {
        shift: is_down(VK_SHIFT),
        ctrl: is_down(VK_CONTROL),
        alt: is_down(VK_MENU),
        win: is_down(VK_LWIN) || is_down(VK_RWIN),
    }
}

pub(super) fn is_down(key: VIRTUAL_KEY) -> bool {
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

/// Holds the clipboard open; closes it when dropped, also while unwinding.
struct ClipboardOpen;

impl ClipboardOpen {
    /// Opens the clipboard, retrying while another program holds it, for up to `wait`. After
    /// emptying it, `owner` becomes its owner (the window that answers delayed rendering).
    fn within(wait: Duration, owner: Option<HWND>) -> Option<Self> {
        let deadline = Instant::now() + wait;
        loop {
            // SAFETY: a window of this thread or none; closed by `Drop`.
            if unsafe { OpenClipboard(owner) }.is_ok() {
                return Some(Self);
            }
            if Instant::now() >= deadline {
                return None;
            }
            delayed::pump_for(STEP);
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

/// Whether an editor copied the whole line because nothing was selected. Visual Studio marks such
/// a copy with formats of its own; VS Code with `isFromEmptySelection` in its editor data, which
/// Chromium keeps in its web custom format. The clipboard must be open.
fn copied_a_line() -> bool {
    // SAFETY: constant, null-terminated names.
    let format = |name: PCWSTR| unsafe { RegisterClipboardFormatW(name) };
    let marked = [
        w!("MSDEVLineSelect"),
        w!("VisualStudioEditorOperationsLineCutCopyClipboardTag"),
    ]
    .into_iter()
    .map(format)
    // SAFETY: plain query on the open clipboard.
    .any(|format| format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok());
    if marked {
        return true;
    }
    let web = format(w!("Chromium Web Custom MIME Data Format"));
    if web == 0 {
        return false;
    }
    // SAFETY: the clipboard is open.
    let Ok(handle) = (unsafe { GetClipboardData(web) }) else {
        return false;
    };
    read_global(HGLOBAL(handle.0)).is_some_and(|bytes| says_empty_selection(&bytes))
}

/// Whether Chromium's web custom data holds VS Code's editor data for a copy made with nothing
/// selected. Its strings are UTF-16, each starting at an offset a multiple of four.
fn says_empty_selection(bytes: &[u8]) -> bool {
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
    String::from_utf16_lossy(&units).contains("\"isFromEmptySelection\":true")
}

/// The text on the clipboard, which the caller has open.
fn open_clipboard_text() -> Option<String> {
    // SAFETY: the caller holds the clipboard open.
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
pub(super) fn set_memory(format: u32, bytes: &[u8]) -> bool {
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

/// What Miftah's clipboard writes are kept out of.
#[derive(Clone, Copy)]
enum Keep {
    /// Miftah's paste: Windows' clipboard history and cloud clipboard, and clipboard tools.
    Paste,
    /// The user's own contents put back: already in history, so kept out of it and of the cloud
    /// clipboard, but left visible to clipboard tools and remote-desktop clipboard sharing.
    Restored,
}

/// Marks what's on the open clipboard. Windows' own markers take a DWORD of 0; the markers for
/// clipboard tools (`ExcludeClipboardContentFromMonitorProcessing`, honoured by Windows too, and
/// the older `Clipboard Viewer Ignore`) need only be there.
fn keep_out(keep: Keep) {
    let names: &[PCWSTR] = match keep {
        Keep::Paste => &[
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("Clipboard Viewer Ignore"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ],
        Keep::Restored => &[
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ],
    };
    for &name in names {
        // SAFETY: a constant, null-terminated name.
        let format = unsafe { RegisterClipboardFormatW(name) };
        if format != 0 {
            set_memory(format, &0u32.to_le_bytes());
        }
    }
}

/// Marks every key Miftah sends, so Auto mode's hook can tell them from keys other programs send.
pub(super) const SENT_BY_MIFTAH: usize = 0x4D49_4654;

fn keyboard_input(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: SENT_BY_MIFTAH,
            },
        },
    }
}

/// A key's press and release.
fn press(key: VIRTUAL_KEY, scan: u16) -> [INPUT; 2] {
    [
        keyboard_input(key, scan, KEYBD_EVENT_FLAGS(0)),
        keyboard_input(key, scan, KEYEVENTF_KEYUP),
    ]
}

/// The physical key `key` on keyboard `layout`, with Shift for the Shift layer.
fn type_key(inputs: &mut Vec<INPUT>, key: Key, layout: HKL) {
    // SAFETY: plain conversion for the target keyboard.
    let code = unsafe { MapVirtualKeyExW(u32::from(key.scan), MAPVK_VSC_TO_VK_EX, Some(layout)) };
    let virtual_key = VIRTUAL_KEY(u16::try_from(code).unwrap_or(0));
    let shift = key.layer == Layer::Shift;
    if shift {
        inputs.push(keyboard_input(VK_LSHIFT, 0x2A, KEYBD_EVENT_FLAGS(0)));
    }
    inputs.extend(press(virtual_key, key.scan));
    if shift {
        inputs.push(keyboard_input(VK_LSHIFT, 0x2A, KEYEVENTF_KEYUP));
    }
}

/// Whether the clipboard still holds Miftah's paste. With Miftah's window (`owned`), while its
/// offer stands: only something emptying the clipboard ends it, and an app reading it doesn't.
/// Without, while nothing changed the clipboard since Miftah set it: there's no offer to ask.
fn paste_still_ours(
    owned: bool,
    offered: impl FnOnce() -> bool,
    unchanged: impl FnOnce() -> bool,
) -> bool {
    if owned { offered() } else { unchanged() }
}

/// A keyboard input's key, and whether it lets go of it.
fn read_key(input: &INPUT) -> (VIRTUAL_KEY, bool) {
    debug_assert_eq!(
        input.r#type, INPUT_KEYBOARD,
        "Miftah sends only keyboard input"
    );
    // SAFETY: Miftah sends only keyboard input, which `keyboard_input` fills in whole.
    let typed = unsafe { input.Anonymous.ki };
    (typed.wVk, typed.dwFlags.0 & KEYEVENTF_KEYUP.0 != 0)
}

/// Whether `sent` pressed `key`.
fn went_down(sent: &[INPUT], key: VIRTUAL_KEY) -> bool {
    sent.iter().any(|input| read_key(input) == (key, false))
}

/// The key-ups in `rest` for keys that `sent` left down, in order: what lets go of a batch
/// Windows took only part of.
fn releases(sent: &[INPUT], rest: &[INPUT]) -> Vec<INPUT> {
    let mut down = Vec::new();
    for input in sent {
        match read_key(input) {
            (key, false) => down.push(key),
            (key, true) => down.retain(|held| *held != key),
        }
    }
    let mut release = Vec::new();
    for input in rest {
        let (key, up) = read_key(input);
        if let Some(at) = down.iter().position(|held| up && *held == key) {
            down.remove(at);
            release.push(*input);
        }
    }
    release
}

/// Sends input in one batch, so nothing the user types can land in between.
fn send(inputs: &[INPUT]) -> bool {
    send_taking(inputs) == inputs.len()
}

/// Sends input in one batch and returns how many inputs Windows took. Windows takes all or none
/// in practice; if it ever takes only part, every key that part left down is let go, so no key
/// stays held for the next fix or shortcut to wait out.
fn send_taking(inputs: &[INPUT]) -> usize {
    let taken = send_count(inputs);
    if taken < inputs.len() {
        let release = releases(&inputs[..taken], &inputs[taken..]);
        if !release.is_empty() {
            send_count(&release);
        }
    }
    taken
}

/// Sends input in one batch; how many Windows took (fewer when it blocks some).
fn send_count(inputs: &[INPUT]) -> usize {
    let size = i32::try_from(size_of::<INPUT>()).unwrap_or(i32::MAX);
    // SAFETY: `inputs` is a valid slice of INPUT structures of the given size.
    let sent = unsafe { SendInput(inputs, size) };
    usize::try_from(sent).unwrap_or(0)
}

/// What Auto mode's fixes need (ADR 0008), on the worker thread.
impl Screen for WinDesktop {
    fn before_caret(&self, chars: usize) -> Option<String> {
        let automation = self.automation.as_ref()?;
        let count = i32::try_from(chars).ok()?;
        // SAFETY: COM calls on this thread's apartment; every result is checked.
        unsafe {
            let element = automation.GetFocusedElement().ok()?;
            let pattern = element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()?;
            let selection = pattern.GetSelection().ok()?;
            if selection.Length().ok()? < 1 {
                return None;
            }
            let caret = selection.GetElement(0).ok()?;
            // Only a caret: with text selected, the user is doing something else.
            let width = caret
                .CompareEndpoints(
                    TextPatternRangeEndpoint_Start,
                    &caret,
                    TextPatternRangeEndpoint_End,
                )
                .ok()?;
            if width != 0 {
                return None;
            }
            let range = caret.Clone().ok()?;
            let moved = range
                .MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -count)
                .ok()?;
            // Fewer than asked: the start of the text, or a place the range can't move past (an
            // embedded object). Only the start of the text counts as a word start.
            if moved.unsigned_abs() < count.unsigned_abs() {
                let document = pattern.DocumentRange().ok()?;
                let from_start = range
                    .CompareEndpoints(
                        TextPatternRangeEndpoint_Start,
                        &document,
                        TextPatternRangeEndpoint_Start,
                    )
                    .ok()?;
                if from_start != 0 {
                    return None;
                }
            }
            Some(range.GetText(-1).ok()?.to_string())
        }
    }

    fn switch_keyboard(&self, keyboard: isize, wait: Duration) -> bool {
        let Some(window) = keyboard_window() else {
            return false;
        };
        switch_keyboard(window, keyboard);
        // SAFETY: plain queries about the window's thread.
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        let start = Instant::now();
        loop {
            // SAFETY: as above.
            if unsafe { GetKeyboardLayout(thread) }.0 as isize == keyboard {
                return true;
            }
            if start.elapsed() >= wait {
                return false;
            }
            delayed::pump_for(Duration::from_millis(2));
        }
    }

    fn windows(&self) -> (isize, isize) {
        front_windows()
    }

    fn modifiers(&self) -> Modifiers {
        held()
    }

    fn keyboard(&self) -> isize {
        let Some(window) = keyboard_window() else {
            return 0;
        };
        // SAFETY: plain queries about the window's thread.
        unsafe { GetKeyboardLayout(GetWindowThreadProcessId(window, None)).0 as isize }
    }

    fn menu_open(&self) -> bool {
        front_thread_info().is_some_and(|info| info.flags.contains(GUI_INMENUMODE))
    }

    fn caps_lock(&self) -> Option<bool> {
        let window = keyboard_window()?;
        // SAFETY: plain queries. This thread gets no keyboard input, so its own view of Caps Lock
        // is never updated (S39). For a moment it shares the input state of the app's thread and
        // reads the toggle there; an app it can't share with (one running as administrator)
        // gives `None`.
        unsafe {
            let app = GetWindowThreadProcessId(window, None);
            let own = GetCurrentThreadId();
            if app == 0 || app == own || !AttachThreadInput(own, app, true).as_bool() {
                return None;
            }
            let on = GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0;
            let _ = AttachThreadInput(own, app, false);
            Some(on)
        }
    }

    /// UI Automation's own mark, which standard edit controls, modern Windows apps and the browsers
    /// set. A field an app draws itself may go unmarked (ADR 0012).
    fn password_field(&self) -> Option<bool> {
        let automation = self.automation.as_ref()?;
        // SAFETY: COM calls on this thread's apartment; every result is checked.
        unsafe {
            let element = automation.GetFocusedElement().ok()?;
            element.CurrentIsPassword().ok().map(BOOL::as_bool)
        }
    }

    fn send(&self, erase: usize, keys: &[Key], tail: &[Key], keyboard: isize) -> bool {
        let layout = HKL(keyboard as *mut core::ffi::c_void);
        let mut inputs = Vec::with_capacity(erase * 2 + (keys.len() + tail.len()) * 4 + 2);
        for _ in 0..erase {
            inputs.extend(press(VK_BACK, 0x0E));
        }
        for key in keys {
            type_key(&mut inputs, *key, layout);
        }
        inputs.extend(press(VK_SPACE, 0x39));
        for key in tail {
            type_key(&mut inputs, *key, layout);
        }
        send(&inputs)
    }

    fn take_clipboard(&self) -> bool {
        let Some(saved) = self.save_clipboard() else {
            return false;
        };
        self.kept.replace(Some(saved));
        true
    }

    /// No wait for keys to be let go, unlike the shortcut's paste: Auto mode has checked the
    /// modifiers, and a key typed meanwhile would land before the Backspaces. `ready` runs with
    /// the clipboard set, right before the send.
    fn paste(&self, erase: usize, text: &str, keyboard: isize, ready: &dyn Fn() -> bool) -> Pasted {
        let inputs = with_ctrl(erase, VK_V);
        let pasted = Cell::new(Pasted::NotSent);
        self.paste_with(text, Some(keyboard), || {
            // Reads that came before (apps that read every new clipboard) are answered first, so
            // they can't pass for the paste.
            delayed::pump();
            // A clipboard tool may have replaced the paste meanwhile: Ctrl+V would paste its text.
            let ours = paste_still_ours(self.owner.is_some(), delayed::offered, || {
                sequence() == self.own_sequence.get()
            });
            if !ours || !ready() {
                return false;
            }
            let taken = send_taking(&inputs);
            if taken == inputs.len() {
                pasted.set(Pasted::Sent);
                return true;
            }
            // Keys left down were let go. Once V went down the app pastes: wait for its read as
            // for a whole paste, so the keyboard switches and the clipboard goes back only after.
            pasted.set(Pasted::Partly);
            went_down(&inputs[..taken], VK_V)
        });
        pasted.get()
    }

    fn put_back_clipboard(&self) {
        if let Some(saved) = self.kept.take() {
            self.put_back(&saved);
        }
    }

    fn wait(&self, duration: Duration) {
        delayed::pump_for(duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s48_the_paste_list_loads_and_names_windows_11_notepad() {
        assert!(paste_apps().window_classes.contains("RichEditD2DPT"));
    }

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

    #[test]
    fn s22_the_clipboard_goes_back_only_while_it_holds_miftahs_text() {
        let current = |text: &'static str| move || Some(text.to_owned());
        let own = Some("مرحبا");
        // Unchanged since Miftah's paste, or still Miftah's window's: put back without reading.
        assert!(should_restore(true, false, own, || unreachable!()));
        assert!(should_restore(false, true, own, || unreachable!()));
        // Re-set with the same text by an app or clipboard tool: still Miftah's.
        assert!(should_restore(false, false, own, current("مرحبا")));
        // The user copied something new while the app pasted, or after: theirs, left alone.
        assert!(!should_restore(false, false, own, current("ORIGINAL")));
        assert!(!should_restore(false, false, own, || None));
        assert!(!should_restore(false, false, None, current("مرحبا")));
    }

    #[test]
    fn s20_a_line_vs_code_copied_with_nothing_selected_is_told_apart() {
        // Chromium's web custom data: its size, the number of entries, then each type and its
        // data as a UTF-16 string with its length, padded to four bytes.
        let custom = |entries: &[(&str, &str)]| {
            let mut body = u32::try_from(entries.len())
                .expect("few")
                .to_le_bytes()
                .to_vec();
            for text in entries.iter().flat_map(|&(kind, data)| [kind, data]) {
                let units: Vec<u16> = text.encode_utf16().collect();
                body.extend(u32::try_from(units.len()).expect("short").to_le_bytes());
                body.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
                body.resize(body.len().next_multiple_of(4), 0);
            }
            let mut bytes = u32::try_from(body.len())
                .expect("small")
                .to_le_bytes()
                .to_vec();
            bytes.extend(body);
            bytes
        };
        let editor_data = |empty: bool| {
            format!(
                r#"{{"version":1,"isFromEmptySelection":{empty},"multicursorText":null,"mode":"plaintext"}}"#
            )
        };
        let line = custom(&[("vscode-editor-data", &editor_data(true))]);
        assert!(says_empty_selection(&line));
        let selected = custom(&[("vscode-editor-data", &editor_data(false))]);
        assert!(!says_empty_selection(&selected));
        let other = custom(&[("text/x-other", "isFromEmptySelection")]);
        assert!(!says_empty_selection(&other));
        assert!(!says_empty_selection(&[]));
    }

    #[test]
    fn s48_a_paste_goes_only_while_the_clipboard_holds_it() {
        // With Miftah's window, its offer alone tells: the clipboard changes as apps read it.
        let changed = || unreachable!("the sequence isn't asked with Miftah's window");
        assert!(paste_still_ours(true, || true, changed));
        assert!(!paste_still_ours(true, || false, changed));
        // Without, there's no offer to ask: whether anything changed the clipboard since.
        let offer = || unreachable!("there's no offer without Miftah's window");
        assert!(paste_still_ours(false, offer, || true));
        assert!(!paste_still_ours(false, offer, || false));
    }

    #[test]
    fn s49_a_paste_windows_took_in_part_lets_go_of_every_key_left_down() {
        // Backspace down, up, down, up; Ctrl down; V down, up; Ctrl up.
        let batch = with_ctrl(2, VK_V);
        let keys = |inputs: &[INPUT]| inputs.iter().map(read_key).collect::<Vec<_>>();
        let up = |key: VIRTUAL_KEY| (key, true);
        // Cut after a Backspace went down: it alone, as Ctrl never went down.
        assert_eq!(keys(&releases(&batch[..3], &batch[3..])), [up(VK_BACK)]);
        assert!(!went_down(&batch[..3], VK_V));
        // Cut after V went down: V, then Ctrl, and the app pastes.
        assert_eq!(
            keys(&releases(&batch[..6], &batch[6..])),
            [up(VK_V), up(VK_CONTROL)]
        );
        assert!(went_down(&batch[..6], VK_V));
        // Cut after V went up: Ctrl alone.
        assert_eq!(keys(&releases(&batch[..7], &batch[7..])), [up(VK_CONTROL)]);
        // Nothing taken, or all of it: nothing left down.
        assert!(releases(&[], &batch).is_empty());
        assert!(releases(&batch, &[]).is_empty());
    }
}
