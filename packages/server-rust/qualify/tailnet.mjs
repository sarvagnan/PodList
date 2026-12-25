// Synthetic server exclusively. State directory must be private and disposable.
import assert from "node:assert/strict"
import { readFileSync, writeFileSync, existsSync, mkdirSync, statSync } from "node:fs"
import { join } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { randomUUID, randomBytes } from "node:crypto"
import { lookup } from "node:dns/promises"
import https from "node:https"
import http from "node:http"
import { once } from "node:events"
const [cmd, base, dir, arg] = process.argv.slice(2)
const local = /^http:\/\/127\.0\.0\.1:\d+$/.test(base)
if (!local) assert.match(base, /^https:\/\/podlist-rust-test\.[a-z0-9-]+\.ts\.net$/)
else assert.ok(["local", "invite", "confirm"].includes(cmd))
process.umask(0o077)
mkdirSync(dir, { recursive: true })
assert.equal(statSync(dir).mode & 0o077, 0)
const file = (key) => join(dir, key)
const load = (key) => JSON.parse(readFileSync(file(key), "utf8"))
const save = (key, val) => writeFileSync(file(key), JSON.stringify(val), { flag: "wx" })
const access = "/api/access"
// Resolve once for the sustained test only. The original hostname remains in
// the URL, TLS server name, certificate check, Host and WebSocket Origin.
const host = new URL(base).hostname
const peer = cmd === "soak" ? await lookup(host, { family: 4 }) : null
const route = !peer
  ? {}
  : {
      family: 4,
      lookup: (name, opts, cb) => {
        assert.equal(name, host)
        if (opts.all) cb(null, [peer])
        else cb(null, peer.address, peer.family)
      }
    }
