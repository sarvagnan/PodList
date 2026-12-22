// Isolate the incremental CPU cost of title indexing from network, storage
// and other jobs. Use bench/cold.mjs to measure the actual GPUI application.
// node bench/title-import.mjs <100k server-fixture.mjs database>
import assert from "node:assert/strict"
import { DatabaseSync } from "node:sqlite"

const fixture = new DatabaseSync(process.argv[2], { readOnly: true })
const titles = fixture.prepare("SELECT title_folded FROM episode ORDER BY rowid LIMIT 100000").all()
fixture.close()
assert.equal(titles.length, 100000)
const measure = (mode) => {
  const db = new DatabaseSync(":memory:")
  db.exec("CREATE TABLE episode(title_folded TEXT NOT NULL)")
  if (mode !== "plain") {
    db.exec(`CREATE VIRTUAL TABLE episode_title_search USING fts5(
        title_folded, content='episode', content_rowid='rowid',
        tokenize='trigram', detail=none, columnsize=0)`)
    if (mode === "trigger") {
      db.exec(`CREATE TRIGGER episode_title_insert AFTER INSERT ON episode BEGIN
        INSERT INTO episode_title_search(rowid,title_folded) VALUES(new.rowid,new.title_folded);
      END`)
    } else if (mode === "staged") {
      // Model the prototype's insert path, including the per-page row ID set.
      db.exec(`CREATE TABLE sync_meta(key TEXT PRIMARY KEY);
        CREATE TABLE episode_title_pending(episode_rowid INTEGER PRIMARY KEY);
        CREATE TRIGGER episode_title_insert AFTER INSERT ON episode
        WHEN NOT EXISTS (SELECT 1 FROM sync_meta WHERE key='deferSearch') BEGIN
          INSERT INTO episode_title_search(rowid,title_folded) VALUES(new.rowid,new.title_folded);
        END;
        CREATE TRIGGER episode_title_stage AFTER INSERT ON episode
        WHEN EXISTS (SELECT 1 FROM sync_meta WHERE key='deferSearch') BEGIN
          INSERT INTO episode_title_pending VALUES(new.rowid);
        END;
        CREATE TRIGGER episode_title_publish AFTER DELETE ON sync_meta
        WHEN old.key='deferSearch' BEGIN
          INSERT INTO episode_title_search(rowid,title_folded)
            SELECT e.rowid,e.title_folded FROM episode_title_pending p
            JOIN episode e ON e.rowid=p.episode_rowid ORDER BY p.episode_rowid;
          DELETE FROM episode_title_pending;
        END`)
    }
  }
  const insert = db.prepare("INSERT INTO episode VALUES (?)")
  const batch =
    mode === "batch" &&
    db.prepare(`INSERT INTO episode_title_search(rowid,title_folded)
    SELECT rowid,title_folded FROM episode WHERE rowid > ? ORDER BY rowid`)
  const start = process.cpuUsage()
  for (let offset = 0; offset < titles.length; offset += 500) {
    db.exec("BEGIN")
    if (mode === "staged") db.exec("INSERT INTO sync_meta VALUES('deferSearch')")
    for (let i = offset; i < offset + 500; i++) insert.run(titles[i].title_folded)
    if (mode === "staged") db.exec("DELETE FROM sync_meta WHERE key='deferSearch'")
    if (batch) batch.run(offset)
    db.exec("COMMIT")
  }
  const { user, system } = process.cpuUsage(start)
  const bytes =
    mode === "plain"
      ? 0
      : db.prepare("SELECT sum(length(block)) AS n FROM episode_title_search_data").get().n
  if (mode !== "plain") {
    db.exec(
      "INSERT INTO episode_title_search(episode_title_search,rank) VALUES('integrity-check',1)"
    )
  }
  db.close()
  return { mode, cpuMs: Math.round((user + system) / 1000), bytes }
}

// Rotate order to reduce bias from process warm-up.
const modes = ["plain", "trigger", "batch", "staged"]
for (let run = 0; run < modes.length; run++) {
  for (let i = 0; i < modes.length; i++) {
    console.log(JSON.stringify({ run, ...measure(modes[(i + run) % modes.length]) }))
  }
}
