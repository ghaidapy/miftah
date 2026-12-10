# Benchmark data, December 2026

The measurements behind [docs/performance.md](../../performance.md), kept as recorded. They were
taken on 9 December 2026 (UTC), on one Windows 11 laptop, from a local build of v0.2.0's source.

- `environment.txt`: the machine, toolchain, build command and run notes. In it, `<bench>`
  stands for the benchmark folder, `%TEMP%\Miftah-Benchmark-bc47c19`.
- `raw/`: the measurements.
  - `samples-*.csv`: memory and CPU of Miftah's process tree, once a second, labelled by scenario.
  - `first-launch.csv`, `normal-launch.csv`, `lifecycle.csv`, `close-after-steady.csv`: startup
    and window timings.
  - `manual-latency-run6-gentle.csv` (primary), `-run5-tightpoll.csv` and `-run7-typed.csv`: every
    Manual conversion trial, with a `*.summary.json` for runs 6 and 7.
  - `hook-overhead.csv`, `footprint-*.csv`, `webview2-attribution.csv`, `criterion/`,
    `summary.json`. The build's log isn't included (the repository ignores `*.log` files); the
    build command and configuration are in `environment.txt`.
  - `focus-waits.csv`: when the typing scripts waited for Notepad to be in front, before runs 5
    and 6.
  - `failed-run-*`, `interrupted-run-*`, `probe-*-hotkey.txt`: attempts that went wrong or were
    stopped, and the probes that found how the shortcut had to be pressed. In the probe logs, the
    `converted=` result is wrong (the scripts read their Arabic expected text in the wrong code
    page); the trace lines are right.
- `scripts/`: what collected and analysed the data. They're PowerShell 5.1, C# compiled by
  `Add-Type`, and Node.js. They expect the benchmark folder at `%TEMP%\Miftah-Benchmark-bc47c19`
  and a local build in it. They use a scratch profile through `MIFTAH_CONFIG_DIR`, and the typing
  scripts send keys only to their own Notepad tab.

Not included: Criterion's HTML report folder (`raw/criterion/stats.json` holds its estimates,
produced from it by `scripts/criterion-stats.js`), and two small diagnostic scripts used while
finding how the shortcut had to be pressed.

Sanitized before publishing:

- user-profile paths became `%USERPROFILE%`, and the repository's local folder `<repo>`;
- other apps' WebView2 processes were anonymized in `webview2-attribution.csv`;
- `environment.txt` dropped or generalized details the results don't depend on (power status,
  extra display adapters, the storage model, the apps left open);
- timestamps were converted from local time to UTC (`Z`), keeping all their digits; elapsed times
  (`elapsed_s`) and every measurement are unchanged.

Nothing else was changed, apart from line endings: the repository stores text files with LF
endings (`.gitattributes`), while the files were recorded with CRLF. The folder is excluded from
Prettier and ESLint so the files stay as recorded.
