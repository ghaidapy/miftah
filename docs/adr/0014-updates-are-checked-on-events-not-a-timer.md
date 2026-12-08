# 14. Updates are checked on events, not on a timer

- Status: accepted
- Date: 2026-12-08
- Part of delivery (FR-12.2); changes F11's "every 24 h"

## Context

Miftah updates itself from GitHub Releases with Tauri's updater: a signed `latest.json` names the
newest version, and its installer is signed with a key the app's public key checks (S71). The plan
had Miftah check at startup and then every 24 hours. A 24-hour timer is a polling timer, which the
engineering rules exclude, and Miftah usually starts with Windows (ADR 0013), so most days start
with a check anyway; a copy left running for days is the one a timer would serve.

## Decision

**A check runs on events only.** When Miftah starts, and when its window opens a day or more after
the last check in this run, it asks for `latest.json` once. Nothing runs in between, and nothing of
it is written to disk: the time of the last check lives in memory.

- **Check now** in General asks at once, also with automatic checks off. Off, Miftah makes no
  network request at all unless you press it (S63). Development builds never check by themselves.
- **A newer version** is downloaded in the background and its signature checked; one that doesn't
  verify is discarded and the current version keeps running (S71). Then General and the tray offer
  **Restart to update** (S70).
- **Restart to update** runs the installer quietly as an update (`/UPDATE`, passive, `/R`): Start
  with Windows and the settings are kept, and the new version starts. The updater unpacks the
  installer into a `Miftah-<version>-updater-…` folder in `%TEMP%` that outlives the update, so the
  next start removes any such folder, on a background thread.
- The public key is in `tauri.conf.json`; the private key and its password are the repository's
  Actions secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and the
  maintainer keeps a copy. Losing the key means users can't update to a newer build.

## Consequences

- A copy left running for days without its window being opened learns of an update at its next
  start, not within a day.
- A check that can't reach GitHub (offline, or before the first public release) shows "Couldn't
  check" only when you look; nothing retries.
- The updater adds an HTTPS client and TLS to the app (about a megabyte), used only for these
  requests.
- An update can be tested only against a real release: the first one, v0.1.0, updating to v0.1.1.
