# Security

## What Miftah does with your input

- **Manual mode (default):** Miftah registers one system shortcut. It does not watch your typing.
  When you press the shortcut, it reads the selected text, converts it and pastes the result back.
  For the paste it uses the clipboard for a moment: what you had copied is saved first and put
  back right after, and Miftah's text is marked to stay out of clipboard history, cloud sync and
  clipboard managers.
- **Auto mode (opt-in):** while Auto mode is on and Miftah is on, Miftah runs a keyboard and a
  mouse hook to follow the word being typed, and removes them when either is turned off. It keeps
  only the current and last word in memory, and never follows keys another program types (a
  password manager's auto-type, for example). By default it changes nothing typed in a field its
  app marks as a password field: before each fix it asks Windows about the focused field
  (Convert → Pause in password fields; FR-9, ADR 0012).
- Miftah **never logs typed or selected text or sends it anywhere**, and writes none of it to disk
  except "My words": words you add, and words you bring back with the shortcut after an Auto mode
  fix ([privacy](PRIVACY.md)).
- Miftah's own network requests are only for updates, to GitHub Releases: a check when Miftah starts
  and when you open it if none has worked in the last day, and the download when you press Restart
  to update. You can turn the checks off, and then Miftah makes none unless you press Check now or
  Restart to update (ADR 0014). There is no telemetry. Its window runs on Microsoft Edge WebView2, whose own behaviour
  Microsoft's terms cover ([privacy](PRIVACY.md#microsoft-edge-webview2)).
- Updates are signed; Miftah refuses an update whose signature doesn't verify.
- Releases are built from this repository by its public
  [release workflow](.github/workflows/release.yml), which signs each installer with Miftah's
  update key (ADR 0015). The installer isn't signed with a Windows code-signing certificate yet,
  so SmartScreen may warn the first time you run it. Code signing through the SignPath
  Foundation's free program for open-source projects is planned once Miftah is more widely used
  (README → Code signing policy, ADR 0016).

Because keyboard hooks resemble keyloggers, some antivirus tools may flag Miftah. The source and
the release build pipeline are public so anyone can verify what it does.

## Reporting a vulnerability

Please report security issues privately through GitHub's
"Report a vulnerability" (Security → Advisories) on this repository rather than in a public issue.
You'll get a reply within a few days.
