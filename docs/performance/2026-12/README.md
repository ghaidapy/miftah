# Benchmark data, December 2026

The measurements behind [docs/performance.md](../../performance.md), kept as recorded. They were
taken on 9 and 10 December 2026, on one Windows 11 laptop, from a local build of v0.2.0's source.

- `environment.txt`: the machine, toolchain, build command and run notes.
- `raw/`: every measurement.
  - `samples-*.csv`: memory and CPU of Miftah's process tree, once a second, labelled by scenario.
  - `first-launch.csv`, `normal-launch.csv`, `lifecycle.csv`, `close-after-steady.csv`: startup
    and window timings.
  - `manual-latency-run6-gentle.csv` (primary), `-run5-tightpoll.csv` and `-run7-typed.csv`: every
    Manual conversion trial, with a `*.summary.json` per run.
  - `hook-overhead.csv`, `footprint-*.csv`, `webview2-attribution.csv`, `criterion/`,
    `summary.json`, `build.log`.
  - `failed-run-*`, `interrupted-run-*`, `probe-*-hotkey.txt`, `focus-waits.csv`: attempts that
    went wrong or were stopped, and the probes that found how the shortcut had to be pressed. In
    the probe logs, the `converted=` result is wrong (the scripts read their Arabic expected text in
    the wrong code page); the trace lines are right.
- `scripts/`: what collected and analysed the data. They're PowerShell 5.1, C# compiled by
  `Add-Type`, and Node.js. They expect the benchmark folder at `%TEMP%\Miftah-Benchmark-bc47c19`
  and a local build in it. They use a scratch profile through `MIFTAH_CONFIG_DIR`, and the typing
  scripts send keys only to their own Notepad tab.

Sanitized before publishing:

- user-profile paths became `%USERPROFILE%` and the Windows user name `<user>`;
- other apps' WebView2 processes were anonymized in `webview2-attribution.csv`;
- `environment.txt` dropped details the results don't depend on.

Nothing else was changed, apart from line endings: the repository stores text files with LF
endings (`.gitattributes`), while the files were recorded with CRLF. The folder is excluded from
Prettier and ESLint so the files stay as recorded.
