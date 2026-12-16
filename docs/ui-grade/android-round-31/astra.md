# Calibration

| Reference | Typography | Hierarchy | Spacing | Color | Icons | Consistency | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things | 9.1 | 9.3 | 9.0 | 8.0 | 8.6 | 8.9 | 8.8 |
| BBEdit | 7.6 | 7.4 | 8.1 | 6.6 | 6.3 | 7.2 | 7.5 |

I opened and scored both before PodList. In `things/02-project-headings.png`, blue headings and group gaps organize a roughly 56 px row rhythm better than the pale supplementary badges do. In `bbedit/30-settings-menus-and-shortcuts.png`, two tables starting near y156 and a 38–40 px pitch make a complex mapping scannable. Mixed heavy sidebar art and faint “click to set” cues weaken it. These are image pixels. I had no prior PodList score exposure. I ignored startup memory and used no other PodList reviews, issue data or history.

## Frame

- **Task** Find an Episode through a View or the Library, place it in a Playlist, and control and resume listening, locally or with a private server.
- **Targets** Android phone (P, Pixel 7), tablet (T, Pixel Tablet), foldable (F, Pixel 9 Pro Fold). Each is scored independently.
- **Era** Current debug 0.1.0, base f98800b0, SDK 37.2, target 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0. English, Android 16 API 36 Google APIs x86_64 SwiftShader emulators, plus flat Android 17 API 37 APKsim. Light and dark 100%, light 200%, light contrast change, keyboard and pointer probes as below. Expressive is optional.
- **Posture** Inferred sovereign browsing and queue management, transient playback control over background listening.
- **Audience** Inferred perpetual intermediate who returns often, plus a first-time local listener.
- **Nearest exemplars** Niagara for scanning, BuzzKill for consequence-bearing choices, Calendar and Solid Explorer for simultaneous context and bounded tools. UI_Guidelines 05ce726, Android conventions and core checklist only.
- **Character and owner decisions** Keep the three equal destinations, View vocabulary, PodList blue and artwork-led players without visible show or Episode names. Preserve the Current Entry stripe and time line. The baseline is the frozen strips below. No implementation or iteration in this audit.

## Flows and evidence

Paths below start at `podlist-grading/android-31/`. Kotlin references are inside `frozen/apps/android/app/src/main/kotlin/app/podlist/`, tests in the sibling test and androidTest source sets. I used `frozen/docs/design/android.md`. I checked all 221 source manifest entries, the ten evidence manifests and their contents, and the APK (SHA-256 `50d6e87cbda247135af0d9af237e960abb979d9e7f96f7b8beee4e5ed12662c7`). No mismatches.

**Image ledger.** I viewed all 750 PNGs as indexed, reduced contact strips, then revisited selected full screens, crops and original pixels. No image was assessed by tree alone. The table identifies every PNG by its exact contiguous range in `inventory.tsv`, zero-based after the header. Each number denotes its PNG and paired tree. Examples of closer reads include #104, 122–125, 133–136, 142, 145, 149, 157, 161, 204, 224–225, 356–359, 408–409, 458, 460–461, 596–599, 624, 630, 696, 704, 710–711 and 737/739.

| Strip | P | T | F |
|---|---:|---:|---:|
| sim/target/dark | 0–27 | 234–261 | 470–497 |
| sim/target/light | 28–55 | 262–289 | 498–525 |
| sim/target/setup | 56–58 | 290–292 | 526–528 |
| target/behaviour | 59–69 | 293–305 | 529–545 |
| target/dark | 70–98 | 306–332 | 546–572 |
| target/editing | 99–118 | 333–352 | 573–592 |
| target/feedback | 119–140 | 353–374 | 593–614 |
| target/large | 141–167 | 375–401 | 615–641 |
| target/lifecycle | 168–171 | 402–405 | 642–645 |
| target/light | 172–203 | 406–437 | 646–677 |
| target/player | 204–212 | 438–446 | 678–686 |
| target/probes | 213–230 | 447–466 | 687–716 |
| target/setup | 231–233 | 467–469 | 717–719 |
| supplement/target | 723–725 | 726–728 | 720–722 |
| fallback/target | 736–742 | 743–749 | 729–735 |
| Total | 244 | 246 | 260 |

**Runtime choice.** 177 sim JSON pairs (169 visual, 8 diagnostic) and 573 emulator XML pairs (358 platform, 169 control, 34 reference, 12 fallback). I matched labels and all four coordinates on both sides of all 93 rows in `comparison.tsv`, using the named windows and the 34 reference images. P and F each had 11 exact and 20 one-pixel matches, maxima 0.381 and 0.410 dp. T had 27 exact and four 96 px differences. New this week in setup, History, Listening Timeline and Joinery without screws in light Playlist sat 48 dp lower on the emulator. Settings and Playlist settings did not move across runtimes.

I used T emulator setup #467–469 and light Playlist #407–410, 417–421, with #406 and #411–416 for the surrounding sequence. I excluded sim #263–267 and 290–292 from scoring. Otherwise settled normal-scale content comes from sim, including `light|dark/10-playlists…14-paused`, `15-expanded…20-mini`, `30-library…38-directory`, `40-views…44-views` and `50-settings…51-return`. Dark sim's “Undo: Updated Appearance” belongs to its in-app switch. I found no further discrepancy requiring substitution. I kept transitions on one runtime, using emulator evidence for input, edges, state, window and posture changes. Simulated bars and flat displays carry no system-edge or hinge credit.

**Method.** The supplied automated runs in `input/` (capture, tour, matrix, extras, probes, lifecycle, feedback), `toolbar.py` and `fallback.py` supply the strips. I used each profile’s run-info, tests and action logs with the matched XML/JSON. Coordinates below are original pixels, x/y from upper left, bounds given as left, top, right, bottom. I tracked headings, nav, focused editors, named actions, selected rows and visible list anchors. Tolerance is 2 dp per axis. Deliberate navigation, keyboard and window changes explain reflow. No synchronized frame clock establishes the 500 ms boundary, and the PNG and tree can differ by a timer tick. No timed repeats, p75, first paint, delayed edit race, two-frame typing or hitch measurements are available. The fixture uses one silent MP3. Feed duration can change when playback resolves. Sound, publisher artwork, production connectivity and production sync reliability remain unknown.

