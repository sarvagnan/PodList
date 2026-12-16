| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things | 9.0 | 9.2 | 9.1 | 8.1 | 8.4 | 8.7 | 8.6 |
| BBEdit | 7.6 | 7.2 | 8.3 | 6.6 | 6.2 | 7.2 | 7.5 |

I opened and scored both calibration PNGs before opening PodList. Things 02-project-headings uses a remarkably steady roughly 56 px task rhythm. Blue headings divide projects without competing with the writing. Auxiliary document marks and the trial text are much fainter. BBEdit 30-settings-menus-and-shortcuts fits many bindings into roughly 40 px rows. Aligned shortcuts and striping do more for scanning than the mixed icon styles, clipped names and pale “click to set” affordances. These are visual judgments only. No prior PodList scores were exposed to me. I ignored startup memory and used only the requested reference examples and guidelines for calibration.

# PodList Android · independent full audit · round 29

## Frame

- **Task** Find an Episode in Views or Library, put it in the intended Playlist and control or recover playback without losing one's place.
- **Targets** P = Pixel 7 phone, T = Pixel Tablet, F = Pixel 9 Pro Fold including cover. I judge the window at each step.
- **Era** Current debug 0.1.0 based on f98800b0, compile 37.2, target 37, minimum API 34, Compose BOM 2026.09.00, Material 3 1.4.0. Android 16 API 36 Google APIs x86_64 SwiftShader emulators, English, system light/dark 100%, light 200%, light contrast change. APKsim Android 17 API 37 flat light/dark 100% via app settings. No motion-off or other locale run.
- **Posture** Sovereign while building the queue, transient controls over background listening. Optimize for quick reacquisition and frequent, safe commands.
- **Audience** Inferred perpetual intermediate listeners, with newcomers choosing local or server setup and keyboard users managing a collection.
- **Nearest exemplar** Things for calm hierarchy, Solid Explorer for Android batch work, Calendar for paired panes, YouTube for tabletop playback. BBEdit sets the command-discovery standard.
- **Character** Owner-fixed Views / Playlists / Library, View terminology, PodList blue, artwork-led players without visible podcast or Episode names. Preserve the queue's left-edge current marker too. Baseline is the frozen set, including its identity tradeoff.

## Flows and measurements

I used UI_Guidelines at 05ce726 and the frozen Android design, app and test sources. Paths below start at `podlist-grading/android-29/`. Kotlin references mean `frozen/apps/android/app/src/main/kotlin/app/podlist/` unless qualified. I verified all seven manifest digests, their entries, the source manifest and `input/app.apk` (259ea12a257cfd1e680b04cd8e39058b3ee5f74002d87c51b49cf1cffa2251b6). The single silent MP3 can replace a feed duration of 45:12 with 37:20. No inference about audio, production feeds, network reliability or sync.

**Image ledger.** I opened all 729 indexed PNGs as reduced contact sheets, with additional native-pixel crops and pixel sampling for details. No flow was judged from trees alone. Bounds, focus, class and semantic state come from trees. The following inclusive zero-based data-row IDs in `inventory.tsv` identify the exact PNG and tree pairs inspected, including frames between the named steps. Add two for file line number. P 237, T 239, F 253. The unresponsive System UI dialog and first phone test attempt are excluded. The indexed run follows dismissal and a fresh launch.

| Strip | P | T | F |
|---|---|---|---|
| sim/{target}/dark, light, setup | 0–27, 28–55, 56–58 | 234–261, 262–289, 290–292 | 470–497, 498–525, 526–528 |
| {target}/behaviour | 59–69 | 293–305 | 529–545 |
| dark | 70–98 | 306–332 | 546–572 |
| editing | 99–118 | 333–352 | 573–592 |
| feedback | 119–140 | 353–374 | 593–614 |
| large | 141–167 | 375–401 | 615–641 |
| lifecycle | 168–171 | 402–405 | 642–645 |
| light, player | 172–203, 204–212 | 406–437, 438–446 | 646–677, 678–686 |
| probes | 213–230 | 447–466 | 687–716 |
| setup | 231–233 | 467–469 | 717–719 |
| supplement/{target} | 723–725 | 726–728 | 720–722 |

**Pair check.** 177 visual, 552 emulator including 36 reference frames. I matched each named rectangle to both trees and recomputed the largest absolute edge delta in `comparison.tsv`. All 31 per target matched. Maxima P 0.381, T 0, F 0.410 dp. Pair map below uses unique filename prefixes in the respective folders.

| APKsim | Corresponding emulator |
|---|---|
| setup/03-first | setup/03-first |
| light/11-queue, 15-expanded, 16-sleep, 32-episode, 41-view, 50-settings | light/11, player/02, player/03, light/32, light/41, light/50 |
| dark/12-actions, 15-expanded, 36-add, 41-view, 50-settings | dark/12, 02, 26, 31, 33 respectively |

Across the 12 comparisons on each target, I saw the same tasks, layout and actions. Differences included in-app Appearance feedback and Undo, focus shading, selected background destination behind the player, clocks and media position. No material layout conflict or fallback. I used sim for settled app content at base type and emulator sequences alone for platform behavior, edges and transitions. Ignored the synthetic system bars. No duplicate scoring.

**Method.** Supplied runs in `input/{tour,connect,extras,matrix,probes,lifecycle,feedback}.py` and `toolbar.py`, read against each run-info.txt, tests.txt, connect, light, matrix, extra, probes, lifecycle and feedback logs, plus the supplement. Tables here give the measurements from matching XML/JSON and screenshot strips. Coordinates are screen px, rectangles [left,top,right,bottom]. Divide by 2.625 / 2 / 2.4375 respectively. Tolerance 2 dp, or 5.25 / 4 / 4.875 px. I separated intentional navigation, reflow and requested focus movement from later changes. Zero timed runs. The captures cannot resolve a 500 ms attribution boundary, intervening flashes, first response, key latency or hitches.

