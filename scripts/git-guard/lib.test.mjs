import { describe, expect, it } from "vitest";
import { checkCommit, checkCommitMessage, checkPush, featureOf, isDevBranch } from "./lib.mjs";

describe("branch names", () => {
  it("recognises -dev branches and their feature branch", () => {
    expect(isDevBranch("feature/FR-5-manual-convert-dev")).toBe(true);
    expect(isDevBranch("feature/FR-5-manual-convert")).toBe(false);
    expect(featureOf("feature/FR-5-manual-convert-dev")).toBe("feature/FR-5-manual-convert");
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
  it("accepts Conventional Commits and git-generated subjects", () => {
    for (const message of [
      "feat(convert): resolve lam-alef with the word packs",
      "fix: keep the old shortcut",
      "refactor(core)!: rename keymap types",
      "Merge remote-tracking branch 'origin/dev' into feature/FR-5-manual-convert-dev",
      "# comment line\n\nchore: initial commit\n\nbody",
    ]) {
      expect(checkCommitMessage(message).level, message).toBe("ok");
    }
  });

  it("blocks free-form subjects (step 2)", () => {
    expect(checkCommitMessage("stuff").level).toBe("block");
    expect(checkCommitMessage("Feat: capitalised type").level).toBe("block");
  });
});

describe("checkPush", () => {
  const base = { localBranch: "feature/FR-5-manual-convert", devMerged: true, mainMerged: true };

  it("blocks pushing straight to main or dev", () => {
    expect(checkPush({ ...base, remoteBranch: "main" }).level).toBe("block");
    expect(checkPush({ ...base, remoteBranch: "dev" }).level).toBe("block");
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
});
