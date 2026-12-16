| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings | 9.1 | 9.2 | 9.0 | 8.0 | 8.6 | 8.9 | 8.6 |
| BBEdit · 30-settings-menus-and-shortcuts | 7.6 | 7.7 | 7.5 | 6.7 | 6.1 | 7.1 | 7.3 |

I opened both originals before PodList. Things aligns section starts with the project ring, keeps a 28 pt task cadence and lets the trial text fade too far. BBEdit's paired lists make the mapping concrete, though two clipped menu names, a faint “click to set” and three levels of detail in the sidebar icons slow scanning. I saw the required reference scores in the guidelines. No prior PodList score exposure or startup findings informed this review.


## Frame

**PodList Android · round 27 · 15 December 2026 · independent full audit.** No prior PodList scores seen. I ignored startup context. The local UI_Guidelines revision is `05ce726`. The scope ends at diagnosis and recommendations.

- **Task.** Find an Episode through a View or the Library, place it in a Playlist, control playback, return to the same work and recover edits.
- **Targets and era.** The same current working-tree debug 0.1.0 based on `f98800b0` on P (Pixel 7), T (Pixel Tablet) and F (Pixel 9 Pro Fold). APK SHA-256 `b38f189f0d65be42e8ec9bc9be1eec726fd2bcba9218c1041acc61c979708281` verified against `input/app.apk`. All three target 37, compile 37.2, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. Judge Android 16 API 36 system behavior on the English Google APIs x86_64 SwiftShader emulators and Android 17 API 37 flat APKsim content where matched. No assumption of Expressive APIs or requirement to use them.
- **Posture and audience.** A sovereign personal library for newcomers and perpetual intermediates, frequently reduced to a transient transport over another task. Some listeners maintain extensive queues with a keyboard. The local path has to make sense before anyone connects a server.
- **Nearest exemplar.** Things for calm recurring work, teaching inside the task and giving edits a way back. BBEdit for keeping substantial work, making commands findable and leaving experts in control.
- **Character and owner decisions.** Keep Views, Playlists and Library as three destinations with their own history, the difference between an Episode and an Entry, the blue seed, the quiet list rhythm and the artwork-led players with no visible podcast or Episode titles. Charge the recognition cost where it occurs. Preserve the named artwork and the route to Episode details. Source citations below are exclusively under `podlist-grading/android-27/frozen/`, especially `docs/design/android.md`, `apps/android/app/src/main/kotlin/app/podlist/`, sibling resources and the matching test trees.

## Flows and evidence

### Reading key and custody

Paths below are relative to `podlist-grading/android-27/`. A number denotes the corresponding PNG stem prefix and paired tree, with a bare number denoting the unsuffixed step unless a range includes its lettered steps. Unqualified paths apply in each of `phone/`, `tablet/` and `fold/`. I opened **720 distinct PNGs** as ordered, scaled contact sheets from the originals, with selected larger rechecks and native-resolution pixel sampling. Zero screens graded from a tree alone. This is the complete image list by exact set, intersected with `inventory.tsv` rows 2–721 so gaps do not invent steps.

| Images inspected for each target | Steps and use |
|---|---|
| `sim/{phone,tablet,fold}/setup/*.png` and `sim/{phone,tablet,fold}/{light,dark}/*.png` | Welcome, server and first screen, then 00, 10–20, 30–38, 40–44 and 50–51. Includes 11-queue, 12-actions, 14-paused, 15-expanded, 16-sleep, 18-entries, 32-episode, 33-menu, 36-add, 41-view and 42-add. Settled 100% content. |
| `{phone,tablet,fold}/{setup,light,player,dark,large}/*.png` | 01–03 setup, 00 and 10–23 including 12b and 20b, 30–38, 40–44, 50–51 light, 01–07 player including 05a/b, dark and large 01–07, 10–15, 20–28, 30–33 including P dark 21a/b where present. Platform observations, checks against sim and F fallback. |
| `{phone,tablet,fold}/{behaviour,editing,probes,lifecycle,feedback}/*.png` | Behaviour 00–11 including all 03/07 variants and both 11s, editing 00–07, 10–15, 20–26, probes 00–16 and 20–24 including 01b/c, 05a/b and 11a/b, lifecycle 00–03, feedback 00–17 including 04b/c and both dark/large pairs. |
| `supplement/{phone,tablet,fold}/*.png` | 18-toolbar, 19-redone, 20-settled. Same sessions as feedback. |

| Target | APKsim visual / diagnostic | Emulator platform / control / reference / fallback, including supplement | Total |
|---|---:|---:|---:|
| P | 59 / 0 | 102 / 61 / 12 / 0 | 234 |
| T | 59 / 0 | 106 / 59 / 12 / 0 | 236 |
| F | 53 / 6 | 120 / 46 / 10 / 15 | 250 |

I checked all seven manifest digests against the brief, their listed file hashes and all 190 frozen source hashes. No mismatch. I matched the 93 named rectangles in `comparison.tsv` back to the Compose JSON and UI Automator XML on both sides. All anchors present. Maximum coordinate delta divided by pixels/dp was 0.381 dp on P, 0 on T and at most 0.410 on F outside its light player. F Position, Play and Sleep differed by 24 px (9.85 dp), Collapse by 49 px (20.10 dp). F `run-info.txt` shows an 88 px top inset, later `extra.log` 136 px, consistent with a top-anchored bar and centered body shifting by different amounts. I excluded all six `sim/fold/light/15-expanded` through `20-mini` diagnostics and used the whole 15-frame emulator fallback, including `fold/player/` and the expanded portion of `fold/light/`.

I found no further material reference mismatch requiring substitution. In-app appearance changes can put Undo on sim where the system switch doesn't. Playback clocks and bottom system masks also differ. Each comparison across steps uses a single runtime. The emulator supplies all inset, input, large type, rotation, posture and lifecycle claims. No double credit for a reference. The fixture in `input/fixture.py` and `input/seed/library.json` supplies different feed lengths and one silent file. The quiet edge goes from a 45 min listing to 37:20 during playback and 45:12 in later probes. That makes the visible time basis unreliable for judging real feeds. It cannot test audio fidelity or production synchronization.

### What happened

The scripts are `input/{tour,matrix,extras,probes,lifecycle,feedback}.py` and `toolbar.py`. I used the profiles’ run info, action logs, tests, PNGs and same-stem XML/JSON. The measurement aids are `measurements.log`, `focus-measurements.log` and `comparison.tsv`. For example, `measure.py:35` filters for Share Episode and omits Download from its summary. The popup itself contains both. Measurements below are from the frozen pairs. PNG and XML were sequential. Clock values can differ by a tick.

