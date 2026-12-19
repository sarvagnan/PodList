| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things | 8.9 | 9.2 | 9.0 | 7.7 | 8.8 | 8.9 | 9.1 |
| BBEdit | 7.4 | 7.3 | 8.1 | 6.9 | 6.4 | 7.0 | 7.5 |

I recorded these judgments before opening PodList. In `things/02-project-headings.png`, the roughly 56 px task rhythm, section gaps and heading weight do most of the organizing. The trial text is faint. In `bbedit/30-settings-menus-and-shortcuts.png`, roughly 40 px command rows and aligned keys support dense scanning. Some command names truncate, “click to set” recedes and the literal artwork varies in weight. No prior PodList scores were exposed to me. I disregarded startup memory. This is an independent review using local UI_Guidelines at `3c214b3`.

## Frame

- **Task** — Find an Episode, put it in the intended place in a Playlist and keep listening through interruptions.
- **Targets** — Android phone (P), tablet (T) and book-style foldable (F). Figures in triples follow this order.
- **Era** — Current debug 0.1.0 based on 86a7c561, APK d05444cf900c55639c33188c50150cbf65fed50e144948680ab8094aae2059c2, compile 37.2, target 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0. Android 17 API 37 APKsim content and Android 16 API 36 emulator behavior, English, normal light/dark, light at 200% system type and a light system contrast round trip.
- **Posture** — Transient browsing and editing with background playback. Reacquiring the current item after an interruption matters as much as starting it.
- **Audience** — Primarily returning, intermediate listeners, with first-use guidance for people new to saved filters, queues and optional server sync.
- **Nearest exemplar** — Things for separating a quiet directory from actionable items, BBEdit for the command density of Settings. Android comparisons below govern platform judgments.
- **Character** — Owner-fixed Views / Playlists / Library, “View” vocabulary, PodList blue and artwork-led players without visible show or Episode names. Preserve the slim persistent transport and numbered queue cue too. Baselines are `sim/{phone,tablet,fold}/setup/03-first.png` and `light/00-start.png` in each sim directory.

**Android comparisons.** Under `examples/screenshots/published/`, phone `android-phone/buzzkill/01-pick-action-top.jpg` puts a consequence directly under the choice, as PodList does for an already queued Episode. Niagara’s `02-home-plum` uses one strong reading edge at lower density. PodList earns the extra column of actions for frequent playback, though it leaves less room for titles. On tablet, Calendar’s `02-week-with-month-pane.jpg` gives the working week about 69% of the width. PodList similarly protects the work area and caps the text column. Solid Explorer’s `01-selection-context-menu.png` and `02-view-options-panel.png` combine a count, shape and bounded options. PodList’s selection and menus work at a similar density, with stronger secondary text than the roughly 4.82:1 selected metadata in that reference. On Fold, Calendar’s `01-month-with-event-detail.jpg` gives each side about 46% and keeps the detail bounded. PodList also marks the source row clearly, particularly useful when the detail is below it. These are task comparisons, with no current Google phone reference assumed.

## Flows and measurements

Evidence paths below are relative to `podlist-grading/android-37/`. A leading folder like `feedback/` is inside each named target, except `sim/`, `supplement/`, `fallback/`, `settings/`, `audio/` and `trim/`, which precede the target. Numeric prefixes identify the actual PNGs and paired trees within a folder. Source references are exclusively under `frozen/`, including `docs/design/android.md`, the Android app, instrumented tests and local test sources.

I opened **857 of 857 PNGs** in contact sheets, enlarged selected screens and crops, sampled original pixels and inspected the paired trees. No screen was assessed solely from a tree. I did not inspect every image at native pixel size. The 100% designation below refers to system text scale. Counts by target are **285 / 277 / 295**. The complete image index is `inventory.tsv`, zero-based data records 0–237, 238–471, 472–719 respectively, then 720–728 supplement, 729–792 missing covers, 793–828 settings, 829–847 audio, 848–856 trim. This includes 177 visual JSON pairs, 36 reference, 179 control and 465 platform XML pairs.

**Runtime check.** I compared the 12 reference pairs per device and checked rectangle differences in `comparison.tsv`. Light setup 03, queue 11, expanded 15, sleep 16, Episode 32, View 41 and Settings 50 correspond to emulator setup 03, light 11, player 02/03, light 32/41/50. Dark actions 12, expanded 15, Add 36, View 41 and Settings 50 correspond to dark 12/02/26/31/33. All 31 anchors per target were present. Worst edge deltas were 0.381 / 0 / 0.410 dp, within 2 dp. No material additional divergence warranted replacing a flow. In-app appearance Undo, running times and simulated bars were excluded from comparisons. No double scoring. The separate no-cover run called `fallback` is an independent stress case.

