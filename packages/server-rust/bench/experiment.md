# Historical Rust server prototype measurements

The original protocol 12 prototype ran only on loopback with disposable
SQLite fixtures. It has been retired. The [current benchmark](README.md)
runs the production Node and Rust servers with pairing enabled. These
historical results describe the prototype and its optional optimizations.

## Boat results, 21 December 2026

Small Linux VM, 2 AMD EPYC vCPUs and 4 GB RAM. Node 26.15.1 and a release
build with Rust 1.97.1. Both use SQLite 3.54.1. The source baseline was
`0ede22c9` plus this spike. Each size ran on the same VM after seeding
finished. Cells show **Node / Rust**. Lower is better except throughput.

### Medians and single catalogue walks

| Measure | 10K | 100K | 1M |
|---|---:|---:|---:|
| Start to health, ms | 446.9 / 8.84 | 451.8 / 16.38 | 658.8 / 35.48 |
| Warm RSS, MiB | 251.0 / 29.49 | 324.0 / 63.96 | 375.5 / 116.4 |
| Cursors, ms | 0.82 / 0.26 | 0.82 / 0.23 | 0.93 / 0.34 |
| Episode detail, ms | 0.83 / 0.26 | 0.65 / 0.36 | 0.79 / 0.40 |
| All Episodes, ms | 3.62 / 1.70 | 15.95 / 12.97 | 132.6 / 119.0 |
| First 100 of 200 unplayed, ms | 2.25 / 0.71 | 2.20 / 0.73 | 2.32 / 1.39 |
| Rare search, ms | 1.67 / 0.90 | 2.60 / 1.68 | 15.54 / 13.85 |
| 500 catalogue changes, ms | 8.53 / 2.14 | 7.18 / 2.44 | 10.05 / 4.47 |
| State snapshot, ms | 3.50 / 0.44 | 21.66 / 2.34 | 25.35 / 3.70 |
| Last 100 operations, ms | 1.05 / 0.26 | 1.51 / 0.35 | 1.14 / 0.51 |
| Position and listening write, ms | 2.14 / 0.94 | 1.83 / 1.98 | 1.84 / 4.53 |
| Star write, ms | 1.99 / 0.92 | 3.87 / 1.89 | 5.12 / 3.25 |
| Mixed throughput, requests/s | 509.4 / 1148.7 | 442.7 / 978.5 | 346.5 / 788.3 |
| Catalogue transfer, seconds | 0.15 / 0.07 | 1.88 / 0.92 | 101.6 / 91.80 |

### HTTP p95

| Measure | 10K | 100K | 1M |
|---|---:|---:|---:|
| Cursors, ms | 1.39 / 0.69 | 1.81 / 0.91 | 1.74 / 0.65 |
| Episode detail, ms | 1.83 / 0.50 | 1.54 / 0.55 | 1.14 / 0.71 |
| All Episodes, ms | 5.46 / 2.11 | 22.50 / 14.39 | 154.2 / 148.3 |
| First 100 of 200 unplayed, ms | 3.59 / 0.82 | 5.49 / 0.85 | 3.92 / 2.14 |
| Rare search, ms | 2.54 / 1.07 | 3.55 / 2.75 | 24.27 / 17.35 |
| 500 catalogue changes, ms | 16.09 / 7.58 | 14.70 / 5.61 | 20.11 / 10.13 |
| State snapshot, ms | 7.88 / 0.68 | 29.23 / 5.66 | 32.14 / 11.62 |
| Last 100 operations, ms | 1.49 / 0.47 | 2.54 / 0.54 | 1.94 / 1.73 |
| Position and listening write, ms | 3.78 / 1.59 | 2.90 / 3.43 | 2.42 / 9.61 |
| Star write, ms | 3.21 / 2.13 | 7.62 / 4.45 | 10.91 / 4.73 |

### All Episodes diagnostic

| Measure | 10K | 100K | 1M |
|---|---:|---:|---:|
| Regular count alone, ms | 1.06 | 12.27 | 115.2 |
| Checked shortcut alone, ms | 0.0026 | 0.04 | 0.53 |
| Rust page with shortcut, ms | 0.81 | 0.88 | 1.18 |

The count shortcut saved more time on the million-row All Episodes page
than changing runtimes. It is valid only when all podcasts are subscribed.
The ordinary path still handles unsubscribed shows with retained episodes.