| Task and evidence | Observed result, with boundaries |
|---|---|
| Arrival, setup/01-welcome → 02-server → 03-first, probes/20–24 | Start on this device leads the choice. The other path shows an HTTPS example and focused address above the IME. Populated Views has three useful starting rows. Fresh local Views has a dismissible three-step guide. Empty Library offers Add podcasts, which opens the name/feed field, then Back returns. Default and Trash are present locally. No forced account. |
| F1, light/10–12b, 13–19, 20–23 and dark/large 10–15 | Selecting Play from here transfers Current Entry from Market Hours to Deep Field. Now Playing, Pause and elapsed time appear, then Current Entry and Play return. P 0:00 → 0:06. Expansion in this strip is paused. Entry actions offers Add, Remove and Move up/down. The later Play/Pause cycles keep the same Entry. Sim 12-actions is a menu. |
| F2, light/30–38, dark/large 20–28 | Library → Deep Field → The quiet edge → overflow with Download and Share Episode → return → podcast row Add → sheet → dismiss → directory. The sheet identifies the Episode, active Default, alternatives and New Playlist, then Play next and Play last. No insertion or Share completion demonstrated. P dark/21 had a focused Search Episodes field and **no IME** on arrival. 21a shows it only after the explicit tap, 21b dismisses it, matching matrix.log. |
| F3, light/40–44, sim dark/40–44, dark/large 30–33 | Under 30 minutes shows six results and the filter/order. Inflation, explained with sandwiches reaches the same Add sheet and returns. The emulator dark and enlarged strips reach the View, return and Settings. They do not establish an enlarged F3 Add. Settings → Listening stats → Back in editing/02–05 retains the source. The chart continues below the mini player in P and T. |
| F4, player/01–07 and dark/large equivalents | Paused expansion → Sleep with 30 minutes, End of Episode and Start timer → return → Entries → 05a-switch-choices offers Commute (3) and Workshop (2) → 05b-switch-dismissed keeps Default (4) → player → mini. T replaces artwork with the queue and keeps transport. P and F use the available page. Dismissal works. Changing Playlists and starting a timer remain untested. |
| F5, editing/10–15 | Search the Library shows 15, then one result for “quiet”. The query and result survive detail and Back. Focus stays in the field through 12. On return at 14 the text remains without refocusing the field. |
| F6, editing/22–26 | Weekend survives rotation on P/T or cover and reopening on F, then Home and return. The P short layout puts the editor beside its actions. The three extra.log files still report PIDs 4836 / 5025 / 5113 after the kill request. No demonstrated death in this run. |
| F7, probes/01–05 | Long press produces one checked Episode, Ctrl+A five, Back leaves selection. T/F also have the checked source Deep Field, excluded from that count. Cancel, count, checks and batch actions agree. In 04 → 05 the last title moves up by 55 / 63 / 0 px. F scroll is established separately below. |
| F8, probes/07–10 | Default Entries → empty History with “Show Entries” → Listening Timeline with dated events and an explanation of Rewind → Entries. No rewind performed. |
| F9, lifecycle/01–03 | New Playlist → Outdoors → Home → process absent → new PID and focused Outdoors editor. lifecycle.log shows P 11523 → none → 11736, T 11892 → none → 12109, F 14120 → none → 14328. This establishes local draft and route recovery. It leaves arbitrary selection, deep scroll and in-flight requests untested. |
| F10, feedback/00–05 | Restored Outdoors → Default. The error *There’s already a Playlist called “Default”.* appears below Name and Create Playlist disables. Correction re-enables it. Enter creates Outdoors and focuses Entries. Ctrl+Z returns to the directory, Trash shows 1 Playlist and New Playlist receives focus. At **04 and 04b** only snackbar Redo is offered on P/T/F. At **04c** the snackbar is gone and toolbar Redo names the edit. No simultaneous contradictory Undo. T/F show the empty detail prompt and no obsolete selection. Ctrl+Shift+Z restores Outdoors and focus to Entries. |
| F10, feedback/06–17 and supplement/18–20 | Actual contrast change and reversal measured below. Tab → History → Listening Timeline, Shift+Tab → History. Dark traverses Listening Timeline → Find Episodes. Large traverses History → visible Timeline with full spoken name. Entries retains its underline. At 14 the second Undo still has snackbar Redo, so the conditional toolbar tap didn't run. 16–17 show Settings help and its shortcut sheet. In 18 Redo is present, on P in the directory and on T/F beside the still-open Settings detail. Tapping it restores Outdoors with snackbar Undo in 19, then named toolbar Undo in 20. |

### Window, posture and geometry

P/T/F order throughout. Native px ÷ 2.625 / 2 / 2.4375 gives dp at 420 / 320 / 390 dpi. XML rotation 0 → 1 → 0 for P/T in `behaviour/02–04`. Rotation and posture changes were deliberate. The elapsed progress and Pause state are evidence of continuing playback state.

- **P.** 1080 × 2400 (411 × 914 dp) → 2400 × 1080 (914 × 411) → portrait. 0:22 → 0:28 → 0:34. The portrait bar is 80 dp high and ends at y2337, leaving 63 px for gestures. The rail in landscape clears the cutout. Art beside controls leaves the full 64 dp-high Pause reachable. In 06–08 the same podcast returns. Only the first row fits comfortably above transport in short landscape.
- **T.** 2560 × 1600 (1280 × 800 dp) → 1600 × 2560 (800 × 1280) → landscape. 0:22 → 0:28 → 0:35. The 80 dp rail and checked source persist in the wide browsing layout. Detail content starts at x1236 and runs to 2356 (560 dp within 592). The portrait player stacks. In `probes/11-window-request`, probes.log actually reports bounds (892,102)–(1668,1482), **388 × 690 dp**. The screenshot shows the launcher outside, a single Default detail, wrapped titles, mini player and bottom bar inside. `12-full` restores the selected source and four Entries. No obstructing caption visible. Caption interaction and continuous resizing remain open.
- **F.** Inner 2076 × 2152 (852 × 883 dp), tabletop 2152 × 2076, cover 1080 × 2424 (443 × 994 dp). Flat directory x195–995 (328 dp), gap to detail x1054 ≈24 dp. In behaviour/02 → 03-0-book → 03-1-tabletop → 03-2-closed → 03-3-flat, Pause persists at 0:22 → 0:33 → 0:57 → 1:08 → 1:24. The log first reports rotation 3 instead of 1, then verifies HALF_OPENED at 0 and 1, CLOSED at 0 and OPENED at 0. Book seek starts at x1117 beyond the x1038 fold. Tabletop art ends at y999, Position begins at 1237 below y1038. In 06 and 07-0…3 Deep Field survives the same sequence. Book mini Play starts at x1077, 39 px clear of center. The thin track spans the seam. No important target observed under it.
- **F lower pane.** `probes/05a-tabletop` preserves source above and the compact podcast bar below, with Search as an action and two complete Episode rows. In `05b-tabletop-scrolled` Counting galaxies moves y1522 → 1358 and Voyager 1710 → 1546. The first title has gone under the pinned header while its metadata and trailing actions remain. A telescope made of ice enters at y1734 near the fixed mini controls at 1850–1967. A real scroll, with limited reading room. `11-closed`, `11a-cover-dark`, `11b-cover-large` and `12-opened` preserve Default. Large cover fits two full Entries before the third continues. `14-cover-search` restores “quiet” and one result. At 15 and 16 the actual text is “quietquiet”, zero results, with Clear search available. No failed lookup of “quiet”.

