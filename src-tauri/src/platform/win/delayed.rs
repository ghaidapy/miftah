//! Delayed rendering for Miftah's paste (FR-5.1, ADR 0003). The text is put on the clipboard
//! without its data; when an app reads it, Windows asks Miftah's message-only window for the data.
//! That tells Miftah when the app in front has taken the paste, so the user's clipboard goes back
//! then, instead of after a guessed wait that a slow app could miss.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardOwner, GetOpenClipboardWindow, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindowThreadProcessId,
    HWND_MESSAGE, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    RegisterClassExW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD,
    WM_RENDERALLFORMATS, WM_RENDERFORMAT, WNDCLASSEXW,
};
use windows::core::{PCWSTR, w};

use super::desktop::set_memory;

const CLASS_NAME: PCWSTR = w!("MiftahClipboardOwner");

// The window lives on the worker thread and Windows calls it there, so its state is the thread's.
thread_local! {
    /// The text on offer (UTF-16 with its NUL, as bytes) while Miftah owns the clipboard.
    static OFFER: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    /// The process the paste is for, whether it took the text, and whether anyone did.
    static TARGET: Cell<u32> = const { Cell::new(0) };
    static TAKEN: Cell<bool> = const { Cell::new(false) };
    static RENDERED: Cell<bool> = const { Cell::new(false) };
}

/// A message-only window that owns the clipboard while Miftah's paste is on it.
pub struct Owner {
    window: HWND,
}

impl Owner {
    /// Creates the window on the calling thread; `None` if Windows refuses, and then Miftah
    /// pastes with the data already on the clipboard.
    pub fn new() -> Option<Self> {
        // SAFETY: the module handle of this executable; the class and window use a valid,
        // 'static window procedure and name. A class already registered is reused.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            let class = WNDCLASSEXW {
                cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).ok()?,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: CLASS_NAME,
                ..WNDCLASSEXW::default()
            };
            RegisterClassExW(&raw const class);
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS_NAME,
                PCWSTR::null(),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instance),
                None,
            )
            .ok()?;
            Some(Self { window })
        }
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    /// Offers `bytes` as the clipboard's text for the app in process `target`. The clipboard
    /// must be open and emptied with this window as its owner; otherwise no request would ever
    /// reach it, so nothing is offered.
    pub fn offer(&self, bytes: Vec<u8>, target: u32) -> bool {
        // SAFETY: plain query on the open clipboard.
        if !unsafe { GetClipboardOwner() }.is_ok_and(|owner| owner == self.window) {
            return false;
        }
        OFFER.set(Some(bytes));
        TARGET.set(target);
        TAKEN.set(false);
        RENDERED.set(false);
        // SAFETY: the clipboard is open and owned by this window; no data means "ask me later".
        unsafe { SetClipboardData(u32::from(CF_UNICODETEXT.0), None) }.is_ok()
    }

    /// Handles the window's messages until the target app took the text or `timeout` passed.
    pub fn wait_until_taken(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            let mut message = MSG::default();
            // SAFETY: plain message pumping, for this window, on the thread that owns it.
            unsafe {
                while PeekMessageW(&raw mut message, Some(self.window), 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
            if TAKEN.get() {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let millis = u32::try_from(left.as_millis()).unwrap_or(u32::MAX).max(1);
            // SAFETY: waits for a message or the time left, whichever comes first.
            unsafe {
                MsgWaitForMultipleObjects(None, false, millis, QS_ALLINPUT);
            }
        }
    }

    /// Hands the data over if nobody asked for it, so no app reading the clipboard later waits on
    /// a window that no longer answers. The clipboard must not be open.
    pub fn settle(&self) {
        if RENDERED.get() {
            return;
        }
        // SAFETY: opened with this window as owner and closed again; the data is set only while
        // this window still owns the clipboard.
        unsafe {
            if OpenClipboard(Some(self.window)).is_err() {
                return;
            }
            if GetClipboardOwner().is_ok_and(|owner| owner == self.window) {
                render();
            }
            let _ = CloseClipboard();
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: created by `new` on this thread; Windows asks it to hand over any offer first.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Puts the offered text on the clipboard, which whoever asked holds open. Only the app the paste
/// is for counts as having taken it: Windows' clipboard history or a clipboard tool may ask first.
fn render() {
    OFFER.with_borrow(|offer| {
        if let Some(bytes) = offer {
            set_memory(u32::from(CF_UNICODETEXT.0), bytes);
            RENDERED.set(true);
        }
    });
    // SAFETY: plain queries about the window that has the clipboard open.
    let asker = unsafe { GetOpenClipboardWindow() }
        .ok()
        .filter(|window| !window.is_invalid())
        .map(|window| {
            let mut process = 0u32;
            unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
            process
        });
    if asker.is_some_and(|process| process != 0 && process == TARGET.get()) {
        TAKEN.set(true);
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_RENDERFORMAT => {
            if wparam.0 == usize::from(CF_UNICODETEXT.0) {
                render();
            }
            LRESULT(0)
        }
        // The window is going away while it still owns the clipboard: hand the data over.
        WM_RENDERALLFORMATS => {
            // SAFETY: opened with this window as owner and closed again.
            unsafe {
                if OpenClipboard(Some(window)).is_ok() {
                    if GetClipboardOwner().is_ok_and(|owner| owner == window) {
                        render();
                    }
                    let _ = CloseClipboard();
                }
            }
            LRESULT(0)
        }
        WM_DESTROYCLIPBOARD => {
            OFFER.set(None);
            LRESULT(0)
        }
        // SAFETY: every other message gets Windows' default handling.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
