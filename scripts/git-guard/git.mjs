// Thin git I/O used by the hook entry points. The rules themselves live in lib.mjs.
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";

function tryGit(...args) {
  try {
    return execFileSync("git", args, {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim();
  } catch {
    return null;
  }
}

/** The branch name, also on an unborn branch; "HEAD" only when HEAD is detached. */
export const currentBranch = () => tryGit("symbolic-ref", "--short", "-q", "HEAD") ?? "HEAD";

export function isMergeInProgress() {
  const mergeHead = tryGit("rev-parse", "--git-path", "MERGE_HEAD");
  return mergeHead !== null && existsSync(mergeHead);
}

/** Maps git's push target (a remote name or a URL) to a configured remote name, or null. */
export function resolveRemote(target) {
  const remotes = (tryGit("remote") ?? "").split(/\r?\n/).filter(Boolean);
  if (remotes.includes(target)) return target;
  return remotes.find((name) => tryGit("remote", "get-url", name) === target) ?? null;
}

/** Refreshes the remote's dev and main refs so checks don't run against stale copies. */
export const fetchQuietly = (remote, branches) => tryGit("fetch", "--quiet", remote, ...branches);

/** True/false when `ancestor` exists, null when it doesn't (for example no remote yet). */
export function isAncestor(ancestor, commit) {
  if (tryGit("rev-parse", "--verify", "--quiet", ancestor) === null) return null;
  try {
    execFileSync("git", ["merge-base", "--is-ancestor", ancestor, commit], { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

/** Prints a verdict; a "block" makes the hook fail. */
export function report(verdict) {
  if (verdict.level === "ok") return;
  const blocked = verdict.level === "block";
  const print = blocked ? console.error : console.warn;
  print(`\n${blocked ? "✖" : "⚠"} ${verdict.message}\n  See docs/git-workflow.md\n`);
  if (blocked) process.exitCode = 1;
}
