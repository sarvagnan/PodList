| Calibration, scored before PodList | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings.png | 9.1 | 9.3 | 9.1 | 7.8 | 8.6 | 8.9 | 8.8 |
| BBEdit · 30-settings-menus-and-shortcuts.png | 7.4 | 7.6 | 8.0 | 6.8 | 6.1 | 7.3 | 7.4 |

Things gets a whole project across with blue section headings, a roughly 56 px / 28 pt task rhythm and concrete tutorial verbs. The pale checks and trial text are its weak points. BBEdit aligns two very different lists, roughly 40 px command pitch against 80 px sidebar pitch. It gives up some recognition to crowded pictorial icons, shortened names and faint “click to set” text. These are visual anchors only.

# PodList Android · round 21 · independent audit

## Frame

**Task** — Find an Episode, put it in the right Playlist position, start or resume playback, and return to browsing without losing one's place.  
**Target** — Native Android phone P, tablet T and book foldable F. Each is judged at the window size in use.  
**Era** — Current Kotlin/Compose debug 0.1.0, working tree based on 4fd683e0, same APK 7de9d2b5…0ece8b0, compile 37.2 / target 37 / min 34, BOM 2026.09.00, Material 3 1.4.0. Android 17 API 37 APKsim for flat visual states and Android 16 API 36 Google APIs x86_64 SwiftShader emulators for platform behavior. English, light and dark 100%, light 200% system font.  
**Posture** — Sovereign for browsing and queue work, transient for transport, background while listening. The repeated glance from Episode to action matters more than maximum rows.  
**Audience** — Perpetual intermediate, with a real first-use burden around View, Playlist, Entry and local versus server.  
**Nearest exemplar** — Things for readable repeated actions and reversible work. BBEdit is useful for judging the denser editor and shortcut discovery. Android sets the conventions.  
**Character and owner decisions** — Preserve the three equal independent Views / Playlists / Library stacks, “View”, PodList blue and artwork-led mini and expanded players without visible podcast or Episode names. Also preserve the inline action pairs and the queue's narrow cursor stripe with a written state. See `docs/design/android.md`.

**Verdict.** The strongest moment is starting a different Entry and seeing its state, artwork and transport change together. The clearest limits are the rotated phone editor, the tablet's player queue and how little of a podcast is left below the fold in tabletop. The strongest evidence of resilience is recovery of a focused draft in a new process on all three devices.

## Flows and evidence

All paths below are under `podlist-grading/android-21-review/` unless otherwise indicated. S denotes an observed still, R a recorded sequence with input/log evidence, C current code or assertions. I reviewed all **589 PNGs** in labeled contact sheets, revisited individual frames and crops for detail, and screened their 589 paired trees. This was not a native-resolution inspection of every pixel. Tree-only findings are numerical bounds, class/state/name counts and focus flags. No layout was graded from a tree alone. I checked the four manifest digests against the brief and every listed file against its manifest, with zero differences across 365 / 268 / 270 / 286 entries in sim / P / T / F.

### Exact image index

Use the following filename prefixes with `inventory.tsv`. Ranges include both endpoints and each prefix selects its full PNG name. The same prefixes in different folders identify different actions.

| Root | Inspected PNGs |
|---|---|
| `sim/{phone,tablet,fold}/` · 59 each | `setup/01–03`, both `light/` and `dark/` 00, 10–20, 30–38, 40–44, 50–51 |
| Each of `phone/`, `tablet/`, `fold/` | `setup/01–03`, `light/` 00, 10–12, 30–38, 40–44, 50–51, `player/01–07`, both `dark/` and `large/` 01–07, 10, 12–15, 20–28, 30–33, `editing/` 00, 02–07, 10–15, 20–26, `lifecycle/00–03` |
| P · 134 emulator pairs total | `behaviour/00–10`, `probes/` 00, 06, 20–24, `repeat/00–11` |
| T · 135 emulator pairs total | `behaviour/00–10`, 11-hover, 11-right, `probes/` 00–12, 20–24 |
| F · 143 emulator pairs total | `behaviour/` 00–02, 03-0 through 03-3, 05–06, 07-0 through 07-3, 09, 10, 11-hover, 11-right, `probes/` 00–12, 01b, 01c, 05a, 05b, 20–24 |

**Runtime choice.** For each of the 36 reference frames I matched the named rectangles in `comparison.tsv` to Compose JSON and UI Automator XML and divided the largest absolute edge difference by density. For the 31 anchors per target the maximum was P 0.381 dp, T 0, F 0.410 dp. For example P setup/03 New this week starts at (42,346) versus (42,345). No missing anchor or difference above 2 dp. I used all 177 visual rows for settled content. The 36 references and 129 controls do not get a second visual vote. The other 247 emulator frames and actual platform sequences supply behavior, edges, scale and state. No layout fallback was warranted. Differences in input, focus, clock, start state and in-app Appearance Undo are explained below. No cross-runtime before/after pair, simulated system bar or simulated hinge was used to establish behavior.

**Geometry.** From each `run-info.txt`, frame sizes, rotation and logs. P Pixel 7 1080 × 2400 at 420 dpi, 2.625 px/dp, 411 × 914 dp compact → 914 × 411 expanded but short. T Pixel Tablet 2560 × 1600 at 320, 2 px/dp, 1280 × 800 → 800 × 1280 medium and an actual 388 × 690 compact window. F Pixel 9 Pro Fold 2076 × 2152 at 390, 2.4375 px/dp, 852 × 883 expanded, landscape 883 × 852 and 1080 × 2424 cover at 390, 443 × 994 compact. One isolated regular Boat VM per emulator. The shared small VM's APKsim runs are flat. Dimensions are rounded, calculations use physical px and exact densities.

### What happened

Inputs are `input/capture.py`, `cap.py`, `tour.py`, `matrix.py`, `extras.py`, `probes.py`, `repeat.py`, `lifecycle.py` and the local replay in `fixture.py`. I used each profile's setup, tour, matrix, editing, probe and lifecycle records and the phone repeat log. The following strips apply to all three targets unless qualified.

