// Pool scroll samples by client and size. Keep preloaded runs separate from fresh sync.
// Older result files also hold runs of the removed Electron app, which made one jump.
import { readFileSync } from "node:fs"
import assert from "node:assert/strict"

function median(values) {
  const sorted = values.toSorted((a, b) => a - b)
  return (sorted[Math.floor((sorted.length - 1) / 2)] + sorted[Math.floor(sorted.length / 2)]) / 2
}
function timing(values) {
  assert(values.length > 0 && values.length % 20 === 0)
  assert(values.every((n) => Number.isFinite(n) && n > 0))
  const sorted = values.toSorted((a, b) => a - b)
  return { median: median(values), p95: sorted[Math.ceil(0.95 * sorted.length) - 1] }
}
const rows = readFileSync(
  process.argv[2] ?? new URL("../target/full/scale.jsonl", import.meta.url),
  "utf8"
)
  .trim()
  .split("\n")
  .map((line) => {
    const {
      count,
      name,
      ready,
      usable,
      firstRows,
      idleVerified,
      IDLE,
      IDLE_END,
      ms,
      jumps,
      sidebar,
      seeded = false
    } = JSON.parse(line)
    assert([10000, 100000, 1000000].includes(count))
    assert(["gpui", "native", "electron"].includes(name))
    assert.equal(ms.length, 20)
    assert(ready > 0 && IDLE.footprint > 0 && IDLE_END.footprint > 0)
    assert(jumps.length === (name === "electron" ? 1 : 3) && jumps.every((n) => n > 0))
    const result = {
      count,
      name,
      seeded,
      readySeconds: ready / 1000,
      beforeMiB: IDLE.footprint,
      afterMiB: IDLE_END.footprint,
      ms,
      ...timing(ms),
      next: jumps[0],
      middle: jumps[1],
      last: jumps[2]
    }
    if (usable !== undefined) {
      assert(usable > 0 && usable <= ready && firstRows >= 16 && firstRows <= count)
      result.usableSeconds = usable / 1000
      result.firstRows = firstRows
      result.idleVerified = idleVerified === true
    }
    if (sidebar && sidebar.podcasts > 29) {
      assert.equal(sidebar.podcasts, Math.ceil(count / 350))
      result.sidebar = {
        podcasts: sidebar.podcasts,
        full: timing(sidebar.full),
        limited: timing(sidebar.limited)
      }
    }
    return result
  })
  .sort((a, b) => a.count - b.count || a.name.localeCompare(b.name))
const groups = Object.groupBy(rows, (r) => r.count + "-" + r.name + "-" + r.seeded)
const report = Object.values(groups).map((group) => {
  const { name, count, seeded } = group[0]
  const timingFields = [
    ...(group.every((r) => r.usableSeconds) ? ["usableSeconds", "firstRows"] : []),
    "readySeconds",
    "beforeMiB",
    "afterMiB",
    "next",
    ...(name === "electron" ? [] : ["middle", "last"])
  ]
  const medians = Object.fromEntries(timingFields.map((k) => [k, median(group.map((r) => r[k]))]))
  const runs = group.map((r) => r.median)
  const sidebar = group.filter((r) => r.sidebar).map((r) => r.sidebar)
  return {
    name,
    count,
    seeded,
    launches: group.length,
    idleChecksPassed: group.filter((r) => r.idleVerified).length,
    ...medians,
    ...timing(group.flatMap((r) => r.ms)),
    range: [Math.min(...runs), Math.max(...runs)],
    sidebar
  }
})
console.log(JSON.stringify(report, (_, v) => (typeof v === "number" ? Number(v.toFixed(3)) : v), 2))