| Flow and strip, all targets unless qualified | Result and measured evidence |
|---|---|
| Setup 01–03, probes/20,20a,20b,21–24 | Start on this device and Connect to a server are distinct. Address field focuses with HTTPS example and inactive Check and connect. Connected Views has three starters and MH transport. Fresh local Views really has Getting started, three numbered steps and Hide. P 200% continues the third explanation below the viewport, with Hide visible. T/F guide occupies detail. Hide uncovers P New this week at y345 vs 1337 before, T/F keep it at y207/330 and reveal From New this week. Empty Library offers Add podcasts. First Back there dismisses IME, leaving the field. Local Default and Trash are empty. |
| F1 light/10–12b, 13–23, dark and large/10–15 | Default has four Entries. Play from here moves current from second MH to first DF, shows Now Playing and Pause, then paused Current Entry. First button stays at [786,558,912,684] / [2164,369,2260,465] / [1803,527,1920,644] through 11→12→12b. Mini centers also fixed. Dark and large 14→15 change Pause to Play with zero shift. Respective mini origins are (477,1967)/(1312,1414)/(1077,1926) dark and (477,1967)/(1342,1414)/(1114,1926) large. Inserting status moves the first title down 54/41/50 px and the next row button 87/50/80 px on that explicit switch. No further shift on pause. Entry menu includes move and remove. At 200% the first Entry’s Move up is unavailable as expected. Dark and large 10 can already be on Default, explaining the absent 11. Expanded still follows pause. |
| F2 light/30–38, dark and large/20–28 | Library → Deep Field → The quiet edge of the solar system → anchored Download / Share Episode → return → Add to a Playlist. Title, checked active Default, Commute, Workshop, New Playlist and Play next/last. Dismissal preserves podcast. At 200% Play last ends at y2295/1504/2035 clear of gesture area. P dark 21 already has Search Episodes focused without IME. Deliberate tap 21a shows keyboard from y1517, 21b dismisses it, same field [42,652,1038,823] all three. No unsolicited keyboard demonstrated. |
| F3 light/40–44, 50–51 | Under 30 minutes shows six, shortest first. Add names Inflation, explained with sandwiches. Back unwinds to Views. Settings shows label/value pairs and returns. Sim light and dark 41→42 show the sheet. Emulator matrix 31→32 goes straight back by script in dark and large. No enlarged F3 sheet result. |
| F4 player/01–07, dark and large/01–07 | Paused → expand → Sleep → return → Entries → 05a Switch Playlist shows Commute 3 and Workshop 2 → 05b dismissed still Default → player → mini. No actual switch or timer firing claimed. T substitutes list for art with Play [1848,713,2072,889] unchanged at 02/04/05/05b/06. P/F flat use a nested queue and compact transport. Presets wrap on P at 200%. |
| Editing/06–07, F5 editing/10–15 | New View pairs Name and conditions with 15 matches and trailing Create View. Library search 15 → quiet → one DF result → detail → same query and result → Views. Input origins (42,346)/(1236,208)/(1093,331) fixed through 10–12 and 14. Insertion does not take focus. |
| F6 editing/22–26 | Weekend survives P rotation, T portrait or F close, return and reopening. Name goes to (601,85)/(320,208)/(39,347) then back to its original bounds. Short P puts Discard at x1240 and Create at x1576, y143–269 beside input ending x1179. Each extra.log still has PID 6133/5045/5035 after kill request. This establishes background continuity only. |
| F7 probes/01–05 | Long press shows 1 selected, Ctrl+A gives 5 with checks, fill, count and action bar, Back exits. First title shifts 32 dp for checkbox then returns, y972/684/911 unchanged. T/F rail stays. P and T ordinary scroll moves first title up 55/63 px. |
| F8 probes/07–10 | Entries → History with “No History yet” and Show Entries → Listening Timeline with dated rows and Rewind preview explanation → Entries. P tab strip y411–537 stays in place. Rewind itself unexecuted. |
| F9 lifecycle/01–03 | New Playlist → Outdoors → Home, kill and reopen. lifecycle.log lines 5–8 give P 12594 → none → 12836, T 12673 → none → 12934, F 14619 → none → 14826. Same draft and focused EditText after confirmed process replacement. |

### F10 · validation, feedback and keyboard

The same input order and focused labels were verified separately on P/T/F. In feedback/00–02 the focused Name goes Outdoors → Default → Outdoors. “There’s already a Playlist called “Default”.” sits under the field, Create disables then re-enables. All four edges of both field and button vary **0 px**. The error stays clear of the keyboard.

| Target | Name | Create Playlist | Error top | New Playlist 04→04b→04c | Entries 03 and 05–08 |
|---|---|---|---:|---|---|
| P | [42,346,1038,587] | [679,1370,1038,1496] | 539 | (817,157) | (42,644) |
| T | [1236,208,2356,390] | [2080,752,2356,848] | 354 | (784,64) | (1236,434) |
| F | [1093,331,2037,554] | [1699,1235,2037,1352] | 510 | (751,155) | (1093,605) |

