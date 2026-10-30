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

- Miftah posts `WM_INPUTLANGCHANGEREQUEST` with the target layout's handle to the window that
  had the keyboard focus when Ctrl+V was sent, or to that app's window if Windows reported none.
  Taking it then means a user who moves to another app during a slow paste doesn't switch that
  one instead.
- It's posted as soon as anything reads the paste after Ctrl+V (normally the app handling it), so
  typing straight after goes in the new language. If a clipboard tool took the text before
  Ctrl+V, the app's read can't show, and it's posted after a fixed 300 ms. If no read comes at
  all (nothing editable there), it's posted when the paste wait ends, after 2 s. The clipboard
  still goes back no sooner than 300 ms after Ctrl+V (ADR 0003).
- The target is the keyboard most of the result was converted into (`Conversion::target`). A
  result split evenly between the two keyboards has no target, and the keyboard stays.
- Nothing is switched when the setting is off, nothing was converted, or Ctrl+V couldn't be sent.
  The settings and the installed keyboards are read once per press, so the conversion and the
  keyboard it switches to always agree, and a keyboard removed since start is never asked for.
- The request is posted, not sent: Miftah never waits on the app.

## Consequences

- With Windows' default input setting, the keyboard is the same in every app, so the switch
  applies everywhere, exactly as if the user had picked it from the taskbar. With "Let me use a
  different input method for each app window" on, only that app switches.
- An app may refuse or ignore the request (it's allowed to); then its keyboard stays. That may
  include Store apps whose focused window belongs to a host process, and apps that expect the
  request's character-set flag, which Miftah doesn't set. Apps running as administrator and
  terminals never get it, as Miftah doesn't convert there (S24, S29).
- Where nothing can be edited (text selected on a web page), Ctrl+V does nothing but the keyboard
  still switches: Miftah can't reliably tell a paste that didn't happen from one whose read it
  can't see.
- Nothing is switched in Auto mode by this path; FR-8 switches as part of its own fix.
