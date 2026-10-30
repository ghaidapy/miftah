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

The test ran on Windows 11 (build 26200) with US and Arabic (101). For each app and method it
typed `x` and a word on the "wrong" keyboard like a user would, checked the screen through UI
Automation, swapped the word and read the result back. The words were `lvpfh` (مرحبا), `hgsghl`
(السلام), `Queen` typed on Arabic (it starts with a fatha) and `but` typed on Arabic (لاعف, a
لا key).

| Method                        | Notepad (Windows 11)              | Edge  | Word  |
| ----------------------------- | --------------------------------- | ----- | ----- |
| Replay the keys               | 20 of 27                          | 8 / 8 | 8 / 8 |
| Replay the keys, paced        | 12 of 20                          | –     | –     |
| Unicode characters in one go  | 2 of 7: Arabic came out as spaces | 8 / 8 | 8 / 8 |
| Unicode characters one by one | 1 of 7: spaces, repeated letters  | 8 / 8 | 8 / 8 |

- Windows 11 Notepad drops part of any keystrokes a program sends, even the test's own "user"
  typing (Shift, لا), and more so under load. Pacing the keys didn't help. The same app took a
  paste reliably in manual conversion (FR-5.1).
- Apps took the keyboard switch within 2 to 28 ms.
- One Backspace removed exactly one character everywhere, the fatha at the start of a word
  included; text before the word was never deleted.
- Edge stands in for the other Chromium apps (Chrome, Teams, VS Code).

## Decision

- **A fix replays the keys.** Once the space has reached the app, and the screen still shows the
  engine's `expect` with no key typed since (FR-8.1):
  1. Miftah asks the app to switch to the target keyboard and waits until the app's thread has it,
     for up to 200 ms. If it hasn't by then, nothing is sent and the word stays as typed.
  2. One `SendInput` carries the Backspaces for `expect`, the same keys and a space. The app types
     them on the right keyboard exactly as if the user had: لا, marks and any layout.
- **Apps known to drop sent keystrokes are a data list** (`data/paste-apps.json`), starting with
  Windows 11 Notepad. There the new word is pasted after the Backspaces, as manual conversion
  pastes (delayed rendering, kept out of clipboard history, the clipboard put back).
- **The result is checked:** Miftah reads the text before the cursor again. If it isn't the new
  word, it stops there for that word (the engine resets); the shortcut can still flip it by hand.
- **Unicode typing isn't used:** Windows 11 Notepad turns Arabic into spaces.
- Keys the user types while a fix is being sent are held back by the keyboard hook and sent right
  after it (FR-8.3), so they can't be deleted or mixed in.

## Consequences

- A fix takes about 20 ms plus one `SendInput`, and doesn't touch the clipboard outside the listed
  apps.
- The keyboard switch that F8 asks for is part of every fix; an app that refuses it gets no fix.
- In listed apps a fix uses the clipboard for a moment, as the shortcut does.
- An app that drops keystrokes but isn't listed can be left with part of the word; the check
  afterwards stops there, and the word can be fixed with the shortcut. Such apps get added to the
  list.
- The test program isn't kept in the repository; its results are recorded here.