| Strip | Observations and boundaries |
|---|---|
| Setup 01-welcome → 02-server → 03-first, local probes/20–24 | Start on this device leads to Getting started with Hide. The alternative explains HTTPS and private network access. The populated profile starts with three named Views. The new local profile has no Subscriptions and Default has 0 Entries. Back at 22→23 dismisses the keyboard and leaves Add podcasts and its field intact. |
| F1 · sim light and dark 10-playlists → 11-queue → 12-actions → 13-return → 14-paused. Emulator light/10–12, dark and large/10,12–15 | Four Entries, explicit Move up / Move down alternatives. Light emulator Play from here moves Current Entry from Market Hours in row two to Deep Field in row one, “Now playing”, Pause and three next. No stable light 13 on any profile. Dark and large already have Default open at 10. 13→14→15 shows Play → Pause → Play. Sim dark inherits playback state. |
| F2 · sim 30-library → 31-podcast → 32-episode → 33-menu → 34–35 → 36-add → 37–38, emulator light/30–38 and dark, large/20–28 | Stream → Deep Field → The quiet edge of the solar system. Back restores the podcast and Add opens the destination and position sheet. P light 33 opens Download / Share Episode. T and F light 33 show Refresh all feeds. The first match in tour.py is Library. Sim uses the last match, as do dark and large 23, yielding the Episode menu. Different taps explain the result. Dark P 21 has Search Episodes focused with IME, T and F do not. Sim dark 31 also has focus on P only. |
| F3 · sim and emulator light/40–44, sim dark/40–44, emulator dark and large/30–32 | Under 30 minutes shows 6 Episodes, shortest first. 42 offers the same choices for Inflation, explained with sandwiches as F2 does for the selected Episode. Back restores list and directory. The shorter emulator strips stop at View and return. Neither flow proves a committed Add. |
| F4 · sim 15-expanded → 16-sleep → 17-return → 18-entries → 19-player → 20-mini. Emulator player, dark and large/01–07 | Paused player → Sleep with 30 minutes, End of Episode and Start timer → player → Switch Playlist and Entries → player → mini. Back unwinds one layer. No timer started, no switch made. The elapsed/remaining discrepancy is quantified below. |
| Settings · sim 50–51, editing/00,02–07 | Playback defaults and Subscription override explanation, Listening stats with time, finished count and streak, Back to Settings then Views. New View has Name, editable conditions, match count, Discard draft and Create View. The editor is left without committing. |
| F5 · editing/10–15 | Search the Library, 15 Episodes → “quiet”, 1 Episode and Save as a View → IME down → detail → same query/result → Views. The field is focused while typing. It does not summon the IME again on detail return. |
| F6 · editing/20–26 | New Playlist → “Weekend” → rotation 1 on P/T or cover on F → original layout → reopen. Text and focus survive. P 24 clips the label. The three extra.log files still show PIDs 4787, 4909, 5021 after the kill request. This is background return only. |
| F7 · P repeat/02–06, T/F probes/01–05 | Long press → 1 selected → Ctrl+A → 5 selected with checked rows and bottom Add, Mark Played, Star, Download → Back exits selection → scroll. Bottom navigation yields on P. Wide rails keep their footprint and become disabled. P probes/00 and 06 stayed in the draft editor. T/F probes/06 also show Weekend alongside the directory. |
| F8 · P repeat/08–11, T/F probes/07–10 | Entries → “No History yet” with Show Entries → dated Listening Timeline and a preview-before-Rewind explanation → Entries. A listening event can exist without a completed Episode. Rewind itself is untested. |
| F9 · lifecycle/00–03 | Fresh local “Outdoors” draft returns to New Playlist, value and focus intact. In lifecycle.log before Home / after kill / after reopen P 10648 → none → 10858, T 11662 → none → 11931, F 12911 → none → 13145. This establishes process recovery for this draft only. |

### Stability measurements

Coordinates below are left/top or edges in px from the same emulator sequence, P / T / F in order. The tolerance is 2 dp. Measured core handles include heading, EditText, commit, Back, mini transport, tab and player. Deliberate route, posture, selection and keyboard changes are reported separately. There are no event timestamps to attribute a transient movement within 500 ms or rule out jumps between stills.

| Pairs and handle | Measurement |
|---|---|
| F5 10→11→12→14, F6 22→23→25 | Search and Name remain at (42,346) / (1236,208) / (1171,331). Create Playlist label remains at (742,586) / (2128,390) / (1758,553) as Discard draft appears. Back stays at (11,157) / (1212,64) / (1142,155). All deltas 0. F5 result text moves up 146 / 67 / 133 px when filtered, below the field. |
| F9 02→03 | Same field origins as F6, Δ0. F has a wider landscape field ending at 2113 in both frames. |
| F1 dark and large 13→14→15 | Mini transport Δ0 within each run. Dark (477,1967) / (1312,1414) / (1077,1926), large (477,1967) / (1342,1414) / (1114,1926). Default heading and first title also hold. In light 11→12 the tapped row button moves down 27 / 13 / 25 px as the written cursor moves to it. This is a direct selection reflow, timing unknown. The main transport doesn't move. |
| F2 light 31→35→37, F3 41→43 | Search Episodes returns at y 652 / 440 / 613 and first View result at y 517 / 347 / 491, Δ0. In T/F 32 both overflow buttons have the same top y 64 / 155. |
| F4 player/02→04→06 | Position starts at (37,1219) / (1428,537) / (1191,793). Play starts at (393,1451) / (1848,713) / (1470,1007). Both Δ0 through two returns. Large 03 and 26 Start timer and Play Last buttons bottom at 2295 / 1504 / 2035, clear of gesture edges. |

No proven unprompted core shift over tolerance or lost edit. Unobserved are delayed competing completions, asynchronous error arrivals, real production Undo after commit, working-state duration, timing and intermediate animation. Zero timed runs. Dark and enlarged strips do not cover all editing, freeform or posture combinations.