### What happened

**Setup and browsing.** `setup/01-welcome → 02-server → 03-first` offers a filled local route above an outlined server choice, then a labeled HTTPS field with example and network hint. The populated Views directory has three presets. On T/F the spare pane distinguishes “New this week · No matches” and Edit this View from suggestions under Latest Episodes. T already shows a connection warning at #469. Local `probes/20-local-start → 20a-guide-large → 20b-hide` shows three steps, Hide, and a tonal Add podcasts button. At 200% P shows most of step three and the CTA is below the viewport. T/F still show it in the right pane. Hide at normal scale removes the guide on all three. Help lists Getting started. Persistence after this exact hide was not replayed. In 21–24 the empty Library offers Add podcasts, the name/feed field opens with the IME, and first Back leaves the form with the keyboard down. Playlists opens with Default and Trash.

**F1.** `light/11-f1-02-queue → 12-f1-03-playing → 12b-f1-paused` moves from Market Hours 2/4 to Deep Field 1/4. Row Play from here becomes Pause Episode, then Play from here. Mini Play becomes Pause then Play. Expansion follows the pause. These are the emulator first-row action origins, with the first icon changing in place except for T light. Dark and large use the retained queue and mini transport in 10 → 12 actions → 13 return → 14 transport → 15 paused.

| First action | P | T | F |
|---|---|---|---|
| Light normal | 786,558 fixed | 2052,465 → 2052,369 → 2052,369 | 1803,527 fixed |
| Dark normal | 786,558 fixed | 2052,369 fixed | 1803,527 fixed |
| Light enlarged | 912,932 fixed | 2198,575 fixed | 1920,875 fixed |

**FLOW-01 major, T.** #408 → #409 → #410 shows two “Server unreachable. Showing local data.” rows with two Try again commands becoming zero. History text y377 → 281, Entries y377 → 281, directory Default y303 → 207. The first play box [2052,465,2148,561] rises exactly one target height. The second rises from y637 to 541. Detail title (1204,84) and mini transport (1312,1414) stay fixed. The tap requests playback, not removal of a connection notice. The unrelated status change accounts for the exact displacement in both panes. The script waits two seconds before sampling, so the instant of removal and whether someone actually mistapped are unknown. This is a within-emulator layout failure independent of the simulation offset. No equivalent change was observed on P or F.

**F2 and F3.** Library → Deep Field (five Episodes) → The quiet edge of the solar system → Episode actions (Download, Share Episode) → Back → podcast → Add → dismiss → directory. The same Download also lives in the primary page’s four secondary actions. In sim light 32 → 33 → 34, Play now label origins return to (510,949), (1659,665), (1536,889) P/T/F. P dark `21-f2-02-podcast` has no focused field or keyboard. At 21a the explicit tap focuses Search Episodes [42,652,1038,823] and opens the IME. At 21b it remains focused at the same bounds with the IME gone, consistent with matrix.log. No unsolicited search on arrival.

Views → Under 30 minutes shows six Episodes shortest first. In light 41 → 42 → 43 the first Play now returns to (912,539), (2148,339), (1920,511) on the emulators. Both Add sheets name the Episode, preselect Default, offer Commute, Workshop and New Playlist, and separate Play next from Play last. Both sim appearances include the View sheet. Emulator dark and large F3 go from View to return without demonstrating Add. F2 large shows both actions, with Play last ending at y2295/1504/2035. Neither an insertion nor its persistence follows from dismissing a sheet. Settings and Back return to Views, with playback defaults grouped separately from Listening stats.

**F4.** Paused `player/01-f4-01-base…07-f4-07-mini` and its dark/large counterparts show Sleep with immediate 15/30/45/60 minute and End of Episode choices plus a separate Minutes field (30) and Start timer. At 200% Start timer ends at y2295/1504/2035. Back restores the player. Entries opens on “Default” · Active Playlist, four Entries. 05a actually shows Commute (3) and Workshop (2). 05b dismisses without switching. Switch Playlist text returns to (802,394), (1137,244), (873,375) in normal light. Back restores art, then the mini player. Starting a timer and switching are untested. Normal T/F keep Play at (1848,713)/(1470,1007) while Entries replaces art and its action becomes Hide Entries. At 200% T still holds (1863,716). F changes to the compact queue with a separate transport row, as does P. This is intentional navigation.

**F5–F6.** `editing/00…07` visits Settings, Listening stats, then New View with a focused Name, conditions, 15 matches and a bounded commit footer. In 10–15, Search the Library stays at (42,346)/(1124,208)/(1093,331) through entry of “quiet”. Fifteen results become one. Save as a View appears below the field. Submit dismisses the keyboard, detail and Back recover the query, then Back returns to Views. In 22–26, focused “Weekend” survives P landscape, T portrait and F closing, restoration and reopening. P landscape moves the field to [178,85,1602,326] and actions alongside it. T Name starts at (320,208) and cover Name at (39,347). **F6 proves background return only.** The respective extra.log PIDs after the kill request were still 5039, 5085 and 5006.

**F7–F8.** `probes/02…04` long press and Ctrl+A yield one then five checked Episode rows, contextual commands, then Back exits selection. The T/F checked parent podcast is separate. P hides bottom navigation during selection, T/F keep the rail. Entries → History (empty with Show Entries) → Listening Timeline (review Rewind before applying) → Entries in 07–10 holds all tab text tops at y442/281/419. Rewind itself was not applied.

**F9–F10.** `lifecycle/00-local…03-f9-03-reopen` and lifecycle.log establish actual process replacement on all three. PID before → after kill → after reopen was 12422 → none → 12635, 12444 → none → 12657, 14439 → none → 14671. The local “Outdoors” draft returns in the focused Name editor with keyboard. In `feedback/00-restored → 01-duplicate → 02-corrected`, selecting the field contents and entering Default yields a red border, “There’s already a Playlist called “Default”.” and disabled Create Playlist. Replacing it with Outdoors clears the error and enables Create. All three frames have identical bounds within each target.

