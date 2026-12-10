// Checks claims from the independent review against run 6's raw data: full first-key-down to
// text-change latency, denominators, and whether mixed and multiline successes hold the exact
// expected text. Usage: node verify-review.js <benchDir>
const fs = require("fs");
const path = require("path");
const dir = process.argv[2];

function parseCsv(file) {
  const text = fs.readFileSync(file, "utf8").replace(/^﻿/, "");
  const records = []; let row = []; let cur = ""; let q = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (q) {
      if (ch === '"' && text[i + 1] === '"') { cur += '"'; i++; } else if (ch === '"') q = false; else cur += ch;
    } else if (ch === '"') q = true;
    else if (ch === ",") { row.push(cur); cur = ""; }
    else if (ch === "\n" || ch === "\r") {
      if (ch === "\r" && text[i + 1] === "\n") i++;
      row.push(cur); cur = ""; if (row.length > 1 || row[0] !== "") records.push(row); row = [];
    } else cur += ch;
  }
  if (cur !== "" || row.length) { row.push(cur); records.push(row); }
  const head = records[0];
  return records.slice(1).map((r) => Object.fromEntries(r.map((v, i) => [head[i], v])));
}
const quant = (arr, p) => {
  const s = [...arr].sort((a, b) => a - b); const i = (s.length - 1) * p; const lo = Math.floor(i); const hi = Math.ceil(i);
  return s[lo] + (s[hi] - s[lo]) * (i - lo);
};
const fmt = (a) => `n=${a.length} p50=${quant(a, 0.5).toFixed(1)} p95=${quant(a, 0.95).toFixed(1)} min=${Math.min(...a).toFixed(1)} max=${Math.max(...a).toFixed(1)}`;

for (const run of ["run6-gentle", "run5-tightpoll", "run7-typed"]) {
  const rows = parseCsv(path.join(dir, "raw", `manual-latency-${run}.csv`));
  const ok = rows.filter((r) => r.result_ok === "True");
  const n = (set, k) => set.map((r) => Number(r[k])).filter((v) => v >= 0 && !Number.isNaN(v));
  console.log(`${run}: converted ${ok.length}/${rows.length}`);
  console.log(`  first key down -> text changed   ${fmt(n(ok, "text_changed_ms"))}`);
  if (ok[0].text_after_release_ms !== undefined) console.log(`  keys up -> text changed          ${fmt(n(ok, "text_after_release_ms"))}`);
  console.log(`  first key down -> keys up (all)  ${fmt(n(rows, "keys_released_ms"))}`);
  if (ok[0].keyboard_after_release_ms !== undefined) console.log(`  keys up -> keyboard switched     ${fmt(n(ok, "keyboard_after_release_ms"))}`);
}

// Exact text of mixed and multiline successes (result_sample holds up to 40 characters).
const rows = parseCsv(path.join(dir, "raw", "manual-latency-run6-gentle.csv"));
const expect = { mixed: "مرحبا hello", en2ar_multiline: "مرحبا\rالسلام\rعليكم" };
for (const [c, want] of Object.entries(expect)) {
  const ok = rows.filter((r) => r.case === c && r.result_ok === "True");
  const norm = (t) => t.replace(/\r\n/g, "\r").trimEnd();
  const exact = ok.filter((r) => norm(r.result_sample) === want).length;
  const shown = [...new Set(ok.map((r) => JSON.stringify(r.result_sample)))];
  console.log(`${c}: ${exact}/${ok.length} successes hold exactly ${JSON.stringify(want)}; distinct results: ${shown.join(" ")}`);
}
