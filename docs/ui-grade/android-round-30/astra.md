| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things, project headings | 9.1 | 9.3 | 9.0 | 8.0 | 8.7 | 8.8 | 8.9 |
| BBEdit, Menus & Shortcuts | 7.4 | 7.5 | 8.2 | 6.4 | 6.3 | 7.2 | 7.4 |

I opened Things 02 and BBEdit 30 before the app. Things separates projects, sections and tasks by weight and space, with a faint trial affordance. BBEdit buys considerable precision with three aligned columns. Its tiny detailed sidebar pictures, cut menu names and faint “click to set” cost more than the density itself. I saw the required guidelines’ published exemplar scores. No prior PodList score was exposed to me. I used no startup memory, issue, history or other PodList review.


## Frame

- **Task** — Find an Episode through a View or Library, place it in a Playlist, start it and manage what plays next without losing the listening or editing context. The tour reaches placement choices. It does not commit a queue addition.
- **Targets** — Pixel 7 phone (P), Pixel Tablet (T), Pixel 9 Pro Fold (F, both displays). Android conventions and the local UI_Guidelines full audit at `05ce726`. All paths below are inside `podlist-grading/android-30/` unless stated. Code references are relative to `frozen/apps/android/app/src/`, usually `main/kotlin/app/podlist/`. Design authority is `frozen/docs/design/android.md`.
- **Era** — Light and dark at 100%, light at 200% font scale and a light contrast probe. Current debug build 0.1.0 based on f98800b0, APK SHA-256 `4e70674102c32eb9f6e53e567e931407d2d8187468da0d482be75930bd270760` throughout. Compile 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. Settled interiors from Android 17 API 37 APKsim. Platform evidence from separate Android 16 API 36 Google APIs x86_64 emulator profiles, English, SwiftShader. Expressive styling is optional.
- **Posture** — A personal, sovereign library for sorting and choosing, a transient control surface during listening and background playback between visits. Favor scan speed in the queue and a clear first tap on return.
- **Audience** — Repeat listeners, often one-handed, with occasional longer editing sessions and keyboard or pointer use on larger displays. Perpetual intermediates need the uncommon commands visible again.
- **Nearest exemplar** — Things for a quiet working list with a persistent sense of place. For Android comparisons I used Niagara and BuzzKill for phone lists and choices, Solid Explorer for selection and Google Calendar for supporting panes and foldable detail.
- **Character and owner decisions** — Preserve Views, Playlists and Library as peers, the View vocabulary, PodList blue and the artwork-first player with no visible show or Episode names. The resulting transport is unusually easy to spot. Repeated cover art costs sighted listeners identity information.

## Flows

### Evidence and method

The frozen source manifest matched all 221 files. I also checked the PNG/XML/JSON entries against the ten evidence manifests with zero digest mismatches. I opened **741 indexed PNGs** in ordered strips at reduced size, with selected originals examined at larger scale and measured in the unscaled pixel arrays. I also opened `tablet-startup.png` separately. No indexed image was judged from a tree alone. I parsed 177 matching JSONs and 564 XMLs, using aggregate control checks and closer inspection of specific states. Visual scrutiny varies across the set.

These are the exact image strips by **one-based data row in inventory.tsv**, excluding its header. Each cell includes every indexed PNG and paired tree in the range. P/T/F totals are 241/243/257. Directory prefixes below also identify files when a suffix is shared.

| Strip | P | T | F |
|---|---:|---:|---:|
| sim/target, dark then light then setup | 1–59 | 235–293 | 471–529 |
| target/behaviour | 60–70 | 294–306 | 530–546 |
| dark | 71–99 | 307–333 | 547–573 |
| editing | 100–119 | 334–353 | 574–593 |
| feedback | 120–141 | 354–375 | 594–615 |
| large | 142–168 | 376–402 | 616–642 |
| lifecycle | 169–172 | 403–406 | 643–646 |
| light | 173–204 | 407–438 | 647–678 |
| player | 205–213 | 439–447 | 679–687 |
| probes | 214–231 | 448–467 | 688–717 |
| setup | 232–234 | 468–470 | 718–720 |
| supplement/target | 724–726 | 727–729 | 721–723 |
| fallback/target, missing artwork | 734–737 | 738–741 | 730–733 |

For both simulated themes on each target I inspected `00-start`, `10-playlists`, `11-queue`, `12-actions`, `13-return`, `14-paused`, `15-expanded`, `16-sleep`, `17-return`, `18-entries`, `19-player`, `20-mini`, `30-library`, `31-podcast`, `32-episode`, `33-menu`, `34-return`, `35-podcast`, `36-add`, `37-dismiss`, `38-directory`, `40-views`, `41-view`, `42-add`, `43-return`, `44-views`, `50-settings` and `51-return`, plus setup `01-welcome`, `02-server`, `03-first` once. Use the .png extension throughout.

**Runtime check.** I checked both endpoint rectangles against the trees and recomputed max absolute coordinate difference ÷ density for every row of `comparison.tsv`. The following 12 reference pairs per device use the simulator stems above and emulator stems below. Each value is the worst edge difference in dp. A zero is exact.

| Sim → emulator | Anchors per target | P | T | F |
|---|---:|---:|---:|---:|
| setup/03 → setup/03-first | 3 | .381 | 0 | .410 |
| light/11 → light/11-f1-02-queue | 4 | .381 | 0 | .410 |
| light/15 → player/02-f4-02-expanded | 4 | .381 | 0 | .410 |
| light/16 → player/03-f4-03-sleep | 2 | 0 | 0 | 0 |
| light/32 → light/32-f2-03-episode | 3 | .381 | 0 | .410 |
| light/41 → light/41-f3-02-view | 2 | .381 | 0 | .410 |
| light/50 → light/50-settings | 2 | .381 | 0 | .410 |
| dark/12 → dark/12-f1-03-actions | 2 | .381 | 0 | .410 |
| dark/15 → dark/02-f4-02-expanded | 3 | 0 | 0 | 0 |
| dark/36 → dark/26-f2-07-add | 2 | 0 | 0 | 0 |
| dark/41 → dark/31-f3-02-view | 2 | .381 | 0 | .410 |
| dark/50 → dark/33-settings | 2 | .381 | 0 | .410 |

