# 8. Auto mode swaps a word by replaying its keys

- Status: accepted
- Date: 2026-10-30

## Context

Auto mode (FR-8) fixes a word right after Space: it deletes what was typed and puts the converted
word in its place. The engine (FR-8.1) says which keys were pressed, the text expected on screen
and the keyboard to switch to. How to put the new word there was settled by a live test (FR-8.2):

- **Type the characters** with `SendInput` and `KEYEVENTF_UNICODE`, in one go or one by one.
- **Replay the keys:** switch the app's keyboard (ADR 0007), then send the same physical keys,
  which the app types itself on the right keyboard.
- **Paste**, as manual conversion does (ADR 0003).

The test ran on one machine, Windows 11 (build 26200), with US and Arabic (101). For each app and
method it typed `x` and a word on the "wrong" keyboard like a user would, checked the screen
through UI Automation, swapped the word and read the result back. The words were `lvpfh`
(مرحبا), `hgsghl` (السلام), `Queen` typed on Arabic (it starts with a fatha) and `but` typed on
Arabic (لاعف, a لا key). The Backspaces went first, then the keyboard switch, then the keys.

| Method                        | Notepad (Windows 11)              | Edge `<textarea>` | Word  |
| ----------------------------- | --------------------------------- | ----------------- | ----- |
| Replay the keys               | 20 of 27                          | 8 / 8             | 8 / 8 |
| Replay the keys, paced        | 11 of 20                          | –                 | –     |
| Unicode characters in one go  | 2 of 7: Arabic came out as spaces | 8 / 8             | 8 / 8 |
| Unicode characters one by one | 1 of 7: spaces, repeated letters  | 8 / 8             | 8 / 8 |

The check ignored letter case, for Word's AutoCorrect (`x` became `X`); one paced Notepad run that
lost Shift (`queen`) is counted as a failure above.

- In Windows 11 Notepad, Backspaces sent before the keyboard switch always arrived: every failure
  shows the word fully erased. Keys sent right after a switch were often lost, and the test's own
  "user" typing lost Shift or لا on the first key after a switch. Pacing the keys added no pause
  after the switch, so it didn't test that. The same app took a paste reliably in manual
  conversion (FR-5.1).
- Apps took the keyboard switch within 2 to 28 ms.
- A word that starts with a mark (the fatha of `Queen` typed on Arabic, right after a space) lost
  exactly one character per Backspace in all three apps, and text before the word was never
  deleted. A mark after a letter inside a word (`WhatsApp` or `JavaScript` typed on Arabic) wasn't
  tested, nor were WPF or WinUI apps.
- Not tested: Chrome, Teams, VS Code, Firefox, rich web editors (Gmail, Google Docs), WPF, store
  apps hosted by ApplicationFrameHost, and apps with an input method or text suggestions.

## Decision

- **A fix replays the keys.** It matches the engine, which works with keys, and was exact in Edge
  and Word, لا and marks included. Its costs: the switch has to take effect first, and it depends
  on the state of the modifier keys and Caps Lock, which are checked (below). Unicode typing tied
  in Edge and Word but turned Arabic into spaces in Windows 11 Notepad, so it isn't used.
- **The order**, once the space has reached the app and the text before the cursor, read through
  UI Automation, ends with the engine's `expect` at a word start (Latin compared ignoring case):
  1. Miftah asks the app to switch to the target keyboard and waits until the thread of the focus
     window it asked has it, for up to 200 ms. If it hasn't by then, nothing is sent.
  2. **Right before sending, it checks again:** the engine's last word is still this one (no key
     came since the Space), the same window and focus window are in front, no Shift, Ctrl, Alt or
     Win is down, and Caps Lock is off. If anything fails, nothing is sent.
  3. One `SendInput` carries the Backspaces for `expect`, the same keys (with Shift sent for the
     keys of that layer) and a space.
- **Any key the user presses before the fix is sent cancels it.** Nothing is held back or replayed
  on the user's behalf; the word stays as typed, and its next word is followed as usual.
- **Apps known to drop sent keystrokes are a data list** (`data/paste-apps.json`), starting with
  Windows 11 Notepad, matched by its edit control (`RichEditD2DPT`) or package. For them the list
  is checked first: one `SendInput` carries the Backspaces and Ctrl+V, with no switch before it;
  the new word is offered on the clipboard as manual conversion offers it (ADR 0003), and the
  keyboard switches once the app has read the paste (ADR 0007). While a paste is still being put
  back, the next fix is skipped.
- **Words with a mark after a letter aren't auto-fixed** until a test shows how apps delete them;
  the shortcut converts them.
- **The result is checked:** Miftah re-reads the text before the cursor until it ends with the new
  word, for up to 250 ms (Latin compared ignoring case, for AutoCorrect). If it doesn't, it stops
  for that word (the engine resets); the shortcut can still convert it by hand.

## Consequences

- A fix takes the switch (2 to 28 ms measured) and one `SendInput`; the checks before and after
  can add up to a quarter of a second in a slow app. The clipboard is used only in listed apps.
- An app that refuses the keyboard switch gets no fix, and the keyboard may still switch late;
  pressing the shortcut converts the word by hand.
- A word the app changed on Space (Word's AutoCorrect capitalizing a sentence start) usually still
  matches, as case is ignored for Latin; any other change means no fix.
- An app that drops keystrokes but isn't listed can be left with part of the word; the check
  afterwards stops there, and such apps get added to the list.
- Before Auto mode ships, its manual checks cover the apps the test didn't (FR-8.3).
- The test program isn't kept in the repository; its results are recorded here.