### Core motion and focus measurements

Emulator coordinates in px are left, top, right, bottom. The tolerance is 2 dp. Across-step movement below refers to the same identified element. The strips support sampled stability, with no five-run hardware timing, no intermediate frame trace and no controlled late arrival. A delay in a script cannot determine the 500 ms attribution window.

| Handles and pairs | P | T | F |
|---|---|---|---|
| F1 first Play from here, light/11 → 12 → 12b top | 580 → 623 → 623 | 369 → 394 → 394 | 547 → 587 → 587 |
| F1 mini Play/Pause, unchanged light/11–12b | 477,1967,603,2093 | 1312,1414,1408,1510 | 1077,1926,1194,2043 |
| F1 same current row, dark and large/13 → 14 → 15, top in each mode | 623 / 1064 | 394 / 594 | 587 / 997 |
| F4 Play left/top at 02 → 04 → 06 in player, dark, large respectively, Δ0 within each triple | 393,1451 twice then 393,1417 | 1848,713 twice then 1863,716 | 1470,983 then 1470,1007 then 1036,1416 |
| F4 Switch Playlist label, 05 → 05b, Δ0 all three modes. Light box | 802,394,1038,447 | 1137,244,1320,284 | 1594,327,1818,376 |
| F5 EditText editing/10 → 11 → 12 and 14 | 42,346,1038,517 | 1236,208,2356,338 | 1093,331,2037,490 |
| F9 lifecycle/02–03 and F10 feedback/00–02, Name | 42,346,1038,587 | 1236,208,2356,390 | 1093,331,2037,554 |
| F10 Create Playlist, feedback/01 disabled → 02 enabled | 679,1370,1038,1496 | 2080,752,2356,848 | 1699,1235,2037,1352 |
| Focused New Playlist, feedback/04 → 04b → 04c | 817,157,943,283 | 784,64,880,160 | 751,155,868,272 |
| Focused Entries, feedback/03, 05–08 | 42,644,278,770 | 1236,434,1416,530 | 1093,605,1312,722 |

The first F1 tap changes which row owns the status line and track. Its target drops **16.4 / 12.5 / 16.4 dp**. A different row, Joinery, moves down 33 / 9 / 82 px. This is a real cost to reacquiring a row. It coincides with an explicit change of current Entry. No evidence establishes a late shift. The first tick on the same current Entry and subsequent toggles hold. In F5, Save as a View appears when text becomes nonblank, moving the count by **48 dp** (126 / 96 / 117 px) below a fixed field. The count then holds through the result and return. I leave strict FLOW-01 N/O given those attribution gaps. No confirmed unprompted core shift or lost edit.

F10 toolbar history occupies reserved space before New Playlist after snackbar dismissal. Default and Trash stay at y345/537, 207/353 and 330/508 respectively through 04–04c. The keyboard tooltip stays by the focused plus. In editing/06 and feedback/02 the Create View and Create Playlist targets share bottom and right edges, with 63 / 48 / 59 px to Discard (≈24 dp). T/F peer toolbar actions share y64 / 155 with detail Back in light/31–32.

### Accessibility and contrast

I scanned app-package clickable, long-clickable, focusable, checkable, EditText and SeekBar nodes across **543 XMLs**, counting each matching node once per capture. A parent can get a name from visible descendants. I also checked shown clickable virtual nodes in all 177 JSONs, including diagnostics for comparison only. Counts are appearances, not unique controls.

| Audit | P | T | F |
|---|---:|---:|---:|
| XML candidates | 2,621 | 3,343 | 3,620 |
| Empty even with descendant text, description or hint | 1 | 0 | 8 |
| Of those, clipped or IME-obscured | 1 | 0 | 8 |
| Confirmed fully visible unnamed actions | 0 | 0 | 0 |
| Enabled clickable bounds below 48 dp on either axis | 34 | 46 | 15 |
| Shown clickable sim nodes / empty including descendants | 1,144 / 0 | 1,384 / 0 | 1,372 / 0 |

- P editing/06 has a 29 px sliver of the next condition at y1256–1285. F dark/33, editing/02 and 04, light/50 show 35 px of a Settings row. F large/21, 25 and 27 show 19 px of the next Episode. F editing/10 exposes a nominal 117 px blank clickable at y1361–1478 where the keyboard starts just below Joinery at about y1368. There is no visible fourth row label. These nine are candidates for unwanted traversal at scroll boundaries. Actual TalkBack stops are unknown.
- The undersized clickable rectangles occur at scroll/overlay edges, e.g. T light/31 last-row Play now ends at the player, and P large/05 Entry actions shows 67 px at the bottom. I found **zero confirmed undersized fully exposed buttons**. Ordinary row actions measure 126 / 96 / 117 px square (48 dp), expanded Play about 112 × 88 dp. Separate question for the non-clickable, focusable SeekBar in player/02. Its exported heights are 116 / 88 / 107 px (44.2 / 44 / 43.9 dp). P also has a 126 px thumb-region child. `PlayerPresentation.kt:416–445` requests a 48 dp minimum. The precise hit boundary needs input probes.
- Named Button leaves include Play, Back 15 seconds, Sleep, Off and the artwork opener with both names. Expanded art exposes “Deep Field · The quiet edge of the solar system”. Position is a descendant of the SeekBar, and the code supplies elapsed **of** total. XML alone doesn't establish the spoken range. Playback Position is a ProgressBar. Default is checked on Add, Volume boost checkable/off, Entries selected while focus travels, Episode selection checked independently of directory checks. Several merged rows export generic View with checked state. These trees and assertions do not establish live announcements, traversal or Switch Access.
- I sampled solid foreground and adjacent fill in the original sRGB PNG bounds, excluding antialias fringes, using (lighter relative luminance + .05)/(darker + .05). Floors are 4.5 for regular text and 3 for large text and necessary graphics. Examples below are ratios to one. No measured actionable pair fell below its floor. Inactive controls and redundant tints are separate from necessary marks.

