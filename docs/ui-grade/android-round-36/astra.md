| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things 02 | 9.1 | 9.4 | 9.2 | 6.8 | 8.9 | 8.9 | 8.8 |
| BBEdit 30 | 7.6 | 7.8 | 8.2 | 6.3 | 6.0 | 7.3 | 7.5 |

Opened both requested originals before PodList. Things wins on the rhythm from project to heading to row, with a very pale trial badge. BBEdit keeps two levels of assignment legible at higher density, with weaker “click to set” ink and uneven sidebar symbols. No previous PodList score exposure. I saw the requested UI_Guidelines reference grades and calibration averages. No startup memory used.

# PodList Android · round 36 · Astra

## Frame

- **Task** — Find an Episode through Views or Library, place it in a Playlist, play it and recover the same work after interruption.
- **Targets** — Pixel 7 phone, Pixel Tablet and book-style Pixel 9 Pro Fold. Judge the active window. The Fold cover is a compact phone window.
- **Era** — Current debug 0.1.0, compile 37.2, target 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. Android 17 APKsim for settled content, Android 16 API 36 Google APIs x86_64 SwiftShader emulators for operation. English, system light/dark at 100%, light at 200%, a light contrast cycle. No dark × 200% or dark × high contrast result claimed.
- **Posture** — Brief foreground browsing and editing, sustained background listening, occasional longer queue management. The transport needs to work at a glance.
- **Audience** — First-time and regular listeners, including people using a private server, keyboard or pointer.
- **Comparators** — Things for calm scanning and recovery. Opened the Android gallery’s BuzzKill 01 for consequence text, Solid Explorer 01 for batch selection and Google Calendar tablet 02 and foldable 01 for concurrent context. These are published comparisons, with no equivalent live Google podcast player in the set.
- **Character** — Keep all four owner choices from frozen/docs/design/android.md. Three destinations, Views as saved rules, PodList blue and artwork-led players without visible podcast or Episode names. The accessible identity, date, position and route back to Entries do unusually important work under that last constraint.

### Evidence boundary

All evidence paths below are relative to `podlist-grading/android-36/`. Bare integers identify **exact PNGs by 1-based data row in inventory.tsv**, excluding the header. Each carries the corresponding tree path. I inspected **832/832 actual PNGs** in numbered contact sheets, enlarged selected frames and measured original pixels and tree rectangles. This is full thumbnail coverage, with detailed sampling. No screen was reviewed only as a tree. Roles, focus, clipped-node counts and some values come from trees. XML and PNG are sequential.

| Target | APKsim visual | Emulator main | Supplement | No covers | Settings | Audio | Total |
|---|---|---|---|---|---|---|---:|
| Phone | 1–59 | 60–238 | 724–726 | 752–774 | 799–803 | 817–824 | 277 |
| Tablet | 239–297 | 298–472 | 727–729 | 775–793 | 804–808 | 825–832 | 269 |
| Fold | 473–531 | 532–720 | 721–723 | 730–751 | 794–798 | 809–816 | 286 |

Verified the inventory, source manifest, frozen files, input APK and sixteen capture manifests against the supplied digests and checked the listed PNG/XML/JSON files. Compared the 36 reference pairs, including names and visible content. All 93 anchors in `comparison.tsv` are present. Maximum differences P/T/F were 0.381/0/0.410 dp. **One override** applies. Tablet `setup/03-first` (472) has “Server unreachable. Showing local data.” and Try again over populated Views, absent from 297. I used emulator 470–472 for the whole tablet setup. The log records a moving-layout retry at 02. Cause of the warning is unknown. It is absent by 409. Elsewhere use the visual rows for default-scale content, including dark, and emulator strips for platform behaviour. Simulator bars, underlying windows exposed behind modal JSON, appearance Undo and clock differences do not count twice.

## Flows and measurements

Scripts in `input/{connect,capture,tour,matrix,extras,probes,lifecycle,feedback}.py`, plus `toolbar.py`, `fallback.py`, `settings.py` and `audio.py`. Used each profile’s run-info, tests and matching action logs. The tables and pairs here are the flow measurements. `comparison.tsv` measures runtime correspondence only. All rectangles below use original pixels, origin at top left. Divide by 2.625/2/2.4375 for dp. Tolerance 2 dp. No independent input timestamps or five-repeat hardware passes.

