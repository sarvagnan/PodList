// Summarize the pod-apx.42 per-request trace from GPUI scale records.
// Usage: node bench/trace-results.mjs <scale.jsonl> [threshold-ms]
import { readFileSync } from "node:fs"
const threshold = Number(process.argv[3] ?? 20)
const rows = readFileSync(process.argv[2], "utf8")
  .trim()
  .split("\n")
  .map((l) => JSON.parse(l))
  .filter((r) => r.name === "gpui" && r.trace)
const pct = (v, p) => {
  const s = v.toSorted((a, b) => a - b)
  return s.length ? s[Math.min(s.length - 1, Math.ceil(p * s.length) - 1)] : NaN
}
const out = { launches: rows.length, byCount: {} }
for (const r of rows) {
  const all = [...r.trace, ...(r.extra ?? [])]
  const key = r.count + (r.seeded ? " seeded" : " fresh")
  const g = (out.byCount[key] ??= {
    launches: 0,
    samples: 0,
    refreshed: [],
    steady: [],
    slow: [],
    refreshGaps: []
  })
  g.launches++
  g.samples += all.length
  let prev
  for (const t of all) {
    const refreshed = t.generation || t.revision
    ;(refreshed ? g.refreshed : g.steady).push(t.ms)
    if (refreshed) {
      if (prev !== undefined) g.refreshGaps.push((t.at - prev) / 1000)
      prev = t.at
    }
    if (t.ms >= threshold) g.slow.push({ started: r.started, load1: r.load?.[0]?.[0], ...t })
  }
}
for (const g of Object.values(out.byCount)) {
  g.steady = {
    n: g.steady.length,
    median: pct(g.steady, 0.5),
    p95: pct(g.steady, 0.95),
    max: Math.max(...g.steady)
  }
  g.refreshed = {
    n: g.refreshed.length,
    median: pct(g.refreshed, 0.5),
    max: Math.max(...g.refreshed, 0)
  }
  g.refreshGaps = g.refreshGaps.map((n) => Number(n.toFixed(1)))
}
console.log(JSON.stringify(out, (_, v) => (typeof v === "number" ? Number(v.toFixed(2)) : v), 1))
