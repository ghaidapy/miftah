# 15. Releases are cut by release-please and published once built

- Status: accepted
- Date: 2026-12-08
- Part of delivery (FR-12.3)

## Context

Commits follow Conventional Commits, so each release's version and changelog can come from them.
A release changes the version in five files (`package.json`, `package-lock.json`, the workspace
`Cargo.toml`, `Cargo.lock` and `tauri.conf.json`), gets a tag, and needs the installer built and
signed with the update key (ADR 0014), with its `.sig` and a `latest.json` that names it. Every
installed copy asks for `releases/latest/download/latest.json`, so a release that shows before
`latest.json` is attached makes every check fail until it is.

The repository's `GITHUB_TOKEN` starts no other workflows: a pull request it opens gets no CI, and a
release it creates no `release` event. GitHub Actions may open pull requests only once the
repository allows it.

## Decision

- **release-please** ([release.yml](../../.github/workflows/release.yml), release-please-action
  v5) runs on each push to `main` and keeps one pull request open, "chore: release x.y.z", with the
  next version in all five files and its `CHANGELOG.md` entry. `release-please-config.json` holds
  the files and the changelog's sections; `.release-please-manifest.json` holds the last version.
  Before 1.0, a feature bumps the minor version and so does a breaking change; a fix bumps the
  patch.
- **CI runs on the release pull request** because the release workflow starts it with a
  `workflow_dispatch`, the one event `GITHUB_TOKEN` may start. Its checks land on the pull
  request's head commit, so the pull request shows them like any other.
- **Merging the release pull request** goes through the maintainer's OK, like every pull request
  into `main` ([git workflow](../git-workflow.md)). release-please then creates the release as a
  **draft** with its tag. The same workflow's build job (tauri-action v1) builds with
  `tauri.release.conf.json`, signs, and attaches the installer, its `.sig` and `latest.json`; only
  then does it publish the release and mark it latest. A failed build leaves a draft that no user
  or updater sees; running the job again finishes it.
- **The installer isn't code-signed** for v0.1.0 (no Authenticode certificate), so SmartScreen
  may warn when it's first run. Updates are still checked against Miftah's own update key.
- **The first release lists features only.** Its fixes fixed work that was never released, so the
  changelog hides fixes for v0.1.0 and shows them from v0.1.1.
- The repository goes public with v0.1.0, and its branch rules (`.github/rulesets/`) are enforced
  from then.

## Consequences

- Cutting a release is merging one pull request; nothing is built or uploaded by hand.
- The repository setting "Allow GitHub Actions to create and approve pull requests" must stay on.
- Commit subjects are release notes: a `feat:` or `fix:` subject is what users read.
- winget (S72) gets each release through a pull request to `microsoft/winget-pkgs`, made
  separately after the release is published.
