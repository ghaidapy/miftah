// Summarizes a manual-latency CSV per case: successes, latency after the keys were let go (text
// replaced, keyboard switched) for successful trials, and what failed trials looked like.
// Usage: node manual-stats.js <csv> [--json out.json]
const fs = require("fs");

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
const q = (arr, p) => {
  if (!arr.length) return null;
  const s = [...arr].sort((a, b) => a - b); const i = (s.length - 1) * p; const lo = Math.floor(i); const hi = Math.ceil(i);
  return s[lo] + (s[hi] - s[lo]) * (i - lo);
};
const r1 = (x) => (x == null ? null : Math.round(x * 10) / 10);
const stat = (v) => (v.length ? { n: v.length, p50: r1(q(v, 0.5)), p95: r1(q(v, 0.95)), min: r1(Math.min(...v)), max: r1(Math.max(...v)) } : { n: 0 });

const [file, flag, outFile] = process.argv.slice(2);
const rows = parseCsv(file);
const byCase = {};
for (const r of rows) (byCase[r.case] ||= []).push(r);
const out = {};
for (const [c, rs] of Object.entries(byCase)) {
  const ok = rs.filter((r) => r.result_ok === "True");
  const bad = rs.filter((r) => r.result_ok !== "True");
  const num = (set, k) => set.map((r) => Number(r[k])).filter((v) => v >= 0 && !Number.isNaN(v));
  out[c] = {
    chars: Number(rs[0].chars), trials: rs.length, converted: ok.length,
    textAfterRelease: stat(num(ok, "text_after_release_ms")),
    keyboardAfterRelease: stat(num(ok, "keyboard_after_release_ms")),
    keysHeld: stat(rs.map((r) => Number(r.keys_released_ms))),
    clipChangesWhenConverted: [...new Set(ok.map((r) => r.clip_changes))].join("/"),
    failed: {
      count: bad.length,
      textChangedToSomethingElse: bad.filter((r) => Number(r.text_after_release_ms) >= 0).length,
      keyboardSwitchedAfterRelease: stat(num(bad, "keyboard_after_release_ms")),
      clipChanges: [...new Set(bad.map((r) => r.clip_changes))].join("/"),
      focusLeftTextBox: bad.filter((r) => r.focus_after && !/Document/.test(r.focus_after)).length,
      samples: [...new Set(bad.map((r) => JSON.stringify(r.result_sample).slice(0, 24)))].slice(0, 3),
    },
  };
}
for (const [c, v] of Object.entries(out)) {
  const t = v.textAfterRelease, k = v.keyboardAfterRelease, f = v.failed;
  console.log(`${c.padEnd(16)} ${String(v.converted).padStart(2)}/${v.trials}  text p50 ${t.p50} p95 ${t.p95} [${t.min}-${t.max}]  kb p50 ${k.p50 ?? "-"} p95 ${k.p95 ?? "-"}  clip ${v.clipChangesWhenConverted}` +
    (f.count ? `  | FAILED ${f.count}: other text ${f.textChangedToSomethingElse}, kb after ${f.keyboardSwitchedAfterRelease.p50 ?? "-"} ms, clip ${f.clipChanges}, menu ${f.focusLeftTextBox}, e.g. ${f.samples.join(" ")}` : ""));
}
if (flag === "--json") fs.writeFileSync(outFile, JSON.stringify(out, null, 2));
