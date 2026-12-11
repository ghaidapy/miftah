# 15. Releases are cut by release-please and published once built

- Status: accepted
- Date: 2026-12-08
- Part of delivery (FR-12.3); amended 2026-12-09 (FR-12.5): CI on the release pull request runs
  once approved

## Context

Commits follow Conventional Commits, so each release's version and changelog can come from them.
A release changes the version (in `package.json`, `package-lock.json`, the workspace `Cargo.toml`
and `Cargo.lock`; `tauri.conf.json` reads it from `package.json`), gets a tag, and needs the
installer built and signed with the update key (ADR 0014), with its `.sig` and a `latest.json`
that names it. Every installed copy asks for `releases/latest/download/latest.json`, so a release
that shows before `latest.json` is attached makes every check fail until it is. The update key is
the root of trust for every installed copy: whatever it signs, they install.

The repository's `GITHUB_TOKEN` starts no other workflows on its own: a pull request it opens gets
CI only once someone approves the run, and a release it creates no `release` event. GitHub Actions
may open pull requests only once the repository allows it. release-please reads `main`'s commits
newest first by date, and stops at the last release.

## Decision

- **release-please** ([release.yml](../../.github/workflows/release.yml), release-please-action
  v5) runs on each push to `main` and keeps one pull request open, "chore(main): release x.y.z",
  with the next version and its `CHANGELOG.md` entry. `release-please-config.json` holds the files
  and the changelog's sections; `.release-please-manifest.json` holds the last version. Before 1.0,
  a feature bumps the minor version and so does a breaking change; a fix bumps the patch.
- **Pull requests are squashed into `main`**, one commit each with the pull request's
  conventional title ("feat: signed auto-updates (FR-12.2)"). Those titles are the release notes,
  one line per change. With merge commits, release-please would list a change twice (its commits
  and its title), or miss it: commits made before a release but merged after it are older than the
  release, and a walk by date stops there. `dev` keeps every commit.
- **CI runs on the release pull request once it is approved.** GitHub runs workflows on a pull
  request that github-actions[bot] opened only after someone with write access approves the run
  (the run's page → Approve and run), so code a bot generated never runs workflows unattended
  ([GitHub changelog, May 2026](https://github.blog/changelog/2026-05-21-bot-created-pull-requests-can-run-workflows-if-approved)).
  Each update of the pull request brings a new run to approve; before merging, approve the one on
  its latest commit. If no run is waiting, closing and reopening the pull request starts one.
  Until v0.1.1 the workflow also started CI itself
  with a `workflow_dispatch`; those checks didn't count for the pull request, which stayed
  blocked, so FR-12.5 removed that job.
- **Merging the release pull request** goes through the maintainer's OK, like every pull request
  into `main` ([git workflow](../git-workflow.md)). release-please then creates the release as a
  **draft** with its tag. The same workflow's build job (tauri-action v1) builds with
  `tauri.release.conf.json`, signs, and attaches the installer, its `.sig` and `latest.json`; only
  then does it publish the release and mark it latest. The build passes cargo `--locked`, so the
  installer holds exactly the dependency versions in `Cargo.lock` that CI tested (FR-0.3). A
  failed build leaves a draft that no user or updater sees; running the workflow by hand with its
  tag finishes it.
- **The key lives in a `release` environment** that only `main` may use, so a workflow edited
  on another branch can't reach it. The job that holds it pins its actions by commit, restores no
  cache, keeps no git credentials, installs Rust with the runner's own rustup, and builds only a tag
  that is on `main`. (GitHub offers environments to private repositories only on paid plans, so
  the key moved there when the repository went public; until then it was a repository secret.)
- **`latest.json` points at the release's own download link**
  (`github.com/…/releases/download/<tag>/<installer>`). tauri-action writes API links, which
  allow 60 requests an hour per address without a token, so users behind one shared address could
  fail to update.
- **The installer isn't code-signed** for v0.1.0 (no Authenticode certificate), so SmartScreen
  may warn when it's first run. Updates are still checked against Miftah's own update key.
- **The first release, v0.1.0, is cut by hand, once**, with notes written for a first release:
  some 350 commits from before any release would make poor ones. release-please starts from there:
  the manifest says 0.1.0, and `bootstrap-sha` keeps it from reading the history before this
  pipeline. The steps, in order:
  1. Squash this pipeline into `main` under a `ci:` title, and merge nothing else into `main`
     until v0.1.0 is tagged: a `feat:` or `fix:` there first would open a release pull request
     for a version after 0.1.0, which release-please would then never close (close it by hand).
  2. Remove the repository-wide copy of the key, so a public repository never holds it outside
     the environment. Make the repository public, then turn on its branch rules, the `release`
     environment with the key, and private vulnerability reporting. The environment's rule is
     Deployment branches and tags → Selected branches and tags → a rule with Ref type Branch and
     the name `main`. "Protected branches only" won't do: it counts classic branch protection,
     not rulesets, so it would let every branch in.
  3. Push the tag `v0.1.0` at `main` (a draft release doesn't create its tag), create a draft
     release for it with the notes, and run the release workflow by hand with `tag=v0.1.0`.
- The repository went public on 8 December 2026, just before v0.1.0 was built (step 2), and its
  branch rules (`.github/rulesets/`) are enforced from then.

## Consequences

- Cutting a release is merging one pull request; nothing is built or uploaded by hand.
- The repository setting "Allow GitHub Actions to create and approve pull requests" must stay on.
- A release pull request's CI waits for an approval on its latest commit before it runs.
- Pull request titles into `main` are release notes: a `feat:` or `fix:` title is what users read.
- `main`'s history is one commit per pull request; the detail stays on `dev` and in the pull
  requests.
- winget (S72) gets each release through a pull request to `microsoft/winget-pkgs`, made
  separately after the release is published.
