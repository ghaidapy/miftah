# User scenarios

These are Miftah's acceptance criteria. **By** says how each one is verified:

- **U**: automated test, named after the ID (for example `s14_lam_alef_reads_as_g_h`)
- **M**: manual check in [manual-test-checklist.md](manual-test-checklist.md), run before each release
- **D**: documented in the README

Flows are in [flows.md](flows.md).

## A · Install and first run

| ID  | Given → When                       | Then                                                                                                       | By  |
| --- | ---------------------------------- | ---------------------------------------------------------------------------------------------------------- | --- |
| S01 | Run `Miftah_0.1.0_x64-setup.exe`   | Installs for you only, with no admin prompt. Adds a Start menu entry and shows the tray icon.              | M   |
| S02 | First launch                       | The window opens on Home with "Check your keys". The Keyboard tab shows English (US) ⇄ Arabic (101).       | M   |
| S03 | Only one keyboard layout installed | The Keyboard tab explains how to add one and opens Windows Language settings. Conversion waits for a pair. | M   |
| S04 | Launch Miftah again while it runs  | The window comes to the front. No second copy starts.                                                      | M   |
| S05 | Unsigned installer                 | The README explains SmartScreen's "More info → Run anyway".                                                | D   |

## B · Manual conversion (default)

| ID  | Given → When                                                             | Then                                                                                                                                                                       | By  |
| --- | ------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --- |
| S10 | Select `lvpfh` → shortcut                                                | It becomes `مرحبا`, and the keyboard switches to Arabic.                                                                                                                   | U M |
| S11 | Select `اثممخ` → shortcut                                                | It becomes `hello`, and the keyboard switches to English.                                                                                                                  | U M |
| S12 | Select `hgsghl ugd;l` → shortcut                                         | It becomes `السلام عليكم`.                                                                                                                                                 | U   |
| S13 | Select `hello اثممخ` (mixed) → shortcut                                  | Each word flips: `اثممخ hello`. Split evenly between the two languages, so the keyboard stays as it was.                                                                   | U M |
| S14 | Select `ىهلاف` → shortcut                                                | It becomes `night`: لا is read as G+H because "night" is a word.                                                                                                           | U M |
| S15 | Select `شلامث` → shortcut                                                | It becomes `able`: لا is read as B.                                                                                                                                        | U M |
| S16 | Ambiguous لا where neither reading is a word                             | The one-key reading (B) is used.                                                                                                                                           | U   |
| S17 | Numbers off: `lvpfh 2026`                                                | `مرحبا 2026`                                                                                                                                                               | U M |
| S18 | Numbers on: `lvpfh 2026`, then `١٢٣ اثممخ`                               | `مرحبا ٢٠٢٦`, then `123 hello`                                                                                                                                             | U M |
| S19 | Convert, then convert the result again                                   | The original text comes back. With Convert numbers on, numbers come back in the keyboard's digits: `اثممخ 2026` → `hello 2026` → `اثممخ ٢٠٢٦`.                             | U M |
| S20 | Manual mode, nothing selected → shortcut                                 | Nothing changes. The first time, Miftah's window opens with a hint to select text first.                                                                                   | U M |
| S21 | An app without UI Automation text support                                | The clipboard fallback converts the text, and the clipboard holds what it had before.                                                                                      | U M |
| S22 | Any selection, long or with line breaks                                  | Replaced in one paste: one Ctrl+Z undoes it, no character is repeated or lost. Miftah's paste doesn't appear in Win+V history, and the clipboard holds what it had before. | U M |
| S23 | You're still holding Ctrl+Alt                                            | Miftah waits until you let go (up to 1.5 s), so no stray shortcut reaches the app. Still held after that: nothing is sent, and the window says a key was held.             | U M |
| S24 | Text in an app running as administrator                                  | Miftah's window opens and explains it can't convert there. Nothing is sent.                                                                                                | U M |
| S25 | Emoji or symbols on neither keyboard (😀 € ©)                            | Those characters stay unchanged.                                                                                                                                           | U   |
| S26 | Words tab: English pack off, then `ىهلاف`                                | It becomes `nibt`: with no word list, لا is read as one key. Back on, it's `night` again.                                                                                  | U M |
| S27 | Add `API` to My words, then convert `lvpfh API`                          | `مرحبا API`: a word in My words stays exactly as typed, in any case and with punctuation around it (`(api),`).                                                             | U M |
| S28 | Add or remove a word in My words, then restart Miftah                    | The list comes back as you left it. `my-words.json` is written only when the list changes; a damaged one is kept as `my-words.bak.json` and the Words tab says so.         | U M |
| S29 | Select text in Windows Terminal, Git Bash, PuTTY or a console → shortcut | Nothing is sent (no Ctrl+C, which would stop a running program); Miftah's window explains it doesn't convert in terminals.                                                 | U M |

