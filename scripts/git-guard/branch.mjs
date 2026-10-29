import { currentBranch, isMergeInProgress, report } from "./git.mjs";
import { checkCommit } from "./lib.mjs";

report(checkCommit({ branch: currentBranch(), isMerge: isMergeInProgress() }));