53 exact, 40 one-pixel differences, zero missing or over 2 dp. For example the first phone Play from here starts at (786,559) in sim and (786,558) on the emulator. The first queue title spans two lines on P and F and one on T in both. I found no extra discrepancy requiring a runtime substitution. The in-app theme Undo, clock and time values vary. Simulated bars obscure the frame and server input can differ with the IME. I used the 177 visual rows for settled 100% interiors and the emulator's 349 platform, 179 control and 36 reference frames for platform observations, complete transitions and comparison without double scoring. No diagnostic or role-fallback sequence was necessary. The 12 no-art frames are a separate experiment.

**Provenance and limits.** I read the run-info, action logs and tests for each target alongside `input/{capture,tour,matrix,extras,probes,lifecycle,feedback,fixture}.py`, `toolbar.py` and the fallback scripts. The setup is local replay. The same silent MP3 explains a 45 min listing becoming a 37:20 playback duration. No audio quality, publisher, production sync or network reliability inference. `tablet-startup.png`, `tablet-startup.log`, `tablet-startup-wait.log` and `tablet/first-attempt.txt` show a System UI not responding dialog owning focus and a 10 s control-test timeout at UiStabilityTest.kt:251. After Wait on that installation the rerun and both other `tests.txt` files report 6/6. This is a confound for launch timing. It does not establish a PodList hang.

### What the inputs produced

All reported transitions below use the emulator exclusively. Coordinates are physical pixels, ordered P/T/F unless specified. The paired XMLs are the step measurements. I compared like states at fixed configuration with a 2 dp tolerance (5.25/4/4.875 px). These scripts have settling waits and sequential tree/image capture. There are **zero timed runs** suitable for the 500 ms causation boundary, 200 ms acknowledgment, per-character latency or frame pacing.

- **Setup and local start.** `setup/01-welcome → 02-server → 03-first` offers Start on this device first, then an HTTPS example, per-address Library explanation and Check and connect on the server path. The replay opens three Views. Independently, `probes/20-local-start → 20a-guide-large → 20b-hide` shows the numbered guide inline on P and beside the directory on T/F. At 200% the phone reaches part of step three and needs scrolling for Add podcasts. T/F show that action. Back at 100%, Hide removes the guide on all three. The wide preview says From New this week with Open View and an empty explanation. `21-empty-library → 22-add-podcasts → 23-back → 24-local-playlists` shows the example feed, Back dismissing the IME with the input still focused, and Default with zero Entries. The second zero is the Trash count.
- **F1 and F8.** `light/10 → 11 → 12 → 12b → 13 → 15 → 16 → 17 → 18 → 19 → 20 → 20b → 21 → 22 → 23`. Default has four Entries. Market Hours starts current at 12:34. Playing the first Deep Field item changes the row and mini transport to independent Pause actions. The expanded still is paused. Entries, return and collapse keep the choice. Entry actions includes disabled Move up for the first item and enabled Move down. History gives No History yet and Show Entries. Listening Timeline explains how to use a listening event. Entries returns with the cue intact, also in `probes/07–10`. The dark and large F1 sequences start in retained context and include the menu and a real Play/Pause change.
- **F2.** `light/30–38` goes through Download Rule grouping, Deep Field (5 Episodes), the Episode, overflow, Back, Add and dismissal. The filled Play now leads four labeled commands. Download appears again beside Share Episode in overflow. The sheet shows the Episode, checked Default, Commute, Workshop, New Playlist, Play next and Play last. No placement was submitted. In `phone/dark/21-f2-02-podcast → 21a-search-tapped → 21b-search-dismissed` the keyboard is absent on arrival, present after the explicit tap, then gone. Search retains focus. The arrival and tap entries in `matrix.log` agree.
- **F3 and Settings.** `light/40–44` shows Under 30 minutes, six Episodes ordered shortest first, then Add for Inflation, explained with sandwiches and a return. Dark and large emulator 30–32 show View and return only. Sim dark 42 supplies a settled sheet. `light/50–51` and `editing/00–07` show Playback settings, listening summaries, a return, New View with conditions and a return. No saved View outcome was demonstrated.
- **F4.** `player/01–07` and the same dark/large stems keep the paused transport through Sleep and dismissal. `05-f4-05-up-next → 05a-switch-choices → 05b-switch-dismissed` shows Commute (3) and Workshop (2) and returns to Default. No switch was made. T replaces the artwork pane with Entries while leaving transport beside it. P and flat F use the queue page with a compact transport. The expanded F player stacks at enlarged type. On P the large tiles at y1722 and 1919 return to the same bounds after Sleep. The large Sleep label collision is detailed below.
- **F5.** `editing/10–15` takes 15 Episodes to one result for “quiet”, offers Save as a View and retains the query through Episode and Back. Search boxes at 10, 11, 12 and 14 are [42,346,1038,517] / [1124,208,2244,338] / [1093,331,2037,490]. Zero top or left drift. The field no longer owns focus after returning from detail. `fold/probes/13–16` starts Search with “quiet” already present. Appending yields “quietquiet”, zero matches and Clear search, all with the field at [39,347,1041,506]. This is appropriate recovery.
- **F6 and F9.** `editing/22–26` retains focused “Weekend” through rotation or close/open and background return. The three `extra.log` post-kill values are still 4863 / 6006 / 5157. Only `lifecycle/00–03` establishes process replacement. `lifecycle.log` records 11817 → none → 12026, 13128 → none → 13358 and 14191 → none → 14400. All reopen New Playlist with “Outdoors”, also visible in `feedback/00-restored`.
- **F7.** In `probes/01–05` long press on The quiet edge selects one of five. Ctrl+A checks all five, changes the count and offers Select none. Cancel/Back exits selection. The four contextual commands are Add to a Playlist, Mark Played, Star and Download. Selection replaces ordinary row commands and the mini player. Wide layouts retain the rail. No bulk mutation was attempted.
- **F10.** `feedback/00 → 01-duplicate → 02-corrected → 03-enter` replaces the restored draft via field Ctrl+A. “Default” shows *There’s already a Playlist called “Default”.* in red beneath Name with Create Playlist disabled. “Outdoors” clears the error and enables it. Enter creates and opens the empty Playlist with Entries selected and focused, a Created confirmation and Undo. No rescue tap frame is present. Ctrl+Z at `04-undo` returns to the directory with one item in Trash, New Playlist focused and Redo on the snackbar. T/F also preview Default. At `04b-undo-settled` the same Redo remains. The small New Playlist tooltip identifies the focused control. At `04c-after-snackbar` only the toolbar offers *Redo: Created Playlist “Outdoors”*. The plus stays at (817,157) / (784,64) / (751,155). Redo takes the preceding slot. Ctrl+Shift+Z at 05 restores Outdoors, shows Undo, and returns focus to Entries. No stale simultaneous Undo or Redo appeared.
- **F10 continued.** In all three `feedback` folders, 06 normal → 07 requested → 08 restored holds Entries focus. 09 Tab → History, 10 Tab → Listening Timeline, 11 Shift+Tab → History, 11a two Tabs → Find Episodes. Read 12-dark-tab before 12-dark-next and 13-large-tab before 13-large-next. Dark goes Listening Timeline → Find Episodes and large goes History → Listening Timeline. The underline stays on Entries while the focus outline moves. At 14 the second Undo still has snackbar Redo. There is no 15 toolbar result. 16–17 show Settings help and the shortcut sheet with Ctrl+A, Ctrl+Z, Ctrl+Shift+Z and the field exception. In `supplement/{phone,tablet,fold}/18-toolbar` P shows the directory and T/F still show Settings in the right pane with a **real** toolbar Redo. Tapping it at 19 restores Outdoors with Undo. At 20 the settled toolbar offers Undo. This tests the delayed action even though the wide layouts did not exit Settings.
- **Artwork.** `fallback.sh`, each `without-art.py` and `fallback.py` remove the three subscription covers on port 8766 and start a fresh demo. In `1-mini → 1-expanded → 2-mini → 2-expanded` the letters and fraction change from DF 1 / 4 to MH 2 / 4 at both sizes on all three devices. Mini tiles are 126/96/117 px square (48 dp), expanded 804/1024/863 px. Names identify The quiet edge of the solar system then The long life of a shipping container in the trees. Next counts change from three to two. Normal WebP initials lack the fraction by design. Two different shows were tested. Same-show ambiguity is an inference.

