// Time a fixed amount of new work against a synthetic catalogue of a given size.
// Usage: node bench/import-tail.mjs 1000000 http://127.0.0.1:PORT first overlap
// Inputs are the closed GPUI seeds created by PODLIST_SAVE_SCALE_SEED. Never
// open the seed for writing. Only the disposable child profile receives rows.
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { createHash } from "node:crypto"
import { once } from "node:events"
import { constants, copyFileSync, mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { createServer, request } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"

const [n, origin, ...builds] = process.argv.slice(2)
assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(origin))
assert(["10000", "100000", "1000000"].includes(n) && builds.length)
const root = join(import.meta.dirname, "../target")
const seed = join(root, "interactive", `seed-${n}.sqlite`)
const sha = (s) => createHash("sha256").update(s).digest("hex")
// Each page has the same titles, notes, media and distribution of timestamps
// in both builds. Only the identities and dates differ from the seed.
const rows = []
let cursor = 0
for (let i = 0; i < 24; i++) {
  const response = await fetch(origin + "/api/library/changes?since=" + cursor, {
    redirect: "error"
  })
  assert(response.ok)
  const page = await response.json()
  assert(page.more && page.episodes.length > 0)
  cursor = i % 8 === 7 ? 0 : page.cursor
  for (const [j, ep] of page.episodes.entries()) {
    ep.id = sha(`tail-${i}-${j}`).slice(0, 27)
    ep.guid = ep.id
    ep.published -= (12 + Math.floor(i / 8)) * 365 * 86400000
  }
  rows.push(page)
}

async function trial(build) {
  assert(/^[a-z0-9-]+$/i.test(build))
  const binary = join(root, build, "gpui.app/Contents/MacOS/gpui")
  const dir = mkdtempSync(join(tmpdir(), "podlist-tail-"))
  let sent = 0,
    start,
    end,
    firstScroll,
    launch
  const gaps = []
  const done = Promise.withResolvers()
  const proxy = createServer((req, res) => {
    const url = new URL(req.url, origin)
    if (url.origin !== origin || req.method !== "GET") return res.writeHead(403).end()
    if (url.pathname === "/api/library/changes") {
      const now = performance.now()
      if (sent) gaps.push(now - end)
      else start = now
      if (sent === rows.length) {
        done.resolve()
        return
      }
      const page = rows[sent++]
      const cursor = Number(url.searchParams.get("since")) + 500
      res.writeHead(200, { "content-type": "application/json" })
      res.end(JSON.stringify({ ...page, more: true, cursor }))
      end = performance.now()
      return
    }
    const upstream = request(url, { headers: { ...req.headers, host: url.host } }, (r) => {
      res.writeHead(r.statusCode, r.headers)
      r.pipe(res)
    })
    upstream.on("error", () => res.destroy())
    req.pipe(upstream)
  })
  proxy.on("upgrade", (_, socket) => socket.destroy())
  proxy.listen(0, "127.0.0.1")
  let child
  try {
    await once(proxy, "listening")
    const base = `http://127.0.0.1:${proxy.address().port}`
    const store = join(dir, "server-" + sha(base).slice(0, 16))
    mkdirSync(store)
    copyFileSync(
      seed,
      join(store, "library.sqlite"),
      constants.COPYFILE_FICLONE | constants.COPYFILE_EXCL
    )
    launch = performance.now()
    child = spawn(binary, [], {
      env: {
        ...process.env,
        PODLIST_MODE: "scale",
        GPUI_CHECK: "scale",
        PODLIST_HIDDEN_WINDOW: "1",
        PODLIST_URL: base,
        PODLIST_SCALE: n,
        PODLIST_UI_DATA_DIRECTORY: dir,
        PODLIST_USER_DATA: dir
      },
      timeout: 180000,
      killSignal: "SIGKILL"
    })
    child.stdout.on("data", (chunk) => {
      if (chunk.toString().includes("USABLE ")) firstScroll = performance.now() - launch
    })
    child.stderr.pipe(process.stderr, { end: false })
    child.on("error", done.reject)
    child.on("exit", () => done.reject(new Error("Exited before last page")))
    await done.promise
    assert(firstScroll > 0)
    console.log(
      JSON.stringify({
        build,
        n: Number(n),
        firstScroll,
        episodes: rows.reduce((a, r) => a + r.episodes.length, 0),
        elapsed: performance.now() - start,
        gaps
      })
    )
  } finally {
    if (child?.pid && child.exitCode === null && !child.signalCode) {
      const ended = once(child, "close")
      child.kill("SIGKILL")
      await ended
    }
    proxy.close()
    proxy.closeAllConnections()
    rmSync(dir, { recursive: true, force: true })
  }
}
for (const build of builds) await trial(build)