## C · Shortcut, on/off and Convert settings

| ID  | Given → When                                                 | Then                                                                                                                                 | By  |
| --- | ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------ | --- |
| S30 | Home → Change → press Ctrl+Shift+K                           | Saved and working immediately. The old shortcut is freed.                                                                            | U M |
| S31 | Pick a shortcut another app already uses                     | "Windows or another app already uses this shortcut." Nothing is saved; the old one works again once recording ends.                  | U M |
| S32 | Press K alone, or Shift+K                                    | "Add Ctrl, Alt or Win." Nothing is saved. (Shift alone would take a capital letter from every app.)                                  | U   |
| S33 | Press Esc while recording                                    | Cancelled. Nothing changes.                                                                                                          | U M |
| S34 | Reset to default                                             | Back to Ctrl+Alt+Space.                                                                                                              | U M |
| S35 | Convert tab → Switch keyboard after converting off, then S10 | It becomes `مرحبا`; the keyboard stays as it was. On by default.                                                                     | U M |
| S36 | Pick Ctrl+V, Alt+F4 or Ctrl+Z                                | Refused with its reason: Miftah sends it itself, Windows needs it, or apps use it everywhere. Nothing is saved.                      | U   |
| S37 | Home → turn Miftah off                                       | The shortcut does nothing in Miftah and reaches other apps again; Home and the tray say Miftah is off. On again: the shortcut works. | U M |
| S38 | Tray → Pause Miftah, then Resume Miftah                      | Home's switch follows at once. The choice is kept after a restart.                                                                   | M   |

## D · Auto mode (opt-in)

