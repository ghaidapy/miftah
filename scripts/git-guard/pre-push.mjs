// git runs this with the push target (remote name or URL) as the first argument and one line per
// ref on stdin: "<local ref> <local sha> <remote ref> <remote sha>".
import { readFileSync } from "node:fs";
import { fetchQuietly, isAncestor, report, resolveRemote } from "./git.mjs";
import { checkPush, unverifiedRemote } from "./lib.mjs";

const target = process.argv[2] || "origin";
const remote = resolveRemote(target);
if (remote === null) report(unverifiedRemote(target));
else fetchQuietly(remote, ["dev", "main"]); // offline: falls back to the last fetched refs

let input = "";
try {
  input = readFileSync(0, "utf8");
} catch {
  // No stdin (for example a manual run): nothing to check.
}

const ZERO_SHA = /^0+$/;
for (const line of input.split(/\r?\n/)) {
  const [localRef, localSha, remoteRef] = line.trim().split(/\s+/);
  if (!localRef || !localSha || !remoteRef) continue;
  const deleting = ZERO_SHA.test(localSha);
  const merged = (branch) =>
    remote === null || deleting ? null : isAncestor(`${remote}/${branch}`, localSha);
  report(
    checkPush({
      localBranch: localRef.replace(/^refs\/heads\//, ""),
      remoteBranch: remoteRef.replace(/^refs\/heads\//, ""),
      deleting,
      devMerged: merged("dev"),
      mainMerged: merged("main"),
    }),
  );
}