| Sample | Actual pixels | Ratio |
|---|---|---:|
| Sim P/T/F light/32 title, metadata and Play now | #1b1b21 and #46464f on #faf8ff, #fff on #2b50c8 | 16.27, 8.86, 6.81 |
| Sim P/T/F dark/32 same roles | #e4e1e9 and #c7c5d0 on #121318, #002781 on #b8c4ff | 14.35, 10.89, 7.70 |
| P/T/F feedback/01 inline error and P 04 snackbar text / Redo | #ba1a1a on #faf8ff, #f2f0fa and #b8c4ff on #303038 | 6.13, 11.60, 7.71 |
| P/T/F feedback/06 → 07 → 08 Entries outline/ink on its actual fill | #2b50c8 on #e5e7f9 → #002781 on #e1e3f2 → original | 5.55 → 10.25 → 5.55 |
| P/T/F feedback/12-dark-tab and 13-large-tab ring | #b8c4ff on #232530, #2b50c8 on #e5e7f9 | 8.98, 5.55 |
| P/T/F player/02 and dark/02 inactive track, probes/02 selected row remainder | #777680 on #f4f3fc, #918f9a on #1a1b23, #666672 on #dfe1f9 | 4.07, 5.39, 4.39 |
| P light/31 and dark/21 check, large/21 Play now glyph | #fff on #176b39, #00391a on #80db9a, #1b1b21 on #faf8ff | 6.57, 7.82, 16.27 |
| T/F behaviour/11-hover first Play now | #1b1b21 on #d8d7de | 11.99 |

The small light/11 mini track has #777680 on #e9e7f1 (3.66) and blue on that fill (5.57), with a gap separating segments. The two pigments alone give 1.52. The track's immediate surroundings, separation and endpoint matter. Faint row dividers and hover fills aren't the only indicator. The player slider and controls have solid backplates. This sample does not establish every state on arbitrary publisher art or dark plus increased contrast.

For reading measure, the first complete body lines of the three `probes/20-local-start` instructions on P/T end at “import”, “and” and “last.” (47, 46, 51 characters, mean 48). F ends at “feed”, “30” and “Play” (28, 34, 32, mean 31.3). Text spans 556 px or 228 dp inside its guide, versus about 312 dp on P/T. Each F paragraph takes three lines. The last heading breaks before “to”. This is a localized TYPE-06 miss. Body leading of 14/21 and 16/24 sp is comfortable. The wider connection help is readable on all three.

### What the frozen code and tests support

All three `tests.txt` files report six successes. `UiStabilityTest.kt:90–125` compares the same current row at 411, 436 and 592 dp across status change and 0 → 2 s. It doesn't switch rows. Its other tests assert distinct focusable Button nodes in both Compose trees, ≥48 dp row/mini controls, platform names/roles, tooltip and artwork activation, and named tiles at 1× and 2×. `SheetFeedbackTest.kt:50–113` checks stale snackbar removal, deferral, option clearance, Undo above Done and subsequent background delivery in light at 1×. The 12 `checks/TEST-*.xml` reports total 100 tests, zero failures, errors or skips. Of these 51 are AdaptiveLayoutTest. Assertions cover mock hinge boundaries, realignment of a short editor, reserved rail during selection, tab focus independent of selection, both history commands, bounded queue and fixed tablet transport. These are controlled layouts. They don't establish delivery on physical hinges or animation quality.

- **Fast paths.** `EntryDragging.kt` keys rows by Episode, indexes their positions and derives playing identity. `PodListScreens.kt:673–755` reserves current progress at zero and separates action targets. `PlayerPresentation.kt:416–445` takes ticks only for the matching Episode. UiPerfReviewFixesTest rejects mismatched ticks and checks inverse moves. This limits stale content. No frame budget follows from source.
- **Lookup risk.** `SearchScreen.kt:43–69,86–103` updates the field immediately, clears selection, keys the lookup effect by query, revision and submit token, and evaluates on IO. The 150 ms debounce is for lookup. Prior rows/count remain bound and actionable until replacement. F5 and cover 14–16 settle correctly. A fast tap on old results during a delayed query is plausible and unobserved.
- **Draft and recovery risk.** `PlaylistSettingsScreen.kt:75–119` guards duplicate submission, makes the field read-only while busy, reserves one feedback line and snapshots the draft. `FormDraftState.kt` clears conditionally, `BrowsingState.kt` restores keyed anchors once and records settled scroll. `HistoryActions.kt:35–115` serializes inverses, but feedback uses the current undo command and a changed expected step can restart traversal. `PlayerPresentation.kt:104–108` uses collectLatest and `SheetFeedback.kt` scopes messages. A second edit while the first notice waits deserves a delayed two-edit check. No wrong-object reversal was observed.

## Cross-screen inventory

