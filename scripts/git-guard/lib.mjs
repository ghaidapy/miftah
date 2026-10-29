// Pure rules for the branch-workflow guardrails (docs/git-workflow.md).
// No I/O here, so every rule is unit-tested in lib.test.mjs.

export const PROTECTED_BRANCHES = ["main", "dev"];
export const FEATURE_BRANCH = /^feature\/FR-\d+(?:\.\d+)*-[a-z0-9]+(?:-[a-z0-9]+)*$/;
export const MAX_SUBJECT_LENGTH = 100;

const CONVENTIONAL =
  /^(feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert)(\([a-z0-9._/-]+\))?!?: \S/;
// Merge commits are recognised from git's state (MERGE_HEAD), not their wording; these are the
// other subjects git writes itself.
const GIT_GENERATED = /^(Revert "|Reapply "|fixup! |squash! |amend! )/;

/** @typedef {{ level: "ok" | "warn" | "block", message?: string }} Verdict */

/** @type {Verdict} */
const OK = { level: "ok" };

/** @returns {Verdict} */
const verdict = (level, step, text) => ({
  level,
  message: `Miftah git guide, step ${step}: ${text}`,
});

export const featureOf = (devBranch) => devBranch.slice(0, -"-dev".length);

/** A `-dev` branch is a valid feature branch name plus the reserved `-dev` suffix. */
export const isDevBranch = (branch) =>
  branch.endsWith("-dev") && FEATURE_BRANCH.test(featureOf(branch));

/**
 * `branch` is "HEAD" only when HEAD is detached.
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
 * @param {{ isMerge?: boolean }} [state] isMerge: a merge is in progress (git wrote the message)
 * @returns {Verdict}
 */
export function checkCommitMessage(message, { isMerge = false } = {}) {
  if (isMerge) return OK;
  const subject =
    message
      .split(/\r?\n/)
      .map((line) => line.trim())
      .find((line) => line !== "" && !line.startsWith("#")) ?? "";
  if (GIT_GENERATED.test(subject)) return OK;
  if (!CONVENTIONAL.test(subject)) {
    return verdict(
      "block",
      2,
      "the commit subject must follow Conventional Commits (releases are built from it), e.g.\n" +
        "  feat(convert): resolve lam-alef with the word packs\n" +
        "  fix(hotkey): keep the old shortcut when the new one is taken\n" +
        `Got: "${subject}"`,
    );
  }
  if (subject.length > MAX_SUBJECT_LENGTH) {
    return verdict(
      "block",
      2,
      `the commit subject is ${subject.length} characters; keep it to ${MAX_SUBJECT_LENGTH} ` +
        "or fewer and put details in the body.",
    );
  }
  return OK;
}

/** Whether a pushed ref needs the dev/main ancestry checks (and so a fresh fetch). */
export const needsAncestryCheck = ({ localBranch, deleting = false }) =>
  !deleting && FEATURE_BRANCH.test(localBranch);

/**
 * `devMerged` / `mainMerged` are null when they couldn't be checked (no such remote branch yet).
 * @param {{ localBranch: string, remoteBranch: string, deleting?: boolean, remote?: string,
 *           devMerged: boolean | null, mainMerged: boolean | null }} push
 * @returns {Verdict}
 */
export function checkPush({
  localBranch,
  remoteBranch,
  deleting = false,
  remote = "origin",
  devMerged,
  mainMerged,
}) {
  if (PROTECTED_BRANCHES.includes(remoteBranch)) {
    return deleting
      ? verdict("block", 1, `"${remoteBranch}" is a permanent branch and can't be deleted.`)
      : verdict(
          "block",
          remoteBranch === "dev" ? 3 : 6,
          `don't push straight to "${remoteBranch}". Open a pull request instead.`,
        );
  }
  if (deleting) return OK;
  if (isDevBranch(localBranch) && devMerged === false) {
    return verdict(
      "block",
      3,
      `"${localBranch}" is missing the latest dev. Run:\n` +
        `  git fetch ${remote} && git merge ${remote}/dev`,
    );
  }
  if (FEATURE_BRANCH.test(localBranch) && !isDevBranch(localBranch) && mainMerged === false) {
    return verdict(
      "warn",
      6,
      `"${localBranch}" is behind main. Before the pull request to main, run:\n` +
        `  git fetch ${remote} && git merge ${remote}/main`,
    );
  }
  return OK;
}

/**
 * The push target couldn't be matched to a configured remote (for example a raw URL).
 * @param {string} target
 * @returns {Verdict}
 */
export const unverifiedRemote = (target) =>
  verdict(
    "warn",
    3,
    `couldn't check "${target}" against dev and main. Push with the remote name instead, e.g.\n` +
      "  git push origin <branch>",
  );
