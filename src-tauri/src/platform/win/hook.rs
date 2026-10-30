//! The low-level keyboard and mouse hooks of Auto mode (FR-8.3, ADR 0002). They run on their own
//! thread only while Auto mode is on, and go away with it. They never hold back or change an
//! event: each key press and click is handed to Miftah and passed on at once.

use std::cell::RefCell;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_QUIT,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_USER, WM_XBUTTONDOWN,
};

use super::desktop::{SENT_BY_MIFTAH, focus_window, is_down};
use crate::auto::{HookEvent, KeyEvent, KeyKind, Modifiers};

/// What runs for every event, on the hook's thread.
type Handler = Box<dyn FnMut(HookEvent) + Send>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// The running hooks; dropping it removes them and ends their thread.
pub struct HookHandle {
    thread: u32,
    join: Option<JoinHandle<()>>,
}

impl Drop for HookHandle {
    fn drop(&mut self) {
        // SAFETY: a message to the hook thread, which ends its loop on it.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Installs the hooks on a new thread; `None` if Windows refuses them.
pub fn start_hook(handler: Handler) -> Option<HookHandle> {
    let (ready, started) = mpsc::channel();
    let join = thread::Builder::new()
        .name("miftah-hook".to_owned())
        .spawn(move || run(handler, &ready))
        .ok()?;
    if let Ok(Some(thread)) = started.recv() {
        return Some(HookHandle {
            thread,
            join: Some(join),
        });
    }
    let _ = join.join();
    None
}

fn run(handler: Handler, ready: &mpsc::Sender<Option<u32>>) {
    HANDLER.set(Some(handler));
    // SAFETY: hooks installed and removed on this thread, which pumps messages as low-level hooks
    // require; the message queue exists before the thread id is handed out.
    unsafe {
        let mut message = MSG::default();
        let _ = PeekMessageW(&raw mut message, None, WM_USER, WM_USER, PM_NOREMOVE);
        let module = GetModuleHandleW(None).ok();
        let keyboard = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            module.map(Into::into),
            0,
        );
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module.map(Into::into), 0);
        let hooks: Vec<HHOOK> = [&keyboard, &mouse]
            .iter()
            .filter_map(|hook| hook.as_ref().ok().copied())
            .collect();
        if hooks.len() < 2 {
            for hook in hooks {
                let _ = UnhookWindowsHookEx(hook);
            }
            let _ = ready.send(None);
            return;
        }
        let _ = ready.send(Some(GetCurrentThreadId()));
        while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
        for hook in hooks {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
    HANDLER.set(None);
}

fn dispatch(event: HookEvent) {
    HANDLER.with_borrow_mut(|handler| {
        if let Some(handler) = handler {
            handler(event);
        }
    });
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if u32::try_from(code).is_ok_and(|code| code == HC_ACTION) {
        // SAFETY: for HC_ACTION the system passes a valid KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let pressed = matches!(u32::try_from(wparam.0), Ok(WM_KEYDOWN | WM_SYSKEYDOWN));
        // Keys Miftah sends aren't typing; keys another program sends can't be followed.
        if pressed && !info.flags.contains(LLKHF_INJECTED) {
            dispatch(HookEvent::Key(key_event(info)));
        } else if pressed && info.dwExtraInfo != SENT_BY_MIFTAH {
            dispatch(HookEvent::Sent);
        }
    }
    // SAFETY: every event goes on to the next hook unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if u32::try_from(code).is_ok_and(|code| code == HC_ACTION) {
        // Any click, a program's too (Miftah sends none): the cursor may have moved.
        let click = matches!(
            u32::try_from(wparam.0),
            Ok(WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN)
        );
        if click {
            dispatch(HookEvent::Click);
        }
    }
    // SAFETY: as above.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn key_event(info: &KBDLLHOOKSTRUCT) -> KeyEvent {
    let key = VIRTUAL_KEY(u16::try_from(info.vkCode).unwrap_or(0));
    let kind = match key {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU
        | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN => KeyKind::Modifier,
        VK_CAPITAL => KeyKind::CapsLock,
        VK_BACK => KeyKind::Backspace,
        VK_SPACE => KeyKind::Space,
        _ => KeyKind::Other,
    };
    // SAFETY: plain queries.
    let (windows, keyboard, caps_lock) = unsafe {
        let window = GetForegroundWindow();
        let focus = focus_window().unwrap_or(window);
        let thread = GetWindowThreadProcessId(focus, None);
        (
            (window.0 as isize, focus.0 as isize),
            GetKeyboardLayout(thread).0 as isize,
            GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0,
        )
    };
    KeyEvent {
        kind,
        scan: u16::try_from(info.scanCode).unwrap_or(0),
        extended: info.flags.contains(LLKHF_EXTENDED),
        modifiers: Modifiers {
            shift: is_down(VK_SHIFT),
            ctrl: is_down(VK_CONTROL),
            alt: is_down(VK_MENU),
            win: is_down(VK_LWIN) || is_down(VK_RWIN),
        },
        caps_lock,
        windows,
        keyboard,
    }
}
