// Synthetic only. Production entry points on private ephemeral ports, no inherited config.
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import {
  mkdtempSync,
  readFileSync,
  readdirSync,
  mkdirSync,
  writeFileSync,
  rmSync,
  copyFileSync
} from "node:fs"
import { once } from "node:events"
import { join, resolve } from "node:path"
import { tmpdir } from "node:os"
import { createServer, request } from "node:http"
import { DatabaseSync } from "node:sqlite"
import { setTimeout as wait } from "node:timers/promises"
import { gzipSync } from "node:zlib"
import { randomBytes } from "node:crypto"
import { freePort, rust, spawnServer, waitForHealth } from "./server.mjs"

const root = resolve(import.meta.dirname, "../../..")
const dir = mkdtempSync(join(tmpdir(), "podlist-compat-"))
const db = join(dir, "library.db")
const web = join(dir, "web")
mkdirSync(web)
writeFileSync(join(web, "index.html"), "private web shell")
let feedVersion = 1
let rssRequests = 0,
  directoryRequests = 0
const upstream = createServer((req, res) => {
  const send = (type, data, status = 200, headers = {}) => {
    res.writeHead(status, { "content-type": type, ...headers })
    res.end(data)
  }
  if (req.url.startsWith("/itunes")) {
    directoryRequests++
    return send(
      "application/json",
      JSON.stringify({ results: [{ feedUrl, collectionName: "Fixture", artistName: "Ada" }] })
    )
  }
  if (req.url === "/art")
    return send(
      "image/png",
      Buffer.from(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
        "base64"
      )
    )
  if (req.url === "/chapters")
    return send(
      "application/json",
      JSON.stringify({ chapters: [{ startTime: 0, title: "Start" }] })
    )
  if (req.url === "/audio") {
    if (req.headers.range === "bytes=1-3")
      return send("audio/mpeg", "bcd", 206, { "content-range": "bytes 1-3/6" })
    return send("audio/mpeg", "abcdef")
  }
  if (req.url === "/redirect") return send("text/plain", "", 301, { location: "/rss" })
  if (req.url !== "/rss") return send("text/plain", "no", 404)
  rssRequests++
  const tag = '"v' + feedVersion + '"'
  if (req.headers["if-none-match"] === tag) return send("text/plain", "", 304)
  send(
    "application/rss+xml",
    `<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel>
 <title>Fixture</title><link>${origin}/site</link><description>A podcast</description><itunes:image href="${origin}/art"/>
 <item><guid>g${feedVersion}</guid><title>First</title><description>Notes</description>
 <pubDate>Fri, 01 May 2026 12:00:00 GMT</pubDate><itunes:duration>123</itunes:duration>
 <enclosure url="${origin}/audio" type="audio/mpeg" length="6"/><podcast:chapters url="${origin}/chapters" type="application/json+chapters"/></item>
 </channel></rss>`,
    200,
    { etag: tag }
  )
}).listen(0, "127.0.0.1")
await once(upstream, "listening")
const origin = "http://127.0.0.1:" + upstream.address().port
const feedUrl = origin + "/redirect"
async function serve(kind, file, fn, extra = {}) {
  const port = await freePort()
  const base = "http://127.0.0.1:" + port
  const child = spawnServer({
    node: kind === "node",
    port,
    db: file,
    env: { PATH: process.env.PATH, WEB_ROOT: web, ITUNES_SEARCH_URL: origin + "/itunes", ...extra }
  })
  const exit = once(child, "exit")
  const raw = (path, body, token, headers = {}, method = body === undefined ? "GET" : "POST") =>
    fetch(base + path, {
      method,
      headers: {
        "content-type": "application/json",
        "x-podlist-protocol-version": "14",
        ...(token ? { authorization: "Bearer " + token } : {}),
        ...headers
      },
      body: Buffer.isBuffer(body) ? body : JSON.stringify(body),
      signal: AbortSignal.timeout(10000),
      redirect: "manual"
    })
  const call = async (path, body, token, status = 200, headers = {}, method) => {
    const r = await raw("/api" + path, body, token, headers, method)
    const data = await r.text()
    assert.equal(r.status, status, kind + " " + path + " " + r.status + " " + data.slice(0, 280))
    return data ? JSON.parse(data) : null
  }
  try {
    await waitForHealth(child, port, { timeout: 9000, interval: 30 })
    await fn({ base, raw, call, child })
  } finally {
    if (child.exitCode === null) child.kill()
    await exit
  }
}
function socket(base, token) {
  return new Promise((resolve, reject) => {
    const r = request(base + "/api/live?state=999999&deviceId=fixture", {
      headers: {
        origin: base,
        authorization: "Bearer " + token,
        connection: "Upgrade",
        upgrade: "websocket",
        "sec-websocket-version": "13",
        "sec-websocket-key": randomBytes(16).toString("base64")
      }
    })
    r.on("upgrade", (_, s, head) => {
      if (head.length) s.unshift(head)
      s.setTimeout(5000, () => s.destroy(Error("timeout")))
      resolve(s)
    })
    r.on("response", (r) => reject(Error("upgrade " + r.statusCode)))
    r.on("error", reject)
    r.end()
  })
}
const vectors = join(root, "packages/domain/protocol/vectors")
const operations = readdirSync(vectors)
  .filter((f) => f.endsWith(".json"))
  .sort()
  .flatMap((f) => JSON.parse(readFileSync(join(vectors, f))).operations)
