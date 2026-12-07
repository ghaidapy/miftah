//! The low-level keyboard and mouse hooks of Auto mode (FR-8.3, ADR 0002). They run on their own
//! thread only while Auto mode is on, and go away with it. They never hold back or change an
//! event: each key press and click is handed to Miftah and passed on at once. Key releases only
//! tell a lone Alt tap.

use std::cell::RefCell;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_LCONTROL, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_QUIT,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_USER, WM_XBUTTONDOWN,
};

use super::desktop::{SENT_BY_MIFTAH, focus_window, held, is_down};
use crate::auto::{HookEvent, KeyEvent, KeyKind};

/// What runs for every event, on the hook's thread.
type Handler = Box<dyn FnMut(HookEvent) + Send>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    static ALT_TAP: RefCell<AltTap> = const { RefCell::new(AltTap { down: false, alone: false }) };
}

/// Follows Alt to tell a lone tap: pressed with no other modifier held, and let go with no other
/// key or click between. Windows then puts many apps in menu mode, and Office shows its key tips,
/// which `GUI_INMENUMODE` doesn't show: keys typed or sent next go to the menu (S43).
#[derive(Debug, Default)]
struct AltTap {
    down: bool,
    alone: bool,
}

impl AltTap {
    /// A key going down or up; `true` when it ends a lone Alt tap. Asked only on an Alt press:
    /// `repeat`, whether Alt was down already (Windows' key state, which a low-level hook sees as
    /// it was before this event), and `others_held`, whether Shift, Ctrl or Win is.
    fn key(
        &mut self,
        alt: bool,
        pressed: bool,
        repeat: impl FnOnce() -> bool,
        others_held: impl FnOnce() -> bool,
    ) -> bool {
        match (alt, pressed) {
            (false, true) => {
                self.alone = false;
                false
            }
            (false, false) => false,
            // Held down, Alt repeats: only its first press counts. Windows' key state tells a
            // repeat, so a release the hook never saw (Ctrl+Alt+Del's) doesn't stick.
            (true, true) => {
                if !(self.down && repeat()) {
                    self.down = true;
                    self.alone = !others_held();
                }
                false
            }
            (true, false) => {
                let tap = self.down && self.alone;
                *self = Self::default();
                tap
            }
        }
    }

    fn click(&mut self) {
        self.alone = false;
    }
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
        let typed = !info.flags.contains(LLKHF_INJECTED);
        // Keys Miftah sends aren't typing; keys another program sends can't be followed.
        if pressed && typed {
            dispatch(HookEvent::Key(key_event(info)));
        } else if pressed && info.dwExtraInfo != SENT_BY_MIFTAH {
            dispatch(HookEvent::Sent);
        }
        if typed {
            let alt = matches!(
                VIRTUAL_KEY(u16::try_from(info.vkCode).unwrap_or(0)),
                VK_MENU | VK_LMENU | VK_RMENU
            );
            let others_held = || {
                let held = held();
                held.shift || held.ctrl || held.win
            };
            let repeat = || is_down(VK_MENU);
            if ALT_TAP.with_borrow_mut(|tap| tap.key(alt, pressed, repeat, others_held)) {
                dispatch(HookEvent::AltTapped);
            }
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
            ALT_TAP.with_borrow_mut(AltTap::click);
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
    let (windows, keyboard) = unsafe {
        let window = GetForegroundWindow();
        let focus = focus_window().unwrap_or(window);
        let thread = GetWindowThreadProcessId(focus, None);
        (
            (window.0 as isize, focus.0 as isize),
            GetKeyboardLayout(thread).0 as isize,
        )
    };
    KeyEvent {
        kind,
        scan: u16::try_from(info.scanCode).unwrap_or(0),
        extended: info.flags.contains(LLKHF_EXTENDED),
        modifiers: held(),
        windows,
        keyboard,
    }
}

#[cfg(test)]
mod tests {
    use super::AltTap;

    /// Feeds keys as (Alt?, pressed?, other modifiers held when Alt goes down), with Windows' key
    /// state for Alt following them; `true` if the last ended a lone tap.
    fn feed(tap: &mut AltTap, keys: &[(bool, bool, bool)]) -> bool {
        let mut alt_down = false;
        keys.iter().fold(false, |_, &(alt, pressed, others)| {
            let was_down = alt_down;
            if alt {
                alt_down = pressed;
            }
            tap.key(alt, pressed, || was_down, || others)
        })
    }

    const ALT_DOWN: (bool, bool, bool) = (true, true, false);
    const ALT_UP: (bool, bool, bool) = (true, false, false);
    const KEY_DOWN: (bool, bool, bool) = (false, true, false);
    const KEY_UP: (bool, bool, bool) = (false, false, false);

    #[test]
    fn s43_a_lone_alt_tap_ends_the_word() {
        let mut tap = AltTap::default();
        assert!(feed(&mut tap, &[ALT_DOWN, ALT_UP]));
        // Held long enough to repeat: still a tap. Whether other keys are held is asked once.
        let mut tap = AltTap::default();
        assert!(!tap.key(true, true, || unreachable!("a first press"), || false));
        assert!(!tap.key(
            true,
            true,
            || true,
            || unreachable!("asked again on a repeat")
        ));
        assert!(tap.key(true, false, || unreachable!(), || unreachable!()));
        // A key typed after the tap, then another tap.
        assert!(feed(&mut tap, &[KEY_DOWN, KEY_UP, ALT_DOWN, ALT_UP]));
    }

    #[test]
    fn s43_a_release_the_hook_never_saw_doesnt_stick() {
        // Ctrl+Alt+Del: Alt goes down with Ctrl, and its release goes to the secure screen.
        let mut tap = AltTap::default();
        assert!(!tap.key(true, true, || unreachable!(), || true));
        assert!(!tap.key(false, true, || unreachable!(), || unreachable!()));
        // Alt pressed again: Windows says it was up, so it's a new press, and this one's alone.
        assert!(!tap.key(true, true, || false, || false));
        assert!(tap.key(true, false, || unreachable!(), || unreachable!()));
    }

    #[test]
    fn s43_alt_with_anything_else_isnt_a_tap() {
        for keys in [
            // Alt+Tab, Alt repeating meanwhile.
            &[ALT_DOWN, KEY_DOWN, ALT_DOWN, KEY_UP, ALT_UP][..],
            // Ctrl+Alt+Space, Miftah's own shortcut: Ctrl is down first.
            &[(true, true, true), KEY_DOWN, KEY_UP, ALT_UP],
            // Alt+Shift, the keyboard switch.
            &[ALT_DOWN, KEY_DOWN, KEY_UP, ALT_UP],
        ] {
            assert!(!feed(&mut AltTap::default(), keys), "{keys:?}");
        }
        let mut tap = AltTap::default();
        tap.key(true, true, || false, || false);
        tap.click();
        assert!(!tap.key(true, false, || true, || false), "Alt+click");
        // Let go without a press seen (the hook started meanwhile): no tap.
        assert!(!AltTap::default().key(true, false, || true, || false));
    }
}
