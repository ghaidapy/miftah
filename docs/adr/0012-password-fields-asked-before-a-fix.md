# 12. Password fields are asked about right before a fix

- Status: accepted
- Date: 2026-12-07
- Builds on [ADR 0008](0008-auto-mode-replays-the-keys.md); changes how plan v2's password pause
  (FR-9) finds password fields

## Context

Auto mode must never change what's typed in a password field (S45). The approved plan had Miftah
ask Windows UI Automation whether the focused field is a password field each time the focus
changes, and let keys typed there pass the engine by.

Two things argue against watching the focus:

- **Browsers and many modern apps have one window for the whole page.** Moving from a user-name
  field to the password field below it changes no window, so the hook's window check can't see it.
  Hearing about it means a UI Automation focus listener or a `WinEvent` hook for every focus change
  in every app, running all the time Auto mode is on.
- **UI Automation can't be asked from the keyboard hook.** It calls into the other app's process
  and can take a while, or hang, while every key in Windows waits for the hook. The answer would
  come later from another thread, and the keys typed meanwhile would already be in the word.

Miftah already asks UI Automation, from its worker thread, what's before the cursor right before a
fix goes out (ADR 0008).

## Decision

**A fix asks first.** Before anything on screen is read, `carry_out` asks UI Automation whether the
element with the keyboard focus is a password field (its `IsPassword` property). If it is, or if
that can't be told, the fix stops there, unless the user turned the pause off. The fix reads
nothing there, copies nothing to the clipboard and sends nothing. The word is dropped, as for any
stopped fix.

- It covers a fix on Space and the shortcut's fix with nothing selected (F9) alike. Caps Lock
  doesn't pause the shortcut, as that is the user's own choice (S39), but a password field does.
  On a shortcut press the manual flow runs first (F3): it reads a selection through UI Automation,
  or copies it, before F9's fix asks. That's Manual mode's own behaviour, and password fields
  refuse to copy.
- The setting is **Pause in password fields** under Convert, on by default, kept in
  `settings.json` as `auto.passwordPause`.
- Nothing runs in the hook for it, and nothing listens to focus changes: the question is asked
  once per fix, on the thread that's already asking UI Automation about the screen.

## Consequences

- Password fields are found wherever UI Automation marks them: standard Windows edit controls,
  WinUI and WPF apps. Edge's, Chrome's and Firefox's are expected to be marked too (Chromium marks
  its protected fields, and Firefox's come through Windows' accessibility proxy); the checklist
  tries all three. A site's show-password button makes the field a plain one, which is then fixed
  as any.
  A field an app draws itself, or a password prompt in a terminal, may go unmarked. There the
  screen check still applies, and it fails wherever the field shows dots, or nothing, instead of
  what was typed, as password prompts do.
- Keys typed in a password field still reach the engine, as for any field, and stay in its memory
  until the next word or a reset. They're never written anywhere, and no fix of them goes out.
- With the pause turned off, a fix in a password field goes out only where the app shows the
  field's text to UI Automation, which most don't, so it rarely happens.
- A fix costs one more UI Automation question: a few milliseconds, or a second or two in an app
  that hangs, until UI Automation's timeouts end it, where the screen check would wait too. It's
  asked once, not retried: a momentary failure skips that one fix.