async function send(path, body, token, code = 200, extra = {}) {
  const headers = {
    "x-podlist-protocol-version": "13",
    "content-type": "application/json",
    ...extra
  }
  if (token === "owner") {
    headers.cookie = load("cookie")
    headers.origin = base
  } else if (token) headers.authorization = "Bearer " + token
  const req = (local ? http : https).request(base + path, {
    ...route,
    method: body ? "POST" : "GET",
    headers,
    signal: AbortSignal.timeout(15000)
  })
  const received = once(req, "response")
  req.end(JSON.stringify(body))
  const [reply] = await received
  const parts = []
  for await (const chunk of reply) parts.push(chunk)
  const res = new Response(parts.length ? Buffer.concat(parts) : null, {
    status: reply.statusCode,
    headers: reply.headers
  })
  assert.equal(res.status, code, path + " returned " + res.status)
  return res
}
async function api(...args) {
  return (await send(...args)).json()
}
const admin = (body) => api(access, body, local ? load("writer").token : "owner")
const invite = async () => (await admin({ action: "invite" })).link
const pair = async (name) => {
  const u = new URL(await invite())
  assert.equal(u.origin, base)
  const params = new URLSearchParams(u.hash.slice(1))
  const result = await api(access, {
    action: "pair",
    name,
    native: true,
    code: params.get("pair"),
    serverId: params.get("server")
  })
  assert.ok(result.id && result.token)
  return result
}
async function edit(token, change) {
  const deviceId = "check-" + randomUUID()
  await api(
    "/api/devices",
    { id: deviceId, name: "Temporary probe", kind: "desktop", registeredAt: 1 },
    token
  )
  const operations = [{ deviceId, sequence: 1, id: randomUUID(), recordedAt: Date.now(), change }]
  assert.equal((await api("/api/sync/push", { operations }, token)).accepted, 1)
}
async function list(token, name) {
  const playlistId = randomUUID()
  await edit(token, { _tag: "CreatePlaylist", playlistId, name, clearOnPlayed: false })
}
async function live(token) {
  const req = https.request(base + "/api/live?deviceId=qual", {
    ...route,
    headers: {
      connection: "Upgrade",
      upgrade: "websocket",
      "sec-websocket-version": "13",
      "sec-websocket-key": randomBytes(16).toString("base64"),
      origin: base,
      authorization: "Bearer " + token,
      "x-podlist-protocol-version": "13"
    },
    timeout: 10000
  })
  req.on("timeout", () => req.destroy(Error("WS timeout")))
  req.on("response", (res) => {
    res.resume()
    req.destroy(Error("WS " + res.statusCode))
  })
  const upgraded = once(req, "upgrade")
  req.end()
  const [, sock, head] = await upgraded
  sock.setTimeout(10000, () => sock.destroy(Error("frame timeout")))
  try {
    let packet = head
    while (packet.length < 2 || packet.length < 2 + (packet[1] & 127))
      packet = Buffer.concat([packet, (await once(sock, "data"))[0]])
    assert.equal(packet[0], 129)
    return JSON.parse(packet.subarray(2, 2 + (packet[1] & 127)).toString()).state
  } finally {
    sock.destroy()
  }
}
const health = await api("/api/health")
assert.equal(health.protocolVersion, 13)
assert.equal(health.release, "qual-rust")
if (cmd === "local") {
  assert.ok(local && !existsSync(file("writer")))
  const code = readFileSync(file("synthetic.db.access.setup"), "utf8").trim()
  const writer = await api(access, { action: "pair", name: "Local verifier", native: true, code })
  save("writer", writer)
  save("reader", await pair("Reader"))
  await list(writer.token, "Qualification seed")
  console.log("PASS synthetic loopback setup")
} else if (cmd === "claim") {
  assert.ok(!existsSync(file("cookie")))
  await send("/api/live/cursors", undefined, undefined, 401)
  const s = await api(access, { action: "status" }, null, 200, { origin: base })
  assert.equal(s.claimed, false)
  assert.equal(s.canClaim, true)
  await send(access, { action: "claim" }, null, 403, { origin: "https://invalid.example" })
  const res = await send(access, { action: "claim", name: "Test owner" }, null, 200, {
    origin: base
  })
  const cookie = res.headers.get("set-cookie")
  assert.ok(cookie?.startsWith("__Host-podlist=") && cookie.includes("Secure"))
  save("cookie", cookie.split(";")[0])
  console.log("PASS protected API, owner identity, cross-origin refusal, secure claim")
} else if (cmd === "seed") {
  const s = await admin({ action: "status" })
  assert.ok(s.device.admin)
  console.log("Sharing:", s.sharing)
  assert.deepEqual(s.sharing, { state: "Tailnet only", canChange: true })
  if (!existsSync(file("writer"))) save("writer", await pair("Writer"))
  if (!existsSync(file("reader"))) save("reader", await pair("Reader"))
  const { token } = load("writer")
  const catalogue = async () => api("/api/library/changes?since=0", undefined, token)
  if (!(await catalogue()).episodes.length)
    await api("/api/subscriptions", { feedUrl: "http://127.0.0.1:8099/rss.xml" }, token)
  assert.equal((await catalogue()).episodes.length, 2)
  await list(token, "Qualification seed")
  const revoked = await pair("Revoke me")
  await admin({ action: "revoke", id: revoked.id })
  await send("/api/live/cursors", undefined, revoked.token, 401)
  await assert.rejects(live(revoked.token), /WS 401/)
  console.log("PASS real Serve status, invites, subscription and revoked HTTP/WSS")
} else if (cmd === "invite") {
  assert.ok(!existsSync(file(arg)))
  writeFileSync(file(arg), await invite(), { flag: "wx" })
} else if (cmd === "soak") {
  const { token } = load("writer"),
    reader = load("reader").token
  const start = Date.now(),
    count = Number(arg)
  const path = "/api/library/changes?since=0"
  const ep = (await api(path, undefined, reader)).episodes[0]
  let cursor = await live(reader)
  for (let i = 0; i < count; i++) {
    const starred = !(await api("/api/sync/pull?since=0", undefined, reader)).snapshot
      .episodeStates[ep.id]?.starred
    await edit(token, { _tag: "SetStar", episodeId: ep.id, starred })
    const pull = await api("/api/sync/pull?since=0", undefined, reader)
    assert.equal(pull.snapshot.episodeStates[ep.id]?.starred ?? false, starred)
    const page = await send(path, undefined, reader)
    await page.arrayBuffer()
    const etag = page.headers.get("etag")
    assert.ok(etag)
    await send(path, undefined, reader, 304, { "if-none-match": etag })
    const audio = await send("/api/episodes/" + ep.id + "/audio", undefined, reader, 206, {
      range: "bytes=1-3"
    })
    assert.equal(await audio.text(), "bcd")
    const next = await live(reader)
    assert.ok(next > cursor)
    cursor = next
    if (i % 10 === 0 || i + 1 === count)
      console.log(
        "PASS cycles",
        i + 1,
        "seconds",
        Math.round((Date.now() - start) / 1000),
        "state",
        cursor
      )
    if (i + 1 < count) await delay(1000)
  }
} else if (cmd === "confirm") {
  const token = load("reader").token
  for (let i = 0; i < 100; i++) {
    const data = await api("/api/sync/pull?since=0", undefined, token)
    if (data.snapshot.playlists.some((x) => x.name === arg)) {
      if (arg === "GPUI qualification") await list(load("writer").token, "GPUI peer")
      console.log("PASS recorded edit from", arg)
      process.exit(0)
    }
    await delay(200)
  }
  throw Error("missing client edit")
} else if (cmd === "off") {
  await admin({ action: "sharing", enable: false })
} else throw Error("unknown mode")