The following describes sampled screens. “None” means absent in that state. Each ordinary heading, count, instruction or empty message uses neutral ink. Filled means blue with contrasting text, tonal means a pale container with dark ink in light mode, reversed appropriately in dark. A snackbar is the inverse surface at bottom above navigation, with light text and a blue-toned action. Gear and overflow are trailing in the app bar.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | None | None | None | None | None | None | Centered filled Start on this device, then outlined Connect. Server form trailing Check and connect | Sync explanation below, address example under field |
| Views and fresh Library | None | None | None | None | Inline No Subscriptions yet + tonal Add podcasts. Wide detail centered Choose a View | None | Leading View rows or tonal Add podcasts below copy | Top guide with numbered steps and blue Hide |
| Library / podcast / View | Green check at top marks subscribed state | None | None | None | Wide detail prompt before selection | None | Trailing Add and Play now in row, below text at 200% where needed | Filter summary, Search Episodes and blue Show podcast details above results |
| Episode / Add | Checked active choice in sheet | None | None | None | None | None | Full-column filled Play now. Sheet bottom trailing tonal Play next and Play last | Episode title over choices, active label next to Default |
| Playlist / History / Timeline | Current Entry or Now Playing above title, tinted row and blue edge | None | None | None | Inline No History yet + tonal Show Entries | None | Trailing Play from here, tabs above list | Rewind explanation above events |
| Player / Sleep / Entries | Pause icon and running time in transport | None | None | None | None | None | Blue center Play, trailing Start timer in sheet, blue Switch Playlist near count | Skip seconds, Sleep state, count by choice |
| Search / New View | Count below field or at View footer | None | None | None | Inline No Episodes match + tonal Clear search | None | Blue Save as a View below field, filled Create View trailing in footer | Conditions helper under heading |
| New Playlist / created / restored | Snackbar Created or Restored Playlist “Outdoors” | Red duplicate reason below Name | None | Snackbar Undo then toolbar icon | Inline No Entries + Find Episodes | None | Filled Create Playlist trailing above keyboard | Name label remains |
| Directory after Undo | Snackbar Undone + original past-tense edit, Trash count | None | None | Snackbar Redo then toolbar icon | T/F centered Choose a Playlist | None | New Playlist at top trailing | Tooltip at focused plus |
| Settings / listening / shortcuts | None | None | None | Reserved toolbar slot when history exists | None | None | Setting rows, info beside stat, Done at sheet bottom | Secondary values, shortcut pairs and field exception |

**Mismatches.** F10 03 → 04 → 05 uses direct Created / Restored but wraps another past-tense action inside “Undone: Created Playlist …”. That leaves the actual move to Trash implicit. It modestly weakens feedback consistency in light. The timed action handoff itself is coherent and preserves recovery. Different heights move controls between row and footer deliberately. No sibling commit mismatch. The two Help descriptions in frozen android.md conflict (system only versus both surfaces). The last paragraph on shortcuts, actual 16–17 and `MainActivity.kt:104` agree on both. The system panel itself wasn't captured.

## Checklist

Verdicts apply separately to P, T and F unless a row states the difference. Pass is scoped to the sampled tasks or the direct implementation evidence given. N/O includes plausible paths with no decisive evidence. N/A covers absent features. No dependents of a failed parent. Mac and web checklists are N/A by target, excluded. Android signals follow separately.

| Core IDs | Verdict | Evidence or limit |
|---|---|---|
| FLOW-01, FLOW-03 | N/O | Measured changes above. No 500 ms classification of the changed current row or late-completion race with further typing. |
| FLOW-02, FLOW-04 | Pass | F5, F9 and F10 preserve input focus through editing. Error, correction and recovery stay in view. The tooltip leaves its focused control visible. |
| FLOW-05 | P N/A, T/F pass | No paired peer panels on P. Equal top action bounds in T/F directory and detail, aligned edges in tabletop. Art and transport are complementary. |
| FLOW-06, FLOW-07 | Pass | Fresh empty screens explain themselves, editor help stays, matching create footers and both Add sheets align. |
| KEY-01, KEY-06, KEY-07 | N/O | No complete keyboard-only pass, international layout, or paging and scroll-key series. |
| KEY-04, KEY-08 | Pass | F5/F9 arrival, F10 forward/reverse/return rings and 16–17 shortcut reference. Ctrl+A, Ctrl+Z and Ctrl+Shift+Z correspond to MainActivity and HistoryActions field guards. |
| DLG-01, DLG-02, DLG-03 | Pass | Routine creation and recovery stay modeless. IncomingContent.kt:31–47 and strings.xml use “Show download progress?”, a reason, Continue and Not now for an actionable permission choice. Source evidence for this alert. |
| DLG-04, DLG-05 | N/O | No destructive authorization, default action or keyboard cancellation trial. |
| DLG-07, DLG-09 | Pass | Single local layer, dismissible player choices and Episode menu, Back out of Sleep/Add, Done in shortcuts with system dismissal. |
| CTRL-02 | N/A | No parent/child checkbox hierarchy. |
| CTRL-03, CTRL-04 | Pass | Floating Name, server address, duration and scoped search labels. F10 validation at field. Bounded widths, localized speed and date formatting in EditorComponents.kt and PodListScreens.kt. |
| CTRL-05, CTRL-08 | N/O | No captured pressed interval or full transfer, cancellation and progress sequence. |
| CTRL-06, CTRL-07 | Pass | Entry menu groups move/remove and add, Episode retains primary Play. Search the Library versus Search Episodes in Deep Field. No history list. |
| LIST-01, LIST-02 | Pass | Named single-column feeds suit Android. ListeningStatsScreen.kt:84–90 provides Day and Time listened columns with enlarged stacking. |
| LIST-03, LIST-04, LIST-07 | N/O | Sort reversal, dense statistics table with long values, list focus and arrow behavior not exercised. Touch opens and selection work. |
| LIST-05 | N/A | No hierarchical disclosure tree. Podcast details are a page affordance. |
| LIST-06 | Pass | Checked Default radio, selected destination and tab, persistent parent marks on wide layouts. |
| DATA-01, DATA-05 | Pass | Weekend and Outdoors, including F9 verified restart. F10 shows the directory, Trash count and the restored Playlist itself. |
| DATA-04, DATA-06 | N/O | One reversible boundary confirmed twice. Depth, cross-edit ordering and complete relaunch of a scrolled, selected context remain open. |
| DRAG-01, DRAG-03 | Pass | Code evidence. EntryDragging.kt:153–202 implements drag and accessibility moves, light/20 has equivalent commands. AppModel.kt:245–279 records the inverse and reveal. UiPerfReviewFixesTest checks moves and undo in both directions. SettingsScreen.kt:48–106 supports picker and drop through a preview. |
| DRAG-05, DRAG-06 | N/O | Source has pin, translation, 3 dp insertion line, 64 dp edge loop, focus and 1.8 s highlight. Actual drag, cancellation, autoscroll and retained destination unobserved. |
| PTR-03, PTR-04 | N/O | Some tooltips and larger-device hover/context menus confirmed. Cursor shapes, gesture set and full tooltip coverage unknown. |
| APPEAR-03, APPEAR-05, APPEAR-11 | N/O | System light/dark and light contrast response established. Combined preferences, motion reduction and intermediate frames unverified. |
| APPEAR-04, APPEAR-09, APPEAR-10 | Pass | Pixel pairs above. Coherent vector families, distinct selected shapes, underlines, button hierarchy and bounded menus. Motion quality excluded. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-08 | Pass | System family, regular to bold, 12 sp annotations, 14–16 sp body, enlarged stacked actions and wrapping, typographic quotes, apostrophes and Timeline ranges. |
| TYPE-06 | P/T pass, F **fail minor** | 48 versus 31.3 characters in fresh guide. See measured sample above. |
| TYPE-07 | N/A | No tracked all-cap copy treatment. Initials and technical abbreviations are symbols or terms. |
| COPY-01, COPY-02, COPY-03, COPY-04 | Pass | Specific Play next/last, checked active Playlist, field-local duplicate reason, useful empty exits and sentence-case tooltip verbs. The history phrasing can be improved. |
| COPY-05 | N/A | No generative feature. |
| AX-01, AX-04 | N/O | Automated role and name checks and accessible move alternatives help. Blank edge nodes, spoken values and live assistive input still need verification. |
| AX-02, AX-05 | Pass | Selection has checks, tabs use underline, validation uses words. Playback has visible state, timer, pause and transport. No critical audio-only application cue in scope. |
| START-01, START-02 | N/O | No startup timings or dismiss → relaunch → reopen guide run. GettingStarted.kt persists dismissal in source. |
| START-03, START-04, START-05, START-06 | Pass | Contextual local guide and Help. AndroidDownloads.kt:118 requests the explanation at download, with the specific reason “Allow notifications to see download progress and stop a download.” Local use works without an account. Permission grant/denial unexercised. |
| START-07 | N/A | No account creation in this client. |
| EDIT-02, EDIT-05 | N/O | Field select/replace, SelectionContainer for notes and podcast URL copy code don't establish editing/clipboard representations end to end. |
| WIN-03 | Pass | P short editor, T freeform/restoration, F both displays and folds. Essential controls reachable in measured layouts. |
| TOOL-06 | Pass | Collapse and reopen via mini artwork, dismiss selection to restore navigation, Settings Help exposes guide again in code. |
| SIDE-03 | P N/A, T/F pass | No P browsing sidebar. Collapsed T/F directory reachable via leading Back or Android Back, and restored on widening. |
| SIDE-04 | P N/A, T/F pass | T/F light/31 → 32 Deep Field remains checked, marked and tinted. Default and Under 30 minutes similarly marked. P is sequential. |
| SET-01 | Pass | Settings gear for defaults, Subscription settings on Deep Field and Playlist settings in Default. |
| RESP-01, RESP-02, FOOT-02 | N/O | No first-frame times, input latency samples, physical long-list hitch trace or representative release profiling. |

