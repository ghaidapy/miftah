# Manual test checklist

Run before every release, on a clean Windows user profile with **US** and **Arabic (101)** keyboards.
Test apps: Notepad, Word, Edge or Chrome, Firefox, VS Code, Teams or WhatsApp Desktop. Do the
interface items in English and Arabic, and in Light, Dark and a Windows contrast theme. Details for
each ID are in [scenarios.md](scenarios.md).

## A · Install and first run

- [ ] S01 Installer runs with no admin prompt, adds a Start menu entry, shows the tray icon
- [ ] S02 First launch opens Home with "Check your keys"; Keyboard tab shows English (US) ⇄ Arabic (101)
- [ ] S03 With only one layout, the Keyboard tab explains how to add one and opens Windows settings
- [ ] S04 A second launch brings the window forward; no second process

## B · Manual conversion

- [ ] S10 `lvpfh` → `مرحبا`, keyboard switches to Arabic (every test app)
- [ ] S11 `اثممخ` → `hello`, keyboard switches to English (every test app)
- [ ] S17 Convert tab: numbers off (the default), `lvpfh 2026` → `مرحبا 2026`
- [ ] S18 Numbers on: `lvpfh 2026` → `مرحبا ٢٠٢٦`, then `١٢٣ اثممخ` → `123 hello`, by shortcut and in
      the Try it box
- [ ] S13 `hello اثممخ` → `اثممخ hello`, keyboard stays as it was
- [ ] S35 Convert tab: switch off → S10 converts and the keyboard stays; on again → it switches
- [ ] S10 in a hosted Store app (the search box in Windows Settings): converts; note whether the
      keyboard switches (ADR 0007)
- [ ] S10 then type at once: the first letters after the shortcut come out in Arabic
- [ ] S14 `ىهلاف` → `night`, and S15 `شلامث` → `able`
- [ ] S26 Words tab: English pack off → `ىهلاف` gives `nibt`; on again → `night`
- [ ] S27 My words: add `API`, then `lvpfh API` → `مرحبا API`
- [ ] S28 My words survive a restart; removing a word works; `my-words.json` appears only after the
      first change
- [ ] S19 Converting twice returns the original text (with Convert numbers on, numbers return in
      the keyboard's digits)
- [ ] S20 Shortcut with nothing selected: no change, one-time hint
- [ ] S20 Copy something first. In VS Code, with the cursor in a line and nothing selected, press
      the shortcut: the line isn't converted or pasted, and Ctrl+V still pastes what you copied.
      Then select one word and press it again: the word is converted. The same in Visual Studio
- [ ] S21 Clipboard fallback app: text converted, previous clipboard content restored
- [ ] S22 Short, long and multi-line selections in Notepad: whole result, nothing repeated, one
      Ctrl+Z undoes it, the clipboard still holds what you copied before, nothing new in Win+V
      history; on a web page (not in a field) nothing happens
- [ ] S22 Copy cells in Excel, convert a word in another app, paste in Excel: the cells paste;
      also in VS Code and a busy app, the converted text (not your old clipboard) is pasted
- [ ] S23 Holding Ctrl+Alt (or Space) up to 1.5 s: Miftah waits for release, no stray shortcut;
      held longer: nothing is sent, and the window says a key was held. With a custom shortcut
      (Ctrl+Shift+K), release Ctrl and Shift first and keep holding K: no `k` lands in the text
- [ ] S24 Admin app: the window opens with the message, nothing pasted
- [ ] S29 Windows Terminal, Git Bash, PuTTY: nothing sent (a running program keeps running), the
      window explains why

## C · Custom shortcut

- [ ] S30 Change to Ctrl+Shift+K: works immediately, old shortcut freed
- [ ] S31 A shortcut another running app holds (one set in a hotkey tool, say): message shown;
      Esc → the old shortcut works again
- [ ] S32 K alone, then Shift+K: "Add Ctrl, Alt or Win."; S36 Ctrl+V and Alt+F4 refused with their reason
- [ ] S33 Esc while recording cancels; so do Cancel, clicking another app, and closing the window
- [ ] While recording, pressing the current shortcut shows its keys instead of converting
- [ ] S34 Reset to default restores Ctrl+Alt+Space
- [ ] S37 Home → Miftah off: the shortcut converts nothing and reaches other apps again; the tray
      tooltip says paused; on again: it converts
- [ ] S38 Tray → Pause Miftah, then Resume Miftah: Home's switch follows with the window open; quit
      while paused and reopen: still off
- [ ] A custom shortcut survives a restart; Arabic UI: keys stay in left-to-right order

## D · Auto mode

- [ ] S48 Auto mode in Windows 11 Notepad: `lvpfh` + Space is pasted as `مرحبا`, the keyboard
      switches to Arabic after it, the clipboard is put back, and Win+V history doesn't show it
- [ ] S48 Copy some text first, then let a fix happen in Notepad: Ctrl+V still pastes your text.
      The same with an image and with a range of Excel cells: they come back (Excel's may take
      a moment). Known: a Ctrl+V within a third of a second of the fix pastes the fix
- [ ] S48 In Notepad, the shortcut right after a fix undoes it by a paste too: `lvpfh` comes back
      and My words lists it; pressed again, `مرحبا` again
- [ ] S48 In Notepad, type `lvpfh` + Space and the next word at full speed: the fix is pasted
      with what you typed meanwhile, or that word is left as it shows; nothing else is deleted
- [ ] S49 Auto mode in Word: a wrong word at the start of a sentence (capitalized by AutoCorrect)
      is still fixed; a word the app changed otherwise is left alone
- [ ] Auto mode in apps the FR-8.2 test didn't cover: Chrome, Teams, VS Code, Firefox, Gmail or
      Google Docs, a WPF app (e.g. Visual Studio Installer), a store app hosted by
      ApplicationFrameHost (the search box in Windows Settings), and with text suggestions on
- [ ] S40 `lvpfh` + Space → `مرحبا`, keyboard switches
- [ ] S42 In Word and Edge: `lvpfh` + Space → `مرحبا`; the shortcut → `lvpfh`, the keyboard back
      to English and `lvpfh` in My words; the shortcut again → `مرحبا`, out of My words
- [ ] S42 A word left as typed (`hello` on the English keyboard): the shortcut converts it to
      `اثممخ`; My words doesn't change
- [ ] S42 The shortcut after a click, after another shortcut (Ctrl+S) or after typing on: nothing
      changes; with no word typed yet, the hint to select text first shows the first time only
- [ ] S43 Click, Alt+Tab, shortcuts and arrows mid-word never delete other text
- [ ] S43 In Word, type `hello` + Space, tap Alt alone so the key tips show, then press the
      shortcut: nothing is converted and no ribbon command runs
- [ ] S45 Password fields in Edge, Chrome, Firefox and Windows dialogs: Auto mode pauses. On a
      sign-in page, on the English keyboard, type `lvpfh`, Space, `hello`, Space in the password
      field, then press Ctrl+Alt+Space: the keyboard doesn't switch. Only then reveal it (Edge's
      eye button; Firefox's right-click → Reveal Password; a site's own button makes it a plain
      field): `lvpfh hello` as typed. Then `lvpfh` + Space in the user name is fixed, and the
      keyboard switches to Arabic. Back on English (Win+Space), `hello`, Space and the shortcut in
      Notepad give `اثممخ`. Back on English again, the same steps in a Windows password box, such
      as a Wi-Fi network's
