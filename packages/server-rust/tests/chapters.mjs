// Chapters and pictures inside audio, from a synthetic publisher on this machine.
import assert from "node:assert/strict"
import { randomBytes } from "node:crypto"
import { once } from "node:events"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { crc32, deflateSync } from "node:zlib"
import { freePort, spawnServer, waitForHealth } from "./server.mjs"

const uint32 = (n) => Buffer.from([n >>> 24, n >>> 16, n >>> 8, n])
const frame = (id, ...body) => {
  const bytes = Buffer.concat(body)
  return Buffer.concat([Buffer.from(id), uint32(bytes.length), Buffer.alloc(2), bytes])
}
/** A picture that doesn't compress: about 480 KB at 400 pixels. */
function png(side) {
  const chunk = (name, data) => {
    const named = Buffer.concat([Buffer.from(name), data])
    return Buffer.concat([uint32(data.length), named, uint32(crc32(named))])
  }
  const rows = Array.from({ length: side }, () =>
    Buffer.concat([Buffer.alloc(1), randomBytes(side * 3)])
  )
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", Buffer.concat([uint32(side), uint32(side), Buffer.from([8, 2, 0, 0, 0])])),
    chunk("IDAT", deflateSync(Buffer.concat(rows))),
    chunk("IEND", Buffer.alloc(0))
  ])
}
const picture = (kind) =>
  frame("APIC", Buffer.from("\0image/png\0"), Buffer.from([kind, 0]), png(400))
const chapter = (n, ...more) =>
  frame(
    "CHAP",
    Buffer.from("c\0"),
    uint32(n * 60_000),
    Buffer.alloc(12, 255),
    frame("TIT2", Buffer.from("\x03Part " + n)),
    ...more
  )
const frames = Buffer.concat([
  ...Array.from({ length: 10 }, (_, n) => (n % 4 === 0 ? chapter(n, picture(0)) : chapter(n))),
  picture(3)
])
const size = frames.length
const audio = Buffer.concat([
  Buffer.from("ID3\x03\0\0"),
  Buffer.from([size >>> 21, (size >>> 14) & 127, (size >>> 7) & 127, size & 127]),
  frames,
  Buffer.alloc(3 * 1024 * 1024)
])

let up = "http://127.0.0.1:0"
const asked = []
let broken = false
let replaceRecording
const upstream = createServer((req, res) => {
  if (req.url === "/rss") {
    const item = (name, more = "") =>
      `<item><guid>${name}</guid><title>${name}</title><pubDate>Fri, 01 May 2026 12:00:00 GMT</pubDate>
       <enclosure url="${up}/${name}" type="audio/mpeg" length="6"/>${more}</item>`
    res.writeHead(200, { "content-type": "application/rss+xml" })
    return res.end(
      `<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel><title>Fixture</title>
       ${item("ranges")}${item("whole")}${item("none")}${item("replaced")}
       ${item("json", `<podcast:chapters url="${up}/list" type="application/json+chapters"/>`)}
       ${item("own", `<itunes:image href="${up}/own.png"/>`)}</channel></rss>`
    )
  }
  if (req.url === "/list") {
    res.writeHead(200, { "content-type": "application/json" })
    return res.end(JSON.stringify({ chapters: [{ startTime: 0, title: "From the feed" }] }))
  }
  asked.push(req.url)
  if (broken) return res.writeHead(503).end()
  if (req.url === "/replaced") replaceRecording?.()
  const body = req.url === "/none" || req.url === "/new" ? Buffer.alloc(4 * 1024 * 1024, 7) : audio
  const range = req.url === "/whole" ? null : /bytes=(\d+)-(\d+)/.exec(req.headers.range ?? "")
  if (range === null) {
    res.writeHead(200, { "content-length": body.length })
    return res.end(body)
  }
  const part = body.subarray(Number(range[1]), Number(range[2]) + 1)
  res.writeHead(206, {
    "content-length": part.length,
    "content-range": `bytes ${range[1]}-${Number(range[1]) + part.length - 1}/${body.length}`
  })
  res.end(part)
}).listen(0, "127.0.0.1")
await once(upstream, "listening")
up = "http://127.0.0.1:" + upstream.address().port