### Window, input and stability measurements

| Target and density | Window, motion and content | Controls and restoration |
|---|---|---|
| P, 420 dpi ÷ 160 = 2.625 | 1080×2400 ≈ 411×914 dp, rotation 0 → 1 → 0, 2400×1080 landscape. Three labeled destinations below y2127 to 2337, leaving 63 px. Landscape switches to a rail and one short content pane. `behaviour/02–04` shows Pause and 0:23 → 0:30 → 0:36. 06–08 keeps Deep Field. | F6 field [42,346,1038,587] → [178,85,1602,326] with Discard draft and Create beside it above keyboard → original. F10 Create ends at 1496, IME starts 1517. Tab at 09–10 moves Back → Subscription settings. No medium-width phone capture. |
| T, 320 dpi ÷ 160 = 2 | 2560×1600 = 1280×800 dp, 0 → 1 → 0, portrait 800×1280 dp. Landscape rail 80 dp, directory x160–984 (412 dp), 24 dp gap, bounded 592 dp column x1092–2276. Playlist toolbar controls both start y64. Portrait reduces to rail plus detail. Pause 0:28 → 0:36 → 0:43, Deep Field returns. | F6 [1124,208,2244,390] → [320,208,1440,390] → original. F10 Create ends 848 before IME 864. `probes/10-f8-04-return → 11-window-request → 12-full` and log confirm mode=freeform at (892,102)–(1668,1482), 388×690 dp, compact bar, Default and its four rows. On return the first title recovers (1236,410) exactly. No continuous drag, split partner or caption interaction shown. |
| F, 390 dpi ÷ 160 = 2.4375 | 2076×2152 ≈ 852×883 dp. Flat rail 80 dp, directory x195–995 (328 dp) narrows to 288 dp with large type, detail starts x1054 at default. Both toolbar button tops y155. `behaviour/02 → 03-0-book → 03-1-tabletop → 03-2-closed → 03-3-flat` at rotations 0/0/1/0/0 shows Pause and 0:24 → 0:36 → 1:00 → 1:11 → 1:29. 06 and 07-0 through 07-3 retain the podcast. | F6 [1093,331,2037,554] → [39,347,1041,570] → original. F10 Create ends 1352 above the keyboard. Cover is 1080×2424 ≈ 443×994 dp. `probes/11-closed, 11a-cover-dark, 11b-cover-large` keep the active queue, compact destinations and 117 px Play button. “Timeline” remains Listening Timeline in XML. Reopening restores two panes. No medium-width F run. |

**Posture.** Book has a vertical split at x1038. In 533 art ends at 999, seek starts at 1093. In 539 the left list ends at 1038 and the detail starts at 1097. In tabletop (2152×2076) the split is y1038. At 534 art ends at 999, seek starts at 1237 and Pause spans 1442–1598. In `fold/probes/05a-tabletop → 05b-tabletop-scrolled` the upper rail and directory remain. Lower Search stays y1057–1174 and Play y1850–1967. Counting galaxies moves y1522 → 1381 (58 dp up). The first title goes from y1304–1352 to a 7 px remnant at 1204–1211, with later rows entering. This is scroll clipping after the lower-pane swipe. No fixed command crosses the seam. Neither real hinge feel nor exact scroll anchoring through every posture follows from this.

**Pointer.** T/F `behaviour/09-tab → 10-second-tab` focuses Views then Playlists while Library stays selected. `11-hover` shows a tinted Episode row and a disk around Play now at [2148,697,2244,793] / [1920,927,2037,1044]. No tooltip text in that frame. `11-right` opens Play now, Add to a Playlist and Select Episode at the row. Pointer shape, keyboard attachment and stylus use are unverified.

