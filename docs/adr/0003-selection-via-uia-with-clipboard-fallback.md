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
- **The paste is offered by delayed rendering.** Miftah's message-only window owns the clipboard
  and offers the text without its data; when an app reads it, Windows asks the window for the
  data. A guessed wait could be missed by a slow app, which would then paste the user's old
  clipboard over the selection.
  - A read counts as the paste only if it comes after Ctrl+V, from the app in front or from the
    process with the keyboard focus in it (a web view's process, in apps such as Teams).
    Clipboard history and clipboard tools may read first; their reads don't count.
  - The user's clipboard goes back once such a read came, but no sooner than 300 ms after
    Ctrl+V, as an app may read the clipboard for another reason just before it handles the
    paste. With no such read, it goes back after 2 s (nothing editable there).
  - While the window owns the clipboard, any app reading it waits for the window's answer, so
    the worker thread keeps answering: its waits during a conversion handle messages, and
    between conversions it sleeps until a press or a message arrives, with no polling. Only UI
    Automation calls (up to 1 s each) don't answer; that matters only if an earlier offer was
    left on the clipboard because it stayed busy for over two seconds.
  - Data nobody asked for is handed over after each paste and when the window closes. Quitting
    Miftah right after such a busy spell can drop an offer nobody took.
  - The clipboard is marked as Miftah's before Ctrl+V, so a copy the user makes while the app
    pastes is theirs and is never overwritten.
- Miftah's paste carries `ExcludeClipboardContentFromMonitorProcessing` and
  `Clipboard Viewer Ignore` (for clipboard tools) and `CanIncludeInClipboardHistory` and
  `CanUploadToCloudClipboard` set to 0 (for Windows). The user's original, put back, carries only
  the last two, so clipboard tools and remote-desktop clipboard sharing still see it. The
  clipboard is put back while it still holds Miftah's text or is still owned by Miftah's window,
  even if something re-set that same text meanwhile (maintainer QA found the converted text left
  on the clipboard after a paste in Notepad, which some process had re-set). A tool that re-sets
  the text without these markers can still add it to Win+V history. Such a re-set also ends
  Miftah's offer, so the wait for the paste never ends early on that: it would put the original
  back before the app pastes.
- **Terminals are left alone** (S29). There Ctrl+C stops the running program and a paste lands at
  the prompt, where line breaks run as commands. Their window classes are data
  (`data/terminal-windows.json`); in them the shortcut sends nothing and the window explains why.
- The wait for the shortcut's keys is **up to 1.5 s**, and includes its own key (Space), which
  would otherwise repeat over the selection. People often hold Ctrl+Alt longer than 400 ms. If a
  key is still down after that, nothing is sent; the keys are checked again before every
  keystroke Miftah sends. Since FR-6 it waits until **no key at all** is down (mouse buttons
  aside): a custom shortcut's own key could be any key, and a key the user already holds for the
  next word would turn Miftah's Ctrl into a shortcut of its own (Ctrl+A).
- If UI Automation fails rather than reporting no text support (a hung app, a vanished element),
  nothing is tried: a late Ctrl+C would overwrite the clipboard after Miftah gave up.
- The keyboards are checked before anything is read, so the clipboard isn't touched when there's
  nothing to convert with.
- The clipboard is put back on every path, a panic included, but only if nothing newer was
  copied meanwhile. Opening it for the restore retries for up to 1 s, as the app or clipboard
  history may be reading it just then. The restore is kept out of clipboard history so the
  original doesn't appear twice. When the markers are set doesn't matter: nothing else can open
  the clipboard while Miftah holds it, and watchers hear of the change when it's closed.
- Apps that copy the whole current line when nothing is selected (some code editors) and also
  lack UI Automation text support would have that line pasted back converted. VS Code and Visual
  Studio mark such a copy, so it counts as nothing selected (S20, FR-8.6): VS Code with
  `isFromEmptySelection` in its editor data, which Chromium keeps in its web custom format,
  and Visual Studio with `MSDEVLineSelect`. An editor that copies the line without a mark
  still has it converted. Most apps report their selection through UI Automation, so this only
  affects the fallback.

## Consequences

- Every conversion uses the clipboard briefly: it's saved, holds the result for the paste, and is
  put back. Apps that watch the clipboard and ignore the markers see the change.
- In fallback apps, the target app's own Ctrl+C may still appear in clipboard history; Miftah's
  writes do not.
- Apps running as administrator can't be read or pasted into from a normal process (UIPI);
  Miftah says so instead of failing silently (S24).
- The restore is close to, not exactly, what was there: memory formats and enhanced metafiles are
  put back; GDI-only formats are rebuilt by Windows from the bitmap and metafile copies; for OLE
  stream formats (such as dragged-out file contents) only the first item survives. Saving
  renders formats an app had only promised: after copying a large Excel range or a big
  screenshot, a conversion can take a moment, and Excel's "copied" border disappears.
- Where Ctrl+V means something other than paste (Emacs, Vim-style modes) or pasting is blocked
  by policy, the conversion does nothing; text is pasted as plain text.
- An app that takes more than 2 s to handle Ctrl+V (busy or briefly hung) pastes the user's
  original clipboard instead; Ctrl+Z undoes it. A paste read by some other process gets the text,
  and the clipboard goes back after 2 s instead of at once.
- Where the reading app can't be identified (it opens the clipboard without a window, or a
  store app whose window is hosted by another process), or something else read the text first,
  the clipboard goes back after 2 s, and the shortcut is ignored until then.
- If Miftah's clipboard window can't be created, it falls back to a fixed 300 ms wait before
  putting the clipboard back, which a slow app could miss.