| Target | Pass | Fail | N/O | N/A | Applicable coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 43 | 0 | 30 | 8 | 43/73 = **58.9%** |
| Tablet | 46 | 0 | 30 | 5 | 46/76 = **60.5%** |
| Foldable | 45 | 1 minor | 30 | 5 | 46/76 = **60.5%** |

Each row accounts for 81 core IDs. Coverage is (pass + fail) / (81 − N/A). No verified blocker or major. F TYPE-06 has no numerical cap. Coverage measures evidence, not quality.

## Android comparison and signals

I opened these published originals under UI_Guidelines `examples/screenshots/published/`. The comparisons address similar tasks and density. The reference evidence doesn't establish the apps’ current behavior.

- **P.** `android-phone/niagara/02-home-plum.jpg` keeps names on a strong keyline. PodList's Views is similarly economical. Its queue pays for two trailing commands and a leading drag handle by wrapping earlier. `android-phone/buzzkill/01-pick-action-top.jpg` pairs names with consequences at considerable vertical cost. PodList's Add chooser fits three named destinations and both outcomes without that cost. Its Switch menu is less well separated from what is underneath. No current matching Google phone player in this local comparison set.
- **T.** `android-tablet/google-calendar/02-week-with-month-pane.jpg` (2024) gives about 69% to the working week. PodList likewise keeps the source available, but a 560 dp working column occupies only 44% of the whole landscape width. The controlled line length helps notes. It makes the gap to the source noticeable on queue work. `android-tablet/solid-explorer/01-selection-context-menu.png` uses count, tint and checks. PodList keeps those cues without covering selected content in F7.
- **F.** `android-foldable/google-calendar/01-month-with-event-detail.jpg` gives comparable weight to month and detail. PodList makes the selected parent easier to trace with its leading rule and tint. `android-foldable/youtube/04-tabletop-pixel-fold.webp` separates media and controls across the fold. PodList does this well for the player. The lower browsing pane bears more simultaneous duties than that media example.

No clear imported platform idiom. The largest departures from a conventional Android media surface are hiding track identity in the artwork and using a second page for queue details at narrower widths. They cost recognition or an extra action. Neither breaks system navigation. Material's utilitarian controls fit here. A different animation or shape family by itself earns no points.

S means pixels, R means recorded emulator behavior, B means platform tree or build evidence, C means frozen code. Each populated cell is a separate verdict. A dash is outside that target. Partial evidence for a signal is bounded by the stated gaps.

