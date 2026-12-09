# Privacy

Miftah collects no personal data and has no telemetry.

- **What you type or select** is converted on your PC. It is never written to disk, logged or sent
  anywhere. The only words Miftah keeps are "My words", the list you add to yourself, saved with
  your settings in your Windows profile.
- **Miftah's only network requests are for updates**, to GitHub, where its releases are published:
  - a check for a newer version when Miftah starts, and when you open its window if no check has
    worked in the last day;
  - the download of the new version when you press **Restart to update**.

  As with any web request, GitHub sees that the request was made, from your IP address. The
  [GitHub General Privacy Statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)
  applies to it.

- **Installing on a PC without WebView2:** Miftah's window uses Microsoft Edge WebView2, which
  Windows 11 includes. If it's missing, the installer downloads it from Microsoft, and
  [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement) applies.
- **Turning the checks off:** in General, turn off **Check for updates automatically**. Miftah then
  makes no network request unless you press **Check now** or **Restart to update**.
- **Start with Windows:** the installer asks whether to add Miftah to the programs that start with
  Windows, and says in the same question that Miftah checks for updates; a silent install, such
  as winget's, says yes. Change it later in General → **Start with Windows**; uninstalling Miftah
  removes it too.

For what Miftah does with the keyboard and the clipboard, see [Security](SECURITY.md).
