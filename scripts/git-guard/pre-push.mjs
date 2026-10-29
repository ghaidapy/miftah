// git passes one line per ref on stdin: "<local ref> <local sha> <remote ref> <remote sha>".
import { readFileSync } from "node:fs";
import { isAncestor, report } from "./git.mjs";
import { checkPush } from "./lib.mjs";

const remote = process.argv[2] || "origin";
let input = "";
try {
  input = readFileSync(0, "utf8");
} catch {
  // No stdin (for example a manual run): nothing to check.
}

for (const line of input.split(/\r?\n/)) {
  const [localRef, localSha, remoteRef] = line.trim().split(/\s+/);
  if (!localRef || !localSha || !remoteRef || /^0+$/.test(localSha)) continue; // deletions
  report(
    checkPush({
      localBranch: localRef.replace(/^refs\/heads\//, ""),
      remoteBranch: remoteRef.replace(/^refs\/heads\//, ""),
      devMerged: isAncestor(`${remote}/dev`, localSha),
      mainMerged: isAncestor(`${remote}/main`, localSha),
    }),
  );
}
