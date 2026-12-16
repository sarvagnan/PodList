Things 9.1 9.3 9.0 8.0 8.7 8.8 8.9
BBEdit 7.5 7.4 8.2 6.7 6.2 7.2 7.5

# PodList for Android · independent audit · 16 December 2026

Calibration order is Typography, Hierarchy, Spacing & density, Color & contrast, Iconography, Consistency & polish, Clarity. I scored the two original PNGs first. Things’ project headings and regular list intervals make the next group immediately apparent, though the quiet note outlines and trial text carry less well. BBEdit’s paired menu and shortcut columns make a dense job tractable, with more effort spent decoding tiny symbols, cut names and pale assignment hints. No prior PodList scores or reviews seen. I disregarded startup memory. The only comparative grades used were the prescribed UI_Guidelines references.

## Frame

A listener finds an Episode, decides where it belongs and controls playback while doing something else. Frequent listening calls for obvious controls and short glances. Library maintenance warrants denser lists, selection and shortcuts. The app’s character comes from three independent destinations, saved Views, blue action ink, small artwork and an unusually quiet, artwork-led transport. I kept the owner’s terminology, navigation, blue and absence of visible podcast or Episode names on both players fixed.

**Era and scope.** UI_Guidelines 05ce726, Android core and platform signals. Frozen tree based on f98800b0, debug 0.1.0, same APK 2b911411…e69cb, min 34, target 37, compile 37.2, Compose BOM 2026.09.00, Material 3 1.4.0. Expressive is optional. English fictional library, one silent audio asset. Software rendering on Android 16 API 36 Google APIs x86_64 emulators supplies behavior. Flat API 37 APKsim supplies settled 100% app pixels. This is an audit of recorded runs, with no new execution. All evidence paths below are relative to `podlist-grading/android-32/`. Kotlin references mean `frozen/apps/android/app/src/{main,test,androidTest}/kotlin/app/podlist/` as appropriate. Design intent comes from `frozen/docs/design/android.md`.

| Device | Actual windows and posture | Closest comparison |
|---|---|---|
| P · Pixel 7 | 420 dpi, 1080×2400 ≈411×914 dp, rotation 1 reverses axes. Short landscape uses a rail and one detail. | Niagara for scanning and BuzzKill for explained choices |
| T · Pixel Tablet | 320 dpi, 2560×1600 = 1280×800 dp, rotation 1 gives medium 800×1280. Freeform 388×690. | Calendar’s week plus month, Solid Explorer’s options |
| F · Pixel 9 Pro Fold | 390 dpi, 2076×2152 ≈852×883 dp, book at rotation 0, tabletop 2152×2076 at 1. Closed 1080×2424 ≈443×994 dp at logged 390 dpi. | Calendar’s month plus detail, phone references on cover |

### Side by side

I opened the published Android images in the local gallery. Numerical reference contrast and pane proportions below credit Sol’s linked Android grades. These are visual comparisons only. The gallery lacks a current Google phone podcast analogue, and its 2024 tablet and 2025 Fold Calendar examples establish layout precedent only. No imported platform chrome stood out. Even on generous widths, the Episode menu hides Share behind ⋮. The Fold also devotes most of the top half to the parent list in tabletop.

| Dimension | P · queue and choices vs Niagara 02-home-plum and BuzzKill 01-pick-action-top | T · Library vs Calendar 02-week-with-month-pane and Solid Explorer 02-view-options-panel | F · Library vs Calendar 01-month-with-event-detail |
|---|---|---|---|
| Type | More levels than Niagara’s names. Title plus time works like BuzzKill’s action plus explanation. | Fewer tiny competing labels than the time grid. | Wrapping preserves more than Calendar’s clipped event chips. |
| Hierarchy | Current marker and Resume give stronger local direction than an even launcher list. | Parent stays marked while detail takes priority, as the week does beside its month. | Clearer source selection than Calendar’s unmarked event. |
| Space | More information per row, variable 86–110 dp pitch in 11-queue. Less enclosure than BuzzKill’s cards. | 592 dp detail is 46% of window vs the week’s ≈69%. Good for prose, sparse for four Entries. | 328/≈419 dp directory/detail after rail and gap vs ≈46% each in Calendar. More title room on the right. |
| Color | Stable opaque text backings, secondary 8.86:1 vs BuzzKill’s reported 5.2:1. | Faint separators are redundant here. Calendar’s 1.39:1 grid has to locate events. | Secondary 8.86:1 vs 6.18:1, with explicit edge marks. |
| Icons | More small adjacent commands than either, especially drag and queue. | Familiar Material set. Solid Explorer’s grouped options explain themselves better than the pencil. | More repeated action pairs than Calendar. The same glyphs carry to cover. |
| Polish | More orderly action columns than the variable wallpaper composition, less distinctive art without covers. | Bounded sheets preserve context like Solid Explorer’s panel. Large empty fields remain. | Hinge changes and persistent transport give demonstrable continuity beyond the flat reference. |
| Clarity | BuzzKill explains consequences in place. Play next on an existing Entry leaves the outcome implicit. | Source and destination are easier to connect than a floating panel, Share takes an extra step. | Stronger parent link, less content visible at once in tabletop. |
| Platform | Bottom destinations and contextual sheets suit ordinary Android content navigation. | Rail, resize and pointer input fit the window. | Actual book, tabletop and cover adaptations substantiate the split. |

## Flows and measurements

**Images inspected.** All **769** indexed PNGs, P 247, T 259, F 263, plus the separate `tablet-block.png`. I opened scaled image strips across the entire set, checked details at native resolution and sampled original pixels. No screen judged from trees alone. For an exact image list without repeating 769 paths, these are inclusive **zero-based data row numbers** in `inventory.tsv` (header excluded), using its `png` and matching `tree` columns. These are also the image identifiers used below.

