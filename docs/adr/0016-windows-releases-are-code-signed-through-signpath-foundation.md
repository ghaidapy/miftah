# 16. Windows releases are code-signed through the SignPath Foundation

- Status: proposed (SignPath declined the application for now on 2026-12-11; to apply again once
  Miftah is better known, see [Application](#application))
- Date: 2026-12-09
- Next phase, backlog B-4 (FR-13)

## Context

Miftah's installer has no Windows code-signing signature. Windows SmartScreen warns about an
unsigned download it doesn't know, and asks for **More info** → **Run anyway**; some people stop
there. Miftah's own update key (ADR 0014) proves an update came from this project, but Windows
doesn't know that key.

A code-signing certificate is the way to SmartScreen's trust. The options:

- **Buy a certificate** in the maintainer's name: a yearly cost, a hardware token or cloud key
  store, and a reputation that starts at zero.
- **A paid cloud signing service**, with the same reputation question and its own eligibility
  rules.
- **The SignPath Foundation**: free for open-source projects. It signs with its own certificate,
  shared by many projects, through a GitHub Actions integration. Its
  [terms](https://signpath.org/terms) fit Miftah:
  - the code is under an OSI license (MIT), and nothing is proprietary; the word lists in
    `packs/` are data under CC BY-SA 4.0, an open content license rather than an OSI one, which
    the SignPath application states;
  - already released;
  - built automatically on GitHub-hosted runners.

## Decision

**Apply to the SignPath Foundation, and sign each Windows release through it once approved.**

- **The code signing policy** is in the README: SignPath's credit and the team's roles (both from
  the next application on; see [Application](#application)), and a link to the
  [privacy policy](../../PRIVACY.md). Every release page links to it. Miftah collects no
  personal data; its only network requests are for updates, which the policy describes: automatic
  checks, which General can turn off, and the checks and downloads the user starts. On a first
  install, the installer asks whether Miftah should start with Windows, and the same question says
  it checks for updates (ADR 0013), so neither starts unannounced.
- **Roles.** The maintainer is the project's committer and approver. Code is written by Claude
  through the maintainer's GitHub account and reviewed by a separate Claude agent; the maintainer
  approves every change in behaviour before it reaches `main`, and every release
  ([git workflow → Who does what](../git-workflow.md#who-does-what)). Changes from other people
  arrive as pull requests and are reviewed before they're merged, and nobody else can write to the
  repository.
- **Signing.** Once approved, the release workflow hands the built installer to SignPath and waits
  for the signed file. Only then does it compute the update signature (`.sig`) and `latest.json`,
  because Windows signing changes the file's bytes.
- **Approval per release.** The maintainer approves each signing request by hand in SignPath, with
  multi-factor authentication there and on GitHub, as SignPath requires. That approval is the
  maintainer's own: Claude, which reviews and merges pull requests under the maintainer's GitHub
  account, never holds SignPath access.

## Consequences

- Windows shows **SignPath Foundation** as the publisher, not Miftah.
- SmartScreen should warn less, because the shared certificate has its own reputation, but neither
  SignPath nor Microsoft promises that it never warns.
- Each release waits for the maintainer's approval in SignPath before it's published.
- Until SignPath approves, releases stay unsigned, and the README says so.
- The installer is signed first. The app inside it (`miftah.exe`) can be signed in a later step,
  which would help with antivirus tools that flag keyboard hooks.

## Application

- **2026-12-11:** the maintainer applied. SignPath declined the same day, not over the code: the
  Foundation signs in its own name only for projects that already show public trust and
  visibility, such as stars, forks and contributors, outside articles or discussions, institutional
  backing, and sustained activity. Miftah's public beta had come out three days earlier. SignPath
  invited a new application once Miftah is more widely known, and offered its paid subscription
  as another route.
- Until a new application succeeds, releases stay unsigned, and the README no longer carries
  SignPath's credit line; it goes back with the next application, since SignPath requires the
  download page to credit it. A paid route would be a new decision.
- **2026-12-12:** the maintainer took the team roles out of the README's code signing policy, to
  keep the README about the product and its creator. They go back, as the Roles bullet above
  describes them, with the next application, whose policy must list committers, reviewers and
  approvers. Until then they're documented in
  [git workflow → Who does what](../git-workflow.md#who-does-what).

## Open question

- **Does AI code review meet SignPath's review requirement?** SignPath's terms ask that changes
  proposed by people who aren't committers (pull requests) be reviewed by a team member. Here
  Claude's commits go through the committer's account, and code, including contributors' pull
  requests, is reviewed by an AI agent; the maintainer approves every change in behaviour and every
  release. Nothing assumes SignPath accepts this; it's to be clarified with SignPath in the next
  application, and if SignPath needs another arrangement, this ADR and the roles the README then
  lists change with it.