| Window | Observed geometry and consequence |
|---|---|
| P | 1080×2400, 411×914 dp. 63 and 115 rotate to 2400×1080, rotation 1. Transport goes beside art. The focused Weekend field [178,85,1602,326] and Create [1999,143,2358,269] share a row above the IME. |
| T | 2560×1600, 1280×800 dp. 301/353 rotate to 1600×2560, 800 dp wide, rail and one content pane. `tablet/probes.log` and 461 agree on freeform [892,102,1668,1482], **388×690 dp** within a full desktop PNG. Back starts at y118, Playlist settings ends at x1660. No obscuring caption visible. 460→461→462 retains Default, Entries, first item at 0:46 and returns to two panes. No separate caption-button or connected-display test. |
| F | 2076×2152, 852×883 dp flat/book, 2152×2076 rotation 1 tabletop, 1080×2424 at 390 dpi or 443×994 dp closed. `fold/probes.log` reports rotation 3 before verifying 1. In 535 book art ends x999, seek starts x1093 across x1038. In 536 tabletop art ends y999 and seek starts y1237 across y1038. 696→697 scrolls the Episodes below the divider. Back [462,1048,579,1165], Deep Field y1052 and 5 Episodes y1121 stay fixed, as does Play y1850. The clipped upper Select Subscriptions row is scroll content. No essential control bridges the fold. |

### Replay

- **Setup and F1** — Welcome → server address → populated Views, or standalone via Start on this device. P 171–186, T 409–424, F 647–662. Open Default, play first Entry, pause, expand, inspect Sleep and Entries, collapse and use overflow. In 173–175 / 411–413 / 649–651 the first Play from here → Pause Episode → Play from here origin stays (786,558) / (2164,369) / (1803,527). The second Entry overflow stays (912,848) / (2260,541) / (1920,796). Zero drift. Current Entry becomes Now Playing only during playback. The expanded still is paused.
- **F2–F3** — Library → Deep Field → Episode → Add → dismiss → row Add → directory. Views → Under 30 minutes → Add → return. See light 187–202, 425–440, 663–678, dark 85–99, 325–337, 563–575 and large 154–166, 392–404, 630–642. Detail shows Resume, membership and position. Eligibility and progress consequences are above Play next/last. Phone dark 86→87→88 and matrix.log show no keyboard on arrival, then deliberate Search Episodes focus and IME, then field still focused with IME dismissed. No unsolicited focus jump. Dark/large View runs show return, with Add verified separately in light.
- **F4** — 203–211, 441–449, 679–687 and dark/large equivalents. Expand paused → Sleep → return → Entries → Switch Playlist menu → dismiss → player → mini. In 142 the fourth preset wraps intact, y1458–1584. Start timer ends y2295, 42 px above the gesture inset at 2337. In 157 and 160 both placement targets span y2155–2295. Dismissal alone establishes no switch or timer start.
- **Playing and pointer** — P 62–64 advances 0:27→0:34→0:41, T 300–302 0:28→0:36→0:43, F 534–538 0:26→0:39→1:05→1:18→1:38 through flat/book/tabletop/cover/flat with Pause and the same Episode. Podcast survives the corresponding changes in 66–68, 304–306, 540–544. Tab twice lands on Back then Subscription settings on phone, Views then Playlists on both rails. Hover in 309/547 changes first Play’s background from #faf8ff to #d8d7de. Secondary click in 310/548 opens Play now, Add to a Playlist and Select Episode. No timing or uninterrupted sound inferred.
- **F5–F6** — 100–117, 338–355, 576–593. New View selects its starter name. Search the Library narrows 15 to one for “quiet”, opens detail, returns to the query then Views. EditText stays [42,346,1038,517] / [1236,208,2356,338] / [1093,331,2037,490] across search, input and results. Weekend survives rotation or close/open and background return. Fold field moves to [39,347,1041,570] on the cover and returns focused. The extra logs still show PIDs 5120/5288/5235 after kill requests. **F6 cannot prove process death.**
- **F7–F8** — 212–222, 450–462, 688–706. Long press gives one checked row, Ctrl+A five, Back exits selection. Entries → empty History with Show Entries → populated Listening Timeline → Entries. Fold 703–706 retains Default in light, dark, enlarged cover and reopened flat. 708 already contains “quiet” and one result. 709–710 show “quietquiet”, zero and Clear search. That is the result of appending to the restored query.
- **First use** — 223–235, 463–469, 711–717. Hide replaces the guide with a usable empty state. Phone 224–226 enters Add podcasts at 200% with the guide and returns. 227–231 does so after Hide. Independent 758→761→759→760 plus fallback.log show keyboard visible, then closed on the same field, then Views with Add podcasts and no guide. The earlier Library 233→234 step alone only dismissed the IME.
- **F9–F10** — lifecycle.log and 167–170, 405–408, 643–646 show 12438→none→12655, 12834→none→13072, 14385→none→14595. Each reopens New Playlist with Outdoors and both actions. In feedback 00–02 the field origin holds at (42,346)/(1236,208)/(1093,331) while Default triggers the named duplicate error and disables Create, then Outdoors clears it. Enter commits in 03. Ctrl+Z in 04/04b moves Outdoors to Trash, focuses New Playlist and offers exactly one Redo in the snackbar. On wide screens the right side previews active Default with Open Playlist. In 04c the toolbar takes Redo at x691/688/634 without moving + or Settings. Ctrl+Shift+Z restores Outdoors and focuses Entries. After another Undo, 14 still has snackbar Redo, with no 15 result. Supplement 18 has “Redo creating Playlist ‘Outdoors’” on the phone directory and in the **Settings detail bar** on T/F alongside the directory. 19 restores Outdoors with Undo, 20 retains the selected Playlist and toolbar Undo. The first conditional tap is unproven. The supplement demonstrates the delayed action.
- **Keyboard** — On all three, feedback 06/07/08 focused Entries, 09 History, 10 Listening Timeline, 11 History, 11a Find Episodes, 12-dark-tab Listening Timeline, 12-dark-next Find Episodes, 13-large-tab History, 13-large-next Listening Timeline. Follow input order in feedback.log. The focus ring advances without activating the tabs. Enlarged “Timeline” retains the full semantic name. 16/17 opens the five-command help sheet. Continuous focus through the uncaptured theme switch is unknown.

