# Moving a large Apple Library to Rust and back

We measured what `SharedLibraryHandoff` costs when it converts an Apple Library for Rust and takes it back with edits (`pod-ya2s.26`). These are single runs on 23 December 2026, on a Mac with an M2, 8 cores and 24 GB of memory, with the final Mac core of that day.

| | 90,000 Episodes | 1,000,000 Episodes |
| --- | ---: | ---: |
| Conversion, no edits possible | 6.0 s | 2 min 56 s |
| Rust's search index, edits allowed | 11 s | 5 min 6 s |
| Return with edits, no edits possible | 0.5 s | 1 min 21 s |
| Peak memory: conversion, index, return | 107, 110, 69 MB | 191, 382, 179 MB |
| Largest conversion journal | 0.13 MB | 0.13 MB |
| Return's log | 4.9 MB | 10.5 MB |

Every check passed at both sizes. **Two results at one million need attention:** an edit took about 0.3 s while the index was built, and indexing used 382 MB. **The Mac wasn't idle**, so the times at one million may be too long. No iPhone or iPad was tested.

## What changed

- **Rust's search index is built after the conversion.** Building it was about three quarters of the copy, and edits wait for the copy. `CoreLibrary.indexSearch` now does it between edits. Until it finishes, searches find the same Episodes by reading their text.
- **The converted Episodes are checked in one pass**, instead of several passes and a full foreign key check.
- **The return finds what Rust changed in one pass** over both catalogues, instead of two.

The code is in `SharedLibraryBulk.swift`. Whoever opens the shared Library must call `core.indexSearch` off the main thread, after each open, until nothing waits. The app does this with `LocalDatabase.indexSharedSearch` when the shared Library is turned on.

## Results by step

The Library is synthetic, with 1.2 KB notes, a quarter of them 4 KB. Swift's file is 561 MB at 90,000 Episodes and 6.2 GB at one million, and Rust's is 512 MB and 5.6 GB. One in 30 Episodes is Played, and 500 edits are queued. Before the return, 1,000 notes change, and every edit made during indexing is in the copy (106 and 629). Browsing ran throughout and is part of these costs.

| Step | 90,000: seconds | Billion instructions | 1,000,000: seconds | Billion instructions |
| --- | ---: | ---: | ---: | ---: |
| Copy the Episodes | 5.1 | 23.7 | 135.7 | 410.6 |
| Check the copy | 0.2 | 1.3 | 39.0 | 47.9 |
| **Whole conversion** | **6.0** | **27.0** | **176.2** | **465.1** |
| Build Rust's search index | 11.3 | 158.5 | 306.1 | 3,859.9 |
| Merge the changed catalogue back | 0.4 | 3.2 | 77.8 | 68.4 |
| **Whole return** | **0.5** | **4.3** | **80.6** | **73.5** |

Filling the synthetic Library isn't part of the upgrade. It took 28 s and 16 min 27 s, in a process of its own.

**Growth.** One million is 11 times 90,000, but the conversion took 17 times the instructions and the return 17 times. At one million the files no longer fit in memory: the check read 9.9 GB from the disk and the merge 11.1 GB, and most of their time was waiting for it. At 90,000 they read almost nothing. The conversion wrote 17.5 GB to make a 5.6 GB file.

**The index time includes the test's own edits.** At one million it made 629 edits meanwhile. If each cost as much as the one before indexing, they were about half of the instructions. With fewer edits, indexing should finish sooner.

**Against the earlier core.** One run at one million on an earlier core, with the same Library size, took 566 s to copy, 165 s to check and 204 s to merge back. These steps now take 136, 39 and 78 s. The old copy included the search index, so compare it with 442 s for both. We don't know how busy the Mac was then.

**Memory.** The figures are the process's peak, including the test and its browsing. At one million the index raised it from 191 to 382 MB. We haven't looked into why. The earlier report of 1 GB came from filling the Library in the same process.

**Journals.** An 837 MB return log was reported before at one million. That was most likely left over from filling the Library: at 90,000, filling left a 271 MB log, and the return made 4.5 MB of its own once that was emptied. The benchmark now empties it first.

## Browsing and edits meanwhile

In milliseconds. These time the Library calls, not the app's screens.