const tags = new Set(operations.map((o) => o.change._tag))
assert.equal(tags.size, 28)
const op = (id, change) => ({
  id,
  change,
  recordedAt: 1800000000000,
  deviceId: "fixture",
  sequence: 1
})
const pull = "/sync/pull?since=0"
const push = "/sync/push"
const access = "/access"
const v = (n) => ({ "x-podlist-protocol-version": String(n) })

// Upgrade a full v13 History, then switch implementations on the same database.
// Each restart must read both the Playlist and its Played facts from disk.
async function rewindAcrossUpgrade(file, token) {
  const playlistId = "default"
  const ids = Array.from({ length: 502 }, (_, i) => "ep_rewind_" + i)
  const start = 1800000000000
  const to = start + ids.length + 1
  let sequence = 0
  const edit = (change) => {
    sequence++
    return { ...op("rewind-" + sequence, change), sequence, recordedAt: start + sequence }
  }
  const old = [
    ...ids.map((episodeId) => edit({ _tag: "AddEntry", playlistId, episodeId, placement: "last" })),
    edit({ _tag: "ReportPosition", playlistId, episodeId: ids[0], position: 42, listenedAt: to }),
    ...ids.slice(0, 500).map((episodeId) =>
      edit({
        _tag: "MarkPlayed",
        episodeId,
        source: { _tag: "Playback", playlistId }
      })
    )
  ]
  const finishes = ids
    .slice(500)
    .map((episodeId) => edit({ _tag: "FinishEntry", playlistId, episodeId }))
  let cursor
  await serve("node", file, async ({ call }) => {
    await call(push, { operations: old }, token, 200, v(13))
    const before = await call(pull, undefined, token, 200, v(13))
    assert.equal(before.snapshot.playlists[0].history.length, 500)
    cursor = before.cursor
    await call(push, { operations: [finishes[0]] }, token)
  })
  async function checkReaders(call) {
    const delta = "/sync/pull?since=" + cursor
    for (const path of [pull, delta]) {
      assert.deepEqual(await call(path, undefined, token, 426, v(13)), {
        _tag: "UpdateRequired",
        minimumProtocolVersion: 14,
        unsupportedOperations: ["FinishEntry"]
      })
    }
    assert.deepEqual((await call(delta, undefined, token)).operations, finishes)
  }
  await serve("rust", file, async ({ call }) => {
    await call(push, { operations: [finishes[1]] }, token)
    await checkReaders(call)
  })
  await serve("node", file, async ({ call }) => {
    await checkReaders(call)
    const { snapshot } = await call(pull, undefined, token)
    assert.equal(snapshot.playlists[0].history.length, 502)
    for (const id of ids)
      assert.equal(snapshot.episodeStates[id].played.source.playlistId, playlistId)
    await call(push, { operations: [edit({ _tag: "Rewind", playlistId, to })] }, token)
  })
  await serve("rust", file, async ({ call }) => {
    const { snapshot } = await call(pull, undefined, token)
    const playlist = snapshot.playlists[0]
    assert.deepEqual(
      playlist.entries.map((e) => e.episodeId),
      ids
    )
    assert.equal(playlist.entries[0].position, 42)
    assert.equal(playlist.history.length, 0)
    for (const id of ids) assert.equal(snapshot.episodeStates[id], undefined)
  })
}