### Independent follow-ups

**No covers, all three.** In `fallback/<target>/`, 1-mini/expanded show blue DF, 1/4, and 2-mini/expanded rust MH, 2/4, with different corner motifs. Full accessible identities change from The quiet edge of the solar system to The long life of a shipping container. In 2a→2b→2c each no-cover-server.log has a GET sync pull 503. One “The server couldn’t sync. Showing local data.” with Try again appears over the unchanged local queue and clears on recovery. Row-one overflow displacement is (0,0) on each display. P retry ends y1916 before artwork starts y1957. The script has a resume fallback if the tap misses. The strip establishes recovery, without isolating the network cause.

3/4 Ctrl+P shows Pause then Play. 5 Ctrl+F collapses to focused Library search. 5a records “r” without tap, 6 Delete restores the empty query and 15 results. 7/8 adds Who sets the price of rice? via Play next, with one Undo. 9 retains the shipping Episode, now 2/5. 10 shows rice directly after it, five Entries. 11 offers Switch and play. 12/13 show Commute, rice 1/3, Pause and increasing elapsed time. Logs report IME false for Entries and switch. Fold 14–16 deliberately pauses, collapses to Search and reopens Commute and its Entries, IME still false. Same MH artwork for two **different** Episodes is a real recognition cost.

**Audio.** In replay Settings (55/293/527), Volume boost is a separate enabled switch. Protocol 11 gates the newer effects from Trim silence onward. `AudioSettingsEditor.kt` checks for 12 or standalone. The first editing viewport does not establish a stats visit. In `settings/<target>/` 01→02 toggles Volume boost off→on. Back takes 03, 06 and 07 to Views/Getting started in normal, dark and enlarged light. In `audio/<target>/` 01 reopens Settings, 02 actually shows Trim silence with Off selected, Gentle, Balanced, Aggressive and Done, 03–04 scroll effects to Listening stats, 05 shows No listening yet and Find something to play, 06–08 return to scrolled Settings in light/dark/enlarged light. Checked settings.log and audio.log in each. No evidence of a new trim choice, audible effects, populated stats or a server upgrade.