### Window, input and continuity evidence

- **P** · `behaviour/02→03-rotated→04` shows Pause at 2:25 → 2:31 → 2:38, rotation 0→1→0. Artwork and controls split, the short transport is 294 × 168 px (112 × 64 dp), then the stack returns. 06→07→08 keeps Deep Field in one pane with the compact title in landscape. At `editing/24-f6-03-rotated` the keyboard and short window expose the label cut detailed in finding 1.
- **T** · Same strips, rotation 0→1→0, Pause 2:41 → 2:48 → 2:55. Side-by-side becomes stacked and focused detail replaces dual panes while the rail remains. In `probes/10→11-window-request→12-full`, the log's task bounds (892,102)–(1668,1482) agree with the actual app window over the launcher. Back begins at (900,118), bottom destinations run from y1322 to 1482. Default, its cursor, tabs and transport survive both changes. No visible caption-button overlap in this window. No claim about a desktop with different decorations.
- **F** · `behaviour/02→03-0-book→03-1-tabletop→03-2-closed→03-3-flat` actually runs through rotations 0, 0, 3, 0, 2. Pause remains, 2:24 → 2:34 → 2:52 → 3:03 → 3:20. Book artwork x234–999 and seek x1093–2021 clear the x1038 split. Tabletop art y312–999, seek y1139–1246, final action ends y1649, navigation starts y1745 around the y1038 fold. Cover returns to a single stack with a bottom bar. The fold is used unusually well for playback.
- **F browsing** · Both `behaviour/07-0-book` and `07-1-tabletop` actually settled at rotation 1, stacked. 07-2 and 07-3 return to rotation 0 with the same podcast. For a true vertical split use `probes/01→01b-half-open→01c`, HALF_OPENED at rotation 0. The checked Deep Field row ends at x1038 instead of 1073, detail text starts at 1136. In `probes/05a→05b`, rotation 3, the directory ends at y1038. The lower scroll viewport is only y1204–1569. See finding 2. `probes/10→11-closed→12-opened` preserves Default and the current Entry, reopening in rotation 1. Continuity of an arbitrary scrolled row through every posture remains unproven.
- **Keyboard and pointer** · `behaviour/09→10` two Tab presses focus Back then Subscription settings on P with outline and tooltip, Views then Playlists on T/F. The latter two have a visible Play Now hover state at x2260–2356 / 1920–2037 in 11-hover. In 11-right the menu at the row offers Play Now, Add to a Playlist and Select Episode. This is meaningful input coverage, short of a complete keyboard route.
- **Corroboration** · Each `tests.txt` records 4 UiStabilityTest and 1 SheetFeedbackTest passes. The former checks own-node button names, role, focus and accessibility, mini playback variants including buffering/retry and opening artwork at normal and enlarged scale. The latter exercises a synthetic light sheet with queued background feedback and an actionable Undo above Done. It does not undo a recorded production edit. The 28 passing cases in `checks/TEST-app.podlist.AdaptiveLayoutTest.xml` exercise production adaptors against tracked rectangles, injected window sizes and synthetic folds. Assertions include selected e2 through live resize, no invented root selection, 592 dp bound, book separation, detail below an off-centre horizontal gap, fixed tabletop art through control scrolling and disabled rail without width loss. They establish constraints, not the number of real visible Episode rows.

### Accessibility, type and contrast

**Names and states.** I screened clickable nodes including disabled ones, considering non-interactive descendant text, hint and description without borrowing a separate focusable control's name. Counts are repeated instances, not unique actions.

| App nodes | P | T | F |
|---|---:|---:|---:|
| Emulator clickable / enabled | 1883 / 1876 | 2461 / 2448 | 2604 / 2590 |
| Emulator Button class / lacking own label | 1145 / 0 | 1441 / 0 | 1533 / 0 |
| Empty clickable subtrees / confirmed fully presented unnamed actions | 1 / 0 | 0 / 0 | 2 / 0 |
| Sim clickable / empty | 1146 / 0 | 1389 / 0 | 1389 / 0 |
| Enabled clickable rectangles under rounded 48 dp on an axis, emulator / sim | 30 / 20 | 60 / 24 | 51 / 24 |

The three empty fragments are P editing/06 next condition y1256–1285 at the list cut, F editing/10 third result starting y1174 in a viewport ending 1196, and F probes/05a Search Episodes beginning y1515 at the lower cut. Its label is present in 05b. Keep these as clipped exposure risks. Short clickable rectangles likewise occurred at viewport boundaries, e.g. P light/31 last Play y1826–1938. I found **zero confirmed undersized fully exposed clickable actions**. Representative Entry actions measure 126 / 96 / 117 px square, all 48 dp. The separate focusable SeekBar in player/02 reports only 116 / 88 / 107 px high (about 44 dp), with Position on a child. `PlayerPresentation.kt:354–370` requests 48 dp and a time state description. XML does not expose that full state or the touch expansion. Actual slider edge hits and spoken value remain N/O.

Mini artwork carries “Now Playing: Deep Field · The quiet edge of the solar system”. Expanded art carries the same identity, with a separate collapse button. Default is checked among radio choices in light/36, Volume boost is checkable in 50, Entries and the active destination are selected, F7 rows become checked with a visible count. `EditorComponents.kt:156,220,242–275` and `PodListScreens.kt:709` supply radio/switch roles, focus outline, icon semantics and merged row states where dumps sometimes say View. I count exposed labels and states, not a live TalkBack pass. Two different wide controls still announce the same generic action.

**Type.** System faces, mostly regular through semibold. `MainActivity.kt` has 12/18, 14/21 and 16/24 sp reading roles, 17/24 and 20/28 for emphasis. In sim setup/01–02 the first full lines of introduction, HTTPS help and server-local explanation run about 54, 53, 57 characters on P and 74, 68, 78 on T/F. Mean 55 and 73, with separate paragraph gaps. Long show notes remain untested. At 200% in large/10 the first title is 576 / 800 / 405 px wide and runs to 3 / 2 / 3 lines. The current row occupies 872/1027, 422/833 and 809/1043 px of list height. The visible part of Listening Timeline spans 362 / 465 / 207 px. It is a horizontal scroll edge on P and F, not proof of inaccessible words. At large/02 F switches to stacked controls as the rail grows. Large/22 gives labeled actions a second row.

