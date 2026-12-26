# Is SQLite the reason PodList is slow, and should something replace it?

Research, 24 December 2026. Reading only: nothing was built or run for this page. Our numbers come from the records of recent work. Everyone else's come from their own documents, read on that day.

## Short answer

**How much of the slowness comes from choosing SQLite? A minority of it.** Most of the slow operations were slow because of how we used it, and got 2 to 200 times faster on the same engine. Three costs do belong to SQLite:

- FTS5 builds its index on one thread. We now write its segments ourselves.
- Inserting in random order into several indexes rewrites the same pages again and again. We now build the indexes at the end.
- Only one connection can write at a time. This one remains: an edit can wait up to about 0.7 s on a Mac, and 5 s on a slow VM, while an index is built at 1,000,000 Episodes.

No single percentage is honest, because no run separates engine, disk, network and JSON for a whole sync.

**Is there something lighter, faster or more efficient? Not for the whole store.** No candidate offers our combination of small durable writes, sorted pages, substring search, two processes, phones and a browser. DuckDB is built for analysis, is many times larger, and its own guidance asks for at least 125 MB of memory per thread.

**Recommendation: keep SQLite and use it differently.** Two experiments looked worth running first, and [both have been run since](search-index.md). Collecting the search index while Episodes are imported made the first sync 18–38% shorter on Linux VMs, and is in the code. Indexing whole words, so that common searches needn't read the notes, failed: realistic notes have too many different words.

## Where the time went

Conditions differ, so compare only within a row. "Mac" is an M2 with other work running. "Boat" is a small two-CPU Linux VM. All Libraries are synthetic. The cause column is this page's judgement from the recorded profiles. Raw output is in `podlist-grading/perf-10x` and `podlist-grading/shared-library` in the main checkout, which git ignores.

| Operation at 1,000,000 | Before → after | Where the cost came from | Source |
|---|---|---|---|
| One star edit, Mac | 173 → 0.9 ms | **Our use.** Every edit read and rewrote all Played and Starred state | pod-ya2s.51 |
| First rows, cold, Mac | 1,365 → 42 ms | **Our use.** It read 193 MB, now 5 MB | pod-gwoe.3 |
| Complete order, cold, Mac | 4,555 → 294 ms | **Both.** One SQLite connection waits for each page. Several connections now share the read; the bytes are the same | pod-gwoe.3 |
| Search for a word in 1 of 6 Episodes, cold, Mac | 3,081 → 1,370 ms | **Our use**, mostly. Our index only finds candidates, so 2.6 GB of notes are read to check them | pod-gwoe.3 |
| The same search, warm | 436 → 188 ms | As above | pod-gwoe.3 |
| Rare word before indexing, cold, Mac | 12.5 → 2.3 s | **Our use and the disk.** Without an index, 4.2 GB must be read | pod-gwoe.3 |
| Build the search index, Mac, warm / cold | 61 → 3.7 s / 71 → 10 s | **Engine.** FTS5 used one thread and merged repeatedly. The cold run is now limited by reading 4.3 GB | pod-gwoe.1 |
| Save the catalogue, phone path, Mac, pages from memory | 148 → 21 s, 80 → 7 GB written | **Engine and our use.** Random ids and dates in four B-tree indexes, one transaction per page | pod-gwoe.10 |
| Server sends the catalogue, Mac | 7–20 → 2–5 s | **Something else**, mostly. Of 5.0 G instructions left per 100,000, SQLite reads are 1.3 G and gzip 2.4 G | pod-gwoe.4 |
| Convert an Apple Library / take it back | 167 → 16 s / 45 → 1–4 s | **Our use.** Row-by-row copying. Now limited by the disk | pod-ya2s.26 |
| Whole first sync, near, Boat, phone path | 215 → 136 s | **Mixed**, see below | pod-gwoe.5 |

Two problems at the edge of the engine were also ours:

- **The Android log that grew to 1 GB** (pod-ya2s.62). Every change made each open screen count all Episodes inside a read transaction. SQLite can't restart its log [while a reader still needs it](https://www.sqlite.org/wal.html). The count is the fault.
- **Slower lists on Android and Mac with the shared Library** (pod-ya2s.58, pod-ya2s.47). Each list opens a new connection with an empty cache, and no index covers a sort by length. A View by length went from 2.5 to 33 ms on the Mac at 100,000.

