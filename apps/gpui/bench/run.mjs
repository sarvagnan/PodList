import { startDemo } from "../../../packages/web/ui-flows/demo.mjs"
import { spawn, execFileSync } from "node:child_process"
import { createRequire } from "node:module"
import { join } from "node:path"
import { tmpdir } from "node:os"
import {
  mkdtempSync,
  rmSync,
  appendFileSync,
  copyFileSync,
  cpSync,
  mkdirSync,
  constants,
  readdirSync
} from "node:fs"
import { createInterface } from "node:readline"
import assert from "node:assert/strict"

const dir = join(import.meta.dirname, ".."),
  output = join(dir, "target/full")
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
function saveSeed(profile, count, path) {
  // Only run after the child has closed, on the disposable test profile.
  const files = readdirSync(profile).filter((file) => /^[A-Fa-f0-9-]{36}\.sqlite$/.test(file))
  assert.equal(files.length, 1)
  const db = join(profile, files[0])
  const check = execFileSync(
    "/usr/bin/sqlite3",
    [db, "PRAGMA wal_checkpoint(TRUNCATE); SELECT COUNT(*) FROM episode;"],
    { encoding: "utf8" }
  )
  assert.equal(check.trim(), "0|0|0\n" + count)
  copyFileSync(db, path, constants.COPYFILE_FICLONE | constants.COPYFILE_EXCL)
}
async function launch(name, demo, mode = "full", iteration = 0) {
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
  const isElectron = name === "electron"
  const binary = isElectron ? electron : join(output, name + ".app/Contents/MacOS", name)
  const data = { name, iteration }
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
      data.seeded = true
    } catch (error) {
      clear(name)
      rmSync(profile, { recursive: true, force: true })
      throw error
    }
  }
  const start = performance.now()
  const child = spawn(binary, isElectron ? [join(dir, "electron.mjs")] : [], {
    env,
    stdio: ["ignore", "pipe", "pipe"],
    timeout: seed ? 180000 : mode === "scale" ? 1860000 : 65000,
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
    if (status !== 0) throw Error(name + " " + status + " " + lines.join(" ") + " " + errors)
    if (mode === "scale") {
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
} else if (args[0] === "sync") await withDemo(sync)
else if (args[0] === "run") {
  const order = ["native", "gpui", "electron"]
  for (let i = 0; i < Number(args[1] || 3); i++)
    for (let j = 0; j < 3; j++) await withDemo((d) => launch(order[(i + j) % 3], d, "full", i + 1))
} else for (const name of args) await withDemo((d) => launch(name, d))