**Color.** I sampled opaque foreground interiors and the actual adjacent backgrounds within rendered PNG bounds, converted sRGB channels to linear light and used (lighter luminance + .05) / (darker + .05). Thresholds 4.5:1 normal text, 3:1 large text and necessary non-text. Ratios are rounded. Samples below recur across devices, with the explicitly named state exceptions.

| Frame and role | Light | Dark |
|---|---|---|
| sim 11-queue, Joinery without screws | #1B1B21 on #FAF8FF, 16.27 | #E4E1E9 on #121318, 14.35 |
| sim 11, Current Entry metadata | #46464F on #EFEFFC, 8.19 | #C7C5D0 on #1A1C23, 9.99 |
| sim 11, current progress active / inactive against row | #2B50C8 5.97 / #777680 3.93 | #B8C4FF 10.03 / #918F9A 5.35 |
| sim 32, Play Now | white on #2B50C8, 6.81 | #002781 on #B8C4FF, 7.70 |
| sim 15, Sleep against player surface | #2B50C8 on #F4F3FC, 6.18 | #B8C4FF on #1A1B23, 10.10 |
| sim 36, Play Next | #171B2C on #DFE1F9, 13.24 | #DFE1F9 on #434659, 7.20 |

Large/10 title and Entry actions are 15.03:1 on the cursor row on all three. P behaviour/09 focus blue on #E4E2E8 is 5.30, T/F behaviour/10 blue on the rail is 6.46, and T/F 11-hover Play glyph on #D8D7DE is 11.99. Zero measured required-foreground misses. The light tinted row alone is weak, but the stripe, explicit state and checks carry selection. The 1.22:1 hover/focus wash is supplementary. High-contrast preferences, arbitrary artwork and unobserved error states are outside this sample.

## Cross-screen inventory

Entries describe the captured states. “None” means absent in those frames, without assuming the app lacks the state. Ordinary text is neutral on the local surface, blue means the appropriate light/dark primary, tonal means dark or light ink on a tinted control. **U** is the sim dark top-bar curved arrow, neutral icon labeled “Undo: Updated Appearance”, sometimes once per pane. The system appearance change does not create it.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / connect | Populated Views replaces form | None | Local or server, centre | None | Address label, outline | None | Filled blue Start on this device, outlined Connect, then trailing Check and connect, disabled grey when blank | Inline HTTPS example and network advice |
| Views / local start | None | None | None | U on populated root | T/F centred Choose a View | None | Top +, local tonal Add podcasts | Numbered Getting started above list, blue Hide |
| Library / Add podcasts | Green check on subscribed podcast | None | None | U | Inline No Subscriptions yet, tonal Add podcasts | None | Top + or trailing field search icon | Feed address and Deep Field example below field |
| Podcast / View results | Inline count, Played or Starred text | None | None | U | None | None | Trailing Add and Play glyphs | Show podcast details in blue or rule summary above results |
| Search | 15 → 1 Episode below input | None | None | None | None | None | Clear in field, blue Save as a View below | Scope in floating label |
| Episode / menu | Inline In progress, bar and Resume | None | None | U | None | None | Filled Play Now above four labeled actions | Show notes and In your Playlists below |
| Add sheet | None | None | Named Episode, radio destination and placement at bottom | None | None | None | Tonal Play Next / Play Last at bottom end | Active Playlist qualifier |
| Playlists / Entries | Cursor stripe, Current Entry or Now playing | None | None | U | 0 Entries in local directory | None | Top +, row Play from here and overflow | Count and Clear on Played under heading |
| History / Timeline | Dated listening rows | None | None | None | Inline No History yet with tonal Show Entries | None | Tab strip, then event row | Rewind preview and cancel explanation above rows |
| Selection | Checked rows and count above | None | None | None | None | None | Select all / none at top, four labeled actions below | Cancel glyph above |
| Mini / Now Playing | Play ↔ Pause, elapsed and remaining | None | None | U on expanded | None | None | Centre tonal mini or filled blue expanded Play | Skip numbers, Speed, Sleep, Episode, Entries count |
| Sleep / player Entries | Active Playlist at row end | None | 30 minutes or End of Episode in sheet | U in Entries | None | None | Trailing Start timer or Switch Playlist | Duration label and Entry counts |
| New Playlist / New View | Draft value retained | None | None | None | Name field or prefilled New View | None | Blue trailing Create next to Discard draft, pinned footer on long View | Inline draft retention and match count on View |
| Settings / stats | Value or switch on right | None | None | U in Settings | Zero finished count | None | Grouped rows, chart with detail controls | Override explanation, About actions |

**Mismatches affecting stability and recognition.** F4 shows two implied lengths for one active Episode. On wide screens the same Undo appears in both app bars for one change, e.g. sim tablet and fold dark/31 and 50. Two identically named overflow buttons invoke different scopes. The last two are redundant or ambiguous targets, with no demonstrated wrong history mutation. F2/F3 placement and copy agree. Short form versus pinned long editor, icon-only row Add versus the labeled detail action, and differing Undo availability after different setup actions have task explanations. No observed conflicting success or error colors. Actual errors and production post-save snackbars are largely missing from this sample.

## Checklist

The common rows plus each target's exceptions account for all 81 core IDs. “Pass C” means the stated mechanism is verifiable in code. It does not establish its timing or a complete runtime exercise. N/O stays in the denominator. Mac and web checks are N/A by target and excluded. No generation features.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| P | 45 | 4 | 24 | 8 | 49/73 = **67.1%** |
| T | 48 | 3 | 24 | 6 | 51/75 = **68.0%** |
| F | 48 | 3 | 24 | 6 | 51/75 = **68.0%** |