| Signal | P | T | F | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S/B. Three labeled peers in the bottom bar or rail, top actions separate, leading Back inside detail only. Cover and compact window return to bar. |
| L2 Visual language | Adapted | Adapted | Adapted | S/C. Blue tonal Material surfaces, related symbol pairs, standard sheets, distinctive transport emphasis. T keeps visible controls next to Entries. F moves regions at the fold. |
| L3 Density, type, system frame | Adapted | Adapted | Adapted | S/B/C. 16 dp content margins, dp actions, 12/18 to 20/28 sp styles, real 200% reflow and IME clearance. T/F rail expands to about 110 dp at large type. SeekBar boundary remains uncertain. |
| B1 System navigation | Adapted | Adapted | Adapted | R/C. input/cap.py sends keyevent 4. F4 Back unwinds Sleep, menu and Entries. Selection cancels, search returns. Final collapse uses the explicit control. AdaptiveFrame and PodListScreens handle pane/root stacks. Predictive gesture preview and cancel N/O. |
| B2 Preferences and access | Adapted | Adapted | Adapted | S/R/B/C. System light/dark, measured contrast round trip, enlarged type, named buttons and checked versus focused states. System locale formatters. Only English and no live reader. |
| B3 System surfaces and lifecycle | Native | Native | Native | R/C. Three distinct F9 restarts. Sharing.kt uses Android chooser with text/plain, AndroidDownloads has a channel and feature-scoped request. No live external target, notification delivery or widget test. |
| L4 Window use | — | Adapted | Adapted | S/R. T bounded source/detail, queue beside controls, compact detail on resize. F 328 dp source reduces to 288 at 200%, book split follows the fold, cover uses one column. |
| B4 Input parity | — | Adapted | Adapted | R/B. behaviour/09–10 focuses Views then Playlists on both, 11-hover highlights first Play now, 11-right offers Play now, Add to a Playlist and Select Episode. F7 and F10 verify shortcuts. Hardware attachment, full key traversal and stylus N/O. P 09–10 focuses Back then Subscription settings. |
| B5 Windowing and transfer | — | Adapted | N/O | R/C. T observed freeform bounds and return, no lost current item. Picker/drop route present. F verified posture changes, no independent desktop resize or transfer run. |
| B6 Connected displays | — | N/O | N/O | No display migration or disconnect. |
| L5 Fold-aware layout | — | — | Adapted | S/R. Book separates art and transport. Tabletop uses upper source and lower detail. Controls clear the measured center with limited lower viewport. |
| B7 Fold continuity | — | — | Adapted | R. Two full posture traversals with player and podcast plus Weekend through closing. Deep scroll across a fold and physical crease N/O. |
| B8 Cover and inner | — | — | Adapted | S/R. Three cover appearances, restored queue and query, appropriate bar/rail change. This is a full-height book cover. Tiny flip cover out of scope. |

## Scores

All scores are out of 10. Every category below meets **Strong (7.0–8.9)**. The cited deliberate details distinguish them from generic competence. Recognition, density and partial behavior evidence limit claims to exemplary quality. Platform fit uses (Looks + 2 × Behaves) / 3 rounded to a tenth. Stability is partial from automated step pairs, with light including F5–F10 and shorter dark and enlarged runs. The lowest appearance band caps Consistency at 8.9 throughout. No checklist cap lowers a category. Overall is holistic, bounded by the lowest category + 2.

### Android phone

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.4 | 17/24 titles against 14/21 metadata, clear two-line Episode heading and readable action grid at 200%. Repeated metadata can occupy three lines. | accessibility |
| Hierarchy | 8.1 | Play leads detail and expansion. The two secondary action rows under a large heading on large/22 push notes past the first viewport. | content-first |
| Spacing & density | 7.9 | 16 dp edges and full targets, 24 dp between draft actions. One complete podcast row in landscape and tight enlarged queue. | craft |
| Color & contrast | 8.6 | Strong paired text and focus contrast, effective green check. Switch menu relies heavily on its edge shadow. | accessibility |
| Iconography | 8.0 | 15/30 numerals, filled destination, strong Play, recognizably different Add and overflow. Mini queue and drag handle need familiarity. | conventions |
| Consistency & polish | 8.2 | **Stability 8.1 light / 8.4 dark / 8.2 enlarged.** F1 row transfer and F10 wording cost some polish. F4 return and F10 04–04c leave controls fixed. | stability |
| Clarity | 7.7 | The guide and empty History teach next steps. DF alone cannot distinguish five Episodes on the compact player. Episode details are a further action away. | plain-language |
| Platform fit | 8.4 | **Looks 8.5, Behaves 8.3 → 8.37**. Compact bar, short-layout rail, careful IME treatment and real Back. No predictive cancellation sample. | conventions |
| Interaction & feedback | 8.3 | Focused correction and Enter → Undo → Redo work through recovery. Above-keyboard exits are clear. Full assistive path and response times ungraded. | forgiveness |
| **Overall** | **8.1** | A capable recurring listening tool with unusually good recovery. Compact recognition is the weakest part of resuming work. Clarity 7.7 sets a 9.7 ceiling. | character |

### Android tablet

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.5 | Bounded notes, single-line stat values and clear role changes across rail, directory and content. Long empty spans between text groups. | craft |
| Hierarchy | 8.3 | Selected source survives drill-in. Replacing cover art with Entries preserves the best control surface. On empty detail the central prompt is visually distant. | content-first |
| Spacing & density | 7.7 | Bounded 560 dp fields and centered sheets are comfortable. The broad gap between directory and working column adds scanning effort in landscape. | simplicity-not-minimalism |
| Color & contrast | 8.6 | Clear hover glyph, legible active labels and focus ring independent of underline. Close tonal surfaces rely on the extra state marks. | accessibility |
| Iconography | 8.1 | Aligned pane actions and selection checks, two visually identical settings gears distinguished primarily by proximity and tooltip. | conventions |
| Consistency & polish | 8.5 | **Stability 8.5 light / 8.6 dark / 8.4 enlarged.** F4 transport stays even through Entries. F10 keeps toolbar pitch. F1 changes the row height least here. | stability |
| Clarity | 8.0 | Source remains marked through Episode. Visible next items alongside transport help identification. Sparse roots and the distant history action still require scanning. | hierarchy |
| Platform fit | 8.6 | **Looks 8.5, Behaves 8.7 → 8.63**. Real 388 dp freeform adaptation, rail, contextual menus and keyboard focus. External display N/O. | adaptability |
| Interaction & feedback | 8.5 | Right click, field recovery, visible focus return and toolbar Redo from Settings. A centrally placed snackbar hands off to a distant left action. | user-control |
| **Overall** | **8.4** | Strongest when managing and listening at once. The work survives a radical width change. Spacing 7.7 sets a 9.7 ceiling. | adaptability |