- [ ] S46 Switching to Manual, or turning Miftah off, removes the hooks: in Task Manager's Details
      tab, Miftah's thread count drops back; typing anywhere is unaffected
- [ ] Auto mode in Windows 11 Notepad: the shortcut still converts a selection
- [ ] Auto mode: Caps Lock on, a click mid-word, or Alt+Shift mid-word: the word is left as typed
- [ ] S40 where a word starts: the first word in an Edge and a Chrome text field, the first word of
      a Word document and of a Word table cell, and a word mid-line in Word and Outlook are fixed
- [ ] S43 Text typed by the on-screen keyboard or a password manager's auto-type is never fixed
- [ ] S40 Type `lvpfh` + Space and straight on at full speed (`lvpfh lvpfh lvpfh`): every word
      comes out `مرحبا`, with no half-English word in between
- [ ] S40 On the Arabic keyboard, `اثممخ` + Space, then at once Shift+`I` or `now`: `hello` and a
      capital `I` (or `now`); nothing before the word is ever deleted
- [ ] S49 Right after a fix: Alt+Shift, a lone Alt tap, or Ctrl+C. The fix is let go or goes out
      whole; nothing before the word is deleted, and nothing is typed into a menu
- [ ] S49 `x ` then `اثممخ` + Space and `b` straight after, a few times: the `x ` before the word is
      never touched (the fix is let go when `b` comes too early)
- [ ] S39 Caps Lock on, Auto mode: English capitals (`PDF`, `NASA`, a name) stay as typed; with
      Convert → Pause while Caps Lock is on turned off, `LVPFH` + Space → `مرحبا`
- [ ] S40 On the English keyboard, Arabic words with letters on punctuation keys: `g;` → `لك`,
      `;hk` → `كان`, `ugd;l` → `عليكم`, `fu]` → `بعد`; in Word, `tr'` → `فقط` (its smart quotes curl the `'`)
- [ ] S40 On the English keyboard, Arabic words known by their pieces: `pghg;` → `حلالك`,
      `,pghg;l` → `وحلالكم`, `g;jhf;l` → `لكتابكم`, `fl]vsj;l` → `بمدرستكم`, `,hgpghg` → `والحلال`
