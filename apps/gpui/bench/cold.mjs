// First use of a paired server's Library, against the real Rust server on loopback.
//   node bench/cold.mjs <server-database> <podlist-server> <podlist> [options]
// The database comes from bench/server-fixture.mjs and is cloned for each run, as is
// the profile, so nothing here outlives the run. <podlist> is a release build with
// `--features verify`.
//   --runs N         fresh launches (default 1)
//   --page-delay MS  hold each catalogue page this long, to separate use from import
//   --saved MS       first quit a launch this long into its import, then measure the next
//   --second         also measure a launch with the finished profile
//   --offline-search refuse server requests after the local replica is ready
//   --index          wait for full-text indexing to finish too
//   --keep FILE      keep the last run's finished profile here, and its server's
//                    database at FILE.server, which the profile has synced past the fixture
//   --profile FILE   start from a pair kept earlier
//   --label NAME --out FILE.jsonl
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { createHash } from "node:crypto"
import {
  appendFileSync,
  constants,
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync
} from "node:fs"
import { Agent, createServer, request } from "node:http"
import { loadavg } from "node:os"
import { join, resolve } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { createInterface } from "node:readline"
import { setTimeout as delay } from "node:timers/promises"
import { parseArgs } from "node:util"
import { silentMp3 } from "../../../packages/web/ui-flows/demo.mjs"

const { positionals, values: options } = parseArgs({
  allowPositionals: true,
  options: {
    runs: { type: "string", default: "1" },
    "page-delay": { type: "string", default: "0" },
    saved: { type: "string" },
    second: { type: "boolean", default: false },
    profile: { type: "string" },
    keep: { type: "string" },
    index: { type: "boolean", default: false },
    "offline-search": { type: "boolean", default: false },
    label: { type: "string", default: "working-tree" },
    out: { type: "string" },
    audio: { type: "string", default: "18999" }
  }
})
const [fixture, server, client] = positionals.map((p) => resolve(p))
const sha = createHash("sha256").update(readFileSync(client)).digest("hex").slice(0, 16)
const read = (path, sql) => {
  const db = new DatabaseSync(path, { readOnly: true })
  try {
    return Object.values(db.prepare(sql).get())[0]
  } finally {
    db.close()
  }
}
const count = read(fixture, "SELECT count(*) FROM episode")

// Playback must still be active at handover, even on a slow catalogue import.
// Allow time for the scroll and search steps before the replica wait starts.
const catalogueWait = Number.parseInt(process.env.PODLIST_CATALOGUE_WAIT_SECONDS, 10)
const mp3 = silentMp3((catalogueWait > 0 ? catalogueWait : 1800) + 600)
const audio = createServer((req, res) => {
  const range = /^bytes=(\d+)-(\d*)/.exec(req.headers.range ?? "")
  const start = range ? Number(range[1]) : 0
  const end = Math.min(mp3.length - 1, range?.[2] ? Number(range[2]) : Infinity)
  res.writeHead(range ? 206 : 200, {
    "content-type": "audio/mpeg",
    "accept-ranges": "bytes",
    "content-length": end - start + 1,
    ...(range && { "content-range": `bytes ${start}-${end}/${mp3.length}` })
  })
  res.end(mp3.subarray(start, end + 1))
}).listen(Number(options.audio), "127.0.0.1")

const children = new Set()
const start = (binary, env, stdio, args = []) => {
  const child = spawn(binary, args, { env, stdio })
  children.add(child)
  child.closed = new Promise((done) =>
    child.on("close", (code) => {
      children.delete(child)
      done(code)
    })
  )
  return child
}
const stop = async (child) => {
  child.kill("SIGTERM")
  await Promise.race([child.closed, delay(10_000).then(() => child.kill("SIGKILL"))])
  await child.closed
}
let current
process.on("exit", () => {
  children.forEach((child) => child.kill("SIGKILL"))
  if (current) rmSync(current, { recursive: true, force: true, maxRetries: 5 })
})
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => process.exit(1))