**Stability.** In `light/11 → 12 → 12b`, the first Play/Pause top-left stays (786,558) / (2052,369) / (1803,527). The title moves 54/41/50 px as its state line arrives. The **next** Play moves down 87/50/80 px (33.1/25.0/32.8 dp) then holds on Pause. This is secondary reflow after choosing a new current item. In `dark/13 → 14 → 15` both row anchors hold at the light paused positions. In `large/13 → 14 → 15` the first controls stay at (912,932) / (2198,575) / (1920,875) and the second tops stay 1493/839/1394. Name, Search and toolbar anchors above return with zero drift. I found no proven unprompted core displacement, lost draft or obscured follow-up. FLOW-01 remains N/O given the missing intermediate timing.

### Rendered contrast and accessibility

I sampled interior strokes, adjacent fills and the outside surface from full-resolution RGB PNGs, excluding antialiased fringes. Ratios use linear sRGB relative luminance with the 0.05 offset. Text threshold 4.5:1, large text and necessary non-text 3:1. Sampled common roles matched across targets.

| Pair or state | Foreground / actual ground | Ratio |
|---|---|---:|
| Light title and metadata, sim light 11/32 and F1 | #1b1b21 and #46464f on #faf8ff | 16.27 / 8.86 |
| Dark title and metadata, sim dark 11/32 and feedback 12 | #e4e1e9 and #c7c5d0 on #121318 | 14.35 / 10.89 |
| Duplicate text, feedback 01 | #ba1a1a on #faf8ff | 6.13 |
| Created / Undo, feedback 03 | #f2f0fa and #b8c4ff on #303038 | 11.60 / 7.71 |
| Focus edge, feedback 06 and 08, also 13 at 200% | #2b50c8 on #e5e7f9 inside and #faf8ff outside | 5.55 / 6.46 |
| Focus edge, feedback 07 | #002781 on #e1e3f2 inside and #faf8ff outside | 10.25 / 12.40 |
| Dark tab focus and large History type | #b8c4ff on #232530 and #43475b on #e5e7f9 | 8.98 / 7.48 |
| Find Episodes inset ring, 11a and 12-dark-next | #171b2c on #cacde4 and #dfe1f9 on #535669 | 10.87 / 5.61 |
| Play glyph, light and dark expanded | #ffffff on #2b50c8 and #002781 on #b8c4ff | 6.81 / 7.70 |
| Inactive seek, light and dark player 02 | #777680 on #f4f3fc and #918f9a on #1a1b23 | 4.07 / 5.39 |
| Mini track, light and dark | #777680 on #e9e7f1 and #918f9a on #282a32 | 3.66 / 4.50 |
| Selected row track, probes 03, and hover track T/F | #666672 on #dfe1f9 and #706f79 on #e8e7ee | 4.39 / 4.03 |
| Fallback letters and fraction, both sizes | #171b2c on #dfe1f9 | 13.24 |
| Large Sleep preset text and decorative border | #46464f and #c7c5d0 on #f4f3fc | 8.48 / 1.55 |

No measured necessary contrast miss. The preset border is faint. Its complete, separate action label identifies the choice without the stroke. Disabled Create and disabled Move up are exempt. The light focus outline at the top midpoint is about 5/4/5 px thick. With the top 140 and bottom 80 px excluded, 06 → 07 changes 55,022 / 46,300 / 69,168 pixels. **06 and 08 match exactly** in those regions. The contrast write changed the app even though the logged UI Mode line was empty. Dark plus elevated contrast is untested.

| Control audit, occurrences across frames | P | T | F |
|---|---:|---:|---:|
| Sim virtual clickable nodes / no name after descendants | 1158 / 0 | 1677 / 0 | 1616 / 0 |
| Emulator app controls | 2577 | 3838 | 4020 |
| Button / View / TextView | 1447 / 773 / 296 | 2085 / 1359 / 326 | 2180 / 1419 / 352 |
| EditText / SeekBar | 44 / 17 | 44 / 24 | 50 / 19 |
| Empty name candidates after descendants | 1 | 1 | 19 |
| Confirmed unnamed fully exposed actions | 0 | 0 | 0 |
| Raw short dimension below 48 dp | 62 | 131 | 63 |

XML population is clickable, long-clickable, checkable, EditText or SeekBar within app.podlist. I checked direct descriptions, text, hints and descendants and distinguished independent commands from the row. XML shows some clickable View wrappers with a nested Button and text. A generic parent alone is weak evidence of the final spoken role. P 105 has a 29 px remnant and T 402 a 14 px remnant. F has 18 narrow edge remnants plus `fold/editing/10-f5-01-search` at y1361–1478 where the list viewport ends at 1372 and the keyboard cuts off the row. I also excluded 15 partially exposed T preview rows with only their trailing commands named from evidence of fully labeled rows. Live traversal of these edges remains uncertain.

Short rectangles break down as 17/24/19 Position nodes (~44 dp tall), nine 32×4 dp sheet handle marks each, 36/97/34 edge crops, and a shortened 30 min clickable wrapper each on T/F at large type. `ChapterSeek` sets a 48 dp minimum, time state description and drag commit, while XML reports the inner SeekBar. Sheet dismissal also has Close sheet and Back. The 30 min Button child spans 48 dp although the actionable wrapper exposes 35/35.3 dp. **Touch dispatch cannot be measured from these accessibility bounds.** Probe the edges before certifying 48 dp hit areas.

The mini open action, skips, Play, queue count and expanded tiles have distinct names. The four-entry queue reports three next, then two. Selection exposes checked values 1/5 → 5/5, tabs expose selected independently of focused, and the duplicate input exposes “Default”, Name and a disabled commit. `UiStabilityTest.kt:90–133,243–347` checks stable current-row bounds across progress, unique focusable named controls, independent merged/unmerged roles and applicable button minima, and platform leaf labels. XML lacks full range and spoken-state serialization. The code exposes seek time and progress separately. This supports the sampled semantics, without establishing TalkBack speech order or switch operation.

