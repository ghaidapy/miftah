# Miftah · مفتاح

Typed a sentence in the wrong keyboard layout? Select it, press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>,
and Miftah turns it into what you meant and switches your keyboard.

| You typed (wrong layout) | Miftah gives you   |
| ------------------------ | ------------------ |
| `lvpfh hgsghl ugd;l`     | مرحبا السلام عليكم |
| `اثممخ`                  | hello              |

> **Status:** early: v0.1 is out, and more is [coming next](#coming-next).

## Install

Download `Miftah_<version>_x64-setup.exe` from the
[latest release](https://github.com/ghaidapy/miftah/releases/latest) and run it. It installs for
your Windows account only, without administrator rights, and asks whether Miftah should start
with Windows (a silent or winget install says yes; General → Start with Windows changes it).
The installer isn't code-signed yet (see the [code signing policy](#code-signing-policy)), so
Windows SmartScreen may say it protected your PC: choose **More info** → **Run anyway**. After
that, Miftah updates itself (General → Check for updates automatically).

## Features (v0.1)

- **Manual mode (default):** select text and press the shortcut. Miftah never watches your typing.
- **Auto mode (opt-in):** fixes each mistyped word when you press Space, and pauses in password
  fields wherever Windows marks them (standard fields, modern apps and the browsers; not fields an
  app draws itself, nor terminal prompts).
- **Your keyboard, verified:** Miftah reads your two layouts from Windows and shows them on a key
  template you can check and edit.
- **Smart about لا:** ambiguous keys are resolved with English and Arabic word packs.
- **Options:** custom shortcut, number conversion (1 2 3 ⇄ ١ ٢ ٣), switch keyboard after
  converting, "My words" that are never converted, and Start with Windows (the installer asks).
- **Interface:** English and Arabic (fully mirrored), light, dark and Windows contrast themes.
- **Light:** under 15 MB of memory when idle, no telemetry, no files beyond your settings
  ([privacy](PRIVACY.md)).
- **Updates:** signed, checked when Miftah starts, installed when you choose Restart to update.

## Development

Requirements: Windows 11 or Windows 10 version 1607 or later, [Node.js](https://nodejs.org)
22.22.2+ or 24.15+ (not 23 or 25), [Rust](https://rustup.rs) (stable, MSVC), Visual Studio Build
Tools with the C++ workload, and WebView2 (built into Windows 11).

```sh
npm install          # also installs the git hooks
npm run tauri dev    # run the app
npm test             # UI and guardrail tests
cargo test --workspace
```

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [git workflow](docs/git-workflow.md) before
opening a pull request.

## Documentation

- [Flows](docs/flows.md): every behaviour as a diagram
- [User scenarios](docs/scenarios.md): acceptance criteria
- [Architecture decisions](docs/adr/)
- [Manual test checklist](docs/manual-test-checklist.md)

## Coming next

The first version is complete. These come next, in no fixed order;
[open an issue](https://github.com/ghaidapy/miftah/issues) to say which you'd use most.

- **winget** (in progress): once the package is accepted, `winget install Miftah.Miftah`
  installs it.
- **A code-signed installer:** through the SignPath Foundation, so Windows shows who published it
  and SmartScreen warns less.
- **Flip it back:** the converted text stays selected, so pressing the shortcut again converts it
  back.
- **The last word:** in Manual mode, with nothing selected, the shortcut converts the word you just
  typed.
- **Numbers stay whole:** `1,234.5` and `30/10/2026` stay one number instead of turning
  `,` `.` and `/` into letters; with number conversion on, Arabic gets ١٬٢٣٤٫٥.
- **Apps to skip:** a list of apps Miftah leaves alone, such as games and terminals.
- **Franco / عربيزي** (Arabic typed in Latin letters and numbers): `7abibi` → حبيبي.
- **Microsoft Store** listing.

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

Miftah is applying for this; until it's approved, Windows releases are unsigned. Once approved,
each installer is built from this repository by its public
[release workflow](.github/workflows/release.yml) and signed only after an approver has approved
that release
([ADR 0016](docs/adr/0016-windows-releases-are-code-signed-through-signpath-foundation.md)).

**Team roles**

- Committers and reviewers: [ghaidapy](https://github.com/ghaidapy). Changes from anyone else come
  as pull requests and are reviewed before they're merged.
- Approvers: [ghaidapy](https://github.com/ghaidapy).

**Privacy:** Miftah collects no personal data. Its only network requests are update checks and
downloads from GitHub, which you can turn off; see the [privacy policy](PRIVACY.md).

## License

Code: [MIT](LICENSE). Word lists in `packs/`: derived from
[FrequencyWords](https://github.com/hermitdave/FrequencyWords), CC BY-SA 4.0.