| Target | Name | Create Playlist | IME top and gap below action |
|---|---|---|---|
| P | 42,346,1038,587 | 679,1370,1038,1496 | 1517, 21 px |
| T | 1124,208,2244,390 | 1968,752,2244,848 | 864, 16 px |
| F | 1093,331,2037,554 | 1699,1235,2037,1352 | 1372, 20 px |

- **03 Enter** opens Outdoors with Find Episodes, “Created Playlist “Outdoors”” and Undo. No fallback tap needed.
- **04 Ctrl+Z, 04b +2 s, 04c another 5 s** return to Playlists, Trash 1 Playlist, focus on New Playlist. At both first samples on all targets a single snackbar says “Moved Playlist “Outdoors” to Trash” with **Redo**. At 04c the snackbar is gone and one toolbar button, “Redo: Created Playlist “Outdoors””, takes over at (691,157)/(688,64)/(634,155). New Playlist stays at (817,157)/(784,64)/(751,155). Coherent reversal, no stale Undo, duplicate or missing action at those samples. Continuous handoff timing is unknown.
- **05 Ctrl+Shift+Z** restores Outdoors with a Restored message and Undo. **06 → 07 → 08** keeps Entries selected and focused while system contrast changes and resets. Pixel evidence below.
- **09 → 10 → 11 → 11a** goes History → Listening Timeline → History on Shift+Tab → Find Episodes after two Tabs. After two reverse steps, **12-dark-tab → 12-dark-next** is Listening Timeline → Find Episodes. **13-large-tab → 13-large-next** is History → Listening Timeline. Visible “Timeline” retains its full name. All three profiles agree. Focus outline and selection underline remain distinct. At P #130–132 History and Timeline start x278 and 515 at y537, Entries stays selected. At #136/#370/#610 the enlarged focused Timeline starts (634,748)/(1629,514)/(1618,704). Activation from that focus is untested.
- **14** another Ctrl+Z in normal light still shows snackbar Redo after the scripted six-second wait. No 15 toolbar activation. **16–17** show Settings with toolbar Redo and a shortcut sheet covering Ctrl+F/P/A/Z/Shift+Z, selection scope, the editing exception and Done. In `supplement/target/18-toolbar` P is back at the directory, T/F still have Settings beside it. Redo at (691,157)/(2172,64)/(1949,155) actually opens Outdoors in 19 with “Restored Playlist “Outdoors”” and Undo. In 20 the toolbar carries Undo at (817,157)/(2076,64)/(1832,155). These are two reversals of one creation, not a multi-edit history test.

**Missing artwork.** Separate `fallback/target/{1-expanded,1-mini,2-expanded,2-mini,3-ctrl-p,4-ctrl-p,5-ctrl-f}.png`, fresh server 8766, covers omitted. Normal demo blue DF is itself a served WebP. Missing art uses a pale tile with dark DF 1/4 then MH 2/4 on both player sizes. All three show full names in the expanded description and named mini button, including “Market Hours · The long life of a shipping container”. From the second Entry the expanded control changes Play → Pause → Play with Ctrl+P twice. Ctrl+F lands in focused Search the Library with the IME and 15 Episodes. This proves shortcuts and visible state, not audible output. The examples change shows as well as positions. Identical successive covers or colliding initials remain a design risk.

### Windows, playback and input

| Profile and observed geometry | Evidence and outcome |
|---|---|
| P 1080×2400 at 420 dpi, 411×914 dp, rotation 0 → 1 → 0 | `behaviour/02…04` changes to 2400×1080, side rail and horizontal player. Pause remains, Deep Field advances 0:28 → 0:35 → 0:42. Podcast survives 06…08 with Search moving to the short app bar. Portrait status ends y136, nav y2127–2337 with 63 px below. Large player tile ends y2095. Landscape uses the left inset before the rail. |
| T 2560×1600 at 320 dpi, 1280×800 dp, rotation 0 → 1 → 0 | 1600×2560 portrait at 800 dp retains rail and stacks the player. 0:24 → 0:31 → 0:38 with Pause. Podcast stays open. Landscape status ends y48, first toolbar hit starts y64. `probes/10 → 11-window-request → 12-full` and probes.log show actual freeform [892,102,1668,1482], **388×690 dp**, Back x900 y118, compact bar y1322. Same Default, Entries, current Episode and mini return to split layout. Desktop caption interactions and split-screen drag were not exercised. |
| F 2076×2152 at 390 dpi, 852×883 dp, status to y136. Book rotation 0, tabletop 1 at 2152×2076, cover 0 at 1080×2424, 443×994 dp | `behaviour/02 → 03-0-book → 03-1-tabletop → 03-2-closed → 03-3-flat` keeps Pause and the Episode at 0:25 → 0:39 → 1:04 → 1:21 → 1:42. Book art x234–999 and seek x1093–2021 clear x1038. Tabletop art y360–999 and seek y1237–1344 clear y1038. 06…07-3 keeps Deep Field, using Search in the lower toolbar on tabletop. I used resulting geometry and rotation after matrix.log retries. |

F `probes/05a-tabletop → 05b-tabletop-scrolled` is a real lower-pane scroll. The upper directory stays put, Search remains [1417,1057,1534,1174], and mini transport stays y1850–1967. Counting galaxies rises 1522 → 1358 and Voyager 1710 → 1546. The first title leaves, part of its metadata remains, the third Play target grows from a visible 111 px to the full 117 px and Telescope enters at the bottom with a partial action. Neither a permanently clipped third button nor a dead scroll. In 11/11a/11b/12, Default adapts to a cover bar in light, dark and enlarged and back to an inner rail. In 14-cover-search, “quiet” is already present with one result. The next input appends “quiet”, so 15 and 16 correctly show “quietquiet”, zero Episodes and Clear search. The run does not demonstrate a failed search for “quiet”.

After the podcast returns, `behaviour/09-tab → 10-second-tab` yields Back → Subscription settings P and Views → Playlists T/F. On T/F 11-hover tints the row and Play now circle. 11-right opens Play now, Add to a Playlist and Select Episode near the row. Menu execution, hot attachment, pointer shape, keyboard-only traversal of all menus and connected displays are unobserved.

