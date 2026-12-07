# Contributing to Miftah

## Set up

1. Install Node.js 22.22.2+ or 24.15+ (not 23 or 25), Rust stable (`rustup`, MSVC toolchain) and
   Visual Studio Build Tools with the "Desktop development with C++" workload.
2. `npm install`. This also installs the git hooks that enforce the workflow.
3. `npm run tauri dev` to run the app.

A running Miftah keeps its word packs memory-mapped, and Windows won't let the build copy over
them. Quit Miftah from the tray before a build that changes `packs/`.

## Workflow

Every change follows [docs/git-workflow.md](docs/git-workflow.md):

1. Branch from the latest `main`: `feature/FR-<n>[.<m>]-<name>`.
2. Commit with [Conventional Commits](https://www.conventionalcommits.org).
3. Reach `dev` through a `<feature>-dev` branch; fix bugs on the feature branch.
4. Open the pull request to `main` from the feature branch after approval on dev.

## Before you push

```sh
npm run lint && npm run check && npm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Conventions

- **Specs first.** Behaviour lives in [docs/flows.md](docs/flows.md) and
  [docs/scenarios.md](docs/scenarios.md). Change them in the same pull request as the code.
- **Scenario IDs in tests.** A test that covers scenario S14 is named `s14_…`.
- **Pure core.** `crates/miftah-core` has no Windows APIs and no I/O.
- **Data, not code.** Layouts, word packs, digit maps, strings and theme tokens are data files.
- **Right-to-left safe CSS.** Use logical properties (`margin-inline-start`, not `margin-left`).
  Stylelint rejects physical ones.
- **Both languages.** Every UI string goes in `src/locales/en.json` and `src/locales/ar.json`.
- **Decisions.** Record significant decisions as a new file in [docs/adr/](docs/adr/).

## Reporting bugs

Use the bug report template. Include your Windows version, keyboard layouts, the app you were typing
in, and whether you used Manual or Auto mode.