const clone = (from, to) => copyFileSync(from, to, constants.COPYFILE_FICLONE)
const keep = (from, to) => {
  const db = new DatabaseSync(from)
  db.exec("PRAGMA wal_checkpoint(TRUNCATE)")
  db.close()
  clone(from, to)
}
const freePort = async () => {
  const probe = createServer().listen(0, "127.0.0.1")
  await new Promise((done) => probe.on("listening", done))
  const { port } = probe.address()
  await new Promise((done) => probe.close(done))
  return port
}

async function serve(dir, port) {
  const db = join(dir, "server.db")
  // A fresh copy of the access database makes the setup code usable again.
  for (const suffix of [".access", ".access.setup"]) clone(fixture + suffix, db + suffix)
  const child = start(
    server,
    { HOST: "127.0.0.1", PORT: String(port), DATABASE_PATH: db, PODLIST_LOG: "quiet" },
    "ignore"
  )
  const code = readFileSync(db + ".access.setup", "utf8").trim()
  const serverId = read(fixture + ".access", "SELECT value FROM config WHERE id='id'")
  for (let i = 0; ; i++) {
    try {
      await fetch(`http://127.0.0.1:${port}/api/access`)
      return { child, link: `/devices#pair=${code}&server=${String(serverId)}` }
    } catch (error) {
      assert(i < 1200 && child.exitCode === null, `server did not start: ${String(error)}`)
      await delay(50)
    }
  }
}

/** Counts and optionally delays requests, on the address the client pairs with. */
async function proxy(target, pageDelay) {
  const agent = new Agent({ keepAlive: true })
  const seen = {}
  let offline = false
  const http = createServer(async (req, res) => {
    const route = req.url.split("?")[0].replace(/(episodes)\/.*/, "$1/:id")
    if (offline) {
      const key = `offline ${req.method} ${route}`
      seen[key] = { n: (seen[key]?.n ?? 0) + 1 }
      req.resume()
      res.destroy()
      return
    }
    const arrived = performance.now()
    if (route === "/api/library/changes" && pageDelay) await delay(pageDelay)
    const upstream = request(
      {
        host: "127.0.0.1",
        port: target,
        path: req.url,
        method: req.method,
        headers: req.headers,
        agent
      },
      (answer) => {
        res.writeHead(answer.statusCode, answer.headers)
        answer.pipe(res)
        answer.on("end", () => {
          const s = (seen[`${req.method} ${route}`] ??= { n: 0, ms: 0, max: 0 })
          const ms = performance.now() - arrived
          s.n++
          s.ms = Math.round(s.ms + ms)
          s.max = Math.max(s.max, Math.round(ms))
        })
      }
    )
    upstream.on("error", () => res.destroy())
    res.on("close", () => upstream.destroy())
    req.pipe(upstream)
  })
  http.on("upgrade", (_, socket) => socket.destroy())
  await new Promise((done) => http.listen(0, "127.0.0.1", done))
  return {
    http,
    seen,
    port: http.address().port,
    setOffline(value) {
      offline = value
    }
  }
}

const storeOf = (profile, link) =>
  join(
    profile,
    "server-" + createHash("sha256").update(new URL(link).origin).digest("hex").slice(0, 16),
    "library.sqlite"
  )

