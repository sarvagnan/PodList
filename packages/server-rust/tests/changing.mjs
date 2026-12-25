// A first sync from the real server while feeds, Subscriptions and State change under it. The Device
// must end with the Library that one gets which syncs afterwards, and with the server's lists.
//   node tests/changing.mjs <catalogue_import> [options]
// Build the importer in packages/core with
//   cargo build --release --no-default-features --features sync --example catalogue_import
//   --seed N       repeat the changes, kills and lost connections of an earlier run
//   --runs N       this many seeds, one after another, each on both paths (default 1)
//   --podcasts N --episodes N   what the server has at first (default 40 of 250)
//   --path shared|own           only the phones' path, or only the desktop's
// Synthetic only: feeds, server and Devices are on private ephemeral ports.
import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { createHash, randomInt } from "node:crypto"
import { once } from "node:events"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { createServer, request } from "node:http"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { setTimeout as wait } from "node:timers/promises"
import { parseArgs } from "node:util"

const { positionals, values: options } = parseArgs({
  allowPositionals: true,
  options: {
    seed: { type: "string" },
    runs: { type: "string", default: "1" },
    podcasts: { type: "string", default: "40" },
    episodes: { type: "string", default: "250" },
    path: { type: "string" }
  }
})
const importer = resolve(positionals[0])
const binary = resolve(import.meta.dirname, "../target/release/podlist-server")
const PAGE = 500

