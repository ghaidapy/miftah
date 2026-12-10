# Performance

A first benchmark of Miftah, run on 9 December 2026 (UTC) on one Windows 11 laptop. It measured
memory, CPU, startup, the conversion engine and Manual conversion in Notepad. It did **not** measure
Auto mode while typing, cold starts or other machines; see [Not measured](#not-measured). The
numbers describe this build on this machine. They're measurements, not guarantees.

Raw data and scripts: [performance/2026-12/](performance/2026-12/).

## At a glance

| What                                     | Measured                                                                                                                                                                          |
| ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| In the tray, idle (Manual mode, default) | 1.7 MiB private working set, 2.3 MiB private bytes, 15.4 MiB working set; no CPU time recorded in 3 minutes                                                                       |
| In the tray, idle, Auto mode on          | 1.8 MiB private working set, 2.3 MiB private bytes, 15.2 MiB working set; one 16 ms CPU tick in 3 minutes                                                                         |
| Window open                              | 6 WebView2 processes with about 108–130 MiB private working set between them; all of them exit about 0.37 s after the window closes (856 ms once, after a long session)           |
| Ready in the tray after launch           | 64 ms median (warm file cache)                                                                                                                                                    |
| Window usable after opening it           | 738 ms median                                                                                                                                                                     |
| Manual conversion in Notepad             | 176 of 240 scripted presses converted. In those, Notepad's text changed 60 ms (median) after the keys were let go. The other 64 didn't convert ([details](#unsuccessful-presses)) |
| Conversion engine, 1,000 characters      | 87 µs typed in English, 139 µs typed in Arabic, without the word lists                                                                                                            |

The three memory figures mean different things; see
[Memory: what the numbers mean](#memory-what-the-numbers-mean).

## What was measured

- **Source:** commit `bc47c19`. Its tree is v0.2.0's except for the version number and the
  changelog, which v0.2.0's release commit (`f8f755f`) updates.
- **Build:** a local production build (`npx tauri build`) with the repository's release profile
  (`lto = true`, `opt-level = 3`, `codegen-units = 1`, `strip = true`). It is unsigned and isn't
  the published installer. The published v0.1.1 installer was measured for size only.
- **Settings:** a scratch profile through `MIFTAH_CONFIG_DIR`, with no personal settings or word
  lists. That variable doesn't move WebView2's data folder, so the benchmark build shared it with
  the copy installed on the machine.

| Machine          |                                                                                                                              |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| Windows          | Windows 11 Home 26H2, build 26300.9550, 64-bit                                                                               |
| Processor        | Intel Core Ultra 7 155H, 16 cores, 22 logical processors                                                                     |
| Memory and disk  | 15.5 GB RAM, NVMe SSD                                                                                                        |
| WebView2 runtime | 158.0.4370.61                                                                                                                |
| Power            | On AC, Balanced power plan                                                                                                   |
| Keyboards        | English (US) and Arabic (101)                                                                                                |
| Other load       | Everyday desktop apps left open (editor, browsers, office and chat apps), and an idle development server for this repository |

The full record is in [performance/2026-12/environment.txt](performance/2026-12/environment.txt).

## Memory: what the numbers mean

- **Private working set:** memory only Miftah uses that's in RAM right now. This is Task
  Manager's "Memory" column.
- **Private bytes:** all memory Miftah has committed for itself, in RAM or in the page file
  (Task Manager's "Commit size").
- **Working set:** also counts pages shared with other processes or backed by files: Windows DLLs,
  Miftah's own code, and the word lists. Those are memory-mapped, so Windows reads them from disk as
  needed instead of copying them into private memory. How much of the working set the word lists
  account for wasn't measured separately.

Adding up working sets across processes counts shared pages more than once, so combined working
sets overstate real use. Sizes are in MiB (1,048,576 bytes).

## Results

### Size on disk

| Item                                        |         Bytes |
| ------------------------------------------- | ------------: |
| `miftah.exe`                                |    12,465,664 |
| Installer, local build                      |     4,484,763 |
| Installer, published v0.1.1                 |     4,511,572 |
| English word list (`packs/en/words.fst`)    |       384,129 |
| Arabic word list (`packs/ar/words.fst`)     |     1,491,486 |
| All of `packs/`                             |     1,881,047 |
| Installed folder (exe, uninstaller, packs)  |    14,426,337 |
| WebView2 runtime (shared Windows component) | 1,207,204,862 |

WebView2 is part of Windows 11 and isn't counted as Miftah's size. Installation time wasn't
measured.

### Memory

Sampled once a second; the table shows medians over each window. Most values barely moved. Where
they did:

- G2's range is in the table.
- C's working set ranged 28.9–29.4 and its private working set 3.5–4.1.
- B's WebView2 processes ranged 107.5–121.9 (private working set) and 178.4–197.4 (private
  bytes).
- H's WebView2 processes ranged 104.5–115.5 and 176.0–234.9.

WebView2 processes count when they're in Miftah's process tree. A separate command-line check, run
after the Notepad runs with the same build
([webview2-attribution.csv](performance/2026-12/raw/webview2-attribution.csv)), found the window's
six WebView2 processes in Miftah's tree:

- five name Miftah's own data folder;
- the sixth, a crash handler, has no folder of its own and is the browser process's child;
- no other app's WebView2 process was in the tree.

| Scenario                                      | Window | Miftah: working set | Miftah: private working set | Miftah: private bytes | WebView2: private working set / private bytes |
| --------------------------------------------- | -----: | ------------------: | --------------------------: | --------------------: | --------------------------------------------: |
| A. Tray, Manual mode (default)                |  180 s |                15.4 |                         1.7 |                   2.3 |                                             – |
| B. Window open on Home, idle                  |  120 s |                28.9 |                         4.1 |                   5.9 |                                 108.3 / 179.5 |
| B. Window open, after visiting the other tabs | 4×30 s |           29.0–29.1 |                         4.1 |               5.7–5.8 |                     129.0–129.7 / 201.9–202.8 |
| C. Tray again, after closing the window       |  180 s |                29.0 |                         3.6 |                   5.7 |                                             – |
| D. Tray, Auto mode on                         |  180 s |                15.2 |                         1.8 |                   2.3 |                                             – |
| D2. Tray, Auto mode on but paused             |  120 s |                15.4 |                         1.7 |                   2.2 |                                             – |
| H. Window open, Auto mode on                  |  120 s |                28.7 |                         4.1 |                   6.0 |                                 105.0 / 176.9 |
| G2. 240 Manual conversions in Notepad (run 6) |  900 s |    23.5 (18.5–24.0) |               2.9 (2.1–3.1) |         3.9 (2.9–4.1) |                                             – |
| E0. Scripted keys into Notepad, Auto mode off |   95 s |                15.4 |                         1.7 |                   2.2 |                                             – |
| E. Scripted keys into Notepad, Auto mode on   |   95 s |                15.5 |                         1.8 |                   2.3 |                                             – |

- **The window is the heavy part.** Opening it starts six WebView2 processes. Closing it ends all
  of them, but Miftah's own process keeps about 1.9 MiB more private working set than before the
  window was first opened (C against A), and its working set roughly doubles.
- **Under repeated conversions,** private bytes rose to about 3.8 MiB in the first 90 seconds,
  then crept up by about 0.2–0.3 MiB over the next 13 minutes, with ups and downs. A 15-minute run
  can't tell whether that levels off; a longer run would.

### CPU

From the operating system's CPU time per process, sampled once a second. Windows counts CPU time
in ticks of about 15.6 ms, so the smallest non-zero value is one tick. Percentages are of the whole
machine (22 logical processors).

| State                                 | Window | Miftah's CPU time               | With WebView2 | Highest 1 s interval, with WebView2 |
| ------------------------------------- | -----: | ------------------------------- | ------------: | ----------------------------------: |
| Manual mode, tray, idle (A)           |  179 s | 0 ms                            |          0 ms |                              0.00 % |
| Manual mode, window open, idle (B)    |  119 s | 0 ms                            |        375 ms |                              0.91 % |
| Manual mode, 240 presses (G2)         |  899 s | 2,344 ms, about 10 ms per press |      2,344 ms |                              0.14 % |
| Auto mode, tray, idle (D)             |  179 s | 16 ms (one tick)                |         16 ms |                              0.07 % |
| Auto mode, paused (D2)                |  119 s | 0 ms                            |          0 ms |                              0.00 % |
| Auto mode, window open, idle (H)      |  119 s | 0 ms                            |        813 ms |                              0.99 % |
| 664 scripted keys, Auto mode off (E0) |   94 s | 0 ms                            |          0 ms |                              0.00 % |
| 696 scripted keys, Auto mode on (E)   |   94 s | 31 ms (two ticks)               |         31 ms |                              0.07 % |

"Idle" means no keyboard or mouse input during the window. Auto mode skips keys that Windows marks
as injected, which the benchmark's `SendInput` keys are, so rows E0 and E show only what the
keyboard hook costs for keys it skips, not word tracking or fixes. CPU totals count a process only
between two samples it appears in, so very short-lived WebView2 processes could be undercounted; in
the tray rows, Miftah's single process is the whole tree.

### Startup and the window

Every launch was a new process with Miftah's files already in the Windows file cache: a **warm**
start, not a cold one. "Visible" is Miftah's first visible window; "usable" is when the Home tab
appears in the window's accessibility tree.

| Scenario                                            | Trials |   Median |  95th pct. | Range            |
| --------------------------------------------------- | -----: | -------: | ---------: | ---------------- |
| Normal launch, ready in the tray (checks off)       |     10 |  63.9 ms |   138.0 ms | 51.9–159.7 ms    |
| Normal launch, ready in the tray (checks on)        |     10 |  66.4 ms |   103.6 ms | 50.1–122.2 ms    |
| First launch with a new profile: window visible     |      5 | 143.8 ms |   340.4 ms | 124.7–386.4 ms   |
| First launch with a new profile: window usable      |      5 | 779.9 ms | 1,249.5 ms | 765.0–1,364.1 ms |
| Opening the window: visible                         |     10 | 118.2 ms |   176.1 ms | 72.3–188.5 ms    |
| Opening the window: usable                          |     10 | 738.4 ms |   780.3 ms | 711.2–796.6 ms   |
| Closing the window: all its WebView2 processes gone |     10 | 369.1 ms |   398.0 ms | 363.1–398.0 ms   |
| Closing it after a long open session (all tabs)     |      1 | 856.3 ms |          – | –                |

- "Ready in the tray" is when Miftah's main thread first waits for input with nothing pending
  (`WaitForInputIdle`): settings, word lists, tray icon and shortcut are set up. It's a proxy, and
  no window opens on a normal launch.
- "First launch" used a new Miftah settings profile, but WebView2's data folder already existed, so
  it isn't a clean first install. The first of the five trials was the slowest.
- The window was opened by starting Miftah a second time, which brings up the running copy's
  window through the same code as the tray's Open. A tray click wasn't automated.

### Conversion engine

The repository's Criterion benchmarks, unchanged (`cargo bench -p miftah-core`), 100 samples each.

| Benchmark                                 | What it runs                                         |     Mean |   Median |  Std dev | Slope estimate [95 % CI]   |
| ----------------------------------------- | ---------------------------------------------------- | -------: | -------: | -------: | -------------------------- |
| Convert 1,000 characters typed in English | `"lvpfh hgsghl ugd;l " × 53`, without the word lists |  84.2 µs |  89.4 µs |  23.4 µs | 87.0 µs [81.9 – 92.1]      |
| Convert 1,000 characters typed in Arabic  | `"مرحبا ىهلاف شلامث " × 56`, without the word lists  | 126.6 µs | 130.5 µs |  31.7 µs | 138.7 µs [131.2 – 145.6]   |
| Convert one 10,000-character word         | `"لا" × 5000`, without the word lists                | 4.445 ms | 4.409 ms | 1.119 ms | (mean CI 4.230 – 4.666 ms) |
| Look up a listed Arabic word              | `مرحبا` in the Arabic word list                      | 279.5 ns | 262.9 ns |  70.1 ns | 268.5 ns [256.0 – 281.3]   |
| Look up an Arabic word by its pieces      | `وحلالكم`                                            | 886.9 ns | 919.3 ns | 190.0 ns | 881.8 ns [839.0 – 924.5]   |
| Look up an unknown Arabic word            | `وبالقثصضكما` (every split tried)                    |  1.75 µs |  1.80 µs |   452 ns | 1.89 µs [1.77 – 2.02]      |

The benchmarks' own targets ([S64](scenarios.md)) are **targets, not results**:

- _Converting 1,000 characters well under 5 ms:_ measured at 87–139 µs, but these benchmarks skip
  the word lists, so choosing between readings with the lists isn't included.
- _Auto mode's word decision well under 50 µs:_ one word-list lookup takes 0.27–1.9 µs. That's
  one part of the decision, not all of it, and the benchmark reads the list into memory where the
  app memory-maps it.

The spread (standard deviation about a quarter of the mean) reflects a laptop on the Balanced plan
with other apps open.

### Manual conversion in Notepad

The UI Automation path only, in Windows 11 Notepad 11.2607.14.0. Each of 8 cases was run 30 times:
the script put the text in, selected it, set Notepad's keyboard to the side the text was typed
on, and pressed <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> with `SendInput`. It then read
Notepad's text about once a millisecond until it changed, for up to 5 s from the first key down,
and only after that started watching Notepad's keyboard. All the figures here are from
**scripted** presses.

**What's timed.** "Text changed" is when Notepad's text control first returns different text; it
isn't a pixel-checked time on screen. "Keyboard switched" is when Notepad reports the other
keyboard, watched from the moment its text changed. Miftah acts only once every key is up, so
times are given from that moment. Run 6, the primary run:

| Span                                                     |   n |   Median | 95th pct. | Range          |
| -------------------------------------------------------- | --: | -------: | --------: | -------------- |
| First key down → all keys up (the scripted press itself) | 240 | 257.9 ms |  297.3 ms | 214.3–327.5 ms |
| All keys up → text changed (converted presses)           | 176 |  60.0 ms |   85.4 ms | 2.8*–108.8 ms  |
| First key down → text changed (converted presses)        | 176 | 321.6 ms |  364.8 ms | 259.7–391.9 ms |
| All keys up → keyboard switched (converted, switching)   | 152 |  77.3 ms |  109.5 ms | 6.0*–172.6 ms  |

A person's press may be shorter or longer than the scripted one, so the "first key down" span
depends on how someone presses. \* The 2.8 ms and 6.0 ms readings come from one press that
followed a failed one; they're too fast to be that press's own work and don't move the median or
95th percentile.

| Case                                 | Characters |   Converted | Text changed: median / 95th pct. | Keyboard switched: median / 95th pct. |
| ------------------------------------ | ---------: | ----------: | -------------------------------- | ------------------------------------- |
| English → Arabic, `lvpfh` → `مرحبا`  |          5 |       21/30 | 66.4 / 90.6 ms                   | 76.2 / 106.8 ms                       |
| Arabic → English, `اثممخ` → `hello`  |          5 |       27/30 | 58.6 / 84.5 ms                   | 66.8 / 90.3 ms                        |
| Ambiguous لا, `ىهلاف` → `night`      |          5 |       28/30 | 59.3 / 87.9 ms                   | 65.5 / 97.1 ms                        |
| With numbers, `lvpfh 2026`           |         10 |       20/30 | 65.9 / 83.2 ms                   | 77.4 / 94.1 ms                        |
| Mixed, `lvpfh اثممخ` → `مرحبا hello` |         11 |       24/30 | 58.6 / 79.9 ms                   | doesn't switch (no single target)     |
| Medium, 95 characters                |         95 |       23/30 | 60.8 / 83.9 ms                   | 107.8 / 126.0 ms                      |
| Three lines                          |         18 |       26/30 | 59.0 / 68.4 ms                   | 67.4 / 78.6 ms                        |
| Long, 1,007 characters               |      1,007 |    **7/30** | 53.9 / 62.4 ms                   | 87.2 / 94.8 ms                        |
| **All**                              |            | **176/240** | **60.0 / 85.4 ms**               | **77.3 / 109.5 ms**                   |

Six cases were checked against the exact expected text. For the mixed and three-line cases the
script counted any change as success; checked afterwards, all 24 and 26 successes held exactly the
expected text.

When a press converted, the time after the keys were let go was flat across lengths, from 5 to
1,007 characters. The engine's own share, measured without the word lists, is well under a
millisecond (see above), so most of the roughly 60 ms is likely Windows integration: reading the
selection, the clipboard, the paste and Notepad's redraw. That split is inferred from two
measurements, not measured stage by stage.

#### Unsuccessful presses

64 of the 240 scripted presses in run 6 didn't convert:

- **49 left the text as it was** for the 5 s the script watched. The other 15, all in the long
  case, replaced it with a single `v`, as if Notepad received the `V` of Miftah's
  <kbd>Ctrl</kbd>+<kbd>V</kbd> without the <kbd>Ctrl</kbd>.
- **The keyboard switched anyway.** That held in all 58 failures that could switch keyboards; the
  mixed case never does. For the 15 `v` presses, which the script watched as they happened, the
  switch came 2.0–2.1 s after the keys were let go. For the rest, the script only began watching
  the keyboard when its 5 s wait for the text ran out. The data shows the keyboard had switched by
  then, not when it switched.
- **No message:** focus stayed in the text box, and Miftah showed no message.

Two variations gave similar results:

- a watcher about ten times heavier (run 5: 159/240 converted);
- the text typed instead of set by message (run 7, two short cases: 52/60).

So neither looks like the main cause. Every run used the same kind of watcher and scripted presses,
though, so an effect of either isn't ruled out, and the cause wasn't determined.

**Not part of these figures:** after the benchmark, the maintainer pressed the shortcut by hand 10
times. 9 converted, and 1 left the word unchanged while the keyboard switched, the same symptom.
That check is informal (no timing, no recorded data) and too small to give a rate. It suggests the
problem isn't only a scripting artifact, while the scripted 27 % shouldn't be read as a real-world
rate.

**How the shortcut was pressed mattered.** Scripted presses that put <kbd>Ctrl</kbd> down first and
let <kbd>Alt</kbd> go before <kbd>Ctrl</kbd> moved Notepad's focus to its File menu, and nothing
converted. With <kbd>Alt</kbd> pressed first, presses converted, and the runs above use that
order. Whether a person's presses do the same wasn't tested.

### Auto mode

**Not measured.** Auto mode skips keyboard events that Windows marks as injected, by design. The
benchmark's scripts typed with `SendInput`, whose events are marked that way, so they couldn't make
Auto mode track, decide on or fix a word. What was measured is the hook's idle cost (D) and its
cost for keys it skips (E against E0), in the tables above.

## Methodology

- **Tools:** nothing was installed. PowerShell with a small C# helper compiled at run time
  (`scripts/MiftahBench.cs`, Windows API calls only), Node.js for the analysis, and the
  repository's Criterion benchmarks.
- **Process and memory:** Toolhelp snapshots for Miftah's process tree, `GetProcessMemoryInfo`
  (`PROCESS_MEMORY_COUNTERS_EX2`) for memory, and `GetProcessTimes` for CPU.
- **Settle times:** 60 s after launch before tray sampling, 15 s after opening the window, 10 s on
  each tab, and 60 s after closing. There was no input during idle sampling.
- **Startup:** one new process per trial. First launch deleted the scratch profile before each of
  5 trials, with update checks at their default (on). Normal launch ran 10 trials with checks off
  and 10 with them on. The window cycle opened and closed the window 10 times in one process.
- **Manual conversion:** in Notepad, on a scratch file in its own tab. The shortcut was pressed
  with `SendInput`: <kbd>Alt</kbd>, then <kbd>Ctrl</kbd> 30 ms later, then <kbd>Space</kbd> held
  80 ms, then the keys released in reverse with 30 ms gaps, using real scan codes. There were
  30 trials per case and 1.2 s between trials. Before every key, the script checked that Notepad
  and the scratch tab were in front, and stopped otherwise.
- **Hook cost:** 90 s of scripted characters at about 8 a second, with Auto mode off and then on.

## Limitations

- **Scope:** one machine, in two sittings on 9 December (UTC), a laptop on the Balanced plan with
  other apps open. The results aren't a general claim about other hardware.
- **Build:** a local unsigned build of v0.2.0's source, not the published installer.
- **Cache:** warm file cache only.
- **Manual mode coverage:** one app, Notepad, and the UI Automation path only. Totals only, with
  no split into stages.
- **Scripted input:** all key presses were scripted. The press order changed what Notepad did, and
  a person's presses weren't measured.
- **The watcher:** it read Notepad's text about once a millisecond (more often in run 5). Notepad
  answers those requests ahead of keyboard input, so the watcher may affect what it measures.
- **"Usable":** detected through the accessibility tree. It was used only for the startup
  timings, not during memory sampling.
- **Isolation:** WebView2's data folder was shared with the installed copy.

## Not measured

- **Auto mode while typing:** the memory and CPU of word tracking, decisions, fixes and words left
  unchanged, and how soon a fixed word appears. It needs either a person typing a fixed word list
  while the same sampler runs, or a Criterion benchmark of Auto mode's word decision.
- **Manual mode's stages:** reading the selection, converting and pasting. This needs timestamps
  inside Miftah.
- **The clipboard fallback** used by apps without UI Automation text support.
- **The engine with the word lists**, and lookups over the memory-mapped file.
- **The word lists' share of the working set.**
- **A cold start, installation time, a tray click and a long run** (an hour or more of
  conversions).

## Data and scripts

[performance/2026-12/](performance/2026-12/) holds the data this page is based on, as recorded:

- `environment.txt`: the machine and build record.
- `raw/`: the measurements, as CSV, JSON and text logs. That covers memory and CPU samples, startup
  and window timings, each Manual conversion trial with its result, Criterion's estimates and
  output, and the WebView2 attribution. Failed and stopped attempts are kept under `failed-run-*`,
  `interrupted-run-*` and `probe-*`.
- `scripts/`: the scripts that collected and analysed them. They expect the benchmark folder in
  `%TEMP%` and a local build. They send keys only to their own Notepad tab, and change settings
  only in a scratch profile.

Not included: Criterion's HTML report folder (its estimates are in `raw/criterion/stats.json`,
which `scripts/criterion-stats.js` produced from it), and two small diagnostic scripts used while
finding how the shortcut had to be pressed.

Before publishing:

- user-profile paths were replaced with `%USERPROFILE%`, and the repository's local folder with
  `<repo>`;
- other apps' WebView2 processes were anonymized;
- environment details the results don't depend on were removed or generalized;
- timestamps were converted from local time to UTC, at the same precision; elapsed times and
  measurements are unchanged.

Nothing else in the data was changed, apart from line endings, which the repository stores as LF.

Before publication, the report behind this page was checked by an independent AI reviewer. It
recomputed the headline figures from the raw data and found no arithmetic errors; its points on
method and wording are reflected above.
