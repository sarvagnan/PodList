// Reduce only measured rounds. Dry runs have iteration 0. Older result files also hold
// runs of the removed Electron app.
import { readFileSync } from "node:fs"
import assert from "node:assert/strict"
const rows = readFileSync(
  process.argv[2] ?? new URL("../target/full/trials.jsonl", import.meta.url),
  "utf8"
)
  .trim()
  .split("\n")
  .map((s) => JSON.parse(s))
  .filter((row) => row.iteration > 0)
const sorted = (values) => values.slice().sort((a, b) => a - b)
function median(values) {
  const s = sorted(values)
  const n = s.length
  return (s[Math.floor(n / 2)] + s[Math.floor((n - 1) / 2)]) / 2
}
const summary = {}
const names = ["gpui", "native", "electron"].filter((name) => rows.some((r) => r.name === name))
assert(names.length)
for (const name of names) {
  const samples = rows.filter((row) => row.name === name)
  assert(samples.length >= 3 && samples.length === rows.length / names.length)
  assert.equal(new Set(samples.map((s) => s.iteration)).size, samples.length)
  const ms = sorted(samples.flatMap((row) => row.ms))
  const measures = {
    ready: (s) => s.ready,
    idle: (s) => s.IDLE_END.footprint,
    playing: (s) => s.PLAY_END.footprint,
    idleRSS: (s) => s.IDLE_END.rss,
    playingRSS: (s) => s.PLAY_END.rss,
    idleCPU: (s) => s.IDLEcpu,
    playingCPU: (s) => s.PLAYcpu
  }
  const metrics = Object.fromEntries(
    Object.entries(measures).map(([key, read]) => {
      const data = samples.map(read)
      return [key, { median: median(data), min: Math.min(...data), max: Math.max(...data) }]
    })
  )
  summary[name] = {
    ...metrics,
    latency: median(ms),
    p95: ms[Math.ceil(ms.length * 0.95) - 1],
    count: ms.length
  }
}
console.log(
  JSON.stringify(summary, (_, v) => (typeof v === "number" ? Number(v.toFixed(3)) : v), 2)
)
