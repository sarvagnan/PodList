# Three experiments on the search index

We tried to shorten the first sync and to make common words quicker to find at 1,000,000 Episodes, all on SQLite (`pod-gwoe.13`, `.14`, `.15`). Measured on 24 and 25 December 2026.

| Experiment | Pass mark | Result | Verdict |
|---|---|---|---|
| **More work on the collecting threads** | A stage 20% shorter | Search index 38.5 → 29.0 s on Linux, with less memory. On the Mac less than half the memory, but no clear gain in time | Kept |
| **SQLite's own threads for the ordinary indexes** | The same | 8.1 → 7.7 s with two helpers | Dropped |
| **Index while importing** | First sync 25% shorter, at most 10 MB more memory | 25–38% shorter and 1–4 MB more on the machine of the pass mark. Only 18% shorter with four CPUs | Kept |
| **Index whole words** | Common word under 400 ms cold | The word list alone takes 202–2,893 ms to search cold | Stopped, no code |

**No real phone was measured.** See [what only a phone can show](#what-only-a-phone-can-show).

## How it was measured

- **Notes** are synthetic but realistic: a large vocabulary with common and rare words, links, English, German, French, Russian, Chinese and Japanese. They make a larger index than the notes of the [storage qualification](library-qualification.md), so don't compare the times.
- **Machines.** "Small" is a Boat VM with 2 CPUs and 4 GB of memory, "default" has 4 CPUs and 8 GB, "large" 8 CPUs and 16 GB. The server for first syncs was another small VM next to them.
- **Rounds** alternate old and new code and reverse their order each time. Values are medians, with the range in brackets. "Cold" means that the page cache was emptied first.
- **These VMs vary a lot.** The same build took up to 50% longer in one run than in another. Only rounds next to each other count.

The scripts and raw results are in `podlist-grading/perf-10x/threads-import-words` in the main checkout, which git ignores.

## Where an index build spends its time

Several threads read the text and collect three-letter pieces. One thread writes, since SQLite allows only one writer. **The writer was the limit.** With one collecting thread on the default machine, a 50 s build kept it busy for 33 s. It waited for the collector for 13 s.

Old code, cold, in seconds and peak MB. Two rounds each:

| Collecting threads | Small | Default |
|---|---:|---:|
| 1 | 64 (62–66), 63 MB | 53 (50–55), 55 MB |
| 2 | 53 (50–56), 69 MB | 40 (39–41), 66 MB |
| 3 | 58 (57–59), 79 MB | 41 (36–45), 76 MB |
| 4 | 54 (49–60), 86 MB | 36 (31–42), 87 MB |
| 6 | | 37 (34–40), 116 MB |
| 8 | | 34 (30–38), 133 MB |

- **One collector:** waiting for text and the writer's own work limit it about equally.
- **Two to four:** the writer limits it. On two CPUs, more threads than cores gain nothing.
- **Six and eight** only cost memory, about 12 MB each.
- **On the Mac** (M2, warm) one, two, four and eight threads took 37–43, 25–30, 22 and 22–24 s. Other agents were using it, and the cold runs were too uneven to rank: 58 and 89 s for the same setting.

So more than four threads never pay. The old code used half the cores, at most four, and two on phones. Now it is half the cores and at most two on every platform, for [another reason](#kept-collecting-threads-finish-their-runs).

## Kept: collecting threads finish their runs

A collecting thread now also sorts what it collected and stores it in its temporary file. The writer only merges, encodes and writes. Each thread has 4 MB for its lists.

| Machine, collecting threads | | Old | New | |
|---|---|---:|---:|---:|
| Small, 1 (earlier build) | Cold, 3 rounds | 74.2 s (71.5–87.9) | 57.7 s (57.5–68.4) | −22% |
| Default, 2 | Cold, 3 rounds | 38.5 s (35.7–38.9) | 29.0 s (27.5–31.5) | −25% |
| | Warm, 2 rounds | 37.7 s (36.5–38.9) | 30.3 s (29.3–31.4) | −20% |
| | Peak memory | 62–71 MB | 48 MB | |

**On the Mac it isn't clearly quicker, but needs less than half the memory.** M2, cold, 3 rounds on a fairly quiet machine:

| | Old, 4 threads | New, 4 | New, 2 |
|---|---:|---:|---:|
| Index | 28.0 s (22.7–33.8) | 23.4 s (23.0–23.6) | 25.1 s (22.6–27.0) |
| Peak memory | 151 MB (139–164) | 106 MB (103–111) | 65 MB (64–66) |

**Two threads are the most now, also on desktops.** Four were quicker, but got in the way of everything else. Large machine, cold, with an edit every 20 ms and browsing, medians of 3 rounds:

| | Old, 4 threads | New, 4 | New, 2 |
|---|---:|---:|---:|
| Index | 73 s (57–145) | 36 s (33–50) | 50 s (42–61) |
| Reading a block, 95th percentile | 32 ms (25–35) | 89 ms (65–123) | 40 ms (40–78) |
| Edit, 95th percentile | 3.4 ms (2.3–4.5) | 7.6 ms (5.6–9.7) | 3.7 ms (3.3–7.0) |
| Edit, slowest | 48–95 ms | 71–89 ms | 33–117 ms |
| Peak memory | 105 MB | 102 MB | 65 MB |

With nothing else going on, the new code took 37 s with four threads and 48 s with two.

**What gets worse.** The same writes happen in less time, so an edit meets one more often. The same test on the default machine, two threads in both, 3 rounds with an earlier build:

| | Old | New |
|---|---:|---:|
| Index | 40.4 s | 33.1 s |
| Edit, half of them / 95th percentile | 0.1 / 1.3–1.4 ms | 0.1 / 2.3–2.7 ms |
| Edit, slowest | 33–48 ms | 40–122 ms |
| Reading a block, 95th percentile | 14–19 ms | 22–35 ms |

So the pass mark's "edits wait no longer" isn't met to the letter. Most of these waits are too short to notice, and such builds are rare now that an import indexes as it goes.

## Dropped: SQLite's threads for the ordinary indexes

After a first import SQLite makes four ordinary indexes. We never set [`PRAGMA threads`](https://www.sqlite.org/pragma.html#pragma_threads), so each is sorted on one thread. SQLite would allow up to eight helpers in every build we ship: that is the default, and no build changes it or forces temporary files into memory. This was read from the source and the build flags, not from shipped apps.

| Helpers | Small, cold, 6 rounds | Default, cold |
|---|---:|---:|
| 0 | 8.1 s | 3.6 s |
| 1 | 8.1 s | 3.2 s |
| 2 | 7.7 s | 3.1 s |
| 4 | | 2.9 s |

Sorting isn't the limit. Each of the four indexes reads the whole table again, 9 GB in all. Reading it once might help (`pod-gwoe.16`).

## Kept: the search index is made while Episodes arrive

After a first import, the app used to read all the notes again to index them. Now a second connection indexes Episodes shortly after they are saved, while the system still has them in memory. It uses the same code as before, so the index stays an ordinary FTS5 index and no migration is needed.

- **The newest Episodes always wait** until the import is over, because Kotlin and Swift take a Library back as soon as nothing waits.
- **While SQLite makes the ordinary indexes**, threads go on collecting but write nothing. SQLite would otherwise start again with an index.
- **On phones** one thread collects, with 3 MB for its lists.
- **The write-ahead log stays short.** SQLite only starts it again when nobody reads from it, and a collecting thread reads nearly all the time. Without help it grew to 600–680 MB on the phone path. Past 64 MB the index now stops its own threads for a moment and starts the log again.
- **On desktops** two threads collect. Four took 66 instead of 71 s on the large machine, but 182 instead of 130 MB.

First sync of 1,000,000 Episodes on the phone path, with the settings of the phone library. Small machine, 5 rounds in pairs:

| | Old | New | |
|---|---:|---:|---:|
| Until everything is searchable | 125.2 s (99.6–140.2) | 78.1 s (70.1–102.4) | −38% |
| First Episodes on screen | 0.5 s (0.4–0.6) | 0.4 s (0.3–0.7) | |
| Peak memory | 78 MB (77–79) | 82 MB (81–83) | +4 MB |
| Written | 12.1 GB (11.4–12.4) | 10.4 GB (10.3–11.1) | −14% |
| Largest log | 87 MB | 124 MB (101–210) | +37 MB |

**On this machine it passes.** It is the one the pass mark was set for. The single pairs gave −44, −40, −44, −27 and −12%. Before the log was kept short, five other pairs gave 96.7 → 72.5 s, −25%, and an earlier round only −15 to −19%. So expect about a quarter to a third, not 38%.

**With four CPUs the phone path misses the mark.** 3 rounds each on the default machine, before the log was kept short:

| | Old | New | |
|---|---:|---:|---:|
| Phone path | 64.7 s (62.2–70.9) | 53.2 s (51.9–55.8) | −18% |
| Desktop path | 55.3 s (46.1–56.6) | 39.8 s (34.0–39.9) | −28% |

There the old code needed only 20–25 s for the index, so there was less to gain. The sync also can't be faster than the server, which took most of the time in all of these runs. How much a phone gains is therefore open.

**What gets worse:**

- **Saving the Episodes takes longer**, because it shares the CPU and the disk with the index: 65 → 70 s on the small machine, 44 → 52 s on the phone path of the default one.
- **Memory on desktops.** The Mac, Windows and Linux app's path collects on two threads meanwhile, and peaked at 131–135 MB instead of 102–107 MB.
- **Edits during a first sync** wait about as long as before. While 500,000 Episodes came from memory, with 2 CPUs on the phone path, 95 in 100 edits took under 146–192 ms instead of 111–242 ms, and the slowest 0.6–0.9 s instead of 0.8–1.9 s. Reading a block was the same. An earlier build with a real server had a slightly longer slowest edit, 1.25–1.28 s instead of 0.8–1.2 s.
- **Temporary disk space.** The log was up to 123 MB larger, see above. With pages from memory instead of a server it was 132–188 MB.

**What stays the same.** Old and new code made the same Library of 100,000 Episodes on both paths: Episodes, order, counts, State and search results. FTS5 found the text of every Episode in its index after each of these:

- imports of 200,000 Episodes, killed over 200 times at random moments in all, 99 of them with the final code, on both paths, some with edits and browsing
- first syncs from the real server while it changed, restarted and lost connections. On an overloaded machine four runs with the final code hit the client's limit of 15 s. Only one of them was timed: there the test itself had held the page back for 16 s (`changing.mjs`, `pod-gwoe.17`)
- 24 imports killed in one version and finished by the other, before the log was kept short

## Stopped: an index of whole words

A search for a common word reads every note that may contain it, because the index only knows three-letter pieces. An index of whole words would know. To find text *inside* words as well, a search first has to go through the list of all words, and that had to take less than 50 ms.

**Realistic notes have too many words for that.** One million notes split at spaces gave 6.1 million different words, 2.4 million of them links: 301 MB. Searching only that list, on 8 CPUs:

| Words | List | Cold | Warm |
|---|---:|---:|---:|
| Split at spaces, one thread | 301 MB | 320–2,893 ms | 63–69 ms |
| Split at spaces, four threads | 301 MB | 202–229 ms | 44–59 ms |
| Only letters and digits | 27 MB | 33–82 ms | 5–24 ms |

The last row is a possible next step, but a different design. Chinese, Japanese and searches with punctuation would still need today's index. It would need a second index, a migration, and triggers in the Libraries that Kotlin and Swift lend to Rust. An older app wouldn't keep the new index up to date, so going back and forth between versions would mean building it again. Nothing of it was built.

## What only a phone can show

Phones got no higher limits from these numbers: two collecting threads at most, and one during an import. Before raising them, or relying on the gain, measure on an inexpensive Android phone and an older iPhone, with 100,000 Episodes or more:

- **Heat and battery.** The first sync now keeps two or three threads busy at once, for a shorter time. In one profiled run each it used 56 CPU seconds instead of 65. A phone may slow down when warm, so compare whole syncs, not the first minute.
- **Smooth lists and quick edits** while Episodes arrive, on slower storage. An edit that waits over a second would be a reason to index less at once.
- **Memory.** The peak of 82 MB is from Linux. Android and iOS count and return memory differently.
- **Leaving the app.** iOS stops it soon afterwards. The index then goes on at the next start, which was only tested by killing the process.
- **How much is gained.** With a slow connection the sync waits for the server, and only the last step gets shorter.