let admin, other, backup, saved, subscription, episode
try {
  await serve("node", db, async ({ call }) => {
    admin = await call(access, {
      action: "pair",
      name: "Node administrator",
      native: true,
      code: readFileSync(db + ".access.setup", "utf8")
    })
    const invite = await call(access, { action: "invite" }, admin.token)
    other = await call(access, { action: "pair", code: invite.code, native: true })
    subscription = await call("/subscriptions", { feedUrl }, admin.token)
    episode = (await call("/library/changes?since=0", undefined, admin.token)).episodes[0]
    await call(
      push,
      { operations: [op("pre", { _tag: "SetStar", episodeId: episode.id, starred: true })] },
      admin.token
    )
    saved = await call(pull, undefined, admin.token)
  })
  const clone = join(dir, "comparison.db")
  for (const suffix of ["", ".access"]) copyFileSync(db + suffix, clone + suffix)
  const rewind = join(dir, "rewind.db")
  for (const suffix of ["", ".access"]) copyFileSync(db + suffix, rewind + suffix)
  await rewindAcrossUpgrade(rewind, admin.token)
  async function exercise(kind, file) {
    const result = []
    await serve(kind, file, async ({ call, raw, base }) => {
      const api = async (path, body, status, headers) => {
        const data = await call(path, body, admin.token, status, headers)
        result.push(data)
        return data
      }
      assert.deepEqual(await api(pull), saved)
      const amounts = [{ day: "today", subscriptionId: subscription.id, seconds: 5 }]
      for (const change of [
        { _tag: "RecordListening", amounts },
        {
          _tag: "ReportPosition",
          playlistId: "default",
          episodeId: episode.id,
          position: 5,
          listenedAt: 5000,
          listening: amounts
        }
      ]) {
        await api(push, { operations: [op("bad-day", change)] }, 400)
      }
      assert.deepEqual((await api("/sync/pull?since=" + saved.cursor)).operations, [])
      assert.deepEqual(await api(pull), saved)
      await api("/devices", { id: "tablet", kind: "pwa", name: "Tablet", registeredAt: 5 })
      await api(push, { operations: [op("test", { _tag: "SetTrashDays", days: 0 })] }, 400)
      await api(
        push,
        {
          operations: [op("new", { _tag: "SetTrashDays", days: 10 }), op("bad", { _tag: "Future" })]
        },
        422
      )
      await api(
        push,
        { operations: [op("bad", { _tag: "SetFeedRefreshInterval", minutes: 2 })] },
        400
      )
      await api(
        push,
        {
          operations: [
            op("bad", {
              _tag: "SetPlaybackSettings",
              settings: { speed: 9, skipIntro: 0, skipOutro: 0, volumeBoost: true }
            })
          ]
        },
        400
      )
      await api(push, { operations })
      await api(push, { operations })
      await api(push, {
        operations: [
          op("override", {
            _tag: "SetSubscriptionOverrides",
            subscriptionId: subscription.id,
            playbackSettings: { speed: 1.5 },
            playedThreshold: 12
          }),
          op("bulk", { _tag: "MarkSubscriptionPlayed", subscriptionId: subscription.id }),
          op("unplay", { _tag: "MarkUnplayed", episodeId: episode.id }),
          op("bulk2", { _tag: "MarkSubscriptionPlayed", subscriptionId: subscription.id }),
          op("view", {
            _tag: "SaveView",
            view: { id: "all", name: "All", filter: {}, limit: null, sort: "publishedDesc" }
          })
        ]
      })
      await api(pull)
      await api("/sync/pull?since=1")
      for (const n of [3, 4, 7, 8, 11, 12, 13]) await api(pull, undefined, 426, v(n))
      for (const n of [4, 6, 7, 9, 11, 12, 13, 14]) {
        await api("/subscriptions", undefined, 200, v(n))
        await api("/library/changes?since=0", undefined, 200, v(n))
        await api("/reads/episodes", { ids: [episode.id, "missing"] }, 200, v(n))
        await api("/reads/views/all", undefined, 200, v(n))
      }
      for (const route of [
        "views/counts",
        "subscriptions",
        "subscriptions/" + subscription.id,
        "stats/episodes",
        "stats/podcasts",
        "episodes/" + episode.id
      ])
        await api("/reads/" + route)
      for (const route of ["views/no", "subscriptions/no", "episodes/no"])
        await api("/reads/" + route, undefined, 404)
      await api("/episodes/missing/chapters", undefined, 404)
      await api("/subscriptions/missing/refresh", {}, 404)
      await api("/subscriptions/" + subscription.id + "/refresh", {})
      await api("/library/refresh", {}, 200, v(4))
      await api("/library/refresh", {}, 200, v(8))
      await api("/subscriptions/" + subscription.id + "/refresh?force=true", {}, 200, v(7))
      await api("/subscriptions/" + subscription.id + "/refresh?force=true", {}, 200, v(9))
      const requests = directoryRequests
      await api("/directory/search?q=Fixture")
      await api("/directory/search?q=fixture")
      assert.equal(directoryRequests, requests + 1)
      await api("/directory/search?q=" + encodeURIComponent(origin + "/rss"))
      for (const [originHeader, suffix, expected] of [
        ["https://bad.example", "", 403],
        [base, "?state=-1", 400],
        [base, "", 426]
      ]) {
        const live = await raw("/api/live" + suffix, undefined, admin.token, {
          origin: originHeader
        })
        assert.equal(live.status, expected)
      }
      await api("/podcasts/read", { feedUrl })
      await api("/podcasts/episodes", { feedUrl, guid: "g1" })
      await api("/subscriptions/import", {
        opml: '<opml><body><outline xmlUrl="' + feedUrl + '"/></body></opml>'
      })
      const missing = {
        feedUrl: origin + "/missing",
        guid: "other",
        title: "Other",
        description: "",
        published: 0,
        duration: null,
        audioUrl: origin + "/audio",
        artwork: null,
        chapters: [],
        audioUpdatedAt: null
      }
      await api("/subscriptions/bring-over", { subscriptions: [], episodes: [missing] }, 400)
      const r = await raw(
        "/api/reads/search",
        gzipSync(JSON.stringify({ q: "x".repeat(70000) })),
        admin.token,
        { "content-encoding": "gzip" }
      )
      assert.equal(r.status, 413)
      const writer = new DatabaseSync(file)
      const external = {
        id: "external",
        name: "External",
        isDefault: false,
        clearOnPlayed: true,
        entries: [],
        cursor: null,
        history: [],
        timeline: []
      }
      writer
        .prepare("INSERT INTO playlist(id,ordinal,doc) VALUES(?,?,?)")
        .run("external", 999, JSON.stringify(external))
      writer.close()
      assert.deepEqual((await api(pull)).snapshot.playlists.at(-1), external)
    })
    return result
  }
  const expected = await exercise("node", clone)
  const actual = await exercise("rust", db)
  for (const [i, value] of actual.entries()) assert.deepEqual(value, expected[i], "response " + i)
  console.log("Matched", actual.length, "responses and all", tags.size, "operation tags")
  await serve("rust", db, async ({ base, call, raw, child }) => {
    const token = admin.token
    for (const path of [
      "/api/live",
      "/api/live/cursors",
      "/api/sync/pull?since=0",
      "/api/artwork",
      "/api/episodes/no/audio",
      "/api/openapi.json",
      "/"
    ])
      assert.equal((await raw(path)).status, 401)
    assert.equal(await (await raw("/library", undefined, token)).text(), "private web shell")
    await call(access, { action: "claim" }, undefined, 403, {
      origin: base,
      "tailscale-user-login": "bad"
    })
    await call(access, { action: "invite" }, other.token, 403)
    await call(access, { action: "logout" }, token, 409)
    const panel = await call(access, { action: "panel" }, token)
    await call(pull, undefined, panel.ticket, 401)
    const { code } = await call(access, { action: "invite" }, token)
    const browser = await raw("/api/access", { action: "pair", code }, undefined, { origin: base })
    const cookie = browser.headers.get("set-cookie").split(";")[0]
    await call(access, { action: "pair", native: true, code }, undefined, 403)
    await call(push, { operations: [] }, undefined, 403, { cookie })
    await call(push, { operations: [] }, undefined, 403, {
      cookie,
      origin: "https://wrong.example"
    })
    await call(push, { operations: [] }, undefined, 200, { cookie, origin: base })
    const ws = await socket(base, other.token)
    const notice = async () => JSON.parse((await once(ws, "data"))[0].subarray(2))
    assert.equal((await notice()).reset, true)
    const change = notice()
    const w = await call(
      push,
      { operations: [op("live", { _tag: "SetTrashDays", days: 17 })] },
      token
    )
    assert.equal((await change).state, w.cursor)
    const closed = once(ws, "close")
    await call(access, { action: "revoke", id: other.id }, token)
    await closed
    await call(pull, undefined, other.token, 401)
    const first = await raw("/api" + pull, undefined, token, { "accept-encoding": "gzip" })
    assert.equal(first.headers.get("content-encoding"), "gzip")
    assert.equal(
      (await raw("/api" + pull, undefined, token, { "if-none-match": first.headers.get("etag") }))
        .status,
      304
    )
    const media = "/api/episodes/" + episode.id
    const audio = await raw(media + "/audio", undefined, token, { range: "bytes=1-3" })
    assert.equal(audio.status, 206)
    assert.equal(await audio.text(), "bcd")
    assert.equal(audio.headers.get("content-range"), "bytes 1-3/6")
    assert.equal((await raw(media + "/audio", undefined, token, {}, "HEAD")).status, 200)
    const chapters = await call("/episodes/" + episode.id + "/chapters", undefined, token)
    assert.equal(chapters[0].title, "Start")
    const art = await raw(
      "/api/artwork?size=64&url=" + encodeURIComponent(origin + "/art"),
      undefined,
      token
    )
    assert.equal(art.status, 200)
    assert.equal(Buffer.from(await art.arrayBuffer()).toString("ascii", 8, 12), "WEBP")
    assert.equal(
      (await raw("/api/artwork?url=" + encodeURIComponent(origin + "/other"), undefined, token))
        .status,
      404
    )
    const avif = await raw(
      "/api/artwork?size=64&url=" + encodeURIComponent(origin + "/art"),
      undefined,
      token,
      { accept: "image/avif" }
    )
    assert.equal(avif.headers.get("content-type"), "image/avif")
    assert.equal(Buffer.from(await avif.arrayBuffer()).toString("ascii", 4, 12), "ftypavif")
    const refresh = "/subscriptions/" + subscription.id + "/refresh?force=true"
    assert.equal((await call(refresh, {}, token))._tag, "NotModified")
    feedVersion++
    assert.deepEqual(await call(refresh, {}, token), { _tag: "Updated", changed: 1, added: 0 })
    assert.equal(
      (await call("/podcasts/episodes", { feedUrl, guid: "g2" }, token)).episodeId,
      episode.id
    )
    const another = { ...subscription, feedUrl: origin + "/second", unsubscribedAt: 123 }
    await call(
      "/subscriptions/bring-over",
      { subscriptions: [another], episodes: [{ ...episode, feedUrl: another.feedUrl }] },
      token,
      204
    )
    assert.equal((await call("/subscriptions", undefined, token)).length, 2)
    assert.match(await (await raw("/api/subscriptions/export", undefined, token)).text(), /Fixture/)
    const feed = { feedUrl: origin + "/rss" }
    const beforePreview = rssRequests
    await call("/podcasts/read", feed, token)
    const brought = await call("/podcasts/episodes", { ...feed, guid: "g2" }, token)
    const followed = await call("/subscriptions", feed, token)
    assert.equal(rssRequests, beforePreview + 1)
    const count = async () =>
      (await call("/reads/views/counts", undefined, token)).counts.find((v) => v.id === "all").count
    assert.equal(await count(), 2)
    assert.equal(followed.id, brought.subscriptionId)
    assert.equal(followed.unsubscribedAt, null)
    const removed = await call("/subscriptions/" + followed.id, undefined, token, 200, {}, "DELETE")
    assert(removed.unsubscribedAt)
    assert.equal(await count(), 1)
    assert.equal((await call("/subscriptions", feed, token)).id, followed.id)
    await call("/subscriptions", { feedUrl: origin + "/absent" }, token, 502)
    saved = await call(pull, undefined, token)
    child.kill("SIGKILL")
  })
  await serve("node", db, async ({ call }) => {
    assert.deepEqual(await call(pull, undefined, admin.token), saved)
    await call(pull, undefined, other.token, 401)
    await call(
      push,
      { operations: [op("rollback", { _tag: "SetTrashDays", days: 31 })] },
      admin.token
    )
    saved = await call(pull, undefined, admin.token)
  })
  const backups = join(dir, "backups")
  await serve(
    "rust",
    db,
    async ({ call }) => {
      assert.deepEqual(await call(pull, undefined, admin.token), saved)
      for (let i = 0; i < 100; i++) {
        backup = readdirSync(backups).find((f) => f.endsWith(".db"))
        if (backup) break
        await wait(25)
      }
      assert(backup)
    },
    { BACKUP_DIR: backups }
  )
  const restored = join(dir, "restore.db")
  const cli = (...args) =>
    spawnSync(rust, args, { env: { DATABASE_PATH: restored }, timeout: 15000 }).status
  assert.equal(cli("verify", join(backups, backup)), 0)
  const second = join(dir, "second.db")
  assert.equal(cli("backup", db, second), 0)
  assert.equal(cli("restore", second, restored), 0)
  assert.notEqual(cli("restore", second, restored), 0)
  // A pre-fix Rust server could have written these days to either durable representation.
  const legacy = new DatabaseSync(second)
  const badDays = legacy.prepare(
    readFileSync(join(root, "packages/server-rust/qualify/listening-days.sql"), "utf8")
  )
  assert.deepEqual(badDays.all(), [])
  legacy.exec(`
    UPDATE operation_log SET operation = json_set(operation, '$.change.amounts[0].day', 'today')
    WHERE change_tag = 'RecordListening' AND json_array_length(operation, '$.change.amounts') > 0;
    UPDATE operation_log SET operation = json_set(operation, '$.change.listening[0].day', '２０２６-12-28')
    WHERE change_tag = 'ReportPosition' AND json_array_length(operation, '$.change.listening') > 0;
    UPDATE setting SET value = '{"today":{"pod":5}}' WHERE key = 'listeningLog';
  `)
  const detected = badDays.all()
  assert(detected.some((row) => row.seq === null))
  const tag = legacy.prepare("SELECT change_tag FROM operation_log WHERE seq = ?")
  assert.deepEqual(
    new Set(detected.filter((row) => row.seq !== null).map((row) => tag.get(row.seq).change_tag)),
    new Set(["RecordListening", "ReportPosition"])
  )
  legacy.close()
  let previous
  await serve("rust", restored, async ({ call }) => {
    await call(pull, undefined, admin.token, 401)
    const fresh = await call(access, {
      action: "pair",
      native: true,
      code: readFileSync(restored + ".access.setup", "utf8")
    })
    previous = fresh.token
    assert.deepEqual(await call(pull, undefined, previous), saved)
    assert.notEqual(cli("--revoke-all"), 0)
  })
  assert.equal(cli("--revoke-all"), 0)
  await serve("rust", restored, async ({ call }) => {
    await call(pull, undefined, previous, 401)
    assert(!(await call(access, { action: "status" })).claimed)
  })
  const old = join(dir, "old.db")
  const sql = new DatabaseSync(old)
  const migrations = JSON.parse(readFileSync(join(root, "packages/server-rust/migrations.json")))
  for (const [name, steps] of Object.entries(migrations)) {
    sql.exec(
      "CREATE TABLE " +
        name +
        " (migration_id integer PRIMARY KEY NOT NULL,created_at datetime NOT NULL DEFAULT current_timestamp,name VARCHAR(255) NOT NULL)"
    )
    for (const step of steps.slice(0, 3)) {
      for (const statement of step.statements) sql.exec(statement)
      sql.prepare("INSERT INTO " + name + "(migration_id,name) VALUES(?,?)").run(step.id, step.name)
    }
  }
  sql.exec(
    "INSERT INTO subscription(id,feed_url,title,subscribed_at,unsubscribed_at) VALUES('old','https://example.invalid','Café',1,2)"
  )
  sql.exec(
    "INSERT INTO episode(id,subscription_id,guid,title,description,published,audio_url) VALUES('ancient','old','guid','Hello','ChâteAu',1,'https://example.invalid/audio')"
  )
  sql.close()
  let oldToken
  await serve("rust", old, async ({ call }) => {
    oldToken = (
      await call(access, {
        action: "pair",
        native: true,
        code: readFileSync(old + ".access.setup", "utf8")
      })
    ).token
    assert.equal((await call("/subscriptions", undefined, oldToken))[0].title, "Café")
    await call(
      push,
      { operations: [op("legacy-edit", { _tag: "SetStar", episodeId: "ancient", starred: true })] },
      oldToken
    )
    saved = await call(pull, undefined, oldToken)
  })
  const upgraded = new DatabaseSync(old)
  assert.equal(upgraded.prepare("SELECT title_folded FROM episode").get().title_folded, "hello")
  upgraded.close()
  await serve("node", old, async ({ call }) => {
    assert.deepEqual(await call(pull, undefined, oldToken), saved)
    assert.equal((await call("/subscriptions", undefined, oldToken))[0].title, "Café")
  })
  const future = new DatabaseSync(old)
  future.exec("INSERT INTO server_migrations(migration_id,name) VALUES(1000,'unknown')")
  future.close()
  const refused = spawnSync(rust, [], {
    env: { HOST: "127.0.0.1", PORT: "0", DATABASE_PATH: old },
    timeout: 5000
  })
  assert.notEqual(refused.status, 0)
  assert.match(refused.stderr.toString(), /unknown migration history/)
  for (const kind of ["node", "rust"]) {
    const fresh = join(dir, kind + "-web.db")
    await serve(kind, fresh, async ({ raw, base }) => {
      const paired = await raw(
        "/api/access",
        { action: "pair", name: "Web", code: readFileSync(fresh + ".access.setup", "utf8") },
        undefined,
        { origin: base }
      )
      assert.equal(paired.status, 200)
      // Effect captures fetch on first use. Each browser needs its own cookie jar.
      const browser = spawn(process.execPath, [join(import.meta.dirname, "web.mjs")], {
        env: { PATH: process.env.PATH },
        stdio: ["pipe", "inherit", "inherit"],
        timeout: 30000
      })
      const finished = once(browser, "exit")
      const cookie = paired.headers.get("set-cookie").split(";")[0]
      browser.stdin.end(JSON.stringify({ base, cookie, feedUrl }))
      assert.equal((await finished)[0], 0, kind + " browser session failed")
    })
  }
  console.log("Web Transport and LibraryClient passed both servers")
  const stub = join(dir, "tailscale")
  const serveConfig = join(dir, "serve.json")
  writeFileSync(serveConfig, "{}\n")
  writeFileSync(
    stub,
    `#!/bin/sh
case "$*" in
  'serve status --json') IFS= read -r status < "${serveConfig}" && printf '%s\\n' "$status" ;;
  'status --json') echo '{"Self":{"DNSName":"fixture.example.ts.net."}}' ;;
  'serve --bg --https=443 http://127.0.0.1:'*|'serve --https=443 --set-path=/ off') echo "$*" > "${dir}/command" ;;
  *) exit 9 ;;
esac
`,
    { mode: 0o700 }
  )
  const host = "fixture.example.ts.net"
  const url = "https://" + host
  const owner = "owner@example.invalid"
  await serve(
    "rust",
    join(dir, "owner.db"),
    async ({ base, call }) => {
      const post = (body, headers = {}, status = 200) =>
        new Promise((resolve, reject) => {
          const req = request(
            base + "/api/access",
            {
              method: "POST",
              headers: {
                host,
                origin: url,
                "content-type": "application/json",
                "tailscale-user-login": owner,
                ...headers
              }
            },
            async (r) => {
              try {
                let text = ""
                for await (const chunk of r) text += chunk
                assert.equal(r.statusCode, status, text)
                resolve({ data: JSON.parse(text), cookie: r.headers["set-cookie"]?.[0] })
              } catch (e) {
                reject(e)
              }
            }
          )
          req.on("error", reject)
          req.end(JSON.stringify(body))
        })
      assert.equal((await post({ action: "status" })).data.canClaim, true)
      await post({ action: "claim" }, { "tailscale-user-login": "someone" }, 403)
      await post({ action: "claim" }, { origin: "https://elsewhere.invalid" }, 403)
      const claim = await post({ action: "claim" })
      assert.match(claim.cookie, /^__Host-podlist=.*; Secure$/)
      const headers = { cookie: claim.cookie.split(";")[0] }
      const status = (await post({ action: "status" }, headers)).data
      assert.deepEqual(status.sharing, { state: "Off", canChange: true })
      await post({ action: "sharing", enable: true }, headers)
      assert.equal(
        readFileSync(join(dir, "command"), "utf8").trim(),
        "serve --bg --https=443 " + base
      )
      const key = host + ":443"
      const Web = { [key]: { Handlers: { "/": { Proxy: base } } } }
      writeFileSync(serveConfig, JSON.stringify({ Web }) + "\n")
      assert.deepEqual((await post({ action: "status" }, headers)).data.sharing, {
        state: "Tailnet only",
        canChange: true
      })
      await post({ action: "sharing", enable: false }, headers)
      assert.equal(
        readFileSync(join(dir, "command"), "utf8").trim(),
        "serve --https=443 --set-path=/ off"
      )
      rmSync(join(dir, "command"))
      writeFileSync(serveConfig, JSON.stringify({ Web, AllowFunnel: { [key]: true } }) + "\n")
      assert.deepEqual((await post({ action: "status" }, headers)).data.sharing, {
        state: "Public Funnel enabled. Check Tailscale.",
        canChange: false
      })
      for (const enable of [true, false]) {
        await post({ action: "sharing", enable }, headers, 409)
      }
      assert.ok(!readdirSync(dir).includes("command"))
      const invite = (await post({ action: "invite" }, headers)).data
      await call(access, { action: "pair", code: invite.code, native: true }, undefined, 403)
      const recovery = (await post({ action: "recovery" }, headers)).data
      await post({ action: "recover", code: recovery.code, confirm: true })
      assert.equal((await post({ action: "status" }, headers)).data.device, null)
      await post({ action: "pair", code: invite.code }, {}, 403)
    },
    {
      PATH: dir,
      PODLIST_ORIGIN: url,
      PODLIST_TAILSCALE_OWNER: owner,
      PODLIST_MANAGE_TAILSCALE: "1"
    }
  )
  console.log(
    "Upgrade, crash restart, pairing, live revocation, media, rollback and restore passed"
  )
} finally {
  upstream.close()
  rmSync(dir, { recursive: true, force: true })
}