**Images and method.** The settled strips for each sim target were setup 01-welcome → 02-server → 03-first and both light and dark 00-start, 10-playlists → 11-queue → 12-actions → 13-return → 14-paused → 15-expanded → 16-sleep → 17-return → 18-entries → 19-player → 20-mini, 30-library → 31-podcast → 32-episode → 33-add-from-detail → 34-return → 35-podcast → 36-add → 37-dismiss → 38-directory, 40-views → 41-view → 42-add → 43-return → 44-views, 50-settings → 51-return. Below, each transition uses emulator frames on both sides. I used the supplied runs, including `input/{tour,matrix,extras,probes,lifecycle,feedback}.py`, `{toolbar,fallback,settings,audio,trim}.py`, the matching logs, `run-info.txt` and `tests.txt`. No new runs. No timed flow data. Coordinates are original px unless specified. Allow 2 dp for unrequested core movement. A change of page, requested scroll, posture or scale is a new layout.

| Profile and geometry | Observed transitions and boundaries |
|---|---|
| P · Pixel 7, 420 dpi, 1080 × 2400, 411 × 914 dp | Rotation 0 → 1 → 0, 2400 × 1080 landscape, one task with rail. Portrait status ends at y136, mini Play spans y1967–2093, navigation y2127–2337. The transport clears both navigation and gesture area. |
| T · Pixel Tablet, 320 dpi, 2560 × 1600, 1280 × 800 dp | Rotation 1 changes to 800 × 1280 dp with rail and one content pane. In `probes/11-window-request` the actual freeform rect (892,102)–(1668,1482) is 388 × 690 dp. Default Entries remains in view with bottom navigation and Back below the caption. `12-full` restores the split with the same task. Mini Play y1414–1510 full size. |
| F · Pixel 9 Pro Fold, 390 dpi, 2076 × 2152, 852 × 883 dp | HALF_OPENED book rot0, tabletop rot1 at 2152 × 2076 (the initial rot3 request was corrected), CLOSED rot0 1080 × 2424 at 443 × 994 dp, OPENED flat. Inner mini Play y1926–2043. In book, art ends at x999 and Position begins at x1093 around x1038. In tabletop, art ends at y999, Position begins at y1237 and Pause spans y1442–1598 below y1038. |

### Task strips

| Strip on all three unless qualified | What actually happened |
|---|---|
| Setup 01–03, light 00, 50–51 | Local use and connection are separate choices. Server form leads to populated Views. Settings and Back retain context. Demo uses protocol 11. |
| F1 · light 10–13 including 12b, 15–20b, dark and large 10–15 | Default initially has the second Entry current. Playing the first gives Pause Episode and updates Now Playing. 12b pauses before expansion. The first row's Move up is unavailable. Across light 11 → 12 → 12b, the first transport stays at (786,558) / (2164,369) / (1803,527), squares 126 / 96 / 117 px = 48 dp. The next row stays at y848 / 541 / 796. Dark and large 14 → 15 also give zero displacement. At 200% the first buttons are at (912,772) / (2302,453) / (1920,726). |
| F2 · light 30–38, dark and large 20–28 | Deep Field → Episode with Resume → Add, then Back and Add from the row. Both routes show the active Default choice and explain that moving an existing Entry keeps progress. The enlarged sheet retains Play next and Play last. P dark 21 arrives without the IME. The deliberate Search Episodes tap 21a opens it and 21b closes it with focus retained, consistent with matrix.log. |
| F3 · light 40–44, dark and large 30–32 | Under 30 minutes shows six Episodes and opens Add in light. Both sim appearances show the sheet. Dark and large emulator 32 is a return, so no claim of a second large View sheet. |
| F4 · player, dark and large 01–07 including 05a/b | Paused expansion, Sleep with presets and Minutes, return, Entries, “Switch and play” with Commute 3 and Workshop 2, dismissal without switching, return and collapse. Presets reflow. Entries takes the artwork region on wide layouts, keeping transport available. Enlarged Fold reorganizes the panes. |
| F5 · editing 00–15 | 02 shows disabled effects with “Update your PodList server to change these settings.” No optional 03 Listening stats was reached here. 06 focuses the prefilled New View name. 10–15 search for “quiet”, show one Episode, open detail, return to that query and then Views. |
| F6 · editing 20–26 | Focus and “Weekend” survive rotation or cover change, restoration and reopening. extra.log still reports 5108 / 5159 / 5208 after the kill attempt. This establishes continuity with a live process only. |
| F7 and F8 · probes 00–10, light 21–23 where present | Long press → 1 selected → Ctrl+A selects 5 → Back exits selection → scroll. Entries → empty History with Show Entries → Listening Timeline with rewind guidance and dated changes → Entries. No selection reset inferred from deliberate Back. |
| F9 · lifecycle 00–03 | Local “Outdoors” returns in the same form, without forcing focus or IME. lifecycle.log shows 12310 → none → 12533 / 12064 → none → 12295 / 14316 → none → 14527. This is the demonstrated process-death recovery. |
| F10 · feedback 00–03 | The restored field needed a tap. “Default” produces inline “There’s already a Playlist called “Default”.” and disables creation. Correction clears it. Field origins stay (42,346) / (1236,208) / (1093,331) from 01 to 02. Commit bottoms 1496 / 848 / 1352 clear IME tops 1517 / 864 / 1372. Enter alone creates Outdoors and focuses Entries with Undo available. |
| F10 · feedback 04, 04b, 04c, 05–08 | Ctrl+Z puts Outdoors in Trash, count 1. While the snackbar is present only it offers Redo. After expiry the toolbar offers “Redo creating Playlist “Outdoors””. New Playlist retains focus and origin (817,157) / (784,64) / (751,155). P returns to directory, T/F show Default beside it. Ctrl+Shift+Z restores Outdoors, Undo and Entries focus. 06–08 retain that focus across contrast changes. |
| F10 · feedback 09, 10, 11, 11a, 12-dark-tab/next, 13-large-tab/next | History → Listening Timeline → Shift+Tab back to History → two Tabs to Find Episodes. Dark Timeline → Find Episodes, enlarged History → Timeline. Focus outline and tooltip move independently from the selected Entries underline. “Timeline” retains its full accessible name. |
| F10 · feedback 14, 16–17, supplement 18–20 | Second Undo has snackbar Redo only in 14. No 15 tap occurred. Help leads to Keyboard shortcuts and Done. At 18 P shows the directory, T/F still show Settings beside the directory. Toolbar Redo works in all three. 19 shows restored Outdoors with Undo, 20 has toolbar Undo after the notice expires. |

