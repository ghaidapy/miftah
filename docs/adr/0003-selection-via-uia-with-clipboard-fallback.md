# 3. Read the selection with UI Automation, fall back to the clipboard

- Status: accepted
- Date: 2026-10-29

## Context

Manual conversion must read the selected text in any app and replace it. The common approach,
sending Ctrl+C and reading the clipboard, overwrites the user's clipboard and adds entries to
Windows clipboard history.

## Decision

1. Read the selection with **UI Automation** (`TextPattern.GetSelection`). This works in Notepad,
   Word, Edge, Chrome, Firefox and WinUI/WPF apps without touching the clipboard.
2. If the app doesn't support it, **fall back to the clipboard**: save its contents, send Ctrl+C,
   wait on the clipboard sequence number (max 300 ms), then restore the original contents.
3. Replace the selection by **typing** the result with one batched `SendInput` of Unicode
   characters. For more than 200 characters, **paste** instead, with Miftah's own clipboard writes
   excluded from clipboard history and cloud clipboard.
4. Wait for the shortcut's modifier keys to be released (max 400 ms) before sending any input.

### Amended with FR-5.1 (2026-10-30)

- Typing is used only where UI Automation reports an **editable** field (a value that isn't
  read-only, or an edit box), and only for results without line breaks or tabs. Everywhere else
  Miftah pastes: a paste does nothing where nothing can be edited, while typed letters could
  trigger an app's or a web page's own keyboard shortcuts. Text read through the clipboard
  fallback is always pasted back.
- The wait for the modifier keys is **up to 1.5 s**: people often hold Ctrl+Alt a little longer
  than 400 ms. If they're still down after that, nothing is sent.
- The clipboard is put back only if nothing newer was copied meanwhile, and the restore is kept
  out of clipboard history so the original doesn't appear twice.
- Apps that copy the whole current line when nothing is selected (some code editors) and also
  lack UI Automation text support would have that line pasted back converted. Most apps,
  including those editors, report their selection through UI Automation, so this only affects
  the fallback.

## Consequences

- Most apps never see a clipboard change.
- In fallback apps, the target app's own Ctrl+C may still appear in clipboard history; Miftah's
  writes do not.
- Apps running as administrator can't be read or typed into from a normal process (UIPI); Miftah
  says so instead of failing silently (S24).
