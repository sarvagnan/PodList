// Differential protocol and timing runner. Every process gets a private copy.
import assert from "node:assert/strict"
import { spawn, execFileSync } from "node:child_process"
import {
  readFileSync,
  copyFileSync,
  constants,
  mkdtempSync,
  realpathSync,
  rmSync,
  statSync
} from "node:fs"
import { tmpdir, arch, cpus, release, loadavg } from "node:os"
import { basename, dirname, join } from "node:path"
import { once } from "node:events"
import { createServer } from "node:net"
import { setTimeout as delay } from "node:timers/promises"
import { DatabaseSync } from "node:sqlite"
import { createHash } from "node:crypto"

const seed = realpathSync(process.argv[2])
assert.equal(dirname(dirname(seed)), realpathSync(tmpdir()))
assert.match(basename(dirname(seed)), /^podlist-wire-bench-/)
assert.equal(basename(seed), "seed.sqlite")
const fixture = new DatabaseSync(seed, { readOnly: true })
const { episodes: size } = fixture.prepare("SELECT episodes FROM benchmark_fixture").get()
assert.equal(fixture.prepare("SELECT count(*) AS n FROM episode").get().n, size)
const { subs } = fixture.prepare("SELECT count(*) AS subs FROM subscription").get()
fixture.close()
const here = import.meta.dirname
const rust = join(here, "../target/release/podlist-server")
// Pair each disposable copy once, including across server restarts.
const credentials = new Map()
const smoke = process.argv.includes("--smoke")
const full = process.argv.includes("--full")
const runs = []
const rss = (pid) =>
  Number(execFileSync("ps", ["-o", "rss=", "-p", String(pid)], { encoding: "utf8" }).trim()) / 1024
const env = { PATH: process.env.PATH, HOME: process.env.HOME, TMPDIR: tmpdir() }
let active
for (const sig of ["SIGINT", "SIGTERM"])
  process.once(sig, () => {
    active?.kill()
    process.exit(1)
  })
async function freePort() {
  const socket = createServer().listen(0, "127.0.0.1")
  await once(socket, "listening")
  const port = socket.address().port
  socket.close()
  await once(socket, "close")
  return port
}
async function withServer(kind, file, fn) {
  const port = await freePort()
  const runtime = {
    ...env,
    PORT: String(port),
    DATABASE_PATH: file,
    HOST: "127.0.0.1",
    PODLIST_DURATION_PROBES: "0",
    PODLIST_LOG: "quiet"
  }
  if (!credentials.has(file)) {
    const { AccessStore } = await import("../../server/src/AccessStore.ts")
    const access = new AccessStore(file + ".access")
    const session = access.pair({
      name: "benchmark",
      code: readFileSync(access.setupPath, "utf8"),
      origin: "http://127.0.0.1:" + port,
      owner: false,
      recovery: false
    })
    credentials.set(file, session.token)
    access.close()
  }
  const start = performance.now()
  const proc = spawn(
    kind === "node" ? process.execPath : rust,
    kind === "node" ? [join(here, "../../server/src/main.ts")] : [],
    { env: runtime, stdio: ["ignore", "ignore", "inherit"] }
  )
  active = proc
  const exited = once(proc, "exit")
  try {
    const url = "http://127.0.0.1:" + port
    const request = async (path, body, status = 200) => {
      const resp = await fetch(url + "/api" + path, {
        headers: {
          authorization: "Bearer " + credentials.get(file),
          "x-podlist-protocol-version": "12",
          "accept-encoding": "identity",
          "content-type": "application/json"
        },
        method: body ? "POST" : "GET",
        body: body ? JSON.stringify(body) : undefined,
        signal: AbortSignal.timeout(60000)
      })
      const raw = await resp.arrayBuffer()
      if (resp.status !== status)
        assert.fail(
          path +
            " " +
            resp.status +
            " " +
            Buffer.from(raw, 0, Math.min(raw.byteLength, 180)).toString()
        )
      return raw
    }
    const json = async (...args) => JSON.parse(Buffer.from(await request(...args)))
    for (;;) {
      try {
        const health = await json("/health")
        assert.equal(health.protocolVersion, 12)
        break
      } catch (e) {
        if (
          e.cause?.code !== "ECONNREFUSED" ||
          proc.exitCode !== null ||
          performance.now() - start > 30000
        )
          throw e
        await delay(10)
      }
    }
    return await fn({
      request,
      json,
      startup: performance.now() - start,
      memory: () => rss(proc.pid)
    })
  } finally {
    if (proc.exitCode === null) proc.kill()
    await exited
    active = undefined
  }
}