**Motion between layouts.** In `behaviour/02-expanded → 03-rotated → 04-restored`, Pause remains and Deep Field advances 0:23 → 0:28 → 0:34 P and 0:24 → 0:30 → 0:37 T. F 02 → 03-0-book → 03-1-tabletop → 03-2-closed → 03-3-flat advances 0:24 → 0:36 → 1:00 → 1:11 → 1:29. 06 → 07 → 08 or F 07-0…3 retain Deep Field and five Episodes. 09-tab → 10-second-tab goes Back → Subscription settings on P, Views → Playlists on T/F. T/F 11-hover highlights Play now while keyboard focus stays on Playlists. 11-right opens a contextual Play now / Add to a Playlist / Select Episode menu.

**Fold detail.** `fold/probes/01b-half-open → 01c-reset` and 05a-tabletop → 05b-tabletop-scrolled show independent panels. Counting galaxies moves from row y1423 to 1251, while the title and count stay at y1052 and 1121 and player remains at y1850. The upper helper is visibly sliced (finding 2). 11-closed → 11a-cover-dark → 11b-cover-large → 12-opened retains Default. In 13–16 cover Search already has selected “quiet”. The final field is “quiet”, with one match. There is no evidence for a doubled query.

**First use.** `probes/20 → 20a → 20b` shows Getting started at both scales, then Hide leaves a useful Add podcasts action. P 20a1 → 20a2 opens Add from the enlarged guide and returns to the guide. P 20c → 20e → 20f → 20g after Hide opens Add, dismisses the IME, then returns to Views. `fallback/phone/14-after-hide → 15-direct-add → 15-1-back → 15-2-back` repeats this. On all targets 21–24 from empty Library, one Back leaves Add visible with the keyboard dismissed, then Playlists is selected.

**No-cover and recovery strip.** `fallback/{phone,tablet,fold}/1-mini, 1-expanded, 2-mini, 2-expanded` show blue patterned DF 1/4 then warm MH 2/4, distinct in both sizes. 2a-before → 2b-error → 2c-recovered preserves the queue and transport geometry. `no-cover-server.log` records GET /api/sync/pull?since=26 returning 503 then 200 on all three. “The server couldn’t sync. Showing local data.” and Try again appear above the transport and clear on recovery. In 3/4 Ctrl+P produces Pause then Play. 5 Ctrl+F focuses empty Search, 5a receives “r” directly with 12 results, 6 Delete restores all 15. 7 Play next for the rice Episode → 8 Added 1 Entry with Undo → 9 MH 2/5 → 10 rice third after shipping → 11 switch → 12/13 Commute MH 1/3, Pause and advancing elapsed time. The logs show no IME over Entries or after switching. F 14–16 collapse, reopen and show Entries again after a scripted pause.

**Standalone Settings.** In `settings/<target>/01-enabled`, 02a/b/c-before → after, Volume boost, Normalize volume and Mono audio each change unchecked → checked on their own row, with an intervening reset tap. This does not establish mutual exclusion. 02a-after has toolbar Undo, 02b/c-after show snackbar Undo. 03 is the stats row, 04 empty Listening stats, 05 Settings again, 06 dark and 07 enlarged Settings. In `audio/<target>/`, only F reaches 02-trim, showing Off without a change. P/T return below that row. All reach empty stats 04, Settings 05, dark 07 and large 08. These outcomes agree with settings.log and audio.log.

Fresh `trim/<target>/01-settings → 02-trim → 03-selected` shows Off checked, Gentle, Balanced, Aggressive and Done. The heading and “Shorten long pauses without changing speech speed.” share x42 / 1188 / 1093 with vertical gap 21 / 16 / 20 px (8 dp). Choosing Gentle closes immediately, updates the row and offers Undo. These demonstrate preference state, with no evidence about processing quality or upgrading a server.

