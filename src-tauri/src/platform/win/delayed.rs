//! Delayed rendering for Miftah's paste (FR-5.1, ADR 0003). The text is put on the clipboard
//! without its data; when an app reads it, Windows asks Miftah's message-only window for the data.
//! That tells Miftah when the app in front has taken the paste, so the user's clipboard goes back
//! then, instead of after a guessed wait that a slow app could miss.
//!
//! While the window owns the clipboard, any app reading it waits for the window to answer. So the
//! worker thread keeps answering: during a conversion through [`pump_for`], and between
//! conversions through [`wait_for_press`], which sleeps until a press or a message arrives. Only
//! UI Automation calls (up to 1 s each) don't answer; see ADR 0003.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardOwner, GetOpenClipboardWindow, IsClipboardFormatAvailable,
    OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetWindowThreadProcessId, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT, RegisterClassExW, TranslateMessage,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD, WM_NULL, WM_RENDERALLFORMATS,
    WM_RENDERFORMAT, WNDCLASSEXW,
};
use windows::core::{PCWSTR, w};

use super::desktop::{focus_window, set_memory};

const CLASS_NAME: PCWSTR = w!("MiftahClipboardOwner");
/// How long settling keeps trying to open the clipboard, answering requests meanwhile.
const SETTLE_WAIT: Duration = Duration::from_secs(1);
const STEP: Duration = Duration::from_millis(10);

