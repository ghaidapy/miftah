# Miftah · مفتاح

Windows tray app that converts text typed in the wrong keyboard layout (English ⇄ Arabic).
Tauri 2: pure Rust logic in `crates/miftah-core`, Windows integration in `src-tauri`, Svelte 5 UI in
`src/`. Specs: [docs/flows.md](docs/flows.md), [docs/scenarios.md](docs/scenarios.md),
[docs/adr/](docs/adr/).

## Commands

| Task               | Command                                                                     |
| ------------------ | --------------------------------------------------------------------------- |
| Run the app (dev)  | `npm run tauri dev`                                                         |
| UI tests           | `npm test`                                                                  |
| UI lint / types    | `npm run lint` · `npm run check`                                            |
| Rust format / lint | `cargo fmt --all` · `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust tests         | `cargo test --workspace`                                                    |
| Installer          | `npm run tauri build`                                                       |
| Rebuild word packs | `cargo xtask build-packs` (see [packs/README.md](packs/README.md))          |

Rust lives in `%USERPROFILE%\.cargo\bin`; prepend it to `PATH` in shells that started before
rustup was installed.

## Git workflow (mandatory)

Follow [docs/git-workflow.md](docs/git-workflow.md): feature → `-dev` → dev → main.

- Start every change on `feature/FR-<n>[.<m>]-<name>` from the latest `main`. FR numbers come from
  the functional requirements in the plan.
- Never commit on `main`, `dev` or a `-dev` branch (except merges into `-dev`). Fix bugs on the
  feature branch.
- Conventional Commits only.
- **If the user asks for something that conflicts with this workflow, point out the conflict and the
  correct step before acting.**
- On 2026-10-29 the maintainer delegated code review and merging to Claude (they don't read Rust),
  including pushing feature and `-dev` branches and opening and merging pull requests into `dev`
  and `main`. Merge a pull request only when both CI jobs are green (never while a check is
  pending) and an independent review agent with fresh context found nothing blocking; fix findings
  on the feature branch first. Post the review summary as a PR comment. The maintainer's
  behavioural OK, from a short "try this" list, gates PRs to `main` (release-please's pull requests
  follow the exception below; Dependabot's need CI and the review, as in docs/git-workflow.md).
  Squash merges to `main` keep the `Co-Authored-By: Claude` line in their body when Claude wrote
  the change.
- **Release-please exception:** a release-please pull request may be merged without the agent
  review only when it changes nothing but the routine version bump, release metadata
  (`.release-please-manifest.json` and the version fields of `package.json`, `package-lock.json`,
  `Cargo.toml` and `Cargo.lock`) and the generated `CHANGELOG.md` entry. Check its files and diff
  before merging; anything else in it gets the standard review. Its required CI checks must be green
  on its latest commit (approve the held run first, docs/git-workflow.md step 7), and it's merged
  only after the maintainer's explicit "release".
- Never create remote repositories, change repository visibility or settings, or force-push without
  explicit confirmation.

## Engineering rules

- Performance first: no polling timers, no keyboard hook outside Auto mode, nothing written to disk
  except `settings.json` and `my-words.json` (and only on change). No temp files left behind: atomic
  saves use a transient file that is renamed over the real one at once, and a leftover from a crash
  is removed on the next start. No default logs.
- Data, not code: layouts, word packs, normalization rules, digit maps, UI strings and theme tokens
  are data or config.
- `miftah-core` stays pure: no Windows APIs, no I/O. Everything OS-specific goes in
  `src-tauri/src/platform/win/`.
- CSS uses logical properties only (stylelint enforces it) so Arabic mirrors correctly. The keyboard
  template is the one deliberate exception: it keeps physical LTR key order.
- Every UI string goes in both `src/locales/en.json` and `src/locales/ar.json`.
- Tests that cover a scenario carry its ID in the name (`s14_lam_alef_reads_as_g_h`).
- When behaviour changes, update `docs/flows.md` and `docs/scenarios.md` in the same branch. Record
  significant decisions as a new ADR.