### Measurements and implementation evidence

**Accessibility.** I checked app nodes across all trees, looking for text or a description on the control or in its own subtree, plus focus, class, checked/selected state and bounds. Counts are occurrences, including repeated screens. A descendant label is evidence of grouped content, not proof of the exact TalkBack utterance.

| Occurrences | P | T | F |
|---|---:|---:|---:|
| Enabled clickable sim virtual nodes | 1,155 | 1,705 | 1,680 |
| Without text/description in subtree | 0 | 0 | 0 |
| Enabled clickable app XML nodes | 2,484 | 3,822 | 4,085 |
| Empty subtree at a viewport or IME edge | 1 | 16 | 5 |
| Confirmed fully visible unnamed actions | 0 | 0 | 0 |
| Clickable rectangles below 48 dp on either axis, all edge fragments | 36 | 73 | 68 |

P #104 has 29 px at y1256–1285 before the footer. T has 15 repeated preview slivers at y1367–1392 and a 14 px Settings remnant. F has three 19 px podcast fragments (#630/634/636) and two Search remnants (#580/735) with expanded bounds y1361–1478 but only 11 px above the IME. Offscreen focusability merits a live pass. I counted none as proven missing labels.

Transport buttons carry their own names. Rows for Add have a checked Default parent and radio child, Volume boost is checkable and off, F7 uses checked rows and tabs use selected. Playback Position is a ProgressBar. **Position** in #205/439/679 is a generic non-clickable, non-focusable View in this dump with heights 116/88/107 px (about 44 dp). `PlayerPresentation.kt:440–468` uses Material Slider, minimum 48 dp, a time state description and a duration range. The dump cannot establish the physical hit region, announced adjustable value or keyboard operation. I leave AX-01 N/O for that uncertainty, without charging a blocker. The fraction is visually separate from spoken identity. Mini queue and Entries expose remaining counts, not the exact same ordinal.

**Pixels.** I sampled recurring solid sRGB ink and the actual adjacent fills in original PNG crops, linearized the channels and used (lighter luminance + .05)/(darker + .05). Thresholds are 4.5 for text and 3 for large text and required non-text. I excluded antialias fringes, disabled controls and decorative dividers. No measured required pair missed. This is a sample across states, not certification of every backdrop.

| Source and element | Rendered colors and ratio |
|---|---|
| feedback 06 → 07 → 08, all three | Keeps Entries on #faf8ff changes #46464f **8.86** → #1b1b21 **16.27** → **8.86**. Focused Entries #2b50c8 on #e5e7f9 **5.55** → #002781 on #e1e3f2 **10.25** → **5.55**. Bounds unchanged. Confirms the light contrast listener in MainActivity.kt:234–250. Dark plus high contrast N/O. |
| feedback 01, 03–04, 14 | Inline #ba1a1a on #faf8ff **6.13**. Snackbar #f2f0fa and action #b8c4ff on #303038 **11.60** and **7.71**. |
| feedback 11a, 12-dark-next, 12-dark-tab, 13-large-next | Find Episodes ring #171b2c on #cacde4 **10.87**, #dfe1f9 on #535669 **5.61**. Timeline ring on dark #232530 **8.98**, enlarged light **5.55**. Visible shape as well as tint. |
| sim 15-expanded, emulator player 02 and dark 02 | Light track #777680 and thumb #2b50c8 on #f4f3fc **4.07/6.18**. Dark #918f9a and #b8c4ff on #1a1b23 **5.39/10.11**. Play glyph on fill **6.81/7.70**. |
| F1, F7, hover | Current Entry **5.97** light and **10.03** dark. Selected title/metadata on #dfe1f9 **13.28/7.24**. Elapsed #2b50c8 **5.28**, track core #666672 **4.39**, P's blended #7d7d8b **3.14**. Hovered T/F play icon **11.99**. |
| player 01, large 07, fallback 1/2 | Queue fraction #f2f0fa on opaque #303038 **11.60**. Missing cover #171b2c on #dfe1f9 **13.24**. Its small size is the problem. |

**Type and geometry.** `MainActivity.kt:213–230` uses system roles including 17/24 titles, 14/21 metadata and 12/18 annotations. Getting started three representative full help lines measure 47/46/51 characters P and F, 67/73/82 T, means 48/74 with 150% nominal leading. On P, 200% Episode goes from four actions in a line to two pairs. Normal primary transport is 294×231, 224×176, 273×215 px respectively, about 112×88 dp. Adjacent list actions are 126/96/117 px squares, exactly 48 dp. Regular T Name spans 1120 px, or 560 dp. T and F directory/detail headings share y84 and y179 respectively in emulator F8. Unequal art and transport tops reflect centering, not misaligned peer headings.

**Test scope and risk.** Each tests.txt shows five UiStability tests and one SheetFeedback pass. I inspected the assertions. UiStability checks distinct 48 dp Compose targets at 1×/2×, independently focusable, named Android Button leaves including changing transport states, and fixed row geometry on first progress. It isolates the row from the shell that moved on T. SheetFeedback checks light 1× options, Undo above Done, action execution and deferred background feedback. The 12 supplied local XML suites total 108 tests with zero errors, skips or failures. AdaptiveLayoutTest's 57 include simulated pane partitions, live resize with selected Episode, hinge-side inequalities, menu grouping, stationary tablet transport, duplicate correction, tab focus and sampled button rings. These support the code paths. They do not demonstrate real hinge feel or end-to-end latency.