### Implementation evidence and remaining risks

- `SearchScreen.kt:30–90` updates field state directly, delays nonblank query evaluation by 150 ms except submit, keys work to query/revision/submit and evaluates on IO. Disposal saves the latest text. Prior rows remain while a new search runs. `AddPodcastsScreen.kt:53–95` cancels jobs and version-checks success, failure and busy state, but editing an already completed query leaves the last results until another Find. Test tapping an old result during replacement. No observed overwritten input or wrong subscription.
- `PlaylistSettingsScreen.kt:75–99` snapshots the draft, gates submit, makes pending text read-only and clears only an unchanged snapshot. `HistoryActions.kt` checks the session and desired step under an edit lock, groups typing, flushes drafts and updates inverse descriptions. Actual F10 verifies one step in both directions. Deeper boundaries remain unproved.
- `EntryDragging.kt:54–150` uses keyed lazy rows and per-item derived state, but rebuilds ID collections when the list changes. Edge scrolling polls at 16 ms and closes over the playlist in an effect keyed to the drag source. A concurrent reorder warrants testing. `AppModel.kt:246ff` rechecks the move in an IO transaction and records the inverse. `PlayerPresentation.kt` collects progress locally and guards against another Episode's clock. `DirectoryPreview.kt` bounds results at eight and moves reads to IO. Profile long queues, revision bursts and stale drag boundaries on hardware before claiming smoothness.
- `checks/TEST-app.podlist.AdaptiveLayoutTest.xml` reports 56 passing tests. The corresponding test source checks real layout rectangles in synthetic windows, including root resize without invented selection, directory ancestry, off-center folds, queue above transport, and controls clear of hinges. `androidTest/.../SheetFeedbackTest.kt` checks deferred background feedback, Undo above Done and sheet option clearance in light at 1×. Neither fixture measures the whole Sleep form at 2×.

## Cross-screen inventory

Entries describe states actually reached. “None” means absent in those states. Normal ink follows the surface, blue is the theme primary, tonal means dark ink on lavender in light and its dark equivalent, inverse means a bottom snackbar above navigation with a contrasting action. Arrow and command names describe visible or accessible labels. On T/F the main detail occupies the second pane where available.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | Views replaces form | none | none | none | none | none | blue Start on this device, then Check and connect under address | neutral network advice and HTTPS example at field |
| Views / guide | Hide reveals list or preview | none | none | none | wide From New this week, tonal Add podcasts | none | top + New View, rows open results | numbered neutral steps, blue Hide and tonal Add below |
| Library / Add podcasts | none | none | none | none | No Subscriptions yet and tonal Add, repeated on wide | none | toolbar + then field-end Find | feed name and address example below field |
| Podcast / Episode | row progress and state inline | none | none | none | none | none | trailing Play now, blue filled on detail | details link, show notes and In your Playlists |
| Search | count and matching rows below field | none | none | none | cover zero, explanatory text and Clear search | none | field-end clear, blue Save as a View below | scoped field label |
| View or Episode → Add | none | none | checked target in lower sheet | none | none | none | paired tonal Play next / Play last at foot | active marker and Episode above choices |
| Playlist / tabs | current stripe and Now Playing in row | none | none | toolbar when history exists | No History yet → Show Entries, no Entries → Find Episodes, tonal | none | row-end Play from here or Pause | neutral Timeline prompt above events |
| Selection | checked rows, count in top bar | none | none | none | none | none | bottom Add, Mark Played, Star, Download | Select all / none at top |
| Mini / Now Playing | Pause replaces Play, elapsed line | none | none | none | initials and fraction when missing art | none | center tonal or filled Play, adjacent skips | dated Episode and Entries count below seek |
| Sleep / Switch | none | none | preset or custom duration, named switch targets | none | none | none | blue Start timer at trailing foot, menu choices by Switch | Start immediately above presets, counts below names |
| New View / Playlist | Created Playlist “Outdoors”, inverse | red duplicate under Name | none | Undo on inverse bar | none | none | trailing Create, beside Name when short | neutral conditions guidance in View |
| Directory after Undo / restored detail | Playlist Outdoors moved to Trash / Restored Playlist “Outdoors”, inverse | none | none | Redo / Undo in bar then named toolbar arrow | Trash count or tonal Find Episodes | none | + in directory, entry controls in detail | focused + tooltip |
| Settings / shortcuts | simulated appearance change offers reversal | none | none | top Updated Appearance undo in sim | local server None with explanation | none | labeled rows, Done in shortcut sheet | Help → Getting started or Keyboard shortcuts, field exception |

**Mismatches counted.** One shared wording inconsistency in the F10 success column. Creation and restoration lead with a verb and quote the name. Undo at 04 and 04b reverses that order and drops the quotes. I count it once per target in light stability. The temporary snackbar-to-toolbar handoff preserves the correct inverse. It is deliberate, as are differing Play labels for different scopes. No conflicting error colors or same-kind form action relocation found. The wide duplicate empty prompt and duplicate Download route are redundancy within a screen, assessed below separately.

## Checklist

Verdicts are for the observed scope. S denotes PNG evidence, R the automated emulator sequences with XML, C frozen implementation or assertions. The 81 permanent shared IDs are counted once per device. No generation features, Mac or web addenda. Passes below apply to P, T and F except for the two explicit overrides.

