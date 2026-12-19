| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things | 9.2 | 9.3 | 9.1 | 8.0 | 8.7 | 8.9 | 9.0 |
| BBEdit | 7.7 | 8.0 | 8.3 | 6.9 | 7.1 | 7.6 | 7.6 |

Opened and scored UI_Guidelines 0c0e8dd, examples/screenshots/things/02-project-headings.png and bbedit/30-settings-menus-and-shortcuts.png before PodList. Things' task alignment and blue headings make groups immediate, though the promotion is pale. BBEdit's paired menu columns repay the density, with faint shortcut prompts, clipped names and a less unified symbol set. No exposure to prior PodList scores. I used the prescribed external exemplars only.

## Frame

- **Task** Find Episodes in Views or Library, arrange Playlists and control playback locally or with a private server.
- **Target** P is Android phone, Pixel 7. T is Android tablet, Pixel Tablet. F is Android book foldable, Pixel 9 Pro Fold. Triples below follow P/T/F order.
- **Era** Current 0.1.0 debug from the 86a7c561-based tree, identical APK 1c9820b93ed1824e995ff7bd4efab41b2061843d71fd6013ad70d363b3c6cab5. Compile 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. Android 16 API 36 Google APIs x86_64 SwiftShader emulators, English, light and dark 100%, light 200% and a light contrast round trip. Android 17 API 37 APKsim supplies flat settled visuals only.
- **Posture** Repeated short visits around background listening, with longer focused sessions to manage a Library.
- **Audience** First-time listeners through regular keyboard and touch users who learn a few frequent actions.
- **Nearest exemplar** Things for a guided personal collection, with BBEdit's command depth relevant to repeat use. Android conventions govern both.
- **Character and decisions** Keep the three peer destinations Views, Playlists and Library, View terminology, PodList blue (#2b50c8) and artwork-led players with no visible podcast or Episode names. Preserve the current Entry marker and progress line.

## Evidence and method

All paths below are relative to podlist-grading/android-38. I verified the APK, source manifest (278 files) and evidence hashes. I used frozen/docs/design/android.md and only frozen/apps/android for app and test source. Kotlin filenames below are under app/src/main/kotlin/app/podlist unless qualified.

I opened **885 distinct PNGs** in reduced contact sheets, revisited selected frames larger and sampled source pixels. The survey covered the full set at reduced scale. Only selected frames received full-resolution close readings. The exact image list is every png row of inventory.tsv without exclusions. For example, P light/11 means phone/light/11-f1-02-queue.png and its XML. Numeric stems and ranges below include existing lettered steps only. Prefixes such as reveal go before the device. I scanned all 708 XML and 177 JSON companions. Checked state, focus ownership, accessibility names and some exact bounds rely on those trees. No flow was judged from trees alone.

| Image series | P | T | F |
|---|---:|---:|---:|
| sim, setup/01–03 and both light and dark 00, 10–20, 30–38, 40–44, 50–51 | 59 | 59 | 59 |
| Device folders, setup through feedback | 181 | 177 | 191 |
| supplement / fallback / settings / audio / trim / reveal | 3/23/12/6/6/4 | 3/19/12/7/6/4 | 3/22/12/7/6/4 |
| Total | 294 | 287 | 304 |

I checked all 31 rectangle pairs per device in comparison.tsv against the two trees and compared each **reference** visually. Sim → emulator pairs were setup/03, light/11, 15→player/02, 16→player/03, 32, 41, 50 and dark/12, 15→dark/02, 36→26, 41→31, 50→33. Worst edge deltas were 0.381/0/0.410 dp, zero missing. Clocks, positions, retained navigation and the sim appearance Undo do not change the comparisons. No material divergence or sequence replacement. I used 177 visual frames once for settled 1× app design and the 36 references for comparison only. The 179 controls and 493 platform frames supply Android evidence. No diagnostics. The separate fallback directory tests missing covers. I never used simulated bars, a simulated hinge or cross-runtime before/after pairs.

Input evidence includes input/{cap,capture,matrix,extras,probes,lifecycle,feedback,fixture}.py and toolbar.py, fallback.py, settings.py, audio.py, trim.py and reveal.py, with per-profile run-info.txt, tests.txt, action logs and no-cover-server.log. Measurements below are my ledger for the named strips. Coordinates are raw px from upper left, divided by 2.625/2/2.4375 for dp (420/320/390 dpi). I checked top and left changes against 2 dp between comparable states, excluding requested navigation, scrolling and reflow. There is no timed frame stream to distinguish every late move or guarantee stability between observations. XML follows PNG, so the timer can advance.

## Flows and measurements

**Setup and discovery.** setup/01–03 offers Start on this device and Connect to a server with the reason to sync. The server field gets focus, explanatory text and keyboard. First populated Views and light/00 show New this week and Episode shortcuts. P puts up to three below the list. T/F use the adjacent preview for up to eight. The local probes below cover a genuinely empty start.

**F1 and F8.** light/10–13 starts in Playlists. Default goes from Market Hours paused at 2/4 to Deep Field playing at 1/4. The row gains Now Playing and Pause Episode, then Current Entry and Play from here at 12b. The mini player was deliberately paused before 13. light/20,20b,21–23 and probes/06–10 show the menu and dismissal, empty History with Show Entries, Listening Timeline with dated events and a Rewind explanation, then Entries again. dark and large/10 already retain Default, 12 opens the menu and 13–15 return, toggle transport and pause. At 200% the shortened Timeline keeps Listening Timeline in the tree.

| Same-row checks | P | T | F |
|---|---|---|---|
| First play target x,y in light/11→12→12b and dark/13→14→15 | 786,558 | 2164,369 | 1803,527 |
| Square side | 126 | 96 | 117 |
| Following title x,y, light | 189,902 | 1348,582 | 1230,846 |
| Play x,y in large/13→14→15 | 912,772 | 2302,453 | 1920,726 |

Each target is 48 dp. Measured transport drift within each triple was zero. Wrapping moves the enlarged menu below the button by design. In light/11 the T/F directory and detail titles start at matching y=84/179 respectively.

**F2 and F3.** light/30–38 opens Library → Deep Field → The quiet edge of the solar system. Resume and Add are distinguishable. Detail 33 and row 36 open the same Add sheet. light/40–44 reaches Under 30 minutes, six Episodes and Add at 42. The active “Default” choice explains that moving an existing Entry preserves progress. Play next and Play last remain visible even at P large/23, y=2176–2274 above the gesture region at 2337. light/50–51 visits Settings and returns. dark and large/20–28 repeat both F2 routes. P dark/21 arrives unfocused without IME, 21a deliberately focuses Search Episodes and raises it, 21b dismisses it while retaining field focus (matrix.log). dark and large/30–33 visit the View, return and open Settings. They do not demonstrate F3 Add on the emulator. The sim dark View sequence does show the sheet.

**F4.** player/01–07, dark/01–07 and large/01–07 show paused expansion, Sleep with 15/30/45/60 minutes, custom and End of Episode, return, Entries, switch choices at 05a, dismissal at 05b retaining Default, player and mini. See also light/15–19. P trades art for the queue with transport still reachable. T has room for three regions, F flat keeps list and controls together without art in Entries. Actual switching is demonstrated separately below.

**While playing.** behaviour/02–04, 06–08 and matrix.log show Pause and advancing time, then Deep Field through the same display changes.

- P rotates 0→1→0, 1080×2400 (411×914 dp) → 2400×1080 → portrait, 0:24→0:31→0:37. The short landscape window uses a rail, artwork left and controls right. Podcast Search reduces to an icon.
- T rotates between 2560×1600 (1280×800 dp) and 1600×2560 (800×1280 dp), then back, 0:23→0:29→0:35. The portrait rail stays, the directory yields to detail. probes/10→11-window-request→12-full confirms actual freeform bounds (892,102)–(1668,1482), 388×690 dp. Default Entries persists with bottom navigation. Back starts at y=118, tabs at 311, navigation ends at 1482. No visible collision. Independent caption-button behavior remains unverified.
- F behaviour/02→03-0/1/2/3 gives 0:25→0:37→1:01→1:13→1:31 on the same Episode. 06→07-0…3 keeps the podcast. Book is HALF_OPENED state 1, rotation 0, 2076×2152 (852×883 dp). Art ends x=999 and seek begins 1093 around x=1038. Tabletop is state 1 at verified rotation 1 after the rotation-3 warning, 2152×2076. Art ends y=999, Position begins 1237 and Pause is at 1442 below y=1038. Closed state 0 is 1080×2424 (443×994 dp), rotation 0 with bottom navigation. State 2 restores flat.
- F probes/01b and 01c show half-open then reset. In 05a→05b the directory occupies y=292–1038, rail ends 636, title stays at 1052–1121 and 5 Episodes at 1121–1161. The lower scrolling area is y=1185–1822, just 261 dp. Counting galaxies by hand moves 1457→1305 as the first row partially exits. This is a real scroll. probes/11,11a,11b→12 keep Default on light, dark and enlarged cover and open again. Cover Views and Search 13–16 already show “quiet” in 14. Typing without clearing still leaves “quiet” and one result after keyboard dismissal. Fresh entry on cover is unproved.

**F7 and pointer.** probes/00–05 long press selects one, Ctrl+A selects five and Back clears. The first title moves −55/−63/0 px on the ordinary swipe. F's tabletop pair supplies the positive scroll result. behaviour/09→10 moves keyboard focus Back→Subscription settings on P and Views→Playlists on T/F. T/F 11-hover shows the Play now state layer at (2260,697)–(2356,793) and (1920,927)–(2037,1044). No tooltip visible in either PNG at 550 ms. The later tree cannot exclude one and EditorComponents.kt provides ActionTooltip via TooltipBox. 11-right shows an anchored Play now, Add to a Playlist, Select Episode menu. P has no pointer probe.

**F5, F6 and F9.** editing/00–07 reaches Settings, populated Listening stats at 03 on all three (three period summaries under a minute, zero finished, one day and chart), scrolled Settings, Views and New View with 15 matches, then returns. editing/10–15 narrows 15 Episodes to one with “quiet”. IME tops are 1517/864/1372 per extra.log. Dismissal retains focus at 12, detail opens at 13 and return at 14 keeps the query unfocused. Search bounds stay (42,346)–(1038,517), (1236,208)–(2356,338), (1093,331)–(2037,490) at 10/11/12/14.

editing/20–26 keeps Weekend and field focus through rotation, single-pane or cover and reopen. P landscape puts actions beside input (178,85)–(1602,326). PIDs 5031/5150/5199 remained after the kill attempt. **Only lifecycle/00–03 establishes process death**. In lifecycle.log the PIDs go 12191→absent→12407, 12249→absent→12469 and 14488→absent→14707. Outdoors returns intact without focus or IME.

**F10.** feedback/00–03 replaces the restored name via Ctrl+A with Default. ‘There’s already a Playlist called “Default”.’ appears in red and Create is disabled. Outdoors clears it. Name stays at (42,346)/(1236,208)/(1093,331), Create text at (742,1407)/(2128,780)/(1758,1269), zero drift. Enter creates Outdoors with Undo and focus on Entries.

- Ctrl+Z at 04 and 04b moves Outdoors to Trash (one Playlist). The snackbar alone offers Redo. At 04c it expires and the toolbar takes over with ‘Redo: Restore Playlist “Outdoors”’. New Playlist keeps focus at (817,157)/(784,64)/(751,155). P returns to directory, T/F correctly show the empty active Default preview. Ctrl+Shift+Z at 05 restores Outdoors with Undo, focused Entries through 06–08.
- At 09,10,11,11a the focused nodes are History, Listening Timeline, History via Shift+Tab, then Find Episodes after two Tabs. 12-dark-tab→12-dark-next is Listening Timeline→Find Episodes. 13-large-tab→13-large-next is History→Listening Timeline. Selected Entries keeps its underline independent of focus.
- At 14 the second Undo still has snackbar Redo. The conditional toolbar tap did not run. 16–17 reach Settings and Keyboard shortcuts including Ctrl+F/P/A/Z and Ctrl+Shift+Z. supplement/18 restores access to the directory with T/F Settings still alongside. The toolbar Redo actually restores at 19 with Undo, settling at 20 to “Undo: Move Playlist “Outdoors” to Trash”.

**Local start.** probes/20,20a show the numbered guide inline or adjacent at both scales. 20b Hide leaves Add podcasts. P 20a1→20a2 reaches Add with IME and returns to guide. 20c→20e→20f→20g reaches Add at 200% after Hide, closes keyboard first, then returns to Views. All three 21–24 reach empty Library, Add, keyboard dismissal still on Add, then Playlists. fallback/phone/14→15-direct-add→15-1-back→15-2-back independently confirms two Backs with the guide still hidden.

**Missing covers and interrupted sync.** fallback/1-mini,1-expanded,2-mini,2-expanded show blue DF with square corners (1/4) then rust MH with diagonals (2/4). Both sizes expose full names and position in semantics. 2a→2b→2c across Home and resume coincides with GET sync/pull?since=26 returning 503 then 200 about ten seconds later on port 8766. “The server couldn’t sync. Showing local data.” and Try again clear on recovery. Controls remain in place. Manual Retry was not exercised.

3–4 Ctrl+P plays then pauses. 5 Ctrl+F focuses empty Library Search, 5a R alone enters “r” with 12 results, 6 Delete clears to 15 with keyboard dismissed. 7–8 Play next adds Who sets the price of rice? with ‘Added 1 Entry to “Default”’ and Undo. At 9 the player stays on shipping at 2/5. 10 inserts rice between shipping and Joinery. 11 opens choices, 12–13 show Commute playing rice, MH 1/3. Logs report no IME in Entries or after switching. F 14–16 collapses to Search, reopens and shows Commute Entries again without IME.

### Settings, editing and restoration

The server in input/seed/health.json speaks protocol 11. light/50, dark/33 and large/33 offer Volume boost, explain “Audio effects unavailable” and ask for a server update. Trim is unavailable. Domain SyncProtocol.kt:37 requires 12 for SetAudioSettings. ReadModel.kt and AudioSettingsEditor.kt propagate capability. This is an explained constraint.

- **settings** 01, 02a/b/c before→after and settings.log on each empty standalone profile show three enabled switches. XML checked goes false→true separately for Volume boost, Normalize volume and Mono audio, with resets between trials. Volume boost immediately offers “Undo: Set Volume boost to On” in the top bar. Normalize and Mono show “Set … to On” with bottom Undo. 03 reaches the Listening stats row, 04 the empty stats with Find something to play, 05 returns, 06 and 07 show dark and enlarged Settings.
- **audio** 01 and audio.log show P already down at Enhance speech, so no P 02. T/F 02 reach the Trim sheet with Off selected. No new value demonstrated here. 03 where present continues scrolling. 04–08 show the stats row, empty stats at 05, Settings again, dark and enlarged Settings on all three.
- **trim** 01–03 starts fresh, opens Trim silence, repeats “Shorten long pauses without changing speech speed.” and offers Off (checked), Gentle, Balanced, Aggressive and Done. Choosing Gentle shows the new value and “Set Trim silence to Gentle” with Undo. At 04 the row has **not** disappeared completely. Title y ranges are 304–305, 176–204 and 335–381, with values still visible. 05 Ctrl+Z shows Off and Redo, 06 Ctrl+Shift+Z shows Gentle and Undo.
- **reveal** 01-before-undo and 03-before-redo lack both title and help on every target. 02-undo and 04-redo return the full heading, value and description to y=346/416/480 on P, 208/262/311 on T and 331/397/457 on F. “Restored Trim silence to Off” then “… to Gentle” matches the row both times. SettingsRows.kt keys each setting and SettingsFeedback.kt identifies the inverse. This pair earns DATA-05.

### Contrast and accessibility

I used interior foreground and local backing pixels from the original PNGs with linearized sRGB relative luminance, comparing (lighter + .05)/(darker + .05). Shared colors matched across devices. Sample positions are P region origins, not claims that every antialiased edge has full contrast.

| Region | Light foreground/background and ratio | Dark foreground/background and ratio |
|---|---|---|
| sim/phone light and dark/11 Current Entry near x189, y849/559 | 2b50c8/efeffc 5.97 | b8c4ff/1a1c23 10.03 |
| Market Hours, same queue | 46464f/efeffc 8.19 | c7c5d0/121318 10.89 |
| Quiet edge title near 189,613 | 1b1b21/faf8ff 16.27 | e4e1e9/1a1c23 13.16 |
| sim/15 Position inactive track against backing, gap at thumb | 777680/f4f3fc 4.07 | 918f9a/1a1b23 5.39 |
| feedback/09 and 12-dark-tab focus stroke | 2b50c8/e5e7f9 5.55 | b8c4ff/232530 8.98 |
| 11a and 12-dark-next Find Episodes focus | 171b2c/cacde4 10.87 | dfe1f9/535669 5.61 |

feedback/01 error ba1a1a/faf8ff measures 6.13, 04 Redo b8c4ff/303038 measures 7.71. White on fallback DF 274baa and MH 874021 measures 7.86 and 7.54. No sampled misses against 4.5 for ordinary text and 3 for large text or essential non-text cues. Pale navigation fills have redundant filled versus outline glyphs. In feedback/06→07→08 focused Entries changes from 2b50c8/e5e7f9 to 002781/e1e3f2 (10.25) and back. Below status bars 51,173/43,657/62,562 pixels changed and only 6/0/0 differed after restoration. This confirms a rendered response to secure contrast 1.0 in light.

| Enabled app clickables across repeated trees | P | T | F |
|---|---:|---:|---:|
| Emulator examined | 3,244 | 4,565 | 4,879 |
| Blank after own and descendant text, description and hint | 18 | 14 | 22 |
| Of those, clipped at scroll edge | 18 | 14 | 22 |
| Demonstrably complete and unnamed | 0 | 0 | 0 |
| Sim visible clickables / blank | 1,242 / 0 | 1,710 / 0 | 1,673 / 0 |

Maximum visible blank intersections were 41/17/32 px. Examples include settings/phone/01 y2109–2127, fallback/tablet/5a y862–958 with list ending 864, fold/editing/10 y1361–1478 with list ending 1372. These fragments warrant a focus test. SwitchRow can depend on descendants. Compact ValueRow explicitly conveys state. The trees expose named transport buttons, checked switches, tab selection, named drag actions in source and the full media identity despite absent visible names. Position appears as a generic View with bounds (37,1219)–(1043,1335), (1644,537)–(2516,625), (1191,793)–(2022,900), about 44 dp tall. PlayerPresentation.kt around 527 requests 48 dp and supplies Slider stateDescription. The XML rectangle alone cannot establish the hit area or TalkBack adjustments. I leave full AX-01 unverified.

### Implementation and evidence limits

Each tests.txt reports 8 UiStabilityTest and 1 SheetFeedbackTest passes. Assertions cover reserved feedback and dialog geometry, independent named button actions, partially clipped Played/Any, first progress and following-row bounds, enlarged invalid Sleep and Add placements. The instrumented baseline is light at 1× with specific variations inside tests. checks/ reports 659 tests across 61 suites, zero failures, errors or skips. AdaptiveLayoutTest includes a retained 40 dp offset, split→443 dp→split detail, 328 dp list, controls across a horizontal hinge, book clearance, latest search winning over a slow first completion and stable sync-notice geometry. These are simulated assertions, separate from the running profiles.

SearchScreen.kt keys the draft and launched work by query/revision, defers lookup about 150 ms, handles slow results around 350 ms and uses IO. FormDraftState and the submission snapshot in PlayerPresentation.kt clear only an unchanged draft. BrowsingState.kt restores keyed list anchors and offsets, Selection.kt retains route selections. HistoryActions.kt and AppModel.kt serialize edits. These are useful defenses. They cannot establish timed typing or every interleaving. See the audio risk below. Playback progress is tied to media identity. Also exercise a track change during an active seek before relying on transient drag state across a replacement.

No performance run from another binary was used. No release footprint, physical refresh, acoustic quality, production sync, real publisher art, physical hinge, live TalkBack, timing, combined accessibility variants or full predictive Back gesture can be inferred. input/fixture.py replays one silent MP3 with different metadata. Results for playback describe UI continuity.

## Cross-screen inventory

“None” means none observed in the cited strip. **Bar** means bottom inverse snackbar with neutral light text and accent action. **History** means a named top-bar icon in the normal foreground once the snackbar yields its slot. **Inline** means neutral body text with supporting text in the secondary tone. **Sheet** means a tonal modal with foreground heading and accent choices. Blue includes its light-on-dark equivalent. Positions are within the active pane.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Setup 01–03 | First Views list | None | Centered device/server choice | None | None | None | Filled blue Start below intro | Inline sync reason below |
| Views / Library probes 20–23 | Populated rows | None | None | None | Inline no Subscriptions, Add podcasts | None | Tonal Add under guide or empty copy | Numbered tonal guide above/beside, blue Hide |
| Playlist light/11,21–23 | Blue Now Playing in row | None | None | None | Inline No History yet, Show Entries | None | Trailing play icon | Timeline inline Rewind explanation above rows |
| Episode / View light/33,36,42 and fallback/7–8 | Bar Added count to quoted Playlist | None | Sheet target then placement | Bar Undo → History | None | None | Play next/last at sheet foot | Inline progress consequence below Default |
| Player 03,05a and fallback/2b | Changed play glyph / count | Bar sync reason and blue Try again | Sleep or switch sheet | None | None | None | Centered Play, sheet choices below heading | Inline duration label |
| New Playlist feedback/01–05 | Bar Created, Moved or Restored + name | Red duplicate under Name | None | Bar Undo/Redo → History | Inline no Entries, Find Episodes | None | Filled Create below form, beside Name in short IME layout | Inline field label |
| Server Settings 50 | None | None | None | None | None | Inline update explanation above disabled values, scoped to effects | Trailing Volume boost switch | Secondary defaults text above |
| Local Volume boost 02a | Checked switch | None | None | History immediately | None | None | Trailing switch | Inline defaults |
| Normalize / Mono 02b–c | Checked switch and bar Set … to On | None | None | Bar Undo → History | None | None | Trailing switches | Inline descriptions |
| Trim 02–06, reveal | Bar Set/Restored + value | None | Sheet checked choices | Bar Undo/Redo → History | None | None | Choice rows, Done at foot | Same secondary description on page and sheet |
| Listening stats 03 and local 04 | None | None | None | None | Inline Find something to play | None | Chart and period summaries in body | About actions next to headings |

**One repeatable mismatch** across all three light Settings strips. Adjacent binary edits differ in both confirmation and immediate Undo placement. This lowers stability. FLOW-07 still passes because the switches themselves stay trailing. The snackbar→toolbar handoff in F10, layout-driven editor reflow, empty versus populated stats and protocol-dependent availability are coherent state changes.

## Side-by-side comparisons

I opened the local published Android assets under examples/screenshots/published/ alongside the corresponding captures. P uses android-phone/niagara/02-home-plum.jpg and buzzkill/01-pick-action-top.jpg. T uses android-tablet/solid-explorer/01-selection-context-menu.png, 02-view-options-panel.png and google-calendar/02-week-with-month-pane.jpg. F uses android-foldable/google-calendar/01-month-with-event-detail.jpg. The supplied Sol grades inform proportions and reference measurements. I did not infer reference dp from unknown screenshot density. Calendar is an older reference, and a current Google phone capture of the same task was unavailable. The exact current-release comparison is N/O.

| Axis | P queue and Add | T selection and panes | F flat and posture |
|---|---|---|---|
| Typography | Niagara's short names share one edge. PodList keeps a second quieter line for publisher and time. | Compact counts read like Solid Explorer, with more room for wrapped titles. | Calendar separates day labels and event title more sharply than the similar directory and detail titles here. |
| Hierarchy | BuzzKill gives each consequence a block. Default's explanation competes with adjacent targets. | Checked rows and count match Solid Explorer. The bottom band leaves content visible. | A selected stripe connects the two panes more explicitly than Calendar's unmarked source event. |
| Spacing | Queue reserves a 48 dp action beside each title. Add at 200% uses nearly the full height. | Calendar's week takes about 69% of width. A bounded 592 dp column takes 46% here, useful for prose but remote from the list. | Roughly 328 dp list and 419 dp detail versus Calendar's near 46/46 split. Tabletop pays for persistent context in list height. |
| Color | Current Entry at 5.97 exceeds the graded BuzzKill consequence at 5.20. | Tint plus checks remains clear like the reference. | Quieter than Calendar's category colors. The marker still differentiates selection. |
| Icons | Transport is as immediate as Niagara's app marks. Queue versus list takes more learning. | Count and tick cues agree with Solid Explorer. More repeated row icons. | Familiar transport survives the split. Fallback initials identify a show only. |
| Polish | Shared Add anatomy and steady rows reward repetition. Switch feedback varies. | Stable footer avoids a menu covering selection. Wide gutters weaken grouping. | Hinge clearance is deliberate. The clipped lead row after scrolling takes more effort to parse. |
| Clarity | Quoted target and preserved-progress copy are useful. Same-show art needs Entries for certain identity. | Commands stay named and preview distinguishes active from open. | Parallel list and detail aid orientation. Cover loses the simultaneous context. |
| Platform fit | Material bars, sheets and Up fit Android. | Rail, contextual selection and compact resize use the window. | Book and tabletop adapt beyond the flat Calendar comparison. |

No observed Foreign signal. I found no imported navigation, pointer or control convention that displaced Android behavior.

## Core checklist

Verdicts cover the observed tasks and checked source. Code can establish a command or guard, while service behavior, input timing and untested transitions remain open. There are 81 unique IDs. The phone verdicts below apply unchanged to T and F except the two explicit additions.

| Target | Pass | Fail | N/O | N/A | Verified / applicable | Coverage |
|---|---:|---:|---:|---:|---:|---:|
| Phone | 48 | 1 | 23 | 9 | 49/72 | 68.1% |
| Tablet | 50 | 1 | 23 | 7 | 51/74 | 68.9% |
| Foldable | 50 | 1 | 23 | 7 | 51/74 | 68.9% |

**Pass on all three**

| IDs | Basis |
|---|---|
| FLOW-01 FLOW-02 FLOW-04 FLOW-06 FLOW-07 | F1/F5/F10 fixed anchors, IME and errors clear, meaningful empty History and same Add placements. No measured involuntary move over tolerance. |
| KEY-04 KEY-08 | F10 forward/reverse indicators, restored focus, shortcuts sheet. |
| DLG-01 DLG-02 DLG-03 DLG-07 DLG-09 | Reversible creation avoids modal confirmation. IncomingContent.kt asks “Show download progress?” with Continue and Not now. Single anchored menus and dismissible Sleep/Trim sheets. |
| CTRL-03 CTRL-04 CTRL-06 CTRL-07 CTRL-08 | Persistent Name and Search labels, bounded fields, duplicate detail, discoverable row commands and scoped searches. SettingsScreen.kt handles unknown then measured OPML work with progress and Stop. |
| LIST-01 LIST-02 LIST-05 LIST-06 | Labeled feeds, stats table alternative in ListeningStatsScreen.kt, per-feed expanded state in PodcastPageScreen.kt and browsing context, chosen tabs and options. |
| DATA-01 DATA-04 DATA-05 | F9, F10, Trim reveal and reversible edit history with Ctrl+Z/Shift+Z. |
| DRAG-01 DRAG-03 | EntryDragging.kt handle and move actions, reversible move in AppModel.kt, OPML picker and preview before confirmation. |
| APPEAR-04 APPEAR-09 APPEAR-10 | Measured contrasts above, Material symbols and distinct control surfaces across the sampled states. |
| TYPE-02 TYPE-03 TYPE-05 TYPE-07 TYPE-08 | System weights, reflow at 200%, readable multiline help, short initials, typographic quotes, apostrophes and minus. |
| COPY-01 COPY-02 COPY-03 COPY-04 | Play next/last, scoped duplicate explanation, Try again with local-data consequence, Find Episodes and consistent domain nouns. |
| AX-02 AX-05 | Selection ticks, current text, error copy and visible transport, time and pause state. |
| START-02 START-03 START-04 START-05 START-06 | Hide and Settings → Getting started via ScreenActions.kt, contextual help, standalone path, download-specific notification reason and deferral. |
| EDIT-02 WIN-03 SET-01 | Native field editing plus scoped select-all and Delete, measured adaptive changes, one Settings destination with local podcast overrides. |

**Fail on all three, minor — DRAG-05.** A rejected OPML payload has no app feedback on specific code paths. See finding 2. No confirmed major or blocker.

**N/O on all three** — FLOW-03 KEY-01 KEY-06 KEY-07 DLG-04 CTRL-05 LIST-04 LIST-07 DATA-06 DRAG-06 PTR-03 PTR-04 APPEAR-03 APPEAR-05 APPEAR-11 TYPE-06 AX-01 AX-04 START-01 EDIT-05 RESP-01 RESP-02 FOOT-02.

**N/A on all three** — DLG-05 CTRL-02 LIST-03 COPY-05 START-07 TOOL-06 SIDE-03. No surprise destructive default, checkbox tree, sortable column headers in the assessed lists, generated prose, account creation, user-hideable toolbar or manually hidden navigation pane. The onboarding hint is assessed under skippable help above. No dependent exclusions.

**Phone only N/A** — FLOW-05 SIDE-04. No peer directory/detail pair on the tested phone. **Tablet and Fold pass** FLOW-05 SIDE-04. The paired titles align in light/11. The parent stays marked through opened detail, while the root “Now in” preview avoids claiming an opened selection.

## Android platform signals

S denotes screenshots, R recorded emulator input, state and logs on the named profiles, B frozen implementation evidence. Each shared verdict applies to every named target. Where a signal spans more than the run, I state the limit. Optional Expressive styling is neutral.

| Signal | P | T | F | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S setup/03, light/11,31. Three peer destinations, Up inside, separate Settings action. Bar becomes a rail when space permits. |
| L2 Visual language | Adapted | Adapted | Adapted | S sim/11,15,33. Material surfaces and icon rhythm, custom current marker and artwork-led transport. |
| L3 Density and frame | Adapted | Adapted | Adapted | S/R F1 targets, 200% Add, F5 IME and F6 short editor. Clear system edges in tested windows. Slider hit extent unresolved. |
| B1 System navigation | Native | Native | Native | R/B Back closes selection, IME, then detail. P two-Back proof. AdaptiveFrame BackHandler and player PredictiveBackHandler. Gesture animation N/O. |
| B2 Preferences and access | Adapted | Adapted | Adapted | S/R/B scale, system default, dark and rendered contrast changes, named buttons and checked state. English only, live assistive output N/O. |
| B3 System surfaces and lifecycle | Native | Native | Native | R/B F9 real PID changes. Sharing.kt uses ACTION_SEND and createChooser, AndroidDownloads channel and IncomingContent.kt contextual permission. No live chooser or grant flow. |
| L4 Uses window | — | Native | Native | S/R rail and directory with bounded detail and sheets. T narrows to one pane. F changes pane priorities at book and cover widths. |
| B4 Input parity | — | Adapted | Adapted | R F7, F10, 11-hover/right and fallback shortcuts. Keyboard attachment, pointer shapes and tooltip timing unverified. |
| B5 Windowing and transfer | — | Adapted | Adapted | R/B T freeform retains task. F real width changes and simulated compact→expanded detail, no independent F desktop run. OPML drop handling has a rejection gap. |
| B6 Connected displays | — | N/O | N/O | No external display move. Folding does not establish this. |
| L5 Fold-aware layout | — | — | Adapted | S/R art and transport on opposite sides of measured book and tabletop boundaries. |
| B7 Fold continuity | — | — | Adapted | R playback advances, Deep Field and Weekend retained. Exact arbitrary scroll restoration across every posture unverified. |
| B8 Cover and inner | — | — | Native | R real cover bar, dark, 200%, retained Search query and opened two-pane Default. |

## Scores

Each score is out of 10. All numeric category grades fall in Strong. The narrower variations below reflect task-specific strengths and the remaining friction. Settled light and dark share grades where equivalent. Increased contrast is a focused F10 sample only. Platform fit weights Behaves twice. No blocker (4.9) or major (6.9) ceiling applies. The minor drag failure weighs on Interaction. The isolated adjacent switch mismatch lowers light stability, with no corresponding tested switch comparison in dark or enlarged type. It changes the route to immediate Undo without moving the edited control. The worst stability band on every target caps polish at 8.9.

### Phone

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.5 | Distinct queue title, publisher and time, legible expanded help. Long placement prose gets dense at 200%. | craft |
| Hierarchy | 8.3 | Play holds the leading action role, with a quieter overflow. Existing-entry advice competes with destination choices. | hierarchy |
| Spacing & density | 8.2 | Three shortcuts and 48 dp row controls coexist. Little spare height in enlarged Add. | content-first |
| Color & contrast | 8.7 | Clear blue status in both themes, measured high-contrast response. Pale fills depend on glyphs. | color-restraint |
| Iconography | 8.1 | Transport and skip direction read quickly. Queue and reorder actions need the surrounding context. | discoverable-commands |
| Consistency & polish | 8.2 | Stability light 8.2, dark 8.6, 200% 8.4, contrast sample 8.6. Steady row and error anchors, uneven switch acknowledgments. | stability |
| Clarity | 7.8 | Concrete placement verbs and local recovery. Same-show mini art gives little Episode identity away from the list. | plain-language |
| Platform fit | 8.6 | Looks 8.6, Behaves 8.6. Back, IME, landscape and process return fit the task. Slider access still needs proof. | conventions |
| Interaction & feedback | 8.3 | Focus and reversible creation are especially good. History placement varies and a rejected drop can be silent. | forgiveness |
| **Overall** | **8.3** | Fast to resume or queue and feels at home on Android. Recognition in the persistent mini player is the main limit. Lowest 7.8 permits 9.8. | character |

### Tablet

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.5 | Comfortable bounded help and readable selection counts. Similar weight across pane headings gives little priority to detail. | craft |
| Hierarchy | 8.2 | Active preview, opened highlight and count distinguish states. Separated directory and form compete for attention. | hierarchy |
| Spacing & density | 7.8 | Bounded forms and a three-region player use width selectively. Large inner gutter separates related lists and field starts. | content-first |
| Color & contrast | 8.7 | Checks, status text and measured focus outlines carry state. Adjacent pale surfaces rely on spacing. | accessibility |
| Iconography | 8.3 | Rail labels reinforce selected glyphs and transport. Repeated row actions add visual weight. | simplicity-not-minimalism |
| Consistency & polish | 8.3 | Stability light 8.3, dark 8.7, 200% 8.5, contrast sample 8.7. Pane alignment and unchanged toolbar focus offset the switch mismatch. | stability |
| Clarity | 8.3 | Persistent selection and nearby preview help recovery. In wide Settings the directory feels detached. | feedback |
| Platform fit | 8.7 | Looks 8.5, Behaves 8.8. Freeform retention, rail and context menus are convincing. Transfer feedback is incomplete. | adaptability |
| Interaction & feedback | 8.5 | Multiple input paths, stable Undo focus and visible restoration. Tooltip and drop recovery warrant attention. | keyboard-efficiency |
| **Overall** | **8.4** | Strong across browsing, editing and compact use. Wide-pane spacing limits cohesion most. Lowest 7.8 permits 9.8. | content-first |

### Foldable

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.3 | Clear cover at 200% and readable flat list. More wrapping in the inner detail and shallow tabletop viewport. | accessibility |
| Hierarchy | 8.5 | Book separates art and transport, selected directory connects to detail. Tabletop gives much space to the inactive list. | hierarchy |
| Spacing & density | 7.9 | Good flat split and hinge clearance. Only 261 dp for tabletop Episode scrolling. | adaptability |
| Color & contrast | 8.6 | Status, outline and selected cues survive dark cover and light inner display. Fallback patterns do more work than fills. | color-restraint |
| Iconography | 8.2 | Transport retains meaning through rotation. Compact art and list glyphs carry several distinctions. | conventions |
| Consistency & polish | 8.2 | Stability light 8.2, dark 8.5, 200% 8.4, contrast sample 8.6. Reflows preserve controls and drafts. Same binary feedback split. | stability |
| Clarity | 8.1 | Book context and named choices help. A partial first Episode below the pinned tabletop title slows recognition. | hierarchy |
| Platform fit | 8.8 | Looks 8.8, Behaves 8.8. Genuine posture-specific splits, live progress and cover adaptation. Desktop transfer remains less complete. | adaptability |
| Interaction & feedback | 8.4 | Uninterrupted task and draft, scrollable lower pane and no stray IME after switching. Silent drop path remains. | user-control |
| **Overall** | **8.4** | Works as both a compact listener and an open organizer. Tabletop list capacity is the principal constraint. Lowest 7.9 permits 9.9. | content-first |

## Ranked findings and next step

No confirmed blocker, major failure or failed core flow. The first two items are defects of different evidence strength. The remaining items are risks or design opportunities, with no implied extra checklist failures.

1. **Minor, observed on P/T/F — unify immediate audio feedback.** settings/02a–c after shows one toolbar-only acknowledgment and two bottom confirmations for three adjacent on/off edits. The difference follows change type in AppModel.kt:258. SetPlaybackSettings suppresses notification, SetAudioSettings does not. Apply one feedback rule to these three binary edits. I would show a single named snackbar for each, then let the reserved history slot take over. Preserve focus and row position. The side-by-side test should show exactly one Undo at the same stage and location for all three, then the specific inverse at the top. This addresses feedback and stability without changing sheet-based choices.
2. **Minor, code-confirmed on P/T/F — DRAG-05.** SettingsScreen.kt:55–66,144–150 highlights a target for text, XML, OPML or octet-stream drags, then silently returns false for multiple items or an item without a content URI. A plain text drag can therefore receive a positive cue with no app explanation on release. EntryDragging.kt has explicit stale-move feedback. Reuse the import error surface to say “Drop one OPML file” on these two paths and narrow the accepted types where feasible. Keep the picker alternative. Actual OS rejection animation N/O.
3. **Potential data risk, P/T/F, FLOW-03 unverified.** settings/02b–c resets between trials. AudioSettingsEditor.kt:26–39,55–71 copies a rendered AudioChoices snapshot for each edit. AppModel.kt:225 serializes writes, while domain StateRules.kt:212 and AudioSettings.updated replace the whole choice set. If two different switches are tapped before refresh, the second copy could undo the first. No loss observed. Test two edits with delayed publication, then undo twice. If reproduced, apply each field change to the latest choices inside the serialized edit.
4. **Accessibility checks, P/T/F, AX-01 and AX-04 open.** Test traversal across the 54 clipped fragments and adjustment at both edges of the roughly 44 dp Position nodes above. Verify the spoken range and a 48 dp effective hit area. If a fragment receives silent focus, give the merged row its own persistent name and state. Avoid double announcements. No complete unnamed action was established.

### Highest-impact design opportunity by target

- **Phone — make same-show changes legible at a glance.** Compare fallback/phone/2-mini,9-player,12-switched and the queue in 10. The two Market Hours Episodes share MH. The expanded date and Entries help, while the mini relies heavily on artwork and progress. Keep the 72 dp bar and artwork-only identity. Try a compact current ordinal/total beside the queue glyph, borrowing the explicit count used by Solid Explorer. Compare 2/5 with 1/3 away from Playlists. Success means a visible change without shrinking the 48 dp actions or replacing the full spoken identity. It still cannot uniquely identify every Episode.
- **Tablet — bring related panes closer.** tablet/light/11 puts the directory action edge at x=976 and the detail title at 1316, a 170 dp gap. Centering a constrained column helps reading but weakens the connection to the selection. Try leading alignment with a 32 dp inset from the pane boundary for list/detail pages, retaining the text-width limit. Compare against the shared seam in Calendar. The eye should cross less empty space from Default to Entries, with equal title baselines and unchanged freeform behavior.
- **Foldable — recover tabletop reading room.** fold/probes/05a→05b shows a 261 dp scroll area below a pinned title and count. Try merging the count into the title line only when it fits, reclaiming about 16 dp. Keep the full count in semantics and restore separate lines at large type. Compare the same scroll offset before and after. More of the next Episode should remain readable without moving transport or putting any text across y=1038.

These proposals retain the owner's character choices. The main anti-pattern to guard against is toast-and-vanish. The verified persistent history handoff is worth keeping in every variant.
