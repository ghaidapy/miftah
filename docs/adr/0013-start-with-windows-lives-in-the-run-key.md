# 13. Start with Windows lives in Windows' Run key

- Status: accepted
- Date: 2026-12-08
- Part of delivery (FR-12.1)

## Context

Miftah is a tray app: it's useful only when it's running as you type, so the maintainer chose to
have it start with Windows by default. Windows starts a per-user program at sign-in when its
command is in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Tauri's uninstaller already
removes a value there named after the product, `Miftah`, except while updating.

Keeping the choice in `settings.json` as well would give two places that can disagree: a settings
file that says on while the Run value is gone (removed by Task Manager's Startup tab, a cleanup
tool or Windows itself), or the other way round. And if the app turned it on by itself at first
run, every test or development copy would add itself to the Run key.

## Decision

**The Run value is the only record.** The General tab's **Start with Windows** switch reads whether
the value is there and names this copy's `miftah.exe`, and writes or deletes it. It isn't in
`settings.json`.

- **The installer gives the default.** On the first install, its post-install hook writes
  `Miftah` = `"<install folder>\miftah.exe"` and a marker under the installer's own key in HKCU. An
  update (`/UPDATE`), or installing again over Miftah, finds the marker and leaves the Run key
  alone, so turning it off sticks.
- **Uninstalling** removes the value (Tauri) and the marker (the hook), so a later install turns it
  on again. When "Delete the application data" is ticked, the hook also removes
  `%APPDATA%\Miftah`, where `settings.json` and `my-words.json` live; Tauri's own removal covers
  only its `app.miftah` folders (S74).
- **A copy that isn't installed** never adds itself. Its switch shows off (the value names another
  file, or none) until you turn it on there.
- Miftah starts quietly either way: the window opens only on first run or after a problem (F1).

## Consequences

- Turning it off in Task Manager's Startup tab shows as off in Miftah, and the other way round.
- A test copy turned on from its own switch replaces the installed copy's value; the installed
  copy's switch then shows off until it's turned on again there.
- The switch writes the registry only when you change it, and nothing is written at startup.
- The hook's marker is the one other registry value Miftah's installer leaves while installed.