const dir = mkdtempSync(join(tmpdir(), "podlist-chapters-"))
async function serve(node, use) {
  const file = join(dir, node ? "node.db" : "rust.db")
  const port = await freePort()
  const child = spawnServer({
    node,
    port,
    db: file,
    env: { PATH: process.env.PATH, WEB_ROOT: dir }
  })
  const exit = once(child, "exit")
  let token
  const get = (path, body) =>
    fetch(`http://127.0.0.1:${port}/api${path}`, {
      method: body === undefined ? "GET" : "POST",
      headers: {
        "content-type": "application/json",
        "x-podlist-protocol-version": "13",
        ...(token ? { authorization: "Bearer " + token } : {})
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(20_000)
    })
  try {
    await waitForHealth(child, port, { timeout: 9000, interval: 30 })
    const code = readFileSync(file + ".access.setup", "utf8")
    const paired = await get("/access", { action: "pair", name: "Chapters", native: true, code })
    token = (await paired.json()).token
    assert.equal((await get("/subscriptions", { feedUrl: up + "/rss" })).status, 200)
    const db = new DatabaseSync(file)
    try {
      await use({
        get,
        db,
        episode: (guid) => db.prepare("SELECT * FROM episode WHERE guid=?").get(guid),
        chapters: async (guid, status = 200) => {
          const { id } = db.prepare("SELECT id FROM episode WHERE guid=?").get(guid)
          const answer = await get(`/episodes/${id}/chapters`)
          assert.equal(answer.status, status, guid)
          return answer.json()
        }
      })
    } finally {
      db.close()
    }
  } finally {
    child.kill()
    await exit
  }
}

try {
  await serve(false, async ({ get, db, episode, chapters }) => {
    const since = (await (await get("/library/changes?since=0")).json()).cursor
    // The audio's host fails: that isn't "no chapters", and nothing is saved.
    broken = true
    assert.equal((await chapters("ranges", 502))._tag, "ChaptersUnavailable")
    assert.equal(episode("ranges").chapters_fetched_at, null)
    broken = false

    // What an earlier release kept of the same tag is read again.
    db.prepare("UPDATE episode SET chapters=?, chapters_fetched_at=? WHERE guid='ranges'").run(
      JSON.stringify([{ start: 0, title: "Part 0", artwork: null, url: null }]),
      1_790_000_000_000
    )
    for (const guid of ["ranges", "whole"]) {
      asked.length = 0
      const found = await chapters(guid)
      assert.deepEqual(
        found.map((c) => c.title),
        Array.from({ length: 10 }, (_, n) => "Part " + n)
      )
      const pictures = [episode(guid).artwork_url, ...found.flatMap((c) => c.artwork?.url ?? [])]
      assert.equal(pictures.length, 4)
      for (const url of pictures) {
        const image = await get(`/artwork?size=256&url=${encodeURIComponent(url)}`)
        assert.equal(image.status, 200)
        assert.equal(image.headers.get("content-type"), "image/webp")
      }
      assert.deepEqual(asked, ["/" + guid], "one request for everything")
    }
    // Every Device hears of the covers.
    const changes = await (await get("/library/changes?since=" + since)).json()
    const cover = (guid) => changes.episodes.find((e) => e.guid === guid)?.artwork?.url
    assert.equal(cover("ranges"), episode("ranges").artwork_url)
    assert.ok(cover("whole"))

    // A Device that read its own download names a picture that no row has.
    const known = episode("ranges").artwork_url
    const [first, last] = /=(\d+)-(\d+)$/.exec(known).slice(1).map(Number)
    db.prepare("UPDATE episode SET artwork_url=NULL, chapters='[]' WHERE guid='own'").run()
    const own = `${up}/own#podlist-picture=${first}-${last}`
    const artwork = (url) => get("/artwork?size=256&url=" + encodeURIComponent(url))
    assert.equal((await artwork(own)).status, 200)
    assert.equal((await artwork(`${up}/other#podlist-picture=${first}-${last}`)).status, 404)
    assert.equal((await artwork(`${up}/own#podlist-picture=5-900`)).status, 502)
    db.prepare("UPDATE episode SET artwork_url=? WHERE guid='own'").run(up + "/own.png")

    // The feed's chapters come first, with the cover from the audio.
    assert.deepEqual(
      (await chapters("json")).map((c) => c.title),
      ["From the feed"]
    )
    assert.match(episode("json").artwork_url, /#podlist-picture=/)
    assert.equal((await chapters("own")).length, 10)
    assert.equal(episode("own").artwork_url, up + "/own.png", "the feed's own picture stays")
    assert.deepEqual(await chapters("none"), [])
    assert.notEqual(episode("none").chapters_fetched_at, null)

    // Replace the recording after the server asks for the old tag, before the publisher replies.
    replaceRecording = () => {
      db.prepare("UPDATE episode SET audio_url=? WHERE guid='replaced'").run(up + "/new")
    }
    assert.equal((await chapters("replaced", 502))._tag, "ChaptersUnavailable")
    replaceRecording = undefined
    const replaced = episode("replaced")
    assert.equal(replaced.audio_url, up + "/new")
    assert.equal(replaced.chapters_fetched_at, null)
    assert.equal(replaced.artwork_url, null)
    assert.deepEqual(JSON.parse(replaced.chapters), [])
    assert.deepEqual(await chapters("replaced"), [])
    assert.notEqual(episode("replaced").chapters_fetched_at, null)
    console.log("chapters and pictures inside audio passed")
  })
  await serve(true, async ({ episode, chapters }) => {
    broken = true
    assert.equal((await chapters("ranges", 502))._tag, "ChaptersUnavailable")
    broken = false
    assert.equal((await chapters("ranges")).length, 10)
    assert.equal((await chapters("whole")).length, 10)
    assert.notEqual(episode("whole").chapters_fetched_at, null)
    console.log("the Node server reads whole tags")
  })
} finally {
  upstream.closeAllConnections()
  upstream.close()
  rmSync(dir, { recursive: true, force: true })
}