- 03 Enter focuses selected Entries of empty Outdoors with Find Episodes and Created Playlist “Outdoors” plus Undo. 04 Ctrl+Z removes Outdoors, Trash count becomes one, focus moves to New Playlist. “Undone: Created Playlist “Outdoors”” offers Redo. T/F 04b still have this snackbar. P 04b XML still has it, PNG already shows just the toolbar arrow. All 04c show toolbar Redo for that creation. No simultaneous contradictory command demonstrated. SubscriptionRefreshStatus.kt 68–105 suppresses the matching action while the snackbar owns it and reserves 48 dp.
- 05 Ctrl+Shift+Z restores Outdoors and Entries focus, “Restored Playlist “Outdoors”” offers Undo. 06–08 keep that focus, with Undo in the toolbar. 09 Tab → History, 10 Tab → Listening Timeline, 11 Shift+Tab → History, 11a two forward steps → Find Episodes. 12-dark-tab → Listening Timeline, 12-dark-next → Find Episodes. 13-large-tab → History, 13-large-next → Listening Timeline, rendered Timeline. The outline moves independently of the selected Entries underline. No inference of a large-type step beyond the tabs.
- 14 Undo again focuses New Playlist and offers snackbar Redo. No 15 tap was reached. 16–17 show Settings and Keyboard shortcuts with Ctrl+A, Ctrl+Z, Ctrl+Shift+Z and Done. 18 in supplement shows toolbar Redo at (691,157)/(2284,64)/(1949,155). P is in the directory, T/F still show Settings alongside it. 19 really restores Outdoors with snackbar Undo. 20 settles with toolbar Undo. This checks delayed recovery as well as keyboard recovery.


### Window and input evidence

| Target | Emulator strip and result |
|---|---|
| P | 1080×2400 ≈411×914 dp. Status inset to y136. Mini Play y1967–2093, bar y2127–2337 leaves 63 px clear. behaviour/02–04 rotation 0→1→0 through 2400×1080, 0:26→0:33→0:41 with DF and Pause. Landscape uses rail and a single browsing pane. 06–08 returns to Deep Field. 09–10 focus Back then Subscription settings. |
| T | 2560×1600 =1280×800 dp, rail 80 dp, directory x160–984, centered 592 dp detail content x1204–2388. F1 toolbar title tops y84 on both sides. behaviour/02–04 rotation 0→1→0 via 1600×2560, 800 dp medium rail and single pane, 0:27→0:34→0:41. 06–08 keeps Deep Field. probes/11-window-request actually shows a freeform task [892,102,1668,1482], 388×690 dp, with Default and four Entries. Back [900,118,996,214], Play [1232,1200,1328,1296], destinations y1322–1482. No visible caption collision. 12-full restores paired panes. Freeform proves resizing, not every desktop caption or split configuration. |
| F | Inner 2076×2152 ≈852×883 dp. Rail x0–195, directory x195–995, detail x1054–2076. F1 titles both y180 in sim. Large type rail x0–268, directory x268–970, detail x1029–2076, trading 40 dp of directory width for reading room. Cover 1080×2424 ≈443×994 dp uses one column and bottom navigation. |
| F motion | behaviour/02,03-0-book,03-1-tabletop,03-2-closed,03-3-flat keep DF, Pause and 0:28→0:42→1:09→1:22→1:43. Flat and book rotation 0, tabletop after rotation retry at 1, 2152×2076, closed and restored 0. Flat art x234–1097 ends at 999 in book, seek starts x1093 across nominal x1038. Tabletop art y360–999, seek y1237–1344, Pause y1442–1598 around y1038. Closed uses 780 px art. 06–07-3 keeps Deep Field through those postures. Continuing elapsed values cannot prove glitch-free output. |
| F content | probes/01b and 01c exercise half-open and reset. 05a→05b tabletop columns align x452–1895, rail above hinge, compact Deep Field bar with search below. Counting galaxies by hand y1522→1361. First title leaves view, its Play remains at y1159–1276 with the glyph below the bar. Third Play goes from 111 to 117 px visible, fourth has 84 px before the fixed player at y1822. These are cropped scroll boundaries. The topmost action loses visible title context. |
| F cover | probes/11,11a,11b,12 carry Default through closed light, closed dark, closed large and flat. Entries label y435–494 dark and y726–829 large. 13–16 Search opens with quiet restored. Appending quiet produces quietquiet, zero matches and Clear search, a valid result. No clean single-query cover test. |
| T/F pointers | behaviour/09,10 focus Views then Playlists. 11-hover shades first Play now, T [2260,697,2356,793], F [1920,927,2037,1044]. 11-right opens Play now, Add to a Playlist and Select Episode. No tooltip dwell, pointer shape or actual command invocation established. |

### Accessibility and rendering

I scanned the app nodes in all indexed trees including sheets and Settings. Counts are node occurrences across frames. For enabled clickable nodes I checked own description, text and exposed descendants, with class, checkable, checked, selected and focus flags where available. APKsim counts use shown virtual nodes. I separated inert role children from independently actionable nodes. XML is a lossy projection of Compose semantics.

| Target | Clickables XML / JSON | Empty names XML / JSON | Cropped or sub-48 dp rectangles XML / JSON | Confirmed whole unnamed actions |
|---|---:|---:|---:|---:|
| P | 2372 / 1155 | 1 / 0 | 33 / 16 | 0 |
| T | 3320 / 1502 | 1 / 0 | 67 / 33 | 0 |
| F | 3588 / 1494 | 4 / 0 | 18 / 0 | 0 |

The blank rows are P editing/06 y1256–1285 before the footer, T large/33 y1378–1392, F large/21,25,27 y1880–1899, and F editing/10 y1361–1478 with just 11 px before the y1372 viewport edge. No demonstrated full undersized clickable away from a viewport edge. One separate uncertainty is the Position SeekBar. XML heights 116/88/107 px ≈44 dp versus PlayerPresentation.kt 443–460 specifying 48 dp minimum, time state and 6 dp track. The semantic rectangle cannot resolve hit slop. Verify the outer 2 dp by input before calling this a miss.

Examples checked include F2 Default checked, player/02 Position SeekBar, Speed 1.0×, Sleep Off and Entries 3 next Buttons, mini Now Playing Button and expanded image naming both DF and the Episode, F7 checked rows with checkbox role, F8 selected tab, Settings Volume boost checkable/off (Role.Switch in EditorComponents.kt), and disabled Create with retained Name. The 200% Timeline label keeps its full spoken name. The repeated Play now and Add to a Playlist labels convey commands but require row context. Live speech order, announcements, range actions and switch navigation remain N/O.

