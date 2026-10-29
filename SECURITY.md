# Security

## What Miftah does with your input

- **Manual mode (default):** Miftah registers one system shortcut. It does not watch your typing.
  When you press the shortcut, it reads the selected text, converts it and types the result back.
- **Auto mode (opt-in):** Miftah installs a keyboard hook to see the current word. It keeps only the
  current and last word in memory, pauses in password fields, and removes the hook when Auto mode
  is turned off.
- Typed or selected text is **never written to disk, logged or sent anywhere**. The only file it
  writes about words is "My words", the list you add to yourself.
- The only network request is the update check against GitHub Releases, which you can turn off.
  There is no telemetry.
- Updates are signed; Miftah refuses an update whose signature doesn't verify.

Because keyboard hooks resemble keyloggers, some antivirus tools may flag Miftah. The source and
the release build pipeline are public so anyone can verify what it does.

## Reporting a vulnerability

Please report security issues privately through GitHub's
"Report a vulnerability" (Security → Advisories) on this repository rather than in a public issue.
You'll get a reply within a few days.