### Android foldable

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.9 | Cover Timeline abbreviation preserves semantics, inner titles wrap cleanly. Fresh guide averages 31 characters and orphans “to”. TYPE-06 minor, uncapped. | accessibility |
| Hierarchy | 8.2 | Marked parent, art over transport and scoped short header. Tabletop scroll separates the leading title from its controls. | hierarchy |
| Spacing & density | 7.6 | Flat 328 dp source and wide-enough detail serve browsing. Lower pane fits only two complete rows before partial actions. Cover at 200% is tight. | content-first |
| Color & contrast | 8.5 | Good selected progress and dark labels, reversible contrast. Guide and empty pane are tonally very close. | accessibility |
| Iconography | 8.0 | Compact Search replaces field in tabletop, meaningful skip symbols and queue tiles. Cover still depends on interpreting mini symbols. | conventions |
| Consistency & polish | 8.1 | **Stability 8.0 light / 8.3 dark / 8.0 enlarged.** F4 control triples and 05–05b hold. Largest F1 downstream reflow and F10 wording temper the grade. No penalty for emulator inset changes. | stability |
| Clarity | 7.8 | Parent mark, checked counts and query recovery help. Untitled player, dense cover metadata and cramped guide slow recognition. | plain-language |
| Platform fit | 8.6 | **Looks 8.5, Behaves 8.6 → 8.57**. Genuine book and tabletop geometry, continuing counter, intact draft and matched cover. Independent windowing and connected display N/O. | adaptability |
| Interaction & feedback | 8.4 | Same active task across four states, keyboard and pointer parity, visible correction and recovery. Tabletop partial row requires extra care. | user-control |
| **Overall** | **8.2** | Convincing continuity across both displays. The lower pane and first-run reading width are the principal compromises. Spacing 7.6 sets a 9.6 ceiling. | character |

## Ranked findings and next step

Only item 1 is a confirmed checklist failure. The rest are design costs or risks, ordered by effect on the recurring task within each group. No evidence of a blocker or major failure. No change made to the product.

1. **Minor · F · fresh Views · TYPE-06.** `fold/probes/20-local-start.png`, 228 dp body column, mean 31.3 characters, three paragraphs at three lines and a heading ending in a one-word line. A 328 dp directory pays for card margins, inner padding and a number column while detail is an idle prompt. When no detail is selected, use the available bounded detail region for the same dismissible guide, preserving the three starter Views. Keep the compact guide on the cover. Compare at 100% and 200%, seeking 45–90 characters in normal full lines, intact Hide/Add and no orphaned heading.
2. **Design cost · P/T/F · queue · stability, FLOW-01 attribution open.** `light/11-f1-02-queue.png` → `12-f1-03-playing.png`. Adding a status line and time track only to the new current row moves the initiating button by 12.5–16.4 dp. The same-row first tick is already stable. Try placing the status beside the metadata when it fits and anchoring the trailing action to the title block, keeping the status explicit and ≥48 dp targets. Compare the same transfer and first tick separately. Aim for ≤2 dp drift without paying for an empty line on every row.
3. **Design cost · P especially, also F cover and T · recognition, character.** `phone/player/02-f4-02-expanded.png`, `fold/probes/11b-cover-large.png`, `tablet/player/05-f4-05-up-next.png` and light/31. Five Deep Field Episodes can share one DF fallback. The spoken name is excellent. A sighted listener returning to a paused cover cannot distinguish those items from the artwork. Preserve the owner's title-free surface. Give the existing Episode action a clear “Episode details” label where it fits and offer the same direct detail route from the mini artwork's contextual actions. Compare time and taps to identify two same-show items with no visible Episode or podcast titles added to either player.
4. **Design cost · T · spatial continuity.** `tablet/light/11-f1-02-queue.png` and `tablet/feedback/04-undo.png` → `04c-after-snackbar.png`. The source ends near x984, detail text begins at x1236 and the Redo label shifts from x1878 to an icon at x688. Independent centering gives a comfortable reading measure but separates related decisions. Try reducing the inner gutter by aligning the bounded detail column closer to the directory. Keep the existing fixed toolbar slot, arrows and large outer margin. Judge source-to-title scanning side by side with the same four Entries, including 200% and 388 dp restoration.
5. **Design cost · F · tabletop, direct-manipulation.** `fold/probes/05a-tabletop.png` → `05b-tabletop-scrolled.png`. After 164 px of scroll the first title is hidden while its action symbols remain by metadata. A pinned compact bar and mini player constrain the list. Test a smaller redundant header gap or keeping the title line with the action pair as it exits. Compare complete identifiable rows and accidental taps after the same scroll. Keep controls on their own side of the hinge and free scrolling.
6. **Polish · P/T/F · feedback and action grouping.** `feedback/04-undo.png` and `04c-after-snackbar.png` combine an undo prefix and a completed action. HistoryActions stores a past-tense acknowledgment as the action description. Give this inverse its own outcome text, e.g. *Moved Playlist “Outdoors” to Trash* with Redo, and a short command label such as *Redo creating “Outdoors”*. Preserve the one-action handoff. In `light/32` → `33` Download appears twice among two overflow choices. Consider keeping Download on the page and directly exposing Share Episode in the existing overflow slot when it is the sole remaining command.
7. **Polish · P · enlarged switcher, APPEAR-10.** `phone/large/05a-switch-choices.png` covers x42–449 over the current row. Surface #efedf7 versus row #eaebf9 is 1.02:1. The shadow and opaque fill separate them, and actual menu text is strong, so this isn't a failed text contrast test. An outline or more horizontal inset would separate the two choices from the cut-off words immediately outside them.
8. **Unverified risks · all · FLOW-03, AX-01, L3.** Use a delayed lookup with a second query and immediate tap, then two rapid edits while feedback is pending. Verify the acted-on query and the exact object restored. If reproduced, associate visible results with the evaluated query and bind the snackbar to its edit. Traverse the nine clipped edge cases with TalkBack and probe the outside 2 dp of the seek area before changing touch handling.

**Primary recommendation across the three targets.** F Spacing & density at 7.6 is the lowest scored category. The nearest contrast is SPACE-06, Resizing leaves usable panes. No named anti-pattern fits exactly. A pinned header, mini player and the fold divide the already short viewport. Things would keep each title and its action recognizable together. First try reserving the header's current compact height but making the scrolling row's action pair track its title line instead of the center of the entire metadata block. Compare the same 164 px scroll in item 5 and at enlarged type. Seek zero fully exposed command pairs with an obscured title. Protect 48 dp targets and the three-destination rail. Expect better clarity and density, with a risk of irregular vertical alignment for wrapped titles. No change to blue, terminology or the artwork-led transport.

**Highest-impact comparisons.** P first compare the same-show identification route in item 3. T first compare the source and work-column alignment in item 4, preserving the excellent fixed transport. F first compare the lower-pane scroll in item 5 for everyday use, and correct the measured guide issue in item 1. The owner choices and the blue visual identity should survive all three comparisons.

**Remaining limits.** Cold-start and 200 ms first response, typing and drag latency, release footprint, long-list frames, real audio, live service failures, physical hinge and hand reach, accessibility speech, alternative hardware, locale, predictive gestures, external displays and production sync are unmeasured. No builds, new captures, device runs or product edits were part of this audit.
