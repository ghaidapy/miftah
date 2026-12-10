# Miftah · مفتاح

[![CI](https://github.com/ghaidapy/miftah/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ghaidapy/miftah/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ghaidapy/miftah)](https://github.com/ghaidapy/miftah/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078D6)](#compatibility)

Typed a sentence in the wrong keyboard layout? Select it, press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>,
and Miftah turns it into what you meant, English ⇄ Arabic, and switches your keyboard so you can
keep typing.

| You typed (wrong layout) | Miftah gives you   |
| ------------------------ | ------------------ |
| `lvpfh hgsghl ugd;l`     | مرحبا السلام عليكم |
| `اثممخ`                  | hello              |

> **Public beta.** Miftah is new and has been tested on Windows 11 so far (see
> [Compatibility](#compatibility)). If something doesn't work as you expect,
> [open an issue](https://github.com/ghaidapy/miftah/issues).

## Install

Download `Miftah_<version>_x64-setup.exe` from the
[latest release](https://github.com/ghaidapy/miftah/releases/latest) and run it.

- You'll need an English and an Arabic keyboard in Windows (on Windows 11: Settings → Time &
  language → Language & region). If you have only one keyboard, Miftah shows you how to add
  another.
- It installs for your Windows account only, without administrator rights.
- It asks whether Miftah should start with Windows (a silent install says yes). You can change
  this later in General → Start with Windows.
- The installer isn't code-signed yet (see the [code signing policy](#code-signing-policy)), so
  Windows SmartScreen may say it protected your PC: choose **More info** → **Run anyway**.
- After that, Miftah keeps itself up to date: when a new version is out, choose **Restart to
  update** (General → Check for updates automatically turns the checks off).

`winget install Miftah.Miftah` is on its way: the package is waiting for review by the winget
maintainers.

## How to use it

- **Fix text you already typed** (Manual mode, the default): select it and press
  <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>. Miftah replaces it and switches your keyboard
  to the language you meant.
- **Fix words as you type** (Auto mode, off until you turn it on): when you press Space after a
  word typed in the wrong layout, Miftah fixes it. Didn't want that fix? Press the shortcut right
  away: your word comes back and Miftah leaves it alone from then on.
- **Keep some words as they are:** add names, acronyms or code to **My words**, and Miftah never
  converts them.

The first time it runs, Miftah opens its window so you can check that it read your two keyboards
correctly. After that it waits quietly in the system tray.

## Features

- **Both directions, mixed text too:** English → Arabic, Arabic → English, and sentences that mix
  them, word by word.
- **Smart about ambiguous text:** Arabic's لا comes from one key (B) or from two (G, then H), so
  `ىهلاف` could be `nibt` or `night`. Miftah picks the reading that makes a real word, using
  English and Arabic word lists.
- **Your own keyboards:** Miftah reads your layouts from Windows and shows them on a key template
  you can check and correct.
- **Your choice of shortcut**, switching the keyboard after converting (on by default), and
  converting numbers too (1 2 3 ⇄ ١ ٢ ٣, off by default).
- **Auto mode stays out of your way:** by default, it pauses in password fields that apps mark as
  such, and while Caps Lock is on.
- **Interface in English and Arabic** (the Arabic one fully right-to-left), with light, dark and
  Windows contrast themes.

## Lightweight by design

Miftah lives in the system tray as a single background process. Its window is created only when
you open it and is shut down completely when you close it. In Manual mode, Miftah doesn't watch
your keyboard at all: it waits for your shortcut. Auto mode follows the keys you type only while
it's on. Conversion runs on your PC, in Rust, and the word lists are memory-mapped, so Windows
reads only the parts in use from disk.

## Privacy

- No account, no telemetry, no ads.
- Miftah converts text on your PC, and its own code never logs or sends that text. The only text it
  saves is your My words list: words you add, and words you bring back with the shortcut after an
  Auto mode fix.
- Miftah itself connects only to GitHub, to check for and download updates, and you can turn the
  checks off.
- Its window runs on Microsoft Edge WebView2, a Windows component that keeps its own data and is
  covered by Microsoft's privacy terms.

Details: [privacy policy](PRIVACY.md) and [security](SECURITY.md).

## Compatibility

| Status                          | What                                                                                                                                                   |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Tested**                      | Windows 11 (64-bit), with the English (US) and Arabic (101) keyboards, in everyday apps such as Notepad, Word and Microsoft Edge                       |
| **Should work, not yet tested** | Windows 10 (64-bit, version 1607 or later); other English and Arabic keyboard layouts (Miftah reads them from Windows and shows them for you to check) |
| **Not tested**                  | Windows on Arm (the installer is for 64-bit Intel and AMD PCs)                                                                                         |

## Known limitations

- English ⇄ Arabic only, for now.
- The shortcut doesn't convert in terminals or in apps running as administrator; Miftah tells you
  when that's the case.
- Auto mode can't yet be turned off for particular apps (this is planned), and it may not
  recognize password fields that an app draws itself.
- In testing in Notepad, the shortcut occasionally didn't paste its result although the keyboard
  switched. We're looking into it.
- Because Auto mode uses a keyboard hook, some antivirus tools may flag Miftah. Its source and
  release pipeline are public, so anyone can check what it does.

## Coming next

In no fixed order; [open an issue](https://github.com/ghaidapy/miftah/issues) to say which you'd
use most.

- **A code-signed installer,** through the SignPath Foundation, so Windows shows who published it
  and SmartScreen warns less.
- **Flip it back:** the converted text stays selected, so pressing the shortcut again converts it
  back.
- **The last word:** in Manual mode, with nothing selected, the shortcut converts the word you just
  typed.
- **Numbers stay whole:** `1,234.5` and `30/10/2026` stay one number instead of turning `,` `.`
  and `/` into letters; with number conversion on, Arabic gets ١٬٢٣٤٫٥.
- **Apps to skip:** a list of apps Miftah leaves alone, such as games and terminals.
- **Franco / عربيزي** (Arabic typed in Latin letters and numbers): `7abibi` → حبيبي.
- **Microsoft Store** listing.

## How Miftah is built

Miftah is created and maintained by Ghaida ([@ghaidapy](https://github.com/ghaidapy)).

It's built with substantial help from AI. Most of the code and documentation is written by
Claude, Anthropic's AI assistant, from Ghaida's requirements and specifications. Claude works
through Ghaida's GitHub account, so its commits and merges appear under that account; its commits
on the `dev` branch carry a `Co-Authored-By: Claude` line (`main` gets one squashed commit per
change). Each change is reviewed by a separate Claude agent with a
fresh context, which posts its review on the pull request, and must pass automated checks
(linting, type checks and tests) before it's merged. Code review is done by these agents, not line
by line by a person.

Ghaida decides what Miftah does and how it behaves, tries each change in behaviour in a test
build before approving it for `main`, and approves every release. Routine dependency updates from
Dependabot reach `main` once they pass the checks. The specifications that the code is checked
against are in [docs](#documentation).

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for how
to build Miftah and send a change.

## Documentation

- [Flows](docs/flows.md): every behaviour as a diagram
- [User scenarios](docs/scenarios.md): the acceptance criteria
- [Architecture decisions](docs/adr/)
- [Manual test checklist](docs/manual-test-checklist.md)
- [Word packs](packs/README.md)

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

Miftah is applying for this; until it's approved, Windows releases are unsigned. Once approved,
each installer is built from this repository by its public
[release workflow](.github/workflows/release.yml) and signed only after an approver has approved
that release
([ADR 0016](docs/adr/0016-windows-releases-are-code-signed-through-signpath-foundation.md)).

**Team roles**

- Committers: [ghaidapy](https://github.com/ghaidapy). Most commits are written by an AI coding
  assistant working through this account, as described in
  [How Miftah is built](#how-miftah-is-built). Changes from anyone else come as pull requests and
  are reviewed before they're merged.
- Reviewers: a separate AI agent reviews the code of each change, and
  [ghaidapy](https://github.com/ghaidapy) approves every change in behaviour before it reaches
  `main`.
- Approvers: [ghaidapy](https://github.com/ghaidapy).

**Privacy:** Miftah collects no personal data. Its own network requests are update checks and
downloads from GitHub, which you can turn off; see the [privacy policy](PRIVACY.md).

## License

Miftah's code is under the [MIT license](LICENSE). The English and Arabic word lists in `packs/`
are adapted from [FrequencyWords](https://github.com/hermitdave/FrequencyWords) by Hermit Dave
(built from OpenSubtitles 2018) and shared under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); see [packs/NOTICE](packs/NOTICE).