**A secondary shift worth separating from FLOW-01.** In light 11 → 12 → 12b, the show label Deep Field moves horizontally from x189 → 410 → 423 P, 1348 → 1521 → 1530 T and 1230 → 1439 → 1449 F as Now Playing and Current Entry take the leading position. The Episode title stays at (189,612) / (1348,410) / (1230,577) and the primary control stays fixed. This is a small scanning cost inside metadata. The recordings cannot establish the 500 ms boundary for attributing asynchronous changes to an input.

### Contrast, controls and implementation

I sampled solid foreground and adjacent background pixels, avoiding antialiased edges, and compared linearized sRGB relative luminance using (lighter + .05)/(darker + .05). I used 4.5:1 for normal text and 3:1 for essential non-text marks. No confirmed misses in these samples. This is not an exhaustive guarantee across all imagery.

| Image and role | Light | Dark or alternative |
|---|---|---|
| sim 00-start, rice title and metadata | #1b1b21 and #46464f on #faf8ff, 16.27 and 8.86 | #e4e1e9 and #c7c5d0 on #121318, 14.35 and 10.89 |
| sim 15-expanded, Speed and inactive seek track | #2b50c8 and #777680 on #f4f3fc, 6.18 and 4.07 | #b8c4ff and #918f9a on #1a1b23, 10.10 and 5.39 |
| Play, initials and trim 02 | White on blue 6.81. White on #274baa / #874021 gives 7.86 / 7.54. Trim heading 15.57 and help 8.48 | Small seek endpoint against the track is only about 1.52 / 1.88. The end of the track, separated thumb and elapsed/remaining labels independently convey its information. |
| feedback 01 and 12-dark-next, fallback 2b | #ba1a1a error against #faf8ff 6.13 | Focused Find Episodes #dfe1f9 on #535669 5.61. Try again #b8c4ff on #303038 7.71 |
| feedback 06 → 07 → 08 on P/T/F | “Make … active” #2b50c8 → #002781 → #2b50c8 on #faf8ff, 6.46 → 12.40 → 6.46 | Secondary text goes from 8.86 to 16.27. The selected tab stays fixed. Dark plus high contrast untested. |

**Accessibility.** I checked the action node and its speakable descendants, including icon actions, long-click, checked/selected state, inputs and slider roles. Among 3,142 / 4,396 / 4,720 enabled clickable XML occurrences and 1,242 / 1,710 / 1,673 JSON occurrences, **16 / 3 / 15 XML and zero JSON** had empty subtrees. All 34 were partial or occluded. **Confirmed fully exposed controls missing names are 0 / 0 / 0.** Examples include P `settings/01` y2109–2127 (18 px), T `fallback/5a` y862–958 with IME starting at 864, F `editing/10` and `fallback/5` y1361–1478 with IME at 1372, and F enlarged Episode actions y1880–1899. These deserve a traversal check when scrolled into view. An empty attribute on a parent with a named descendant was not counted as a miss.

Play/Pause, Back 15 seconds, Forward 30 seconds and Open Playlist expose actions separately. The mini and expanded artwork names identify show, Episode and ordinal where applicable. `EditorComponents.kt` defines radio and switch roles with state (around 196, 260), exposes button role and action labels (338–374) and supplies tooltips. XML generic Views can carry checkable state. `PlayerPresentation.kt:493–522` supplies Position with time semantics. Slider rectangles are about 44 dp tall (116 / 88 / 107 px), while the modifier sets a 48 dp minimum and P thumb bounds y1214–1340 exceed the track node y1219–1335. The effective hit region needs a physical boundary test. No measured tap miss is established. `MainActivity.kt` uses a restrained sp scale including 22/30, 17/24, 14/21 and 12/18. Skip numerals are parts of symbols.

**What the tests support.** Each target reports OK (9 tests), eight UiStabilityTest and one SheetFeedbackTest. Assertions cover independent Episode, Entry and mini actions at both scales, actionable icon names, a clipped Played value, enlarged Add context and actions, invalid Sleep minutes, stable first progress and sheet Undo clear of options. `checks/TEST-app.podlist.AdaptiveLayoutTest.xml` has 82 passing tests. Frozen `AdaptiveLayoutTest.kt` checks offset boundaries (around 777), 592 dp width, an off-center horizontal hinge at 376–388 in 884 × 852 (1158), retained item and offset (1276), resize anchoring (1334), delayed competing search results (1374) and retry behavior (1417). These are synthetic assertions. They do not measure frame pacing or real hinge clearance.

**Responsiveness and stale state.** `SearchScreen.kt:29–43,76–111` separates the query from result work, delays the lookup about 150 ms, dispatches work to IO, drops mismatched actions and retains rows on same-query refresh. `clearIfUnchanged` protects newer input. The deferred test completes “slow” after “latest” starts and checks that neither old nor premature new actions appear. F5 and fallback 5–6 show correct settled results. There is no instrumented late-edit strip across all saves and sync. The player limits clock updates to playback UI. `PlayerPresentation.kt:107–134` uses collectLatest for notices and collapses the sheet before an IO lookup and navigation to the active Playlist. A newer notice can supersede an earlier one, and the navigation callback could finish after another user choice. Neither race was observed. Test both with a held lookup and intervening input before changing the implementation.