**Contrast.** I sampled flat interior RGB pixels of rendered strokes and adjacent surfaces, excluding antialias fringes, using linear sRGB relative luminance plus 0.05 for each side. Floor 4.5 for ordinary text, 3 for large type and necessary graphics. The ratios below cover all three targets unless qualified.

| Rendered detail | Light | Dark or alternate |
|---|---|---|
| sim 41-view Market Hours metadata, IDs 50/284/520 and 22/256/492 | #46464f on #faf8ff 8.86 | #c7c5d0 on #121318 10.89 |
| sim 32-episode Play now, text and play motif | #fff on #2b50c8 6.81 | #002781 on #b8c4ff 7.70 |
| sim 15-expanded seek track and thumb on #f4f3fc or #1a1b23 | #777680 4.07, blue 6.18 | #918f9a 5.39, lavender 10.11 |
| sim 16-sleep 15 min | Label 8.48, outline 1.55 | Label 10.06, outline 1.84 |
| feedback/01 duplicate, /04 Redo | #ba1a1a on #faf8ff 6.13 | Snackbar #b8c4ff on #303038 7.71 |
| feedback/06→07→08 Entries | #2b50c8 on #e5e7f9 5.55 | #002781 on #e1e3f2 10.25 then 5.55. Cropped image bytes y137 to height−100 identical at 06 and 08 per target. |
| feedback/09,12-dark-tab,13-large-tab focus line against inner fill | 5.55 normal and enlarged | 8.98 dark. P Find Episodes inner ink 10.87 light, 5.61 dark. |
| large/03 15 min, cover 11a/11b Entries | Preset 8.48, F enlarged cover 6.46 | F dark cover 10.93 |

Zero measured failures for required marks in these samples. The four Sleep contours fall below 3 in both themes. I treat them as supplementary because each separated, individually legible text button identifies the action. The weak grouping cue still costs clarity. Disabled controls, dividers, scrims and redundant selection washes are excluded. No claim for every possible cover image or press state. MainActivity.kt 221–236 listens to UiModeManager and interpolates primary, variant and outline roles. That matches the observed light contrast change.

**Reading measure.** Three first full help lines at probes/20 count 47/46/51 characters P and F, 67/73/82 T, including spaces. Guide text uses 14/21 sp, titles 17/24, annotations 12/18, reading body 16/24. Settings retains label/value order. Large text moves actions below titles, wraps presets and shortens Timeline visually. The 15/30 numerals scale as part of the skip glyph, with full button names. Enlarged numerals and initials alone cannot carry identity.

### What the implementation and tests establish

- Each tests.txt ends with five UiStabilityTest checks and one SheetFeedbackTest passing in the graded run. I inspected assertions. They check independent controls and ≥48 dp bounds at both font scales, platform names and roles including buffering/retry, equality of Entry action bounds through current/pause/first progress, and light sheet feedback above Done with background feedback deferred. This last test covers the light sheet only.
- `checks/TEST-app.podlist.AdaptiveLayoutTest.xml` reports 55 passed. Its frozen tests check actual focus-ring pixels and bounds, unchanged commit position during correction, tab selection versus focus, input with a simulated IME, selected detail across live resize, and off-center hinge at 382 dp with list ending ≤376 and detail starting ≥388. Separate assertions split tabletop artwork or queue from controls, bound tablet controls to 304–560 dp and scroll to the last action without displacing art. These controlled component tests supplement the device sequences. They cannot establish physical hinge behavior or frame pacing.
- SearchScreen.kt 39–86 updates input locally, debounces evaluation 150 ms, keys LaunchedEffect by query, revision and submission, evaluates on IO and uses clearIfUnchanged for saved drafts. AddPodcastsScreen.kt 58–97 cancels and checks a search version. These protect newer text. Previous matches can remain actionable until replacement because rows are retained while the new query evaluates. A fast tap against an old result is a risk, unseen in the quiet stills. No measured typing delay follows from a query debounce.
- PlayerPresentation.kt 67–81, 278–281 and 433–460 narrow frequent progress reads. EntryDragging.kt uses stable Episode keys and a derived playing ID. ReadModel.kt builds lazy indices and the player loads Entries on IO. EntryDragging still builds an index on a new list, and PlayerEntries retains its previous data field across an asynchronous revision. Test a large reorder or rapid Playlist change before inferring smoothness or stale display. BrowsingState.kt 22–60 records keyed scroll anchors and tabs. MainActivity.kt 45–57 restores draft checkpoints across processes. These paths do not prove recovery for every server or race.

## Cross-screen inventory

