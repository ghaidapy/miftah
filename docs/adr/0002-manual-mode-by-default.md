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
  it (`Ctrl+Shift+K`), naming each key by its place on a US keyboard, and Windows matches it by
  that key's code. Arabic 101 and 102 give their keys the US codes, so the shortcut stays on the
  same keys whichever of the two keyboards is on. Layouts that move letters (French AZERTY) give
  a letter key another code, so there it may sit on a different key than the one recorded.
- **A shortcut needs Ctrl, Alt or Win.** Shift alone would take a capital letter or a symbol from
  every app. Shortcuts Miftah sends itself (Ctrl+C, Ctrl+V) would start another conversion
  instead of copying or pasting; some Windows needs (Alt+Tab, Alt+F4) it doesn't protect from
  other apps; and apps use some everywhere (Ctrl+Z, Ctrl+S, Ctrl+Tab). All are refused, from a
  data list (`data/reserved-shortcuts.json`). The shortcut library registers Numpad = as E and
  Numpad Enter as Enter, so those two keys are refused too.
- **While Home records, the current shortcut is let go,** so pressing it shows its keys instead of
  converting. Esc, Cancel, leaving the window or closing it takes it back.
- **The new shortcut is taken before the old one is let go.** When Windows or another app holds
  it, nothing changes. A shortcut that can't be saved isn't kept either.
- **Turning Miftah off** (Home's switch, or Pause in the tray, FR-6.2) lets the shortcut go, so
  its keys reach other apps, until it's turned on again. The choice is kept across restarts. A
  shortcut changed while Miftah is off is only checked for being free, then let go again.
- **Auto mode's hooks (FR-8.3)** are a keyboard and a mouse `WH_*_LL` hook on their own thread,
  started when Auto mode is turned on with Miftah on, and removed when either goes off. They never
  hold back or change an event; keys Miftah sends are ignored, and fixes run on the worker thread
  (ADR 0008).
- Ctrl+Alt+letter types characters on some keyboard layouts (AltGr). Miftah doesn't check for
  that; the default, Ctrl+Alt+Space, types nothing on any layout.