| Strip | P | T | F |
|---|---:|---:|---:|
| sim dark / light / setup | 0–27 / 28–55 / 56–58 | 234–261 / 262–289 / 290–292 | 470–497 / 498–525 / 526–528 |
| behaviour | 59–69 | 293–305 | 529–545 |
| dark | 70–98 | 306–332 | 546–572 |
| editing | 99–118 | 333–352 | 573–592 |
| feedback | 119–140 | 353–374 | 593–614 |
| large | 141–167 | 375–401 | 615–641 |
| lifecycle | 168–171 | 402–405 | 642–645 |
| light | 172–203 | 406–437 | 646–677 |
| player | 204–212 | 438–446 | 678–686 |
| probes | 213–230 | 447–466 | 687–716 |
| setup | 231–233 | 467–469 | 717–719 |
| supplement | 723–725 | 726–728 | 720–722 |
| fallback | 739–748 | 749–758 | 729–738 |
| replay | — | 759–768 | — |

Each sim light/dark strip runs through 00-start, 10-playlists, 11-queue, 12-actions, 13-return, 14-paused, 15-expanded, 16-sleep, 17-return, 18-entries, 19-player, 20-mini, 30-library, 31-podcast, 32-episode, 33-menu, 34-return, 35-podcast, 36-add, 37-dismiss, 38-directory, 40-views, 41-view, 42-add, 43-return, 44-views, 50-settings and 51-return. Setup is 01-welcome, 02-server, 03-first. Compared all 31 anchors per target in `comparison.tsv` with the corresponding controls. P max 0.381 dp, F 0.410 dp, T 0 outside setup. T setup Play [1340,1423,1436,1519] vs [1340,1414,1436,1510] differs by 4.5 dp. I excluded **all** 290–292 diagnostic images and used 467–469. No additional material anchor discrepancy. In-app appearance Undo, clock, playback cursor and differences in scripted routes were kept distinct. I scored each settled view once. No sim bars, IME or simulated hinge inference.

Runs and measurement sources include each target’s `run-info.txt`, action logs and XML, the sim Compose JSON, `input/{capture,connect,tour,matrix,extras,probes,lifecycle,feedback}.py`, `toolbar.py`, `fallback.py`, `replay.py`, their launch scripts and the corresponding fixture and HTTP logs. Coordinates below are raw px, left/top then right/bottom where supplied. Compare within one runtime, allowing 2 dp (5.25/4/4.875 px). Intentional navigation, scrolling, font changes and rotations are excluded from drift. The recorded steps permit endpoint comparisons. They cannot resolve unrecorded motion, announcement timing or a late race between frames. No timed runs or p75 values.

### Task results

- **Setup and local start.** Local first, optional server second. The focused Server address has a persistent label, HTTPS example, disabled empty submit and explanation of separate Libraries. T and F actions are both ≈528 dp wide. Populated starts show three Views and Latest Episodes, with a named no-match explanation on wide screens. Local probes 20 → 20a → 20b show the numbered guide, enlarged guide and successful Hide. P 225 requires scrolling to finish the guide. P 226 then has three rules and no route to add a first podcast in the content area. T 462 and F 712 retain “No Subscriptions yet” and Add podcasts. All three show an actionable empty Library in 21, a focused lookup with examples in 22 and the keyboard dismissed in 23.
- **F1, Default.** Market Hours is initially second and current in light 11-queue. Play from here on the first Entry makes Deep Field Now Playing. Pause leaves Current Entry, 1/4, with separate row play and menu. Entry actions offers Add, Remove and discrete moves including disabled Move up at the top. The earlier feed’s 45 min and the loaded 37:20 reflect the shared fixture MP3. The label, bar and time together convey position. See `input/fixture.py`, `input/seed/library.json` and the duration identity checks in UiPerfReviewFixesTest.
- **F2.** Library groups three subscriptions under Stream. Deep Field opens five Episodes. P dark 21 → 21a → 21b and `matrix.log` show Search Episodes unfocused on entry, focused with IME after deliberate tap, then still focused without IME after Back. The quiet edge of the solar system opens with Resume, Add, Mark Played, Star and Download. The overflow repeats Download beside Share Episode. Return preserves the podcast. The Add sheet identifies the Episode, Default as active, Commute, Workshop and New Playlist, then Play next and Play last. Dismissal is demonstrated. No insertion or share was executed.
- **F3 and Settings.** Under 30 minutes gives six results with filter and sort. The light and sim dark sequences show the Add sheet. Emulator dark and large go from 31 to 32 without it. Those runs demonstrate return only. Settings and Back preserve destination context. Editing 02–05 also visits Listening stats, where the period tiles and minute scale remain visible above a scroll boundary.
- **F4.** Paused stills show elapsed and remaining time, large transport and four labelled actions. Sleep includes 15/30/45/60 minutes, End of Episode and custom Minutes with Start timer. Back restores the player. Entries replaces artwork alongside controls on T and regular flat F, and opens a list with compact transport on P and enlarged F. All three player 05a frames offer Commute (3) and Workshop (2), 05b returns to Default, then the player collapses. No switched queue or running timer established by those taps.
- **F5–F6.** Search the Library filters 15 → 1 for “quiet”, offers Save as a View and preserves query and result after detail and Back. New View has a match count and footer. New Playlist “Weekend” stays focused during P landscape, T portrait and F cover, returns to its original bounds and survives background/reopen. P landscape 116 has field x178–1602, Discard x1663–1936 and Create x1999–2358, all above IME. `extra.log` still shows P 4980, T 5798 and F 5006 after the kill request. This is background evidence only.
- **F7–F8.** Long press → one selected → Ctrl+A → five checked and “5 selected” → Back clears. Selection replaces bottom chrome while preserving wide navigation. Counting galaxies moves up 55 px P and 63 px T in the ordinary scroll probe, unchanged on flat F. Entries → History shows a useful empty explanation and Show Entries. Listening Timeline lists listening and addition events with a Rewind preview explanation. Returning restores Entries. No rewind executed.
- **F9.** Local `lifecycle.log` before Home / after kill / reopened reads P 12045 / none / 12262, T 12707 / none / 12947, F 14590 / none / 14802. Images 171/405/645 have the “Outdoors” EditText focused, uncommitted, in the right task. This is process-death recovery on all three.

