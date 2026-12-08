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

**A check runs on events only.** When Miftah starts, and when its window opens a day or more after
the last check that worked in this run, it asks for `latest.json` once. Nothing runs in between,
and nothing of it is written to disk: the time of the last check lives in memory. After a failed
check (offline at sign-in, say), the next time the window opens asks again.

- **Check now** in General asks at once, also with automatic checks off. Off, Miftah makes no
  network request at all unless you press it (S63). Development builds never check by themselves.
- **A newer version** is offered in General and the tray as **Restart to update** (S70). Until
  then only its details are kept.
- **Restart to update** downloads the installer and checks its signature. Then it saves the
  remembered tab and removes the tray icon, so none is left behind, and runs the installer as a
  passive update (`/UPDATE`: a progress bar, no questions), which starts the new version. Start
  with Windows and the settings are kept. If the download, the signature or the installer fails,
  this version keeps running with its tray icon, General says it couldn't install, and Restart to
  update tries again (S71).
- The updater unpacks the installer into a `Miftah-<version>-updater-…` folder in `%TEMP%` that
  outlives the update, so each start removes any such folder, on a background thread. One the
  installer still holds as the new version starts goes at the start after.
- The public key is in `tauri.conf.json`. Only release builds sign: `tauri.release.conf.json` turns
  on the updater files, with the private key and its password in the repository's Actions secrets
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; the maintainer keeps a
  copy. Losing the key means users can't update to a newer build. A local `npm run tauri build`
  needs no key.

## Consequences

- A copy left running for days without its window being opened learns of an update at its next
  start, not within a day.
- A check that can't reach GitHub (offline, or before the first public release) shows "Couldn't
  check" only when you look; nothing retries on its own.
- Restart to update waits a few seconds for the download before the installer appears.
- The updater adds an HTTPS client and TLS to the app (about a megabyte), used only for these
  requests.
- An update can be tested only against a real release: the first one, v0.1.0, updating to v0.1.1.