async function launch(profile, link, front, limit) {
  front.setOffline(false)
  const store = storeOf(profile, link)
  const waiting = () => read(store, "SELECT count(*) FROM episode_search_pending")
  const env = {
    ...process.env,
    PODLIST_UI_DATA_DIRECTORY: profile,
    PODLIST_HIDDEN_WINDOW: "1",
    PODLIST_URL: link,
    PODLIST_SCALE: String(count),
    GPUI_CHECK: "cold",
    ...(options.index && { PODLIST_WAIT_INDEX: "1" })
  }
  const spawned = performance.now()
  // macOS slows an app with no visible window, which a person's wouldn't be. This
  // argument turns that off for the one process, without saving a preference.
  const child = start(client, env, ["ignore", "pipe", "pipe"], ["-NSAppSleepDisabled", "YES"])
  const steps = {}
  let errors = ""
  child.stderr.on("data", (d) => (errors = (errors + d).slice(-4000)))
  const ok = new Promise((done) => {
    createInterface({ input: child.stdout }).on("line", (line) => {
      if (line.startsWith("STEP ")) {
        const { step, ...rest } = JSON.parse(line.slice(5))
        for (const key of ["ms", "at", "draw"]) rest[key] = Math.round(rest[key] * 10) / 10
        if (step === "replica" && options["offline-search"]) front.setOffline(true)
        steps[step] = { ...rest, launch: Math.round(performance.now() - spawned) }
        if (options["offline-search"] && ["replica", "oldest"].includes(step)) {
          steps[step].pending = waiting()
        }
        console.error(step.padEnd(14), JSON.stringify(steps[step]))
      }
      if (line === "COLD_OK") done(true)
    })
    child.closed.then(() => done(false))
  })
  if (limit) {
    await Promise.race([ok, delay(limit)])
    await stop(child)
    return { steps }
  }
  assert(await ok, "client failed: " + errors)
  const finished = performance.now()
  const result = {
    steps,
    unindexed: waiting(),
    episodes: read(store, "SELECT count(*) FROM episode")
  }
  if (options.index) {
    while (waiting() > 0) {
      assert(child.exitCode === null)
      await delay(500)
    }
    result.indexed = Math.round(performance.now() - spawned)
    result.indexing = Math.round(performance.now() - finished)
  }
  if (options["offline-search"]) {
    result.offlineSearch = true
    result.titleIndexBytes = read(
      store,
      "SELECT count(*) FROM sqlite_master WHERE name='episode_title_search_data'"
    )
      ? read(store, "SELECT sum(length(block)) FROM episode_title_search_data")
      : 0
    result.databaseBytes = read(store, "PRAGMA page_count") * read(store, "PRAGMA page_size")
  }
  await stop(child)
  assert.equal(result.episodes, count)
  return result
}

for (let run = 0; run < Number(options.runs); run++) {
  // .noindex keeps Spotlight away from the copies.
  current = mkdtempSync(join(fixture, "..", "run-"))
  const dir = join(current, "data.noindex")
  mkdirSync(dir)
  const profile = join(dir, "profile")
  const record = async (kind, work) => {
    const load = loadavg()[0]
    const row = {
      label: options.label,
      client: sha,
      kind,
      count,
      run,
      pageDelay: Number(options["page-delay"]),
      started: new Date().toISOString(),
      load: Math.round(load * 10) / 10,
      ...(await work())
    }
    if (options.out) appendFileSync(options.out, JSON.stringify(row) + "\n")
    else console.log(JSON.stringify(row))
  }
  let running, front
  try {
    clone(options.profile ? resolve(options.profile) + ".server" : fixture, join(dir, "server.db"))
    const port = await freePort()
    running = await serve(dir, port)
    front = await proxy(port, Number(options["page-delay"]))
    const link = () => `http://127.0.0.1:${front.port}${running.link}`
    const again = async () => {
      await stop(running.child)
      running = await serve(dir, port)
      for (const key of Object.keys(front.seen)) delete front.seen[key]
    }
    if (options.profile) {
      const store = storeOf(profile, link())
      mkdirSync(join(store, ".."), { recursive: true })
      clone(resolve(options.profile), store)
    }
    if (options.saved) {
      await launch(profile, link(), front, Number(options.saved))
      await again()
    }
    await record(
      options.saved ? "interrupted" : options.profile ? "finished" : "fresh",
      async () => ({
        ...(await launch(profile, link(), front)),
        requests: { ...front.seen }
      })
    )
    if (options.second) {
      await again()
      await record("finished", async () => ({
        ...(await launch(profile, link(), front)),
        requests: { ...front.seen }
      }))
    }
    if (options.keep) {
      await stop(running.child)
      keep(storeOf(profile, link()), resolve(options.keep))
      keep(join(dir, "server.db"), resolve(options.keep) + ".server")
    }
  } finally {
    front?.http.closeAllConnections()
    front?.http.close()
    if (running) await stop(running.child)
    rmSync(current, { recursive: true, force: true })
    current = undefined
  }
}
audio.close()
