// Real-browser qualification of a production server entry point with the built web app
// (WASM core) in headless Chromium. Synthetic, disposable data only. Linux or macOS.
//
//   node packages/server-rust/tests/browser.mjs [--origin https://name] [--port N]
//     [--spki BASE64] [--switch]
//
// Without --origin the browser talks to http://127.0.0.1:PORT directly. With --origin
// a trusted HTTPS proxy, set up separately, must forward that origin to 127.0.0.1:PORT,
// preserving Host and adding X-Forwarded-Proto: https. --spki trusts the proxy's test
// certificate in Chromium only; --origin's name is mapped to 127.0.0.1 in Chromium.
// --switch also stops Rust, runs Node on the same library and access store with the
// same browser profile, then returns to Rust (both server directions).
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { once } from "node:events"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import { createServer as netServer } from "node:net"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { parseArgs } from "node:util"
import { createRequire } from "node:module"

const root = resolve(import.meta.dirname, "../../..")
const { chromium } = createRequire(join(root, "packages/web/package.json"))("playwright")
const { values } = parseArgs({
  options: {
    origin: { type: "string" },
    port: { type: "string" },
    spki: { type: "string" },
    switch: { type: "boolean", default: false }
  }
})
const dir = mkdtempSync(join(tmpdir(), "podlist-browser-"))
const db = join(dir, "library.db")
const webRoot = join(root, "packages/web/dist")
readFileSync(join(webRoot, "index.html"))

// Synthetic upstream: one feed with Range audio and chapters, and a directory stub.
const upstream = createServer((req, res) => {
  const send = (type, data, status = 200, headers = {}) => {
    res.writeHead(status, { "content-type": type, ...headers })
    res.end(data)
  }
  if (req.url.startsWith("/itunes"))
    return send(
      "application/json",
      JSON.stringify({ results: [{ feedUrl, collectionName: "Fixture", artistName: "Ada" }] })
    )
  if (req.url === "/chapters")
    return send(
      "application/json",
      JSON.stringify({ chapters: [{ startTime: 0, title: "Start" }] })
    )
  if (req.url === "/audio") {
    if (req.headers.range === "bytes=1-3")
      return send("audio/mpeg", "bcd", 206, {
        "content-range": "bytes 1-3/6",
        "accept-ranges": "bytes"
      })
    return send("audio/mpeg", "abcdef", 200, { "accept-ranges": "bytes" })
  }
  if (req.url !== "/rss") return send("text/plain", "no", 404)
  send(
    "application/rss+xml",
    `<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel>
 <title>Fixture</title><link>${up}/site</link><description>A podcast</description>
 <item><guid>g1</guid><title>Qualification episode</title><description>Notes</description>
 <pubDate>Fri, 01 May 2026 12:00:00 GMT</pubDate><itunes:duration>123</itunes:duration>
 <enclosure url="${up}/audio" type="audio/mpeg" length="6"/><podcast:chapters url="${up}/chapters" type="application/json+chapters"/></item>
 </channel></rss>`
  )
}).listen(0, "127.0.0.1")
await once(upstream, "listening")
const up = "http://127.0.0.1:" + upstream.address().port
const feedUrl = up + "/rss"

async function freePort() {
  const s = netServer().listen(0, "127.0.0.1")
  await once(s, "listening")
  const p = s.address().port
  await new Promise((r) => s.close(r))
  return p
}
const port = values.port ? Number(values.port) : await freePort()
const direct = "http://127.0.0.1:" + port
const origin = values.origin ?? direct
let server
async function start(kind) {
  server = spawn(
    kind === "node"
      ? process.execPath
      : join(root, "packages/server-rust/target/release/podlist-server"),
    kind === "node" ? [join(root, "packages/server/src/main.ts")] : [],
    {
      env: {
        PATH: process.env.PATH,
        HOME: process.env.HOME,
        HOST: "127.0.0.1",
        PORT: String(port),
        DATABASE_PATH: db,
        WEB_ROOT: webRoot,
        PODLIST_LOG: "quiet",
        ITUNES_SEARCH_URL: up + "/itunes",
        ...(values.origin ? { PODLIST_ORIGIN: values.origin } : {})
      },
      stdio: ["ignore", "ignore", "inherit"]
    }
  )
  for (let n = 0; n < 400; n++) {
    if (server.exitCode !== null) throw Error(kind + " failed to start")
    if (
      await fetch(direct + "/api/health").then(
        (r) => r.ok,
        () => false
      )
    )
      return
    await delay(25)
  }
  throw Error(kind + " did not become healthy")
}
async function stop() {
  if (server?.exitCode === null) {
    const exit = once(server, "exit")
    server.kill("SIGTERM")
    await exit
  }
}

