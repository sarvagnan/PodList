// Isolate FTS5 storage from sync, disk and scheduling. Use the first 10k rows
// from bench/server-fixture.mjs. For end-to-end GPUI timings use cold.mjs.
import assert from "node:assert/strict"
import { DatabaseSync } from "node:sqlite"

const fixture = new DatabaseSync(process.argv[2], { readOnly: true })
const db = new DatabaseSync(":memory:")
db.exec("CREATE TABLE episode(title_folded, description_folded)")
const add = db.prepare("INSERT INTO episode VALUES (?, ?)")
for (const row of fixture
  .prepare("SELECT title_folded, description_folded FROM episode ORDER BY rowid LIMIT 10000")
  .iterate()) {
  add.run(row.title_folded, row.description_folded)
}
fixture.close()
assert.equal(db.prepare("SELECT count(*) AS n FROM episode").get().n, 10000)

// "questioning" is deliberately absent. "question" and "reading" together
// supply que, tio and ing in every description without forming that word.
const words = ["railways", "episode", "questioning"]
const exact = "title_folded LIKE ?1 OR description_folded LIKE ?1"
const scan = db.prepare(`SELECT rowid FROM episode WHERE ${exact} ORDER BY rowid`)
const expected = words.map((word) => scan.all({ 1: `%${word}%` }))
for (const detail of ["full", "none"]) {
  const start = performance.now()
  db.exec(`CREATE VIRTUAL TABLE ft USING fts5(title_folded, description_folded,
      content='episode', content_rowid='rowid', tokenize='trigram',
      detail=${detail}, columnsize=${detail === "full" ? 1 : 0})`)
  const insert = db.prepare(`INSERT INTO ft(rowid, title_folded, description_folded)
      SELECT rowid, title_folded, description_folded FROM episode WHERE rowid > ? ORDER BY rowid LIMIT 256`)
  for (let i = 0; i < 10000; i += 256) insert.run(i)
  const buildMs = Math.round(performance.now() - start)
  const blockBytes = db.prepare("SELECT sum(length(block)) AS bytes FROM ft_data").get().bytes
  const candidates = "SELECT rowid FROM ft WHERE ft MATCH ?2"
  const count = db.prepare("SELECT count(*) AS n FROM ft WHERE ft MATCH ?")
  const search = db.prepare(
    `SELECT rowid FROM episode WHERE (${exact}) AND rowid IN (${candidates}) ORDER BY rowid`
  )
  const searches = words.map((word, i) => {
    // These short ASCII probes exercise all overlapping trigrams. The Rust
    // compiler additionally bounds the number of terms for long strings.
    const match =
      detail === "full"
        ? `"${word}"`
        : Array.from({ length: word.length - 2 }, (_, j) => `"${word.slice(j, j + 3)}"`).join(
            " AND "
          )
    const rows = search.all({ 1: `%${word}%`, 2: match })
    assert.deepEqual(rows, expected[i])
    return { word, candidates: count.get(match).n, matches: rows.length }
  })
  console.log(JSON.stringify({ detail, buildMs, blockBytes, searches }))
  db.exec("DROP TABLE ft")
}
db.close()
