# Flows

Every behaviour of Miftah, as diagrams. Scenario IDs (S10, S42, …) in
[scenarios.md](scenarios.md) refer back to these flows. GitHub renders the Mermaid diagrams.

- [Architecture](#architecture)
- [F1 Startup](#f1-startup)
- [F2 Window and tray](#f2-window-and-tray)
- [F3 Manual conversion](#f3-manual-conversion)
- [F4 Manual conversion, step by step](#f4-manual-conversion-step-by-step)
- [F5 Convert algorithm](#f5-convert-algorithm)
- [F6 Shortcut recorder](#f6-shortcut-recorder)
- [F7 Auto mode: every key](#f7-auto-mode-every-key)
- [F8 Auto mode: the word decision](#f8-auto-mode-the-word-decision)
- [F9 Auto mode: shortcut with nothing selected](#f9-auto-mode-shortcut-with-nothing-selected)
- [Auto engine states](#auto-engine-states)
- [F10 Language and theme](#f10-language-and-theme)
- [F11 Updates](#f11-updates)
- [F12 Errors and recovery](#f12-errors-and-recovery)
- [F13 Git workflow](git-workflow.md)
- [F14 Release pipeline](#f14-release-pipeline)

## Architecture

One small process. The conversion logic is pure Rust with no Windows calls. Windows-specific code
lives in one platform layer, and the UI exists only while the window is open.

```mermaid
flowchart LR
  subgraph WIN["Windows"]
    HK["RegisterHotKey"]
    UIA["UI Automation"]
    CB["Clipboard"]
    SI["SendInput"]
    KL["Keyboard layouts"]
    LL["Low-level hook (Auto mode only)"]
  end
  subgraph APP["miftah.exe (Tauri 2)"]
    PL["platform/win (Rust): hotkey, selection, input, layouts, hook, focus"]
    CORE["miftah-core (pure Rust): keymap, convert, score, auto engine, digits"]
    SET["settings + commands + tray + updater"]
    UI["UI (Svelte), loaded only while the window is open"]
  end
  PACKS[("packs/en, packs/ar: manifest.json + words.fst")]
  CFG[("%APPDATA%/Miftah: settings.json, my-words.json")]
  HK --> PL
  UIA --> PL
  CB --> PL
  PL --> SI
  KL --> PL
  LL --> PL
  PL --> CORE
  CORE --> PACKS
  SET --> CFG
  UI --> SET
  SET --> PL
```

## F1 Startup

```mermaid
flowchart TD
  ST(["Launch Miftah: from the Start menu, or at sign-in when Start with Windows is on (S73, ADR 0013)"]) --> SI{"Already running?"}
  SI -->|yes| FOCUS["Bring the existing window to the front"] --> X(["This copy exits"])
  SI -->|no| CFG{"settings.json valid?"}
  CFG -->|missing| DEF["Create defaults: Manual mode, Ctrl+Alt+Space"] --> PACKS
  CFG -->|corrupt| BAK["Keep a copy as settings.bak.json, load defaults, show a notice"] --> PACKS
  CFG -->|valid| PACKS["Memory-map the word packs"]
  PACKS --> OFF{"Miftah turned off? (FR-6.2)"}
  OFF -->|"yes: the shortcut stays free for other apps"| MODE
  OFF -->|no| HK["Register the shortcut"]
  HK --> HKOK{"Registered?"}
  HKOK -->|no| HKWARN["Tray badge + Home message: shortcut taken, pick another"] --> MODE
  HKOK -->|yes| MODE{"Mode = Auto?"}
  MODE -->|"yes, and Miftah is on"| HOOK["Start the keyboard and mouse hooks on their own thread"] --> TRAY
  MODE -->|no| TRAY["Show tray icon"]
  TRAY --> FIRST{"First run?"}
  FIRST -->|yes| WINO[["F2 Open window on Home: Check your keys"]] --> IDLE
  FIRST -->|no| IDLE(["Idle in tray: no hook in Manual mode, no timers"])
```

## F2 Window and tray

```mermaid
flowchart LR
  T(("Tray icon")) -->|"left-click or Open Miftah"| OPEN["Create window, load UI"]
  L2(["Second launch"]) --> OPEN
  OPEN --> TAB["Show last tab, apply language + theme"]
  TAB --> USE{"You"}
  USE -->|"change a setting"| SAVE["Apply instantly + save settings.json"] --> USE
  USE -->|"close the window"| CLOSE["Destroy window, WebView2 exits, memory freed"] --> T
  T -->|"menu: Mode, Pause or Resume"| QUICK["Apply without opening the window"]
  T -->|"menu: Quit"| QUIT(["Unregister shortcut, remove hook, exit"])
```

## F3 Manual conversion

```mermaid
flowchart TD
  HK(["Shortcut pressed"]) --> EN{"Miftah on?"}
  EN -->|no| NOP(["Nothing happens"])
  EN -->|yes| REL["Wait until no key is down: the shortcut's, whichever it is, and any other (max 1.5 s; still held: send nothing, say a key was held)"]
  REL --> ADM{"Target app runs as administrator?"}
  ADM -->|yes| ADMSG["Message: can't convert text in admin apps"] --> NOP
  ADM -->|no| TERM{"A terminal window?"}
  TERM -->|yes| TERMSG["Message: Miftah doesn't convert in terminals"] --> NOP
  TERM -->|no| KB{"Two keyboards chosen?"}
  KB -->|no| KBMSG["Message: choose your keyboards first"] --> NOP
  KB -->|yes| UIA{"Read the selection with UI Automation"}
  UIA -->|"got text"| CORE[["F5 Convert the text"]]
  UIA -->|"failed (hung app)"| FAIL["Message: couldn't replace the text"] --> NOP
  UIA -->|"empty selection"| EMPTY
  UIA -->|"not supported by this app"| CB["Save clipboard, send Ctrl+C, wait for the copy (max 300 ms)"]
  CB --> CBT{"Got text, and not a whole line that VS Code or Visual Studio copied with nothing selected (they mark it)?"}
  CBT -->|yes| CORE
  CBT -->|no| EMPTY{"Auto mode with a last word?"}
  EMPTY -->|yes| F9[["Put your clipboard back if it was used, then F9 Undo or convert the last word"]]
  EMPTY -->|no| HINT["First time only: hint to select text first"] --> RESTORE
  CORE --> DIFF{"Anything to change?"}
  DIFF -->|no| RESTORE
  DIFF -->|yes| PASTE["Save the clipboard, paste the result over the selection (kept out of clipboard history)"] --> SW
  SW{"Switch keyboard after converting? (Convert tab, on by default)"}
  SW -->|yes| LANG["Ask the app to switch to the keyboard most of the result was converted into (an even split keeps it)"] --> RESTORE
  SW -->|no| RESTORE["Put your original clipboard back if it was used"] --> DONE(["Done"])
```

## F4 Manual conversion, step by step

```mermaid
sequenceDiagram
  actor U as You
  participant A as App (e.g. Teams)
  participant M as Miftah
  participant W as Windows
  U->>A: select "lvpfh"
  U->>W: Ctrl+Alt+Space
  W->>M: WM_HOTKEY
  M->>W: wait until every key is up
  M->>A: UI Automation, read the selected text
  A-->>M: "lvpfh"
  M->>M: convert with your key map + word packs
  M->>W: save the clipboard, offer "مرحبا" on it, Ctrl+V
  A->>M: read the clipboard (Windows asks Miftah for the text)
  M->>A: switch your keyboard to Arabic (WM_INPUTLANGCHANGEREQUEST)
  W->>A: the selection is replaced
  M->>W: put the clipboard back (no sooner than 300 ms after Ctrl+V)
  Note over U,A: About a tenth of a second; the clipboard is back a moment later. Keep typing in Arabic.
```

## F5 Convert algorithm

```mermaid
flowchart TD
  IN(["Text"]) --> TOK["Split into words and spaces. Words in My words stay as typed"]
  TOK --> DIR["Each word: Arabic letters go to English, Latin letters go to Arabic. Words without letters follow the majority"]
  DIR --> W{"Next word"}
  W --> REV["Find the key behind each character (source layout's reverse map)"]
  REV --> AMB{"Ambiguous part, e.g. لا = B or G+H?"}
  AMB -->|no| ONE["One key sequence"]
  AMB -->|yes| MANY["Every reading (max 64)"]
  ONE --> RENDER["Type those keys in the target layout"]
  MANY --> RENDER
  RENDER --> PICK{"More than one candidate?"}
  PICK -->|no| DIG
  PICK -->|yes| SCORE["Keep the reading the target keyboard's word pack knows (the pack of the letters it types, if on), the most common first. None known: fewest keys"]
  SCORE --> DIG{"Convert numbers on?"}
  DIG -->|yes| NUM["0-9 to ٠-٩ toward Arabic, ٠-٩ and ۰-۹ to 0-9 toward English"] --> NEXT
  DIG -->|no| NEXT{"More words?"}
  NEXT -->|yes| W
  NEXT -->|no| OUT(["Join. Characters on neither keyboard stay unchanged"])
```

## F6 Shortcut recorder

```mermaid
flowchart TD
  C(["Home: Change"]) --> LET["Let the current shortcut go, so its keys reach the window"]
  LET --> REC["Recording: press the new shortcut. Esc, Cancel or leaving the window cancels"]
  REC --> K{"Keys pressed"}
  K -->|"Esc, Cancel, window left or closed"| CANCEL(["Cancelled: the current shortcut is taken back"])
  K -->|"modifiers only"| REC
  K -->|"no Ctrl, Alt or Win (Shift alone would take capitals)"| R1["Message: add Ctrl, Alt or Win"] --> REC
  K -->|"Ctrl+C, Ctrl+V (Miftah sends them)"| R2["Message: Miftah uses this one"] --> REC
  K -->|"Ctrl+Z, Ctrl+S, Ctrl+Tab and others apps use everywhere (data list)"| R5["Message: apps use this one"] --> REC
  K -->|"Alt+Tab, Alt+F4 and others Windows needs (data list)"| R3["Message: Windows needs this one"] --> REC
  K -->|valid| TRY["Take the new shortcut from Windows"]
  TRY --> OK{"Taken?"}
  OK -->|"no: Windows or another app has it"| R4["Message: already in use"] --> REC
  OK -->|yes| SAVED(["Saved, works immediately"])
  RESET(["Home: Reset (shown when not the default)"]) --> TRY2["Take Ctrl+Alt+Space, then let the current one go"]
  TRY2 --> OK2{"Taken?"}
  OK2 -->|"no: Windows or another app has it"| R6(["Message: already in use. The current one stays"])
  OK2 -->|yes| SAVED
```

While Miftah is off (FR-6.2), recording doesn't take the shortcut back when it ends, and a new
shortcut is only checked for being free, then let go again until Miftah is turned on.

## F7 Auto mode: every key

Runs only while Auto mode is on and Miftah is on: the hooks start and stop with them, and nothing
else watches typing. A mouse click, pressing Caps Lock, a keyboard outside your two, or Alt tapped
alone (menu mode, Office's key tips) also stop the word; whether Caps Lock is on is asked of the
app when a fix is carried out (F8, S39). The hook only tells the engine about each key and
returns at once: what it decides with is prepared whenever the settings change, never in the
hook. Any fix is carried out on Miftah's worker thread (ADR 0008). Keys typed while a fix is on
its way go out with it (ADR 0009).

A shortcut (a key pressed with Ctrl, Alt or Win) ends the word, but sets the last word aside: if
it was Miftah's own shortcut, F9 finds the word there. The same shortcut again (the same key
with the same modifiers), held down, keeps it aside; any other key, click or shortcut drops it.
The hook doesn't need to know which key combination Miftah's shortcut is.

Password fields aren't looked for here: a fix asks UI Automation about the focused field right
before it goes out, before reading anything there (F8, S45, ADR 0012).

```mermaid
flowchart TD
  K(["Key event from the hook"]) --> INJ{"Sent by a program?"}
  INJ -->|"by Miftah"| PASS(["Let it through"])
  INJ -->|"by another program (auto-type, an on-screen keyboard)"| RST
  INJ -->|"no, typed"| MOD{"Shift, Ctrl, Alt or Win?"}
  MOD -->|yes| TRK{"Alt let go, pressed with no Shift, Ctrl or Win held and no other key or click since? (a lone tap: menu mode, or Office's key tips, which menu mode doesn't show)"}
  TRK -->|yes| RST
  TRK -->|no| PASS
  MOD -->|no| UP{"Key released?"}
  UP -->|yes| PASS
  UP -->|no| FG{"Different window or focus than the last key?"}
  FG -->|yes| R1["Reset word buffer + last word"] --> CLS
  FG -->|no| CLS{"Which key?"}
  CLS -->|"a shortcut (Ctrl, Alt or Win held), Miftah's included"| ASIDE["End the word, setting the last word aside for Miftah's shortcut (F9), unless its fix is on its way. The same shortcut again keeps it; anything else drops it"] --> PASS
  CLS -->|"a key in your key map"| KB{"Same keyboard as the rest of the word?"}
  KB -->|yes| ADD["Add it to the word buffer"] --> PASS
  KB -->|"either of your two, while the last word's fix is on its way"| CARRY["Add it: the fix types it again on its keyboard (ADR 0009)"] --> PASS
  KB -->|"no, or not one of your two"| SKIP["Skip this word: its screen text is uncertain"] --> PASS
  CLS -->|Backspace| BS{"Buffer empty?"}
  BS -->|no| POP["Remove the last key; a key that typed several characters (لا) skips the word"] --> PASS
  BS -->|"right after a word"| REOPEN["The word is typed on, as it shows. A fix of it not yet sent stops, and then the word is skipped"] --> PASS
  BS -->|"after keys typed while the last word's fix is on its way"| SKIPF["Skip this word: what shows is uncertain"] --> PASS
  BS -->|"yes"| FRESH["Nothing to take back: it deleted text Miftah didn't see. The next word is decided as usual, and the screen check makes sure it starts at a word start"] --> PASS
  CLS -->|Space| EVAL[["F8 Decide on the word"]] --> PASS
  CLS -->|"Caps Lock, Enter, Tab, Esc, arrows, Home, End, Delete, other"| RST["Reset word buffer + last word"] --> PASS
```

## F8 Auto mode: the word decision

```mermaid
flowchart TD
  S(["Space pressed, a word typed on one of your two keyboards"]) --> R["typed = keys in that layout, other = keys in the other layout"]
  R --> NE{"Every key types something on both keyboards?"}
  NE -->|no| KEEP
  NE -->|yes| LEN{"other is at least the shortest-word setting (default 2)?"}
  LEN -->|no| KEEP
  LEN -->|yes| MY{"typed is in My words?"}
  MY -->|yes| KEEP
  MY -->|no| C1{"typed reads as a word? Its letters, without punctuation before or after them, are a known word; or it's a single letter with punctuation (g; typed for لك), punctuation alone, or letters joined by punctuation whose parts are all known (i`h typed for هذا, k,v), ADR 0010. A form known by its pieces counts too (ADR 0011). With punctuation typed with Shift (، / on Arabic), as the packs split it, as before"}
  C1 -->|yes| FAR{"other is a known word at least 1,000 times more common (ه typed for i, ADR 0009)? 10 times when typed has punctuation before or after its letters (uk; typed for عنك); more common than its rarest part, or than rank 5,000 when every part is more common, when typed is a single letter with punctuation, punctuation alone or joined letters (ADR 0010)"}
  FAR -->|no| KEEP
  FAR -->|yes| SC
  C1 -->|no| SC{"other is only letters of its own script, not starting with a haraka nor holding a tatweel? (A. would read as ز, ADR 0010)"}
  SC -->|no| KEEP
  SC -->|yes| C2{"other is a known word? A form the pack doesn't hold counts when it's pieces around a listed word of 4 letters or more among the 50,000 most common (pghg; typed for حلالك, حلال + ك), ranked just past the list (ADR 0011)"}
  C2 -->|no| KEEP
  C2 -->|yes| MK{"A mark past the first character, in typed or other?"}
  MK -->|yes| KEEP
  MK -->|no| PWD{"On Miftah's worker, before anything there is read: Pause in password fields on, and UI Automation says the field with the focus is a password field, or can't tell? (S45, ADR 0012)"}
  PWD -->|yes| RSET
  PWD -->|no| CAPS{"Caps Lock on in the app, or can't be read, and Pause while Caps Lock is on? (S39)"}
  CAPS -->|yes| RSET
  CAPS -->|no| CHK{"On Miftah's worker, within 250 ms: the text before the cursor ends with typed + space at a word start, then the keys typed since (or the start of them)? Capitals past the first letter count unless Caps Lock is on; a typed ' may show curly (Word). Only the next word's keys came since?"}
  CHK -->|no| RSET(["Do nothing, drop that word (a word typed since is kept)"])
  CHK -->|yes| PA{"App on the paste list (Windows 11 Notepad)? (ADR 0008)"}
  PA -->|yes| OFFER["Keep your clipboard to put back"]
  OFFER -->|"it can't be opened"| RSET
  OFFER --> REP{"Right before sending: Shift alone waited out (Ctrl, Alt or Win stops it), same window and focus, not in menu mode (Alt tapped), and last, only the next word's keys since, none of a length that depends on the keyboard?"}
  REP -->|no| BACK(["Put the clipboard back, do nothing, drop that word"])
  REP -->|yes| FIXP["other + space + those keys read on the new keyboard go on the clipboard (with Caps Lock on, as the keys type them then). After the last check, one SendInput: Backspaces for typed + space + the keys typed since, and Ctrl+V. Switch keyboard once the app has read it. Your clipboard goes back once the app has taken it and the result is checked, or as soon as the fix stops. Keys typed before the switch come out on the old keyboard, and the screen check leaves that word as it shows"]
  PA -->|no| SWK{"App switched to the other keyboard within 200 ms?"}
  SWK -->|no| RSET
  SWK -->|yes| RE{"Right before sending: Shift alone waited out (Ctrl, Alt or Win stops it), same window and focus, the app still on the new keyboard and not in menu mode (Alt tapped), and last, only the next word's keys since, none of a length that depends on the keyboard (b: لا)?"}
  RE -->|no| RSET
  RE -->|yes| FIX["One SendInput on the new keyboard: Backspaces for typed + space + the keys typed since, the same keys, a space, the keys typed since"]
  FIXP -->|"with the clipboard set: no Shift, Ctrl, Alt or Win down, the same windows, no menu, the same keys since, the paste still on the clipboard? If not"| BACK
  FIXP -->|"Windows took only part of it: keys left down are let go; once V went down, the app's read is waited for and the keyboard switches"| UNSURE
  FIXP --> AFT
  FIX --> AFT{"Within 250 ms (from the paste being taken, for listed apps) the text before the cursor ends with other + space + the keys typed again at a word start, or you typed on?"}
  AFT -->|no| UNSURE(["Stop: drop that word, and skip a word typed since (what shows is unknown)"])
  FIX -->|"Windows took only part of it: keys left down are let go"| UNSURE
  AFT -->|yes| REC1
  REC1["Remember last word: auto-fixed"]
  KEEP["Remember last word: unchanged"]
```

## F9 Auto mode: shortcut with nothing selected

```mermaid
flowchart TD
  HK(["Shortcut, nothing selected, Auto mode"]) --> LW{"Did the shortcut's own key set the last word aside (F7), with nothing since? Only that word: never one typed after it"}
  LW -->|no| NOP(["Nothing happens; the first time ever, the hint to select text first"])
  LW -->|yes| MK9{"Text to delete or type has a mark past its first character? (ADR 0008)"}
  MK9 -->|yes| SEL(["Nothing happens: select the word and press the shortcut; the first time ever, the hint to select text first"])
  MK9 -->|no| WAS{"How was it last changed?"}
  WAS -->|"auto-fixed"| UNDO["Restore what you typed, add it to My words, switch keyboard back"]
  WAS -->|"unchanged"| CONV["Convert it now, switch keyboard"]
  WAS -->|"by this shortcut"| FLIP["Flip back. An undone fix: My words holds the typed word whenever it shows"]
  UNDO --> T["Carried out on the worker with F8's checks and steps (ADR 0008), pasted in apps on the paste list, once the shortcut's keys are released, in the windows where it was pressed. Caps Lock doesn't pause it: it's your choice. A password field does, with the pause on (S45). My words changes only once the screen shows the result. Remember: changed by shortcut"]
  CONV --> T
  FLIP --> T
```

## Auto engine states

The exact spec `miftah-core::auto` implements. A reset is a mouse click, a window change, a
navigation key, Enter, Tab, Esc, a lone Alt tap, or another shortcut. Leaving Auto mode removes
the hook entirely. Skip means the engine can't be sure what's on screen, so it fixes nothing until
the next word.

```mermaid
stateDiagram-v2
  [*] --> Empty
  Empty --> Typing: key on one of your two keyboards
  Typing --> Typing: key on the same keyboard, or Backspace with more than 1 key
  Typing --> Empty: Backspace on the last key
  Typing --> Skip: key on another keyboard, Backspace into a key that typed several characters, or the fix of the word it reopened stopped
  Typing --> AfterWord: Space, kept
  Typing --> AfterFix: Space, auto-fixed
  AfterWord --> Empty: a shortcut's key (the word is set aside for Miftah's shortcut)
  AfterFix --> Empty: a shortcut's key (set aside once the fix showed; while it's on its way, the word is dropped, and the fix is let go if not yet sent, or stays, unconfirmed, if sent)
  Toggled --> Empty: a shortcut's key (set aside)
  Empty --> Toggled: Miftah's shortcut right after its key set the word aside: convert, undo + My words, or flip back
  AfterWord --> Typing: key
  AfterFix --> Typing: key, once the fix went out
  AfterFix --> Following: key while the fix is on its way
  Following --> Following: key on either of your two keyboards
  Following --> Typing: the fix went out (its keys show on its keyboard), or it stopped with every key on one keyboard
  Following --> Skip: Backspace, the fix stopped with keys on both keyboards, or it went out but didn't show as expected
  Following --> Empty: Space or reset
  Toggled --> Typing: key
  Empty --> Empty: Backspace (it deleted text the engine didn't see; the screen check covers the next word)
  AfterWord --> Typing: Backspace (the word, as it shows)
  AfterFix --> Typing: Backspace (the word, as it shows)
  Toggled --> Typing: Backspace (the word, as it shows)
  Skip --> Empty: Space or reset
  AfterWord --> Empty: Space again, or reset
  AfterFix --> Empty: Space again, or reset
  AfterFix --> Empty: the fix stopped (the word is dropped)
  Toggled --> Empty: the flip stopped (the word is dropped)
  Toggled --> Empty: Space again, or reset
  Typing --> Empty: reset
```

A fix carries the exact text it expects before the cursor (the word and its space); the app
checks it on screen before deleting anything, and does nothing if it differs. Undoing a fix puts
the word you typed in My words; flipping back takes it out, and it goes back in whenever the typed
word shows again. My words changes only once the screen shows the result: if you type on before it
does, the change goes out with your keys, unconfirmed, and My words stays as it was. So, rarely, a
word you undid is fixed again next time, or a word you flipped back stays in My words. Pressing the
shortcut again while its change is on its way does nothing: its key drops the word. A word the
shortcut changed keeps that choice when you edit it after a Backspace: Space doesn't fix it back.
The engine works with the keys pressed, so a fix or an undo types exactly what those keys type on
the other keyboard (FR-8.1). Following is a word typed while the last word's fix is on its way:
the fix deletes its keys and types them again on its own keyboard (ADR 0009).

## F10 Language and theme

```mermaid
flowchart TD
  CH(["Setting changed, or Windows changed"]) --> LQ{"Language setting"}
  LQ -->|System| SYS["Windows display language: Arabic if ar, else English"]
  LQ -->|"English or العربية"| PICK["Use that language"]
  SYS --> APPLY
  PICK --> APPLY["Set lang + dir (rtl for Arabic), load strings and digits, update tray menu. A name or message filled into a sentence keeps its own direction (Arabic (101) its brackets)"]
  APPLY --> TQ{"Windows contrast theme on?"}
  TQ -->|yes| HC["Contrast colors, no Mica or shadows, icons in text color, a hint in the theme's grey text"]
  TQ -->|no| TH{"Theme setting"}
  TH -->|System| FOLLOW["Follow Windows light or dark"]
  TH -->|"Light or Dark"| FIXED["Use that theme"]
  FOLLOW --> ACC["Miftah's neon green accent, with black text on it (ADR 0006). Text reads at 4.5:1 or more on its background; control edges, switches and the focus ring stand out at 3:1 (S53)"]
  FIXED --> ACC
  HC --> DONE(["Applied"])
  ACC --> DONE
```

## F11 Updates

```mermaid
flowchart TD
  T(["Miftah starts, or its window opens and no check has worked for a day: no timer (ADR 0014)"]) --> ON{"Check automatically on? (never by itself in a development build)"}
  ON -->|no| MAN(["No network request unless you press Check now or Restart to update (S63)"])
  ON -->|yes| GET["One HTTPS request: latest.json on GitHub Releases"]
  MAN -.-> GET
  GET -->|"fails, or no data for 30 s"| FAIL(["Couldn't check, in General; opening the window asks again unless a check worked in the last day"])
  GET --> NEW{"Newer version?"}
  NEW -->|no| OK(["Up to date"])
  NEW -->|yes| READY["General tab + tray: Restart to update (S70); only its details are kept"]
  READY --> RS{"Restart now?"}
  RS -->|later| REM(["The offer stays in the General tab and the tray"])
  RS -->|yes| DL["Download the installer (a few seconds; no data for 30 s fails)"]
  DL --> SIG{"Downloaded, and signature valid?"}
  SIG -->|no| REJ(["Keep the current version with its tray icon; General says it couldn't install and offers it again (S71)"])
  SIG -->|yes| INST["Save the remembered tab, hide the tray icon, passive per-user install (/UPDATE): settings and Start with Windows kept"] --> RUN(["New version running; its starts remove the updater's leftover folder in %TEMP%"])
```

## F12 Errors and recovery

None of these crash Miftah or block typing.

| Situation                                        | What Miftah does                                                                                                                |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------- |
| `settings.json` damaged                          | Keeps it as `settings.bak.json`, loads defaults, and shows a notice on Home.                                                    |
| `my-words.json` damaged                          | Keeps it as `my-words.bak.json`, starts My words empty, and says so on the Words tab.                                           |
| A layout from your pair was removed from Windows | The Keyboard tab warns you and asks for a new pair. Conversion pauses until you pick one.                                       |
| Word pack missing or damaged                     | Conversion still works and لا falls back to B. Auto mode is off for that language; the Words tab says why.                      |
| Shortcut taken by another app                    | Home says so (FR-5.1). FR-6 adds a tray badge and a prompt to pick another (F6).                                                |
| Target app runs as administrator                 | "Miftah can't convert text in apps running as administrator." Nothing is sent.                                                  |
| Shortcut pressed in a terminal                   | Nothing is sent; the window explains why (S29).                                                                                 |
| Clipboard busy (another app holds it)            | Retries briefly, then gives up and puts your clipboard back. Still busy after a second: it keeps the result.                    |
| Internal error in a shortcut or key handler      | Caught: nothing more is sent, your clipboard is put back, and Miftah keeps running. Logged only if you turned the error log on. |

## F14 Release pipeline

```mermaid
flowchart LR
  FB["feature/FR-n-name"] --> DEVB["feature/FR-n-name-dev"] --> PRD{"PR to dev: CI (lint, types, tests) and an independent review"}
  PRD -->|pass| DEV["dev"] --> DB["A tryout installer and a short list to try"]
  DB --> QA{"You approve on dev?"}
  QA -->|"no, fix on the feature branch"| FB
  QA -->|yes| PRM{"PR feature to main, CI"}
  PRM -->|"pass, squashed: its title is the release note"| MAIN["main"] --> RP["release-please keeps a version + changelog PR open; its CI runs once approved"]
  RP --> OK{"Your OK to release?"}
  OK -->|yes| TAG["Merge it: tag vX.Y.Z + draft release"]
  TAG --> TA["tauri-action: build, sign, attach installer + .sig + latest.json (pointed at the download link)"]
  TA --> PUB["Publish the release, marked latest, its notes linking the code signing policy"]
  PUB --> WG["PR to winget-pkgs (S72)"]
  PUB --> APPS["Installed copies update (F11)"]
```
