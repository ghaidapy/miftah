# 13. Start with Windows is kept where Windows keeps it

- Status: accepted
- Date: 2026-12-08
- Part of delivery (FR-12.1)

## Context

Miftah is a tray app: it's useful only when it's running as you type, so the maintainer chose to
have it start with Windows by default. Windows starts a per-user program at sign-in when its
command is in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Task Manager's Startup tab and
Settings → Apps → Startup don't remove that value to turn an app off: they write a 12-byte value of
the same name under `…\Explorer\StartupApproved\Run`, whose first byte is 2 for on and 3 for off.
Tauri's uninstaller removes the Run value named after the product, `Miftah`, except while
updating, and leaves the other one.

Keeping the choice in `settings.json` as well would give two places that can disagree with what
Windows does. And if the app turned it on by itself at first run, every test or development copy
would add itself to the Run key.

## Decision

**Windows' own values are the only record.** The General tab's **Start with Windows** switch shows
on when the Run value names this copy's `miftah.exe` and Task Manager hasn't turned it off. Turning
it on writes the Run value and removes Task Manager's "off"; turning it off removes the Run value.
Nothing is kept in `settings.json`.

- **The installer asks** (amended 2026-12-09, FR-13.1). On the first install its post-install hook
  asks "Start Miftah when you sign in to Windows?", and says that Miftah also checks GitHub for
  updates, so the code-signing terms' warning for system changes is met (ADR 0016). Yes writes
  `Miftah` = `"<install folder>\miftah.exe"` and clears Task Manager's "off", as the switch does; a
  silent install (winget's) takes Yes. Either answer writes a marker under the installer's own key,
  which says the choice was given. An install that finds the marker leaves the Run key alone, and an
  update (`/UPDATE`) skips the hook. Until then the first install added it without asking.
- **Installing over Miftah can uninstall it first**, without `/UPDATE`: the installer's default
  for a newer or older version, and its Uninstall choice for the same one. Tauri's uninstaller
  then removes the Run value. So the pre-uninstall hook notes whether it's there, and once the
  uninstall has finished, the post-uninstall hook acts on it: with Start with Windows on, it
  forgets the marker, and the install that follows asks again; with it off, it keeps the
  marker, and it stays off. An uninstall stopped halfway (Miftah couldn't be closed) changes
  nothing. Turned off in Task Manager, the Run value is still there, so the marker is forgotten
  and the next install asks; Yes then clears Windows' "off". Installs that go over the top
  (silent ones, winget's) don't uninstall, and find the marker; a passive (`/P`) install of the
  same version uninstalls first.
- **Uninstalling** with "Delete the application data" ticked also removes `%APPDATA%\Miftah`, where
  `settings.json` and `my-words.json` live, and Windows' "off" record; Tauri's own removal covers
  only its `app.miftah` folders and the installer's key, marker included (S74).
- **A copy that isn't installed** never adds itself. Its switch shows off (the value names another
  file, or none) until you turn it on there.
- Paths are compared as written, ignoring case, and as the files they name, so a short name such as
  `PROGRA~1` matches the long one. A network path isn't looked up.
- Miftah starts quietly either way: the window opens only on first run or after a problem (F1).
- The hooks use HKCU because Miftah installs per user (`installMode: currentUser`).

## Consequences

- Turning it off in Task Manager or Settings shows as off in Miftah, and turning it on in Miftah
  turns it on there too.
- A test copy turned on from its own switch replaces the installed copy's value; the installed
  copy's switch then shows off until it's turned on again there.
- After uninstalling with Start with Windows off, and without ticking the box, a later install
  keeps it off: the marker stays.
- The switch writes the registry only when you change it, and nothing is written at startup.
- Besides the Run value, the marker is the only value the hooks add.
