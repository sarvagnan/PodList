# Back Mac Episode lists with SQLite

The Mac app took about 35 minutes to sync 90,125 Episodes across 299 podcasts. Electron took a few minutes, and fetching and decoding all 181 catalogue pages took 9.4 seconds in isolation. The Mac app rereads the growing library twice per page and rebuilds the in-memory model, lists and sidebar on every publication. Slow SQLite writes add to that cost.

On 3 Dec 2026 the owner approved database-backed Episode lists. An indexed, separate read connection returns the first screenful, then the ordered SQLite rowids in the background. Int64 rowids keep full list order compact. String Episode IDs remain the identity used by selection, visible rows and sync. A revisioned change feed lets consumers update from committed changes. Covering and partial indexes handle ordering and State filters, while detailed metadata is loaded on demand. An FTS5 trigram index narrows substring search for terms of at least three characters. An exact folded LIKE check preserves the existing match rules.

An incremental in-memory model would avoid some rebuilds while keeping full Episode data resident and maintaining a parallel query engine in Swift. Catch-up mode alone would reduce publication frequency while leaving large-library startup, search and list reads expensive. Protocol changes could reduce transfer cost, but the baseline points to local writes and repeated reads as the larger costs. The server protocol stays the same.

## Consequences

- Partial results remain browsable. Features that require a complete catalogue use a persisted readiness flag after the last page and any waiting Episodes commit.
- Query work moves off the main actor. A summary cache serves synchronous AppKit callers, and revision and generation checks keep stale results out of new lists.

## Stages

The stages are children of `pod-ncf.5` in [Beads](../../.beads/README.md). Run `bd show pod-ncf.5 --children` to open the linked work.

1. `pod-ncf.5.1` — Measure the baseline with signposts, a headless benchmark and a VM profile.
2. `pod-ncf.5.2` — Lay the SQLite foundation, speed up writes, move non-list readers to targeted reads, and persist readiness.
3. `pod-ncf.5.3` — Build the Episode store, change feed and summary cache. Compare SQL results with the existing View rules.
4. `pod-ncf.5.4` — Move lists, sidebar and search one destination at a time, checking parity.
5. `pod-ncf.5.5` — Remove whole-library materialization and measure again at 90k and 1M Episodes.
