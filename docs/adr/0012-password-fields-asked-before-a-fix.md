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
that can't be told, the fix stops there, unless the user turned the pause off. Nothing is read,
nothing is copied to the clipboard, and nothing is sent. The word is dropped, as for any stopped
fix.

- It covers a fix on Space and the shortcut's fix with nothing selected (F9) alike. Caps Lock
  doesn't pause the shortcut, as that is the user's own choice (S39), but a password field does.
- The setting is **Pause in password fields** under Convert → Auto mode, on by default, kept in
  `settings.json` as `auto.passwordPause`.
- Nothing runs in the hook for it, and nothing listens to focus changes: the question is asked
  once per fix, on the thread that's already asking UI Automation about the screen.

## Consequences

- Password fields are found wherever UI Automation marks them: standard Windows edit controls,
  WinUI and WPF apps, Edge, Chrome and Firefox. A field an app draws itself, or a password prompt in
  a terminal, may go unmarked; there the screen check still applies, and it fails wherever the
  field shows dots instead of the text. Terminals are left alone anyway (S29).
- Keys typed in a password field still reach the engine, as for any field, and stay in its memory
  until the word ends. They're never written anywhere, and no fix of them goes out.
- With the pause turned off, a fix in a password field goes out only where the app shows the
  field's text to UI Automation, which most don't, so it rarely happens.
- A fix costs one more UI Automation question, a few milliseconds at most.
