# 14. Updates are checked on events, not on a timer

- Status: accepted
- Date: 2026-12-08
- Part of delivery (FR-12.2); changes F11's "every 24 h" and "download in the background"

## Context

Miftah updates itself from GitHub Releases with Tauri's updater: `latest.json` names the newest
version and carries its installer's signature, which the app's public key checks (S71). The plan
had Miftah check at startup and then every 24 hours, and download a newer version in the
background. A 24-hour timer is a polling timer, which the engineering rules exclude, and Miftah
usually starts with Windows (ADR 0013), so most days start with a check anyway; a copy left running
for days is the one a timer would serve. A download kept until you restart holds the installer
(about 4 MB) in memory, possibly for days, against Miftah's 15 MB budget (S60).

## Decision

**A check runs on events only.** When Miftah starts, it asks for `latest.json` once. When its
window opens (not when an open window is brought forward), it asks again if no check has worked in
this run for a day or more; a failed check doesn't count, so after one (offline at sign-in, say)
the next opening asks again. Nothing runs in between, and nothing of it is written to disk: the
time of the last check that worked lives in memory.

- **Check now** in General asks at once, also with automatic checks off. Off, Miftah makes no
  network request at all unless you press it (S63). Development builds never check by themselves.
- **A newer version** is offered in General and the tray as **Restart to update** (S70). Until
  then only its details are kept.
- **Restart to update** downloads the installer and checks its signature. Then it saves the
  remembered tab and hides the tray icon, so none is left behind, and runs the installer as a
  passive update (`/UPDATE`: a progress bar, no questions), which starts the new version; the
  window closes as Miftah exits. Start with Windows and the settings are kept. If the download, the
  signature or the installer fails, this version keeps running and shows its tray icon again,
  General says it couldn't install, and Restart to update tries again (S71). This replaces the
  updater's own before-exit cleanup, which removes every tray icon: a new icon would register its
  menu handler a second time.
- The updater unpacks the installer into a `Miftah-<version>-updater-…` folder in `%TEMP%` that
  outlives the update, so each start removes any such folder, on a background thread. One the
  installer still holds as the new version starts goes at the start after.
- The public key is in `tauri.conf.json`. Only release builds sign: `tauri.release.conf.json` turns
  on the updater files, with the private key and its password in the secrets
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the `release`
  environment, which only `main` may use (ADR 0015); the maintainer keeps a copy. Losing the key
  means users can't update to a newer build. A local `npm run tauri build` needs no key. The
  release workflow that builds with this file and publishes `latest.json` comes with the release
  pipeline (FR-12.3); until the first release, every check ends in "Couldn't check".

## Consequences

- A copy left running for days without its window being opened learns of an update at its next
  start, not within a day.
- A check that can't reach GitHub (offline, or before the first public release) shows "Couldn't
  check" only when you look; nothing retries on its own. A check or a download that stalls (a
  proxy, a captive portal) fails if connecting and the reply's first bytes take over 30 seconds, or
  the data then pauses for 30 seconds; a slow download that keeps arriving isn't cut off.
- Restart to update waits a few seconds for the download before the installer appears.
- The updater adds an HTTPS client and TLS to the app (about a megabyte), used only for these
  requests.
- An update can be tested only against a real release: the first one, v0.1.0, updating to v0.1.1.