## Cross-screen inventory

“Bar” means an inverse surface at bottom center above any mini player/navigation, with light-on-dark text in light mode and a contrasting action. “Tool” means a named icon in the trailing app bar after the transient action. Other text is on-surface, hints secondary, enabled actions blue or tonal unless indicated. “None” refers to the inspected states.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / connection | Populated Views | None | Local or server choices in body | None | None | None | Setup buttons below introduction | Inline explanation of storage |
| Views / Library | Results in list | None | None | None | Inline no Subscriptions + Add podcasts | None | Top trailing Search and creation, inline Add when empty | Numbered Getting started, Hide at top |
| Search / Episode / Add | Bar “Added 1 Entry to …” | None | Sheet choice of Playlist and placement | Bar → tool | None | None | Row Add / Play, sheet Play next and Play last at foot | Existing progress explained below choice |
| New Playlist / New View | Bar “Created Playlist …” | Red duplicate below Name | None | Bar → tool on creation | None | None | Create at form foot, disabled while invalid | Draft guidance near conditions |
| Directory / Entries | Bar “Moved … to Trash” or “Restored Playlist …” | Bar sync failure + Try again | None | Redo or Undo bar → tool | Inline no Entries + Find Episodes | None | Row Play, trailing actions | History points to Show Entries, Timeline explains rewind |
| Now Playing / Sleep | Icon and time change in place | None | Switch and play anchored menu | Existing tool when available | None | None | Center filled transport, timer action below input | Labeled presets, Episode date and next count |
| Settings / audio | Checked control or Gentle value, bar “Updated Playback settings” | None | Bottom sheet levels with radio state | Bar or tool | Stats body + Find something to play | Protocol 11 inline unavailable section, disabled values and server update instruction | Row switch or immediate choice, Done trailing | Helper under heading, Help and shortcuts lower down |
| Add podcasts | None | None | None | None | Inline name/feed prompt | None | Find podcasts at field | Deep Field and example feed URL below input |

**Mismatches charged to stability.** Playlist and insertion successes identify the affected object. Settings switches and Trim share one generic message even off-screen. After restoring Outdoors the notice describes restoration while the later command describes original creation. Both mismatches reduce confidence in which change Undo targets. The temporary handoff from bar to tool is consistent and intentional. Different capture times do not demonstrate a missing snackbar. On wide screens the global bar and the directory or detail toolbar can be far apart. The inline duplicate and global sync error have different scopes and appropriate different treatments. I found no same-kind primary action changing region at a fixed width.

## Checklist

Android has the shared 81 checks plus qualitative platform signals. Mac and web lists are out of scope. Coverage = (pass + fail) / (81 − N/A). The following is the full P checklist. T and F inherit every verdict except the two passes specified below. Passes are restricted to sampled content, observed flows or explicit implementation evidence.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 48 | 1 | 22 | 10 | 49/71 = 69.0% |
| Tablet | 50 | 1 | 22 | 8 | 51/73 = 69.9% |
| Foldable | 50 | 1 | 22 | 8 | 51/73 = 69.9% |

**Fail, minor on all three — COPY-01.** The command “Undo: Updated Playback settings” fails to specify which of at least four changes it will reverse. See finding 1. No major or blocker failure demonstrated.

| Pass IDs | Basis |
|---|---|
| FLOW-01, FLOW-02, FLOW-04, FLOW-06, FLOW-07 | F1 transport, F5/F6 focus, F10 field and keyboard clearances, 2a–c retry, local guide, History and matching Add placements. No observed unrequested core shift above 2 dp, lost input, hidden required reply or orphaned section. |
| KEY-04, KEY-08 | New View, Playlist and Ctrl+F focus, F10 bidirectional traversal and focus visible beyond tabs, Settings → Keyboard shortcuts with field exception. |
| DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | Inline recovery for reversible edits. Download notification rationale asks “Show download progress?” with reason and Continue / Not now. Sheets have Close or system Back, contextual single-layer switch menu dismisses to Entries. |
| CTRL-03, CTRL-04, CTRL-05, CTRL-06, CTRL-07 | Persistent Name and scoped Search labels, bounded fields, duplicate and invalid minutes validation, Material button feedback through IconButton/FilledIconButton, visible Play separate from related row menu commands. Enlarged primary transport is task-specific Android media treatment. |
| LIST-02, LIST-03, LIST-06 | Contextual list headers, View Sort choice panel backed by ViewSort and ChoiceRows, selected navigation and Off radio. |
| DATA-01, DATA-04, DATA-05 | F6/F9 preserve edits. F10 and supplement reveal the affected Playlist. HistoryActions.kt records inverse steps, groups typing, flushes drafts and reverses under the edit lock. Multi-step depth supported in code, one boundary exercised here. |
| DRAG-01, DRAG-03 | EntryDragging.kt:110–209 keys and tracks a move, offers alternate actions alongside Move up/down. AppModel.kt:252–284 records the inverse and requests reveal. Code evidence for reversal. |
| PTR-04 | EditorComponents.kt:338–374 action-specific PlainTooltip and F10 New Playlist tooltip. T/F additionally show pointer hover. |
| APPEAR-04, APPEAR-09, APPEAR-10 | Pixel samples above, coherent transport and navigation symbols, separated active surfaces and clear focus and selection. Motion quality remains unverified. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-07, TYPE-08 | MainActivity scale, regular through emphasized weights, multiline enlargement of Add and Sleep, mixed-case labels, curly quotes and apostrophes in F10 and retry. |
| COPY-02, COPY-03, COPY-04 | Specific correction at Name, local-data recovery, History and stats exits, sentence-case actions and tips. |
| AX-01, AX-02, AX-05 | Named independent actions and checked values as measured above. Selection count, text, underline and shape supplement color. Playback has visual progress and Pause, with no audio-only critical cue seen. |
| START-02, START-03, START-04, START-05, START-06 | Hide, subsequent empty Views and Settings Help. Optional local route. AndroidDownloads.kt, IncomingContent.kt and AppModel.kt scope the notification request to downloads and explain that notifications show progress and allow stopping a download. |
| WIN-03, TOOL-06, SET-01 | Geometry and posture strips, visible return to Entries and Getting started, central defaults with per-podcast options and playback controls in context. |