## Craft and accessibility measurements

Roboto/system roles in `MainActivity.kt` include 20/28 sp titles, 17/24 row titles, 16/24 body, 14/21 metadata and 12/18 annotations. P/T/F complete Entry action targets measure 126/96/117 px square, 48 dp each. 31 and 269 give the same two actions with contiguous 48 dp hit regions. 625 stacks them while maintaining alignment with the title. On T 411 both headings start at y84 and the list uses 824 px, with a bounded 1184 px detail column. On F 503 the panes share y180 headings. In 625 the directory gives way to more wrapping in detail. The mini strip is 72 dp. The slider reports a narrower vertical semantic rectangle, 116/88/107 px or about 44 dp, despite a 48 dp minimum in PlayerPresentation.kt:517. Hit testing beyond the reported bounds is N/O. I would verify that edge before resizing controls.

Original sRGB pixels, repeated interior foreground against the local fill, WCAG luminance ratios. Disabled ink and decorative tints excluded. Checked 4.5 for ordinary text and 3 for essential non-text.

| Patch and frames | Light | Dark or variant |
|---|---|---|
| Current Entry 31/3, also 625 | #2b50c8 on #efeffc **5.97** | #b8c4ff on #1a1c23 **10.03** |
| Nov metadata 31/3 | #46464f on #faf8ff **8.86** | #c7c5d0 on #1a1c23 **9.99** |
| Resume 43/15 | #fff on #2b50c8 **6.81** | #002781 on #b8c4ff **7.70** |
| Play from here 31/3 | #1b1b21 on #faf8ff **16.27** | #e4e1e9 on #1a1c23 **13.16** |
| Seek track 35/7, also 617 | #777680 on #f4f3fc **4.07** | #918f9a on #1a1b23 **5.39** |
| Focused Find Episodes 132/133, 370/371, 608/609 | #171b2c on #cacde4 **10.87** | #dfe1f9 on #535669 **5.61** |
| Duplicate 119 and retry 765 | #ba1a1a on #faf8ff **6.13** | inverse #b8c4ff on #303038 **7.71** |
| Entries 126–128, 364–366, 602–604 | #2b50c8 on #e5e7f9 **5.55** | requested #002781 on #e1e3f2 **10.25**, then **5.55** again |

No failing sampled functional pair. The contrast change is visible in pixels on all three, including the shift of secondary ink toward #1b1b21. This does not certify arbitrary publisher art. The fallback MH initials are white on #874021, 7.54. Controls sit off the art.

**Tree census.** Scanned every JSON/XML hierarchy for clickable or long-clickable controls, their own and descendant names, classes, state and bounds. Counts are occurrences across frames. Simulator P/T/F 1,258/1,712/1,687, emulator 3,201/4,379/4,731. **Zero confirmed fully exposed unnamed actions.** Separately, 0/25/13 enabled, focusable edge fragments have no name left in XML. Intersected with scroll viewport, T has 15 × 25 px at preview ends, 3 × 1–2 px in fallback search and 7 × 6–20 px in Settings. F has two tabletop, two search, three large Podcast and six Settings fragments, 11–30 px exposed. For example 789’s [1204,862,2388,958] meets a viewport ending y864, 581’s y1361–1478 meets y1372. A real accessibility risk if exposed to traversal. The visible portion contains no label. No evidence these are additional standalone buttons. For comparison, 144’s third Entry actions keeps its name even with only 43 px exposed. Nonclickable RadioButton/CheckBox children share named checkable rows (90/214), with checked state on the row. Volume boost has label and checked state (799→800). Play, jumps, collapse and Entries are independent buttons. Position is a SeekBar on device, with time state in source. XML alone omits some state descriptions and custom actions.

**Checks and code.** Each tests.txt says OK (9 tests), eight UiStabilityTest and one SheetFeedbackTest. The assertions exercise independent, named, focusable nodes in both trees, platform activation, 48 dp controls at two scales, clipped Played/Any, stable first progress, invalid minutes, enlarged placement and light sheet feedback clear of choices. They do not cover all scroll edges. checks/TEST-app.podlist.AdaptiveLayoutTest.xml has 78 passes. Frozen assertions include off-centre hinge limits, 304–560 dp tablet transport, 40 dp partial-row offset after handoff, retained detail, keyboard dismissal, stale search suppression and fixed Play during sync notices. These are simulated constraints, separate from the observed window transitions.