- [ ] S40 On a line `hello world`, press End, then Backspace five times, then type `lvpfh` + Space:
      it's fixed (`hello مرحبا`). Clearing a line with Backspace works the same. Backspace into a word
      (`hello`, Backspace, then `lvpfh`): left alone, as it's glued to `hell`
- [ ] S41 Shortest word to fix set to 1: `ه` typed for `i` becomes `i`; `id` stays `id`
- [ ] S41 `thigh;` stays, though its Arabic reading is `ف` + `أهلا` + `ك`; the typos `stod`, `sukn`,
      `drwn` and `afrid` stay. Known cost (ADR 0011): `shuld` becomes `ساعمي`
- [ ] S41 English with punctuation around it stays: `of.`, `hi,`, `yes;`, `don't`, `` `if ``; and
      initials: `J. K. Rowling`, `George W. Bush`, `H. G. Wells`; on the Arabic keyboard, `م/ أحمد`
- [ ] S40 In VS Code, which closes brackets and quotes as you type: on the English keyboard,
      `[d]` + Space → `جيد`, and `[ldg` + Space → `جميل`. Only what was typed changes; the `]` the
      editor added after the cursor may go too
- [ ] A refused Auto setting (make `settings.json` read-only, then change Mode): the select shows
      the stored choice again and the error shows; after making it writable, the change saves

## E · Interface

- [ ] S50 Arabic mirrors the whole window instantly, Arabic text in Calibri, Words tab counts in
      Arabic-Indic digits (١٥٠٬٠٠٠)
- [ ] S50 In Arabic, every tab and the tray menu: nothing overlaps or is cut off, switches turn on
      to the left, and the Keyboard tab names `العربية (مصر) – Arabic (101)` with its brackets
- [ ] S51 Keyboard tab keeps physical key order in Arabic
- [ ] S52 Language = System follows the Windows display language
- [ ] S53 Light, Dark and System themes switch instantly. In each, every box, list and button has an
      edge you can see easily; cards keep their soft edge
- [ ] S54 Windows contrast theme: contrast colors, visible icons, borders and focus; the hint in
      an empty Try it box is grey, not the color of typed text. With the window open and Miftah's
      Theme on System (Windows dark), try a dark and a light contrast theme, then None: the tab
      bar, the background and the cards all return to dark. Repeat with Theme on Light
- [ ] S55 Every control reachable by keyboard, focus ring visible
- [ ] S56 Narrator reads tab and control names in the current language
- [ ] S58 Closing the window keeps Miftah in the tray; reopening returns to the last tab
- [ ] S59 Words tab: English and Arabic packs with word count, source, license and a switch

## F · Performance and privacy

- [ ] S60 Idle in Manual mode with the window closed, a minute after start (after its update
      check): under 15 MB in Task Manager's Memory column (private memory), 0% CPU
- [ ] S61 WebView2 processes exit after closing the window
- [ ] S62 Process Monitor: writes only to `settings.json`, `my-words.json` and WebView2's profile
- [ ] S63 With update checks off: no network activity
- [ ] S64 `cargo bench -p miftah-core`: converting 1,000 characters well under 5 ms, and each
      word-pack lookup well under 50 µs

## G · Updates and delivery

- [ ] S70 Update from the previous release keeps settings: General and the tray offer Restart to
      update, and after it the new version runs, with Start with Windows as it was, the tab you
      had open, and one tray icon. No `Miftah-*-updater-*` folder is left in `%TEMP%` after the
      start after that
- [ ] S63 Check for updates automatically off: Miftah starts and its window opens without a network
      request (Resource Monitor's Network tab); Check now still checks
- [ ] S71 A tampered update is rejected: General says it couldn't install and offers it again,
      and the tray icon stays
- [ ] S72 `winget install Miftah.Miftah` installs the latest release
- [ ] S73 A first install asks "Start Miftah when you sign in to Windows?" and says Miftah checks
      for updates. No: General → Start with Windows is off. Yes: it's on, and signing in again
      starts Miftah in the tray with no window. A silent install (`/S`) doesn't ask and turns it
      on. Off, then sign in: it doesn't start, and Task Manager's Startup tab no longer lists it.
      Install again over it, and run a newer installer that uninstalls first: still off, and no
      question. With it on, a newer installer that uninstalls first asks again
- [ ] S73 Turn Miftah off in Task Manager's Startup tab: Miftah's switch shows off. Turn the switch
      on: Task Manager shows it on, and it starts at the next sign-in
- [ ] S74 Uninstall removes the app and its startup entry; `%APPDATA%\Miftah` (settings, My
      words) only when "Delete the application data" is ticked

## H · Errors and recovery

- [ ] S80 Damaged `settings.json`: backup kept, defaults loaded, notice on Home
- [ ] S81 Removing a paired layout from Windows: Keyboard tab warns and asks for a new pair