**N/O on all three** — FLOW-03, KEY-01, KEY-06, KEY-07, DLG-04, CTRL-08, LIST-07, DATA-06, DRAG-05, DRAG-06, PTR-03, APPEAR-03, APPEAR-05, APPEAR-11, TYPE-06, AX-04, START-01, EDIT-02, EDIT-05, RESP-01, RESP-02, FOOT-02.

**N/A on all three** — CTRL-02 (no checkbox tree), DLG-05 (no unexpected irreversible prompt in scope), LIST-01 and LIST-04 (feeds without tabular columns), LIST-05 (no persistent outline), COPY-05 (no generation), START-07 (no account creation), SIDE-03 (no user-hidden navigation pane).

**P only N/A** — FLOW-05 and SIDE-04, no persistent peer directory/detail pair. **T and F pass both** — in light 31/41 the panes share their app-bar edge and the active source remains marked. F book preserves the split, tabletop rotates the relationship and the cover uses one pane.

**Evidence limits.** No uninterrupted keyboard-only run, international layout, scroll keys, Esc sequence, list arrows, full clipboard round trip, complete scroll restoration after death, live drag outcomes, pointer shape, slow-operation cancellation, combined contrast modes, reduced motion, frame-by-frame transitions, three representative full prose lines, live TalkBack or switch input. Startup, per-character latency, 200 ms response, scroll hitches, release footprint and physical hinge feel are unmeasured. XML and PNG are sequential. The silent fixture and fictional feeds establish neither audible continuity nor production sync reliability.

### Android signals

N = Native, A = Adapted, N/O = unobserved, dash = outside the target. Verdicts cover the evidenced portion. No Foreign signal established.

| Signal | P | T | F | Basis and limits |
|---|---|---|---|---|
| L1 Navigation | N | N | N | Three equal destinations, top actions separate, Up on details. Rail at wide widths, bottom bar on P portrait, T freeform and F cover. |
| L2 Visual language | A | A | A | Blue transport, tonal selection, Material sheets and consistent icons. Artwork changes the content hierarchy without changing system controls. |
| L3 Density, text, system frame | A | A | A | 48 dp measured buttons, 12 sp floor in sampled labels, IME and bar clearance above. Seek semantics and F tabletop helper warrant follow-up. |
| B1 System navigation | N | N | N | F2/F5 and local Add Back behavior, selection exit, player PredictiveBackHandler at PlayerPresentation.kt:209. Gesture animation and cancellation unobserved. |
| B2 Preferences and access | A | A | A | System default, light/dark, 200%, measured system contrast change, separate player names. Only English and static accessibility exports verified. |
| B3 System surfaces and lifecycle | N | N | N | F9 and F10 recovery, Sharing.kt chooser, download channels and contextual permission path, local mode. No live permission-denial or share round trip. |
| L4 Uses the window | — | N | A | T rail and bounded list/detail, 560 dp Name field in full width and portrait. F uses narrower paired panes, stacked tabletop and cover drill-down. |
| B4 Input parity | — | A | A | Hover, secondary menu, focus, shortcuts, undo and direct search. Keyboard hot-plug and full selection traversal untested. No drawing surface requiring stylus or zoom. |
| B5 Windowing and transfer | — | A | A | T actual desktop resize and return, F window changes with draft intact. Entry reordering and SettingsScreen.kt:74–108 single URI OPML preview give implementation evidence. No live cross-app drop or F desktop trial. |
| B6 Connected displays | — | N/O | N/O | No external display transfer. The cover is a separate B8 observation. |
| L5 Fold-aware layout | — | — | A | Split positions measured on book and tabletop. Main controls clear the center. The upper scrolling edge leaves one helper partial. |
| B7 Fold continuity | — | — | A | Playback counter, podcast, draft, selection and independent lower scroll survive the tested changes. No claim of audio quality or every scroll offset across poses. |
| B8 Cover and inner displays | — | — | N | Cover uses actual compact layout, including dark, 200%, active query and Default. Reopening reestablishes inner detail. |

