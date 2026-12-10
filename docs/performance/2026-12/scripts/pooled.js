// Pooled latency over all converted trials of each manual run, the odd fast row in run 6, and the
// memory and CPU of the conversion runs from raw/summary.json. Usage: node pooled.js <benchDir>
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
const fmt = (a) => (a.length ? `n=${a.length} p50=${quant(a, 0.5).toFixed(1)} p95=${quant(a, 0.95).toFixed(1)} min=${Math.min(...a).toFixed(1)} max=${Math.max(...a).toFixed(1)}` : "-");

for (const run of ["run5-tightpoll", "run6-gentle", "run7-typed"]) {
  const rows = parseCsv(path.join(dir, "raw", `manual-latency-${run}.csv`));
  const ok = rows.filter((r) => r.result_ok === "True");
  const num = (k) => ok.map((r) => Number(r[k] ?? -1)).filter((v) => v >= 0);
  console.log(`${run}: converted ${ok.length}/${rows.length}`);
  console.log(`  text after release      ${fmt(num("text_after_release_ms"))}`);
  console.log(`  keyboard after release  ${fmt(num("keyboard_after_release_ms"))}`);
  console.log(`  keys held (press)       ${fmt(rows.map((r) => Number(r.keys_released_ms)).filter((v) => !Number.isNaN(v)))}`);
}

const r6 = parseCsv(path.join(dir, "raw", "manual-latency-run6-gentle.csv"));
r6.forEach((r, i) => {
  const t = Number(r.text_after_release_ms);
  if (t >= 0 && t < 20) {
    const p = r6[i - 1];
    console.log(`fast row: ${r.case} #${r.trial} text ${t} ms, kb ${r.keyboard_after_release_ms} ms; previous ${p.case} #${p.trial} ok=${p.result_ok} kb=${p.keyboard_after_release_ms}`);
  }
});

const s = JSON.parse(fs.readFileSync(path.join(dir, "raw", "summary.json"), "utf8"));
for (const k of ["G_manual_conversions", "G2_manual_conversions_paced_poll", "G3_manual_typed_text"]) {
  const v = s.memory[k];
  if (!v) { console.log(k, "missing"); continue; }
  const m = v.mainMB, c = v.cpu;
  console.log(`${k}: ${v.samples} s, WS ${m.workingSet.median} [${m.workingSet.min}-${m.workingSet.max}], privWS ${m.privateWorkingSet.median} [${m.privateWorkingSet.min}-${m.privateWorkingSet.max}], privB ${m.privateBytes.median} [${m.privateBytes.min}-${m.privateBytes.max}], CPU ${c.mainCpuMs} ms, peak ${c.mainPeakPct} %`);
}
