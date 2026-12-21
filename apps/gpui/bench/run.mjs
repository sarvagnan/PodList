import { silentMp3, startDemo } from "../../../packages/web/ui-flows/demo.mjs"
import { spawn, execFileSync } from "node:child_process"
import { createRequire } from "node:module"
import { join } from "node:path"
import { createServer, request } from "node:http"
import { once } from "node:events"
import { tmpdir, loadavg } from "node:os"
import { createHash } from "node:crypto"
import {
  mkdtempSync,
  rmSync,
  appendFileSync,
  copyFileSync,
  cpSync,
  mkdirSync,
  constants,
  readdirSync,
  readFileSync,
  existsSync
} from "node:fs"
import { createInterface } from "node:readline"
import assert from "node:assert/strict"

// PODLIST_BENCH_OUT selects a frozen build made by bench/snapshot.sh and bench/build.sh.
const dir = join(import.meta.dirname, ".."),
  output = process.env.PODLIST_BENCH_OUT ?? join(dir, "target/full")
const provenancePath = join(output, "../../../../provenance.json")
const build = existsSync(provenancePath)
  ? JSON.parse(readFileSync(provenancePath, "utf8")).tree_sha256.slice(0, 12)
  : "working-tree"
const electron = createRequire(new URL("../../../packages/desktop/package.json", import.meta.url))(
  "electron"
)
const ids = { native: "app.podlist.uitour.desktopnative", gpui: "app.podlist.uitour.gpui.full" }
const args = process.argv.slice(2)
const result = process.env.PODLIST_TRIALS ?? join(output, "trials.jsonl")
function usage(pid) {
  const rows = execFileSync("/bin/ps", ["-axo", "pid=,ppid="], { encoding: "utf8" })
    .trim()
    .split("\n")
    .map((s) => s.trim().split(/\s+/))
  const tree = new Set([String(pid)])
  let size
  do {
    size = tree.size
    for (const [id, parent] of rows) if (tree.has(parent)) tree.add(id)
  } while (size !== tree.size)
  const sample = JSON.parse(
    execFileSync(join(output, "footprint"), [...tree], { encoding: "utf8" })
  )
  sample.now = performance.now()
  return sample
}
function clear(name) {
  if (ids[name])
    try {
      execFileSync("defaults", ["delete", ids[name]], { stdio: "ignore" })
    } catch {}
}
// The Rust session keeps one database per server under server-<sha256(origin)[..16]>.
function gpuiStore(origin) {
  return "server-" + createHash("sha256").update(origin).digest("hex").slice(0, 16)
}
function saveSeed(profile, count, path) {
  // Only run after the child has closed, on the disposable test profile.
  const files = readdirSync(profile).filter((file) => /^[A-Fa-f0-9-]{36}\.sqlite$/.test(file))
  const stores = readdirSync(profile).filter((file) => /^server-[0-9a-f]{16}$/.test(file))
  assert.equal(files.length + stores.length, 1)
  const db = files.length ? join(profile, files[0]) : join(profile, stores[0], "library.sqlite")
  const check = execFileSync(
    "/usr/bin/sqlite3",
    [db, "PRAGMA wal_checkpoint(TRUNCATE); SELECT COUNT(*) FROM episode;"],
    { encoding: "utf8" }
  )
  assert.equal(check.trim(), "0|0|0\n" + count)
  copyFileSync(db, path, constants.COPYFILE_FICLONE | constants.COPYFILE_EXCL)
}
// PODLIST_QUIET_LOAD=N waits up to PODLIST_QUIET_WAIT seconds (default 1800)
// for the one-minute load average to fall below N. Records whether it did.
async function quiet() {
  const limit = Number(process.env.PODLIST_QUIET_LOAD)
  if (!limit) return undefined
  const stop = Date.now() + 1000 * Number(process.env.PODLIST_QUIET_WAIT ?? 1800)
  while (loadavg()[0] >= limit && Date.now() < stop) await new Promise((r) => setTimeout(r, 5000))
  return loadavg()[0] < limit
}
async function launch(name, demo, mode = "full", iteration = 0) {
  const calm = await quiet()
  const seed = mode === "scale" && process.env.PODLIST_SCALE_SEED
  const profile = mkdtempSync(join(tmpdir(), "podlist-full-"))
  clear(name)
  const env = {
    ...process.env,
    PODLIST_UI_DATA_DIRECTORY: profile,
    PODLIST_USER_DATA: profile,
    PODLIST_MODE: mode,
    GPUI_CHECK: mode,
    PODLIST_URL: demo.base,
    PODLIST_HIDDEN_WINDOW: "1"
  }
  delete env.ELECTRON_RUN_AS_NODE
  delete env.PODLIST_WEB_ROOT
  if (env.PODLIST_ELECTRON_SHELL) env.PODLIST_WEB_ROOT = join(env.PODLIST_ELECTRON_SHELL, "web")
  const isElectron = name === "electron"
  const binary = isElectron ? electron : join(output, name + ".app/Contents/MacOS", name)
  const data = {
    name,
    iteration,
    build,
    quiet: calm,
    started: new Date().toISOString(),
    load: [loadavg()]
  }
  if (seed) {
    try {
      if (isElectron) {
        assert.equal(seed, "electron")
        cpSync(join(output, "electron-seed", "Partitions"), join(profile, "Partitions"), {
          recursive: true,
          mode: constants.COPYFILE_FICLONE
        })
      } else {
        assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(demo.base))
        // A checkpointed, closed synthetic test database. Keep the original intact.
        if (name === "gpui") {
          mkdirSync(join(profile, gpuiStore(demo.base)))
          copyFileSync(
            seed,
            join(profile, gpuiStore(demo.base), "library.sqlite"),
            constants.COPYFILE_FICLONE
          )
        } else {
          const id = "00000000-0000-4000-8000-000000000001"
          copyFileSync(seed, join(profile, id + ".sqlite"), constants.COPYFILE_FICLONE)
          execFileSync("defaults", [
            "write",
            ids[name],
            "PodList.serverDatabases",
            "-dict",
            demo.base,
            id
          ])
        }
      }
      data.seeded = true
    } catch (error) {
      clear(name)
      rmSync(profile, { recursive: true, force: true })
      throw error
    }
  }
  const start = performance.now()
  if (mode === "first") demo.start = start
  const child = spawn(binary, isElectron ? [join(dir, "electron.mjs")] : [], {
    env,
    stdio: ["ignore", "pipe", "pipe"],
    timeout:
      Number(process.env.PODLIST_LAUNCH_TIMEOUT) ||
      (seed ? 180000 : mode === "scale" ? 1860000 : 65000),
    killSignal: "SIGKILL"
  })
  const ended = new Promise((resolve, reject) => {
    child.on("error", reject)
    child.on("close", (code, sig) => resolve(sig ?? code))
  })
  let errors = ""
  const lines = []
  child.stderr.on("data", (d) => (errors = (errors + d).slice(-3000)))
  try {
    for await (const line of createInterface({ input: child.stdout })) {
      lines.push(line)
      // PODLIST_ECHO=1 mirrors client lines to stderr for diagnostics watchers.
      if (process.env.PODLIST_ECHO) console.error("LINE " + child.pid + " " + line.slice(0, 80))
      if (mode === "partial" && line === "STREAMING") demo.resume()
      if (mode === "first" && line === "STREAMING") data.playing = performance.now() - start
      if (line.startsWith("USABLE ")) {
        data.usable = performance.now() - start
        data.firstRows = Number(line.slice(7))
        console.log(
          "First populated scroll",
          name,
          env.PODLIST_SCALE,
          Math.round(data.usable),
          "ms",
          data.firstRows,
          "rows"
        )
      }
      if (line === "IDLE_VERIFIED") data.idleVerified = true
      if (line === "READY") data.ready = performance.now() - start
      if (["IDLE", "IDLE_END", "PLAY", "PLAY_END"].includes(line)) data[line] = usage(child.pid)
      if (mode === "scale" && line.startsWith("CHECKPOINT ")) {
        appendFileSync(
          join(output, "scale-checkpoints.jsonl"),
          JSON.stringify({
            ...data,
            count: Number(env.PODLIST_SCALE),
            ...JSON.parse(line.slice(11))
          }) + "\n"
        )
      }
      if (line.startsWith("RESULT ")) Object.assign(data, JSON.parse(line.slice(7)))
    }
    const status = await ended
    data.load.push(loadavg())
    if (seed && name === "gpui")
      assert.deepEqual(
        readdirSync(profile).filter((f) => f.startsWith("server-")),
        [gpuiStore(demo.base)],
        "GPUI ignored the seed"
      )
    if (status !== 0) throw Error(name + " " + status + " " + lines.join(" ") + " " + errors)
    if (mode === "first") {
      assert(data.playing > data.usable && data.usable > demo.page && demo.audio > 0)
      assert.equal(data.firstRows, demo.rows)
      Object.assign(data, {
        count: demo.count,
        request: demo.request,
        page: demo.page,
        audio: demo.audio
      })
      appendFileSync(
        process.env.PODLIST_TRIALS ?? join(output, "first.jsonl"),
        JSON.stringify(data) + "\n"
      )
      console.log(name, demo.count, "playing", Math.round(data.playing), "ms")
    } else if (mode === "scale") {
      data.count = Number(env.PODLIST_SCALE)
      assert(
        data.ready &&
          data.IDLE &&
          data.IDLE_END &&
          data.ms?.length === 20 &&
          data.jumps.length === (isElectron ? 1 : 3),
        JSON.stringify(lines)
      )
      console.log(
        name,
        data.count,
        Math.round(data.ready),
        data.IDLE.footprint,
        data.IDLE_END.footprint,
        (data.ms.toSorted((a, b) => a - b)[9] + data.ms.toSorted((a, b) => a - b)[10]) / 2,
        data.jumps
      )
      appendFileSync(
        process.env.PODLIST_TRIALS ?? join(output, "scale.jsonl"),
        JSON.stringify(data) + "\n"
      )
      if (env.PODLIST_SAVE_SCALE_SEED) saveSeed(profile, data.count, env.PODLIST_SAVE_SCALE_SEED)
    } else if (mode === "full") {
      assert(
        data.ready && data.ms?.length === 20 && data.seconds[0] > 4 && data.IDLE && data.PLAY_END,
        "missing timings " + lines.join(" ")
      )
      for (const phase of ["IDLE", "PLAY"]) {
        const a = data[phase],
          b = data[phase + "_END"]
        assert(
          a.processes === b.processes && b.cpu >= a.cpu && (!isElectron || a.processes >= 3),
          "process change " + JSON.stringify(data)
        )
        data[phase + "cpu"] = (100 * (b.cpu - a.cpu)) / (b.now - a.now)
      }
      console.log(
        name,
        iteration,
        "ready",
        data.ready.toFixed(0),
        "footprint",
        data.IDLE_END.footprint,
        data.PLAY_END.footprint,
        "cpu",
        data.PLAYcpu.toFixed(1),
        "adjacent",
        data.ms
          .slice()
          .sort((a, b) => a - b)[9]
          .toFixed(2)
      )
      appendFileSync(result, JSON.stringify(data) + "\n")
    } else {
      assert(
        lines.some((line) =>
          line.startsWith(
            {
              partial: "PARTIAL_OK",
              outbound: "OUTBOUND",
              return: "RETURNED",
              handoff: isElectron ? "RENAMED" : "HANDOFF"
            }[mode]
          )
        )
      )
      console.log(name, mode, lines.join(" "))
    }
  } finally {
    if (child.exitCode === null && !child.signalCode) child.kill("SIGKILL")
    await ended
    clear(name)
    rmSync(profile, { recursive: true, force: true })
  }
}
async function withDemo(work) {
  const demo = await startDemo({ large: true })
  try {
    await work(demo)
  } finally {
    demo.stop()
    await demo.stopped
  }
}
// Hold the second page until the real, muted player decodes a queued
// episode from a different podcast. All requests stay on the local demo.
async function partial(demo) {
  const gate = Promise.withResolvers()
  let detailReads = 0
  const proxy = createServer(async (req, res) => {
    const url = new URL(demo.base)
    const incoming = new URL(req.url, url)
    url.pathname = incoming.pathname
    url.search = incoming.search
    if (url.pathname === "/api/library/changes") {
      if (url.searchParams.get("since") === "0") url.searchParams.set("limit", "10")
      else await gate.promise
    }
    if (url.pathname.startsWith("/api/reads/episodes/")) detailReads++
    if (res.destroyed) return
    const upstream = request(
      url,
      { method: req.method, headers: { ...req.headers, host: url.host } },
      (response) => {
        res.writeHead(response.statusCode, response.headers)
        response.pipe(res)
      }
    )
    upstream.on("error", () => res.destroy())
    req.pipe(upstream)
  })
  proxy.on("upgrade", (_, socket) => socket.destroy())
  proxy.listen(0, "127.0.0.1")
  try {
    await once(proxy, "listening")
    await launch(
      "gpui",
      { base: `http://127.0.0.1:${proxy.address().port}`, resume: gate.resolve },
      "partial"
    )
    assert.equal(detailReads, 1)
  } finally {
    gate.resolve()
    proxy.close()
    proxy.closeAllConnections()
  }
}