## Scores

These are independent task judgments. All numeric category scores below match the **Strong** anchor (7.0–8.9). The layout and recovery choices are deliberate. The remaining costs are small but recur, particularly when recognizing an Episode or reconstructing an edit. Behavioral scores are partial in scope and use emulator input, tests and code. Looks and Behaves are judgments of the relevant signals, weighted (Looks + 2 × Behaves) / 3. No blocker (4.9) or major (6.9) cap applies. COPY-01 affects Clarity without a numeric cap. The lowest stability band limits Consistency to 8.9 on each device. The Overall ceiling is the lowest category plus 2.0, bounded by 10. Overall is holistic.

### Android phone

Stability **8.4 light / 8.5 dark / 8.2 enlarged / 8.5 light high contrast (partial)**. Light 11 → 12b and feedback 01 → 02 keep controls still. Dark 21 → 21b and large 14 → 15 track requested changes only. Probes 20e → 20g preserves the return path despite the tall IME. Feedback 06 → 08 leaves focus at (42,537). The generic audio feedback and restoration wording weaken the otherwise predictable system. Limiting category Clarity 7.8 gives an Overall ceiling of 9.8.

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.4 | Light 31 and large 23 keep show, title and status distinct through wrapping. Long titles compete with two trailing actions. | Legibility |
| Hierarchy | 8.3 | Expanded 15 gives Play a clear center. Same-show artwork makes the date and ordinal work harder. | Recognition |
| Spacing & density | 8.2 | 48 dp actions stay aligned at 411 dp. Large Add keeps placement choices in reach with little spare height. | Proximity and reach |
| Color & contrast | 8.7 | 8.86:1 secondary text, 6.81:1 primary icon and reversible stronger contrast. Endpoint is subtle. | Accessible emphasis |
| Iconography | 8.1 | Skip direction, Play and queue read as a family. Two different playlist glyphs require learning. | Familiarity |
| Consistency & polish | 8.2 | Stability 8.4 / 8.5 / 8.2 / 8.5. F10 keeps New Playlist stationary through the action handoff. | Spatial constancy |
| Clarity | 7.8 | Add explains duplicates well. Generic Undo and tiny identity changes after MH → MH are weaker. | Specific language |
| Platform fit | 8.5 | Looks 8.6, Behaves 8.5. Bar, Back, IME, contrast and restored form work together. | Platform conventions |
| Interaction & feedback | 8.4 | Ctrl+F accepts direct input, validation is local, failed sync leaves the queue usable. Exact timing unknown. | Feedback and recovery |
| **Overall** | **8.2** | Reliable one-handed playback and good recovery. A returning listener still has to decode small cues to verify a same-show switch. | Task fit |

### Android tablet

Stability **8.5 light / 8.6 dark / 8.4 enlarged / 8.6 light high contrast (partial)**. Light 11 → 12b, dark and large 14 → 15 hold row actions. Feedback 06 → 08 keeps Entries at (1236,353). Probes 11 → 12 preserves Default through an actual size-class change. Feedback 04b → 04c and supplement 18 → 20 preserve the task but put related feedback far apart. Limiting category Clarity 8.0 gives a ceiling of 10.0.

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.6 | View and Episode rows share a readable left edge. Bounded Settings descriptions avoid running across 1280 dp. | Readability |
| Hierarchy | 8.5 | Library keeps the source visible beside detail. In supplement 18 a global history command sits over unrelated Settings. | Context |
| Spacing & density | 8.6 | 172 px row pitch in the opening queue, 96 px actions, bounded editor and wide player. Very sparse empty directory spreads feedback out. | Density suited to task |
| Color & contrast | 8.7 | Clear selected fill and marker, high-contrast state, dark focus and distinct hover. | Redundant cues |
| Iconography | 8.3 | Rail labels and New Playlist tooltip reinforce compact symbols. Toolbar history still depends on its label. | Discoverability |
| Consistency & polish | 8.4 | Stability 8.5 / 8.6 / 8.4 / 8.6. Bounded sheets and stable rows, with a long gaze shift for Redo. | Predictability |
| Clarity | 8.0 | Simultaneous context helps identify the active Playlist. Audio Undo and the global history scope remain vague. | Plain language |
| Platform fit | 8.7 | Looks 8.6, Behaves 8.8. Rail, context click, hover and 388 dp desktop recovery earn the grade. | Window and input adaptation |
| Interaction & feedback | 8.6 | F7 selection and F10 forward/reverse focus, shortcut recovery and real toolbar Redo work. No live transfer trial. | Multiple input paths |
| **Overall** | **8.4** | The extra area pays off in browsing, editing and transport. The largest remaining cost is connecting feedback to its source. | Continuity of work |

### Android foldable