| ID  | Given → When                                                                                                                                                                                                                                                                                                | Then                                                                                                                                                                                                                                                 | By  |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --- |
| S39 | Auto mode with Caps Lock on: type a word                                                                                                                                                                                                                                                                    | Left as typed. With Convert → Pause while Caps Lock is on turned off, it's fixed anyway (English comes out in capitals while Caps Lock is on).                                                                                                       | U M |
| S40 | Mode → Auto, then type `lvpfh` + Space, and type straight on                                                                                                                                                                                                                                                | It becomes `مرحبا`, and the keyboard switches to Arabic. Letters typed before the fix lands are typed again in Arabic with it (ADR 0009). Arabic letters on punctuation keys are fixed too: `g;` becomes `لك`, ``i`h`` becomes `هذا` (ADR 0010).     | U M |
| S41 | Correct words in either language                                                                                                                                                                                                                                                                            | Left untouched, unless the other reading is a far more common word: `ه` typed for `i` becomes `i` (ADR 0009). A word followed by punctuation (`of.`, `hi,`) stays unless the other reading is ten times more common: `uk;` becomes `عنك` (ADR 0010). | U   |
| S42 | After an auto-fix, press the shortcut with nothing selected                                                                                                                                                                                                                                                 | Your original word comes back and joins My words, so it won't be fixed again.                                                                                                                                                                        | U M |
| S43 | A click, Alt+Tab, a shortcut or an arrow key mid-word                                                                                                                                                                                                                                                       | The word buffer resets. Text elsewhere is never deleted.                                                                                                                                                                                             | U M |
| S44 | A wrong word followed by Enter                                                                                                                                                                                                                                                                              | Not fixed (the message is already sent). Documented.                                                                                                                                                                                                 | U D |
| S45 | Typing in a password field (Edge, Chrome, Windows dialogs)                                                                                                                                                                                                                                                  | Auto mode pauses there.                                                                                                                                                                                                                              | M   |
| S46 | Switch back to Manual, or turn Miftah off                                                                                                                                                                                                                                                                   | The keyboard and mouse hooks are removed; they come back only with Auto mode on and Miftah on.                                                                                                                                                       | M   |
| S47 | A word that's in My words                                                                                                                                                                                                                                                                                   | Never auto-fixed.                                                                                                                                                                                                                                    | U   |
| S48 | Auto mode in Windows 11 Notepad, which drops keys a program sends                                                                                                                                                                                                                                           | The fix is pasted, as the shortcut pastes; the keyboard switches after it and the clipboard is put back.                                                                                                                                             | M   |
| S49 | An app that ignores the keyboard switch, a word the app changed on Space, a Backspace, click, shortcut or keyboard switch before the fix is sent, a key typed meanwhile that types a mark or a different number of characters on the other keyboard (`b`: `لا`), or a fix that doesn't come out as expected | Nothing more is deleted: the word stays as the app shows it. The keyboard may switch anyway. Selecting the word and pressing the shortcut converts it.                                                                                               | U M |

## E · Interface

| ID  | Given → When                        | Then                                                                                                                                                                                                                    | By  |
| --- | ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --- |
| S50 | General → Language → العربية        | The whole window mirrors right-to-left at once, Arabic text in Calibri, no restart. Counts use Arabic-Indic digits (١٥٠٬٠٠٠); the key template still shows exactly what keys type, and version numbers stay as written. | U M |
| S51 | The Keyboard tab in Arabic          | The key template keeps physical key order.                                                                                                                                                                              | M   |
| S52 | Language = System on Arabic Windows | Miftah opens in Arabic.                                                                                                                                                                                                 | M   |
| S53 | Theme set to Light, Dark or System  | Switches instantly. System follows Windows.                                                                                                                                                                             | M   |
| S54 | Turn on a Windows contrast theme    | Contrast colors are used. Icons, borders and focus rings stay visible.                                                                                                                                                  | M   |
| S55 | Use only the keyboard               | Every tab, control and the recorder is reachable, with a visible focus ring.                                                                                                                                            | M   |
| S56 | Narrator on                         | Tab and control names are read in the current language.                                                                                                                                                                 | M   |
| S57 | Every build                         | Every string exists in both `en.json` and `ar.json`.                                                                                                                                                                    | U   |
| S58 | Close the window                    | Miftah stays in the tray. Opening it again returns to the last tab.                                                                                                                                                     | M   |
| S59 | Open the Words tab                  | Each word pack shows its name, word count, source and license, with an on/off switch.                                                                                                                                   | M   |

## F · Performance and privacy

| ID  | Given → When                     | Then                                                                                      | By  |
| --- | -------------------------------- | ----------------------------------------------------------------------------------------- | --- |
| S60 | Manual mode, window closed, idle | Under 15 MB of private memory (Task Manager's Memory column), 0% CPU, no keyboard hook.   | M   |
| S61 | Close the window                 | WebView2 processes exit within seconds.                                                   | M   |
| S62 | A week of normal use             | Only `settings.json` and `my-words.json` in Miftah's folder, plus WebView2's own profile. | M   |
| S63 | Update checks off                | Miftah makes no network requests at all.                                                  | M   |
| S64 | Benchmarks                       | Converting 1,000 characters takes under 5 ms; Auto mode spends under 50 µs per key.       | U   |

## G · Updates and delivery

| ID  | Given → When                              | Then                                                                                     | By  |
| --- | ----------------------------------------- | ---------------------------------------------------------------------------------------- | --- |
| S70 | A newer release is published              | General tab and tray say "Restart to update". After restart: new version, same settings. | M   |
| S71 | An update file with a bad signature       | Rejected. The current version keeps running.                                             | M   |
| S72 | `winget install Miftah.Miftah`            | Installs the latest release.                                                             | M   |
| S73 | Start with Windows on, then sign in again | Miftah starts quietly in the tray. Turning it off removes it.                            | M   |
| S74 | Uninstall                                 | The app is removed. Settings are removed only if you tick the box.                       | M   |

## H · Errors and recovery

| ID  | Given → When                                     | Then                                                                                                     | By  |
| --- | ------------------------------------------------ | -------------------------------------------------------------------------------------------------------- | --- |
| S80 | `settings.json` is damaged                       | Kept as `settings.bak.json`, defaults loaded, a notice on Home.                                          | U M |
| S81 | A layout from your pair was removed from Windows | The Keyboard tab warns and asks for a new pair.                                                          | M   |
| S82 | A word pack is missing or damaged                | Conversion still works (لا falls back to B). The Words tab says why. Auto mode is off for that language. | U   |
| S83 | An internal error during a shortcut or keystroke | Caught. Nothing more is sent, the clipboard is put back, and Miftah keeps running.                       | U   |