- `SearchScreen.kt:39–89` updates field state immediately, debounces nonempty lookup by 150 ms, keys effects on query/revision/submit and reads on IO. Old rows can remain actionable while a new query is pending. The run never catches a wrong selection. Keep the current field responsive and test a delayed first query followed by a second and an immediate tap before changing behavior.
- `PodListScreens.kt:80–84,158–168` saves browsing context and reads screen data on IO. `FormDraftState.kt` checkpoints and clears only matching submissions. `HistoryActions.kt:71–120` serializes reversal, checks session and expected step, flushes and reloads drafts. Rapid overlapping edits, slow flushes and stale restore remain risks, without observed data loss. `EntryDragging.kt` keys rows by Episode, indexes positions and uses a 64 dp edge zone. The 16 ms drag loop is not a measured rendering cadence.
- `PlayerPresentation.kt:104–110` collects latest feedback. `SheetFeedback.kt` routes to the visible sheet and `SubscriptionRefreshStatus.kt:68–105` reserves a 48 dp slot and suppresses the matching toolbar action while the snackbar owns it. This explains the observed handoff. Two rapid unrelated messages could replace one another. That race is untested.

## Cross-screen inventory

Observed states across the strips. A dash means none shown. Ordinary ink is near-black in light and off-white in dark. Secondary hints use muted ink. Blue includes its pale dark-mode equivalent. **Snack** means inverse bottom snackbar above navigation with a pale action at the trailing edge in light. **History** means that action while visible, then the same operation in a reserved top trailing icon slot, in the detail when open. **T status** means neutral connection text with blue Try again below the app bar. **Form** means blue filled commit trailing in the footer with Discard draft beside it.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | Opens Views | — | — | — | — | — | Centered filled Start on this device, outlined Connect, then Check and connect below field | Sync optional below choices, HTTPS example by field |
| Local Views | Hide removes guide | — | — | — | T/F no subscriptions + Add podcasts after Hide | — | Tonal Add podcasts under steps, Hide upper right | Numbered guide above P list or in T/F detail |
| Views / results | Count above list | T status at setup | — | Appearance history in sim | T/F No matches + blue Edit this View, Latest Episodes below | — | Choose View, trailing Add and Play | Condition summary below name |
| Library / Add podcasts | — | — | — | — | No Subscriptions yet + tonal Add podcasts | — | Trailing plus, then field search icon | Name and feed example under input |
| Podcast / selection | Green checked subscription, top count on selection | — | — | — | — | — | Row Add/Play, contextual selection commands | Show podcast details above scoped field |
| Episode / menu | — | — | — | — | — | — | Blue Play now above Add/Mark Played/Star/Download, overflow includes Download and Share Episode | Show notes and Playlist position below |
| Add to a Playlist | — | — | Radio destination, blue checked Default | — | — | — | Tonal Play next/last bottom trailing | Episode under heading, Active Playlist by name |
| Playlist directory / Entries | Current Entry or Now Playing stripe and time | T status twice in detail layout | — | History | No Entries + tonal Find Episodes | — | Trailing Play/Pause + actions, Switch Playlist above nested queue | Count and clearing rule under title |
| History / Listening Timeline | — | — | — | — | No History yet + Show Entries | — | Show Entries or choose listening moment | Rewind consequences above events |
| Mini / expanded / Sleep | Transport glyph and elapsed change | — | Immediate preset or custom minutes | — | Initials replace absent art | — | Central Play/Pause, then bottom trailing Start timer | Date, remaining time, Entries count |
| Library Search | Count under query | — | — | — | No Episodes match + Clear search on cover | — | Field clear, Save as a View below | Scope stays in label |
| New View | Match count in footer | — | — | — | — | — | Form, Create View | Conditions stay until creation |
| New Playlist / Outdoors | Snack Created, Moved to Trash, Restored + quoted name | Red duplicate under Name | — | History, Undo → Redo → Undo | New Playlist has Find Episodes | — | Form, Create Playlist | Disabled commit with specific conflict |
| Settings / stats / Help | Updated Appearance history in sim | — | — | History | — | — | Grouped rows, Done on shortcut sheet | Defaults, stats summary, Getting started and shortcut reference |

