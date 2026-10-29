# 2. Manual mode by default, with a registered hotkey

- Status: accepted
- Date: 2026-10-29

## Context

Fixing words automatically while you type needs a global low-level keyboard hook. Every keystroke
then passes through Miftah, antivirus tools treat such hooks with suspicion, and wrong guesses
change text the user didn't ask to change. Selecting text and pressing a shortcut is explicit and
predictable.

## Decision

- **Manual mode is the default:** the user selects text and presses a shortcut (default
  Ctrl+Alt+Space, customizable). The shortcut is registered with `RegisterHotKey`; no keyboard hook
  is installed.
- **Auto mode is opt-in.** Only while it is on does Miftah install a `WH_KEYBOARD_LL` hook and a
  focus watcher.

## Consequences

- In Manual mode Miftah doesn't see typing at all, which helps privacy, performance and trust.
- The same shortcut serves both modes. With nothing selected in Auto mode it undoes or converts the
  last word (F9).
- Turning Auto mode off removes the hook immediately (S46).
