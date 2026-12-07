# Back Mac Episode lists with SQLite

The Mac app took about 35 minutes to sync 90,125 Episodes across 299 podcasts. Electron took a few minutes, and fetching and decoding all 181 catalogue pages took 9.4 seconds in isolation. The Mac app rereads the growing library twice per page and rebuilds the in-memory model, lists and sidebar on every publication. Slow SQLite writes add to that cost.

On 3 Dec 2026 the owner approved database-backed Episode lists. An indexed, separate read connection returns the first screenful, then the ordered SQLite rowids in the background. Int64 rowids keep full list order compact. String Episode IDs remain the identity used by selection, visible rows and sync. A revisioned change feed lets consumers update from committed changes. Covering and partial indexes handle ordering and State filters, while detailed metadata is loaded on demand. An FTS5 trigram index narrows substring search for terms of at least three characters. An exact folded LIKE check preserves the existing match rules.

An incremental in-memory model would avoid some rebuilds while keeping full Episode data resident and maintaining a parallel query engine in Swift. Catch-up mode alone would reduce publication frequency while leaving large-library startup, search and list reads expensive. Protocol changes could reduce transfer cost, but the baseline points to local writes and repeated reads as the larger costs. The server protocol stays the same.

## Consequences

- Partial results remain browsable. Features that require a complete catalogue use a persisted readiness flag after the last page and any waiting Episodes commit.
- Query work moves off the main actor. A summary cache serves synchronous AppKit callers, and revision and generation checks keep stale results out of new lists.
- Catalogue sync paces itself only when playback is recent and the previous page held the writer longer than 100 ms (`pod-ncf.5.10`).

## Known limit: first sync of a very large library

Accepted by the owner on 6 Dec 2026 (`pod-ncf.5.12`). During the first sync of a library of about 1M Episodes, a playback position save can wait up to about 1 second, roughly every 30 seconds. Server-generated Episode IDs are hashes, so each catalogue page changes pages throughout the indexes. That produces 9–20 MB of WAL per page and grows the database file to about 5 GB. macOS writes cached file data to disk about every 30 seconds. During that write, a checkpoint write that extends the file waits for it, the sync writer's read of the same file waits behind that checkpoint write, and a position save waits for the writer.

Measured at 1M with server-style IDs:

- Current rule: about 150 s, position p95/max 46/1,043 ms.
- Pacing every page during playback: no stall above about 150 ms, but the first sync takes 255–274 s, and the 90k library returns to about 11.6 s.
- Ruled out because none of them removed the stall:
  - running the checkpointer at the writer's priority;
  - keeping the WAL at full size;
  - waiting for checkpoints only when the WAL backlog is large;
  - memory-mapping the database (Apple's SQLite caps it at 1 GB);
  - preallocating file growth.

A 90k library is unaffected: its longest page hold is about 70 ms. Later syncs send only changed rows and don't build this backlog. `PODLIST_SYNC_BENCH_VFS_TRACE` in `apps/apple/scripts/bench-sync.sh` reproduces the trace.

## Stages

The stages are children of `pod-ncf.5` in [Beads](../../.beads/README.md). Run `bd show pod-ncf.5 --children` to open the linked work.

1. `pod-ncf.5.1` — Measure the baseline with signposts, a headless benchmark and a VM profile.
2. `pod-ncf.5.2` — Lay the SQLite foundation, speed up writes, move non-list readers to targeted reads, and persist readiness.
3. `pod-ncf.5.3` — Build the Episode store, change feed and summary cache. Compare SQL results with the existing View rules.
4. `pod-ncf.5.4` — Move lists, sidebar and search one destination at a time, checking parity.
5. `pod-ncf.5.5` — Remove whole-library materialization and measure again at 90k and 1M Episodes.

Follow-ups: `pod-ncf.5.6` scoped State edits, `pod-ncf.5.7` atomic catalogue pages and capped statistics, `pod-ncf.5.8` optimistic View removals, `pod-ncf.5.9` list memory, `pod-ncf.5.10` measured sync pacing, `pod-ncf.5.12` the first-sync limit above.