// The window lives on the worker thread and Windows calls it there, so its state is the thread's.
thread_local! {
    /// The text on offer (UTF-16 with its NUL, as bytes) while Miftah owns the clipboard.
    static OFFER: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    /// The processes the paste is for: the one in front, and the one with the keyboard focus
    /// (a web view's process, in apps such as Teams).
    static TARGETS: Cell<[u32; 2]> = const { Cell::new([0; 2]) };
    /// Whether Ctrl+V was sent, whether anything read the text since, whether a target did, and
    /// whether anyone ever did.
    static EXPECTING: Cell<bool> = const { Cell::new(false) };
    static READ: Cell<bool> = const { Cell::new(false) };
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

    /// Offers `bytes` as the clipboard's text for the app in front. The clipboard must be open and
    /// emptied with this window as its owner; otherwise no request would ever reach it, so nothing
    /// is offered.
    pub fn offer(&self, bytes: Vec<u8>) -> bool {
        // SAFETY: plain query on the open clipboard.
        if !unsafe { GetClipboardOwner() }.is_ok_and(|owner| owner == self.window) {
            return false;
        }
        OFFER.set(Some(bytes));
        TARGETS.set(target_processes());
        EXPECTING.set(false);
        READ.set(false);
        TAKEN.set(false);
        RENDERED.set(false);
        // SAFETY: the clipboard is open and owned by this window; no data means "ask me later".
        // Success returns the handle given, which is none, so the result can't tell success:
        // the format being there does.
        unsafe {
            let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), None);
            IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT.0)).is_ok()
        }
    }

    /// Hands the data over if nobody asked for it, while this window still owns the clipboard.
    /// The clipboard must not be open. If it stays busy, the offer simply remains: the worker
    /// keeps answering requests for it.
    pub fn settle(&self) {
        let deadline = Instant::now() + SETTLE_WAIT;
        loop {
            pump();
            if RENDERED.get() || !offered() {
                return;
            }
            // SAFETY: opened with this window as owner and closed again; the data is set only
            // while this window still owns the clipboard.
            unsafe {
                if OpenClipboard(Some(self.window)).is_ok() {
                    if GetClipboardOwner().is_ok_and(|owner| owner == self.window) {
                        render();
                    }
                    let _ = CloseClipboard();
                    return;
                }
            }
            if Instant::now() >= deadline {
                return;
            }
            pump_for(STEP);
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

/// Ctrl+V has just been sent: from now on, a target's read means it took the paste. A read
/// before (some apps read every new clipboard as it comes) doesn't count.
pub fn expect_paste() {
    EXPECTING.set(true);
    READ.set(false);
    TAKEN.set(false);
}

/// Whether the offered text was handed over already: then later reads don't reach the window.
pub fn handed_over() -> bool {
    RENDERED.get()
}

/// Answers requests until anything reads the offered text after Ctrl+V (the app handling the
/// paste, usually), or until `timeout` after `sent`.
pub fn wait_until_read(sent: Instant, timeout: Duration) {
    loop {
        pump();
        let elapsed = sent.elapsed();
        if READ.get() || elapsed >= timeout {
            return;
        }
        wait_for_message(timeout.saturating_sub(elapsed));
    }
}

/// Answers requests until a target took the offered text, but no sooner than `minimum` after
/// `sent`, or until `timeout` after it. Returns whether a target took it. It keeps waiting when
/// something else replaced the offer: a clipboard tool may have set the same text again, which the
/// app still has to paste.
pub fn wait_until_taken(sent: Instant, minimum: Duration, timeout: Duration) -> bool {
    loop {
        pump();
        let elapsed = sent.elapsed();
        if TAKEN.get() && elapsed >= minimum {
            return true;
        }
        if elapsed >= timeout {
            return TAKEN.get();
        }
        let until = if TAKEN.get() { minimum } else { timeout };
        wait_for_message(until.saturating_sub(elapsed));
    }
}

/// Whether Miftah's text is still on offer: cleared when anything empties the clipboard.
/// Whether Miftah's paste is still on offer: another program taking the clipboard ends it.
pub fn offered() -> bool {
    OFFER.with_borrow(Option::is_some)
}

/// The process of the window in front, and of the window with the keyboard focus in it.
fn target_processes() -> [u32; 2] {
    let process_of = |window: HWND| {
        let mut process = 0u32;
        // SAFETY: plain query; a null window leaves 0.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        process
    };
    // SAFETY: plain query.
    let front = unsafe { GetForegroundWindow() };
    [process_of(front), focus_window().map_or(0, process_of)]
}

/// Puts the offered text on the clipboard, which whoever asked holds open. Any read after Ctrl+V
/// lets the keyboard switch; only a target app's counts as having taken the paste, as Windows'
/// clipboard history or a clipboard tool may ask first.
fn render() {
    OFFER.with_borrow(|offer| {
        if let Some(bytes) = offer
            && set_memory(u32::from(CF_UNICODETEXT.0), bytes)
        {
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
    if !EXPECTING.get() {
        return;
    }
    READ.set(true);
    if asker.is_some_and(|process| process != 0 && TARGETS.get().contains(&process)) {
        TAKEN.set(true);
    }
}

/// Handles every message waiting for this thread, the window's included.
pub fn pump() {
    let mut message = MSG::default();
    // SAFETY: plain message pumping on this thread.
    unsafe {
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// Sleeps until a message arrives (or input is already waiting), for up to `timeout`.
fn wait_for_message(timeout: Duration) {
    let millis = u32::try_from(timeout.as_millis())
        .unwrap_or(INFINITE - 1)
        .max(1);
    // SAFETY: waits on this thread's message queue only.
    unsafe {
        MsgWaitForMultipleObjectsEx(None, millis, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

/// Pauses for `duration`, answering the window's requests meanwhile.
pub fn pump_for(duration: Duration) {
    let deadline = Instant::now() + duration;
    loop {
        pump();
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        wait_for_message(left);
    }
}

/// The calling thread's id, for [`wake`].
pub fn current_thread() -> u32 {
    // SAFETY: plain query.
    unsafe { GetCurrentThreadId() }
}

/// Wakes the worker sleeping in [`wait_for_press`]: call after sending the press.
pub fn wake(thread: u32) {
    // SAFETY: an empty message; it fails harmlessly if the thread has no queue yet, and then
    // the worker isn't asleep in `wait_for_press` either.
    unsafe {
        let _ = PostThreadMessageW(thread, WM_NULL, WPARAM(0), LPARAM(0));
    }
}

/// Waits for the next press, answering the window's requests meanwhile, with no polling: the
/// thread sleeps until a message arrives, and a press comes with one ([`wake`]). `None` once the
/// sender is gone.
pub fn wait_for_press<T>(presses: &Receiver<T>) -> Option<T> {
    loop {
        // Handled first, so a wake-up that arrives after the check below isn't lost.
        pump();
        match presses.try_recv() {
            Ok(job) => return Some(job),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        // SAFETY: sleeps on this thread's message queue until something arrives.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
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