| Verdict on all three unless specified | Core IDs | Evidence |
|---|---|---|
| Pass | FLOW-01 FLOW-02 FLOW-04 | F1–F6 and F9 measurement pairs above. Focused fields retain input. Sheet answers and dismissal routes clear the bars. The P label cut is a size adaptation defect counted once below. |
| Pass | FLOW-06 FLOW-07 | F5 and F8 retain a labeled result or useful empty state. F2/F3 Add and F5/F6 commits retain their regions on like screens. |
| Pass T/F, N/A P | FLOW-05 SIDE-04 | Paired headers align and checked parent with stripe survives drill-in, e.g. light/31–32 and F probes/01b. P has no adjacent directory/detail peers. |
| Pass C | DLG-01 DLG-02 DLG-03 DLG-05 | IncomingContent.kt:39–45 “Show download progress?” explains the benefit, Continue / Not now. Routine edit feedback is inline or undoable. ViewEditor.kt:136 marks Delete as destructive, away from the default action. |
| Pass | DLG-07 DLG-09 | F1/F2 anchored menus, single popup layer, F4 Back and Close sheet. No competing Done/Cancel/Back trio. |
| Pass | CTRL-02 CTRL-03 CTRL-04 | F7 checkboxes, F5 and F6 persistent labels, bounded fields. PlaylistSettingsScreen.kt:76–105 validates empty/duplicate names inline and protects the submitted snapshot. Sleep minutes width capped at 280 dp. Locale variants untested. |
| Pass | CTRL-06 CTRL-07 | F1 commands belong to the Entry. F2 keeps Play Now and Add outside overflow. Search the Library and Search Episodes identify scope. |
| Pass | LIST-02 LIST-03 LIST-06 | F1/F8 headings and marked tab, F2 destination selection. ViewEditor.kt:134,204 offers Sort in the condition editor and F3 summarizes the order. |
| Pass | DATA-01 | F5/F6 and the three verified F9 recoveries. Scope is the tested text and routes. |
| Pass C | DATA-04 DATA-05 | HistoryActions.kt records grouped steps and inverse traversal, MainActivity.kt:87–100 routes Ctrl+Z / Ctrl+Shift+Z. ScreenActions.kt:144 and PlaybackActions.kt:35–42 reveal restored Entries. No observed multistep production reversal. |
| Pass C | DRAG-01 DRAG-03 | EntryDragging.kt:161–186, PlaybackActions.kt:91–93 and AppModel.kt:232–249 converge on a reversible move with menu and accessibility alternatives. Settings also accepts OPML import by drop or picker. |
| Pass | APPEAR-04 APPEAR-09 APPEAR-10 | Pixel samples above, paired filled/outline destinations, numbered skip arcs and separated transport. Motion quality outside settled states is unknown. |
| Pass | TYPE-02 TYPE-03 TYPE-05 TYPE-06 TYPE-07 TYPE-08 | Measured reading lines, theme scale, wrapping, restrained emphasis, curly Playlist quotes, en-dash time ranges in Timeline. Scrollable tab ends cost discoverability. |
| Pass | COPY-01 COPY-02 COPY-03 COPY-04 | Play from here, F8 recovery copy, consistent domain nouns and Subscription settings tooltip. Error evidence is C for the field-specific “There’s already a Playlist called …” and “A Playlist needs a name.” General failure recovery is untested. |
| Pass on inspected surfaces | AX-01 AX-02 | Name/role/state audit above, cursor text plus stripe, checked row and count, explicit Played and Starred states. Live announcements and partially exposed fragments remain uncertain. |
| Pass C/S | START-02 START-03 START-04 START-05 START-06 | probes/20–22. GettingStarted.kt:24 persists Hide, SettingsScreen.kt:153 restores help. AndroidDownloads.kt:118 and IncomingContent.kt request notifications at download with “Allow notifications to see download progress and stop a download.” Local start requires no account. |
| Pass | SET-01 | Global Playback Settings, Subscription settings from the podcast, Sleep in the player, F3 conditions in the View. |
| **Fail major P**, pass T/F | WIN-03 | P editing/24 cuts the active field's identifying text after rotation. T freeform and F displays reflow, with a severe space tradeoff on F but a scrolling pane and no demonstrated permanently inaccessible control. |
| **Fail minor** | APPEAR-11 | F4 player/02→05 and sim 15→18 disagree about the current Episode's total. Replay-specific evidence, counted once. |
| **Fail minor** | PTR-04 | Mini artwork button has an accessible name but lacks its own action tooltip, unlike adjacent actions. Generic wide overflow labels aggravate this. |
| **Fail minor** | KEY-08 | MainActivity.kt:93–100 supplies Android's shortcut panel only. The literal in-app reference is absent. Native integration still earns platform credit. |
| N/O | FLOW-03 KEY-01 KEY-04 KEY-06 KEY-07 DLG-04 CTRL-05 CTRL-08 | No delayed completion while retyping, complete Tab/reverse/escape/scroll routes, international layouts, pressed sequence or sustained transfer. |
| N/O | LIST-05 LIST-07 DATA-06 DRAG-05 DRAG-06 PTR-03 | No full restoration of a disclosed, selected and scrolled context, arrow traversal or pointer-shape check. Source shows drag threshold, translation, insertion line, edge scroll and retained focus. No complete drag/drop trace, including a failed drop. |
| N/O | APPEAR-03 APPEAR-05 AX-04 AX-05 START-01 EDIT-02 EDIT-05 | No contrast-preference or motion matrix, assistive operation, meaningful audio, launch timing or clipboard round trip. |
| N/O | RESP-01 RESP-02 FOOT-02 | Untimed automation cannot establish five-run percentiles, typing latency, hitch time or long-list performance. Release footprint is also unmeasured. |
| N/A | LIST-01 LIST-04 COPY-05 START-07 SIDE-03 TOOL-06 | No sortable columnar content surface in these list tasks, generated output, account creation, manually hidden navigation pane or hideable tool panel. |

