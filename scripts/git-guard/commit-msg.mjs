import { readFileSync } from "node:fs";
import { isMergeInProgress, report } from "./git.mjs";
import { checkCommitMessage } from "./lib.mjs";

const messageFile = process.argv[2];
if (!messageFile) {
  console.error("commit-msg guard: missing message file argument");
  process.exit(1);
}
report(checkCommitMessage(readFileSync(messageFile, "utf8"), { isMerge: isMergeInProgress() }));