/** Numbers that only depend on what they are for, whatever happened before. */
const random = (...from) => {
  let state = createHash("sha256").update(JSON.stringify(from)).digest().readUInt32LE()
  const next = () => {
    state = (state + 0x6d2b79f5) | 0
    let t = Math.imul(state ^ (state >>> 15), 1 | state)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const below = (n) => Math.floor(next() * n)
  return { chance: (p) => next() < p, below, of: (list) => list[below(list.length)] }
}

const listen = async (handler) => {
  const server = createServer(handler).listen(0, "127.0.0.1")
  await once(server, "listening")
  return { server, port: server.address().port }
}
const xml = (text) => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;")

/** The publishers. Each feed is what its Podcast should become once the server has read it. */
class Feeds {
  feeds = []
  next = 0

  add(episodes, r) {
    const feed = { title: `Podcast ${this.feeds.length}`, author: "Ada", items: [] }
    this.feeds.push(feed)
    for (let i = 0; i < episodes; i++) feed.items.push(this.item(r))
    return this.feeds.length - 1
  }

  item(r) {
    const n = this.next++
    return {
      guid: `guid-${n}`,
      title: `${r.of(["Harbours", "Railways", "Weather", "Größe"])} ${n}`,
      notes: `${r.of(["Tramlines", "Lighthouses", "Bridges"])} and more. `.repeat(1 + r.below(20)),
      // To the second, and some of them shared.
      date: 1_500_000_000 + r.below(r.chance(0.1) ? 20 : 250_000_000),
      seconds: 1 + r.below(7200),
      audio: `/audio/${n}`
    }
  }

  answer = (req, res) => {
    const feed = this.feeds[Number(req.url.match(/^\/feed\/(\d+)$/)?.[1])]
    if (!feed) return res.writeHead(404).end()
    const items = feed.items.map(
      (e) => `<item><guid>${e.guid}</guid><title>${xml(e.title)}</title>
<description>${xml(e.notes)}</description><pubDate>${new Date(e.date * 1000).toUTCString()}</pubDate>
<itunes:duration>${e.seconds}</itunes:duration>
<enclosure url="http://127.0.0.1:9${e.audio}" type="audio/mpeg" length="1"/></item>`
    )
    res.writeHead(200, { "content-type": "application/rss+xml" })
    res.end(`<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>
<title>${xml(feed.title)}</title><itunes:author>${feed.author}</itunes:author>${items.join("")}</channel></rss>`)
  }
}

/** The server with its feeds, and everything that can happen to it. */
class Server {
  constructor(dir) {
    this.dir = dir
    this.db = join(dir, "server.db")
    this.feeds = new Feeds()
    this.done = {}
    this.edits = 0
    this.said = ""
  }

  async start() {
    const probe = await listen(() => {})
    this.port = probe.port
    await new Promise((closed) => probe.server.close(closed))
    this.child = spawn(binary, [], {
      env: {
        HOST: "127.0.0.1",
        PORT: String(this.port),
        DATABASE_PATH: this.db,
        PODLIST_LOG: "quiet"
      },
      stdio: ["ignore", "ignore", "pipe"]
    })
    this.child.stderr.setEncoding("utf8").on("data", (text) => (this.said += text))
    this.exited = once(this.child, "exit")
    for (let i = 0; ; i++) {
      const up = await fetch(`http://127.0.0.1:${this.port}/api/health`).catch(() => null)
      if (up?.ok) return
      assert(i < 400 && this.child.exitCode === null, "server did not start")
      await wait(25)
    }
  }

  async stop(signal = "SIGTERM") {
    if (!this.child) return
    this.child.kill(signal)
    await this.exited
    this.child = undefined
  }

  async call(method, path, body) {
    const answer = await fetch(`http://127.0.0.1:${this.port}/api${path}`, {
      method,
      headers: {
        "content-type": "application/json",
        "x-podlist-protocol-version": "13",
        ...(this.token && { authorization: "Bearer " + this.token })
      },
      body: body && JSON.stringify(body)
    })
    const text = await answer.text()
    assert.equal(answer.status, 200, `${method} ${path}: ${text}`)
    return JSON.parse(text)
  }

  async open(podcasts, episodes, r) {
    this.host = await listen(this.feeds.answer)
    await this.start()
    const code = readFileSync(this.db + ".access.setup", "utf8").trim()
    const paired = await this.call("POST", "/access", { action: "pair", native: true, code })
    this.token = paired.token
    const access = new DatabaseSync(this.db + ".access", { readOnly: true })
    this.id = String(access.prepare("SELECT value FROM config WHERE id='id'").get().value)
    access.close()
    this.subscribed = new Map()
    for (let p = 0; p < podcasts; p++) await this.subscribe(this.feeds.add(episodes, r))
    for (let n = 0; n < podcasts * 5; n++) await this.edit(r)
  }

  async invitation(origin) {
    const { code } = await this.call("POST", "/access", { action: "invite" })
    return `${origin}/devices#pair=${code}&server=${this.id}`
  }

  async subscribe(feed) {
    const feedUrl = `http://127.0.0.1:${this.host.port}/feed/${feed}`
    const { id } = await this.call("POST", "/subscriptions", { feedUrl })
    this.subscribed.set(feed, { id, now: true })
  }

  async refresh(feed) {
    const { id } = this.subscribed.get(feed)
    const { _tag } = await this.call("POST", `/subscriptions/${id}/refresh?force=true`, {})
    assert.equal(_tag, "Updated")
  }

  pick(r, now) {
    const some = [...this.subscribed].filter(([, podcast]) => podcast.now === now)
    return some.length ? r.of(some) : []
  }

  /** An edit from another Device, of any Episode there is. */
  async edit(r) {
    const db = new DatabaseSync(this.db, { readOnly: true })
    const { last } = db.prepare("SELECT max(rowid) AS last FROM episode").get()
    const pick = db.prepare("SELECT id FROM episode WHERE rowid >= ? LIMIT 1")
    const episodeId = pick.get(1 + r.below(last)).id
    db.close()
    const playlistId = "default"
    const [, podcast] = this.pick(r, r.chance(0.8))
    const change = r.of([
      { _tag: "SetStar", episodeId, starred: r.chance(0.8) },
      { _tag: "MarkPlayed", episodeId, source: { _tag: "User" } },
      { _tag: "MarkUnplayed", episodeId },
      { _tag: "AddEntry", playlistId, episodeId, placement: r.of(["next", "last"]) },
      { _tag: "ReportPosition", playlistId, episodeId, position: r.below(900), listenedAt: 5 },
      { _tag: "RemoveEntry", playlistId, episodeId },
      {
        _tag: "SaveView",
        view: {
          id: `view-${r.below(3)}`,
          name: "Short",
          filter: { maxDuration: 60 + r.below(900) },
          sort: "durationAsc",
          limit: null
        }
      },
      ...(podcast
        ? [
            {
              _tag: "SetSubscriptionOverrides",
              subscriptionId: podcast.id,
              playbackSettings: { speed: 1 + r.below(8) / 4 },
              playedThreshold: r.below(60)
            },
            ...(r.chance(0.1)
              ? [{ _tag: "MarkSubscriptionPlayed", subscriptionId: podcast.id }]
              : [])
          ]
        : [])
    ])
    const sequence = ++this.edits
    const recordedAt = 1_800_000_000_000 + sequence
    const operation = { id: `other-${sequence}`, deviceId: "other", sequence, recordedAt, change }
    await this.call("POST", "/sync/push", { operations: [operation] })
  }

  events = {
    newEpisodes: async (r) => {
      const [feed] = this.pick(r, true)
      if (feed === undefined) return false
      for (let n = r.below(4); n >= 0; n--) this.feeds.feeds[feed].items.unshift(this.feeds.item(r))
      await this.refresh(feed)
    },
    changedEpisodes: async (r) => {
      const [feed] = this.pick(r, true)
      const items = this.feeds.feeds[feed]?.items
      if (!items?.length) return false
      for (let n = r.below(r.chance(0.1) ? 200 : 6); n >= 0; n--) {
        const item = r.of(items)
        const other = this.feeds.item(r)
        for (const field of ["title", "notes", "date", "seconds", "audio"])
          if (r.chance(0.4)) item[field] = other[field]
      }
      await this.refresh(feed)
    },
    // The server knows the Episode by its audio, and then another gets its old GUID.
    guidHandedOver: async (r) => {
      const [feed] = this.pick(r, true)
      const items = this.feeds.feeds[feed]?.items
      if (!items?.length) return false
      const [item, heir] = [r.of(items), this.feeds.item(r)]
      const { guid } = item
      item.guid = heir.guid
      await this.refresh(feed)
      items.unshift({ ...heir, guid })
      await this.refresh(feed)
      if (r.chance(0.5)) return
      item.title += " again"
      await this.refresh(feed)
    },
    changedPodcast: async (r) => {
      const [feed] = this.pick(r, true)
      if (feed === undefined) return false
      this.feeds.feeds[feed].title = `Renamed ${this.feeds.next++}`
      await this.refresh(feed)
    },
    newPodcast: async (r) => {
      await this.subscribe(this.feeds.add(r.chance(0.2) ? 2 * PAGE + 90 : r.below(30), r))
    },
    subscribedAgain: async (r) => {
      const [feed] = this.pick(r, false)
      if (feed === undefined) return false
      await this.subscribe(feed)
    },
    unsubscribed: async (r) => {
      const [feed, podcast] = this.pick(r, true)
      if (feed === undefined) return false
      await this.call("DELETE", `/subscriptions/${podcast.id}`)
      podcast.now = false
    },
    edited: (r) => this.edit(r),
    restarted: async (r) => {
      if (!r.chance(0.1)) return false
      await this.stop("SIGKILL")
      await this.start()
    }
  }

  async change(r) {
    const name = r.of(Object.keys(this.events))
    this.doing = name
    const happened = await this.events[name](r)
    this.doing = undefined
    if (happened === false) return
    this.done[name] = (this.done[name] ?? 0) + 1
  }

  async close() {
    await this.stop()
    this.host?.server.closeAllConnections()
    this.host?.server.close()
  }
}

/** Between a Device and the server. Things happen before and after it passes on a page. */
class Between {
  constructor(server) {
    this.server = server
    this.waiting = []
    this.passing = new Set()
  }

  async open() {
    this.host = await listen((req, res) => {
      const since = req.url.match(/^\/api\/library\/changes\?since=(\d+)/)?.[1]
      if (since === undefined) return this.pass(req, res)
      this.waiting.push({ since: Number(since), req, res })
      this.busy ??= this.pages().finally(() => (this.busy = undefined))
    })
    this.origin = `http://127.0.0.1:${this.host.port}`
  }

  /** One at a time. Which of several comes first is up to the seed, not to the threads. */
  async pages() {
    while (this.waiting.length) {
      await wait(this.script ? 2 : 0)
      this.waiting.sort((a, b) => a.since - b.since)
      // The same changes in the same order for a seed, whatever the Device asks for first.
      const r = random(this.script, this.pagesPassed++)
      const [page] = this.waiting.splice(r.chance(0.8) ? 0 : r.below(this.waiting.length), 1)
      const changes = async () => {
        for (let n = this.script ? r.below(4) : 0; n > 0; n--) await this.server.change(r)
      }
      try {
        await changes()
        await this.pass(page.req, page.res)
        await changes()
        if (this.script && this.interrupts && r.chance(0.12)) {
          if (r.chance(0.5)) this.kill()
          else this.lost = true
        }
      } catch (error) {
        this.failed = error
        return this.kill()
      }
    }
  }

  async pass(req, res) {
    // The Device may have been killed while its request waited here.
    if (this.lost || res.closed) return void req.socket.destroy()
    this.passing.add(req.url)
    await new Promise((done) => {
      const cut = (connection) => {
        this.cut = true
        connection.destroy()
        done()
      }
      const onward = request(
        {
          host: "127.0.0.1",
          port: this.server.port,
          path: req.url,
          method: req.method,
          headers: { ...req.headers, host: `127.0.0.1:${this.server.port}`, connection: "close" }
        },
        (answer) => {
          res.writeHead(answer.statusCode, answer.headers)
          answer.on("error", () => cut(res)).pipe(res)
        }
      )
      // The server was killed, or the Device was.
      onward.on("error", () => cut(req.socket))
      res.on("close", done)
      req.pipe(onward)
    })
    this.passing.delete(req.url)
  }

  /** Imports into this file once. False if it was interrupted. */
  async run(library, how, script, interrupts) {
    const link = await this.server.invitation(this.origin)
    Object.assign(this, {
      script,
      interrupts,
      lost: false,
      cut: false,
      waiting: [],
      pagesPassed: 0
    })
    const child = spawn(importer, ["import", library, link, ...how], {
      stdio: ["ignore", "pipe", "pipe"]
    })
    let killed = false
    this.kill = () => {
      killed = true
      child.kill("SIGKILL")
    }
    let said = ""
    for (const out of [child.stdout, child.stderr])
      out.setEncoding("utf8").on("data", (text) => (said += text))
    let hangs
    const hung = new Promise((_, fail) => {
      hangs = setTimeout(
        () => {
          const [waiting, passing] = [this.waiting.map((page) => page.since), [...this.passing]]
          const what = { ended: child.exitCode ?? child.signalCode, waiting, passing }
          fail(new Error(`hangs: ${JSON.stringify({ ...what, doing: this.server.doing })} ${said}`))
          this.kill()
        },
        120_000 + 500 * Number(options.podcasts)
      )
    })
    const ended = once(child, "close").then(async (how) => {
      await this.busy
      return how
    })
    const [status, signal] = await Promise.race([ended, hung])
    clearTimeout(hangs)
    if (this.failed) throw this.failed
    if (status === 0) return true
    assert(killed || this.lost, `exit ${status ?? signal}, cut ${this.cut}: ${said}`)
    return false
  }

  close() {
    this.host?.server.closeAllConnections()
    this.host?.server.close()
  }
}

const digest = (library) =>
  JSON.parse(execFileSync(importer, ["digest", library], { encoding: "utf8" }))

/** What the two differ in, for whoever has to find out why. */
const compare = (library, fresh) => {
  const [now, then] = [library, fresh].map(digest)
  const different = Object.keys(then).filter((key) => now[key] !== then[key])
  if (!different.length) return now
  const [a, b] = [library, fresh].map((file) => new DatabaseSync(file, { readOnly: true }))
  for (const sql of [
    "SELECT id,subscription_id,guid,title,published,duration,audio_url,description FROM episode",
    "SELECT * FROM subscription",
    "SELECT * FROM episode_totals",
    "SELECT * FROM episode_state",
    "SELECT * FROM entry_index",
    "SELECT name, sql FROM sqlite_schema"
  ]) {
    const [here, there] = [a, b].map((db) =>
      db
        .prepare(sql)
        .all()
        .map((row) => JSON.stringify(row).slice(0, 400))
    )
    const [had, has] = [new Set(here), new Set(there)]
    const only = here.filter((row) => !has.has(row))
    const missing = there.filter((row) => !had.has(row))
    if (only.length || missing.length)
      console.error(sql, { only: only.slice(0, 4), missing: missing.slice(0, 4) })
  }
  assert.fail(`differs from a sync afterwards in ${different.join(", ")}`)
}

const lists = async (server, library) => {
  const db = new DatabaseSync(library, { readOnly: true })
  const shown = `FROM episode e JOIN subscription s ON s.id=e.subscription_id
    LEFT JOIN episode_state st ON st.episode_id=e.id WHERE (s.unsubscribed_at IS NULL OR st.starred
    OR e.id IN (SELECT episode_id FROM entry_index))`
  for (const { filter, and } of [
    { filter: {}, and: "" },
    { filter: { played: "unplayed" }, and: "AND st.played_at IS NULL" },
    { filter: { starred: true }, and: "AND st.starred" }
  ]) {
    const here = db
      .prepare(`SELECT e.id ${shown} ${and} ORDER BY e.published DESC, e.id`)
      .all()
      .map((row) => row.id)
    const there = []
    for (let total = 1; there.length < total;) {
      const body = { filter, sort: "publishedDesc", limit: null }
      const page = await server.call("POST", "/reads/filter", {
        ...body,
        pageSize: 200,
        offset: there.length
      })
      there.push(...page.items.map((row) => row.id))
      total = page.items.length ? page.total : 0
    }
    assert.deepEqual(here, there, `the server's list of ${JSON.stringify(filter)}`)
  }
  db.close()
}

const first = options.seed === undefined ? randomInt(1_000_000) : Number(options.seed)
const paths = { shared: ["native"], own: [] }
for (let seed = first; seed < first + Number(options.runs); seed++) {
  for (const [name, how] of Object.entries(paths)) {
    if (options.path && options.path !== name) continue
    const started = performance.now()
    console.log(`seed ${seed}, ${name} path`)
    const dir = mkdtempSync(join(tmpdir(), "podlist-changing-"))
    const server = new Server(dir)
    const between = new Between(server)
    try {
      const r = random(seed, "library")
      await server.open(Number(options.podcasts), Number(options.episodes), r)
      await between.open()
      const [library, fresh] = ["library", "fresh"].map((file) => join(dir, file + ".sqlite"))
      const edits = r.chance(0.5) ? ["edits"] : []
      let attempts = 1
      while (!(await between.run(library, [...how, ...edits], [seed, attempts], attempts < 8)))
        attempts++
      // It ended while the server went on changing. Once that is quiet, it hears of the rest.
      assert(await between.run(library, how))
      assert(await between.run(fresh, how))
      await lists(server, library)
      const { episodes } = compare(library, fresh)
      const seconds = ((performance.now() - started) / 1000).toFixed(1)
      const report = { seed, path: name, attempts, episodes, seconds, changes: server.done }
      console.log(JSON.stringify(report))
    } catch (error) {
      const size = `--podcasts ${options.podcasts} --episodes ${options.episodes}`
      console.error(server.said)
      console.error(`Repeat with --seed ${seed} --path ${name} ${size}`)
      throw error
    } finally {
      between.close()
      await server.close()
      rmSync(dir, { recursive: true, force: true })
    }
  }
}