SearchScreen.kt:28–42,70–103 updates field state locally, debounces changed queries 150 ms, keys results by query and launches the database read on IO. A same-query refresh retains rows. The test at AdaptiveLayoutTest.kt:1299 completes a superseded request and checks its actions stay absent. FormDraftState.kt guards reloads by per-key version and clears a submitted snapshot only if unchanged. BrowsingState.kt restores keyed list anchors without replaying an older offset over saved state. EntryDragging.kt uses keyed lazy rows and derived playing identity. AppModel.kt:689–716 serializes background refreshes and coalesces triggers. The media future get at 154 runs in its completion listener. **Risks, unmeasured** — cold show-note parsing inside composition (ShowNotes.kt:52–62), rebuilding Entry maps if position changes invalidate the list, and the grouped Settings audio item composing multiple rows. Profile on a long feed with playback and late replies. Check ambiguous writes after a dropped reply separately. No stall, duplicate write or stale overwrite inferred.

## Cross-screen inventory

“–” means none observed. Ordinary text and empty states use surface ink. Actions use blue or tonal fills. S indicates the inverse snackbar above player/navigation, with a contrasting trailing action. H indicates the trailing history slot in the current app bar.

| Screen | Success | Error | Waiting question | Undo | Empty | Blocking | Main action | Help |
|---|---|---|---|---|---|---|---|---|
| Welcome/server | Views opens | T 472 offline S, Try again | local/server choice | – | address field | – | centered local, trailing connect | HTTPS example below |
| Views/Library | selected row/detail | – | – | H | No matches + Edit, Latest Episodes below, or Add podcasts | – | top +, row Play | numbered guide with Hide |
| Search/Podcast | inline count | – | – | H | zero + Clear search | – | field above results, row Add/Play | scope label |
| Episode/Add | Added 1 Entry… S | – | Playlist radios | S→H | – | modal placement | Resume, then bottom Play next/last | progress retained explanation |
| Playlist editor | Created Playlist… S | red duplicate under Name | – | S→H | disabled Create | – | trailing Create beside Discard | field label |
| Entries/History | Moved… to Trash, Restored… S | local data S + Try again | Switch and play menu | Redo/Undo S→H | Find Episodes, Show Entries | – | row Play, overflow | timeline explanation |
| Player/Sleep | elapsed and Pause | – | presets or Minutes | H | – | Sleep sheet | center Play, trailing Start timer | artwork tooltip in code |
| Settings/stats | switch and H | protocol note above affected rows | Trim radio sheet | H | No listening yet + Find something to play | choice sheet | whole row, Done trailing | effects explanation, guide, shortcuts |

**Mismatches.** Adjacent Settings rows share identical active styling across different availability states. The same global Redo is on the directory in 04c and the Settings pane in wide supplement 18, so its scope is harder to predict. This follows current-pane ownership. S→H is consistent and keeps recovery available. “Server unreachable” and “couldn’t sync” distinguish different conditions. No competing Undo pair or displaced main commit found.

## Core checklist

P is the baseline. T and F inherit every verdict except the two explicit differences. Coverage = (pass + fail) / (81 − N/A). Mac and web checklists N/A by target. Passes concern the inspected feature and evidence only.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| P | 52 | 1 | 17 | 11 | 53/70 · 75.7% |
| T | 54 | 1 | 17 | 9 | 55/72 · 76.4% |
| F | 54 | 1 | 17 | 9 | 55/72 · 76.4% |