**Mismatches.** The T error appears once on the Views preview (#469) and twice for the same connection in the two-pane Playlist (#408), then takes both rows’ space away (#409). This counts once against stability. The same Episode's Download is offered twice (#42–43, 276–277, 512–513). That is command redundancy, separate from status placement. The shorter visible Timeline at 200%, inline validation versus global sync feedback, and snackbar-to-toolbar reversal each have a clear reason. I found no contradictory success/error colors, duplicate active Redo or disappearing guide during entry.

## Checklist

All 81 core IDs. The table gives P in full. T and F inherit each verdict except the explicit changes below. Passes are scoped to the sampled flows and the specified code evidence. N/O means unknown and stays in the denominator. N/A excludes an absent feature. No Mac or web addenda and no generation or agent features apply.

| Group | Pass | Fail | N/O | N/A | Evidence or limit |
|---|---|---|---|---|---|
| FLOW | FLOW-01, FLOW-02, FLOW-04, FLOW-05, FLOW-06, FLOW-07 | — | FLOW-03 | — | F1–F10 above. F5/10 focus holds, validation and Undo stay visible, guide hides explicitly, creation actions trail. P editor footer and landscape field/actions align by row. T overrides 01. |
| KEY | KEY-04, KEY-08 | — | KEY-01, KEY-06, KEY-07 | — | 04 rings and forward/reverse order, 08 shortcut reference and editing exception. Full traps, other layouts and scroll keys untested. |
| DLG | DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | — | DLG-04, DLG-05 | — | Inline errors and reversible feedback. IncomingContent.kt uses “Show download progress?”, reason, Continue and Not now. Sheets use Back/dismiss and one completion path. Source-anchored overflow and Switch menus dismiss cleanly. Esc and destructive defaults unprobed. |
| CTRL | CTRL-03, CTRL-04, CTRL-06, CTRL-07 | — | CTRL-05, CTRL-08 | CTRL-02 | No checkbox hierarchy. Persistent Name, server, search and Minutes labels, bounded widths, local duplicate handling. Related menus leave Play, Add and Edit exposed. Distinct Library and podcast scope. Press frames and long operations unknown. |
| LIST | LIST-02, LIST-06 | — | LIST-03, LIST-05, LIST-07 | LIST-01, LIST-04 | No columnar rows or headings. Contextual headings, active tab and choice radio visible. Sort changes, expansion persistence and list arrow operation untested. |
| DATA | DATA-01, DATA-05 | — | DATA-04, DATA-06 | — | Weekend and Outdoors, F10 visible restoration. Multiple independent undo steps and relaunch at a chosen list offset untested. |
| DRAG | DRAG-01, DRAG-03 | — | DRAG-05, DRAG-06 | — | EntryDragging.kt:165–201, menu Move up/down and AppModel.kt:246–276 show drag plus equivalent commands and recorded inverse on success. Drag cues, autoscroll and failure recovery in motion unverified. |
| PTR | — | — | PTR-03, PTR-04 | — | Hover tint and menu on T/F, tooltip semantics in tests. No full cursor/gesture or tooltip run. |
| APPEAR | APPEAR-04, APPEAR-09, APPEAR-10 | — | APPEAR-03, APPEAR-05, APPEAR-11 | — | Sampled pixels above. Coherent symbols, tonal boundaries and outlined menus. Combined dark preference, reduced motion and intermediate loading frames unknown. |
| TYPE | TYPE-02, TYPE-05, TYPE-06, TYPE-07, TYPE-08 | TYPE-03 | — | — | System family and weights, guide and player measurements, wrapping and hierarchy, short initials, curly quotes and proper minus sign. 03 minor below. |
| COPY | COPY-01, COPY-02, COPY-03, COPY-04 | — | — | COPY-05 | Specific Play next/last, Edit this View, field-local duplicate and retry, empty routes, consistent domain capitalization. No generated content. |
| AX | AX-02 | — | AX-01, AX-04, AX-05 | — | Labels, stripe, check, selection count, duration and explicit errors supplement color. Slider role/value, assistive execution and actual audio equivalents unresolved. |
| START | START-02, START-03, START-04, START-05, START-06 | — | START-01 | START-07 | Promptness unknown. Hide, Help and database-backed reopening in GettingStarted.kt and ScreenActions.kt:153–157. Download-scoped permission request and specific reason in AndroidDownloads.kt:116–120, AppModel.kt:129–134 and IncomingContent.kt. Local setup works unauthenticated. No account creation. |
| EDIT | — | — | EDIT-02, EDIT-05 | — | Ctrl+A works in both scopes. Clipboard, deletion and URL representations untested. |
| WIN | WIN-03 | — | — | — | Observed rotations, IME and window states above. Partial scroll rows have continuation. |
| TOOL | TOOL-06 | — | — | — | Collapsed player reopens from named artwork, guide recoverable in Settings. |
| SIDE | — | — | — | SIDE-03, SIDE-04 | No user-hideable sidebar. P has no simultaneous navigation/detail panes. T/F override 04. |
| SET | SET-01 | — | — | — | Global defaults in Settings, podcast sliders, Playlist pencil and local player actions. |
| RESP | — | — | RESP-01, RESP-02 | — | No response-time samples. |
| FOOT | — | — | FOOT-02 | — | No long-list frame traces or release measurements. |

**Overrides.** T FLOW-01 fails, major, #408–410. T/F SIDE-04 passes, with selected stripe and checked directory item in Library → Episode, Views → results and Playlist → Entries, e.g. #276/284/410 and #512/520/650. Preview without an open detail does not require a fabricated selection. TYPE-03 fails, minor, on all three for the queue annotation and guide number fit below. No confirmed blocker.

| Target | Pass | Fail | N/O | N/A | Verified / applicable | Coverage |
|---|---:|---:|---:|---:|---:|---:|
| Phone | 44 | 1 | 29 | 7 | 45/74 | 60.8% |
| Tablet | 44 | 2 | 29 | 6 | 46/75 | 61.3% |
| Foldable | 45 | 1 | 29 | 6 | 46/75 | 61.3% |

## Platform fit

**Side by side.** No imported desktop or iOS navigation, gesture or command idiom stands out. The unusual constraint is identification by artwork. This costs more when several Entries share a cover than in a launcher where each icon has a persistent label. No current same-task Google phone capture is available in the given gallery. I used the available Android examples for comparable decisions, without inferring their dp or API versions.

- **P** Against Niagara `02-home-plum`, PodList’s Views shares a clean leading edge but manages two more levels of descriptive text and persistent transport. Against BuzzKill `01-pick-action-top`, PodList’s Add choices stay compact with a selected radio and paired actions. BuzzKill explains the consequence next to each name more explicitly. Sol measured its Cooldown description at 5.20:1. PodList's normal muted text sample is 8.86:1.
- **T** Calendar `02-week-with-month-pane` gives roughly 69% to the week (Sol, May 2024 reference). PodList keeps directory context with the 560 dp inner measure. It gives up some horizontal utilization to protect line length. Solid Explorer `02-view-options-panel` bounds the tool but obscures files. PodList replaces art with Entries while leaving transport fully usable, a better trade for listening.
- **F** Calendar `01-month-with-event-detail` gives both sides about 46% (Sol, October 2025 reference). PodList preserves an explicit stripe on the controlling row and wraps titles. At 200% it pays in visible rows, especially with status repeated in both panes. A real separating boundary takes precedence over flat proportions.

Verdicts describe demonstrated parts of each signal. Unverified clauses remain open. Native and Adapted are both positive verdicts.

| Signal | P | T | F | Specific basis |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | Three labeled peers, inner Up and contextual actions. P landscape and T/F wide use rails, compact windows restore a bar. |
| L2 Visual language | Adapted | Adapted | Adapted | Consistent Material sheets, radio rows, menu edges, green subscription check and blue transport. Related queue glyphs need more discrimination at mini size. |
| L3 Density, text, frame | Adapted | Adapted | Adapted | 48 dp commands, 12 sp minimum body annotation, measured insets and IME gaps. P two-pair wrap, T bounded footer, F large cover. Tiny fixed artwork fraction and unverified slider hit area limit confidence. |
| B1 System navigation | Adapted | Adapted | Adapted | Actual Back through field, Add, menu, detail and nested queue. PlayerPresentation.kt:202 consumes predictive progress. Stacked tabletop uses BackHandler in AdaptiveFrame.kt:155. Gesture animation and cancellation untested. |
| B2 Preferences and access | Adapted | Adapted | Adapted | System dark, enlarged text, reversible contrast and distinct named actions in each profile. Artwork text exception. Spoken output and alternate language behavior unknown. |
| B3 System surfaces and lifecycle | Native | Native | Native | F9 process replacement, local entry without permissions. Sharing.kt uses ACTION_SEND chooser, AndroidDownloads.kt creates downloads channel, contextual notification rationale. Chooser and OS prompt execution unobserved. |
| L4 Window | — | Native | Adapted | T 1280 dp list/detail, 800 dp rail, 388 dp single column. F inner two panes, directory narrows for large text. Bounded Sleep and Add. |
| B4 Input parity | — | Adapted | Adapted | Both show focus, shortcut effects, hover and a secondary-click menu. No attachment, pointer zoom or stylus run. |
| B5 Windowing and transfer | — | Adapted | N/O | T actual freeform transition and return, retained current selection, internal move paths. No external drop or caption manipulation. F posture changes alone cannot settle independent desktop resizing. |
| B6 Connected displays | — | N/O | N/O | No external display move. |
| L5 Fold-aware layout | — | — | Adapted | Measured book and tabletop gaps, lower toolbar and independent scrolling. |
| B7 Continuity | — | — | Adapted | Running media, selected podcast, Weekend and restored window survive. Exact offset across a fold in a long list unknown. |
| B8 Cover and inner | — | — | Native | Full compact task on 443 dp cover, appropriate nav, dark, 200% and Search, expanded context restored inside. |

## Scores

Strong is 7.0–8.9, Competent 5.0–6.9. The scores below use Strong unless noted. I reserved Exemplary for evidence of comparable finish throughout a task. Stability is reported in light 100%, dark 100%, light 200% order. It covers observed transitions, with no credit for unmeasured timing. Platform fit weights behavior twice and rounds to one decimal. N/O carries no cap. Overall is a separate judgment after applying the lowest-category +2 limit.

### Android phone

| Category | Score | Evidence and limiting factor | Principle |
|---|---:|---|---|
| Typography | 8.0 | Clear title, podcast and metadata roles at both sizes. Fraction and guide numerals fall outside that care. | Hierarchy, accessibility |
| Hierarchy | 8.3 | Filled Play now leads the four quieter actions. The mini transport competes slightly with Resume on the same Episode. | Content first |
| Spacing & density | 8.1 | Stable 16 dp margins and 48 dp trailing pitch. The enlarged guide pushes its first executable step below the fold. | Craft |
| Color & contrast | 8.6 | Blue, check, stripe and explicit text work across both themes. Some hierarchy relies on very faint dividers. | Color restraint |
| Iconography | 7.8 | Skip numbers and familiar filled/outline destinations work. The mini queue glyph is close to the Playlists symbol and its count is small. | Conventions |
| Consistency & polish | 8.3 | **Stability 8.6 / 8.5 / 8.2**. F1 #174–176, dark #79–83, large #150–154 hold row and mini. F10 reserves validation and history space. Minor numerical fit issues remain. | Stability |
| Clarity | 7.7 | Explicit empty routes and duplicate name. Identifying another Episode of the same show from art, date and fraction takes work. | Plain language |
| Platform fit | 8.3 | Looks 8.6, Behaves 8.2. Bar, landscape rail, IME-aware editor, Back and genuine draft recovery. Slider access and full keyboard route unresolved. | Conventions |
| Interaction & feedback | 8.3 | Search and correction keep focus, Undo stays actionable, shortcuts change playback. Limited evidence for longer chains or delayed results. | Forgiveness, feedback |
| **Overall** | **8.1** | Fast to scan and straightforward to control. Player identity limits Clarity to 7.7, ceiling 9.7. Strong stability allows 8.9 for polish. Minor TYPE-03 has no numerical cap. | Task success, character |

### Android tablet

| Category | Score | Evidence and limiting factor | Principle |
|---|---:|---|---|
| Typography | 8.2 | Bounded reading measure, six short View results and aligned labels. Tiny fixed position survives unchanged beside large type. | Hierarchy |
| Hierarchy | 7.8 | Selected parent and adjacent Episode make context obvious. Simultaneous retries create two apparent problems. | Content first |
| Spacing & density | 8.2 | A full-width app with bounded controls and persistent transport. Sparse directory leaves a broad quiet area beside short details. | Craft |
| Color & contrast | 8.5 | Clear accent and focus readings. Duplicate status uses the same quiet ink as ordinary metadata. | Accessibility |
| Iconography | 8.0 | Sliders distinguish podcast settings from app gear. Multiple neighboring overflow commands depend on pane context. | Conventions |
| Consistency & polish | **6.9** | **Stability 6.0 / 8.5 / 8.4**. Competent in light due to #408–410 and duplicated status. #315–319 and #384–388 hold. FLOW-01 major limits light stability to 6.9 and its band limits polish to 6.9. | Stability |
| Clarity | 7.9 | Separate Latest Episodes and no-match heading, visible switch counts. Two Try again actions fail to distinguish scope. | Plain language |
| Platform fit | 8.5 | Looks 8.7, Behaves 8.4. Real compact freeform and return, portrait reflow, right-click and Tab. External transfer and caption behavior open. | Conventions |
| Interaction & feedback | 8.1 | Strong sheet recovery and toolbar handoff, simultaneous queue and transport. Status competes with the action being followed. | Feedback, user control |
| **Overall** | **7.7** | The best simultaneous queue and player, with the one observed main-task jump. Limiter is capped polish 6.9, ceiling 8.9. This matters even though the connection failure itself is unexplained. | Task success, stability |

### Android foldable

| Category | Score | Evidence and limiting factor | Principle |
|---|---:|---|---|
| Typography | 8.0 | Long titles wrap across inner and cover. Full semantic tab name survives shortening. Fixed fraction and large guide numerals lag. | Accessibility |
| Hierarchy | 8.1 | Book and tabletop clearly divide art and transport. Active Playlist policy repeats across two columns on enlarged flat inner. | Content first |
| Spacing & density | 7.8 | Excellent hinge separation, useful compact cover. #624 spends three lines on the selected row’s summary and two more on the same information at right. | Craft |
| Color & contrast | 8.6 | Repeated accent has distinct shape cues across panes, dark cover and selected rows. Quiet secondary surface boundaries. | Color restraint |
| Iconography | 7.9 | Search survives as a recognizable button in short tabletop. The small queue and destination symbols are similar on cover. | Conventions |
| Consistency & polish | 8.4 | **Stability 8.6 / 8.5 / 8.2**. #648–650, #555–559 and #624–628 hold. #695–696 scroll below a fixed header. Large queue changes layout intentionally. Guide number fit limits finish. | Stability |
| Clarity | 7.9 | Explicit active row, zero-result recovery and two scope labels. Cover identity and repeated policy text cost scanning time. | Discoverability |
| Platform fit | 8.6 | Looks 8.7, Behaves 8.6. Independent tabletop content, book partition, cover and return preserve the task. No physical or external-display evidence. | Conventions |
| Interaction & feedback | 8.5 | Media clock, draft and query carry across changes, with independent shortcuts and feedback. Long-list offset continuity still open. | User control |
| **Overall** | **8.3** | Particularly useful across actual posture changes. Enlarged inner density limits it most at 7.8, ceiling 9.8. Strong stability allows 8.9 for polish. Minor TYPE-03 imposes no cap. | Task success, adaptation |

## Ranked findings and next step

1. **Major · T · FLOW-01, stability.** `tablet/light/11-f1-02-queue.png → 12-f1-03-playing.png → 12b-f1-paused.png`. Both retry rows disappear and take 96 px each out of their respective columns. Someone reaching back to the same spot after Play can miss Pause. `PodListScreens.kt:319–352` conditionally inserts a live region into each scaffold’s measured top bar. A single global status is being laid out twice. Give connection status one window-level owner. On recovery, keep its occupied space stable for that screen, for example by replacing the notice with a brief connected state and reclaiming space on the next deliberate navigation. Also prevent shifts on first appearance by using space reserved in existing chrome. Avoid covering the first row or stacking a second snackbar over Undo.
2. **Minor · all · TYPE-03, legibility.** `player/01-f4-01-base.png` vs `large/07-f4-07-mini.png`, `fold/probes/11b-cover-large.png` and `fallback/target/1-mini.png`, `2-mini.png`. P/T/F fraction ink is about 22/17/20 px high at both scales. Missing-cover ink is about 20/15/19 px at normal. `ArtworkImage.kt:493–525` fixes font scale at 1 and derives letters from tile size. On a 48 dp tile the five-character marker gets 11.04 sp with art or 10.08 sp without it, shrinking further with longer counts. This is meaningful position information even though the artwork is decorative. Use a compact “1/4” at a minimum 12 sp, move it beside the tile when scaled, and include the ordinal in the existing accessible action. Keep one focus stop and retain the artwork-first treatment.
3. **Minor · all · same TYPE-03 verdict, craft.** `probes/20-local-start.png → 20a-guide-large.png`. The last dark pixel of all nine enlarged numerals reaches the last row of its box. At normal scale there are 9/7/8 px below the ink in the respective XML text boxes. In P #225 the first numeral reaches y782 in [720,783). It reads bottom-heavy and the 2 runs into the circle edge. No lost step instruction. `GettingStarted.kt` fixes the circular box at 24 dp while labelMedium grows. Size the circle to the measured line with a 24 dp floor and vertical breathing room, aligned to the first heading line. Do not freeze the text scale.
4. **Design opportunity · F · density and hierarchy.** `fold/large/10-f1-01-playlists.png` and `fold/probes/11b-cover-large.png`. The flat inner shows “Active Playlist · 4 Entries · Clear on Played” twice in five lines. The 288 dp directory preference in `AdaptiveFrame.kt:174–183` helps detail width but the same full summary is composed on both sides. On a selected row with its own detail already visible, keep the active marker and count and let detail carry the policy. Keep the full summary on cover and in unselected rows. This is a preference, with no clipping failure.
5. **Design opportunity · all · discoverable commands.** `sim/target/light/32-episode.png → 33-menu.png`. One of two menu commands repeats Download from the four visible actions. `PodListScreens.kt:811–835,860–875` renders it in both places. Consider using a single direct Share Episode icon in that toolbar slot while the whole action grid is visible. Preserve access to download status and cancellation after scrolling. Verify the simpler toolbar actually saves a decision before adopting it.

### Highest-impact side-by-side trials

| Target | First change and nearby precedent | A better result would show | Regression to guard against |
|---|---|---|---|
| P | Make position readable beside unchanged art, following TYPO-07 on enlargement. Repeat the same show twice and remove both covers. | A listener can distinguish 1/4 from 2/4 at either size without opening Entries. Clarity and typography improve. Check the spoken ordinal once. | Keep transport order, the 48 dp targets, progress line, blue accent and no visible names. Check 100/120 as well as 1/4. |
| T | Fix status ownership before aesthetics, following POLISH-09 on reserving feedback space. Inject loss and recovery while the same row is current. | A single reachable retry. First and second actions, tabs and directory remain within 2 dp before, during and after recovery. Consistency can leave the Competent cap if the failure clears. | Preserve row capacity, focus, audible status and Undo at 388 and 1280 dp. Do not reserve a permanent blank full-width band. |
| F | Shorten only the repeated selected-row summary, following SPACE-04 and Calendar’s context/detail trade. | Compare #624 at 200% with the same three Playlists. Recover at least one directory line, show more of Workshop and preserve the right-hand queue and selected stripe. | Keep policy discoverable, touch targets unchanged, physical fold partition honored and full information on cover. |

No imported-platform anti-pattern explains the measured shift. The closest concrete comparison is POLISH-09. The snackbar handoff avoids the guide’s “Toast-and-vanish” failure. All trials retain the four fixed owner decisions. No change, recapture or post-change score is claimed.

**Evidence most likely to change the grades** is a live TalkBack and keyboard seek test including clipped rows, synchronized network recovery and rapid edits, a multi-step Undo/Redo run with reordered Entries, and physical fold and connected-display testing. Release footprint, long-list frame times, actual audio and real-world artwork remain ungraded.