## Android comparisons and platform signals

I opened the following examples under the UI_Guidelines published Android screenshots. Comparisons use like decisions, with no assumed reference density, release parity or runtime behavior. The local examples provide no same-release Google podcast player. Comparative numbers below are from the linked Sol grades, not PodList measurements.

| Reference and matched task | Visual and platform comparison |
|---|---|
| P · BuzzKill 01-pick-action-top.jpg and Niagara 02-home-plum.jpg vs sim phone dark/11, 32, 36 | **Type and clarity** — BuzzKill pairs name and consequence well. PodList's Active Playlist qualifier helps similarly, but Play Next versus Play Last takes more knowledge. **Hierarchy and density** — Niagara's single label axis is fast to scan. PodList needs two lines plus actions, but avoids BuzzKill's tall individual cards. **Color and icons** — dark cursor metadata 9.99:1 versus BuzzKill's 5.20:1 explanation, with neutral action shapes and fewer competing hues. **Polish and fit** — consistent Material sheets and real Back paths, with a less self-explanatory artwork button. |
| T · Google Calendar 02-week-with-month-pane.jpg and Solid Explorer 02-view-options-panel.png vs sim tablet light/32, 36, 18 | **Hierarchy and spacing** — Calendar keeps about 69% of the frame for the week, Solid bounds the option panel. PodList similarly bounds detail and Add, then loses that proximity in Entries. **Type and clarity** — readable labels, but repeated Switch Playlist is a long eye movement from its object. **Color and icons** — the cursor uses a readable stripe, with no need to infer state from faint grid lines like Calendar's 1.39:1 sample. **Polish and fit** — toolbar, rail and selected parent agree, and actual freeform recovery strengthens the case. |
| F · Google Calendar 01-month-with-event-detail.jpg vs sim fold light/32 and fold probes/01b, 05b | **Spacing and hierarchy** — Calendar's two roughly 46% regions and PodList's book panes preserve context. The tabletop lower pane gives far less room to the task. **Type and clarity** — wrapping retains more Episode information than shortened calendar chips. **Color and icons** — stripe and filled rail selection point back to the open object, which Calendar's grid lacks. **Polish and fit** — PodList's scaled tab edge is weaker, while book and tabletop playback have actual transition evidence. |

**Foreign tells considered.** The tablet player queue resembles a stretched phone column. This is a local L4 weakness. The app otherwise uses Android bars, insets, Back, scope-specific sheets and system surfaces. No imported interaction grammar was established. Fixed blue and conventional Material 3 are legitimate choices. Expressive motion, dynamic color and a particular FAB pattern are optional.

| Signal | P | T | F |
|---|---|---|---|
| L1 Navigation | Native · three equal bottom items, Up only inside tasks, rail on rotation | Native · rail and distinct pane bars, bottom items when compact | Native · rail inside, bottom on cover and tabletop |
| L2 Visual language | Native · Material menu, tonal Add, filled Play and skip arcs | Native · same vocabulary in bounded detail and sheets | Native · same symbols and cursor through posture changes |
| L3 Density, text, frame | Adapted · 48 dp row targets, clean bottom edge, but Name cut at editing/24 and large/10 tab edge | Native · full large tabs, 48 dp targets, safe window edges | Adapted · 48 dp targets, wrapping and large tab edge, secure cover insets |
| B1 System navigation | Native · F2, F4, F5, F7 Back and IME first | Native · same history with list retained, resizing preserves detail | Adapted · same returns, tabletop uses BackHandler in AdaptiveFrame.kt. Predictive gesture animation unverified throughout |
| B2 Preferences and access | Native · System/light/dark, scaling, named mini variants | Adapted · same support, two panes repeat More actions | Adapted · same scope issue and real stacked large-text player. Language switching untested on all |
| B3 System surfaces and lifecycle | Native · F9 new PID, Android chooser, contextual download permission | Native · F9 and same channels, shortcuts and chooser code | Native · F9 in landscape, same system routes. Sharing and notification delivery are C only |
| L4 Window use | — | Adapted · 80 dp rail, 592 dp detail, bounded Add, overwide player Entries | Adapted · selected two-pane context, narrow 200% reading lane, stacked cover |
| B4 Input parity | — | Native on tested inputs · Tab, Ctrl+A, hover and secondary click | Native on tested inputs · same with disabled rail in selection. Keyboard attachment, stylus and full traversal untested |
| B5 Windowing and transfer | — | Native on observed resize · 388 dp freeform and back, OPML drop in source | N/O · physical display transitions are B7/B8, no independent freeform or split task |
| B6 Connected displays | — | N/O · no external display move | N/O · cover is built in |
| L5 Fold-aware layout | — | — | Adapted · real separation at 1038, excellent player split, crowded tabletop browsing |
| B7 Fold continuity | — | — | Native on observed paths · advancing transport, selected podcast, Weekend and Default retained. Exact deep scroll N/O |
| B8 Cover and inner | — | — | Native · 443 dp one-pane cover with 48 dp actions, two panes restored inside |

Looks and Behaves are anchored judgments, not fractions of Native cells. Behavior counts twice. These are recorded emulator results supplemented by C, with no physical hinge, live TalkBack, connected display, predictive gesture progress, production sync or real-world audio assessment.

## Scores

Scale out of 10. In these tables 7.0–8.9 is Strong, 5.0–6.9 is Competent. The evidence in each row explains both the credit and the distance from Exemplary. Stability order is light 100% / dark 100% / light 200%. All three lowest stability scores are Strong, limiting Consistency to 8.9. No blocker or major FLOW failure was established. Minor failures do not impose a numerical cap.