| Pass IDs | Evidence, including source where the script is silent |
|---|---|
| FLOW-01, FLOW-02, FLOW-03 | F1 geometry, F5 query/focus, F6/F9 preservation, F10 validation, 503 strip and delayed replacement test above. Concurrent typing during a live server write untested. |
| FLOW-04, FLOW-06, FLOW-07 | F10 error, S and H visible, enlarged Sleep/Add clear the inset, deliberate Hide, empty History offers an action, trailing commits agree. No measured FLOW violation. |
| KEY-04, KEY-08 | F5 input, F10 focus order including the control beyond tabs, feedback/17 and MainActivity.kt:37–41,119–125. |
| DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | Routine edits use Undo. IncomingContent.kt:40 asks “Show download progress?” with reason, Continue and Not now. Short-layout search is a field task. Sheets use Done or a named action with Back. Entry and switch menus open at source, dismiss in place. |
| CTRL-03, CTRL-04, CTRL-05, CTRL-06, CTRL-07, CTRL-08 | Persistent Name, Minutes and scoped Search labels, duplicate and invalid-minute guards, M3 button feedback via ButtonControls.kt, visible Play beside related overflow, SettingsScreen.kt:117–130 processed/total, stop and resume for import. Last item by implementation. |
| LIST-02, LIST-03, LIST-06 | Entries/History headings, ViewEditor Sort choice sheet, underlines, radio dots and checked rows. Active preview at root is explicitly distinct from a selected directory route. |
| DATA-01, DATA-04, DATA-05, DATA-06 | Weekend/Outdoors, visible Trash and restored detail, EditHistory stacks and failure tests, HistoryActions.kt:71 onward, BrowsingState.kt:89–120. Process death verified for the draft. Post-kill scroll supported by implementation only. |
| DRAG-01, DRAG-03 | EntryDragging.kt:154 onward, Move up/down menu and accessible equivalents. AppModel.kt:252 onward records inverse. UiPerfReviewFixesTest.kt:58 checks every destination for four Entries and restores order. Settings accepts OPML drop and picker. |
| APPEAR-03, APPEAR-04, APPEAR-09, APPEAR-11 | Rendered samples above, filled destination, consistent symbols and coherent paired states. No assertion about frames between captures. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-07, TYPE-08 | Regular–semibold roles, wrapped metadata and 200% controls, short artwork initials, curly duplicate-name quotes and true minus times. |
| COPY-01, COPY-02, COPY-03, COPY-04 | Play next/last, Switch and play, direct field error and local-data recovery, Find Episodes and Edit this View. Consistent domain capitals. |
| AX-01, AX-02, AX-05 | Named exposed controls and states per census, checks/count/stripe supplement color, visual play state, elapsed time and pause. No audio-only task cue seen. Live speech and publisher transcripts unverified. |
| START-02, START-03, START-04, START-05, START-06 | Hide and Settings help, GettingStarted.kt persists dismissal, AndroidDownloads.kt:127/299 and IncomingContent.kt:30–46 gate and explain notifications. Standalone works without sign-in. |
| EDIT-05, WIN-03, SET-01 | Selectable notes, feed clipboard and text/plain Sharesheet in PodcastPageScreen.kt, PodListScreens.kt and Sharing.kt. Window pairs above. Global playback defaults in Settings, Playlist and subscription overrides adjacent to their object. |

**Fail on all three** — APPEAR-10, minor. Availability boundary in Settings, finding 1. No blocker or major failure established.

**N/O** — KEY-01, KEY-06, KEY-07, DLG-04, LIST-07, DRAG-05, DRAG-06, PTR-03, PTR-04, APPEAR-05, TYPE-06, AX-04, START-01, EDIT-02, RESP-01, RESP-02, FOOT-02.

**N/A** — DLG-05 (no unexpected destructive alert), CTRL-02 (no checkbox hierarchy), LIST-01, LIST-04, LIST-05 (flat feeds without data columns or disclosure tree), COPY-05 (no generation), START-07 (no account creation), TOOL-06, SIDE-03 (no manually hidden toolbar or sidebar).

**Differences** — FLOW-05 and SIDE-04 N/A on P for lack of peer directory/detail panes. Both pass on T and F. See aligned 269/503 and highlighted parents through Episode 281/515 and Playlist 411/649. The tabletop exception deliberately stacks peers.

**Coverage limits** — No complete keyboard circuit, international layouts, paging, Esc path, live arrows through selection, assistive input, physical drag, sustained reading sample, reduced-motion run or timed cold launch. EntryDragging.kt autoscrolls, requests destination focus and clears the move mark after 1.8 s. Retained targeting after a real drop is unresolved. Hover ink alone does not prove tooltip behaviour. Physical hinge feel, performance, timed typing, production sync, real audio and release footprint are N/O. Same silent MP3 and varied feed metadata limit playback interpretation.