const all = { filter: {}, sort: "publishedDesc", limit: null, pageSize: 100 }
const unplayed = { ...all, filter: { played: "unplayed" }, limit: 200 }
const query = { q: "QuantumCompaction", pageSize: 100 }
const detail = "/reads/episodes/ep-170"
const delta = "/library/changes?since=1&limit=500"
const push = "/sync/push"
const snapshot = "/sync/pull?since=0"
const op = (i, change) => ({
  id: "bench-" + i,
  deviceId: "bench",
  sequence: i,
  recordedAt: 1800000000000 + i,
  change
})
const star = (i) => op(i, { _tag: "SetStar", episodeId: "ep-" + (i + 200), starred: true })
const amounts = [{ day: "2026-12-20", subscriptionId: "pod-0", seconds: 5 }]
const position = (i) =>
  op(i, {
    _tag: "ReportPosition",
    playlistId: "default",
    episodeId: "ep-1",
    position: 20 + i,
    listenedAt: 1800000000000 + i,
    listening: amounts
  })
const writes = {
  operations: [
    star(1),
    star(1),
    op(2, { _tag: "AddEntry", episodeId: "ep-200", playlistId: "default", placement: "next" }),
    op(3, { _tag: "MoveEntry", episodeId: "ep-200", playlistId: "default", after: "ep-3" }),
    op(4, { _tag: "SetCursor", playlistId: "default", episodeId: "ep-200" }),
    op(5, { _tag: "RemoveEntry", playlistId: "default", episodeId: "ep-11" }),
    position(6),
    op(7, { _tag: "RecordListening", amounts }),
    op(8, { _tag: "MarkPlayed", episodeId: "ep-302", source: { _tag: "User" } }),
    op(9, { _tag: "MarkUnplayed", episodeId: "ep-7" })
  ]
}
async function validate({ json }) {
  const before = await json("/live/cursors")
  const page1 = await json("/reads/filter", all)
  const more = { ...all, continuation: page1.continuation }
  const page2 = await json("/reads/filter", more)
  assert.equal(page1.total, size)
  assert.equal(page1.items.length, 100)
  assert.equal(page2.items[0].id, "ep-100")
  const search = await json("/reads/search", query)
  assert.equal(search.total, Math.ceil(size / 1000))
  const filtered = await json("/reads/filter", unplayed)
  const first = await json("/library/changes?since=0&limit=500")
  const bulk = await json(delta)
  assert.equal(bulk.episodes.length + bulk.subscriptions.length, 500)
  const bad = await json("/reads/filter", { ...more, pageSize: 10 }, 400)
  const initial = await json(snapshot)
  const recent = await json("/sync/pull?since=" + (before.state - 100))
  assert.equal(recent.operations.length, 100)
  const result = await json(push, writes)
  const retry = await json(push, writes)
  assert.equal(result.accepted, 9)
  assert.equal(retry.accepted, 0)
  assert.equal(result.cursor, before.state + 9)
  const stale = await json("/reads/filter", more, 409)
  const incremental = await json("/sync/pull?since=" + before.state)
  assert.equal(incremental.operations.length, 9)
  const saved = await json(snapshot)
  assert.equal(saved.snapshot.listeningLog["2026-12-20"]["pod-0"], 10)
  assert.equal(saved.snapshot.playlists[0].entries.find((e) => e.episodeId === "ep-1").position, 26)
  assert.equal(saved.snapshot.episodeStates["ep-7"], undefined)
  assert.equal(saved.snapshot.episodeStates["ep-201"].starred, true)
  for (const page of [page1, page2, filtered, search])
    page.continuation = Boolean(page.continuation)
  return {
    before,
    page1,
    page2,
    search,
    filtered,
    first,
    bulk,
    bad,
    initial,
    recent,
    result,
    retry,
    incremental,
    stale,
    saved,
    episode: await json(detail),
    missing: await json("/reads/episodes/missing", undefined, 404)
  }
}

