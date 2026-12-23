# Paired protocol 12 measurements

The production entry points used their normal access middleware. The harness created disposable device sessions through the Node access store and sent bearer credentials to both implementations. It only accepts temporary databases with the synthetic benchmark marker. The [retired prototype's measurements](experiment.md) include its historical latency samples and explain how that experiment differed from these runs.

Run from the repository root after installing the server workspace dependencies. Each full measurement needs room for a seed and two private copies. The million-episode seed is about 8 GiB. Use a private, disposable machine and keep other workloads idle. Both runners disable background duration probes because the synthetic audio URLs cannot resolve.

```sh
make -C packages/server-rust build
for size in 10000 100000 1000000
do
  seed=$(node packages/server-rust/bench/seed.mjs "$size")
  node packages/server-rust/bench/compare.mjs "$seed" --full > "paired-$size.json"
done

# Compare 100 timed playback-position writes on the production servers.
node packages/server-rust/bench/compare.mjs "$seed" --positions > positions.json
```

The runner cleans its copies and leaves each synthetic seed in a temporary directory. Use `--smoke` for a short check, optionally with `--full` to compare the catalogue walks. Pairing is always enabled. The older `--paired` flag remains optional. The machine for these samples was a fresh small Boat Linux x86-64 VM with two build jobs, 4 GiB RAM, Node 26.15.1, pnpm 12.18.0 and Rust 1.97.1. It had no inherited environment or snapshots. The benchmark used private loopback HTTP with identity encoding.

Each size first compares decoded responses, query ordering, paging, retry acknowledgements, entry indexes, persisted state and Node readback after Rust writes. The full catalogue walk checks the episode count and ordered ID digest. Numeric spelling, opaque validators and continuation bytes can differ. The differential integration suite separately checks operation tags and errors.

Measurements run in Node, Rust, Rust, Node order on fresh copies. Endpoint values pool two runs with four warmups and twenty measured requests per run. Mixed throughput is the median of two runs with four workers reading cursors, episode details, 100 recent operations and 500 catalogue changes. Each process performs one workload at a time. The first run of each server also downloads, decodes and hashes the entire catalogue. The walk is a single observation per server and includes disk I/O and harness overhead. The large database exceeds VM memory. Treat these as comparisons of these builds and fixtures only.

## Results

All times below are milliseconds except the full walk in seconds. Throughput is requests per second. Each link includes every sample, p95, machine details, walk digest and sampled process memory.

| Episodes | Server | Startup | All episodes | Search | Snapshot | Position | Mixed req/s | Full walk (s) |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| [10,000](bench10.json) | Node | 651.3 | 4.96 | 2.90 | 5.38 | 2.54 | 322.7 | 0.22 |
| [10,000](bench10.json) | Rust | 86.9 | 1.07 | 1.46 | 0.75 | 0.97 | 661.9 | 0.13 |
| [100,000](bench100.json) | Node | 601.4 | 19.42 | 3.30 | 24.90 | 2.22 | 343.2 | 7.62 |
| [100,000](bench100.json) | Rust | 80.7 | 0.95 | 2.18 | 3.56 | 1.02 | 798.1 | 6.20 |
| [1,000,000](bench1000.json) | Node | 747.3 | 171.17 | 15.98 | 33.84 | 2.48 | 332.5 | 99.47 |
| [1,000,000](bench1000.json) | Rust | 126.5 | 1.31 | 14.36 | 4.73 | 1.26 | 598.6 | 128.93 |

The million-episode walk took 129 seconds on Rust and 99 seconds on Node. Both returned the same ordered IDs across 2,006 pages. Sampled memory during those walks reached about 462 MiB for Rust and 648 MiB for Node. These single walks ran right after an 8 GiB copy without flushing it, and the table above predates the prefetch below. The controlled cold walks in the next section supersede them.

## Cold full catalogue walk

[walk.mjs](walk.mjs) isolates the walk. Each trial copies the seed, pairs a disposable bearer device, flushes the copy with `sync`, drops the kernel page cache, starts one production entry point and pages `/api/library/changes?limit=500` to the end. It records the ordered ID digest, server CPU time and bytes read from `/proc/PID`, device reads from `/proc/diskstats` and peak RSS. Every trial below returned the same 1,000,000 episodes in the same order (digest `7c4d7fb7…`) across 2,006 pages. Machine as above, a fresh small Boat VM on 21 December 2026, seed 8.3 GB.

```sh
seed=$(node packages/server-rust/bench/seed.mjs 1000000)
node packages/server-rust/bench/walk.mjs "$seed" --drop-caches --order rust,node,node,rust,rust,node > walk.json
python3 -I packages/server-rust/bench/walk-sql.py "$seed" id rowid par2 par4 par8
```

| Build | Order | Rust walk (s) | Node walk (s) | Rust / Node server CPU (s) | Read per walk | Rust / Node peak RSS (MiB) |
|---|---|---|---|---|---|---|
| [Before](walk-before.json) | N R R N | 98.2, 99.3¹ | 106.5, 106.2 | 10.0 / 16.0 | 4.97 GiB both | 455 / 582 |
| [Eager prefetch](walk-eager.json), superseded | R N N R R N | 28.4, 39.6, 33.8 | 104.1, 123.8, 129.8 | 16.8 / 22.2 | 4.97 GiB both | 440 / 588 |
| [Hedged prefetch](walk-hedged.json), replaced below | N R R N | 29.1, 31.9 | 113.1, 119.6 | 14.8 / 18.4 | 4.97 GiB both | 451 / 583 |

¹ A diagnostic `sqlite3` read overlapped this trial. CPU is the median over the listed trials. Node's walk times rose between sets with more CPU time for the same work. That points to noisy neighbours on the shared host, so compare servers within a set and read the ranges, not single values.

**Profile.** Both servers read the same 4.97 GiB, and CPU covered only 10–16 % of the walk. On this disk a cold sequential read ran at 1.9 GB/s, but single random 4 KiB reads managed about 8,800 per second (34 MiB/s). The seed inserts episodes, FTS rows, indexes and catalogue entries in one transaction, so episode pages are scattered. Each 500-episode page therefore needs about 650 mostly dependent 4 KiB reads. The [SQL-only diagnostic](walk-sql.jsonl) on the same seed matched this: the servers' query took 94.5 s without HTTP, so the Rust server added about 4 s. Reading the rows in rowid order took 95.4 s, so access order is not the limit. Touching the page's rows first from 2, 4 or 8 concurrent read-only connections took 57.0, 35.9 and 23.7 s, with the same digest. The original 129 s Rust walk was not reproduced under these controls. The likeliest cause is unflushed writeback from the copy made just before it.

**CPU.** One profiled walk with `--perf` (499 Hz, [top symbols](walk-perf.txt)) took 49 s under sampling. Unresolved kernel addresses, mostly I/O and page faults, took 38 % of samples. Most user time went to JSON string escaping (11 %), the ETag SHA-256 (6 %) and malloc (4 %). SQLite's own functions took a few percent. Serialization work is the next CPU cost, but CPU is not the limit for a cold walk.

**Change, since replaced by [the first sync change](#first-sync-without-the-shared-connection).** The Rust server hedged a large page's read. Once a page has at least 64 episodes, it runs the unchanged query in the request's own read transaction. If that query is still running after 2 ms, the page is treated as cold, and eight lazily opened read-only connections (`query_only`, 2 MiB page cache, no mmap) read the same rows in the IN list's sorted order, each taking every eighth ID. They discard the rows and stop as soon as the request's query finishes. The readers only warm the OS page cache, so contents, order, cursor, snapshot, conditional responses and access checks are unchanged. Reader errors are ignored. A unit test compares every page with and without prefetch. The median Rust cold walk fell from 98.8 to 30.5 s, about 3.2 times faster, and peak RSS did not increase. Node is unchanged.

The first, eager version always prefetched before the query. In a warm [paired run](compare.mjs) at 100,000 episodes it doubled SQLite work, and Rust `catalogue500` went from 2.7 and 4.7 ms to 5.7 and 5.9 ms over two runs each. The hedge removed that cost within noise. Over three alternating runs each in [warm-ab100.json](warm-ab100.json), the Rust `catalogue500` median was 2.84–3.65 ms hedged and 2.55–3.04 ms without prefetch. Mixed throughput was 770–934 and 837–986 requests per second. Node measured 6.5–8.8 ms and 417–486 requests per second in the same runs. A small cost under concurrent warm load cannot be ruled out at this noise level. The cost is up to nine short-lived threads on a slow page and eight more file descriptors.

## First sync without the shared connection

Measured on 23 December 2026 on an 8-core Apple M2 Mac that was also doing other work (load 4 to 11), not on the Linux machines above. The two builds ran next to each other on APFS clones of one synthetic database. The harness asked for six pages of 500 at a time with `Accept-Encoding: gzip`, as the client does, and dropped what it got. `/api/live/cursors`, one Episode read and one push ran every 20 ms beside it. Processor time varies with load and with the cores used. Instructions hardly vary.

| Episodes | Walk (s) | Server CPU (s) | Instructions (10⁹) | Sent (MiB) | Peak footprint (MiB) |
|---|---|---|---|---|---|
| 1,000,000 | 7.3–19.8 → 1.9–5.2 | 20.1–38.9 → 6.1–9.3 | 168–192 → 49–50 | 56.5 → 65.7 | 242–250 → 240–256 |
| 100,000 | 0.60–0.76 → 0.17–0.33 | 1.5–2.1 → 0.55–1.0 | 16.2–16.5 → 5.0–5.1 | 5.7 → 6.6 | 222–241 → 194–198 |
| 10,000 | 0.07–0.13 → 0.03–0.05 | 0.16–0.23 → 0.08–0.11 | 1.6 → 0.6 | 0.6 → 0.7 | 137–140 → 149–154 |
| 100,000, varied notes | 2.5–3.2 → 0.40–0.60 | 5.2–7.0 → 1.2–1.8 | 43.4–43.8 → 9.4 | 55.9 → 58.7 | 228–256 → 197–198 |

The first three databases repeat one text in every description, so they compress about 30 to 1. The last has notes of mixed length made from dictionary words and links, which is closer to real feeds.

During a walk of a million, the cursors and Episode reads took 19 to 52 ms at the median before and 0.35 to 1.0 ms after. Their 95th percentile went from 34–139 ms to 0.7–8.4 ms. A push took 18 to 39 ms and now takes 0.9 to 1.7 ms. Its live update took 25 to 71 ms and now takes 0.9 to 1.9 ms. A page with one change took 0.12 to 0.13 ms of processor time before and 0.08 to 0.10 ms after, and one with 63 changes 0.8 to 0.9 ms and 0.27 to 0.28 ms.

**Before.** Every page held the one shared connection while it read rows in the order of their ids, which is not the order they are stored in. When that was slow, eight more connections read the same rows again. The body was then hashed with SHA-256 and compressed with gzip at level 6 on the threads that serve every other request.

**Change.** Pages have their own read-only connections and at most three turns, so three full pages are read, written and compressed at once. The change log gives the ids. Looking up the first and the last tells which stretch of rowids holds the page, and that stretch is read in one go. The database's own page numbers, read from the B-tree's interior pages, only tell the operating system what to read ahead. SQLite still reads and checks every row. The JSON is written straight from the columns, the validator is XXH3-128, and gzip is libdeflate at level 1. The body is byte for byte what it was, from one snapshot. The first State pull is hashed and compressed off the shared connection too. With 100,000 played or starred Episodes it went from 492–517 ms to 59–105 ms.

**What sets the floor.** The aim was ten times less work, and this is not it: instructions fell 3.4 to 3.8 times at a million Episodes, 3.2 times at 100,000 and 2.8 times at 10,000, and 4.6 times with varied notes. For 100,000 Episodes, reading the rows through SQLite takes 1.3 × 10⁹ instructions and libdeflate at its fastest 2.4 × 10⁹, which is 3.7 of the 5.0 that are left. Going further needs one of these:

- A client that accepts zstd, which [the Rust clients now do](#zstd-instead-of-gzip).
- Pages kept compressed between Devices. That doesn't help the first Device, and needs invalidation.

**Costs.** gzip at level 1 sends 16 % more of the repeated text and 5 % more of the varied notes. Read-ahead that finds everything in memory already costs about 2 % more instructions.

**Fewer cores.** With two turns instead of three on the same Mac, a million took 3.2 s and 4.9 s of processor time, against 15.1 s and 23.3 s for the build before in the same pair. That stands in for a two-core server but isn't one. It has since run on small Linux machines for whole first syncs.

## zstd instead of gzip

Measured on 24 December 2026 on the same Mac at load 9 to 12, with 100,000 Episodes with varied notes, dates in no order and `Accept-Encoding: zstd, gzip`. The walk alone took six pages at a time, three rounds for each level. Unpacking was timed in one process on twelve of those pages, at load 5. The decoder is the C library's. The one written in Rust, `ruzstd`, took 2.3 ms at level 3.

| Coding | Server instructions (10⁹) | Server CPU (s) | Sent (MiB) | Unpacking a page (ms) |
|---|---|---|---|---|
| gzip 1, before | 8.8–9.1 | 1.3–1.7 | 54.8 | 2.7 |
| zstd 1 | 6.8 | 0.9–1.1 | 50.9 | 0.75 |
| zstd 2 | 6.9 | 1.0–1.2 | 45.5 | 0.8 |
| zstd 3, now | 7.5–7.6 | 1.1–1.3 | 44.4 | 0.85 |
| zstd 4 | 7.5 | 1.0–1.4 | 44.0 | 0.9 |
| zstd 6 | 21.0–21.4 | 2.4–3.0 | 42.6 | 0.85 |

On 10,123 Episodes of public feeds zstd 1 and 3 sent 15 % and 24 % less than gzip 1, so 3 is worth its cost. An import by the Rust client over a line of 100 Mbit/s and 30 ms, simulated without TLS, took 5.1 to 5.2 s with gzip and 4.4 to 4.5 s with zstd 3. On loopback the client's own saving decides, so the time stays the same within the noise: 1.3 to 1.5 s against 1.5 to 1.8 s at 100,000, and 56 to 61 s against 52 to 71 s at a million. The client ran 21.5 and 19.1 × 10⁹ instructions at 100,000. At a million the server sent 548 and 444 MiB. Small answers cost the same as with gzip. Pages and State carry a checksum, as gzip does. Other answers come from `CompressionLayer`, which adds none.