## Android fit

Side by side, the only unusual elements are the nearly text-free transport, a second queue surface inside the player and the global history action changing panes. None imports a foreign navigation model. Compared with BuzzKill, explanations take less height but the disabled group loses its boundary. Like Solid Explorer, selection has a count, shape and fill. Calendar’s useful simultaneous context survives here even on the nearly square Fold, with a clearer selected parent. The tablet leaves more space between directory and detail. No deduction for plain M3 or avoiding dynamic color.

N = Native, A = Adapted. S = pixels, R = emulator actions, B = hierarchy, C = frozen code. A dash means outside the target.

| Signal | P | T | F | Basis |
|---|---|---|---|---|
| L1 navigation | N | N | N | S 29/267/501, three equal destinations, Up inside, + and gear separate, cover 703 returns to bottom bar. |
| L2 language | A | A | A | S/C paired M3 roles, artwork and single dominant Play, ordinary anchored menus. |
| L3 density/frame | A | A | A | S/B/C measured icon targets, 200% action stacking, gesture clearance, bounded reading width, slider edge open. |
| B1 navigation | A | A | A | R/C F2, F4, F7, IME Back and per-destination stacks, BackHandler. Predictive gesture preview N/O. |
| B2 access | A | A | A | R/B/C independent transports, theme and contrast response, scaled type, edge caveat. Only English observed. |
| B3 surfaces/lifecycle | N | N | N | R/C F9, Android chooser, downloads channel and contextual permission. Actual external share and notification delivery N/O. |
| L4 window use | – | N | N | S 269/285/301 and 503/519/625. Rail, bounded editor and pane-aligned sheets. |
| B4 input | – | A | A | R 307–310, 545–548, F10, Ctrl+F/P. Keyboard attachment and stylus N/O. |
| B5 windowing/transfer | – | A | A | R/C T freeform and rotation, F handoff and adaptive resize assertions, OPML drop target. F desktop and live transfer N/O. |
| B6 connected displays | – | N/O | N/O | No external display transition. |
| L5 hinge | – | – | N | R 535–536, 541–542, 690 and 696–697. Separate work regions with stable lower header. |
| B7 continuity | – | – | A | R/C playing and Weekend strips, retained Podcast and queue, simulated offset tests. Live caret index and long-list anchor through every posture N/O. |
| B8 cover/inner | – | – | N | R 537–538, 703–710, 591–592. Compact controls, dark and enlarged cover, single editor, rail and detail restored. |

## Scores

All scores out of ten. 7–8.9 Strong, 9+ Exemplary. Behaviour uses the supplied runs and code, with coverage limits above. Stability order is light / dark / enlarged light. High contrast is a short light variant only. The inventory mismatch and narrower dark and enlarged flow coverage limit confidence. All stability scores are Strong, giving **8.9 ceilings** on polish. The minor finding has no automatic cap. No other checklist category cap applies.

