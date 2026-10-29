// git runs this with the push target (remote name or URL) as the first argument and one line per
// ref on stdin: "<local ref> <local sha> <remote ref> <remote sha>".
import { readFileSync } from "node:fs";
import { fetchQuietly, isAncestor, report, resolveRemote } from "./git.mjs";
import { checkPush, needsAncestryCheck, unverifiedRemote } from "./lib.mjs";

let input = "";
try {
  input = readFileSync(0, "utf8");
} catch {
  // No stdin (for example a manual run): nothing to check.
}

const ZERO_SHA = /^0+$/;
const pushes = input
  .split(/\r?\n/)
  .map((line) => line.trim().split(/\s+/))
  .filter(([localRef, localSha, remoteRef]) => localRef && localSha && remoteRef)
  .map(([localRef, localSha, remoteRef]) => ({
    localSha,
    localBranch: localRef.replace(/^refs\/heads\//, ""),
    remoteBranch: remoteRef.replace(/^refs\/heads\//, ""),
    deleting: ZERO_SHA.test(localSha),
  }));

const target = process.argv[2] || "origin";
const remote = resolveRemote(target);
const needsCheck = pushes.some(needsAncestryCheck);
if (needsCheck && remote === null) report(unverifiedRemote(target));
if (needsCheck && remote !== null) fetchQuietly(remote);

for (const push of pushes) {
  const merged = (branch) =>
    remote === null || !needsAncestryCheck(push)
      ? null
      : isAncestor(`${remote}/${branch}`, push.localSha);
  report(
    checkPush({
      ...push,
      remote: remote ?? "origin",
      devMerged: merged("dev"),
      mainMerged: merged("main"),
    }),
  );
}
