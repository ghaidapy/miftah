<img src="src-tauri/icons/128x128@2x.png" width="96"
  alt="Miftah's icon: a purple pixel-art keycap with a lime-green keyhole">

# Miftah · مفتاح

[![Release](https://img.shields.io/github/v/release/ghaidapy/miftah)](https://github.com/ghaidapy/miftah/releases/latest)
[![Status: public beta](https://img.shields.io/badge/status-public%20beta-9A42F9)](#known-limitations)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078D6)](#compatibility)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![CI](https://github.com/ghaidapy/miftah/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ghaidapy/miftah/actions/workflows/ci.yml)

Typed a whole sentence before noticing the keyboard was on the wrong language? Select it, press
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>, and Miftah rewrites it in the language you meant,
English ⇄ Arabic, and switches your keyboard so you can keep typing.

**[Download Miftah for Windows](https://github.com/ghaidapy/miftah/releases/latest)** · free and
open source

| You typed (wrong layout) | Miftah gives you   |
| ------------------------ | ------------------ |
| `lvpfh hgsghl ugd;l`     | مرحبا السلام عليكم |
| `اثممخ`                  | hello              |

> **Public beta.** Miftah is new and has been tested on Windows 11 so far (see
> [Compatibility](#compatibility)). If something doesn't work as you expect,
> [open an issue](https://github.com/ghaidapy/miftah/issues).

## How to use it

### Manual mode: fix text you already typed

Manual mode is the default. Select the text and press
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>. Miftah replaces it and switches your keyboard to
the language you meant.

![Manual mode: an email address typed on the Arabic keyboard by mistake is selected, then
Ctrl+Alt+Space turns it into hello@example.com and the keyboard switches to
English](docs/assets/miftah-manual-mode.gif)

### Auto mode: fix words as you type

Auto mode is off until you turn it on. When you press Space after a word that Miftah recognizes as
typed in the wrong layout, it fixes it. Didn't want that fix? Press the shortcut right away: your
word comes back and Miftah leaves it alone from then on.

![Auto mode: jpdm, typed on the English keyboard, becomes تحية as soon as Space is pressed, and
the keyboard switches to Arabic](docs/assets/miftah-auto-mode.gif)

### In both modes

**Keep some words as they are:** add names, acronyms or code to **My words**, and Miftah keeps them
as typed when it converts.

The first time it runs, Miftah opens its window so you can check that it read your two keyboards
correctly. After that it waits quietly in the system tray.

## Install

1. Download `Miftah_<version>_x64-setup.exe` from the
   [Releases page](https://github.com/ghaidapy/miftah/releases/latest), the official download.
2. Run it. It installs for your Windows account only, without administrator rights, and asks
   whether Miftah should start with Windows.
3. Make sure Windows has an English and an Arabic keyboard (on Windows 11: Settings → Time &
   language → Language & region). If you have only one, Miftah shows you how to add another.

**About the security warning:** the installer isn't code-signed yet (see the
[code signing policy](#code-signing-policy)), so Windows SmartScreen may show a warning. Run it
only if you downloaded it from this repository's Releases page; then choose **More info** →
**Run anyway**. The source code and the workflow that builds each release are public.

**Updates:** Miftah checks GitHub for new versions and offers **Restart to update**. You can turn
the automatic checks off in General; you can still check with **Check now**, or download a new
version from the Releases page yourself.

`winget install Miftah.Miftah` is coming: the package is waiting for review by the winget
maintainers.

## Features

- **Both directions, mixed text too:** English → Arabic, Arabic → English, and sentences that mix
  them, word by word.
- **Smart about ambiguous text:** Arabic's لا comes from one key (B) or from two (G, then H), so
  `ىهلاف` could be `nibt` or `night`. Miftah uses English and Arabic word lists to pick the
  reading that's most likely a real word.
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

Measurements, with their method and limits: [Performance](docs/performance.md).

## Privacy

- **Collected:** nothing. No account, no telemetry, no ads.
- **Sent:** Miftah's own connections are only to GitHub, to check for and download updates; like
  any website, GitHub sees each request and your IP address. The text you convert isn't sent
  anywhere.
- **Stored on your PC:** your settings and My words, the only typed words Miftah saves (words you
  add, and words you bring back with the shortcut after an Auto mode fix).
- **WebView2:** Miftah's window runs on Microsoft Edge WebView2, a Windows component. What it does
  on its own, including the data it keeps on your PC, is covered by Microsoft's privacy terms. On a
  PC without it, the installer downloads it from Microsoft.

Details: [privacy policy](PRIVACY.md) and [security](SECURITY.md).

## Compatibility

| Status               | What                                                                                                                                                   |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Tested**           | Windows 11 (64-bit), with the English (US) and Arabic (101) keyboards, in everyday apps such as Notepad, Word and Microsoft Edge                       |
| **Not yet verified** | Windows 10 (64-bit, version 1607 or later); other English and Arabic keyboard layouts (Miftah reads them from Windows and shows them for you to check) |
| **Not tested**       | Windows on Arm (the installer is for 64-bit Intel and AMD PCs)                                                                                         |

## Known limitations

Miftah is in beta, so expect some rough edges:

- English ⇄ Arabic only, for now.
- The shortcut doesn't convert in terminals or in apps running as administrator; Miftah shows a
  message when that's the case.
- Auto mode can't yet be turned off for particular apps, and it may not recognize password fields
  that an app draws itself.
- Occasionally a conversion isn't pasted, although the keyboard still switches. In scripted tests
  with long text, the selection was sometimes replaced by a stray character instead. We're
  investigating.
- Because Auto mode uses a keyboard hook, some antivirus tools may flag Miftah. Its source and
  release pipeline are public, so anyone can check what it does.

## Roadmap

In no fixed order; [open an issue](https://github.com/ghaidapy/miftah/issues) to say which you'd
use most.

- A code-signed installer
- Converted text stays selected, so pressing the shortcut again flips it back
- In Manual mode, converting the last word you typed, with nothing selected
- Numbers such as `1,234.5` and `30/10/2026` kept whole
- A list of apps for Miftah to skip
- Franco / عربيزي (`7abibi` → حبيبي)
- A Microsoft Store listing
- macOS, as a future platform (no timeline yet)

## About the creator

I'm Ghaida ([@ghaidapy](https://github.com/ghaidapy)), the creator and maintainer of Miftah.

As someone who switches between Arabic and English every day, typing in the wrong keyboard layout
has always been one of those small but incredibly frustrating interruptions.

I decided to solve it by building a simple, lightweight utility that quietly works in the
background. I chose Rust for its performance, memory safety, and reliability — qualities that
matter for a tool designed to run throughout the day.

Miftah started as a solution to my own everyday frustration. I'm sharing it as a free, open-source
project in the hope that it makes someone else's day a little easier.

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for how
to build Miftah and send a change.

## Documentation

- [Flows](docs/flows.md): every behaviour as a diagram
- [User scenarios](docs/scenarios.md): the acceptance criteria
- [Architecture decisions](docs/adr/)
- [Git workflow](docs/git-workflow.md): how changes are made, reviewed and released
- [Manual test checklist](docs/manual-test-checklist.md)
- [Word packs](packs/README.md)

## Code signing policy

Windows releases aren't code-signed yet. Code signing through the
[SignPath Foundation](https://signpath.org), which signs open-source projects for free, is planned
for when Miftah is better known, as that program requires
([ADR 0016](docs/adr/0016-windows-releases-are-code-signed-through-signpath-foundation.md)).

Each installer is built from this repository by its public
[release workflow](.github/workflows/release.yml), and Miftah checks the signature of every update
it downloads before installing it.

**Team roles**

- Committers: [ghaidapy](https://github.com/ghaidapy). Most commits are written by an AI assistant
  working through this account ([Who does what](docs/git-workflow.md#who-does-what)). Changes from
  other people come as pull requests and are reviewed before they're merged.
- Reviewers: an AI review agent reviews the code of each feature and fix, and
  [ghaidapy](https://github.com/ghaidapy) approves every change in behaviour before it reaches
  `main`.
- Approvers: [ghaidapy](https://github.com/ghaidapy).

**Privacy:** Miftah collects no personal data. Its own network requests go to GitHub: automatic
update checks, which you can turn off in General, and the checks and downloads you start yourself;
see the [privacy policy](PRIVACY.md).

## License

Miftah's code is under the [MIT license](LICENSE). The English and Arabic word lists in `packs/`
are adapted from [FrequencyWords](https://github.com/hermitdave/FrequencyWords) by Hermit Dave
(built from OpenSubtitles 2018) and shared under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); see [packs/NOTICE](packs/NOTICE).
