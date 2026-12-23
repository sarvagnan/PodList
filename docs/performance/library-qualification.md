# Shared Library storage at 10,000, 100,000 and 1,000,000 Episodes

On 23 December 2026 we timed the shared Rust storage on synthetic Libraries and checked that crashes, a full database, upgrades, handover and offline edits lose nothing.

- **Nothing was lost.** Libraries that were new, upgraded or lent from Android held the same IDs, counts, order, state, cursor and downloads at all three sizes.
- **The title preview stays opt-in.** It helps only while a large new Library is being indexed, and it costs time and space permanently.
- **One search is slow.** With an empty page cache, the complete result for a common word takes 3.0 s at 100,000 Episodes and 30 s at 1,000,000, although its first rows appear within 0.2 s. A later change makes this about three to five times faster. See [reading matches ahead](#reading-matches-ahead).
- **Only the Rust core was tested.** Kotlin and Swift conversion code, real devices, interfaces and networks were not. See [what this does not show](#what-this-does-not-show).

## How it was measured

[library_qualification.rs](../../packages/core/examples/library_qualification.rs) runs the real `LocalDatabase`, migrations, list queries and `SyncClient` on generated Libraries. [qualify-library.sh](../../scripts/core/qualify-library.sh) runs its phases in order. Every row is synthetic: the titles, notes and dates of [server-fixture.mjs](../../apps/gpui/bench/server-fixture.mjs), 350 Episodes per Podcast, up to 3,000 Episodes with Played or Starred, a 100-Entry Playlist and 50 download records.

- The host was one disposable Boat VM: Ubuntu, two vCPUs of an AMD EPYC 9355P, 3.8 GB RAM and a virtual disk. It ran nothing else during these timings. The 1,000,000 database is larger than its memory. The VM has little memory and few cores, but each core is fast, so it does not stand in for a slow phone.
- The source was commit `649639dd`, with the harness added.
- Values are medians with the range in brackets: three runs at 10,000 and 100,000, two at 1,000,000. Runs rotated the order of the variants.
- Each phase was a new process. "Cold" means the page cache was emptied first.
- Import commits pages of 500 Episodes with search deferred, as the desktop client does. Generating the rows is excluded.
- During import and indexing a second connection read a block near the top of the list ten times a second. During indexing a third recorded an edit four times a second.

The [raw results](library-qualification-2026-12-23.jsonl) hold every phase. An earlier pair of 1,000,000 timings overlapped with a crash check through our own mistake. Those are excluded and were run again.

## A new Library

| | 10,000 | 100,000 | 1,000,000 |
|---|---:|---:|---:|
| First rows, from launch | 23 ms | 30 ms | 51 ms (28–75) |
| Import, commits only | 0.2 s | 3.9 s (3.5–4.5) | 54 s (53–55) |
| Indexing | 0.6 s | 8.3 s (8.3–8.7) | 106 s (101–112) |
| Reading a block during import, 95th percentile | 1.9 ms | 7.1 ms | 36 ms |
| Reading a block during indexing, 95th percentile | 40 ms | 11 ms | 57 ms (47–66) |
| Recording an edit during indexing, 95th percentile | 35 ms | 43 ms (42–65) | 77 ms (68–86) |
| Recording an edit during indexing, slowest | 35 ms | 62 ms (45–73) | 190 ms (140–240) |
| Database after indexing | 43 MiB | 451 MiB | 4.4 GiB |
| Written during import | 51 MiB | 1.2 GiB | 16.4 GiB |
| Peak memory during import | 55 MiB | 64 MiB | 75 MiB |

Import writes about four times the size of the finished database at 1,000,000.

Indexing did not stall browsing. The first read of each indexing run took far longer than the rest, because the cache was empty: 362 and 421 ms at 100,000 and 2.8 s at 1,000,000. After that no read took more than 25 ms at 100,000 or 79 ms at 1,000,000. These come from three extra runs that timed the first read separately.

## Opening and scrolling, cold

| | 10,000 | 100,000 | 1,000,000 |
|---|---:|---:|---:|
| First rows | 55 ms (49–64) | 215 ms (171–227) | 2.2 s (2.0–2.4) |
| Complete order, after the first rows | 33 ms | 478 ms (439–502) | 5.1 s (4.8–5.5) |
| Next block while scrolling down, 95th percentile | 0.4 ms | 1.2 ms | 1.7 ms |
| Block after a long jump, 95th percentile | 0.3 ms | 18 ms (15–35) | 27 ms (23–32) |

## Search, cold

| | 10,000 | 100,000 | 1,000,000 |
|---|---:|---:|---:|
| **Before indexing** | | | |
| Oldest title | 61 ms | 421 ms (356–458) | 3.1 s (3.1–3.2) |
| Common word, first rows | 39 ms | 80 ms (54–124) | 109 ms (85–134) |
| Common word, complete | 61 ms | 389 ms (362–510) | 3.8 s (3.6–4.0) |
| No match | 58 ms | 371 ms (358–416) | 3.6 s (3.6–3.7) |
| **Once indexed** | | | |
| Oldest title | 33 ms | 54 ms (51–55) | 281 ms (157–405) |
| Common word, first rows | 39 ms | 95 ms (63–139) | 150 ms (114–186) |
| Common word, complete | 66 ms | 3.0 s (2.2–3.5) | 30 s (29–32) |
| No match | 45 ms | 53 ms (43–167) | 126 ms (98–153) |

The common word is in one of every six Episodes. Completing its result cold is slower with the index than without it, by about eight times at both larger sizes. Repeated from a warm cache it takes 44 ms at 100,000 and 387 ms at 1,000,000. The next section explains why and what changed. Every other number on this page is from before that change.

## Reading matches ahead

The search index only finds candidates. The search must then read each candidate's row to check the whole word. It already did this in the order the rows are stored, but one at a time. At 100,000 Episodes the common word needed 17,072 separate reads of 4 KB, each waiting about 0.1 ms for the disk. A scan reads far more, 461 MB instead of 70 MB, but in one run that the system reads ahead.

So the publication index was not the cause, and covering it would not help: the notes have to be read anyway. Changing the sort or the index hint made no difference.

Eight extra read-only connections then read the same rows slightly ahead of the search. They only filled the system's cache. The search itself was unchanged and still decided every match, so the readers couldn't alter a result. They started only for a text search of the whole Library, and only if 16 sampled matches suggested that there were about 2,000 or more, that they were spread out, and that they were slow to read. Since then, [together.rs](../../packages/core/src/storage/together.rs) has replaced them: its connections share the search itself, and the numbers below are from before it.

These are medians of paired runs of the old and new code on one database, with the range in brackets. There were three pairs, or two for one match and no match at 1,000,000. The VM was the same type as above but a different machine, so compare only within this table.

| Complete result | Cold, before | Cold, after | Warm, before | Warm, after |
|---|---:|---:|---:|---:|
| **1,000,000, indexed** | | | | |
| Common word, 1 in 6 | 15.7 s (15.0–18.5) | 2.9 s (2.5–3.5) | 320 ms (291–388) | 350 ms (345–424) |
| One match, in notes | 85 ms (61–109) | 68 ms (54–83) | 4 ms | 6 ms |
| No match | 73 ms (65–80) | 70 ms (60–79) | 6 ms | 6 ms |
| **100,000, indexed** | | | | |
| Common word, 1 in 6 | 1.6 s (1.4–2.1) | 0.55 s (0.51–0.82) | 47 ms (44–53) | 63 ms (41–66) |
| Two words, 1 in 6 | 1.9 s (1.6–1.9) | 0.87 s (0.79–0.93) | 93 ms (93–97) | 94 ms (85–122) |
| "episode 77": the first word is everywhere | 332 ms (254–338) | 334 ms (267–394) | 171 ms (161–213) | 222 ms (143–222) |
| One match, in notes | 45 ms (36–48) | 46 ms (34–54) | 4 ms | 4 ms |
| No match | 46 ms (37–60) | 48 ms (33–61) | 5 ms | 4 ms |
| **100,000, 30% not indexed yet** | | | | |
| Common word, 1 in 6 | 1.0 s (1.0–1.1) | 0.45 s (0.44–0.45) | 78 ms (70–90) | 81 ms (75–92) |
| **100,000, older search index** | | | | |
| Common word, 1 in 6 | 1.6 s (1.5–1.7) | 0.39 s (0.38–0.46) | 37 ms (30–38) | 40 ms (34–43) |

- **The same results.** Old and new gave the same count in every pair. For the common word, separate runs also gave the same order at both sizes, and with the partly indexed and older Libraries.
- **First rows don't change.** They come from an earlier query: 76 ms before and 69 ms after at 1,000,000.
- **Warm searches cost slightly more**, a few milliseconds for the samples. The larger differences above are within the spread of the runs.
- **Other lists wait longer meanwhile.** The median read of a block during the search rose from 5 to 8 ms at 1,000,000 and from about 5 to between 15 and 22 ms at 100,000, for a much shorter time. The slowest took 63 ms.
- **Cancelling still works.** A cancelled search returned within 2 ms, twice.

The [raw results](cold-search-2026-12-23.jsonl) cover 45 before-and-after pairs (90 runs). The read counts, order, block and cancelling checks, and the comparisons below, came from throwaway programs whose output was not kept.

Alternatives for the common word at 1,000,000, one cold run each:

| | Cold | Repeated |
|---|---:|---:|
| Before | 22 s | 0.3–0.4 s |
| Eight readers (prototype) | 4.3 s | 0.45–0.48 s |
| Always scan | 2.6 s | 2.6–3.1 s |
| Memory-mapped database | 9.3 s | 0.3–0.4 s |

A scan is quickest once, but reads the whole database, which doesn't fit in memory here, so every repeat is slow. In another 100,000 test with words found only in notes, readers were faster for words in 1 of 3 to 1 of 48 Episodes. They were slower for a word in every second Episode, and for 538 matches or fewer. The limits above come from that.

Not covered:

- Phones, Macs and slow disks. The limits were chosen on this one kind of VM.
- A search with other filters, such as one Podcast or Unplayed, and the number of matches on its own. Neither uses the readers.
- The rows of a Podcast whose name matches, and Episodes still waiting for the index. They are read as before.
- The server's search, which has its own query.

## Upgrades

"Older Rust" is a Library from before the compact search index. "Lent from Android" has Android's tables and handover record. Both shapes were made with SQL from a finished Library.

| Cold | 10,000 | 100,000 | 1,000,000 |
|---|---:|---:|---:|
| Older Rust: open, including migrations | 60 ms (30–78) | 295 ms (256–302) | 2.6 s (2.4–2.8) |
| Older Rust: first rows, from launch | 111 ms (69–170) | 503 ms (455–525) | 4.6 s (4.4–4.8) |
| Lent from Android: open, including migrations | 54 ms (24–133) | 212 ms (163–433) | 2.7 s (2.3–3.0) |
| Lent from Android: first rows, from launch | 69 ms (38–165) | 298 ms (226–710) | 3.6 s (3.5–3.7) |

Neither upgrade rebuilds the search index. Afterwards searches behaved as in a new, indexed Library, including the slow common word (28 s and 29 s at 1,000,000, before matches were read ahead).

## The title preview

The `title-preview` build keeps a second search index of titles, so that an old Episode can be found by title before the full index is ready. We compared three builds:

- **None:** the default.
- **Preview:** the prototype.
- **Narrow scan:** a cheaper idea. The row that already marks an Episode as waiting also holds its title, and search scans those. Nothing is left once indexing ends.

| | 10,000 | 100,000 | 1,000,000 |
|---|---:|---:|---:|
| **Oldest title before indexing, first result, cold** | | | |
| None | 61 ms | 421 ms (356–458) | 3.1 s (3.1–3.2) |
| Preview | 54 ms | 52 ms (50–77) | 123 ms (116–130) |
| Narrow scan | 45 ms | 344 ms (183–356) | 2.1 s (1.4–2.7) |
| **The same, warm** | | | |
| None | 29 ms | 154 ms (123–158) | 2.8 s (2.2–3.5) |
| Preview | 15 ms | 15 ms | 102 ms |
| Narrow scan | 13 ms | 23 ms (18–45) | 794 ms (604–984) |
| **Import, commits only** | | | |
| None | 0.20 s | 3.9 s (3.5–4.5) | 54 s (53–55) |
| Preview | 0.24 s | 4.1 s (4.0–4.8) | 61 s (58–64) |
| Narrow scan | 0.18 s | 4.0 s (3.7–4.1) | 59 s (53–66) |
| **Adding 1,000 Episodes later** | | | |
| None | 90 ms | 771 ms (754–924) | 1.9 s (1.7–2.2) |
| Preview | 82 ms | 1.1 s (0.9–1.1) | 2.9 s (2.6–3.2) |
| Narrow scan | 69 ms | 886 ms (616–1,100) | 2.2 s (1.5–2.9) |
| **Permanent title index** | | | |
| Preview | 0.3 MiB | 2.7 MiB | 27 MiB |

Full indexing took about the same time in all three. An open, idle connection used no measurable CPU and wrote nothing for three seconds in any of them.

An upgraded Library has no preview. Adding one took 0.06 s, 0.7 s and 8.0 s, in batches that held the write lock for at most 215 ms. It would almost never be used: search consults the preview only while Episodes wait for the full index, and an upgraded Library that was already indexed has none waiting.

**Decision: keep it opt-in.** The gain is real at 1,000,000 Episodes, 3.1 s down to 0.12 s, but it lasts only for the first indexing, under two minutes here, and matters only when no server can answer. At 10,000 there is almost no gain. In return, additions to a large Library stay slower and the index is never removed. The narrow scan leaves nothing behind but is still 2.1 s cold at 1,000,000.

Reconsider if the preview is dropped as soon as the full index is ready, which would remove its permanent cost. We did not build that.

## Whether anything is lost

Each check compares digests of the Podcasts, Episodes, order, counts, state, Playlist, cursor, downloads, unsent edits and several searches with those of a Library that was never interrupted. Indexing is killed while edits are being recorded, so there the unsent edits are expected to differ and are left out.

| Check | 10,000 | 100,000 | 1,000,000 |
|---|---:|---:|---:|
| Import killed, then resumed | 9 kills | 6 kills | 1 kill |
| Indexing killed, then resumed | 9 kills | 4 kills | 2 kills |
| Older Rust upgrade killed, then resumed | 10 kills | 9 kills | 1 kill |
| Lent Android upgrade killed, then resumed | 13 kills | 8 kills | not run |
| No space left, while adding Episodes and while upgrading | passed | passed | not run |
| Lent to Rust and taken back, twice | passed | passed | not run |
| Three clients edit offline, crash and reconnect | passed | passed | not run |

All passed. Kills are `SIGKILL` over two runs at the smaller sizes and one at 1,000,000. They landed at several points in the migrations, before, between and after recorded steps.

In the offline check, three Libraries in the shape of a Rust, an Android and a converted Apple client recorded 57 edits, were killed and reconnected. Requests failed before and after the server acted on them, and 12 answers were lost that way. 700 Episodes arrived meanwhile. All three ended with the same contents, no unsent edits and their downloads intact.

As a control we saved the cursor before its Episodes on purpose. The import check failed three times out of three.

### With the uncommitted core

The timings above are for commit `649639dd`. The core was being changed in the working tree at the same time, including its sync client, first merge and database code. We ran the same checks on a copy taken at 03:20 UTC on 23 December. All seven passed at 10,000 and 100,000, with 21 and 15 kills. The library, storage, sync, migration and conformance tests that need no desktop features also passed there. We did not time that copy, and later changes are not covered.

## What this does not show

- **Platform code.** The Android and Apple shapes and the return to Kotlin are SQL written to match those clients. Neither Kotlin nor Swift ran. The cost of converting an Apple Library is measured separately under `pod-ya2s.26`.
- **Devices.** No phone, tablet, Mac or slow disk was used. Memory limits and storage speed on phones are unknown.
- **Interfaces and networks.** Times are for storage only. Nothing was drawn, and the server ran inside the test process.
- **Power loss.** Killing a process does not lose writes the system has already accepted. A power cut can.
- **A disk that is really full.** The checks cap the size of the database instead, which gives the same SQLite error but still lets its log grow.
- **Idle cost in a running app.** Only an open connection was watched, for three seconds.

## Running it again

```bash
scripts/core/qualify-library.sh check /path/to/new-dir 10000
scripts/core/qualify-library.sh measure /path/to/new-dir 100000 results.jsonl 1
```

Both create the directory and remove it. A 1,000,000 measurement took about 27 minutes on this VM and needs about 18 GB of disk. Page caches are emptied only on Linux with passwordless `sudo`; elsewhere those phases are labelled warm.