### F10 and supplementary checks

- **00–03.** Ctrl+A replacement with Default shows ‘There’s already a Playlist called “Default”.’ under Name in red and disables Create Playlist. Correcting to Outdoors clears the error and enables Create. Enter commits without a fallback tap. Entries receives focus, with Find Episodes and an inverse ‘Created Playlist “Outdoors”’ snackbar offering Undo.
- **04, 04b, 04c.** Ctrl+Z returns to the directory, focuses New Playlist, increments Trash to 1 and reports ‘Moved Playlist “Outdoors” to Trash’ with Redo. At 04b P/F retain the snackbar. T 358 XML still has Redo at [1852,1423,1968,1519], while its later PNG has lost the snackbar and already shows the redo arrow. The T [688,64,784,160] crop has the same 313 solid #46464f pixels as 359. All 04c frames have just the toolbar ‘Redo: Created Playlist “Outdoors”’. This is a timed handoff with stable adjacent buttons. No demonstrated duplicate or missing command.
- **05–08.** Ctrl+Shift+Z restores Outdoors with Entries focused, ‘Restored Playlist “Outdoors”’ and Undo, then the descriptive toolbar Undo. System contrast changes pixels and returns to baseline below.
- **09–13.** On every device 09 History → 10 Listening Timeline → 11 History (Shift+Tab) → 11a Find Episodes after two Tabs. After resetting with two reverse Tabs, 12-dark-tab focuses Listening Timeline and 12-dark-next Find Episodes. The enlarged 13-tab and 13-next focus History then Listening Timeline. The enlarged visible “Timeline” keeps its full XML name. Entries remains selected, with its underline separate from the moving ring. P 130 History [278,537,514,663], 133 Find Episodes [42,786,392,912], T 367 [1124,543,1395,639], F 607 [1093,738,1424,855]. A focus change alone never activates a tab.
- **14–20.** 14 again shows snackbar Redo. There is no 15 showing a toolbar tap. Help 16/17 lists Ctrl+F, Ctrl+P, Ctrl+A, Ctrl+Z, Ctrl+Shift+Z, scope guidance and Done. In `supplement/*/18-toolbar.png` P shows the directory, T/F still have Settings alongside it. All have named toolbar Redo. 19 restores Outdoors with snackbar Undo, 20 shows toolbar Undo. The labels make sense in sequence.
- **No artwork.** `fallback/*/{1,2}-{mini,expanded}.png` and T replay show pale monograms DF → MH, 1/4 → 2/4, 3 next → 2 next, Nov 5 → Nov 3 expanded. The mini artwork button and expanded image identify podcast, Episode and ordinal in XML. The normal fixture also uses initials, in different publisher colors. This tests absent artwork, not arbitrary failed downloads or two identical covers in succession. Ctrl+P in 3 and 4 yields Pause then Play on MH. Ctrl+F in 5 opens focused Search the Library, 15 Episodes and IME. T repeats these outcomes in both runs.
- **Server error.** The port 8766 fixture omits artwork and gates sync reads. `phone-sync.log`, `fold-sync.log` and `replay/tablet/replay-server.log` show GET pull since 26 returning 503 at 22:13:04, 22:19:47 and 22:26:16 respectively, then 200. T original `tablet-sync.log` has no such request during the two-second interval. Images 753–755 have no error. Replay uses eight seconds on Home. In the three confirmed 2a → 2b → 2c runs, “The server couldn’t sync. Showing local data.” and Try again appear and clear. Retry ends at y1916/1375/1878, above the mini bar at y1938/1392/1899. This establishes recovery from injected server failure only.

### Geometry and stability ledger

All triples use P / T / F order. The following repeated rects have **0 px** change in left and top across the indicated checkpoints unless stated. They measure app behavior, independent of the cross-runtime comparison.

| Same-run checkpoints | Measured anchor |
|---|---|
| light 11, 12, 12b and dark 13, 14, 15 | First Play from here ↔ Pause Episode at (786,558) / (2052,369) / (1803,527). Next row play at (786,848) / (2052,541) / (1803,796). |
| large 13–15 | First action at (912,932) / (2198,575) / (1920,875). Entry actions moves below it by design, exactly 126 / 96 / 117 px, preserving two 48 dp targets. |
| player and dark 02 → 04 → 06 | Expanded Play (393,1451) / (1848,713) / (1470,1007). T and F also hold through 05 Entries. P’s explicit page change puts Play at (477,1990). |
| large 02 → 04 | Play (393,1417) / (1863,716) / (1036,1416). T holds through 05, F uses nested transport at (1114,1947). |
| light 36 Add vs player 03 Sleep | Play last and Start timer share trailing/bottom edges (1038,2295) / (1888,1504) / (1779,2035). |
| editing 10–12, 14 and feedback 00–02 | Search and Name both start at (42,346) / (1124,208) / (1093,331). Search inserts Save as a View below the field. P count moves 580 → 706, a prompted 48 dp secondary shift. |
| feedback 00 → 01 → 02 | Create Playlist [679,1370,1038,1496] / [1968,752,2244,848] / [1699,1235,2037,1352]. Error never displaces it. |
| feedback 04 → 04c | New Playlist (817,157) / (784,64) / (751,155). Toolbar Redo appears to its left, focus stays put. |
| fallback P 743–745, replay T 763–765, fallback F 733–735 | Current MH row [0,827,1080,1114] / [1092,525,2276,695] / [1054,776,2076,1043]. Play [512,1967,638,2093] / [1340,1414,1436,1510] / [1110,1926,1227,2043]. Both edges and sizes unchanged throughout. |

