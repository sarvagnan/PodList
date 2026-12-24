# Three experiments on the search index

We tried to shorten the first sync and to make common words quicker to find at 1,000,000 Episodes, all on SQLite (`pod-gwoe.13`, `.14`, `.15`). Measured on 24 December 2026.

| Experiment | Pass mark | Result | Verdict |
|---|---|---|---|
| **More work on the collecting threads** | A stage 20% shorter | Search index 38.5 → 29.0 s, with less memory | Kept |
| **SQLite's own threads for the ordinary indexes** | The same | 8.1 → 7.7 s with two helpers | Dropped |
| **Index while importing** | First sync 25% shorter, at most 10 MB more memory | 25% shorter and 1 MB more on the machine of the pass mark. Only 18% shorter with four CPUs | Kept, narrowly |
| **Index whole words** | Common word under 400 ms cold | The word list alone takes 202–2,893 ms to search cold | Stopped, no code |

**No real phone was measured.** See [what only a phone can show](#what-only-a-phone-can-show).

## How it was measured

- **Notes** are synthetic but realistic: a large vocabulary with common and rare words, links, English, German, French, Russian, Chinese and Japanese. They make a larger index than the notes of the [storage qualification](library-qualification.md), so don't compare the times.
- **Machines.** "Small" is a Boat VM with 2 CPUs and 4 GB of memory, "default" has 4 CPUs and 8 GB. The server for first syncs was another small VM next to them.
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

The number of threads therefore stays as it was: half the cores, at most four, and two on phones.

## Kept: collecting threads finish their runs

A collecting thread now also sorts what it collected and stores it in its temporary file. The writer only merges, encodes and writes.

| | Old | New | |
|---|---:|---:|---:|
| Default, cold, 3 rounds | 38.5 s (35.7–38.9) | 29.0 s (27.5–31.5) | −25% |
| Default, warm, 2 rounds | 37.7 s (36.5–38.9) | 30.3 s (29.3–31.4) | −20% |
| Small, one collector, cold, 3 rounds (earlier build) | 74.2 s (71.5–87.9) | 57.7 s (57.5–68.4) | −22% |
| Peak memory, default | 62–71 MB | 48 MB | |

**What gets worse.** The same writes happen in less time, so an edit meets one more often. With an edit every 20 ms and browsing on the default machine, 3 rounds:

| | Old | New |
|---|---:|---:|
| Index | 40.4 s | 33.1 s |
| Edit, half of them / 95th percentile | 0.1 / 1.3–1.4 ms | 0.1 / 2.3–2.7 ms |
| Edit, slowest | 33–48 ms | 40–122 ms |
| Reading a block, 95th percentile | 14–19 ms | 22–35 ms |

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

First sync of 1,000,000 Episodes on the phone path, with the settings of the phone library. Small machine, 5 rounds in pairs:

| | Old | New | |
|---|---:|---:|---:|
| Until everything is searchable | 96.7 s (93.8–107.0) | 72.5 s (62.7–73.1) | −25% |
| First Episodes on screen | 0.5 s (0.3–0.5) | 0.5 s (0.4–0.6) | |
| Peak memory | 79 MB (79–80) | 80 MB (79–81) | +1 MB |
| Written | 11.8 GB (11.2–12.3) | 10.4 GB (10.3–10.9) | −12% |

**On this machine it passes, but only just.** It is the one the pass mark was set for. The single pairs gave −41, −25, −24, −26 and −33%. In an earlier round the old code took 79.5 s and the new 67.3 and 64.2 s, only −15 to −19%.

**With four CPUs the phone path misses the mark.** 3 rounds each on the default machine:

| | Old | New | |
|---|---:|---:|---:|
| Phone path | 64.7 s (62.2–70.9) | 53.2 s (51.9–55.8) | −18% |
| Desktop path | 55.3 s (46.1–56.6) | 39.8 s (34.0–39.9) | −28% |

There the old code needed only 20–25 s for the index, so there was less to gain. The sync also can't be faster than the server, which took most of the time in all of these runs. How much a phone gains is therefore open.

**What gets worse:**

- **Saving the Episodes takes longer**, because it shares the CPU and the disk with the index: 65 → 70 s on the small machine, 44 → 52 s on the phone path of the default one.
- **Memory on desktops.** The Mac, Windows and Linux app's path collects on up to four threads, and peaked at 131–135 MB instead of 102–107 MB.
- **Edits during a first sync.** With 50 edits a second on the small machine, two rounds: the slowest took 1.25–1.28 s instead of 0.8–1.2 s, and 1 in 100 took over 111–158 ms instead of 132–149 ms. The whole sync still fell from 91 s to 59–64 s.
- **Common words right after the sync.** The most common word took 2.0 s (1.4–2.2) instead of 1.5 s (1.0–1.9). Probably the old code left all the notes in memory, because it had just read them. Rare words took the same.

**What stays the same.** Old and new code made the same Library of 100,000 Episodes on both paths: Episodes, order, counts, State and search results. FTS5 found the text of every Episode in its index after each of these:

- imports of 200,000 Episodes, killed 56 times at random moments, on both paths, some with edits and browsing
- 48 first syncs from the real server while it changed, restarted and lost connections
- 24 imports killed in one version and finished by the other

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
- **Memory.** The peak of 80 MB is from Linux. Android and iOS count and return memory differently.
- **Leaving the app.** iOS stops it soon afterwards. The index then goes on at the next start, which was only tested by killing the process.
- **How much is gained.** With a slow connection the sync waits for the server, and only the last step gets shorter.