// Use the real sync fixture, but hold back page two and supply silent media
// in place of its placeholder enclosure URLs. Never push playback to the fixture.
async function first(base, count, name) {
  assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(base))
  assert(["native", "gpui"].includes(name))
  const demo = { count }
  const bytes = silentMp3(30)
  const proxy = createServer(async (req, res) => {
    try {
      const url = new URL(req.url, base)
      if (url.origin !== base || url.pathname === "/api/sync/push") return res.writeHead(403).end()
      if (url.pathname === "/silent.mp3") {
        demo.audio ??= performance.now() - demo.start
        const range = req.headers.range?.match(/^bytes=(\d+)-(\d*)$/)
        const lo = Number(range?.[1] ?? 0)
        const hi = Math.min(Number(range?.[2] || bytes.length - 1), bytes.length - 1)
        if (lo > hi) return res.writeHead(416).end()
        res.writeHead(range ? 206 : 200, {
          "content-type": "audio/mpeg",
          "content-length": hi - lo + 1,
          "accept-ranges": "bytes",
          ...(range ? { "content-range": `bytes ${lo}-${hi}/${bytes.length}` } : {})
        })
        return res.end(bytes.subarray(lo, hi + 1))
      }
      if (url.pathname === "/api/library/changes") {
        if (url.searchParams.get("since") !== "0") return
        demo.request = performance.now() - demo.start
        const response = await fetch(url, { redirect: "error" })
        assert(response.ok)
        const page = await response.json()
        assert(page.more && page.episodes.length >= 16)
        for (const episode of page.episodes) episode.audioUrl = demo.base + "/silent.mp3"
        demo.rows = page.episodes.length
        res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(page))
        demo.page = performance.now() - demo.start
        return
      }
      const upstream = request(
        url,
        { method: req.method, headers: { ...req.headers, host: url.host } },
        (r) => {
          res.writeHead(r.statusCode, r.headers)
          r.pipe(res)
        }
      )
      upstream.on("error", () => res.destroy())
      req.pipe(upstream)
    } catch (error) {
      console.error(error)
      res.destroy()
    }
  })
  proxy.on("upgrade", (_, socket) => socket.destroy())
  proxy.listen(0, "127.0.0.1")
  try {
    await once(proxy, "listening")
    demo.base = `http://127.0.0.1:${proxy.address().port}`
    // The first 500 changes contain two Subscriptions and 498 Episodes.
    process.env.PODLIST_SCALE = "498"
    await launch(name, demo, "first")
  } finally {
    proxy.close()
    proxy.closeAllConnections()
  }
}
async function sync(demo) {
  let id, episode
  for (const [name, mode, expected, position] of [
    ["gpui", "outbound", "From GPUI", 23],
    ["native", "handoff", "Via Mac", 42],
    ["electron", "handoff", "Via Electron", 42],
    ["gpui", "return", "Via Electron", 42]
  ]) {
    await launch(name, demo, mode)
    const { snapshot } = await (await fetch(demo.base + "/api/sync/pull?since=0")).json()
    const list = snapshot.playlists.find((p) => p.name === expected)
    assert(list, JSON.stringify(snapshot.playlists.map((p) => p.name)))
    id ??= list.id
    episode ??= list.cursor
    assert.equal(list.id, id)
    assert.equal(snapshot.activePlaylistId, id)
    assert.equal(list.entries.length, 1)
    assert.equal(list.entries[0].episodeId, episode)
    assert.equal(list.cursor, episode)
    assert(Math.abs(list.entries[0].position - position) < 3, JSON.stringify(list.entries))
    console.log("Server confirmed", list.name, list.entries[0].position)
  }
}
if (args[0] === "electron-template") {
  const base = args[1]
  assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(base))
  const profile = join(output, "electron-template")
  mkdirSync(profile)
  const env = {
    ...process.env,
    PODLIST_MODE: "template",
    PODLIST_URL: base,
    PODLIST_USER_DATA: profile,
    PODLIST_HIDDEN_WINDOW: "1"
  }
  delete env.ELECTRON_RUN_AS_NODE
  delete env.PODLIST_WEB_ROOT
  if (env.PODLIST_ELECTRON_SHELL) env.PODLIST_WEB_ROOT = join(env.PODLIST_ELECTRON_SHELL, "web")
  execFileSync(electron, [join(dir, "electron.mjs")], { env, timeout: 60000 })
} else if (args[0] === "scale") {
  const [, count, base, ...clients] = args
  assert(["10000", "100000", "1000000"].includes(count) && /^http:\/\/127\.0\.0\.1:\d+$/.test(base))
  if (process.env.PODLIST_SAVE_SCALE_SEED)
    assert(!process.env.PODLIST_SCALE_SEED && clients.length === 1 && !!ids[clients[0]])
  process.env.PODLIST_SCALE = count
  const view = await (
    await fetch(base + "/api/reads/filter", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ filter: {}, sort: "publishedDesc", limit: null, pageSize: 1 })
    })
  ).json()
  assert.equal(view.total, Number(count))
  for (const name of clients.length ? clients : ["gpui", "native", "electron"]) {
    assert(["gpui", "native", "electron"].includes(name))
    try {
      await launch(name, { base }, "scale", 1)
    } catch (error) {
      console.error(error)
      process.exitCode = 1
    }
  }
} else if (args[0] === "first") {
  const [, count, base, ...clients] = args
  assert(["10000", "100000", "1000000"].includes(count))
  for (const name of clients.length ? clients : ["native", "gpui"])
    await first(base, Number(count), name)
} else if (args[0] === "partial") await withDemo(partial)
else if (args[0] === "sync") await withDemo(sync)
else if (args[0] === "run") {
  const order = ["native", "gpui", "electron"]
  for (let i = 0; i < Number(args[1] || 3); i++)
    for (let j = 0; j < 3; j++) await withDemo((d) => launch(order[(i + j) % 3], d, "full", i + 1))
} else for (const name of args) await withDemo((d) => launch(name, d))