| While | Action | 90,000: median | 95th percentile | Longest | 1,000,000: median | 95th percentile | Longest |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Converting | Swift list, first 40 rows | 0.1 | 0.1 | 0.8 | 0.2 | 0.3 | 1.6 |
| Converting | Swift search, first 40 rows | 0.4 | 0.4 | 1.5 | 0.7 | 1.2 | 3.0 |
| Indexing | Rust list, first rows | 4.1 | 4.6 | 9.5 | 42 | 117 | 471 |
| Indexing | Rust search for a rare word | 7.1 | 7.9 | 31 | 22 | 40 | 139 |
| Indexing | Rust edit | 25 | 54 | 83 | 299 | 496 | 795 |
| Returning | Swift list, first 40 rows | 0.1 | 0.1 | 0.2 | 0.1 | 0.3 | 587 |
| Returning | Swift search, first 40 rows | 0.4 | 0.4 | 1.3 | 0.5 | 1.0 | 28 |

- **Edits are slow at one million even without indexing.** One edit before indexing took 228 ms, against 19 ms at 90,000. It used 10 times the instructions, so this isn't only the busy Mac.
- **Listing every match of a rare word before indexing** took 7.1 s at one million, and 0.2 s at 90,000. After indexing it took 35 and 8 ms.
- **The list's 587 ms during the return** is the longest of 1,429 reads.

## What was checked

At both sizes, Rust's rows, titles, notes and folded notes matched Swift's. Search for a rare word found the same Episodes before and after indexing, and after the return. State matched, including the edits. All 1,000 changed notes came back and could be searched. Notes that Rust didn't change kept their exact bytes, and SQLite's `quick_check` passed on both files.

## How busy the Mac was

Another project's tests, a security tool that watches files and some apps were running, and we left them alone. A sample every half minute shows how much CPU was idle. The benchmark's own work counts as busy.

| Run | Load average | CPU idle |
| --- | ---: | ---: |
| 90,000, all of it | 6 to 11 | 65 to 73% |
| 1,000,000, filling | 3 to 61 | 0 to 71% |
| 1,000,000, converting | 5 to 8 | 38 to 70% |
| 1,000,000, indexing | 4 to 11 | 12 to 61% |
| 1,000,000, returning | 6 | 37 to 49% |

Compilers from other work ran while the million Episodes were filled, but none showed up in the samples after that. macOS reported no thermal limit. The core library and the test program were the same files before and after each run.

## Before and after, at 90,000 Episodes

These earlier runs compare the old and new code without browsing. Compare the instructions, because the load average was 6 to 12 and lock tests for `pod-ya2s.42` may have overlapped.

| Step | Before, billion instructions | After |
| --- | ---: | ---: |
| Copy the Episodes | 101.1 | 23.9 |
| Check the copy | 2.3 | 1.3 |
| Whole conversion | 107.6 | 28.6 |
| Build Rust's search index, edits allowed | in the copy | 108.8 |
| Merge the changed catalogue back | 3.8 | 3.1 |
| Whole return | 6.1 | 5.2 |

The total work went up by about 30%. In exchange, edits wait for about a quarter of the instructions.

## What didn't help

Dropping Rust's Episode indexes during the copy and making them again saved 2% of the writes. A 16 MB buffer for the search index changed nothing. Neither is in the code.

## What we don't know

- **iPhone and iPad.** Nothing ran on a device. Its memory limit, slower storage and suspension during a conversion are untested (`pod-ya2s.35`). The 382 MB for indexing is the figure to check first.
- **An idle Mac at one million.** There was one run, on a Mac in use. We can't say how much faster it would be.
- **Why edits and indexing memory grow** with the Library.
- **Real notes.** The synthetic notes use a small vocabulary, so their search index is smaller than a real one.

## Run it again

```sh
apps/apple/scripts/bench-rust-upgrade.sh 1000000 /tmp/upgrade-1m.jsonl /path/with/space/seed
```

Build the audio and Rust core libraries first, as in the [Apple README](../../apps/apple/README.md). Filling a million Episodes takes most of the time, so the seed directory keeps them for the next run. Delete it afterwards. Filling, converting and returning each run in their own process. Set `PODLIST_RUST_UPGRADE_BENCH_BROWSE=0` to compare costs, since browsing during the work adds its own. The script refuses to start without enough free space, and deletes only its own files.

The raw results are in `test-results/apple-bridge/pod-ya2s.26/`, which git ignores: `90k-final-core-20261223` and `1m-final-core-20261223`, each with a `-conditions.log`.
