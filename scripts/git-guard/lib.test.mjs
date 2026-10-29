import { describe, expect, it } from "vitest";
import {
  checkCommit,
  checkCommitMessage,
  checkPush,
  featureOf,
  isDevBranch,
  needsAncestryCheck,
  unverifiedRemote,
} from "./lib.mjs";

describe("branch names", () => {
  it("recognises -dev branches and their feature branch", () => {
    expect(isDevBranch("feature/FR-5-manual-convert-dev")).toBe(true);
    expect(isDevBranch("feature/FR-5-manual-convert")).toBe(false);
    expect(featureOf("feature/FR-5-manual-convert-dev")).toBe("feature/FR-5-manual-convert");
  });

  it("only treats -dev as the suffix when the rest is a valid feature branch", () => {
    // "feature/FR-9" is not a valid feature branch, so "feature/FR-9-dev" is a feature named "dev".
    expect(isDevBranch("feature/FR-9-dev")).toBe(false);
    expect(checkCommit({ branch: "feature/FR-9-dev", isMerge: false }).level).toBe("ok");
  });
});

describe("checkCommit", () => {
  it("blocks commits on main and dev (step 1)", () => {
    expect(checkCommit({ branch: "main", isMerge: false }).level).toBe("block");
    expect(checkCommit({ branch: "dev", isMerge: false }).level).toBe("block");
  });

  it("blocks fixes on a -dev branch but allows merges into it (step 5)", () => {
    const branch = "feature/FR-5-manual-convert-dev";
    const fix = checkCommit({ branch, isMerge: false });
    expect(fix.level).toBe("block");
    expect(fix.message).toContain("git switch feature/FR-5-manual-convert");
    expect(checkCommit({ branch, isMerge: true }).level).toBe("ok");
  });

  it("accepts feature branches, including FR breakdowns", () => {
    expect(checkCommit({ branch: "feature/FR-0-foundation", isMerge: false }).level).toBe("ok");
    expect(checkCommit({ branch: "feature/FR-5.2-clipboard-fallback", isMerge: false }).level).toBe(
      "ok",
    );
  });

  it("warns about other branch names", () => {
    expect(checkCommit({ branch: "my-stuff", isMerge: false }).level).toBe("warn");
    expect(checkCommit({ branch: "feature/manual", isMerge: false }).level).toBe("warn");
  });
});

describe("checkCommitMessage", () => {
  it("accepts Conventional Commits and the subjects git writes itself", () => {
    for (const message of [
      "feat(convert): resolve lam-alef with the word packs",
      "fix: keep the old shortcut",
      "refactor(core)!: rename keymap types",
      'Revert "feat: add tray"',
      'Reapply "feat: add tray"',
      "fixup! feat: add tray",
      "# comment line\n\nchore: initial commit\n\nbody",
    ]) {
      expect(checkCommitMessage(message).level, message).toBe("ok");
    }
  });

  it("accepts any merge commit while a merge is in progress, whatever git wrote", () => {
    for (const message of [
      "Merge remote-tracking branch 'origin/dev' into feature/FR-5-manual-convert-dev",
      "Merge remote-tracking branches 'origin/a' and 'origin/b'",
      "Merge tags 'v1' and 'v2'",
    ]) {
      expect(checkCommitMessage(message, { isMerge: true }).level, message).toBe("ok");
    }
  });

  it("blocks free-form subjects (step 2)", () => {
    expect(checkCommitMessage("stuff").level).toBe("block");
    expect(checkCommitMessage("Feat: capitalised type").level).toBe("block");
  });

  it("blocks hand-written subjects that merely start with Merge", () => {
    expect(checkCommitMessage("Merge the hotkey and tray menus").level).toBe("block");
    expect(checkCommitMessage("Merge branch cleanup work").level).toBe("block");
  });

  it("explains the length limit instead of blaming the format", () => {
    const tooLong = checkCommitMessage(`feat(convert): ${"x".repeat(100)}`);
    expect(tooLong.level).toBe("block");
    expect(tooLong.message).toContain("or fewer");
  });
});

describe("checkPush", () => {
  const base = { localBranch: "feature/FR-5-manual-convert", devMerged: true, mainMerged: true };

  it("blocks pushing straight to main or dev", () => {
    expect(checkPush({ ...base, remoteBranch: "main" }).level).toBe("block");
    expect(checkPush({ ...base, remoteBranch: "dev" }).level).toBe("block");
  });

  it("blocks deleting main or dev, allows deleting other branches", () => {
    const deletion = { localBranch: "(delete)", deleting: true, devMerged: null, mainMerged: null };
    const blocked = checkPush({ ...deletion, remoteBranch: "dev" });
    expect(blocked.level).toBe("block");
    expect(blocked.message).toContain("can't be deleted");
    expect(checkPush({ ...deletion, remoteBranch: "main" }).level).toBe("block");
    expect(checkPush({ ...deletion, remoteBranch: "feature/FR-5-manual-convert-dev" }).level).toBe(
      "ok",
    );
  });

  it("blocks a -dev branch that is missing the latest dev (step 3)", () => {
    const localBranch = "feature/FR-5-manual-convert-dev";
    expect(
      checkPush({ ...base, localBranch, remoteBranch: localBranch, devMerged: false }).level,
    ).toBe("block");
    expect(
      checkPush({ ...base, localBranch, remoteBranch: localBranch, devMerged: null }).level,
    ).toBe("ok");
  });

  it("warns when a feature branch is behind main (step 6)", () => {
    expect(checkPush({ ...base, remoteBranch: base.localBranch, mainMerged: false }).level).toBe(
      "warn",
    );
    expect(checkPush({ ...base, remoteBranch: base.localBranch }).level).toBe("ok");
  });

  it("names the actual remote in its fix hints", () => {
    const localBranch = "feature/FR-5-manual-convert-dev";
    const verdict = checkPush({
      ...base,
      localBranch,
      remoteBranch: localBranch,
      remote: "upstream",
      devMerged: false,
    });
    expect(verdict.message).toContain("git fetch upstream && git merge upstream/dev");
  });

  it("only fetches for non-deleting pushes of feature branches", () => {
    expect(needsAncestryCheck({ localBranch: "feature/FR-5-manual-convert" })).toBe(true);
    expect(needsAncestryCheck({ localBranch: "feature/FR-5-manual-convert-dev" })).toBe(true);
    expect(needsAncestryCheck({ localBranch: "(delete)", deleting: true })).toBe(false);
    expect(needsAncestryCheck({ localBranch: "refs/tags/v1.0.0" })).toBe(false);
  });

  it("warns when the push target can't be checked", () => {
    const warning = unverifiedRemote("git@github.com:ghaidapy/miftah.git");
    expect(warning.level).toBe("warn");
    expect(warning.message).toContain("git push origin");
  });
});
