// A first catalogue import by the shared Rust core from the real Rust server on loopback,
// without a window.
//   node bench/headless-import.mjs <server-database> <podlist-server> <catalogue_import> [options]
// The database comes from bench/server-fixture.mjs and is cloned for each run. Build the
// importer in packages/core with
//   cargo build --release --no-default-features --features storage,sync --example catalogue_import
//   --runs N       imports, one after another (default 1)
//   --browse       read a block ten times a second meanwhile
//   --native       import through a connection set up as the native clients' is
//   --edits        star an Episode ten times a second meanwhile
//   --again        then sync 20 new Episodes, 50 times
//   --kills N      kill the importer N times along the way, start it again, and check that every
//                  edit it had confirmed is still there. For --digest, not for timing.
//   --digest       also print what the last Library holds, to compare two builds
//   --prefix CMD   run the importer under CMD, such as "/usr/bin/time -l"
//   --dir DIR      where the disposable files go (default: beside the server database)
//   --label NAME --out FILE.jsonl
import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { appendFileSync, constants, copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:net"
import { dirname, join, resolve } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { setTimeout as delay } from "node:timers/promises"
import { parseArgs } from "node:util"

const { positionals, values: options } = parseArgs({
  allowPositionals: true,
  options: {
    runs: { type: "string", default: "1" },
    browse: { type: "boolean", default: false },
    native: { type: "boolean", default: false },
    edits: { type: "boolean", default: false },
    again: { type: "boolean", default: false },
    kills: { type: "string", default: "0" },
    digest: { type: "boolean", default: false },
    prefix: { type: "string", default: "" },
    dir: { type: "string" },
    label: { type: "string", default: "working-tree" },
    out: { type: "string" }
  }
})
const [fixture, server, importer] = positionals.map((p) => resolve(p))
assert(fixture && server && importer)
const access = new DatabaseSync(fixture + ".access", { readOnly: true })
const serverId = Object.values(access.prepare("SELECT value FROM config WHERE id='id'").get())[0]
access.close()

const freePort = async () => {
  const probe = createServer().listen(0, "127.0.0.1")
  await new Promise((done) => probe.on("listening", done))
  const { port } = probe.address()
  await new Promise((done) => probe.close(done))
  return port
}
const cpu = (pid) =>
  execFileSync("ps", ["-o", "time=", "-p", String(pid)], { encoding: "utf8" }).trim()

/** Runs to the end, or kills it after `limit` milliseconds. Resolves to what it printed. */
const start = async (command, limit) => {
  const child = spawn(command[0], command.slice(1))
  const [out, err] = [child.stdout, child.stderr].map((stream) =>
    stream.setEncoding("utf8").toArray()
  )
  const timer = limit && setTimeout(() => child.kill("SIGKILL"), limit)
  const [status, signal] = await new Promise((done) => child.on("close", (...how) => done(how)))
  clearTimeout(timer)
  const killed = signal === "SIGKILL"
  const stderr = (await err).join("")
  assert(status === 0 || (limit && killed), stderr)
  return { killed, lines: (await out).join("").split("\n"), stderr }
}

for (let run = 0; run < Number(options.runs); run++) {
  const dir = mkdtempSync(join(options.dir ?? dirname(fixture), "headless-"))
  const db = join(dir, "server.db")
  const library = join(dir, "library.sqlite")
  let child
  const stop = async () => {
    if (!child || child.exitCode !== null || child.signalCode !== null) return
    const ending = child
    const closed = new Promise((done) => ending.on("close", done))
    ending.kill("SIGTERM")
    const timer = setTimeout(() => ending.kill("SIGKILL"), 10_000)
    await closed
    clearTimeout(timer)
  }
  const serve = async () => {
    await stop()
    // A fresh copy of the access database makes the setup code usable again.
    for (const suffix of [".access", ".access.setup"])
      copyFileSync(fixture + suffix, db + suffix, constants.COPYFILE_FICLONE)
    const port = await freePort()
    child = spawn(server, [], {
      env: { HOST: "127.0.0.1", PORT: String(port), DATABASE_PATH: db, PODLIST_LOG: "quiet" },
      stdio: "ignore"
    })
    const origin = `http://127.0.0.1:${port}`
    for (let i = 0; ; i++) {
      try {
        await fetch(origin + "/api/access")
        break
      } catch (error) {
        assert(i < 1200 && child.exitCode === null, `server did not start: ${String(error)}`)
        await delay(50)
      }
    }
    const code = readFileSync(db + ".access.setup", "utf8").trim()
    return `${origin}/devices#pair=${code}&server=${String(serverId)}`
  }
  const prefix = options.prefix.split(" ").filter(Boolean)
  const report = ({ lines, stderr }) => {
    const [value, kernel] = [lines, stderr.split("\n")].map((l) =>
      l.findLast((line) => line.startsWith("{"))
    )
    return { ...JSON.parse(value), ...(kernel && { process: JSON.parse(kernel) }) }
  }
  const importTo = async (limit) => {
    const command = [importer, "import", library, await serve()]
    for (const how of ["browse", "native", "edits"]) if (options[how]) command.push(how)
    // Killing the prefix would leave the importer running.
    return start([...(limit ? [] : prefix), ...command], limit)
  }
  try {
    copyFileSync(fixture, db, constants.COPYFILE_FICLONE)
    const starred = []
    const keep = (lines) =>
      starred.push(...lines.flatMap((l) => l.match(/^starred (.*)$/)?.[1] ?? []))
    let kills = 0
    while (kills < Number(options.kills)) {
      const attempt = await importTo(200 + Math.random() * 700)
      keep(attempt.lines)
      if (!attempt.killed) break
      kills++
    }
    const done = await importTo()
    keep(done.lines)
    const result = {
      label: options.label,
      run,
      ...report(done),
      serverCpu: cpu(child.pid)
    }
    if (kills) result.kills = kills
    if (starred.length) {
      const saved = new DatabaseSync(library, { readOnly: true })
      const has = saved.prepare("SELECT starred FROM episode_state WHERE episode_id = ?")
      for (const id of starred) assert.equal(has.get(id)?.starred, 1, `lost the edit of ${id}`)
      saved.close()
      result.editsKept = starred.length
    }
    if (options.digest && run === Number(options.runs) - 1)
      result.digest = JSON.parse(execFileSync(importer, ["digest", library], { encoding: "utf8" }))
    if (options.again)
      result.again = report(await start([...prefix, importer, "again", library, await serve()]))
    console.log(JSON.stringify(result))
    if (options.out) appendFileSync(options.out, JSON.stringify(result) + "\n")
  } finally {
    await stop()
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 })
  }
}
