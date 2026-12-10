// Summarizes the benchmark's raw CSVs into raw/summary.json and prints tables.
// Usage: node analyze.js <benchDir> <logicalProcessors>
const fs = require("fs");
const path = require("path");
const [dir, lpArg] = process.argv.slice(2);
const LP = Number(lpArg || 22);
const raw = path.join(dir, "raw");

function parseCsv(file) {
  const p = path.join(raw, file);
  if (!fs.existsSync(p)) return [];
  // Quoted fields may hold commas and line breaks (the multiline case's result text).
  const text = fs.readFileSync(p, "utf8").replace(/^﻿/, "");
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
  const s = [...arr].sort((a, b) => a - b);
  const i = (s.length - 1) * p; const lo = Math.floor(i); const hi = Math.ceil(i);
  return s[lo] + (s[hi] - s[lo]) * (i - lo);
};
const MB = (b) => (b / 1048576);
const r1 = (x) => (x == null ? null : Math.round(x * 10) / 10);
const r2 = (x) => (x == null ? null : Math.round(x * 100) / 100);

const summary = { logicalProcessors: LP, memory: {}, latency: {} };

for (const file of ["samples-manual.csv", "samples-auto.csv", "samples-typing.csv"]) {
  const rows = parseCsv(file);
  const byLabel = {};
  for (const r of rows) (byLabel[r.label] ||= []).push(r);
  for (const [label, rs] of Object.entries(byLabel)) {
    const ticks = {};
    for (const r of rs) (ticks[r.iso_time] ||= []).push(r);
    const times = Object.keys(ticks).sort();
    const tot = times.map((t) => {
      const g = ticks[t]; const main = g.filter((r) => r.name === "miftah.exe"); const wv = g.filter((r) => r.name !== "miftah.exe");
      const sum = (set, k) => set.reduce((a, r) => a + Math.max(0, Number(r[k])), 0);
      return {
        t: Number(g[0].elapsed_s), n: g.length, wvCount: wv.length,
        mainWs: sum(main, "ws"), mainPrivWs: sum(main, "priv_ws"), mainPriv: sum(main, "priv_bytes"),
        wvWs: sum(wv, "ws"), wvPrivWs: sum(wv, "priv_ws"), wvPriv: sum(wv, "priv_bytes"),
        cpu: Object.fromEntries(g.map((r) => [r.pid, Number(r.cpu_100ns)])),
      };
    });
    // CPU: per-interval deltas over processes present in consecutive samples.
    const intervals = [];
    for (let i = 1; i < tot.length; i++) {
      const a = tot[i - 1], b = tot[i]; const dt = b.t - a.t; if (dt <= 0) continue;
      let dMain = 0, dAll = 0;
      for (const [pid, c] of Object.entries(b.cpu)) {
        if (a.cpu[pid] == null) continue;
        const d = Math.max(0, c - a.cpu[pid]) / 1e7; dAll += d;
        const mainPid = ticks[times[i]].find((r) => r.name === "miftah.exe")?.pid; if (pid === mainPid) dMain += d;
      }
      intervals.push({ dt, mainPct: (dMain / dt / LP) * 100, allPct: (dAll / dt / LP) * 100, dMain, dAll });
    }
    const dur = tot.length > 1 ? tot[tot.length - 1].t - tot[0].t : 0;
    const sumMain = intervals.reduce((a, x) => a + x.dMain, 0), sumAll = intervals.reduce((a, x) => a + x.dAll, 0);
    const col = (k) => tot.map((x) => x[k]);
    const stat = (k) => ({ median: r1(MB(q(col(k), 0.5))), min: r1(MB(Math.min(...col(k)))), max: r1(MB(Math.max(...col(k)))) });
    summary.memory[label] = {
      samples: tot.length, durationS: r1(dur), processes: { median: q(col("n"), 0.5), max: Math.max(...col("n")) },
      mainMB: { workingSet: stat("mainWs"), privateWorkingSet: stat("mainPrivWs"), privateBytes: stat("mainPriv") },
      webview2MB: { workingSet: stat("wvWs"), privateWorkingSet: stat("wvPrivWs"), privateBytes: stat("wvPriv") },
      combinedMB: {
        workingSet: { median: r1(MB(q(tot.map((x) => x.mainWs + x.wvWs), 0.5))) },
        privateWorkingSet: { median: r1(MB(q(tot.map((x) => x.mainPrivWs + x.wvPrivWs), 0.5))) },
        privateBytes: { median: r1(MB(q(tot.map((x) => x.mainPriv + x.wvPriv), 0.5))) },
      },
      cpu: {
        mainAvgPct: r2((sumMain / dur / LP) * 100), combinedAvgPct: r2((sumAll / dur / LP) * 100),
        mainPeakPct: r2(Math.max(0, ...intervals.map((x) => x.mainPct))), combinedPeakPct: r2(Math.max(0, ...intervals.map((x) => x.allPct))),
        mainCpuMs: Math.round(sumMain * 1000), combinedCpuMs: Math.round(sumAll * 1000),
        intervalsWithMainCpu: intervals.filter((x) => x.dMain > 0).length, intervals: intervals.length,
      },
    };
  }
}

const latencyFiles = { "first-launch.csv": ["window_visible_ms", "usable_ms"], "normal-launch.csv": ["input_idle_ms"],
  "lifecycle.csv": ["open_window_visible_ms", "open_usable_ms", "second_process_exit_ms", "close_webview_gone_ms"],
  "manual-latency.csv": ["text_changed_ms", "keyboard_switched_ms", "keys_released_ms", "text_after_release_ms", "keyboard_after_release_ms"] };
for (const [file, cols] of Object.entries(latencyFiles)) {
  const rows = parseCsv(file); if (!rows.length) continue;
  const groupKey = file === "manual-latency.csv" ? "case" : file === "normal-launch.csv" ? "updates_automatic" : null;
  const groups = {};
  for (const r of rows) (groups[groupKey ? r[groupKey] : "all"] ||= []).push(r);
  summary.latency[file] = {};
  for (const [g, rs] of Object.entries(groups)) {
    summary.latency[file][g] = {};
    for (const c of cols) {
      const vals = rs.map((r) => Number(r[c])).filter((v) => v >= 0 && !Number.isNaN(v));
      const failed = rs.length - vals.length;
      summary.latency[file][g][c] = { n: vals.length, failed, p50: r1(q(vals, 0.5)), p95: r1(q(vals, 0.95)), min: r1(Math.min(...vals)), max: r1(Math.max(...vals)) };
    }
    if (file === "manual-latency.csv") {
      summary.latency[file][g].resultOk = rs.filter((r) => r.result_ok === "True").length + "/" + rs.length;
      summary.latency[file][g].focusLeftTextBox = rs.filter((r) => r.focus_after && !/Document/.test(r.focus_after)).length;
    }
  }
}
fs.writeFileSync(path.join(raw, "summary.json"), JSON.stringify(summary, null, 2));
console.log(JSON.stringify(summary, null, 1));