| Core area | Pass | Evidence |
|---|---|---|
| Flow | FLOW-02, FLOW-03, FLOW-04, FLOW-06, FLOW-07 | R focused draft, unchanged field bounds, visible duplicate and reversal, populated empty states, aligned editor commits. C query guards and draft snapshots protect input. |
| Keyboard | KEY-04, KEY-08 | R F10 forward/reverse traversal, focus distinct from selection, Help and new-field focus. |
| Dialogs | DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | R nonmodal reversals, dismissible choices, Done with Back, anchored menus. C notification rationale uses Show download progress?, Continue and Not now. |
| Controls | CTRL-03, CTRL-04, CTRL-05, CTRL-06, CTRL-07, CTRL-08 | S/R persistent Name and Search labels, local validation, bounded numeric input and direct commands. C NumberInput, Material button indications, AndroidDownloads queued/received/total and cancellation. Oversized central transport is task-specific. |
| Lists | LIST-02, LIST-03, LIST-06 | S/R contextual headings, active target radio, retained checked row. C ViewEditor.kt offers ViewSort choices in a panel. |
| Safety | DATA-01, DATA-05 | R independent F9 recovery, F10 removal and visible restored item on both reversal routes. |
| Drag | DRAG-01, DRAG-03, DRAG-05 | C EntryDragging and AppModel move, handle, threshold gesture, lift, insertion line, reset, stale/failure notices and inverse. R menu alternatives. No live drop claim. |
| Pointer | PTR-04 | C ActionTooltip uses the action label in a Material TooltipBox. R New Playlist tooltip at 04b. |
| Appearance | APPEAR-04, APPEAR-09, APPEAR-10 | S/R measured pairs, consistent skip, play, overflow and selection shapes, surfaces and dividers. C row lift and destination highlight convey movement. |
| Type | TYPE-02, TYPE-03, TYPE-06, TYPE-07, TYPE-08 | C MainActivity.kt system 17/24 title, 14/21 metadata and 12/18 annotation sp, restrained weight, sentence text and typographic punctuation. S probes/20 first full line of each guide paragraph, including spaces, 47/46/51 characters P and F, 67/73/82 T. |
| Copy | COPY-01, COPY-02, COPY-03, COPY-04 | S/R scoped action verbs, consistent domain capitals, named duplicate beside editable field, empty routes. The Trash message remains understandable. |
| Access | AX-01, AX-02 | R/C sampled control names, roles and states above. Checks, current text, progress, error wording and focus shape supplement color. |
| Start | START-02, START-03, START-04, START-05, START-06 | R guide and local route. C GettingStarted.kt persists Hide, SettingsScreen.kt and ScreenActions.kt reopen it. AndroidDownloads requests on download. IncomingContent.kt explains “Allow notifications to see download progress and stop a download.” No account gate. |
| Editing and layout | EDIT-05, WIN-03, SET-01 | C feed address clipboard and Sharing.kt text URL chooser. R actual rotation, resized or folded layouts, global gear and task-specific controls. The enlarged floating label is counted under type reflow once. |

**Fail, major on P/T/F — TYPE-05.** `large/03-f4-03-sleep.png` on all targets. The two-line label intrudes into the preceding choice group and loses the visual boundary between two different actions. See finding 1. No blocker or other checklist failure demonstrated.

**N/O** — FLOW-01, KEY-01, KEY-06, KEY-07, DLG-04, DLG-05, LIST-05, LIST-07, DATA-04, DATA-06, DRAG-06, PTR-03, APPEAR-03, APPEAR-05, APPEAR-11, AX-04, START-01, EDIT-02, RESP-01, RESP-02, FOOT-02.

**N/A** — CTRL-02 (no parent checkbox hierarchy), LIST-01 and LIST-04 (content feeds without tabular columns), COPY-05 (no model output), AX-05 (no critical audio-only app cue or involuntary playback in scope), START-07 (no account creation), TOOL-06 and SIDE-03 (no manually hideable toolbar or sidebar). P also excludes FLOW-05 and SIDE-04 for lack of simultaneous peer navigation and detail panes.

**T and F overrides** — FLOW-05 passes for paired directory/detail frames with equal top edges and toolbar button y64/155 respectively in F1. SIDE-04 passes for persistent selected Default, Under 30 minutes and Deep Field with corresponding detail, including the parent through drill-in. A preview explicitly labeled From or Latest does not create selection.

| Target | Pass | Fail | N/O | N/A | Observed / applicable | Coverage |
|---|---:|---:|---:|---:|---:|---:|
| Phone | 49 | 1 | 21 | 10 | 50/71 | 70.4% |
| Tablet | 51 | 1 | 21 | 8 | 52/73 | 71.2% |
| Foldable | 51 | 1 | 21 | 8 | 52/73 | 71.2% |

Coverage excludes N/A. Remaining gaps include full keyboard and destructive-choice tours, multi-step history, saved scroll/selection after death, live slow drops, pointer shape, dark high contrast, reduced motion, transition frames, TalkBack and switch operation, time to useful launch, physical performance, long-list hitches and release footprint. The debug package and short fixture cannot settle those questions.

## Android fit

**Side by side before scoring.** I used actual images in UI_Guidelines under `examples/screenshots/published/`. I used the 2024 and 2025 Calendar captures, with no matching current API 36 Google podcast capture. I use them for window organization only. I found no imported platform idiom. The chief hidden information is the current Episode's identity when a publisher reuses artwork.

- **P** — `android-phone/niagara/02-home-plum.jpg` gives a long list one icon and one name edge. PodList needs more information, but its repeated title edge at x189 and two aligned actions in `sim/phone/light/11-queue` serve the same scanning purpose. `android-phone/buzzkill/01-pick-action-top.jpg` spends more height explaining consequences. PodList's short Play next / Play last pair works because the Episode and target are already visible. Sleep needs a clearer distinction between immediate and entered choices.
- **T** — `android-tablet/solid-explorer/01-selection-context-menu.png` reinforces selection with check, fill and count. PodList does all three and gives the commands their own strip clear of the rows. In `android-tablet/google-calendar/02-week-with-month-pane.jpg` the smaller pane orients the larger one. PodList similarly gives roughly a third of available width to navigation, with a useful detail constraint. The fresh Library spends both columns saying the same thing.
- **F** — `android-foldable/google-calendar/01-month-with-event-detail.jpg` balances two sizable panes but makes the source of the opened event hard to find. PodList keeps the source check and stripe and changes the split for the hinge. At 200% the narrower directory buys useful room for detail. The cost is long directory labels wrapping to several lines.