Stability **8.4 light / 8.5 dark / 8.1 enlarged / 8.5 light high contrast (partial)**. Behaviour 02 → 03-3 and editing 23 → 25 preserve the task across layouts. Probes 05a → 05b isolates scrolling correctly but leaves the upper helper cut. Cover 11 → 11b → 12 retains the Playlist. Dark and large 14 → 15 keep the action stationary. Feedback 06 → 08 holds Entries at (1093,507). Limiting category Spacing & density 7.9 gives a ceiling of 9.9.

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.3 | Cover 11b reflows large labels. The tabletop subtitle has only a strip of its line visible. | Legibility through resizing |
| Hierarchy | 8.5 | Book separates art and controls. Tabletop keeps title/count and transport anchored as Episodes scroll. | Visual order |
| Spacing & density | 7.9 | Art and seek clear the fold, but the 108 px visible selection row at the upper seam feels unfinished. | Edge clearance |
| Color & contrast | 8.6 | Dark cover preserves selection, stronger system contrast reaches the inner display and fallback initials exceed 7.5:1. | Adaptability |
| Iconography | 8.2 | Persistent controls remain recognizable when the rail becomes a bar. Initials identify the source more readily than the item. | Recognition |
| Consistency & polish | 8.2 | Stability 8.4 / 8.5 / 8.1 / 8.5. Strong continuity across layouts, with a partial helper and shared wording issues. | Stability |
| Clarity | 8.0 | Explicit switch consequence and entry counts help, while repeated artwork and separated date need interpretation. | Context and orientation |
| Platform fit | 8.8 | Looks 8.7, Behaves 8.9. Book, tabletop and cover each serve a purpose and keep the active task. | Fold-aware continuity |
| Interaction & feedback | 8.6 | Advancing playback, Weekend continuity, real Outdoors recovery and cover query survive. Physical hinge and live speech unknown. | Preserve user work |
| **Overall** | **8.3** | The strongest posture handling in this set. The inner seam and compact identity cues keep the result short of exemplary. | Task fit across displays |

## Ranked findings and next step

1. **Minor defect · P/T/F · COPY-01, clarity and forgiveness.** In `settings/<target>/02a-volume-after`, `02b-normalize-after`, `02c-mono-after` and `trim/<target>/03-selected`, four changes collapse to “Updated Playback settings”. In `settings/<target>/04-stats` the generic command remains after the edited row has gone. `ScreenActions.kt:170` maps two change types to one resource in `strings.xml:535`. Generate the label from the changed preference and value and reuse it for history, for example “Set Trim silence to Gentle”. For a multi-setting change preserve the group description. Compare all four edits after leaving Settings. Each single edit should still be identifiable by sight or speech without lengthening the action row at 200%.
2. **Minor visual cost · F, highest-impact Fold opportunity · spacing and legibility.** `fold/probes/05a-tabletop.png` and `05b-tabletop-scrolled.png` both show “Change Download Rules together” at y1016–1038, only 22 px (9 dp). The row has 108 px (44.3 dp) exposed at the upper scroll edge. `PodListScreens.kt:507` supplies the ordinary two-line NameRow in a shallow pane. This is secondary scrollable copy, with no demonstrated loss of the action or hinge overlap. In short tabletop panes try a one-line row with at least 48 dp height and preserve the explanation in semantics and on the selection page. Side by side, a full row should clear the seam without moving lower title, list or transport. Verify enlarged type before adopting it.
3. **Design opportunity · P foremost, also T/F · recognition over recall.** Compare `fallback/phone/2-expanded.png` with `12-switched.png` and the corresponding wide frames. Two different Episodes share the same large MH art. The strongest distinguishing cues are far apart, 2/4 vs 1/3 over art and Nov 3 vs Nov 6 near the bottom. The mini player has still less context. This follows the owner’s show-level artwork choice. Move the existing date next to the ordinal when space permits, preserving opaque contrast, full spoken identity and the 48 dp controls. At compact widths retain a direct route to the current Entry. In a side-by-side comparison a listener should distinguish the two items at one glance without visible names, extra chrome or shifting Play. A date alone cannot disambiguate two releases on one day.
4. **Minor inventory mismatch · T foremost, also F/P · proximity and consistent wording.** In `tablet/feedback/04b-undo-settled.png → 04c-after-snackbar.png` the Redo action center moves from (1910,1471) to (736,112), roughly 898 dp diagonally, while New Playlist remains fixed. The transient and persistent actions have distinct purposes. The more consequential issue is `supplement/tablet/18-toolbar → 19 → 20` where the action appears above Settings, restores a Playlist and later says “Undo: Created Playlist”. `HistoryActions.kt` retains the original edit description while generating separate restoration feedback. Keep the stable handoff, but give the tooltip and spoken action an explicit effect such as “Restore Playlist “Outdoors”” or “Move Playlist “Outdoors” to Trash”. Compare the wide Settings and directory cases side by side. Both should make the affected object and outcome apparent, with one reversal action, unchanged focus and no duplication.

The first change is the smallest shared improvement. Before making stronger claims, prioritize TalkBack traversal across clipped edges and the seek control, a delayed-work test with intervening navigation, and timed physical-device input and scrolling. This audit ends with recommendations. No implementation or iteration was performed.
