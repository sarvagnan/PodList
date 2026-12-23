// Generate a new, disposable server database. Reuse Node's actual migrations,
// triggers and state projection so both HTTP processes see the same layout.
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { createRequire } from "node:module"
import { pathToFileURL } from "node:url"
import * as Database from "../../server/src/Database.ts"
import { defaultPlaybackSettings } from "../../server/src/SyncStore.ts"
import { State, Sql, Mentions } from "../../domain/src/index.ts"

const require = createRequire(new URL("../../server/package.json", import.meta.url))
const { Effect } = await import(pathToFileURL(require.resolve("effect")))
const size = Number(process.argv[2])
if (!Number.isSafeInteger(size) || size < 10000 || size > 1000000)
  throw Error("Expected 10000…1000000 episodes")
const dir = mkdtempSync(join(tmpdir(), "podlist-wire-bench-"))
const file = join(dir, "seed.sqlite")
console.error("Seeding", size, file)
await Effect.runPromise(Effect.void.pipe(Effect.provide(Database.layer(file))))
const db = new DatabaseSync(file)
db.exec("PRAGMA cache_size=-65536; PRAGMA synchronous=NORMAL; BEGIN")
const sub = db.prepare(`INSERT INTO subscription
  (id, feed_url, title, title_folded, subscribed_at, playback_settings, artwork_url)
  VALUES (?, ?, ?, ?, ?, '{}', ?)`)
const checked = db.prepare("INSERT INTO feed_state(subscription_id, checked_at) VALUES (?,?)")
const episode = db.prepare(`INSERT INTO episode
  (id, subscription_id, guid, title, title_folded, description, description_folded, published, duration, audio_url)
  VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`)
// Match the client sync benchmark's 350-episode feeds, note length and date distribution.
const epoch = 1790000000000
const topics = [
  "The night sky",
  "Market prices",
  "River traffic",
  "Woodworking",
  "Railways",
  "Coastal weather"
]
const notes = (
  "This episode starts in the field and follows the question back to the people who work on it. " +
  "The host asks how the methods changed over time, and which measurements the team still relies on. " +
  "The conversation covers the tools, the records, and the details that are easy to miss on a first visit. " +
  "The episode ends with a short reading list and a few questions for the next conversation. "
).repeat(4)
for (let i = 0; i < size; i++) {
  const s = Math.floor(i / 350)
  const sid = "pod-" + s
  if (i % 350 === 0) {
    const title = "Synthetic Podcast " + (s + 1)
    sub.run(
      sid,
      "https://feeds.invalid/" + s,
      title,
      Mentions.fold(title),
      epoch,
      "https://art.invalid/" + s
    )
    checked.run(sid, Date.now())
  }
  const topic = topics[i % topics.length]
  const title = topic + " — Episode " + (i + 1)
  const text =
    (i % 1000 === 0 ? "QuantumCompaction. " : "") +
    "Field notes on " +
    topic.toLowerCase() +
    ", episode " +
    (i + 1) +
    ". " +
    notes
  episode.run(
    "ep-" + i,
    sid,
    "bench-" + i,
    title,
    Mentions.fold(title),
    text,
    Mentions.fold(text),
    epoch - Math.floor((i / size) * 315360000) * 1000,
    180 + (((i % 4800) * 193) % 4800),
    "https://audio.invalid/" + i + ".mp3"
  )
  if ((i + 1) % 10000 === 0) db.exec("COMMIT; BEGIN")
  if ((i + 1) % 100000 === 0) console.error("Seeded", i + 1)
}
const ops = []
function add(change) {
  const sequence = ops.length + 1
  ops.push({
    id: "seed-" + sequence,
    deviceId: "seed",
    sequence,
    recordedAt: epoch + sequence,
    change
  })
}
for (let i = 0; i < Math.min(size / 10, 10000); i++) {
  const episodeId = "ep-" + i * 7
  add(
    i % 3 === 0
      ? { _tag: "SetStar", episodeId, starred: true }
      : { _tag: "MarkPlayed", episodeId, source: { _tag: "User" } }
  )
}
for (let i = 0; i < 100; i++)
  add({ _tag: "AddEntry", playlistId: "default", episodeId: "ep-" + (i + 1), placement: "last" })
const state = State.applyOperations(State.initial(defaultPlaybackSettings), ops).state
for (const [table, rows] of Object.entries(Sql.stateToRows(state))) {
  if (!rows.length) continue
  const keys = Object.keys(rows[0])
  const put = db.prepare(
    "INSERT INTO " +
      table +
      " (" +
      keys.join(",") +
      ") VALUES (" +
      keys.map(() => "?").join(",") +
      ")"
  )
  for (const row of rows) put.run(...keys.map((key) => row[key]))
}
const record = db.prepare(
  "INSERT INTO operation_log(id,device_id,received_at,operation,change_tag) VALUES (?,?,?,?,?)"
)
for (const op of ops)
  record.run(op.id, op.deviceId, op.recordedAt, JSON.stringify(op), op.change._tag)
db.exec("CREATE TABLE benchmark_fixture (episodes INTEGER NOT NULL)")
db.prepare("INSERT INTO benchmark_fixture VALUES (?)").run(size)
db.exec(
  "UPDATE feed_state SET checked_at=4102444800000; COMMIT; PRAGMA analysis_limit=400; ANALYZE; PRAGMA wal_checkpoint(TRUNCATE)"
)
db.close()
console.log(file)
