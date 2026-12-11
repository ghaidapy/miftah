# Git workflow

Every change goes **feature → `-dev` → dev → main**. `main` is production; `dev` is where work is
tested together before it ships. There are no separate test or prod branches: releases are cut
from `main`.

```mermaid
gitGraph
  commit id: "init"
  branch dev
  checkout main
  branch FR-4-packs
  commit id: "feat: packs"
  checkout main
  branch FR-5-manual
  commit id: "feat: hotkey"
  commit id: "feat: replace"
  branch FR-5-manual-dev
  merge dev
  checkout dev
  merge FR-5-manual-dev
  checkout FR-5-manual
  commit id: "fix: QA bug"
  checkout FR-5-manual-dev
  merge FR-5-manual
  checkout dev
  merge FR-5-manual-dev
  checkout main
  commit id: "feat: word packs (#4)" tag: "v0.0.9"
  checkout FR-5-manual
  merge main
  checkout main
  commit id: "feat: manual convert (#6)" tag: "v0.1.0"
```

The chart drops the `feature/` prefix to save space. The `-dev` branch absorbs dev's other
unfinished work, so that work never leaks into `main`. Each feature lands on `main` as one
squashed commit named after its pull request; `dev` keeps every commit.

## Who does what

Miftah is developed with AI assistance. This is how the work is split.

