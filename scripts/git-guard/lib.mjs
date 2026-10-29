// Pure rules for the branch-workflow guardrails (docs/git-workflow.md).
// No I/O here, so every rule is unit-tested in lib.test.mjs.

export const PROTECTED_BRANCHES = ["main", "dev"];
export const FEATURE_BRANCH = /^feature\/FR-\d+(?:\.\d+)*-[a-z0-9]+(?:-[a-z0-9]+)*$/;

const CONVENTIONAL =
  /^(feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert)(\([a-z0-9._/-]+\))?!?: \S.{0,99}$/;
const GIT_GENERATED = /^(Merge |Revert "|fixup! |squash! |amend! )/;

/** @typedef {{ level: "ok" | "warn" | "block", message?: string }} Verdict */

/** @type {Verdict} */
const OK = { level: "ok" };

/** @returns {Verdict} */
const verdict = (level, step, text) => ({
  level,
  message: `Miftah git guide, step ${step}: ${text}`,
});

export const isDevBranch = (branch) => FEATURE_BRANCH.test(branch) && branch.endsWith("-dev");
export const featureOf = (devBranch) => devBranch.slice(0, -"-dev".length);

/**
 * @param {{ branch: string, isMerge: boolean }} state
 * @returns {Verdict}
 */
export function checkCommit({ branch, isMerge }) {
  if (PROTECTED_BRANCHES.includes(branch)) {
    return verdict(
      "block",
      1,
      `you're committing on "${branch}". Work happens on a feature branch:\n` +
        "  git switch -c feature/FR-<n>-<name> origin/main",
    );
  }
  if (isDevBranch(branch) && !isMerge) {
    return verdict(
      "block",
      5,
      `"${branch}" only receives merges. Fix on the feature branch instead:\n` +
        `  git switch ${featureOf(branch)}\n` +
        `then merge it into ${branch} again.`,
    );
  }
  if (branch !== "HEAD" && !FEATURE_BRANCH.test(branch)) {
    return verdict(
      "warn",
      1,
      `branch "${branch}" doesn't follow feature/FR-<n>[.<m>]-<name>[-dev].`,
    );
  }
  return OK;
}

/**
 * @param {string} message full commit message, as git writes it to COMMIT_EDITMSG
 * @returns {Verdict}
 */
export function checkCommitMessage(message) {
  const subject =
    message
      .split(/\r?\n/)
      .map((line) => line.trim())
      .find((line) => line !== "" && !line.startsWith("#")) ?? "";
  if (GIT_GENERATED.test(subject) || CONVENTIONAL.test(subject)) return OK;
  return verdict(
    "block",
    2,
    "the commit subject must follow Conventional Commits (releases are built from it), e.g.\n" +
      "  feat(convert): resolve lam-alef with the word packs\n" +
      "  fix(hotkey): keep the old shortcut when the new one is taken\n" +
      `Got: "${subject}"`,
  );
}

/**
 * `devMerged` / `mainMerged` are null when the remote branch doesn't exist yet.
 * @param {{ localBranch: string, remoteBranch: string, devMerged: boolean | null, mainMerged: boolean | null }} push
 * @returns {Verdict}
 */
export function checkPush({ localBranch, remoteBranch, devMerged, mainMerged }) {
  if (PROTECTED_BRANCHES.includes(remoteBranch)) {
    return verdict(
      "block",
      remoteBranch === "dev" ? 3 : 6,
      `don't push straight to "${remoteBranch}". Open a pull request instead.`,
    );
  }
  if (isDevBranch(localBranch) && devMerged === false) {
    return verdict(
      "block",
      3,
      `"${localBranch}" is missing the latest dev. Run:\n  git fetch origin && git merge origin/dev`,
    );
  }
  if (FEATURE_BRANCH.test(localBranch) && !isDevBranch(localBranch) && mainMerged === false) {
    return verdict(
      "warn",
      6,
      `"${localBranch}" is behind main. Before the pull request to main, run:\n` +
        "  git fetch origin && git merge origin/main",
    );
  }
  return OK;
}
