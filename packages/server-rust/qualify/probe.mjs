// Minimal native-style protocol 12 client for service rehearsals. Synthetic data only.
// Bearer credentials, no Origin on HTTP, exact Origin on the WebSocket upgrade.
//   node probe.mjs pair BASE SETUP_OR_LINK NAME        -> {"token","id"}
//   node probe.mjs invite BASE TOKEN                   -> {"link"}
//   node probe.mjs revoke BASE TOKEN DEVICE_ID
//   node probe.mjs subscribe BASE TOKEN FEED_URL
//   node probe.mjs star BASE TOKEN DEVICE STARRED SEQUENCE [TITLE]
//   node probe.mjs check BASE TOKEN EXPECT_STARRED [TITLE]   -> health, state, catalogue,
//                                                          conditional GET, Range, WebSocket
//   node probe.mjs denied BASE TOKEN                   -> HTTP 401 and refused WebSocket
// Use NODE_EXTRA_CA_CERTS for a private HTTPS proxy.
import assert from "node:assert/strict"
import { readFileSync, existsSync } from "node:fs"
import http from "node:http"
import https from "node:https"
import { randomBytes } from "node:crypto"

const [command, base, arg, ...rest] = process.argv.slice(2)
const title = (i) => rest[i] ?? "Qualification episode"
async function call(path, { token, body, headers = {}, method } = {}) {
  const r = await fetch(base + path, {
    method: method ?? (body === undefined ? "GET" : "POST"),
    headers: {
      "content-type": "application/json",
      "x-podlist-protocol-version": "13",
      ...(token ? { authorization: "Bearer " + token } : {}),
      ...headers
    },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: AbortSignal.timeout(30000)
  })
  return { status: r.status, headers: r.headers, text: await r.text() }
}
const json = async (path, opts, status = 200) => {
  const r = await call(path, opts)
  assert.equal(r.status, status, path + " " + r.text)
  return JSON.parse(r.text)
}
// Raw upgrade so the client can send bearer and Origin like the native clients.
function socket(token) {
  const url = new URL(base + "/api/live?deviceId=probe")
  const lib = url.protocol === "https:" ? https : http
  return new Promise((done) => {
    const req = lib.request(url, {
      headers: {
        connection: "Upgrade",
        upgrade: "websocket",
        "sec-websocket-version": "13",
        "sec-websocket-key": randomBytes(16).toString("base64"),
        origin: url.origin,
        authorization: "Bearer " + token,
        "x-podlist-protocol-version": "13"
      },
      timeout: 10000
    })
    req.on("upgrade", (res, sock) => {
      sock.once("data", (frame) => {
        sock.destroy()
        done({
          status: 101,
          message: JSON.parse(frame.subarray(2, 2 + (frame[1] & 127)).toString())
        })
      })
    })
    req.on("response", (res) => {
      res.resume()
      done({ status: res.statusCode })
    })
    req.on("error", (e) => done({ status: 0, error: e.message }))
    req.end()
  })
}
async function episode(token, name) {
  let since = 0
  for (;;) {
    const page = await json("/api/library/changes?since=" + since, { token })
    const found = page.episodes.find((e) => e.title === name)
    if (found) return found
    if (!page.more) throw Error("episode not found: " + name)
    since = page.cursor
  }
}

switch (command) {
  case "pair": {
    const code = existsSync(arg) ? readFileSync(arg, "utf8").trim() : arg
    const link = code.startsWith("http") ? new URL(code) : null
    const body = { action: "pair", native: true, name: rest[0] ?? "Probe" }
    if (link) {
      const params = new URLSearchParams(link.hash.slice(1) || link.search.slice(1))
      body.code = params.get("pair")
      body.serverId = params.get("server")
    } else body.code = code
    const r = await json("/api/access", { body })
    assert.ok(r.token)
    console.log(JSON.stringify({ token: r.token, id: r.id }))
    break
  }
  case "invite": {
    const r = await json("/api/access", { token: arg, body: { action: "invite" } })
    console.log(JSON.stringify({ link: r.link }))
    break
  }
  case "revoke":
    await json("/api/access", { token: arg, body: { action: "revoke", id: rest[0] } })
    console.log("revoked " + rest[0])
    break
  case "subscribe":
    await json("/api/subscriptions", { token: arg, body: { feedUrl: rest[0] } })
    await episode(arg, "Qualification episode")
    console.log("subscribed")
    break
  case "star": {
    const [device, starred, sequence] = rest
    await json("/api/devices", {
      token: arg,
      body: { id: device, name: device, kind: "desktop", registeredAt: 1 }
    })
    const e = await episode(arg, title(3))
    const op = {
      deviceId: device,
      sequence: Number(sequence),
      recordedAt: Date.now(),
      id: `${device}-${sequence}`,
      change: { _tag: "SetStar", episodeId: e.id, starred: starred === "true" }
    }
    const ack = await json("/api/sync/push", { token: arg, body: { operations: [op] } })
    assert.equal(ack.accepted, 1)
    console.log("acknowledged " + op.id)
    break
  }
  case "check": {
    const health = await json("/api/health")
    assert.equal(health.protocolVersion, 13)
    const e = await episode(arg, title(1))
    const pull = await json("/api/sync/pull?since=0", { token: arg })
    assert.equal(pull.snapshot.episodeStates[e.id]?.starred ?? false, rest[0] === "true")
    const first = await call("/api/library/changes?since=0", { token: arg })
    const etag = first.headers.get("etag")
    assert.ok(etag)
    const again = await call("/api/library/changes?since=0", {
      token: arg,
      headers: { "if-none-match": etag }
    })
    assert.equal(again.status, 304)
    const range = await call(`/api/episodes/${e.id}/audio`, {
      token: arg,
      headers: { range: "bytes=1-3" }
    })
    assert.equal(range.status, 206)
    assert.equal(range.text, "bcd")
    const live = await socket(arg)
    assert.equal(live.status, 101, JSON.stringify(live))
    assert.ok(live.message.state >= 1)
    console.log(
      JSON.stringify({ release: health.release ?? null, state: live.message.state, ok: true })
    )
    break
  }
  case "denied": {
    assert.equal((await call("/api/sync/pull?since=0", { token: arg })).status, 401)
    const live = await socket(arg)
    assert.notEqual(live.status, 101)
    console.log("denied " + live.status)
    break
  }
  default:
    throw Error("unknown command " + command)
}