- **The maintainer** (Ghaida, [@ghaidapy](https://github.com/ghaidapy)) owns the product. That
  covers:
  - what Miftah does and how it behaves, and the requirements behind the specifications
    ([flows](flows.md), [scenarios](scenarios.md) as acceptance criteria, [ADRs](adr/));
  - trying each change in behaviour in a test build, from a short per-feature checklist;
  - the approval that sends a pull request to `main` ("FR-x OK");
  - the approval of every release;
  - if code signing through SignPath is set up later (ADR 0016), each release's signing request
    in SignPath, which only the maintainer can approve.
- **Claude** (Anthropic's AI assistant) drafts the specifications from the maintainer's
  requirements and writes most of the code and documentation. It works through the maintainer's
  GitHub account:
  - it pushes branches, opens pull requests and merges them into `dev`;
  - it merges a feature into `main` only after the maintainer's approval, and a release pull
    request only after the maintainer's "release"; Dependabot's updates are the exception below;
  - it approves the held CI runs of bot-opened pull requests (step 7);
  - it doesn't create repositories, change the repository's visibility or settings, or force-push
    without the maintainer's explicit confirmation.

  The commits it writes carry a `Co-Authored-By: Claude` line; the merge commits it makes usually
  don't. On `main`, the squashed commit of a change Claude wrote carries the line from FR-14.1
  (#94) on; earlier ones, #79 to #90, don't, and release-please's and Dependabot's never do.

- **Code review is done by AI**, not line by line by a person:
  - a separate Claude agent, with a fresh context, reviews each feature, fix and Dependabot pull
    request before it's merged;
  - findings are fixed on the feature branch;
  - the review's summary is posted on the pull request;
  - such a pull request is merged only when both CI jobs are green and that review found nothing
    blocking.
- **Release pull requests** (release-please's version bump and changelog) aren't reviewed by an
  agent when they hold only that: the version numbers, release metadata and the generated
  changelog entry. Anything else in one gets the standard review. They're merged after the
  maintainer's "release", once CI is green on their latest commit.
- **Dependabot's** dependency updates reach `main` once they pass CI and review, without a
  behaviour check (see the exceptions under Steps).
- **Contributors** send pull requests from a fork ([CONTRIBUTING](../CONTRIBUTING.md)); the same
  review and the maintainer's approval apply.

## Steps

1. **Start a feature branch from the latest main.**
   Name it `feature/FR-<n>[.<m>]-<name>`, using the functional-requirement number from the plan
   (or a breakdown of it).

   ```sh
   git fetch origin
   git switch -c feature/FR-5-manual-convert origin/main
   ```

2. **Do the work.** Commit to the feature branch with
   [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, …).
   On `main`, each pull request's title becomes its commit and its line in the release notes.

3. **Put it on dev.** From the feature branch, create a `-dev` branch, merge the latest dev into it,
   push, and open a pull request to `dev`. CI checks it, and an independent review reads it; then
   the maintainer gets a tryout installer and a short list to try.

   ```sh
   git switch -c feature/FR-5-manual-convert-dev
   git merge origin/dev
   git push -u origin feature/FR-5-manual-convert-dev
   ```

4. _(Test branch: not used. Miftah has no separate test environment.)_

5. **Fix bugs on the feature branch, never on `-dev`.** Then merge the feature branch into its
   `-dev` branch again and push.

   ```sh
   git switch feature/FR-5-manual-convert
   # fix, commit
   git switch feature/FR-5-manual-convert-dev
   git merge feature/FR-5-manual-convert
   git push
   ```

6. **Ship it.** After approval on dev, merge the latest main into the feature branch, push, and open
   a pull request to `main`.

   ```sh
   git switch feature/FR-5-manual-convert
   git fetch origin && git merge origin/main
   git push -u origin feature/FR-5-manual-convert
   ```

   Squash it into `main`: one commit with the pull request's conventional title, which becomes its
   line in the release notes (ADR 0015). `dev` keeps every commit. When Claude wrote the change,
   the body keeps its co-author line; otherwise it's empty.

   ```sh
   gh pr merge <n> --squash --subject "<the pull request's title> (#<n>)" \
     --body "Co-Authored-By: Claude <noreply@anthropic.com>"
   ```

7. **Release.** release-please keeps a pull request open on `main` with the next version and its
   changelog, built from the commit messages. A bot opens it, so GitHub runs its CI only once it's
   approved: before merging, approve the run on its latest commit (the run's page → Approve and run;
   if none is waiting, close and reopen the pull request). Merging it, after the maintainer's
   "release", creates the release as a draft; the release workflow builds and signs the installer,
   attaches it with its signature and `latest.json`, and then publishes the release
   ([ADR 0015](adr/0015-releases-are-cut-by-release-please-and-published-once-built.md)).

Two kinds of pull request target `main` directly:

- **Dependabot's** must pass CI and the review. One that needs code changes to pass is redone on a
  feature branch through the steps above, and closed.
- **A contributor's from a fork** (CONTRIBUTING → Sending a change) starts from `main` and plays the
  feature branch's part: the maintainer tries it on `dev` through a `-dev` branch that merges it
  (steps 3–5), named `feature/FR-<n>[.<m>]-<name>-dev` as the hooks expect, and merges the
  contributor's pull request into `main` after approval.

## Guardrails

Git hooks (installed by `npm install` through [lefthook](../lefthook.yml)) remind you when
something conflicts with these steps. The rules live in
[scripts/git-guard/lib.mjs](../scripts/git-guard/lib.mjs).

| If you try to…                                          | Then                                                        | Step |
| ------------------------------------------------------- | ----------------------------------------------------------- | ---- |
| Commit on `main` or `dev`                               | **Blocked**, with the command to start a feature branch     | 1    |
| Use a branch name outside `feature/FR-<n>-<name>[-dev]` | **Warning** with the pattern                                | 1    |
| Use a free-form commit message                          | **Blocked**, with Conventional Commit examples              | 2    |
| Commit a fix on a `-dev` branch                         | **Blocked**: fix on the feature branch, then merge it again | 5    |
| Push a `-dev` branch without the latest dev merged in   | **Blocked**: `git merge origin/dev` first                   | 3    |
| Push a feature branch that is behind main               | **Warning**: merge `origin/main` before the pull request    | 6    |
| Push straight to `main` or `dev`                        | **Blocked**: open a pull request instead                    | 3, 6 |

In a real emergency, `git commit --no-verify` skips the hooks.

## Branch protection on GitHub

The server-side rule for `main` and `dev` (pull request required, both CI jobs green, no force-push
or deletion) is saved in [.github/rulesets/protect-main-dev.json](../.github/rulesets/protect-main-dev.json)
and active on GitHub as "Protect main and dev"; the git hooks above add the local reminders. It was
enabled with:

```sh
gh api --method POST repos/ghaidapy/miftah/rulesets --input .github/rulesets/protect-main-dev.json
```
