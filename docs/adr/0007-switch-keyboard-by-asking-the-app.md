# 7. Switch the keyboard by asking the app

- Status: accepted
- Date: 2026-10-30

## Context

Someone who converts `hgsghl` to `السلام` with the shortcut typed it in the wrong language, and
will keep typing. FR-5.2 switches the keyboard to the result's language, on by default, with a
setting on the Convert tab to turn it off.

The keyboard belongs to the app being typed in, not to Miftah. Windows offers several ways to
change it:

- `ActivateKeyboardLayout` only changes the keyboard of the thread that calls it: Miftah's own.
- Sending Win+Space or Alt+Shift moves to the _next_ keyboard. Which one that is depends on the
  order and on the user's own switching keys, and the keys could reach the app as a shortcut.
- `WM_INPUTLANGCHANGEREQUEST` with a layout's handle is the request Windows sends an app's
  focused window when the user picks a keyboard from the taskbar. An app passes it to Windows'
  default handling, which switches to that exact keyboard.

## Decision

- After a conversion is pasted, Miftah posts `WM_INPUTLANGCHANGEREQUEST` with the target layout's
  handle to the window with the keyboard focus in the app in front, or to that app's window if
  Windows reports no focus window.
- The target is the keyboard most of the result was converted into (`Conversion::target`). A
  result split evenly between the two keyboards has no target, and the keyboard stays.
- Nothing is switched when the setting is off, nothing was converted, or the paste failed. The
  handles come from Windows at each press, so a keyboard removed since start is never asked for.
- The request is posted, not sent: Miftah never waits on the app, and the paste it already
  waited for is handled first.

## Consequences

- With Windows' default input setting, the keyboard is the same in every app, so the switch
  applies everywhere, exactly as if the user had picked it from the taskbar. With "Let me use a
  different input method for each app window" on, only that app switches.
- An app may refuse the request (it's allowed to); then its keyboard stays. Apps running as
  administrator and terminals never get it, as Miftah doesn't convert there (S24, S29).
- Nothing is switched in Auto mode by this path; FR-8 switches as part of its own fix.