“None” means absent in the reviewed state. Ink means on-surface text, blue includes dark-theme lavender, tonal means secondary container. **S** is an inverse snackbar near the bottom above chrome, light ink on dark in the light tour. **U** is its trailing inverse-primary Undo or Redo followed by a named top toolbar arrow after timeout. **C** is a trailing filled blue commit above keyboard or lower inset. The landscape P editor keeps it trailing beside the field.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / Server | Populated Views replaces form | None | None | None | None | None | Blue Start on this device, outlined Connect below, then trailing Check and connect | Ink local/server note, HTTPS example below field |
| Views / guide | Hide reveals starters or preview | None | None | None | Wide preview inline No Episodes match, Latest Episodes below | None | Blue Add podcasts under steps, Hide top right | Numbered tonal guide above list or beside it |
| Library / Add podcasts | None | None | None | None | Inline No Subscriptions yet and tonal Add podcasts | None | Search icon at field end | Name and feed example under input |
| Podcast / Episode | Green subscribed check, in-progress text and line | None | None | None | None | None | Row Play at end, filled Play now above labeled actions on detail | Show podcast details, Show notes below |
| View / Add sheet | None | None | Choice of Playlist via checked rows | None | None | None | Trailing tonal Play next / Play last | Episode under heading, active value in list |
| Playlist / tabs | Leading stripe and Now Playing | None | None | U after edit | Inline No Entries, Find Episodes or No History yet, Show Entries | None | Trailing Play, contextual bottom bar on selection | Rewind explanation above timeline |
| Player / Sleep | Pause and time line | None | None | None | None | None | Center blue Play, immediate outlined presets, C Start timer | Duration (minutes) field, End of Episode |
| New View / Playlist | S Created Playlist “…” | Red duplicate below Name | None | U | None | None | C Create View / Playlist | Conditions hint, live count near Create View |
| Search | Count above matches | None | None | None | F cover inline No Episodes match, Clear search | None | Field clear icon and Save as a View | Search the Library label |
| Directory after reversal | S Undone or Restored with name | None | None | U | Default 0 Entries, Trash count | None | New Playlist top right | Focus tooltip below plus |
| Settings / help | S Updated Appearance in sim | None | None | U when available | None | None | Values inline, Done in shortcut sheet | Section notes and key pairs |

**Mismatches.** No repeated success, error, Undo or commit pattern changes arbitrarily across the captured sibling forms. One wording seam is “Undone: Created Playlist …” versus the direct “Restored Playlist …” (04→05). The former describes history, leaving the reader to infer where the Playlist went. Same S/U placement, smaller clarity and stability deduction. The change from snackbar to toolbar is predictable across targets. Guide placement follows pane count. A first-run guide needing scroll is distinct from a required response after submission.

## Checklist

The shared table applies independently to all three with the two explicit pane exceptions. Mac and Web checklists are N/A → target, excluded. No dependent failures. Only CTRL-05 failed, minor. Coverage counts resolved core IDs over applicable IDs, including N/O in the denominator.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| P | 49 | 1 | 22 | 9 | 50/72 = 69.4% |
| T | 51 | 1 | 22 | 7 | 52/74 = 70.3% |
| F | 51 | 1 | 22 | 7 | 52/74 = 70.3% |


| IDs | Verdict | Evidence or boundary |
|---|---|---|
| FLOW-01 FLOW-02 FLOW-04 | Pass | F1, F5 and F10 hold target, input, focus and answered error. Snackbars clear the bottom controls. Scope is sampled transitions. |
| FLOW-03 | N/O | No deliberate overlapping completion and newer edit. See code risks above. |
| FLOW-05 | Pass T/F, N/A P | Paired titles and shared surface in F1. Phone never has peer directory panes. |
| FLOW-06 FLOW-07 | Pass | Guide remains until Hide, empty sections explain themselves. New View and New Playlist keep filled Create trailing above IME, F6 short landscape uses a trailing row. |
| KEY-04 KEY-08 | Pass | F10 including reverse, large and beyond tabs. Settings help agrees with MainActivity.kt 36–40 and 105–109. |
| KEY-01 KEY-06 KEY-07 | N/O | No complete keyboard-only journey, international layout or page/space/home/end trace. A and Z use key codes. |
| DLG-01 DLG-02 DLG-03 | Pass | Ordinary edits use inline or snackbar feedback. IncomingContent.kt 32–46 uses “Show download progress?” with specific benefit, Continue and Not now for the Android permission handoff. |
| DLG-04 DLG-05 | N/O | Back dismisses sheets. Escape and uncommon destructive defaults untested. |
| DLG-07 DLG-09 | Pass | Done in help or commit in Sleep with system Back, single anchored Episode and Switch menus, F2/F4 dismissal retains context. |
| CTRL-02 | N/A | Flat batch selection, no hierarchical checkbox set. |
| CTRL-03 CTRL-04 | Pass | Floating Name, Server address, Search and minutes labels remain. Required single fields, duplicate error, bounded numeric width and NumberInput.parse with 1–1440 validation in PlayerPresentation.kt 553–571. No password in these forms. |
| CTRL-05 | Fail minor | Central transport uses size as well as fill for prominence. See finding 1. Material buttons provide the press treatment. |
| CTRL-06 CTRL-07 | Pass | Add and Play directly exposed, related overflow commands. Library versus scoped podcast Search, no query history shown. |
| CTRL-08 | N/O | AndroidDownloads.kt sets notification progress and offers cancellation, no slow operation observed to verify accounting across tasks. |
| LIST-01 LIST-04 | N/A | Audited feeds and directories are single-column lists, no dense comparison table. |
| LIST-02 LIST-03 LIST-06 | Pass | F3 named list and explicit sort, ViewEditor.kt 135/202 offers ViewSort choices. F2 Add radio, F8 underline, wide selected source. |
| LIST-05 LIST-07 | N/O | Podcast expansion has saved state, no cross-session disclosure probe or complete attached-keyboard arrows and open test. |
| DATA-01 DATA-05 | Pass | F6/F9 restored drafts. F10 removal and recovery on screen, revealChanges in HistoryActions.kt. Deep offscreen case untested. |
| DATA-04 DATA-06 | N/O | One edit round-trips repeatedly. Several logical steps and relaunch at a measured nonzero scroll offset unproven. |
| DRAG-01 DRAG-03 DRAG-05 | Pass | Code evidence for local Entry movement. EntryDragging.kt uses detectDragGestures, lifted row, 3 dp insertion cue, reset, stale message, Move up/down alternatives also in F1 menu. AppModel.kt 246–275 records inverse, UiPerfReviewFixesTest.kt 58–75 checks both directions and restoration. |
| DRAG-06 PTR-03 PTR-04 | N/O | 64 dp edge scroll, 1.8 s highlight and focus shown in code. No slow physical drop, cursor-shape sequence or truncated field tooltip. T/F hover and secondary click verified separately. |
| APPEAR-03 APPEAR-05 APPEAR-11 | N/O | Missing combinations of accessibility preferences, motion-off run and continuous loading frames. |
| APPEAR-04 APPEAR-09 APPEAR-10 | Pass | Measured roles above, paired Material symbols, clear tile and sheet separation. Motion quality unverified. |
| TYPE-02 TYPE-03 TYPE-05 TYPE-06 TYPE-07 TYPE-08 | Pass | System Regular through SemiBold, measured guide lines and enlargement, brief artwork initials, curly quotation and apostrophe in F10, time range en dash in F8. |
| COPY-01 COPY-02 COPY-03 COPY-04 | Pass | Specific Play next/last, duplicate identifies the conflicting name at the field, contextual Add podcasts and Clear search, sentence case with consistent domain nouns. See opportunity on Sleep. |
| COPY-05 START-07 | N/A | No generated text or account creation. |
| AX-01 AX-02 AX-05 | Pass | Captured semantics and state checks below, text plus checks and underline, visible media state, Pause and times. No critical audio-only app cue found. |
| AX-04 | N/O | Move commands and clickable shortcuts exist. Switch Access and voice operation unverified. |
| START-01 | N/O | Settled first screen only for launch speed. |
| START-02 START-03 | Pass | F10 help and probes 20–20b. GettingStarted.kt 19–38 persists Hide, SettingsScreen.kt 155 and ScreenActions.kt 153 reopen it. The persistence path is visible in code. A later launch after Hide is unobserved. |
| START-04 START-05 START-06 | Pass | AndroidDownloads.kt 118 triggers explanation at download, no launch grant, local path works without account. |
| EDIT-02 EDIT-05 | Pass | Standard Compose fields, textFieldHistoryShortcuts shields field commands, F10 Ctrl+A edits text. Selectable notes in PodListScreens.kt 868, feed-address clipboard in PodcastPageScreen.kt 528, text/link sharing. Clipboard interoperability untested. |
| WIN-03 SET-01 | Pass | F6, behaviour and probes. Separate global Playback settings, Subscription settings and contextual Playlist edit. |
| TOOL-06 SIDE-03 | N/A | No manually hidden toolbar or sidebar. Selection, IME, guide and conditional panes have their own return paths. |
| SIDE-04 | Pass T/F, N/A P | F1–F3 stripe and selected source in paired panes. Root previews are explicitly headed with no selected detail. |
| RESP-01 RESP-02 FOOT-02 | N/O | No representative timing or scrolling traces. |
### Android side by side

