# 8. Auto mode swaps a word by replaying its keys

- Status: accepted; partly changed by [ADR 0009](0009-auto-mode-keeps-up-with-typing.md), under
  which keys typed before a fix goes out are carried into it instead of cancelling it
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
- **The test sent the Backspaces before the switch; the decided order sends them after it,** with
  the keys. Edge and Word took keys sent right after a switch every time (16 of 16), and the
  manual checks cover the order in more apps (FR-8.3).
- **These rules hold for every `Replace`:** an Auto-mode fix, and the shortcut's undo, convert or
  flip (F9).
  - **Checked before:** once the space has reached the app, Miftah re-reads the text before the
    cursor through UI Automation, for up to 250 ms, until it ends with the engine's `expect` at a
    word start. Latin letters are compared ignoring case, ASCII only, so the character count
    (and with it the number of Backspaces) can't change. Otherwise nothing is done and the engine
    drops the word. (ADR 0009: only the first letter's case may differ, unless Caps Lock is on.)
  - **No marks to delete or write past the first character:** a `Replace` whose `expect` or
    `text` has a combining mark anywhere but its first character isn't carried out, as deleting
    such text wasn't tested (a mark first was tested only right after a space, so a word that
    starts with one counts only there). The engine decides this before it changes any state, so a
    word it won't touch is simply kept. The word can be converted by selecting it and pressing
    the shortcut, which pastes over the selection with no Backspaces.
  - **Checked right before any `SendInput`:** the same window and focus window are in front, no
    Shift, Ctrl, Alt or Win is down, and, last of all, the engine's last word is still this one (no
    key came since). Ctrl or Alt would turn the Backspaces into deleting words or undoing. If
    anything fails, nothing is sent. For the shortcut (F9), Miftah first waits until its keys are released, as
    manual conversion does (ADR 0003, up to 1.5 s), and then checks.
  - **Any key the user presses before then cancels it.** (ADR 0009: the next word's keys go out
    with the fix instead; anything else still cancels it.) Nothing is held back or replayed on the
    user's behalf. Keys other programs send (auto-type, an on-screen keyboard) end the word too;
    Miftah's own keys carry a mark so the hook can tell them apart.
  - **Whatever stops a fix makes the engine drop that word** (a failed check, a refused switch, a
    skipped paste), so it never remembers a change that wasn't made. A word typed after it is
    kept, so a key that cancels one fix doesn't cost the next word too.
  - **The waiting and checking run on Miftah's worker thread,** never in the keyboard hook, which
    only tells the engine about each key and returns at once.
- **Replaying, for most apps:**
  1. Miftah asks the app to switch to the target keyboard and waits until the thread of the focus
     window it asked has it, for up to 200 ms. If it hasn't, nothing is sent.
  2. The check right before sending (above), plus Caps Lock off.
  3. One `SendInput` carries the Backspaces for `expect`, the same keys (with Shift sent for the
     keys of that layer) and a space.
- **Pasting, for apps known to drop sent keystrokes:** a data list (`data/paste-apps.json`),
  starting with Windows 11 Notepad, matched by the class of its edit control (`RichEditD2DPT`).
  Unlike replaying, there's no switch before sending:
  1. The user's clipboard is kept to put back. If the clipboard can't be opened, the fix is
     skipped.
  2. The check right before sending (above), without the keyboard switch. If it fails, the
     clipboard is put back.
  3. The new word is offered on the clipboard as manual conversion offers it (ADR 0003). With
     Caps Lock on (and the pause off), its letters are offered as the keys type them then. Setting
     the clipboard can take a while (another program may hold it), so the quick checks run once
     more after it, with no waiting: no Shift, Ctrl, Alt or Win down, the same windows, no menu,
     the same keys typed since, and the clipboard still holding the paste (a clipboard tool may
     have replaced it). One `SendInput` with the Backspaces and Ctrl+V follows straight after, so
     nothing comes between the last check and the send. Unlike the shortcut's paste, it doesn't
     wait for keys to be let go: a key typed meanwhile would land before the Backspaces. The
     keyboard switches once the app has read the paste (ADR 0007). The clipboard goes back once
     the app has taken it and the result is checked, however the fix ends, a panic included. Keys
     typed before the switch come out on the old keyboard; the screen check leaves that word as it
     shows (FR-8.5).
- **The result is checked:** Miftah re-reads the text before the cursor until it ends with the new
  word at a word start, for up to 250 ms, counted from when the paste was taken for listed apps
  (Latin compared as above). If it doesn't, it stops for that word: the engine drops it, and the
  word can be selected and converted with the shortcut. Once the user types on, the check ends:
  the fix went out in one batch ahead of their keys.

## Consequences

- A fix takes the switch (2 to 28 ms measured) and one `SendInput`; the checks before and after
  can add up to a quarter of a second in a slow app. The clipboard is used only in listed apps.
- In listed apps every fix takes the user's clipboard and puts it back, as the shortcut's paste
  does. Keeping it asks the app that copied to hand over every format, which can take a moment
  for a large image or spreadsheet range; formats Miftah can't keep (an app's private ones) are
  lost. Clipboard tools that log every change may list the put-back again. A Ctrl+V of the
  user's own within about a third of a second of a fix pastes the fix, as right after the
  shortcut's paste.
- An app that refuses the keyboard switch gets no fix, and the keyboard may still switch late. When
  replaying, a fix cancelled by the check right before sending also leaves the keyboard switched
  and the word as typed. Either way, selecting the word and pressing the shortcut converts it.
- A word the app changed on Space (Word's AutoCorrect capitalizing a sentence start) usually still
  matches, as case is ignored for Latin; any other change means no fix.
- An app that drops keystrokes but isn't listed can be left with part of the word; the check
  afterwards stops there, and such apps get added to the list.
- Before Auto mode ships, its manual checks cover the apps the test didn't (FR-8.3).
- The test program isn't kept in the repository; its results are recorded here.