| Category and principle | Phone | Tablet | Foldable |
|---|---|---|---|
| Typography · hierarchy | **8.4** 31,157 strong wrap and leading, small mixed state line | **8.5** 269,394 calmer measure, small metadata beside broad margins | **8.3** 503,625 good scaling, tall multi-line summaries |
| Hierarchy · content-first | **8.5** 43 Resume first, clear Add sheet, mini identity subordinate | **8.6** 269 parent/queue relation clear, preview vs open subtle | **8.7** 535–536 deliberate posture hierarchy, 625 competing headings |
| Spacing & density · adaptability | **8.2** 142/157 complete actions, 144 just two full Entries | **8.3** 269/461 bounded and adaptable, broad central gap | **8.5** 696/697 useful split, 616 few whole rows at scale |
| Color & contrast · accessibility | **8.5** 31/3,126–128 robust ink, gated state flat | **8.5** 364–366 real contrast response, same availability issue | **8.5** 602–604,625 strong accent and selection, same issue |
| Iconography · conventions | **8.1** 35/43 coherent transport, compact list glyph needs learning | **8.3** 269/309 distinct rail and hover, small repeated action glyphs | **8.2** 617/705 consistent symbols, more reliance on icons on cover |
| Consistency & polish · stability | **8.4** (8.7/8.5/8.3) F1/F10 fixed, less clarity at Settings boundary | **8.3** (8.5/8.4/8.2) F5/freeform hold, first-load overlay and history handoff | **8.4** (8.7/8.4/8.2) F6 and tabletop hold, changing history host |
| Clarity · recognition | **7.9** 762/756 same MH despite new Episode, date and Entries help | **8.0** 781/779 same challenge, 777 exposes adjacent queue on demand | **7.9** 739/734 plus cover compression, 738 restores context |
| Platform fit · conventions | **8.6** (8.7 looks + 2×8.5 behaves)/3, native stacks and recovery, predictive gap | **8.7** (8.8 + 2×8.7)/3, freeform and pointer, transfer untested | **8.9** (9.0 + 2×8.8)/3, exemplary hinge geometry, partial anchor evidence |
| Interaction & feedback · forgiveness | **8.5** F9/F10, retry and Ctrl+F work, limited timing evidence | **8.5** plus context menu, history can move away from task | **8.6** repeatable handoffs and IME release, edge traversal uncertain |
| **Overall** | **8.4** Easy to understand and forgiving in the observed tasks, weakest at identifying what changed. Clarity ceiling 9.9. | **8.5** Strong simultaneous browsing and control across radically different windows. Clarity ceiling 10.0. | **8.6** Most considered use of changing space. Listening and editing persist through the observed transitions. Clarity ceiling 9.9. |

Overall is holistic. Clarity is lowest on each target. Its +2 ceiling never binds. Player identity, availability cues and incomplete live verification keep these below reference quality.

## Ranked findings and next comparison

1. **Minor defect · all · APPEAR-10, feedback.** In 55/293/527 versus settings 799/804/794, disabled Trim silence has exactly the same #1b1b21 on #faf8ff as enabled Speed and local Trim silence. In 99 both use #e4e1e9. Volume boost above the notice still works by design. At 200% in 166 only the start of the protocol explanation fits above the mini player. EditorComponents.kt:48–68 changes clickability while retaining the same row presentation. Group the affected rows under “Audio effects unavailable”, explain the server requirement in plain language and keep the text readable. Compare after scrolling the explanation offscreen. Availability should still be obvious.
2. **High-value design opportunity · all, especially P · recognition and character.** Fallback 2-expanded→12-switched, 762→756, 781→779, 739→734. Two different Episodes have identical rust MH tiles. The tooltip and full spoken identity help, but glance recognition relies on fraction, Playlist and date. Keep names off both players. Add a stable small Episode cue such as the publication day beside the mini fraction where space permits and a distinct corner mark keyed to Episode for missing art. Compare two same-show Entries in one Playlist at both scales. A listener should distinguish them without expanding, with no lost transport target.
3. **Accessibility risk · T/F · AX-01 follow-up.** Edge fragments counted above, especially 789 and 581. Lazy rows depend on text children that disappear before the clickable parent. Reproduce by advancing TalkBack across the last visible row and scrolling one increment. If reachable without a name, give that row its own label and state following the compact condition pattern in EditorComponents.kt, preserving independent trailing buttons. Require one announcement per action and zero empty stops.
4. **Tablet priority · design refinement · discoverable commands.** 362→727 moves the only Redo from x688 to x2284, now above unrelated Settings. F 600→721 similarly moves x634→1949. The active toolbar owns global history. Keep a single stable directory slot when both panes remain on screen, preserving snackbar priority and Ctrl+Shift+Z. Compare Undo → open Help → dismiss Help → Redo. The same hand position should recover Outdoors with no duplicate affordance.
5. **Fold priority · design refinement · hierarchy and density.** 625/628 repeat active state and Entry count across adjacent panes at 200%, leaving only two complete queue rows. Both directory and detail understandably retain their standalone summaries. In a flat two-pane window, try retaining count and active state in the selected row and only the policy in detail. Compare with 705 and tabletop 696–697. Recover vertical room for a third title without losing any context on the cover or moving the fixed tabletop controls.

No edits or iteration of the product. Preserve the three destinations, View vocabulary, blue and artwork-first players in each comparison.