| Signal | P | T | F | Basis and limit |
|---|---|---|---|---|
| L1 navigation | Native | Native | Native | S/R three equal destinations, top commands and Up inside. Rail where usable, compact bar on cover and freeform. |
| L2 language | Adapted | Adapted | Adapted | S/C Material menus, tonal controls and sheet, a distinct transport silhouette and blue current stripe. No borrowed desktop chrome. |
| L3 density, type, edges | Adapted | Adapted | Adapted | S/R/C dp/sp, 48 dp named row controls, keyboard and gesture clearance, responsive text. Qualified by Sleep overlap and inner semantic bounds. |
| L4 uses window | — | Native | Native | R bounded detail and 640 dp sheets on T/F, actual two-pane browsing, one pane in narrow or short windows. Empty Library wastes the second pane. |
| L5 fold layout | — | — | Adapted | R/C book edges and tabletop command separation in 533–540 and 696–697, plus synthetic off-center assertions. |
| B1 Back | Native | Native | Native | R/C Back leaves selection, keyboard, menus and nested detail. AdaptiveFrame uses PopLatest, PlayerPresentation uses PredictiveBackHandler. Live predictive gesture progress N/O. |
| B2 access | Adapted | Adapted | Adapted | R/C independent action names and selected states, system default, light/dark, scalable rows and measured contrast response. Fallback artwork letters scale with tile size. TalkBack and a second locale N/O. |
| B3 surfaces and lifecycle | Native | Native | Native | R F9 restores after a verified PID change. C ACTION_SEND chooser, contextual notification request and downloads channel. External delivery and playback service continuity through death N/O. |
| B4 input | — | Native | Native | R keyboard traversal, commands, hover and secondary click. No zoomable canvas. Hardware attach N/O. |
| B5 windowing | — | Adapted | N/O | R T freeform round trip with detail intact. F posture transitions do not establish independent desktop windowing. Live split, cross-app drag and caption controls N/O. |
| B6 connected displays | — | N/O | N/O | No connected-display move. |
| B7 continuity | — | — | Adapted | R advancing time, same podcast, focused draft and restored query across displays. Exact mid-list anchor preservation on refold N/O. |
| B8 cover | — | — | Native | R compact queue, full-size transport, dark and enlarged cover navigation, Search recovery and flat return. |

## Scores

Scores use the Strong anchor (7.0–8.9) unless marked Competent (5.0–6.9). Stability is for the recorded steps. L/D/2× refer to light 100%, dark 100% and light 200%. The short raised-contrast sequence is included in light. F1's change of current item and the inventory wording difference temper light stability. Dark and enlarged toggles on an existing current item are steadier. The Sleep collision is present on opening and does not establish movement during entry. All three lowest stability bands limit Consistency & polish to 8.9. TYPE-05 caps Typography at 6.9. No other major or blocker caps apply. Platform fit is (Looks + 2 × Behaves) / 3 rounded to a tenth. N/O signals earn no assumed credit or penalty.

### Android phone

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 6.7 | Competent, capped. Clear 17/14 sp scanning hierarchy and generous guide leading, but two-line Sleep label crosses 60 min. | adaptability |
| Hierarchy | 8.1 | Current stripe, status line and dominant Play make the first tap clear. The repeated Episode Download competes with the row of actions. | hierarchy |
| Spacing & density | 7.8 | Four queue entries above transport at normal size and actions beside Name in short landscape. At 2× the first two items occupy most of the queue. | content-first |
| Color & contrast | 8.5 | Legible blue action and inverse Undo, measurable contrast response. The faint preset outlines do little grouping work. | color-restraint |
| Iconography | 8.0 | Skip intervals and Play read quickly, with consistent scale. Playlist access and Add use closely related list glyphs in a tight space. | conventions |
| Consistency & polish | 7.7 | Stability L 7.7 / D 8.2 / 2× 8.0. Fixed Play and draft anchors, but the next item shifts 33 dp and the Trash sentence changes pattern. | stability |
| Clarity | 7.6 | Explicit placement and next count, plus an unusually useful duplicate message. A shared cover gives little evidence of which Episode is playing in mini. | discoverable-commands |
| Platform fit | 8.4 | Looks 8.2, Behaves 8.5. Short-window editing, Back and process recovery are strong. Enlarged Sleep and uncertain slider edges limit confidence. | conventions |
| Interaction & feedback | 8.4 | F10 Enter, Undo and delayed Redo expose the actual result without stealing focus. The next row is a moving secondary target. | forgiveness |
| **Overall** | **7.9** | A strong Android listening loop, especially one-handed transport and recovery. Enlarged Sleep is the largest verified defect. The identity tradeoff is felt on every return. Lowest 6.7 + 2 = 8.7 ceiling. | character |

### Android tablet

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 6.8 | Competent, capped. Single-line first queue title and 67–82 character guide lines work well. The enlarged Sleep label still wraps into two presets despite the space. | adaptability |
| Hierarchy | 8.3 | Selected source, bounded detail and queue beside transport establish context. Two identical empty prompts compete. | hierarchy |
| Spacing & density | 8.3 | 412 dp directory, 592 dp working column and five podcast rows largely in view. Sleep leaves a large gap between the narrow field and trailing commit. | content-first |
| Color & contrast | 8.5 | Checked row track 4.39:1 and focus distinct from the active tab. The hover disk is much subtler than the keyboard outline. | accessibility |
| Iconography | 8.2 | Rail labels and contextual toolbar give icons clear scope. The adjacent list/add symbols still depend on context. | discoverable-commands |
| Consistency & polish | 8.0 | Stability L 8.0 / D 8.4 / 2× 8.2. Exact return from freeform and aligned actions, with 25 dp secondary reflow and the shared wording mismatch. | stability |
| Clarity | 7.9 | Side-by-side Playlist and transport reduce memory load. Duplicate fresh Library CTAs and repeated Download cost attention. | simplicity-not-minimalism |
| Platform fit | 8.6 | Looks 8.5, Behaves 8.7. Genuine freeform adaptation, pointer menu, focus and draft recovery. The empty split and large Sleep limit the finish. | conventions |
| Interaction & feedback | 8.6 | Direct secondary click, selection commands outside content and delayed Redo from Settings all work. Secondary row motion and weak hover distinction leave room. | direct-manipulation |
| **Overall** | **8.2** | Strongest advantage is keeping the queue and transport together while retaining a usable compact window. The enlarged timer collision leads the defects. Empty Library makes poor use of space. Lowest 6.8 + 2 = 8.8 ceiling. | adaptability |

