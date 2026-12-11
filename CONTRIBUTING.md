# Contributing to Miftah

Thanks for helping. Bug reports and ideas are welcome as
[issues](https://github.com/ghaidapy/miftah/issues). For anything bigger than a small fix, please
open an issue first, so we can agree on the approach before you write code.

## Set up

1. On Windows 10 or 11, install Node.js 22.22.2+ or 24.15+ (not 23 or 25), Rust stable (`rustup`,
   MSVC toolchain) and Visual Studio Build Tools with the "Desktop development with C++" workload.
2. `npm install`. This also installs the git hooks that enforce the workflow.
3. `npm run tauri dev` to run the app.

A running Miftah keeps its word packs memory-mapped, and Windows won't let the build copy over
them. Quit Miftah from the tray before a build that changes `packs/`.

## Sending a change

1. Fork the repository, clone your fork and run `npm install`.
2. Start a branch from the latest `main`:

   ```sh
   git remote add upstream https://github.com/ghaidapy/miftah.git
   git fetch upstream
   git switch --no-track -c my-change upstream/main
   ```

   Any branch name works in a fork: the git hooks only warn when it doesn't follow
   `feature/FR-<n>-<name>`. They do stop commits on `main` or `dev`, and commit messages that
   aren't [Conventional Commits](https://www.conventionalcommits.org) (`fix: …`, `feat: …`,
   `docs: …`).

3. Make the change, following the [conventions](#conventions), and run the checks in
   [Before you push](#before-you-push).
4. Push your branch (`git push -u origin my-change`) and open a pull request against **`main`**,
   saying what it changes and why. GitHub may hold the CI
   checks on your first pull request until the maintainer lets them run. If `main` moves on before
   it's merged, merge the latest `main` into your branch.

A separate AI agent reviews the code
([Who does what](docs/git-workflow.md#who-does-what)), the maintainer decides whether the change
fits Miftah, and you may be asked for changes. Before merging, the maintainer tries it on `dev`
([git workflow](docs/git-workflow.md)).

Contributions are licensed under the same terms as the files they change: MIT for the code, and
CC BY-SA 4.0 for the word lists in `packs/`.

## Maintainer workflow

The maintainer's own changes follow [docs/git-workflow.md](docs/git-workflow.md):

1. Branch from the latest `main`: `feature/FR-<n>[.<m>]-<name>`.
2. Commit with [Conventional Commits](https://www.conventionalcommits.org).
3. Reach `dev` through a `<feature>-dev` branch; fix bugs on the feature branch.
4. Open the pull request to `main` from the feature branch after approval on dev.

## Before you push

```sh
npm run lint && npm run check && npm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

CI also checks that the workspace compiles on the oldest Rust it supports, the `rust-version` in
`Cargo.toml`.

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