**Rotation and window changes.** P behaviour 61–63 keeps Pause at elapsed XML times 0:24 → 0:31 → 0:37. T 295–297 gives 0:29 → 0:36 → 0:43 and changes from split to stacked and back. Both preserve Deep Field through the second rotation. Back then Subscription settings receive P Tab focus, Views then Playlists on T/F. T/F 11-hover tints Play now, 11-right opens Play now, Add to a Playlist and Select Episode over the row. T probes 457–459 retain Default across a real freeform task at [892,102,1668,1482] in `tablet/probes.log`, with compact bottom destinations and Back [900,118,996,214], then restore both panes. No visible caption collision. Desktop caption handling with a live title bar remains unverified.

**Fold.** `fold/matrix.log` and `probes.log` confirm HALF_OPENED, CLOSED and OPENED and correction of transient rotation 3 to 1. In 531–535 XML the same playing Entry advances 0:24 → 0:36 → 0:59 → 1:11 → 1:28, with Pause throughout. PNG clocks can lead the XML. Book art ends x999 and Position begins x1093 about the x1038 split. Tabletop art ends y999 above y1038, Pause starts y1442 below. Podcast 538–541 retains Deep Field through the same changes. In 695 → 696 the upper directory ends y1038, lower Back stays at (462,1057), Counting galaxies moves y1522 → 1348, and mini Play holds (1148,1850). The partial first row is scrolled underneath a pinned heading. About 254 dp (618 px) are available for the lower list. Cover 702–704 preserves Default in light, dark and 200%, then 705 restores two panes. 706–709 go to Views and Search. “quiet” was already present at 14 with one match. Appending produces “quietquiet”, zero results and Clear search at 15/16. That is a valid result.

### Accessibility and pixel checks

I scanned all 592 emulator XMLs for app clickable, long-clickable, focusable, checkable or progress/seek nodes and inspected grouped names, states, bounds and corresponding controls. Occurrences include repeats. P/T/F respectively have 1,641/2,355/2,408 Buttons, 900/1,533/1,530 generic Views, 462/537/546 TextViews, 235/302/308 ProgressBars, 45/46/51 EditTexts and 19/30/26 SeekBars. In all 177 sim trees 1,239/1,702/1,677 clickable virtual nodes had text or a description in the subtree, including diagnostic controls. These are separate checks, not unique actions.

**Zero confirmed unnamed fully visible actions.** Empty subtrees before clip review were **1 / 16 / 5**. P 104 has 29 px of the next editor row. T has fifteen 25 px bottom fragments at y1367–1392 and a 14 px Settings fragment in 401. Two additional T fragments (406,469) expose child actions but no row title in 34 px. F 630/634/636 show 19 px edges. F 580 and 738 report a full 117 px row from y1361, but the Search viewport and visible IME boundary are y1372. Only 11 px precede the keyboard. These are clipped virtual rows, worth checking through actual traversal. I did not count them as missing labels or assume they are skipped by TalkBack.

The Mini Button owns its full description, the expanded art has its own identity, and row actions remain separate Buttons. P 194 Default is a checked selectable row with a label and inert radio child. P 202 Volume boost is an unchecked actionable parent with a text child and Compose Role.Switch. Entries is selected while History gains focus. SeekBar has a “Position” child and code supplies elapsed/total state, progress bars expose Playback Position with time in code. XML does not serialize every range value or spoken phrase. Seek semantics measure 116/88/107 px (≈44 dp) despite `PlayerPresentation.kt` specifying Slider height ≥48 dp. Verify edge input before concluding a hit defect. The sheet handle’s inner 32 dp ornament also differs from its clickable 48 dp wrapper. Repeated Play now commands are intelligible in row order but weak in an isolated actions list. No live speech, switch traversal or physical hit test.

**Rendered sRGB.** Relative luminance ratios use solid foreground interiors and their actual backing, excluding antialias fringes, disabled states and publisher artwork. Thresholds 4.5:1 text, 3:1 large text and necessary non-text. Zero measured failures among these samples.

| Role and samples | Pixels and ratio |
|---|---|
| sim light 11-queue, 32-episode on each | #1b1b21 and #46464f on #faf8ff 16.27 and 8.86. #2b50c8 on surface 6.46, white on Resume 6.81. Current label on #efeffc 5.97. |
| sim dark same views | #e4e1e9 and #c7c5d0 on #121318 14.35 and 10.89. #b8c4ff on surface 10.93, #002781 on filled primary 7.70. |
| 15-expanded and emulator mini | #777680 on #f4f3fc seek 4.07, on #e9e7f1 mini 3.66. #918f9a on #1a1b23 and #282a32 5.39 and 4.50. Active portions also differ in thickness and gap. |
| Feedback 01, fallback/replay 2b, expanded fallback | Error #ba1a1a on light 6.13. #f2f0fa and #b8c4ff on #303038 11.60 and 7.71. #171b2c on #dfe1f9 monogram 13.24. |
| 06 → 07 → 08 focused Entries on P 127–129, T 361–363, F 601–603 | #2b50c8 on #e5e7f9 5.55 → #002781 on #e1e3f2 10.25 → 5.55. Primary ink on bare surface 6.46 → 12.40 → 6.46. Focus rectangles unchanged. |
| 09, 11a, 12, 13 | History outline on light focus fill 5.55, dark Timeline #b8c4ff on #232530 8.98. Inset Find Episodes ring #171b2c on #cacde4 10.87 and #dfe1f9 on #535669 5.61. |

