// A first catalogue import by the shared Rust core from the real Rust server on loopback,
// without a window.
//   node bench/headless-import.mjs <server-database> <podlist-server> <catalogue_import> [options]
// The database comes from bench/server-fixture.mjs and is cloned for each run. Build the
// importer in packages/core with
//   cargo build --release --no-default-features --features storage,sync --example catalogue_import
//   --runs N       imports, one after another (default 1)
//   --browse       read a block ten times a second meanwhile
//   --digest       also print what the last Library holds, to compare two builds
//   --prefix CMD   run the importer under CMD, such as "/usr/bin/time -l"
//   --dir DIR      where the disposable files go (default: beside the server database)
//   --label NAME --out FILE.jsonl
import assert from "node:assert/strict"
import { execFileSync, spawn, spawnSync } from "node:child_process"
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
const cpu = (pid) => execFileSync("ps", ["-o", "time=", "-p", String(pid)], { encoding: "utf8" }).trim()

for (let run = 0; run < Number(options.runs); run++) {
  const dir = mkdtempSync(join(options.dir ?? dirname(fixture), "headless-"))
  let child
  try {
    // A fresh copy of the access database makes the setup code usable again.
    const db = join(dir, "server.db")
    for (const suffix of ["", ".access", ".access.setup"])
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
    const link = `${origin}/devices#pair=${code}&server=${String(serverId)}`
    const library = join(dir, "library.sqlite")
    const command = [...options.prefix.split(" ").filter(Boolean), importer, "import", library, link]
    if (options.browse) command.push("browse")
    const done = spawnSync(command[0], command.slice(1), { encoding: "utf8", maxBuffer: 1 << 28 })
    assert.equal(done.status, 0, done.stderr)
    const kernel = done.stderr.split("\n").findLast((line) => line.startsWith("{"))
    const result = {
      label: options.label,
      run,
      ...JSON.parse(done.stdout),
      ...(kernel && { process: JSON.parse(kernel) }),
      serverCpu: cpu(child.pid)
    }
    if (options.digest && run === Number(options.runs) - 1)
      result.digest = JSON.parse(execFileSync(importer, ["digest", library], { encoding: "utf8" }))
    console.log(JSON.stringify(result))
    if (options.out) appendFileSync(options.out, JSON.stringify(result) + "\n")
  } finally {
    if (child && child.exitCode === null) {
      const closed = new Promise((done) => child.on("close", done))
      child.kill("SIGTERM")
      await Promise.race([closed, delay(10_000).then(() => child.kill("SIGKILL"))])
      await closed
    }
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 })
  }
}
