# Miftah · مفتاح

Typed a sentence in the wrong keyboard layout? Select it, press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>,
and Miftah turns it into what you meant and switches your keyboard.

| You typed (wrong layout) | Miftah gives you   |
| ------------------------ | ------------------ |
| `lvpfh hgsghl ugd;l`     | مرحبا السلام عليكم |
| `اثممخ`                  | hello              |

> **Status:** early: v0.1.0 is the first release. See the [roadmap](#roadmap).

## Install

Download `Miftah_<version>_x64-setup.exe` from the
[latest release](https://github.com/ghaidapy/miftah/releases/latest) and run it. It installs for
your Windows account only, without administrator rights, and starts with Windows (General → Start
with Windows). The installer isn't code-signed yet, so Windows SmartScreen may say it protected
your PC: choose **More info** → **Run anyway**. After that, Miftah updates itself (General →
Check for updates automatically).

## Features (v0.1.0)

- **Manual mode (default):** select text and press the shortcut. Miftah never watches your typing.
- **Auto mode (opt-in):** fixes each mistyped word when you press Space, and pauses in password
  fields wherever Windows marks them (standard fields, modern apps and the browsers; not fields an
  app draws itself, nor terminal prompts).
- **Your keyboard, verified:** Miftah reads your two layouts from Windows and shows them on a key
  template you can check and edit.
- **Smart about لا:** ambiguous keys are resolved with English and Arabic word packs.
- **Options:** custom shortcut, number conversion (1 2 3 ⇄ ١ ٢ ٣), switch keyboard after
  converting, "My words" that are never converted, and Start with Windows (on by default).
- **Interface:** English and Arabic (fully mirrored), light, dark and Windows contrast themes.
- **Light:** under 15 MB of memory when idle, no telemetry, no files beyond your settings.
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

## Roadmap

FR-0 foundation → FR-1 app shell → FR-2 keyboard layouts → FR-3/4 conversion engine and word packs →
FR-5/6/7 manual conversion, custom shortcut, numbers → FR-8/9 Auto mode and password pause →
FR-10/11 Arabic interface and themes → FR-12 installer, updates and winget → v0.1.0.

## License

Code: [MIT](LICENSE). Word lists in `packs/`: derived from
[FrequencyWords](https://github.com/hermitdave/FrequencyWords), CC BY-SA 4.0.