Low-contrast tonal backgrounds alone (light selection #dfe1f9 against #faf8ff 1.22, dark #434659 against #121318 2.00) are reinforced by a filled navigation icon, leading stripe, check, text or underline. They are not the only functional cue. Light high contrast visibly responds via `MainActivity.kt`’s UiModeManager listener. Dark high contrast and separate transparency conditions remain unobserved.

**Type.** System Regular to Semibold. The 17/24 titles, 14/21 support and 12/18 annotations provide a readable cadence. Counting the three guide instruction lines through their last full word in 224/460/710 gives 47,46,45 / 67,73,75 / 47,46,51 characters. BodyMedium uses 150% leading. At 200% the Episode actions wrap to two by two on P, entry controls stack, and headings can take another line. The 288 dp enlarged inner directory gives the longer detail room. Scrolling crops at list edges are distinct from permanently lost text.

### What the tests and code establish

Each `tests.txt` ends OK (6 tests). `tablet/first-attempt.txt` records two 10 s timeouts in the normal/enlarged independent-control tests. `tablet-block.png` shows “System UI isn’t responding”. The same install passed after Wait. No basis to attribute this to PodList. UiStabilityTest checks distinct 48 dp actions in merged/unmerged Compose, named clickable platform leaves and mini/expanded states including synthetic buffering and retry. Its first-progress test compares the control and enclosing row at requested 411/436/592 dp, not a complete real queue at each width. SheetFeedbackTest checks light 1× options, Undo above Done, and deferred background feedback.

The 12 `checks/TEST-*.xml` suites report 110 tests including 59 AdaptiveLayoutTest cases. Read the assertions as simulated constraints. They check live resize with and without selection, off-centre fold boundaries, enlarged draft scrolling, focus geometry, three retries with a test Play button at 411/852/1280 dp, Sleep callbacks, queue fraction and transport retention. UiPerfReviewFixesTest covers inverse moves, duration/tick identity, stale chapter cover and note parsing. None times physical rendering.

`PodListScreens.kt` retains the directory while loading route data on IO. `SearchScreen.kt` updates field text immediately and restarts a keyed IO lookup after 150 ms on changed nonempty input. The previous rows stay actionable during that window. `DirectoryPreview.kt` likewise updates a retained produceState asynchronously. An obsolete row may briefly be offered, though no wrong tap or lost input was captured. `AddPodcastsScreen.kt` cancels/version-checks lookups. Submission guards, draft snapshots, clearIfUnchanged, `MainActivity.kt` checkpoints, onStop flushes and `HistoryActions.kt` serialization explain the observed recovery. Player progress is keyed by Episode. Cold show-note HTML parsing and chapter JSON decoding still run inside composition on cache misses (`ShowNotes.kt`, `PodListScreens.kt`). Large publisher content is a performance risk, not a measured stall.

## Cross-screen inventory

“—” means none shown. Blue means the appearance’s primary ink or filled primary with contrasting label. Tonal means dark-on-pale or its dark-theme counterpart. Body and hints are neutral. Snackbar means inverse bottom feedback with a contrasting action above persistent chrome. An app-owned sheet is distinct from a blocking alert.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | populated Views | — | — | — | — | — | centered blue Start on this device, trailing Check and connect in form | inline server example and per-address Library note |
| Views / guide | Hide removes guide | — | — | appearance Undo in sim toolbar where present | P silent after Hide, T/F No Subscriptions yet with tonal Add podcasts | — | top +, guide’s tonal Add podcasts | numbered inline card, Hide top right |
| View / preview | result count above rows | — | — | — | wide No matches + blue Edit this View above Latest Episodes | — | trailing Add and Play per row | filter and sort summary |
| New View | live match count at foot | — | — | — | — | — | trailing blue Create View, Discard draft beside | inline conditions retained |
| Library / lookup | — | — | — | — | inline no subscriptions and Add podcasts | — | top Add podcasts, Find podcasts by field | feed example, wide import hint |
| Podcast / selection | green checked subscription, count in contextual bar | — | — | — | — | — | row Add and Play, bottom batch actions | Show podcast details by author |
| Episode / menu | position and membership below | — | — | — | — | — | blue Resume over labelled actions | Show notes, In your Playlists |
| Add sheet | — | — | choose Playlist inline by radio | — | — | — | trailing tonal Play next / Play last | Episode title and Active Playlist |
| Playlist directory / detail | bottom Created or Restored Playlist + name | bottom sync statement + Try again | — | bottom Undo → toolbar, reverse for Trash with Redo | inline no Entries + tonal Find Episodes | — | top +, trailing row Play and menu | Active Playlist and retention rule |
| New Playlist | opens detail on Enter | red duplicate under Name | — | — | — | — | trailing blue Create Playlist, Discard draft | field label persists |
| History / Timeline | dated event rows | — | — | — | No History yet + Show Entries | — | tab, then listening moment | Rewind explanation above list |
| Mini / expanded / Entries | glyph, position and ordinal update | — | Switch Playlist anchored menu | — | — | — | centered tonal Play / large blue Play, list beside or nested | dates, counts, action tooltips |
| Sleep | — | — | presets or labelled Minutes | — | — | — | presets, trailing blue Start timer | Start immediately / Custom duration |
| Search the Library | count after query | — | — | — | inline No Episodes match + Clear search | — | top field, blue Save as a View below | scope in field |
| Settings / stats / shortcuts | current values and metric tiles | — | — | appearance toolbar in sim where eligible | — | — | value rows, sheet Done | defaults note, info icons, Help and command list |

**Mismatches.** The useful no-subscription recovery disappears in compact Views after Hide while Library and wide Views keep it. When the first View has no matches but subscriptions exist, compact 00-start goes straight to Latest Episodes while wide preview explains the switch. That is a smaller continuity cost. “Add” vs “Add to a Playlist” is a short label with the full accessible action. The two history locations are successive stages of one feedback pattern. Field errors stay local and sync failures are window-wide. No same-width main-action reversal, contradictory confirmation or status-color mismatch seen.

## Checklist

One verdict per core ID, 81 per target. Mac and web checklists are N/A by target. Coverage is (pass + fail) / (81 − N/A). Pass refers to the stated evidence and task scope. Code-only paths are identified below. Unsupported parts are not evidence of successful execution.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| P | 51 | 1 minor | 20 | 9 | 52/72 = 72.2% |
| T | 54 | 0 | 20 | 7 | 54/74 = 73.0% |
| F | 54 | 0 | 20 | 7 | 54/74 = 73.0% |

### Shared passes

| IDs | Evidence |
|---|---|
| FLOW-01, FLOW-02, FLOW-04, FLOW-06, FLOW-07 | Geometry ledger, stable draft focus, visible correction/Undo/Retry, populated sections and consistent footer edge. Sampled checkpoints only. |
| KEY-04, KEY-08 | F5/F10 focus, reverse traversal, rings and 17-shortcuts, MainActivity command panel. |
| DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | Routine edits use inline feedback. IncomingContent’s “Show download progress?” with explanation, Continue and Not now is code evidence. Sheets support Back, shortcuts has Done, anchored menus dismiss in one layer. |
| CTRL-03, CTRL-04, CTRL-06, CTRL-07 | Persistent labels, bounded forms, duplicate validation, locale formatting in EditorComponents and PodListScreens, exposed Episode actions, scoped searches. |
| LIST-02, LIST-03, LIST-05, LIST-06 | Headings, ViewEditor Sort choice panel, PodcastPageScreen’s single details disclosure and saved PodcastBrowsing.expanded (code), selected destination, tabs and radio rows. |
| DATA-01, DATA-04, DATA-05 | F6, F9, F10 plus reversible history, typing groups and revealChanges in HistoryActions. One create cycle exercised through keyboard and toolbar. |
| DRAG-01, DRAG-03, DRAG-05 | Code for EntryDragging threshold, lifted translated source, insertion edge, invalid move message and cleanup. AppModel.moveEntry and inverse test, Move up/down and accessibility alternatives. SettingsScreen accepts OPML drops alongside import. No live drag claim. |
| PTR-04 | EditorComponents.ActionTooltip and named actions, New Playlist tooltip on 04, tooltip assertion in UiStabilityTest. |
| APPEAR-04, APPEAR-09, APPEAR-10 | Pixel ledger, consistent filled/outline destination icons, tonal controls and distinct transport surface. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-06, TYPE-07, TYPE-08 | Type measurements, role scale, large reflow, sentence labels, typographic quotes and apostrophes. |
| COPY-01, COPY-02, COPY-04 | Specific Play from here and Discard draft, consistent domain nouns, conflict names the collision, sync gives state and retry. |
| AX-01, AX-02, AX-05 | Named actionable nodes and code-backed state descriptions, selection checks, Current Entry text, visible play/pause and time. Spoken output not tested. |
| START-02, START-03, START-04, START-05, START-06 | Guide Hide, DB persistence and Settings → Getting started in code, local path without account. AndroidDownloads requests notification access in context via IncomingContent, “Allow notifications to see download progress and stop a download.” |
| EDIT-05, WIN-03, TOOL-06, SET-01 | PodcastPageScreen copies feed address, Sharing sends title/link (code). Resize and posture ledger, Entries close/reopen, recoverable guide, global settings apart from playlist and subscription options. |

**P failure, minor — COPY-03.** P 224 → 226 removes the only direct add route from the empty Views experience. The rules can be opened, but the screen gives no explanation of how to fill them. T and F **pass COPY-03** via 462/712 and the empty Library, Playlist and Search paths. **FLOW-05 and SIDE-04 pass on T/F** with aligned peer bars (T y64, F y155 in regular paired detail) and selected parent retained through the Episode route, including 276/512. Root previews label their source without inventing a selection. P has no simultaneous peer directory/detail in the sampled windows.

**N/O on all three.** FLOW-03, KEY-01, KEY-06, KEY-07, DLG-04, CTRL-05, CTRL-08, LIST-07, DATA-06, DRAG-06, PTR-03, APPEAR-03, APPEAR-05, APPEAR-11, AX-04, START-01, EDIT-02, RESP-01, RESP-02, FOOT-02.

These gaps include a forced late completion during fresh input, full keyboard-only traversal and layouts, scroll keys, Esc, pressed transients, lengthy transfers, arrow selection, deep scroll restoration through death, live autoscroll and pointer shape, dark increased contrast, reduced motion and intervening frames, assistive input, launch timing, full clipboard behavior, typing latency, motion hitches and long-list performance. BrowsingState stores list anchors and tabs and EntryDragging scrolls at the edge, but the recordings do not complete those checks. Physical hinge feel, external displays, release footprint, hardware attachment, live TalkBack, real content and production sync are also unobserved.

**N/A on all three.** DLG-05 (no unexpected destructive alert in scope), CTRL-02 (no checkbox hierarchy), LIST-01 and LIST-04 (no columnar data table), COPY-05 (no generated content), START-07 (no account creation), SIDE-03 (no user-hidden navigation pane). P also FLOW-05 and SIDE-04 (no peer panels or persistent navigation pane controlling an adjacent detail).

### Android signals

S = pixels, R = recorded emulator interaction, B = platform trees or manifest, C = frozen implementation. Each shared cell is a verdict for every named target. The ratings judge the observed behavior, not library choice.

| Signal | P | T | F | Evidence and limit |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S/R three bottom destinations on compact, rails where room permits, Up for detail, actions in bars. |
| L2 Visual language | Adapted | Adapted | Adapted | S blue role system, M3 sheets and fields, custom artwork and motion-free still hierarchy. Queue and settings glyphs take learning. |
| L3 Density, text, frame | Native | Native | Native | S/B/C measured targets, scalable type and safe system edges, landscape and IME reflow. Seek hit edge unresolved. |
| B1 System navigation | Adapted | Adapted | Adapted | R/C Back dismisses keyboard, menus, selection, sheets and details. AdaptiveFrame and PlayerPresentation handle history and predictive Back. No live predictive gesture trace. |
| B2 Preferences and access | Adapted | Adapted | Adapted | S/R/B/C 200%, system/light/dark, contrast round trip, named actions, locale-aware values. English only tested. |
| B3 System surfaces and lifecycle | Native | Native | Native | R/B/C F9, Android Sharesheet intent, notification channel and rationale, launcher shortcuts. System share completion untested. |
| L4 Uses window | — | Adapted | Adapted | S/R T rail, bounded 592 dp detail and 640 dp sheet. F narrower directory at large type, compact cover. |
| B4 Input parity | — | Adapted | Adapted | R/B focus, selection, shortcut results, hover and secondary menus. Zoom/stylus have no central task here. |
| B5 Windowing and transfer | — | Adapted | Adapted | R/B/C T actual freeform and restore, F changing windows while editing, adaptive tests and OPML drop code. F desktop caption and live transfer unobserved. |
| B6 Connected displays | — | N/O | N/O | No move to an external display. |
| L5 Fold-aware layout | — | — | Adapted | S/R 532–533 and 538–539 put content on opposite sides of the separating feature. |
| B7 Continuity | — | — | Adapted | R/B playback, selected podcast and Weekend survive posture changes. Deep list offset across a fold unproven. |
| B8 Cover and inner | — | — | Native | R/B 702–709, real compact navigation, retained selection, dark, large type and active cover IME. |

No Foreign signal established. Looks / Behaves use rubric judgments, with behavior weighted twice. P 8.6 / 8.3 → **8.4**. T 8.8 / 8.5 → **8.6**. F 8.9 / 8.6 → **8.7**. T adds demonstrated freeform and secondary input, F adds real emulator continuity with a shallow lower list. None establishes the complete hardware and system experience.

## Scores

All scores below are in the **Strong** band (7.0–8.9). The lower end means real friction despite sound structure. The upper end reflects repeated success under changes of state, with a specific remaining limit. One rating spans matched light/dark appearances unless specified. Stability order is light 100% / dark 100% / light 200%. Its weakest band limits Consistency & polish to 8.9 in each case. There are no major (6.9) or blocker (4.9) category caps. The minor P finding affects Clarity by judgment. N/O earns no credit or cap. Overall is a judgment of the whole listening task, capped at lowest category + 2.0.

### Android phone

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | 8.3 | Guide lines average 46 characters. Queue titles wrap clearly above quiet metadata, though the enlarged current row takes multiple lines before its title. Legible hierarchy. |
| Hierarchy | 8.1 | Resume owns the Episode and Play owns the sheet. On the empty directory three equally prominent rules offer little direction. Prioritize the next decision. |
| Spacing & density | 7.9 | 48 dp targets survive landscape editing and the large action grid. Large queue 150 shows only about two rows between chrome. Preserve reading space. |
| Color & contrast | 8.6 | Good measured text, stroke and focus margins even on tinted current rows. Pale fallback tiles lose publisher differentiation. Redundant cues. |
| Iconography | 7.7 | Numbered skip and filled Play are immediate. The pencil for Playlist settings and similar list-plus/list-play marks need context. Recognition. |
| Consistency & polish | 8.0 | Stability **8.1 / 8.3 / 8.2**. 119–121 and 743–745 hold, 81–83 and 152–154 hold. Empty-state mismatch and extra Save row reduce predictability. |
| Clarity | 7.4 | Good duplicate recovery and scoped search. After Hide, no direct first-feed guidance. Initials and ordinal require memory. Explain consequences. |
| Platform fit | 8.4 | (8.6 + 2 × 8.3) / 3. Bar, landscape rail, IME and recovery fit well. Custom player and untested secondary input limit confidence at the top. |
| Interaction & feedback | 8.2 | Entry controls stay independent, correction and replay work, keyboard focus proceeds beyond tabs. Switching or inserting into the existing queue is less explicit. Reversibility. |
| **Overall** | **8.0** | Fast to scan and plausible to operate one-handed once populated. First-use recovery and identification cost recur at important decisions. Clarity 7.4 gives a 9.4 ceiling. |

### Android tablet

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | 8.5 | Guide lines average ≈72 characters, detail prose stays bounded, 200% retains distinct labels. Long unbroken stretches of equally weighted metadata still slow scanning. |
| Hierarchy | 8.4 | 264 and 276 preserve the selected parent and one dominant detail command. Lightly differentiated neighboring bars compete in sparse states. Show context. |
| Spacing & density | 8.0 | 592 dp list and anchored controls are easy to follow. Four short rows leave considerable idle canvas and actions remote from one another. Use space by task. |
| Color & contrast | 8.7 | Strong selection stripe, measured focus, no reliance on faint dividers. Two adjacent pale surfaces rarely clarify pane boundaries by themselves. |
| Iconography | 7.9 | Consistent scale and alignment. Even with room, Share hides behind ⋮ and Playlist settings uses a pencil. Make room count. |
| Consistency & polish | 8.5 | Stability **8.7 / 8.6 / 8.5**. 439–442, 307–310, 376–379 preserve Play. 357–359 preserve focus through the snackbar change. Secondary Search reflow remains. |
| Clarity | 8.0 | Empty preview offers a route and clearly separates suggestions. The duplicated Download and ambiguous existing membership weaken action economy. |
| Platform fit | 8.6 | (8.8 + 2 × 8.5) / 3. Real compact window, portrait, right-click and shortcuts. Desktop caption and transfer coverage is incomplete. |
| Interaction & feedback | 8.5 | Entries can be inspected without moving Play. Keyboard and toolbar recovery both reach the restored item. Toolbar handoff still asks the eye to change regions. Continuity. |
| **Overall** | **8.4** | Particularly good for maintaining a queue while listening. Bounded reading and retained context outweigh sparse use of the widest canvas. Iconography 7.9 limits Overall to 9.9. |

### Android foldable

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | 8.2 | ≈48 characters per guide line. Enlarged titles, rules and cover timeline remain decipherable. Metadata breaks into several short fragments at 200%. |
| Hierarchy | 8.3 | Book assigns art and controls to separate sides. Tabletop keeps the selected show but gives its directory as much vertical priority as active browsing. |
| Spacing & density | 7.8 | Good 328 → 288 dp adaptation, usable cover and stacked 48 dp commands. Tabletop’s ≈254 dp lower viewport and nested large Entries are the main costs. |
| Color & contrast | 8.6 | Clear parent and current markers, readable dark cover and measured focus. Fallback color no longer aids identification. Multiple cues. |
| Iconography | 7.8 | Transport survives changes in orientation and size. Short layout uses an icon for Search Episodes and concentrates several small commands in one bar. |
| Consistency & polish | 8.4 | Stability **8.6 / 8.5 / 8.2**. 733–735 and 547–550 hold. 616–619 deliberately changes the Entries model at scale. 695–696 keeps both bars anchored. |
| Clarity | 7.9 | Two-pane no-match guidance and actual retained Search are clear. Switching between paired and nested Entries changes where to look for the same command. |
| Platform fit | 8.7 | (8.9 + 2 × 8.6) / 3. Real posture-specific composition and survival of playback and editing. Lower-pane tradeoffs and untested deep offset temper the grade. |
| Interaction & feedback | 8.5 | Strongest continuity challenge passed, including active playback across four changes. Some lower-pane scrolling and no recorded switch execution. Maintain locus of control. |
| **Overall** | **8.3** | A convincing foldable listener across both displays, strongest in book mode. Tabletop browsing and large-type task switching are less economical. Spacing and Iconography at 7.8 set a 9.8 ceiling. |

## Next step · ranked findings

1. **Minor defect · P · COPY-03, clear recovery.** In `phone/probes/20-local-start.png` → `20b-hide.png`, the final Starred label ends at y788 and navigation starts at y2127. There are zero direct Add podcasts actions in those 1,339 px. `DirectoryPreview.kt` returns early for empty compact results. Keep Hide final and insert one short line and a tonal Add podcasts button below the rules when there are no subscriptions. When the first rule has no matches but suggestions exist, label the switch as the wide preview does. **Highest-impact P comparison** against `tablet/probes/20b-hide.png` should show a one-tap route without restoring the tutorial, accessible at both scales and gone after subscription.
2. **Design opportunity · all · recognition and accessible identity.** Compare `fallback/{phone,tablet,fold}/{1-mini,2-mini,1-expanded,2-expanded}.png` with `sim/*/light/11-queue.png`. Two different sources share the same fallback fill, and Entries 1 and 4 are from the same show. Ordinal disambiguates position, not subject. `PlayerPresentation.kt` passes the podcast to the placeholder. Keep name-free players, make the fallback mark stable per feed with a small shape or pattern as well as initials, and keep ordinal and full semantic identity. Compare two equal-initial shows and two Entries from one show with covers removed. Check monochrome recognition and spoken title. Avoid overprinting real covers.
3. **Design opportunity · T first, then P/F · progressive disclosure.** In `sim/{tablet,phone,fold}/light/32-episode.png` → `33-menu.png`, one of two menu choices repeats one of four exposed actions. `EpisodeOverflow` and `EpisodeDetail` both route to Download. **Highest-impact T comparison** should replace this two-item overflow with a direct Share Episode action when Download is already present, keeping a menu if more distinct actions exist. Share should take one activation to reach Android’s chooser, Resume should remain dominant, and enlarged or compact layouts should retain the same command set without a fifth cramped column.
4. **Design opportunity · F · protect the active viewport.** `fold/probes/05a-tabletop.png` → `05b-tabletop-scrolled.png` gives 618 px below the detail bar before mini chrome. Two full titles and a partial next row fit initially. The hinge fixes the division. **Highest-impact F comparison** should try merging the stand-alone “5 Episodes” line into the pinned Deep Field heading when it fits, retaining the expanded text layout at large scale. Compare the first three complete rows, the unchanged upper selection and stationary Play after scrolling. No command should move across the hinge.
5. **Implementation risk · all · FLOW-03, RESP-01/02, no measured failure.** `*/editing/10-f5-01-search.png` → `11-f5-02-query.png` shows correct settled output, but `SearchScreen.kt` retains results through its 150 ms delay plus query time. Associate rows with their evaluated query and suppress stale row activation while keeping list space and field focus. Exercise rapid replacement and an intentionally slow lookup. Separately profile first-open long notes before moving cold parse work off composition. Keep the measured stable field and avoid adding a loading flash.

The highest-value missing evidence is an actual Add and switch with before/after queue order, TalkBack traversal through the IME boundary and player, and five timed runs per common action on representative physical hardware. Include enlarged keyboard-only editing, controlled slow sync, drag/reorder with Undo, a real hinge and external display. The recorded shots cannot establish those outcomes.