I compared the frozen frames with actual images under UI_Guidelines `examples/screenshots/published/`. Phone uses android-phone/niagara/02-home-plum.jpg and buzzkill/01-pick-action-top.jpg. Tablet uses android-tablet/solid-explorer/01-selection-context-menu.png and google-calendar/02-week-with-month-pane.jpg. Fold uses android-foldable/google-calendar/01-month-with-event-detail.jpg and youtube/04-tabletop-pixel-fold.webp. These are published stills with unknown effective dp. The gallery lacks a current same-task Google phone media capture. The Google comparisons cover supported large-screen tasks. No reference behavior is inferred.

| Dimension | P vs Niagara and BuzzKill | T vs Calendar and Solid Explorer | F vs Calendar and YouTube |
|---|---|---|---|
| Typography | Similarly direct labels, more useful subordinate date and state text than a launcher needs | Two-level rows hold a longer title than Calendar cells | Comparable source/detail scale, larger action type reflows into more tiers |
| Hierarchy | Same fast left edge in Views, busy alternating title, status and handle in queue | Explicit selection stripe ties source to work like the file manager | More explicit originating item than the open Calendar detail, clear art over transport |
| Spacing | Niagara's roughly 140 image-px pitch suits one line. F1 varies with metadata. Much leaner than BuzzKill cards | Calendar keeps about two thirds for the week. PodList bounds the detail well but leaves 110 dp to cross | 328 dp directory concedes width to detail. Tabletop lower list has less breathing room than the dedicated YouTube controls |
| Color | Metadata 8.86/10.89 versus Sol's BuzzKill Cooldown description 5.20 in examples/grades/sol/buzzkill.md. Both pass | Solid Explorer also distinguishes selection with more than tint | Restrained selected stripe against tonal fill. Artwork carries more identity than Calendar's status colors |
| Icons | Compact adjacent Add and Play trade explanation for speed | Checkboxes and action bar are as legible as Explorer. Queue menu sits beside a similar list glyph | Familiar media triangle and skips, no need to read through the crease |
| Polish | Consistent axis, but first two rows change pitch when current moves | Stable controls as Entries replaces art, stronger than a stretched list | Tabletop split serves a clear purpose like YouTube. Short header leaves some row fragments |
| Clarity | BuzzKill explains consequences. Sleep's four immediate actions sit above an apparent shared confirmation | Selected Default clear, preview versus open list takes a moment across the gap | Selected source easy to find. Partly scrolled tabletop command can lose its subject |
| Platform | Three bottom destinations and contextual sheets suit more complex work than a launcher | Rail, persistent source and selection commands use the extra width | Art and transport split across the fold, cover becomes a phone |

No specific imported platform idiom or proven Foreign signal. A few media-specific choices earn Adapted. Parent evidence applies to each named target independently. S denotes settled pixels, R the recorded Android emulator input and XML, C frozen implementation. N/O subparts are excluded from the behavioral judgment.

