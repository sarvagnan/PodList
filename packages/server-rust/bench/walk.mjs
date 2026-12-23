// Cold full-catalogue walk on the paired production entry points, one server at a time.
// Linux only. Run on a private disposable machine with a synthetic seed from
// packages/server-rust/bench/seed.mjs. Every trial gets a fresh private copy of the seed.
//
//   node packages/server-rust/bench/walk.mjs SEED [--order node,rust,rust,node]
//     [--drop-caches] [--limit 500] [--perf DIR]
//
// Each copy is flushed with sync before its server starts unless --no-sync, which
// leaves the copy's writeback competing with the walk as in the earlier runner.
// --drop-caches also drops the kernel page cache (needs passwordless sudo). --perf records a CPU profile of each walk into DIR:
// perf for Rust, --cpu-prof for Node. Profiled trials are diagnostic only.
import assert from "node:assert/strict"
import { spawn, execFileSync } from "node:child_process"
import { copyFileSync, mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs"
import { tmpdir, cpus, release, totalmem } from "node:os"
import { basename, dirname, join } from "node:path"
import { once } from "node:events"
import { createServer } from "node:net"
import { setTimeout as delay } from "node:timers/promises"
import { DatabaseSync } from "node:sqlite"
import { createHash } from "node:crypto"
import { parseArgs } from "node:util"

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    order: { type: "string", default: "node,rust,rust,node" },
    "drop-caches": { type: "boolean", default: false },
    "no-sync": { type: "boolean", default: false },
    limit: { type: "string", default: "500" },
    perf: { type: "string" }
  }
})
const seed = realpathSync(positionals[0])
assert.equal(dirname(dirname(seed)), realpathSync(tmpdir()))
assert.match(basename(dirname(seed)), /^podlist-wire-bench-/)
const fixture = new DatabaseSync(seed, { readOnly: true })
const { episodes: size } = fixture.prepare("SELECT episodes FROM benchmark_fixture").get()
const { subs } = fixture.prepare("SELECT count(*) AS subs FROM subscription").get()
fixture.close()
const root = join(import.meta.dirname, "../../..")
const order = values.order.split(",")
assert.ok(order.every((k) => k === "node" || k === "rust"))
const limit = Number(values.limit)
const env = { PATH: process.env.PATH, HOME: process.env.HOME, TMPDIR: tmpdir() }

const proc = (pid, file) => readFileSync(`/proc/${pid}/${file}`, "utf8")
function counters(pid) {
  const io = Object.fromEntries(
    proc(pid, "io")
      .trim()
      .split("\n")
      .map((l) => l.split(": "))
      .map(([k, v]) => [k, Number(v)])
  )
  // Fields after the parenthesised command: utime is 14, stime 15, majflt 12 (1-based).
  const stat = proc(pid, "stat").split(") ")[1].split(" ")
  const status = proc(pid, "status")
  const kib = (key) => Number(status.match(new RegExp(key + ":\\s+(\\d+)"))[1])
  return {
    readBytes: io.read_bytes,
    readSyscalls: io.syscr,
    cpuSeconds: (Number(stat[11]) + Number(stat[12])) / 100,
    majorFaults: Number(stat[9]),
    rssMiB: kib("VmRSS") / 1024,
    hwmMiB: kib("VmHWM") / 1024
  }
}
function disk() {
  // Sectors read across real block devices.
  return readFileSync("/proc/diskstats", "utf8")
    .trim()
    .split("\n")
    .map((l) => l.trim().split(/\s+/))
    .filter((f) => /^((x?v|s)d[a-z]+|nvme\d+n\d+)$/.test(f[2]))
    .reduce((n, f) => n + Number(f[5]) * 512, 0)
}
async function freePort() {
  const socket = createServer().listen(0, "127.0.0.1")
  await once(socket, "listening")
  const port = socket.address().port
  socket.close()
  await once(socket, "close")
  return port
}
const quantile = (sorted, q) =>
  sorted[Math.min(sorted.length - 1, Math.ceil(sorted.length * q) - 1)]