const passed = []
const pass = (label) => {
  passed.push(label)
  console.log("PASS " + label)
}
let browser
try {
  await start("rust")
  browser = await chromium.launch({
    args: [
      ...(values.origin
        ? [`--host-resolver-rules=MAP ${new URL(values.origin).hostname} 127.0.0.1`]
        : []),
      ...(values.spki ? [`--ignore-certificate-errors-spki-list=${values.spki}`] : [])
    ]
  })
  // Wide enough for the inline row actions (the Star toggle).
  const ownerContext = await browser.newContext({ viewport: { width: 1600, height: 900 } })
  const owner = await ownerContext.newPage()
  const wasm = []
  owner.on("response", (r) => {
    if (/\.wasm(\?|$)/.test(r.url()))
      wasm.push([new URL(r.url()).pathname, r.status(), r.headers()["content-type"]])
  })
  // Browser fetches from inside the app: real cookies, Origin and Fetch Metadata.
  const call = (page, path, init = {}) =>
    page.evaluate(
      async ([path, init]) => {
        const r = await fetch(path, {
          ...init,
          headers: {
            "x-podlist-protocol-version": "13",
            "content-type": "application/json",
            ...init.headers
          }
        })
        const text = await r.text()
        return { status: r.status, text, headers: Object.fromEntries(r.headers) }
      },
      [path, init]
    )
  // The app's pushes leave from a worker, so wait for their effect on the server.
  const starredOnServer = async (page, value) => {
    for (let n = 0; n < 150; n++) {
      const r = await call(page, "/api/sync/pull?since=0")
      if (
        r.status === 200 &&
        (JSON.parse(r.text).snapshot.episodeStates[episode.id]?.starred ?? false) === value
      )
        return
      await delay(200)
    }
    await page.screenshot({ path: join(tmpdir(), "podlist-browser-failure.png") })
    throw Error("star state " + value + " did not reach the server")
  }
  await owner.goto(origin)
  assert.equal(owner.url(), origin + "/devices")
  await owner.fill("#code", readFileSync(db + ".access.setup", "utf8").trim())
  await owner.fill("#name", "Qualification administrator")
  await owner.click("#submit")
  await owner.waitForURL(origin + "/")
  await owner.getByRole("main").waitFor()
  const cookies = await ownerContext.cookies()
  assert.ok(
    cookies.some(
      (c) => c.name === (values.origin ? "__Host-podlist" : "podlist-local") && c.httpOnly
    )
  )
  pass("setup-code pairing in the browser, HttpOnly session cookie")

  await owner.waitForFunction(() =>
    performance.getEntriesByType("resource").some((e) => /core-.*\.wasm/.test(e.name))
  )
  await delay(500)
  assert.ok(
    wasm.some(([p, s, t]) => /core-.*\.wasm$/.test(p) && s === 200 && t === "application/wasm"),
    JSON.stringify(wasm)
  )
  pass(
    "web app shell loaded its WASM core from the server (" + wasm.map((w) => w[0]).join(", ") + ")"
  )

  const health = await call(owner, "/api/health")
  assert.equal(JSON.parse(health.text).protocolVersion, 13)
  const found = await call(owner, "/api/directory/search?q=fixture")
  assert.equal(JSON.parse(found.text)[0].feedUrl, feedUrl)
  const sub = await call(owner, "/api/subscriptions", {
    method: "POST",
    body: JSON.stringify({ feedUrl })
  })
  assert.equal(sub.status, 200, sub.text)
  pass("directory search and subscribe from the browser origin")

  await owner.goto(origin + "/search?q=" + encodeURIComponent("Qualification episode"))
  const row = owner
    .getByRole("row")
    .filter({ has: owner.getByRole("link", { name: "Qualification episode", exact: true }) })
  await row.waitFor({ timeout: 30000 })
  const catalogue = JSON.parse((await call(owner, "/api/library/changes?since=0")).text)
  const episode = catalogue.episodes.find((e) => e.title === "Qualification episode")
  if (process.env.QUAL_DEBUG) console.log(await row.ariaSnapshot())
  await row.getByRole("button", { name: "Star", exact: true }).click()
  await starredOnServer(owner, true)
  pass("web app UI shows the synced episode and pushes a star edit")

  const etag = (await call(owner, "/api/library/changes?since=0")).headers.etag
  assert.ok(etag)
  assert.equal(
    (await call(owner, "/api/library/changes?since=0", { headers: { "if-none-match": etag } }))
      .status,
    304
  )
  const range = await call(owner, `/api/episodes/${episode.id}/audio`, {
    headers: { range: "bytes=1-3" }
  })
  assert.equal(range.status, 206)
  assert.equal(range.text, "bcd")
  pass("conditional GET 304 and audio Range 206 through the browser")

  // A second browser device: invitation, live socket, revocation.
  await owner.goto(origin + "/settings")
  await owner.getByRole("tab", { name: "Server" }).click()
  await owner.getByText("Manage devices and server access").click()
  await owner.click("#invite button")
  await owner.waitForSelector("#share")
  const link = await owner.inputValue("#link")
  assert.ok(link.startsWith(origin + "/"), link)
  const guestContext = await browser.newContext({ viewport: { width: 375, height: 812 } })
  const guest = await guestContext.newPage()
  await guest.goto(link)
  await guest.waitForSelector("#entry")
  await guest.fill("#name", "Qualification phone")
  await guest.click("#submit")
  await guest.waitForURL(origin + "/")
  assert.equal((await call(guest, "/api/sync/pull?since=0")).status, 200)
  pass("invitation link pairs a second browser")

  const ws = origin.replace(/^http/, "ws") + "/api/live?deviceId=qualification-phone"
  await guest.evaluate((url) => {
    window.__live = { messages: [], closed: null }
    const socket = new WebSocket(url)
    socket.onmessage = (m) => window.__live.messages.push(JSON.parse(m.data))
    socket.onclose = (e) => (window.__live.closed = e.code)
    window.__socket = socket
  }, ws)
  await guest.waitForFunction(() => window.__live.messages.length >= 1)
  const before = await guest.evaluate(() => window.__live.messages.at(-1).state)
  await owner.goto(origin + "/search?q=" + encodeURIComponent("Qualification episode"))
  await row.getByRole("button", { name: "Star", exact: true }).click()
  await starredOnServer(owner, false)
  await guest.waitForFunction((s) => window.__live.messages.some((m) => m.state > s), before, {
    timeout: 15000
  })
  pass("browser WebSocket over " + new URL(ws).protocol + " receives a peer edit announcement")

  await owner.goto(origin + "/devices")
  owner.on("dialog", (d) => d.accept())
  await owner
    .locator("#devices .row")
    .filter({ hasText: "Qualification phone" })
    .getByText("Revoke")
    .click()
  await owner.getByText("Qualification phone").waitFor({ state: "detached" })
  await guest.waitForFunction(() => window.__live.closed !== null, null, { timeout: 15000 })
  assert.equal((await call(guest, "/api/sync/pull?since=0")).status, 401)
  const reopen = await guest.evaluate(
    (url) =>
      new Promise((done) => {
        const s = new WebSocket(url)
        s.onopen = () => done("open")
        s.onerror = () => done("refused")
      }),
    ws
  )
  assert.equal(reopen, "refused")
  await guest.goto(link)
  await guest.waitForSelector("#entry")
  await guest.click("#submit")
  await guest.waitForSelector("#error")
  assert.equal((await call(guest, "/api/sync/pull?since=0")).status, 401)
  pass("revocation closes the live socket, rejects HTTP and WebSocket, invitation replay fails")

  if (values.switch) {
    for (const kind of ["node", "rust"]) {
      await stop()
      await start(kind)
      await owner.goto(origin + "/search?q=" + encodeURIComponent("Qualification episode"))
      await row.waitFor({ timeout: 30000 })
      const state = JSON.parse((await call(owner, "/api/sync/pull?since=0")).text)
      assert.equal(state.snapshot.episodeStates[episode.id]?.starred ?? false, false)
      assert.equal((await call(guest, "/api/sync/pull?since=0")).status, 401)
      await row.getByRole("button", { name: "Star", exact: true }).click()
      await starredOnServer(owner, true)
      await row.getByRole("button", { name: "Star", exact: true }).click()
      await starredOnServer(owner, false)
      pass(`switch to ${kind}: same browser session, library and revocation; edits round-trip`)
    }
  }
  console.log(JSON.stringify({ origin, server: "rust", passed: passed.length }))
} finally {
  await browser?.close()
  await stop()
  upstream.close()
  rmSync(dir, { recursive: true, force: true })
}