[Raw latency samples](latencies.csv) cover all 2,400 timed HTTP requests,
excluding warm-ups, concurrent reads and the optional diagnostic paths.
The full walks matched episode order across 21, 201 and 2,006 pages.
For a million episodes, the two payloads were 1.871 and 1.873 GB. JSON
representation of whole-second durations differs. At that size the database
exceeded VM RAM. The full walk includes disk and driver costs, and is a
single observation per server. The highest RSS sampled during those walks
was 625 MiB on Node and 342 MiB on Rust. Mixed throughput varied across
runs, especially on Node (260 and 433 requests/s).

### Playback write diagnostic

A second run on fresh copies used 10 warm-ups and 100 timed position writes
per process, each including five seconds of listening. This test ran in
fixed order and starts with a mixed batch. It is separate from the timings
above. All three final snapshots matched and Node could reload the optimized
database. [Raw position samples](position-latencies.csv) are in milliseconds.

| Million-episode fixture | Median | p95 |
|---|---:|---:|
| Node | 2.75 | 5.75 |
| Rust | 5.34 | 9.53 |
| Rust skipping the unrelated played and starred map copy | 3.26 | 11.69 |

The shortcut helped the median but did not close the gap. The worse tail
needs a repeat run with interleaved order and write/commit profiling before
adopting it. Both optimizations were optional in the prototype.

## Historical setup

Node 26 and Rust ran on a disposable Linux host. The benchmark used separate
copies of each synthetic seed. The [historical position test](position.json) also measured a
prototype-only variant that skipped copying unrelated state. The current
position test compares the two production servers.

## What the prototype exercised

- Axum and Tokio serve eight routes including health. A blocking worker serializes access to
  one rusqlite connection and the current state. The shared Rust core compiles
  filters and replays operations. The read transaction binds the page to both
  cursors, query scope, page size and time. Tokens are opaque and process-local.
- The fixture uses the actual Node migrations, catalogue triggers, FTS5 trigram
  index, state projection and operation format. Each feed has up to 350
  episodes with synthetic notes and URLs. Every thousandth episode contains
  a rare search term. The series spans ten years. A hundred items start in
  the queue. One in ten episodes, capped at 10,000, has a played or starred state.
- Both servers start on fresh copies. The Node fixture entry point uses
  the current Effect routes with the pairing gate disabled. No production
  credentials are passed. Feed checks are dated into the future. The Rust
  process requires the fixture marker and a throwaway file in a temporary
  benchmark directory. Both use WAL, FULL synchronous writes, a 64 MiB page
  cache target and 256 MiB mmap setting.
- Before timing, the harness compares decoded JSON for cursor reads, details,
  missing items, catalogue pages, filtered pages, text search, snapshots,
  incremental pulls and writes. It compares continuation presence and then
  exercises the next page and checks for a changed scope and a stale cursor.
- The write batch includes a duplicated operation, a star, queue insertion,
  move, cursor change, removal, playback position, listening time, played and
  unplayed marks. The harness retries the batch, checks the entry index,
  verifies an unsupported mixed batch rolls back, and reopens the Rust
  database with both servers to compare snapshots. These are representative
  cases, not exhaustive protocol conformance.

## Measurements

Each size runs Node, Rust, Rust, Node sequentially. Each process warms up
four requests per operation before 20 measured requests. The output pools
40 samples per server and reports the median and nearest-rank p95. HTTP
timings include loopback through the final byte without compression. JSON
parsing in the driver is outside individual request timings. Readiness is
spawn to the first successful health check. Warm RSS is sampled after the
last single-request workload using `ps` and includes mapped SQLite pages.
Readiness includes any OS page cache effects. RSS is a sample rather than a peak.

The mixed test runs four concurrent readers for 12 cycles each, rotating
through cursors, episode detail, incremental sync and a 500-change catalogue
page. A full walk runs once per implementation in order from cursor zero.
It includes client JSON decoding and hashing episode IDs in arrival order.
Both walks must return all episodes and subscriptions and match the episode
ID digest. This excludes client persistence, artwork and audio transfers,
network latency, TLS and authentication.

The count diagnostic times the existing Node SQL compiler's regular plan
and its all-subscribed shortcut on the same seed. The latter includes the
subscription check. A separate Rust process enables that optimization
for count queries only. Its All Episodes response must match Node with all
feeds subscribed and after unsubscribing one feed. The main comparison
uses the regular page query on both servers.

## Limits

The Rust implementation assumes a complete, unpruned operation log with
one writer. It handles only the nine operation variants above, limits
request bodies to 64 KiB and uses a subset of the production input checks.
It omits legacy protocol clients, pairing, WebSockets, conditional GET,
compression, background polling, backups, migrations, feed and media
handling, saved views, device registration and web serving. The production
Node stack does additional work including validation, HTTP middleware and
logging. SQLite compile-time options can differ. Measurements compare these two
implementations as run and cannot isolate the cost of Effect or TypeScript.