async function measure({ request, json, startup, memory }, kind, walk) {
  const run = { kind, startup, initialMiB: memory(), samples: {}, rssMiB: {} }
  const { state } = await json("/live/cursors")
  const recent = "/sync/pull?since=" + (state - 100)
  const workloads = [
    ["cursors", "/live/cursors"],
    ["detail", detail],
    ["all", "/reads/filter", all],
    ["unplayed", "/reads/filter", unplayed],
    ["search", "/reads/search", query],
    ["catalogue500", delta],
    ["snapshot", snapshot],
    ["pull100", recent],
    ["pushPosition", push, (i) => ({ operations: [position(50 + i)] })],
    ["pushStar", push, (i) => ({ operations: [star(100 + i)] })]
  ]
  for (const [label, path, body] of workloads) {
    const times = []
    for (let i = 0; i < (smoke ? 2 : 24); i++) {
      const input = typeof body === "function" ? body(i) : body
      const start = performance.now()
      const raw = await request(path, input)
      const elapsed = performance.now() - start
      if (i >= (smoke ? 1 : 4)) times.push(elapsed)
      if (path === push) assert.equal(JSON.parse(Buffer.from(raw)).accepted, 1)
    }
    run.samples[label] = times
    run.rssMiB[label] = memory()
  }
  const start = performance.now()
  const workers = 4,
    batches = smoke ? 1 : 12
  await Promise.all(
    Array.from({ length: workers }, async () => {
      for (let n = 0; n < batches; n++) {
        await request("/live/cursors")
        await request(detail)
        await request(recent)
        await request(delta)
      }
    })
  )
  run.mixedRps = (workers * batches * 4 * 1000) / (performance.now() - start)
  if (walk) {
    const start = performance.now()
    let cursor = 0,
      pages = 0,
      episodes = 0,
      subscriptions = 0,
      bytes = 0,
      high = 0
    const digest = createHash("sha256")
    for (;;) {
      const raw = await request("/library/changes?since=" + cursor + "&limit=500")
      const data = JSON.parse(Buffer.from(raw))
      pages++
      assert.ok(data.cursor > cursor)
      cursor = data.cursor
      episodes += data.episodes.length
      subscriptions += data.subscriptions.length
      bytes += raw.byteLength
      for (const e of data.episodes) digest.update(e.id + "\n")
      if (pages % 100 === 0) high = Math.max(high, memory())
      if (!data.more) break
    }
    assert.equal(episodes, size)
    assert.equal(subscriptions, subs)
    run.walk = {
      ms: performance.now() - start,
      pages,
      episodes,
      subscriptions,
      bytes,
      cursor,
      idDigest: digest.digest("hex"),
      sampledMiB: Math.max(high, memory())
    }
  }
  return run
}