| Signal | P | T | F | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S/R F1–3. Three equal destinations with selected icon and label, Up and actions on detail. Rail when wide, bottom on compact T and F cover. |
| L2 Visual language | Adapted | Adapted | Adapted | S sim 11,15,32,36. Material sheets, blue media hierarchy, outlined and filled pairs, track and current stripe. |
| L3 Density, text, system frame | Adapted | Adapted | Adapted | S/R F6, large 22/26 and cover 11b. 12 sp floor for annotations, 48 dp full button examples, edge and keyboard clearance. Position hit extent N/O. |
| B1 System navigation | Native | Native | Native | R F2–5, F7. Back dismisses menu, sheet and selection then follows route. C PlayerPresentation.kt 200 consumes predictive events, AdaptiveFrame.kt 152 pops history. Gesture progress and cancellation N/O. |
| B2 Preferences and access | Adapted | Adapted | Adapted | R F10 focus and contrast, large tabs and labeled player. C System default, light, dark and localized resources. English only, live TalkBack N/O. |
| B3 Surfaces and lifecycle | Native | Native | Native | R F9. C Sharing.kt 8 ACTION_SEND chooser, AndroidDownloads.kt channel, notification explanation at use and res/xml/shortcuts.xml for all three roots. Actual share target, permissions and notification delivery N/O. |
| L4 Uses window | — | Native | Native | S/R T 412 dp directory and 560 dp input, F 328→288 dp directory. Bounded Sleep and Add, never a full tablet-width text field. |
| B4 Input parity | — | Adapted | Adapted | R F7, F10 and behaviour/09–11-right. C common command registration and row popup. Peripheral hot-plug, stylus and zoom N/O. |
| B5 Windowing and transfer | — | Adapted | Adapted | R T freeform and portrait, F live window/posture changes with draft. C Entry moves, chooser and incoming content. F freeform and both cross-app drags N/O. |
| B6 Connected displays | — | N/O | N/O | No external move or change of density between displays tested. |
| L5 Fold-aware | — | — | Native | R book and tabletop clearance and 05a/b columns, off-center hinge component assertions. |
| B7 Fold continuity | — | — | Adapted | R continued clock and same media, podcast, Weekend and Default across transformations. Exact arbitrary list offset after every fold and physical continuity N/O. |
| B8 Cover and inner | — | — | Native | R probes/11–16 and behaviour/03. Independent compact layout, query retained, enlarged tabs fit. |

## Scores

All numeric category judgments below are in the **Strong** band. Each exceeds ordinary functional layout through the cited detail. The limiting tradeoff or gap explains the distance from Exemplary. Platform fit uses (Looks + 2 × Behaves) / 3, rounded to one decimal. Behavioral scores cover the observed portions. Only the minor CTRL-05 finding maps directly to Consistency, with no numeric cap. No failed FLOW check in the sampled steps. The lowest stability band limits Consistency to 8.9 on all three. No blocker or major cap. Overall is holistic with the lowest-category-plus-two ceiling.

### Android phone

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.5 | F2 title wraps before the support line, 14/21 metadata and guide read easily. At 200% the first two queue items consume most of the list. | craft |
| Hierarchy | 8.4 | F1 stripe, status and big Play win quickly. Multiple equally blue commands below the transport slow a second choice. | hierarchy |
| Spacing & density | 8.1 | 16 dp margins and independent targets. Four useful Entries at normal scale, substantial second-row drift when switching. | content-first |
| Color & contrast | 8.5 | Strong text and focus pixels across themes. Sleep contours barely separate from sheet. | color-restraint |
| Iconography | 8.1 | Consistent skips and clear play state. List-plus, queue and reorder strokes are close at a glance. | conventions |
| Consistency & polish | 8.4 | Stability light 8.7, dark 8.4, large 8.3, contrast 8.7. F10 fixed geometry, dark 21–21b stays put, large 13–15 keeps the transport fixed. History wording and variable row pitch remain. | stability |
| Clarity | 7.7 | Scoped Search, guide and named recovery teach the model. Immediate Sleep presets and DF-only recognition ask the listener to infer intent. | plain-language |
| Platform fit | **8.6** | Looks 8.5, Behaves 8.6. F6 short landscape editor, Android Back and verified restore stand out. Outer seek hit area and complete assistive journey unresolved. | adaptability |
| Interaction & feedback | 8.3 | F7 and F10 show shortcuts, focus, direct reversal and persistent fallback. Only three listed shortcuts and one observed edit depth. | forgiveness |
| **Overall** | **8.3** | Find, queue and resume work naturally in a small Android window. Clarity 7.7 limits confidence in quick player decisions, ceiling 9.7. | character |

### Android tablet

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.6 | F1 first two titles each fit a line. Guide averages 74 characters. Large Settings displays fewer complete values. | craft |
| Hierarchy | 8.5 | Selected source and action focus survive together. The broad gap separates preview and origin a little too well. | hierarchy |
| Spacing & density | 7.8 | 592 dp content and bounded controls prevent long lines. F3 leaves 110 dp between the interactive columns in a switching task. | content-first |
| Color & contrast | 8.5 | Strong focus ring even beside selected underline, contrasting Error and Redo. Sleep edge still weak. | accessibility |
| Iconography | 8.3 | Explorer-like checks plus a count and labeled batch commands. Gear in each pane has a different scope. | conventions |
| Consistency & polish | 8.5 | Stability light 8.8, dark 8.5, large 8.4, contrast 8.7. F4 Play holds through Entries, F10 toolbar slot stays fixed. More vertical reflow at enlarged scale and indirect reversal text. | stability |
| Clarity | 8.1 | Active queue and other choices separated, contextual preview labeled. Sparse directory and artwork rely on context from across the window. | discoverable-commands |
| Platform fit | **8.7** | Looks 8.5, Behaves 8.8. Freeform, portrait, context menu and rail all earn their place. No connected-display evidence. | adaptability |
| Interaction & feedback | 8.5 | F10 keeps keyboard focus in the new detail, F4 retains transport, secondary click and Ctrl+A work. Deep keyboard and transfer coverage incomplete. | keyboard-efficiency |
| **Overall** | **8.4** | A convincing Android library and player at three window widths. Spacing 7.8 makes repeated source-to-detail scanning less immediate, ceiling 9.8. | content-first |

