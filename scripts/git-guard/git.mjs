// Thin git I/O used by the hook entry points. The rules themselves live in lib.mjs.
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";

const FETCH_TIMEOUT_MS = 5000;

function tryGit(args, options = {}) {
  try {
    return execFileSync("git", args, {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      ...options,
    }).trim();
  } catch {
    return null;
  }
}

/** The branch name, also on an unborn branch; "HEAD" only when HEAD is detached. */
export const currentBranch = () => tryGit(["symbolic-ref", "--short", "-q", "HEAD"]) ?? "HEAD";

export function isMergeInProgress() {
  const mergeHead = tryGit(["rev-parse", "--git-path", "MERGE_HEAD"]);
  return mergeHead !== null && existsSync(mergeHead);
}

const normalizeUrl = (url) =>
  url
    .trim()
    .replace(/\/+$/, "")
    .replace(/\.git$/, "")
    .toLowerCase();

/** Maps git's push target (a remote name or any of its fetch/push URLs) to a remote name, or null. */
export function resolveRemote(target) {
  const remotes = (tryGit(["remote"]) ?? "").split(/\r?\n/).filter(Boolean);
  if (remotes.includes(target)) return target;
  const wanted = normalizeUrl(target);
  return (
    remotes.find((name) =>
      [
        ["remote", "get-url", "--all", name],
        ["remote", "get-url", "--push", "--all", name],
      ]
        .flatMap((args) => (tryGit(args) ?? "").split(/\r?\n/))
        .filter(Boolean)
        .some((url) => normalizeUrl(url) === wanted),
    ) ?? null
  );
}

/**
 * Refreshes the remote's tracking refs with one fetch of its configured refspec, so a branch that
 * doesn't exist yet can't make the fetch fail. It never prompts for credentials, and when the
 * remote is unreachable it gives up after one timeout and the last fetched refs are used.
 */
export function fetchQuietly(remote) {
  tryGit(["fetch", "--quiet", "--no-auto-maintenance", remote], {
    env: { ...process.env, GIT_TERMINAL_PROMPT: "0", GCM_INTERACTIVE: "never" },
    timeout: FETCH_TIMEOUT_MS,
  });
}

/** True/false when `ancestor` exists, null when it doesn't (for example no remote yet). */
export function isAncestor(ancestor, commit) {
  if (tryGit(["rev-parse", "--verify", "--quiet", ancestor]) === null) return null;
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
