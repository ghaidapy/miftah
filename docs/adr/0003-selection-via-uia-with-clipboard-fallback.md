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

- **The result is always pasted, never typed** (decision 3 replaced). In maintainer QA, Windows 11
  Notepad turned typed text into the last character repeated (`السلام ممممم`) or spaces:
  Unicode key events sent as one batch reach an app that reads them late with the wrong
  character. A paste arrives whole, is one Ctrl+Z, and does nothing where nothing can be edited,
  while typed letters could also trigger an app's or a web page's own keyboard shortcuts. The
  cost is that the clipboard is used every time; it's saved first and put back after.
- Miftah's own clipboard writes carry `ExcludeClipboardContentFromMonitorProcessing` (honoured by
  clipboard managers too) as well as `CanIncludeInClipboardHistory` and
  `CanUploadToCloudClipboard` set to 0, and the clipboard is put back while it still holds
  Miftah's text, even if something re-set that same text meanwhile (maintainer QA found the
  converted text left on the clipboard after a paste in Notepad).
- **Terminals are left alone** (S29). There Ctrl+C stops the running program and a paste lands at
  the prompt, where line breaks run as commands. Their window classes are data
  (`data/terminal-windows.json`); in them the shortcut sends nothing and the window explains why.
- The wait for the shortcut's keys is **up to 1.5 s**, and includes its own key (Space), which
  would otherwise repeat over the selection. People often hold Ctrl+Alt longer than 400 ms. If a
  key is still down after that, nothing is sent; the keys are checked again before every
  keystroke Miftah sends.
- If UI Automation fails rather than reporting no text support (a hung app, a vanished element),
  nothing is tried: a late Ctrl+C would overwrite the clipboard after Miftah gave up.
- The keyboards are checked before anything is read, so the clipboard isn't touched when there's
  nothing to convert with.
- The clipboard is put back on every path, a panic included, but only if nothing newer was
  copied meanwhile. Opening it for the restore retries for up to 1 s, as the app or clipboard
  history may be reading it just then. The restore is kept out of clipboard history so the
  original doesn't appear twice.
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
- The restore is close to, not exactly, what was there: memory formats and enhanced metafiles are
  put back; GDI-only formats are rebuilt by Windows from the bitmap and metafile copies; for OLE
  stream formats (such as dragged-out file contents) only the first item survives. Saving
  renders formats an app had only promised, which can take a moment for a large spreadsheet
  copy.
- After a paste Miftah waits 300 ms before putting the clipboard back. An app that reads the
  clipboard later than that (a remote desktop session, a busy app) could paste the restored
  original instead.