### Android phone · Pixel 7

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | 8.2 | 16/24 reading rhythm, 3-line enlarged title stays readable. Large tab lacks a complete initial label. Accessibility |
| Hierarchy | 8.4 | F2 filled Play Now then a quieter quartet. The cursor is immediate in F1. The title-free player asks the listener to recognize the art. Content-first |
| Spacing & density | 7.5 | Four compact Entries with adjacent 48 dp actions at normal scale. At 200% the first consumes 85% of the list. F6 leaves too little vertical space. Adaptability |
| Color & contrast | 8.6 | 8.19 and 9.99 cursor metadata, restrained action blue, legible seek tracks. Pale fill needs the existing stripe. Color restraint |
| Iconography | 8.0 | Distinct 15/30 arcs and paired destination states. Small fixed skip numerals and unmarked artwork action cost recognition. Discoverable commands |
| Consistency & polish | 7.6 · stability 7.8 / 8.0 / 7.7 | F5/F6 field and F4 return deltas zero, F2/F3 same answers. F4 duration mismatch in each appearance, P 24 visible cut and enlarged tab edge. Stability |
| Clarity | 7.8 | F8 explains why History is empty, local help distinguishes Views and Playlists. Two Deep Field Episodes share DF, and the same row still offers Play from here while playing. Plain language |
| Platform fit | **6.9** | Looks 7.8, Behaves 8.5 → (7.8 + 17.0)/3 = 8.3 raw. WIN-03 major caps at 6.9 despite good Back, rotation and F9. Conventions |
| Interaction & feedback | 8.0 | F7 and F9 give real selection and recovery evidence. Artwork discovery and actual edit reversal remain weaker. Forgiveness |
| **Overall** | **7.8** | Strong for finding and playing. The focused field cut makes a common rotated editing task feel unfinished. Lowest 6.9, ceiling 8.9. |

### Android tablet · Pixel Tablet

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | 8.5 | 400 dp title at 200%, complete tab strip, bounded 73-character help measure. Metadata is still dense in a queue. Accessibility |
| Hierarchy | 8.0 | Selected podcast remains obvious beside Episode detail, but Switch Playlist and Entries share an undifferentiated full-width surface. Hierarchy |
| Spacing & density | **7.1** | 592 dp detail and centred sheets contrast with a 1200 dp player list and a 1002 dp blank interval after Commute. Proximity and craft |
| Color & contrast | 8.6 | Strong foreground samples, thumb, cursor and detectable hover glyph. Large neutral free areas give little grouping help in player/05. Color restraint |
| Iconography | 8.0 | Good rail states and scoped gear tooltip. Matching overflow glyphs give little help when approached through a command list. Discoverable commands |
| Consistency & polish | 7.7 · stability 8.2 / 7.6 / 8.0 | Stable F4–F6 geometry and clear large sheets. Repeated Undo in sim dark/31, dual scope and inconsistent time totals. Stability |
| Clarity | 7.7 | Excellent rule summaries, selected-parent stripe and helpful History. Distant identical Switch buttons and repeated More actions weaken object identification. Plain language |
| Platform fit | 8.5 | Looks 8.0, Behaves 8.7 → (8.0 + 17.4)/3 = 8.5 rounded. Freeform and medium recovery, keyboard and pointer evidence outweigh the local stretched queue. No category cap. Conventions |
| Interaction & feedback | 8.3 | Real hover, right click, Ctrl+A, Back, retained draft and compact window. Complete keyboard traversal and production reversals remain unknown. User control |
| **Overall** | **8.1** | Strongest everyday arrangement. Directory and detail cooperate through resizing. Player Entries is where the extra width stops helping. Lowest 7.1, ceiling 9.1. |

### Android foldable · Pixel 9 Pro Fold

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | 7.9 | Legible enlarged title even at 166 dp measure, but only 85 dp of the last tab initially visible. Cover retains true phone sizing. Accessibility |
| Hierarchy | 7.6 | Excellent separation of artwork and controls. In tabletop browsing the upper directory dominates the selected podcast and its first Episode disappears below the viewport. Content-first |
| Spacing & density | **6.8** | Book avoids the split and cover reflows well. In probes/05a–05b, just 150 dp of scrollable detail remains. Standard stacked content needs another scroll to reach any Episode. Adaptability |
| Color & contrast | 8.5 | 15.03 enlarged title, strong active/remaining track against each surface and a non-color selected marker. Tinted bars are subtle on the narrow inner pane. Color restraint |
| Iconography | 8.0 | Same targets survive changes in direction and bar placement. Repeated overflow name and artwork affordance still weak. Conventions |
| Consistency & polish | 7.5 · stability 7.6 / 7.5 / 7.4 | F6 and F9 retain the draft. Player placement is predictable in each posture. F4 time mismatch, dark duplicate Undo and large tab exposure hold it down. Stability |
| Clarity | 7.5 | Current and checked parent survive the fold. In tabletop even the count is only partly shown after one short scroll. The episode identity tradeoff persists on cover. Plain language |
| Platform fit | 8.4 | Looks 7.9, Behaves 8.6 → (7.9 + 17.2)/3 = 8.4 rounded. Hinge split, cover, real playback and persistent selection earn credit. Tabletop browsing costs L5. No category cap. Conventions |
| Interaction & feedback | 8.1 | Advancing time and Pause across four transitions plus F7 and F9. Extra scroll cost, unverified deep anchor and no physical hinge evidence limit confidence. Direct manipulation |
| **Overall** | **7.7** | The player makes excellent use of the fold. The primary browse-to-play path loses too much space in tabletop. Lowest 6.8 by judgment, ceiling 8.8. |

## Ranked findings and next step

No confirmed blocker. The first three are the single highest-impact change for each respective device. Only the first carries a major checklist cap. The design opportunities are ranked by impact on repeated use. These are proposed comparisons, with no app edits or after captures.

