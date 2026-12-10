// Prints Criterion's saved estimates (mean, median, std dev, MAD, slope, each with its 95% CI)
// for every benchmark under raw/criterion/reports, and writes them to raw/criterion/stats.json.
// Usage: node criterion-stats.js <benchDir>
const fs = require("fs");
const path = require("path");
const root = path.join(process.argv[2], "raw", "criterion", "reports");
const out = {};
for (const bench of fs.readdirSync(root)) {
  const file = path.join(root, bench, "new", "estimates.json");
  if (!fs.existsSync(file)) continue;
  const e = JSON.parse(fs.readFileSync(file, "utf8"));
  const sample = JSON.parse(fs.readFileSync(path.join(root, bench, "new", "sample.json"), "utf8"));
  out[bench] = { iterationsPerSample: [sample.iters[0], sample.iters[sample.iters.length - 1]], samples: sample.iters.length };
  for (const k of ["mean", "median", "std_dev", "median_abs_dev", "slope"]) {
    if (!e[k]) continue;
    out[bench][k] = { ns: e[k].point_estimate, ci95: [e[k].confidence_interval.lower_bound, e[k].confidence_interval.upper_bound] };
  }
}
const fmt = (x) => (x < 1e3 ? x.toFixed(1) + " ns" : x < 1e6 ? (x / 1e3).toFixed(2) + " µs" : (x / 1e6).toFixed(3) + " ms");
for (const [b, v] of Object.entries(out)) {
  console.log(b, `(samples ${v.samples}, iterations per sample ${v.iterationsPerSample.join("…")})`);
  for (const k of ["mean", "median", "std_dev", "median_abs_dev", "slope"]) {
    if (v[k]) console.log(`  ${k.padEnd(15)} ${fmt(v[k].ns)}  [${fmt(v[k].ci95[0])} – ${fmt(v[k].ci95[1])}]`);
  }
}
fs.writeFileSync(path.join(process.argv[2], "raw", "criterion", "stats.json"), JSON.stringify(out, null, 2));
