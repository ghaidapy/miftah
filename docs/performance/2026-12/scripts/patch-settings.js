// Applies the JavaScript statement in MB_PATCH to the settings object `j` of the scratch profile's
// settings.json, keeping the rest of the file as Miftah wrote it.
const fs = require("fs");
const path = process.argv[2];
const j = JSON.parse(fs.readFileSync(path, "utf8"));
new Function("j", process.env.MB_PATCH)(j);
fs.writeFileSync(path, JSON.stringify(j, null, 2) + "\n");
console.log("patched:", process.env.MB_PATCH);
