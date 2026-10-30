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

## Amended with FR-6 (2026-10-30)

- **The user can record another shortcut** on Home. It's stored in `settings.json` as Home shows
  it (`Ctrl+Shift+K`), by physical key, so it's the same in every keyboard layout.
- **A shortcut needs Ctrl, Alt or Win.** Shift alone would take a capital letter or a symbol from
  every app. Shortcuts Miftah sends itself (Ctrl+C, Ctrl+V) would start another conversion
  instead of copying or pasting, and some Windows needs (Alt+Tab, Alt+F4) it doesn't protect from
  other apps: both are refused, from a data list (`data/reserved-shortcuts.json`).
- **While Home records, the current shortcut is let go,** so pressing it shows its keys instead of
  converting. Esc, Cancel, leaving the window or closing it takes it back.
- **The new shortcut is taken before the old one is let go.** When Windows or another app holds
  it, nothing changes. A shortcut that can't be saved isn't kept either.
- Ctrl+Alt+letter types characters on some keyboard layouts (AltGr). Miftah doesn't check for
  that; the default, Ctrl+Alt+Space, types nothing on any layout.
