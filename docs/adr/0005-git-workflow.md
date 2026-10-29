# 5. Branch workflow: feature → -dev → dev → main, with guardrails

- Status: accepted
- Date: 2026-10-29

## Context

The maintainer's team uses a branching guide with feature, dev, test and prod environments. Miftah
is maintained by one person, so the test and prod stages are unnecessary, but the discipline of
isolated feature branches and a dev integration branch is wanted, along with reminders when a step
is skipped.

## Decision

- Long-lived branches: `main` (production) and `dev` (integration and testing).
- Features branch from `main` as `feature/FR-<n>[.<m>]-<name>`, reach `dev` through a
  `<feature>-dev` branch that merges the latest `dev`, and reach `main` from the feature branch
  itself after approval.
- Bugs are fixed on the feature branch only.
- Conventional Commits, because release-please builds versions and the changelog from them.
- Guardrails: lefthook git hooks (rules in `scripts/git-guard/lib.mjs`, unit-tested) plus GitHub
  branch protection on `main` and `dev`.

## Consequences

- `dev` can hold unfinished work without it leaking into `main`.
- Mistakes are caught at commit or push time with the exact command to fix them.
- Dependabot pull requests target `main` directly and rely on CI.
- Details: [docs/git-workflow.md](../git-workflow.md).