async function trial(kind, index) {
  const dir = mkdtempSync(join(tmpdir(), "podlist-wire-bench-"))
  const file = join(dir, kind + ".sqlite")
  copyFileSync(seed, file)
  const port = await freePort()
  const { AccessStore } = await import(join(root, "packages/server/src/AccessStore.ts"))
  const access = new AccessStore(file + ".access")
  const token = access.pair({
    name: "benchmark",
    code: readFileSync(access.setupPath, "utf8"),
    origin: "http://127.0.0.1:" + port,
    owner: false,
    recovery: false
  }).token
  access.close()
  if (!values["no-sync"]) execFileSync("sync")
  if (values["drop-caches"])
    execFileSync("sudo", ["-n", "sh", "-c", "echo 3 > /proc/sys/vm/drop_caches"])
  const profile = values.perf && join(values.perf, `${index}-${kind}`)
  const args =
    kind === "node"
      ? [
          ...(profile ? ["--cpu-prof", "--cpu-prof-dir", profile] : []),
          join(root, "packages/server/src/main.ts")
        ]
      : []
  const server = spawn(
    kind === "node"
      ? process.execPath
      : join(root, "packages/server-rust/target/release/podlist-server"),
    args,
    {
      env: {
        ...env,
        PORT: String(port),
        DATABASE_PATH: file,
        HOST: "127.0.0.1",
        PODLIST_DURATION_PROBES: "0",
        PODLIST_LOG: "quiet"
      },
      stdio: ["ignore", "ignore", "pipe"]
    }
  )
  let stderr = ""
  server.stderr.on("data", (d) => (stderr += d))
  const url = "http://127.0.0.1:" + port
  let perf
  try {
    const started = performance.now()
    for (;;) {
      if (server.exitCode !== null) throw Error(kind + " exited: " + stderr)
      if (
        await fetch(url + "/api/health").then(
          (r) => r.ok,
          () => false
        )
      )
        break
      await delay(20)
    }
    const startup = performance.now() - started
    if (profile && kind === "rust")
      perf = spawn(
        "perf",
        ["record", "-F", "499", "-p", String(server.pid), "-o", profile + ".perf.data"],
        { stdio: "ignore" }
      )
    if (perf) await delay(1000)
    const before = counters(server.pid)
    const diskBefore = disk()
    const pageMs = []
    let parseMs = 0,
      cursor = 0,
      pages = 0,
      episodes = 0,
      subscriptions = 0,
      bytes = 0,
      high = 0
    const digest = createHash("sha256")
    const start = performance.now()
    for (;;) {
      const t = performance.now()
      const resp = await fetch(`${url}/api/library/changes?since=${cursor}&limit=${limit}`, {
        headers: {
          authorization: "Bearer " + token,
          "x-podlist-protocol-version": "12",
          "accept-encoding": "identity"
        },
        signal: AbortSignal.timeout(60000)
      })
      const raw = await resp.arrayBuffer()
      pageMs.push(performance.now() - t)
      assert.equal(resp.status, 200)
      const p = performance.now()
      const data = JSON.parse(Buffer.from(raw))
      pages++
      assert.ok(data.cursor > cursor)
      cursor = data.cursor
      episodes += data.episodes.length
      subscriptions += data.subscriptions.length
      bytes += raw.byteLength
      for (const e of data.episodes) digest.update(e.id + "\n")
      parseMs += performance.now() - p
      if (pages % 50 === 0) high = Math.max(high, counters(server.pid).rssMiB)
      if (!data.more) break
    }
    const ms = performance.now() - start
    const after = counters(server.pid)
    const diskRead = disk() - diskBefore
    assert.equal(episodes, size)
    assert.equal(subscriptions, subs)
    const sorted = [...pageMs].sort((a, b) => a - b)
    return {
      kind,
      index,
      startupMs: startup,
      walkSeconds: ms / 1000,
      pages,
      episodes,
      bytes,
      cursor,
      idDigest: digest.digest("hex"),
      requestSeconds: pageMs.reduce((a, b) => a + b, 0) / 1000,
      harnessParseSeconds: parseMs / 1000,
      pageMs: { median: quantile(sorted, 0.5), p95: quantile(sorted, 0.95), max: sorted.at(-1) },
      serverCpuSeconds: after.cpuSeconds - before.cpuSeconds,
      serverReadMiB: (after.readBytes - before.readBytes) / 2 ** 20,
      serverReadSyscalls: after.readSyscalls - before.readSyscalls,
      serverMajorFaults: after.majorFaults - before.majorFaults,
      diskReadMiB: diskRead / 2 ** 20,
      sampledRssMiB: Math.max(high, after.rssMiB),
      peakRssMiB: after.hwmMiB
    }
  } finally {
    if (perf && perf.exitCode === null && perf.signalCode === null) {
      const exit = once(perf, "exit")
      perf.kill("SIGINT")
      await exit
    }
    if (server.exitCode === null) {
      const exit = once(server, "exit")
      server.kill("SIGTERM")
      await exit
    }
    rmSync(dir, { recursive: true, force: true })
  }
}

const machine = {
  kernel: release(),
  cpus: cpus().length,
  cpu: cpus()[0].model,
  memoryMiB: Math.round(totalmem() / 2 ** 20),
  node: process.version,
  rust: execFileSync("rustc", ["-V"], { encoding: "utf8" }).trim(),
  dropCaches: values["drop-caches"],
  sync: !values["no-sync"],
  profiled: Boolean(values.perf),
  limit,
  size,
  subscriptions: subs
}
const trials = []
for (const [i, kind] of order.entries()) {
  console.error(`Walk ${i + 1}/${order.length}: ${kind}`)
  const result = await trial(kind, i)
  console.error(
    `  ${result.walkSeconds.toFixed(2)} s, server CPU ${result.serverCpuSeconds.toFixed(1)} s, ` +
      `read ${result.serverReadMiB.toFixed(0)} MiB, disk ${result.diskReadMiB.toFixed(0)} MiB, ` +
      `peak RSS ${result.peakRssMiB.toFixed(0)} MiB`
  )
  trials.push(result)
}
assert.equal(new Set(trials.map((t) => t.idDigest)).size, 1, "ordered IDs differ")
const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b)
  return (s[Math.floor((s.length - 1) / 2)] + s[Math.floor(s.length / 2)]) / 2
}
const summary = {}
for (const kind of ["node", "rust"]) {
  const rows = trials.filter((t) => t.kind === kind)
  if (!rows.length) continue
  summary[kind] = Object.fromEntries(
    [
      "walkSeconds",
      "serverCpuSeconds",
      "serverReadMiB",
      "diskReadMiB",
      "peakRssMiB",
      "harnessParseSeconds"
    ].map((k) => [k, median(rows.map((r) => r[k]))])
  )
}
console.log(JSON.stringify({ machine, summary, trials }, null, 2))