async function isolated(fn) {
  const dir = mkdtempSync(join(tmpdir(), "podlist-wire-bench-"))
  try {
    const copy = (kind) => {
      const file = join(dir, kind + ".sqlite")
      copyFileSync(seed, file, constants.COPYFILE_FICLONE)
      return file
    }
    return await fn(copy)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
// Separate controlled test. Each variant uses an identical starting file, first
// validating a mixed batch, then checking every position acknowledgement and
// comparing the final snapshots, including everything outside the queue.
if (process.argv.includes("--positions")) {
  const outputs = []
  const timings = []
  for (const kind of ["node", "rust"]) {
    console.error("Position diagnostic", kind)
    const result = await isolated(async (copy) => {
      const file = copy(kind)
      const result = await withServer(kind, file, async ({ json, request }) => {
        const start = await json(push, writes)
        assert.equal(start.accepted, 9)
        const samples = []
        for (let i = 0; i < 110; i++) {
          const body = { operations: [position(300 + i)] }
          const begin = performance.now()
          const raw = await request(push, body)
          const time = performance.now() - begin
          if (i >= 10) samples.push(time)
          const ack = JSON.parse(Buffer.from(raw))
          assert.equal(ack.accepted, 1)
          assert.equal(ack.cursor, start.cursor + i + 1)
        }
        const saved = await json(snapshot)
        assert.equal(saved.snapshot.listeningLog["2026-12-20"]["pod-0"], 560)
        assert.equal(
          saved.snapshot.playlists[0].entries.find((e) => e.episodeId === "ep-1").position,
          429
        )
        return { samples, saved }
      })
      if (kind === "rust")
        assert.deepEqual(await withServer("node", file, ({ json }) => json(snapshot)), result.saved)
      return result
    })
    outputs.push(result.saved)
    const sorted = [...result.samples].sort((a, b) => a - b)
    timings.push({
      kind,
      median: (sorted[49] + sorted[50]) / 2,
      p95: sorted[94],
      samples: result.samples
    })
  }
  assert.deepEqual(outputs[1], outputs[0])
  console.log(JSON.stringify({ size, timings }))
  process.exit(0)
}
await isolated(async (copy) => {
  const nodeFile = copy("node")
  const node = await withServer("node", nodeFile, validate)
  const file = copy("rust")
  const actual = await withServer("rust", file, async (ctx) => {
    const result = await validate(ctx)
    // A future tag must reject the entire batch.
    await ctx.json(
      push,
      {
        operations: [star(32), op(33, { _tag: "FutureEdit", days: 15 })]
      },
      422
    )
    assert.deepEqual(await ctx.json(snapshot), result.saved)
    return result
  })
  function entryIndex(path) {
    const db = new DatabaseSync(path, { readOnly: true })
    try {
      return db.prepare("SELECT * FROM entry_index ORDER BY playlist_id,ordinal").all()
    } finally {
      db.close()
    }
  }
  assert.deepEqual(entryIndex(file), entryIndex(nodeFile))
  for (const k of Object.keys(node)) assert.deepEqual(actual[k], node[k], k + " parity")
  for (const kind of ["rust", "node"]) {
    const saved = await withServer(kind, file, ({ json }) => json(snapshot))
    assert.deepEqual(saved, node.saved, kind + " restart after Rust writes")
  }
})
console.error("Verified protocol, ordering, retry, paging, persistence and Node readback", size)
for (const kind of smoke ? ["node", "rust"] : ["node", "rust", "rust", "node"]) {
  const walk = full && !runs.some((r) => r.kind === kind)
  console.error("Timing", kind, size, walk ? "including full catalogue" : "")
  runs.push(
    await isolated((copy) => withServer(kind, copy(kind), (ctx) => measure(ctx, kind, walk)))
  )
}
if (full) assert.equal(runs[0].walk.idDigest, runs[1].walk.idDigest)
const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b)
  return (sorted[Math.floor((sorted.length - 1) / 2)] + sorted[Math.floor(sorted.length / 2)]) / 2
}
const summary = {}
for (const kind of ["node", "rust"]) {
  const rows = runs.filter((r) => r.kind === kind)
  const times = {}
  for (const name of Object.keys(rows[0].samples)) {
    const samples = rows.flatMap((r) => r.samples[name]).sort((a, b) => a - b)
    times[name] = { median: median(samples), p95: samples[Math.ceil(samples.length * 0.95) - 1] }
  }
  summary[kind] = {
    mixedRps: median(rows.map((r) => r.mixedRps)),
    startup: median(rows.map((r) => r.startup)),
    rssMiB: median(rows.map((r) => r.rssMiB.pushStar)),
    times,
    walk: rows[0].walk
  }
}
// Separate SQL diagnostic on the immutable seed. No HTTP, serialization or server startup.
// The normal page uses the default count plan. Counts for the sidebar can skip two joins
// when every podcast is subscribed. Verify that precondition on this fixture.
async function counts() {
  const { compileCount } = await import("../../domain/src/ViewQuery.ts")
  const db = new DatabaseSync(seed, { readOnly: true })
  try {
    db.exec("PRAGMA cache_size=-65536; PRAGMA temp_store=MEMORY; PRAGMA mmap_size=268435456; BEGIN")
    const probe = db.prepare(
      "SELECT EXISTS (SELECT 1 FROM subscription WHERE unsubscribed_at IS NOT NULL) AS hasUnsub"
    )
    const plans = [false, true].map((allSubscribed) => {
      const { sql, params } = compileCount(all, 0, { useFts5: true, allSubscribed })
      assert.equal(params.length, 0)
      return db.prepare(sql)
    })
    const joined = [],
      fast = []
    for (let i = 0; i < (smoke ? 2 : 11); i++) {
      for (const index of i % 2 ? [1, 0] : [0, 1]) {
        const start = performance.now()
        if (index) assert.equal(probe.get().hasUnsub, 0)
        const { total } = plans[index].get()
        const elapsed = performance.now() - start
        assert.equal(total, size)
        if (i > 0) (index ? fast : joined).push(elapsed)
      }
    }
    return { joinedMs: median(joined), allSubscribedMs: median(fast) }
  } finally {
    db.close()
  }
}
// Time the production Rust page separately. Check visibility with a retained unsubscribed
// feed too, where starred and queued episodes must remain visible.
async function countHttp(copy) {
  const file = copy("rust")
  const baseline = await withServer("node", copy("node"), async ({ json }) =>
    json("/reads/filter", all)
  )
  const wall = await withServer("rust", file, async ({ json, request }) => {
    const result = await json("/reads/filter", all)
    assert.deepEqual(
      { ...result, continuation: !!result.continuation },
      { ...baseline, continuation: !!baseline.continuation }
    )
    const times = []
    for (let i = 0; i < (smoke ? 2 : 24); i++) {
      const start = performance.now()
      await request("/reads/filter", all)
      if (i >= (smoke ? 1 : 4)) times.push(performance.now() - start)
    }
    return median(times)
  })
  const db = new DatabaseSync(file)
  db.exec("UPDATE subscription SET unsubscribed_at=1800000000000 WHERE id='pod-0'")
  db.close()
  const read = async ({ json }) => {
    const page = await json("/reads/filter", all)
    assert.ok(page.total < size && page.total > size - 350)
    return { ...page, continuation: !!page.continuation }
  }
  const expected = await withServer("node", file, read)
  const actual = await withServer("rust", file, read)
  assert.deepEqual(actual, expected)
  return wall
}
const countDiagnostic = await counts()
countDiagnostic.rustPageMs = await isolated(countHttp)
const machine = {
  node: process.version,
  sqlite: process.versions.sqlite,
  arch: arch(),
  os: release(),
  cpu: cpus()[0].model,
  load: loadavg()
}
console.log(
  JSON.stringify(
    {
      paired: true,
      size,
      subs,
      dbBytes: statSync(seed).size,
      machine,
      countDiagnostic,
      summary,
      runs
    },
    null,
    2
  )
)