The full-disk message in pod-ya2s.59 is about wording, not speed.

**In the browser there is nothing to fix today.** `packages/core-wasm` is built [without the storage feature](../../packages/core-wasm/Cargo.toml) and saves nothing. The web client is [online-only](../adr/0011-a-client-per-platform-and-an-online-only-web-client.md). It opens SQLite on OPFS only once, to [send what an old installed PWA still holds](../../packages/web/src/platform/localDbWorker.ts). The spike measured 0.5–22 ms per View query at 20,000 Episodes on an Android emulator (pod-q65.3). Nothing was measured there at 100,000 or 1,000,000.

### What is still slow

1. **The first sync.** On Boat at 1,000,000, phone path near the server, the catalogue took 72 s and the search index 64 s. From a simulated home connection the whole took 188 s. The Mac saves the same number of Episodes in 21 s when pages come from memory, so the VM's disk and CPU, the server and the network make up much of the rest. Indexing now happens [during the import](search-index.md): 125 → 78 s for the whole on a similar VM, with more realistic notes.
2. **Common-word search**, 1.4 s cold on the Mac and 0.8–2.0 s right after a sync on Boat.
3. **Edits during index builds.** The longest wait was 652–660 ms on the Mac and 4,960 ms on Boat, with edits arriving without a pause (pod-gwoe.10, pod-gwoe.5).
4. **Libraries made by Kotlin or Swift** keep their keys during an import: 72 s and 46 GB written, against 21 s and 7 GB (pod-gwoe.10).
5. **Saving on Android** took three times as long as the same code on Linux. The cause isn't known (pod-gwoe.9).

**No real phone has been measured.** Every phone figure here comes from an emulator, a simulator, or phone settings on a Mac or VM.

## The candidates

### Ruled out by one fact

