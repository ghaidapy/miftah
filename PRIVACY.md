# Privacy

Miftah collects no personal data and has no telemetry. This page describes what Miftah's own code
does; the last section covers Microsoft Edge WebView2, the Windows component its window runs on.

## What Miftah does

- **The text it converts** (what you select in Manual mode, the words Auto mode follows) is
  handled in memory on your PC. Miftah never logs it or sends it anywhere, and writes none of it to
  disk except as "My words" (below).
- **What it saves:** your settings and "My words" (the words you add, and words you bring back with
  the shortcut after an Auto mode fix), in `settings.json` and `my-words.json` in
  `%APPDATA%\Miftah`. A damaged file is kept beside them as `settings.bak.json` or
  `my-words.bak.json`.
- **Its only network requests are for updates**, to GitHub, where its releases are published:
  - a check for a newer version when Miftah starts, and when you open its window if no check has
    worked in the last day;
  - the download of the new version when you press **Restart to update**.

  As with any web request, GitHub sees that the request was made, from your IP address. The
  [GitHub General Privacy Statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)
  applies to it.

- **Turning the checks off:** in General, turn off **Check for updates automatically**. Miftah then
  makes no network request unless you press **Check now** or **Restart to update**.
- **Start with Windows:** the installer asks whether to add Miftah to the programs that start with
  Windows, and says in the same question that Miftah checks for updates; a silent install, such
  as winget's, says yes. Change it later in General → **Start with Windows**; uninstalling Miftah
  removes it too.

For what Miftah does with the keyboard and the clipboard, see [Security](SECURITY.md).

## Microsoft Edge WebView2

Miftah's window is drawn by Microsoft Edge WebView2, which is part of Windows 11. Miftah shows only
pages that come with the app, and their content security policy doesn't let them load anything
from the internet.

WebView2 itself is Microsoft's software, and this policy doesn't cover what it does on its own. It
keeps data for Miftah's window (such as its cache) in `%LOCALAPPDATA%\app.miftah\EBWebView`, and
[Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement) applies to it. On
a PC without WebView2, the installer downloads it from Microsoft.