### Android foldable

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.4 | F1 long titles wrap within their pane. Timeline shortens at 200% without losing the semantic name. Narrow source metadata becomes several lines. | accessibility |
| Hierarchy | 8.6 | Strong division of art and commands in book and tabletop. Lower list has more competition between header, items and player. | hierarchy |
| Spacing & density | 8.0 | 328→288 dp change and cover reflow protect reading width. Tabletop scrolled detail has just 618 px between bar and player. | adaptability |
| Color & contrast | 8.5 | Cover tabs, contrast setting and inner text all hold. Thin preset borders also recur here. | color-restraint |
| Iconography | 8.2 | Familiar rail-to-bar transition, recognizably different skips and playback. Repeated Play triangles lose context at the header edge. | conventions |
| Consistency & polish | 8.4 | Stability inner light 8.7, dark 8.4, large 8.3, contrast 8.7, book 8.5, tabletop 8.1, cover light/dark/large 8.5/8.4/8.2. F6 and 11–12 keep task, 05a→05b exposes fragments. Cover dark/large evidence limited to queue reflow. | stability |
| Clarity | 7.8 | Explicit current and source markers, persistent draft, understandable zero result. First tabletop Play can outlive the title in view. | direct-manipulation |
| Platform fit | **8.8** | Looks 8.8, Behaves 8.8. Hinge-specific split, continuing elapsed values and compact outer layout approach reference quality. Physical transitions and other displays untested. | adaptability |
| Interaction & feedback | 8.5 | Window changes preserve task and typed data, shortcuts and toolbar recovery work. Exact touch behavior of partial rows is unresolved. | user-control |
| **Overall** | **8.4** | Feels designed for the changing Android window through discovery and playback. Clarity 7.8 at the tabletop scroll edge holds it back, ceiling 9.8. | character |

## Next step · ranked findings

**1. Minor checklist deviation, all targets, CTRL-05.** In `{phone,tablet,fold}/player/02-f4-02-expanded.png` Play measures 294×231, 224×176 and 273×215 px, about 112×88 dp against 80×80 dp skips. PlayerPresentation.kt 315–320 adds prominence through dimensions as well as blue fill. This is defensible for a frequent media action and a small formal deduction. If standardizing, compare an 80 dp visible filled face within the same centered hit region. Keep the larger touch area and reject the change if Play is slower to spot. No demonstrated task blockage.

**2. Primary phone opportunity, clarity, also shared.** In `sim/phone/light/16-sleep.png`, `phone/large/03-f4-03-sleep.png` and their tablet and fold equivalents, four numeric presets precede a field already showing 30 and a separate Start timer button. The 30 min choice looks like a way to set the field. PlayerPresentation.kt 542–571 starts and closes immediately for every preset. This is an inferred expectation cost, with no recorded mis-tap. Borrow BuzzKill's consequence labeling and CLAR-03. Add one small “Start immediately” heading over the four presets and label the input “Custom duration (minutes)”. Keep one-tap starts. Side by side at 100% and 200%, the two paths should be distinguishable before touching either. Preserve 48 dp targets, the last preset and Start timer above the bottom inset. Watch the height cost on short windows.

**3. Primary Fold opportunity, clarity and direct manipulation.** In `fold/probes/05a-tabletop.png` and `05b-tabletop-scrolled.png`, the first title leaves while Play and Add glyphs remain visible. Only 72 of the 117 px Play bounds extend below the y1204 viewport start. The row scrolls behind a pinned header, while its independent actions have generic names. No failed tap proved. Start with action-first accessibility names that append the Episode title for repeated row buttons, keeping the visible player artwork-only. For the visual comparison, align the short tabletop action pair with the title line, so both scroll out together. Keep fixed header, hinge clearance and mini position, compare the same 161 px scroll, and check that the next complete action still has 117 px of height. Risk is a crowded multiline title. Use SPACE-07 and ICON-03, avoid snapping the whole list.

**4. Primary tablet opportunity, spacing and hierarchy.** `tablet/light/41-f3-02-view.png` has the highlighted source ending x984 and the first result starting x1204, a 220 px / 110 dp crossing. Centering a capped reading column inside the remaining pane creates this gulf. Try a 48 dp source-to-result gap at 1280 dp, with the detail heading, list and actions moving together and the 592 dp measure retained. Compare Default, Under 30 minutes and the empty preview with Calendar's tight source relationship. Success means quicker visual association with no loss of rows, no stretched reading line and no new jump at resize. Extra outer whitespace is the tradeoff. Leave compact and hinged windows alone.

**5. Shared polish and recognition.** In `phone/feedback/04-undo.png` and siblings, the generic past-tense wrapper in strings.xml edit_undone_specific produces two past actions. Prefer “Moved ‘Outdoors’ to Trash” when that is the result, keeping Redo and the toolbar fallback. In `sim/{target}/light/15-expanded.png` and 20-mini, the same DF artwork cannot distinguish two Episodes of Deep Field by itself. Keep the owner choice and full semantic identity. An inexpensive experiment is a queue position beside the existing Playlist label, e.g. “Default · 1 of 4”, where position is known. Verify it survives large type without displacing collapse or reducing art. The spoken name should stay complete. Neither change requires a new destination.

No evidence for a keyboard trap, lost draft or “Toast-and-vanish” failure. The most valuable remaining verification is a timed, rapid query change with an immediate result tap, followed by live TalkBack and edge-hit tests on the slider and partially scrolled rows. Physical hinge comfort, real playback, multi-step history, full keyboard traversal, external display transfer, long-list frame pacing and release footprint remain open. These are recommendations only. No iteration, app change or recapture was performed.