1. **Major defect · P · WIN-03, adaptability, HIER-08. Keep the Name label with the focused draft.** Compare `phone/editing/23-f6-02-draft` → `24-f6-03-rotated` → `25-f6-04-restored`. The landscape field is y50–221 in a y74–394 viewport. Only 24 of the usual 48 px label box survive. Weekend and the buttons remain usable, so this is not lost work. The clipped identifier is part of the active editing control, not an incidental edge of the next row. `PlaylistSettingsScreen.kt:93–101` stacks a 171 px field, 32 px gap and 126 px actions into 320 px even before padding. In this short IME layout use 4 dp between the field and actions, retain horizontal margins, and reduce vertical insets to about 2 dp per edge. Keep scroll fallback for validation and larger text. The comparison should show the entire label, caret and both 48 dp targets above the keyboard without an initial corrective scroll. Expect Platform fit and polish to improve. Guard against a cramped error line and changes to the normal layout.

2. **High-impact design opportunity · F · L5, content-first, SPACE-06. Budget lower-pane height before placing the podcast header.** In `fold/probes/05a-tabletop` the 365 px viewport clips the Search Episodes field. In `05b-tabletop-scrolled` the count is cut at y1569 and there are still zero actionable Episode rows. Even the opposite rotation in behaviour/07-0 offers just 423 px. This proves extra work, not an unreachable list. `AdaptiveFrame.kt` checks the whole window against 480 dp, while `PodcastPageScreen.kt:427,539` gives the small pane normal header content. Use the measured detail viewport in this branch. Below about 200 dp usable height, pin the title immediately and offer search and details as explicit bar actions that expand in place. Compare first arrival and the same scroll with at least one complete Episode, Add and Play visible on arrival, search reachable, hinge clear and player unchanged. Expect better spacing, hierarchy and interaction. Protect search discovery, focus return and 200% targets. Keep the successful book and player layouts.

3. **High-impact design opportunity · T, secondary F · L4, hierarchy, SPACE-04. Bring each Switch action back to its Playlist.** Compare `sim/tablet/light/18-entries` with `11-queue` and `tablet/player/05-f4-05-up-next`. Commute ends at x341 and its Switch Playlist text begins at 2345, a 1002 dp empty gap. The first Entry is 1200 dp wide. F player/05 has a smaller 772 dp list. `PlayerPresentation.kt:467–475` places all switch rows in the unbounded EntryList header. First centre the combined list at the existing 592 dp detail cap. If this sacrifices too much overview at tablet width, use a bounded switch column beside Entries when both fit. Compare all three targets with at most a detail-column scan to associate each button, all four Entries still easy to find, and the drag handle, cursor and rail intact. Expect density and hierarchy gains. Check that extra wrapping, traversal order and reorder scrolling do not regress.

4. **Minor observed mismatch · all · APPEAR-11, feedback. Reconcile duration sources.** `player/02→05` elapsed plus remaining implies P 2:08 + 35:11, T 2:21 + 34:59, F 2:06 + 35:13. Entry totals are 45:12 throughout. The gap is about 7:53, far beyond sequential sampling. In sim phone light/15→18 it is 0:01 with 37:18 left versus 0:01 / 45:12. Dark and enlarged F4 repeat the split. `input/seed/library.json` gives 2712 seconds, `input/fixture.py` serves one silent file, and ChapterSeek uses playback duration while rows use catalog data. This is demonstrated with the fixture only. Compare a duration-matched recording and a deliberately mismatched one. If divergence persists, use known media duration for active progress everywhere and retain the feed length as metadata. Success means switching to Entries preserves the same implied endpoint without altering stored positions.

5. **Minor discovery cost · all, particularly T/F · PTR-04 and discoverable commands.** In `light/32` T overflow rectangles start at x880 and 2284, F at 946 and 1949. Both say More actions. `PodListScreens.kt:349,742` and `PodcastPageScreen.kt:476` reuse one string. Qualify tooltip and semantics by Library, podcast or Episode and keep the icons. In `sim/{tablet,fold}/dark/31` the same global Undo also appears twice (T x496 and 1996, F x478 and 1598). `SubscriptionRefreshStatus.kt:67` observes shared history. Offer it once in the active pane while preserving the reserved slots. Compare by navigating actions without spatial cues. Each scope should be identifiable with a single global reversal target and unchanged bar geometry.

6. **Minor discovery cost · all · PTR-04, character.** `light/11→12` and `player/02→05` show how two different Deep Field Entries can share the same DF identity. The 48 dp mini artwork has full speech semantics but no ActionTooltip wrapper in `PlayerPresentation.kt:182`. Give it “Open Now Playing” on focus/long press. For same-art queues, test a compact ordinal such as “1 of 4” beside the existing expanded Playlist label. Keep both players free of visible show and Episode names, preserve the accessible identity and Episode button, and omit the ordinal where no valid cursor exists. Compare adjacent same-art tracks with distinct position cues and no loss of transport space.

7. **Minor · all · KEY-08, keyboard efficiency.** `behaviour/09–10`, F7 and `MainActivity.kt:93–100` show working focus, Ctrl+A and three declared shortcuts, but no in-app way to learn them. Add a short shortcut reference under Settings help using the existing three declarations. Keep the Android system panel. Compare discovery with only a keyboard and preserve text-field handling.

8. **Lower-priority design opportunities · P/F and T.** In `{phone,fold}/large/10` the third tab begins at x718 / 1868. `PlaybackActions.kt:49–54` uses a nonwrapping scrollable strip. Test a concise visible “Timeline” at large scale with full spoken “Listening Timeline” and a clear scroll cue if needed. Compare whether the destination can be recognized without guessing. Do not shrink the type. In `tablet/behaviour/04` artwork is 800 px or 400 dp. `PlayerPresentation.kt` uses a 400 dp ArtworkPane cap and a 320 dp stacked cap. The design text gives 320 dp generally. I treated the roomy side-by-side version as a benign specification difference. Document the distinction if intentional. No evidence of displaced controls there.

**Verification boundary.** The next evidence with the most value would be an actual Add, Undo and Redo with delayed responses while typing, a TalkBack and keyboard pass across both panes and the seek control, and a physical tabletop browse with a deeply scrolled podcast. Silent replay, untimed emulators and synthetic geometry cannot establish production media, sync, hand reach, actual hinge feel, input latency, smoothness or release resource use. The grades describe this frozen build and these flows.