| Candidate | The fact |
|---|---|
| **RocksDB** 11.14 (Dec 2026) | [Several processes can't write to one database](https://github.com/facebook/rocksdb/wiki/RocksDB-FAQ). It is also a key-value store, so queries, indexes and search would be ours to write |
| **fjall** 3.1.13 (Oct 2026) | A database [may not be opened by separate processes](https://github.com/fjall-rs/fjall#multithreading-async-and-multiprocess), not even to read |
| **LMDB** through heed 0.23.1 (Nov 2026) | Its header warns against [suspending a process with an active transaction](https://github.com/LMDB/lmdb/blob/mdb.master/libraries/liblmdb/lmdb.h), which phones do all the time. It also maps the whole file into memory |
| **libSQL** | Its makers say Turso Database [replaces it as their intended direction](https://github.com/tursodatabase/turso#faq) |
| **HC-tree**, SQLite's experimental backend | [No recovery from a power failure](https://sqlite.org/hctree/doc/hctree/doc/hctree/index.html), one process only, no Windows |
| **cr-sqlite** | A sync tool, not a faster store: [inserts are 2.5 times slower](https://github.com/vlcn-io/cr-sqlite#perf). Last stable release [January 2024](https://github.com/vlcn-io/cr-sqlite/releases) |

### The serious ones

| | SQLite (now) | DuckDB 2.0.1 | Turso Database 0.8.4 | redb 5.0.1 | Tantivy 0.27, beside SQLite |
|---|---|---|---|---|---|
| **What it is** | SQL, row store | SQL, column store for [analysis](https://duckdb.org/why_duckdb) | SQLite [rewritten in Rust](https://github.com/tursodatabase/turso) | [Key-value store](https://github.com/cberner/redb), no queries | [Search library](https://github.com/quickwit-oss/tantivy) only |
| **iPhone, Android** | In use | Swift package; Android is [experimental](https://duckdb.org/docs/2.0/dev/building/android) | [React Native package](https://github.com/tursodatabase/turso/tree/main/bindings/react-native) for both; no statement for plain Rust | Pure Rust; no statement found | [Lists Linux, macOS and Windows](https://github.com/quickwit-oss/tantivy#getting-started) |
| **Browser, saved to OPFS** | [Yes](https://sqlite.org/wasm/doc/trunk/persistence.md); from Rust through [sqlite-wasm-rs](https://github.com/Spxg/sqlite-wasm-rs), one thread | [Yes](https://duckdb.org/docs/2.0/clients/wasm/instantiation), needs an explicit `CHECKPOINT` to save | WebAssembly yes, but [no text search there](https://github.com/tursodatabase/turso/blob/main/docs/manual.md) | We would write the storage backend | No statement found |
| **Size** | [590–750 KB](https://www.sqlite.org/footprint.html) without FTS5 (SQLite, 2023); WebAssembly [0.9 MB](https://data.jsdelivr.com/v1/packages/npm/@sqlite.org/sqlite-wasm@3.55.0-build1?structure=flat) | Shared library [19 MB compressed](https://github.com/duckdb/duckdb/releases/tag/v2.0.1) for Mac arm64; WebAssembly [36 MB](https://data.jsdelivr.com/v1/packages/npm/@duckdb/duckdb-wasm@1.33.1-dev57.0?structure=flat) | WebAssembly [11.6 MB](https://data.jsdelivr.com/v1/packages/npm/@tursodatabase/database-wasm@0.8.4?structure=flat) | No figure found | No figure found |
| **Memory** | 20 MB peak importing 1M (ours, Mac, phone path) | [At least 125 MB per thread](https://duckdb.org/docs/2.0/guides/performance/environment) | No figure found | No figure found | Writer takes [at least 15 MB per thread](https://github.com/quickwit-oss/tantivy/blob/main/src/indexer/index_writer.rs) |
| **Small writes** | 0.9 ms an edit (ours) | Durable, but [advises against many single inserts](https://duckdb.org/docs/2.0/data/insert) | Like SQLite; several writers at once only in a mode it [calls experimental](https://github.com/tursodatabase/turso/blob/main/COMPAT.md) | Good, see below | Wrong tool; commits in batches |
| **Bulk load** | 21 s for 1M (ours, Mac) | Its strength, [without indexes](https://duckdb.org/docs/2.0/guides/performance/indexing) | No trustworthy figure | 1.6 times SQLite in its own test | Several threads |
| **After a crash** | [Safe](https://www.sqlite.org/pragma.html#pragma_synchronous); our NORMAL setting can lose the last commits in a power cut | Transactions are ACID | Asks for [independent backups until 1.0](https://github.com/tursodatabase/turso#faq) | [Safe by default](https://github.com/cberner/redb/blob/master/docs/design.md) | Commits are atomic, but not together with SQLite's |
| **Two processes** | Yes | [One writer process, or many readers](https://duckdb.org/docs/2.0/connect/concurrency), without its server protocol | [Experimental, not production ready](https://github.com/tursodatabase/turso/blob/main/docs/manual.md) | [Yes](https://github.com/cberner/redb/blob/master/CHANGELOG.md), in a mode chosen at opening | [One writer process](https://github.com/quickwit-oss/tantivy/blob/main/src/directory/directory_lock.rs) |
| **Substring search** | FTS5 trigram | [Words only](https://duckdb.org/docs/2.0/core_extensions/full_text_search); otherwise a scan | [Own index with 2–3 letter pieces](https://github.com/tursodatabase/turso/blob/main/docs/manual.md), experimental. [No FTS5](https://github.com/tursodatabase/turso/blob/main/COMPAT.md) | None | Letter pieces, but [without positions](https://github.com/quickwit-oss/tantivy/blob/main/src/tokenizer/ngram_tokenizer.rs), so matches need checking, as now |
| **Sorted pages** | Covering indexes | Its indexes [don't help sorting](https://duckdb.org/docs/2.0/guides/performance/indexing) | As SQLite | We would keep every index by hand | Not applicable |
| **File format** | [Stable, with a promise to stay readable](https://www.sqlite.org/lts.html) | [Changed with 2.0](https://duckdb.org/docs/2.0/internals/storage); older versions can't read new files | SQLite's | Declared stable; [v2 files need an upgrade step](https://github.com/cberner/redb/blob/master/CHANGELOG.md) | Can be rebuilt |
| **Licence** | [Public domain](https://www.sqlite.org/copyright.html) | MIT | MIT | MIT or Apache 2.0 | MIT |
| **Cost to move here** | None | Every query, trigger, migration and both handovers; a second copy of the file meanwhile | Search, custom functions and some statements | All of storage, including a query layer | A second index to keep in step |

### DuckDB

It is the wrong shape for this app, for reasons in its own documents:

- **Lists.** We show sorted pages of 50 rows, and DuckDB's indexes don't speed up sorting. Automatic min-max ranges help only [when rows are stored in roughly that order](https://duckdb.org/docs/2.0/guides/performance/indexing). Ours arrive in no order.
- **Edits.** Changing an indexed column [rewrites the whole row](https://duckdb.org/docs/2.0/sql/indexes), notes included.
- **Memory.** Index memory [isn't released under pressure](https://duckdb.org/docs/2.0/guides/performance/indexing).

It could well beat us at one thing: scanning all notes for a common word, because it compresses columns and scans on several threads. That would mean a second copy of the notes and a large library in every app, to improve one search.

### Turso Database

This is the one to watch, because it reads SQLite files and is building [several writers at once](https://github.com/tursodatabase/turso#features-and-roadmap), which is our remaining engine limit. Not now:

- It isn't 1.0. Text search and use by several processes are both marked experimental.
- `WITHOUT ROWID` tables, which we use for `episode_totals`, are [insert-only and experimental](https://github.com/tursodatabase/turso/blob/main/COMPAT.md).
- It [doesn't support SQLite and Turso on one file at once](https://github.com/tursodatabase/turso/blob/main/COMPAT.md). Kotlin and Swift reach the Library through our bundled SQLite today, so they would have to move at the same moment.

**Look again when** it reaches 1.0 with text search and several processes no longer experimental.

### redb

It is the best of the key-value stores for us: several processes may write, and nothing above rules it out. The only comparison found is [its author's own](https://github.com/cberner/redb#benchmarks), on a Ryzen 9950X3D desktop with a fast NVMe drive. It says nothing about phones:

| | redb | SQLite |
|---|---:|---:|
| Bulk load, keys a second | 608,000 | 386,000 |
| Single durable writes a second | 1,110 | 142 |
| Random reads a second | 1,180,000 | 370,000 |
| File size before / after compacting | 4.00 GiB / 651 MiB | 1.10 GiB / 562 MiB |

The gains are real for keys and values. But our edits already take under 1 ms, and the bulk load gains 1.6 times at best. In return we would write and maintain filters, sorting, counts, text search and migrations. Free space on phones also speaks against it.

## SQLite features we don't use

We bundle SQLite [3.54.1](https://www.sqlite.org/changes.html). Version 3.55.0 came out on 7 December 2026.

| Option | Verdict |
|---|---|
| **Version 3.55.0** | Take it in the normal course. Its [release notes](https://www.sqlite.org/changes.html) name faster `LIKE` and partial indexes that can cover a query. No figures are given |
| **Page size** | Done: 16 KB. It halved import time against 4 KB at 1M (pod-gwoe.5), but small edits write 1.5–4 times the bytes |
| **Memory mapping** | Tried: 9.3 s, against 4.3 s for [parallel readers](library-qualification.md#reading-matches-ahead). An I/O error [crashes the app](https://www.sqlite.org/mmap.html) instead of returning an error |
| **BEGIN CONCURRENT** | Aimed at our edit waits, but [only on a branch](https://github.com/sqlite/sqlite/blob/begin-concurrent/doc/begin_concurrent.md) that follows the main code (last merge 22 December 2026). It isn't in [released SQLite](https://www.sqlite.org/lang_transaction.html). Commits still take turns |
| **WAL2** | [Also a branch](https://github.com/sqlite/sqlite/blob/wal2/doc/wal2.md). It stops the log from growing without limit, but no ordinary SQLite can open such a file. `log_keeper.rs` and fixing pod-ya2s.62 do the job |
| **STRICT tables** | [Type checking](https://www.sqlite.org/stricttables.html), not speed |
| **WITHOUT ROWID** | Best for rows [under a twentieth of a page](https://www.sqlite.org/withoutrowid.html). Wrong for `episode`, which holds notes. Possible for `episode_state` and `entry_index`, which aren't slow |
| **External-content FTS5, `detail=none`** | In use, with `columnsize=0` |
| **Contentless FTS5** | Saves nothing more, as our index already [stores no text](https://www.sqlite.org/fts5.html#external_content_and_contentless_tables) |
| **`detail=full`** | Would find exact text without reading notes, but the index was 13 times larger on [our 10,000 synthetic rows](../../apps/gpui/README.md) (38.4 against 3.0 MB). SQLite's own [email test](https://www.sqlite.org/fts5.html#the_detail_option): 743 against 134 MiB |
| **`detail=column`** | Same checking as now, in a larger index |
| **Another tokenizer** | Whole words failed, see [experiment 2](search-index.md#stopped-an-index-of-whole-words) |
| **Session extension** | [Records changes](https://www.sqlite.org/sessionintro.html) for sending elsewhere. We have our own operations and it leaves out virtual tables such as FTS5 |

## Recommendation

1. **Keep SQLite as the only store on every client and the server.**
2. **Fix the known misuse first.** It needs no research: keep one or two read connections open per Library and add a length index (pod-ya2s.58), stop counting every Podcast on each change (pod-ya2s.62), and let Rust create new Libraries on Android and Apple so imports get the fast path.
3. **Experiments 1 and 2 are done**, see [their results](search-index.md). Common words are still slow, so experiment 3 or a smaller word index is the next decision.
4. **Measure one real, inexpensive Android phone and one older iPhone** before any further engine decision. The largest gap in this page is there.

## The smallest experiments that could prove this wrong

Use the existing harnesses and synthetic Libraries with realistic notes. Give every engine the same durability: our Rust Libraries use `synchronous=NORMAL` and the lent ones `FULL`, and SQLite on Apple doesn't ask the drive to flush its own cache [unless told to](https://www.sqlite.org/pragma.html#pragma_fullfsync).

| | Build | Compare with | Changes the decision if |
|---|---|---|---|
| **1. Index while importing** ([done, kept](search-index.md)) | Collect the trigrams of each page while its text is in memory, and write segments as `search_index.rs` does, instead of reading 4 GB again afterwards | Boat 1M, phone path near: 72 + 64 = 136 s, 84 MB peak, 13.5 GB written | Total falls by 25% or more with at most 10 MB more memory: build it. Otherwise drop it |
| **2. Index whole words** ([done, dropped](search-index.md#stopped-an-index-of-whole-words)) | An FTS5 table of words split at spaces, `detail=none`, plus a search over its list of words. A prototype used half the CPU and 277 instead of 620 bytes an Episode (pod-gwoe.3), on 20,000 synthetic rows | Mac 1M: common word 1,370 ms cold and 188 ms warm; rare word about 30 ms | Common word under 400 ms cold and rare word no slower: build it. If real notes make the word list too long to search in 50 ms, go to 3 |
| **3. Tantivy for search** | A command-line program that indexes the same rows by three letters and by whole words, and checks its matches against SQLite's | Index 3.7 s warm and 10 s cold, 24 MB peak; searches as in 2; app size on Android arm64 | At least 3 times faster than the best of 1 and 2, within 1.5 times the memory. It must also recover from a kill between the two commits |
| **4. BEGIN CONCURRENT** | Compile the branch in place of the bundled SQLite and let edits run during index builds | Longest edit wait 652–660 ms at 1M on the Mac | Longest wait under 50 ms with no failed builds. It may fail at once: building an index changes the schema, which every transaction reads. Shipping a branch would still need the owner's decision |
| **5. redb as the store** | Import 1M Episodes with two sorted indexes, star one, read the first 50 rows. No search | 21 s and 7 GB for four indexes, 0.9 ms an edit, 42 ms first rows, 2.4 GB file | At least 3 times faster to import and a file at most 1.3 times as large. Less can't repay a new query layer |
| **6. DuckDB for text scans** | Load the notes into DuckDB 2.0 and count a common word, with 2 threads and a 256 MB limit | 1,370 ms cold, 188 ms warm, 43–47 MB peak | Under 300 ms cold within that limit. Even then only as a search copy on desktops |

Turso needs no experiment yet: our schema can't be created there, because it has no FTS5.

## What could not be confirmed

- **Phones.** No trustworthy storage figure was found for any candidate on a phone, and we have none of our own from a real device.
- **The exact share of SQLite in a whole sync.** It would take one profiled run that separates engine, disk, JSON, network and waiting.
- **App size and memory** for redb, Tantivy and Turso on phones. DuckDB's sizes are its full release builds; a trimmed one would be smaller.
- **The WebAssembly size for DuckDB** is from npm's default version, 1.33.1-dev57.0. Its documents call 2.0.1 the current client.
- **Turso's documents disagree.** Its manual says there are no triggers or savepoints, while its compatibility list says triggers work. This page follows the compatibility list.
- **redb's benchmark settings for SQLite.** We didn't check them, so treat its SQLite column as the author's.
- **Real show notes.** Ours are synthetic, with a small vocabulary. Experiments 1 and 2 used richer ones, but those are synthetic too.
