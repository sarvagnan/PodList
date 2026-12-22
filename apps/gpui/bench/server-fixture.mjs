// Build a synthetic library for the Rust server, without fetching any feed.
//   node bench/server-fixture.mjs <episodes> <new-database> <podlist-server> [audio-port]
// The server creates its own schema. Rows then go straight into the closed
// database, with the same titles, notes and dates as apps/apple/Benchmarks/sync-fixture.mjs.
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { existsSync } from "node:fs"
import { DatabaseSync } from "node:sqlite"
import { setTimeout as delay } from "node:timers/promises"

const [countText, path, binary, audioPort = "18999"] = process.argv.slice(2)
const size = Number(countText)
assert(Number.isSafeInteger(size) && size > 0 && path && binary)
assert(!existsSync(path), "refusing to touch an existing database")

const child = spawn(binary, [], {
  env: { HOST: "127.0.0.1", PORT: "0", DATABASE_PATH: path, PODLIST_LOG: "quiet" },
  stdio: "ignore"
})
const closed = new Promise((resolve) => child.on("close", resolve))
for (let i = 0; !existsSync(path + ".access.setup"); i++) {
  assert(i < 400 && child.exitCode === null, "server did not start")
  await delay(25)
}
child.kill("SIGTERM")
await closed

const fixedDate = 1_790_000_000_000
const perFeed = 350
const feeds = Math.ceil(size / perFeed)
const subjects = [
  "The night sky",
  "Market prices",
  "River traffic",
  "Woodworking",
  "Railways",
  "Coastal weather"
]
const notes = [
  "This episode starts in the field and follows the question back to the people who work on it.",
  "The host asks how the methods changed over time, and which measurements the team still relies on.",
  "The conversation covers the tools, the records, and the details that are easy to miss on a first visit.",
  "The episode ends with a short reading list and a few questions for the next conversation."
]
const body = (notes.join(" ") + " ").repeat(4)
// Ids in production are random UUIDs, so give the primary key the same spread.
const id = (kind, n) => {
  const hex = (BigInt.asUintN(64, BigInt(n + 1) * 0x9e3779b97f4a7c15n) ^ BigInt(kind))
    .toString(16)
    .padStart(16, "0")
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-4${hex.slice(13, 16)}-8000-${String(n).padStart(12, "0")}`
}
const db = new DatabaseSync(path)
db.exec(
  "PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF; PRAGMA cache_size=-524288; PRAGMA foreign_keys=OFF"
)
const now = Date.now()
const addFeed = db.prepare(
  "INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at,playback_settings) VALUES (?,?,?,?,?,'{}')"
)
const polled = db.prepare("INSERT INTO feed_state(subscription_id,checked_at) VALUES (?,?)")
const addEpisode = db.prepare(
  `INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,description_folded,
   published,duration,audio_url) VALUES (?,?,?,?,?,?,?,?,?,?)`
)
for (let feed = 0; feed < feeds; feed++) {
  if (feed % 30 === 0) db.exec("BEGIN")
  const sub = id(1, feed)
  const title = `Synthetic Podcast ${feed + 1}`
  addFeed.run(sub, `http://127.0.0.1:9/feed/${feed}.xml`, title, title.toLowerCase(), fixedDate)
  // Checked just now, so the poller leaves these addresses alone.
  polled.run(sub, now + 86_400_000)
  for (let n = feed * perFeed; n < Math.min(size, (feed + 1) * perFeed); n++) {
    const subject = subjects[n % subjects.length]
    const name = `${subject} — Episode ${n + 1}`
    const text = `Field notes on ${subject.toLowerCase()}, episode ${n + 1}. ${body}`
    addEpisode.run(
      id(2, n),
      sub,
      `bench-${n}`,
      name,
      name.toLowerCase(),
      text,
      text.toLowerCase(),
      fixedDate - Math.floor((n / size) * 10 * 365 * 86400) * 1000,
      180 + (((n % 4800) * 193) % 4800),
      `http://127.0.0.1:${audioPort}/${n}.mp3`
    )
  }
  if (feed % 30 === 29 || feed === feeds - 1) db.exec("COMMIT")
}
db.exec("PRAGMA wal_checkpoint(TRUNCATE)")
assert.equal(db.prepare("SELECT count(*) AS n FROM episode").get().n, size)
db.close()
console.log(path, size)