### Android foldable

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 6.7 | Competent, capped. Large directory summaries wrap and the shorter Timeline label preserves all tabs. The Sleep label crosses the preset row. | adaptability |
| Hierarchy | 8.4 | Clear selected source and purposeful separation of tabletop art and controls. In flat large type the long summaries compete with detail. | hierarchy |
| Spacing & density | 8.1 | 328 → 288 dp directory and useful lower scrolling area. Tabletop sacrifices several rows to keep controls and context available. | content-first |
| Color & contrast | 8.5 | Cover dark transport, light progress and 2× focus hold up. The hover fill and Sleep outlines are quiet to a fault. | color-restraint |
| Iconography | 8.1 | Familiar transport survives every pose, with labeled tiles. Collapsed tabletop Search depends on recognizing its icon. | conventions |
| Consistency & polish | 7.9 | Stability L 7.9 / D 8.3 / 2× 8.1. Restored Name and fixed tabletop controls offset the 32.8 dp next-item shift and Trash wording. | stability |
| Clarity | 7.9 | Visible parent and cover zero-result guidance prevent false starts. Repeated art and the duplicate empty Library prompt still cost orientation. | feedback |
| Platform fit | 8.8 | Looks 8.6, Behaves 8.9. Book, tabletop, cover and flat genuinely redistribute work. The 2× field intrusion persists even on the inner screen. | adaptability |
| Interaction & feedback | 8.7 | Playback advances through four posture changes, a focused draft survives closing, and the lower pane scrolls independently. The adjacent target still shifts on current-item change. | user-control |
| **Overall** | **8.3** | Strong across both displays, with particularly convincing posture continuity. The timer overlap is the largest confirmed defect, and the cover accentuates the identity cost. Lowest 6.7 + 2 = 8.7 ceiling. | character |

## Next step

Ranked by demonstrated impact. Only item 1 is a formal checklist failure. The remaining items are improvements or risks with explicit tradeoffs.

1. **Major · P/T/F · Sleep at 200% · TYPE-05.** Compare each `player/03-f4-03-sleep.png` with `large/03-f4-03-sleep.png` (144/378/618). On P the label starts at y1609 while the wrapped 60 min control ends at 1644. On T/F the label starts at 982/1396 while 15 and 30 min end at 1008/1427. These 35/26/31 px intersections are about 13 dp of layout bounds. In the PNGs the first line actually crosses the lower outlines. The numerals remain readable. This blurs the distinction between starting a preset now and entering a duration. `PlayerPresentation.kt:550–581` flows the presets but uses a floating label on the field immediately below. `AdaptiveLayoutTest.kt:798–810` clicks isolated presets in a 280 dp box and omits the field. Give the label a measured line above the input at large scale, associate it with the field and preserve the trailing Start timer. Accept a slightly taller sheet. Verify the whole form with a wrapped and unwrapped preset row, keyboard open, no ink crossing, and full 48 dp action bounds.
2. **Repeated interaction cost · P/T/F · changing current Entry · stability.** In `light/11-f1-02-queue → 12-f1-03-playing` the next Play moves 33.1/25.0/32.8 dp. `PodListScreens.kt:757–785` adds an extra current line and progress conditionally. Try a stable metadata slot for current status and a reserved progress baseline. Keep the active stripe and words. Compare consecutive queue starts with identical titles and check that both targets hold within 2 dp without losing a visible item to padding.
3. **Identification opportunity · P/T/F · mini and expanded · character, accessibility.** Compare `player/01–02` with `fallback/<target>/1-mini, 1-expanded, 2-mini, 2-expanded`. The 48 dp mini fallback fraction is approximately 10 sp at its fixed tile scale. `ArtworkImage.kt:492–510` treats this as decoration, while `PlayerArtwork` passes position only to the placeholder. The spoken identity is strong. A listener relying on vision cannot always tell same-show items apart from the cover. Try an compact queue ordinal on the transport surface beside unchanged artwork, with a matching spoken ordinal. Test two consecutive items with identical art. Keep all five mini targets and omit visible names. The tradeoff is one more cue in a deliberately quiet bar.
4. **Redundancy · T/F · fresh Library · content-first.** `tablet/probes/21-empty-library.png` and `fold/probes/21-empty-library.png` repeat the same sentence and tonal Add podcasts twice, plus the toolbar command. The text begins at (192,208) and (1124,183) on T, (234,331) and (1093,301) on F. The directory and `DirectoryPreview.kt` independently explain zero subscriptions. Keep one prompt and make the spare pane useful with the existing feed example or a focused entry path. Avoid opening the keyboard automatically.
5. **Minor polish · P/T/F · commands and feedback · simplicity and plain language.** In `light/32-f2-03-episode → 33-f2-04-overflow`, one of two menu entries duplicates Download on the page. `PodListScreens.kt:809–818,859–864` supplies both. Keep the direct command and expose Share without a redundant one-item trip where space permits. In `feedback/03,04,04b,05`, align the one inconsistent message in `res/values/strings.xml` with its neighbors using *Moved Playlist “Outdoors” to Trash*. Preserve the working inverse handoff.

**Highest-impact side-by-side checks after fixing Sleep**

- **Phone** — Compare the same queue before and after starting its first and second Episodes, including the same-cover case. The finger can stay put, the next target stays predictable and the current item can be distinguished without introducing a title line in the player.
- **Tablet** — Compare a first local Library visit at 1280 dp and then 388 dp. The wide view gives one explanation and one ready path to enter a feed, while compact keeps a complete standalone empty state. Preserve the filled directory and dual-pane player.
- **Foldable** — Compare the same active Entry at enlarged scale on cover, flat, book and tabletop. Keep a stable ordinal, reduce competing secondary directory text if necessary and verify that the first readable row, required actions and typed work survive each change. Retain the measured hinge separation and check real touch reach on hardware.
