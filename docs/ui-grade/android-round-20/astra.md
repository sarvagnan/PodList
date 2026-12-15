| Calibration image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings.png | 9.2 | 9.3 | 9.1 | 8.1 | 8.2 | 8.9 | 9.0 |
| BBEdit · 30-settings-menus-and-shortcuts.png | 8.0 | 8.1 | 8.6 | 7.3 | 6.3 | 7.6 | 8.0 |

# PodList for Android · Astra · Round 20

I opened both originals before PodList. Things makes the project, blue section heads and repeatable task rhythm unusually easy to scan. Faint notes and footer text hold color back. BBEdit fits two aligned command tables and their bindings into a compact space. Clipped names, pale assignment prompts and a busy illustrated sidebar make that density harder to read. These are independent visual scores against UI_Guidelines at `05ce726`.

## Frame

- **Task** Find an Episode through a View or Library, queue it in a Playlist, then play and control it without losing one's place.
- **Targets** Native Android phone, tablet and book-style foldable, graded separately by usable window.
- **Era** Current working tree based on `4fd683e0`, same 0.1.0 debug build per brief, compile 37.2 / target 37 / min 34, Compose BOM 2026.09.00, Material 3 1.4.0. Android 16 API 36 Google APIs x86_64, SwiftShader, English. Light and dark at 100%, light at 200% system font. Other access settings unverified.
- **Posture** Transient controls over background listening, with longer foreground browsing and queue editing. Favor fast recognition, readable rows and one-handed recovery.
- **Audience** Perpetual intermediate, with a real first-run hurdle for newcomers choosing local or private-server use.
- **Nearest exemplar** Things for personal collections and progressive disclosure. BBEdit's predictable columns help with repeated actions. Android owns navigation, touch sizing, Back and windowing.
- **Character** Owner-fixed Views / Playlists / Library, the word View, PodList blue, and artwork-led players without visible show or Episode names. Keep all four. The three roots stay legible, saved searches teach View, and blue makes Play obvious. Identical DF tiles make two Episodes from one show visually indistinguishable in the player. Spoken identity and the Episode route help, with an extra step for sighted listeners.

## Flows

### Evidence and method

I inspected the 409 PNGs in labelled strips, enlarging selected frames, parsed their matching XML and checked the three manifest digests against the brief and their entries against disk. The frozen strips are the baseline. Paths below start at `podlist-grading/android-20/<profile>/`. A number designates the matching PNG and XML in that folder. P/T/F means Pixel 7 / Pixel Tablet / Pixel 9 Pro Fold, always in that order. Paths to Kotlin files are relative to `apps/android/app/src/main/kotlin/app/podlist/` unless specified.

| Actual images inspected, inclusive prefixes | Profiles |
|---|---|
| `setup/01–03`, `light/00,10–12,30–38,40–44,50–51`, `player/01–07` | All |
| Both `dark` and `large` 01–07, 10, 12–15, 20, 22–28, 30–33 | All, plus 21 on T/F |
| `editing/00,02–07,10–15,20–26`, `lifecycle/00–03`, `probes/00,06,20–24` | All |
| `behaviour/00–10`, plus both 11-hover and 11-right on T | P/T |
| `behaviour/00–02,03-0…03-3,05–06,07-0…07-3,09–10,11-hover,11-right` | F |
| `repeat/00–11` | P only. Excluded the keyboard-obstructed navigation attempts in P probes/00 and 06 |
| `probes/01–05,07–12`, plus 01b and 01c on F | T/F |

Used each profile's inventory.tsv, run-info.txt, tests.txt, matrix.log, extra.log, probes.log, lifecycle.log, P repeat.log, ledger.csv, controls.csv and flows.csv. Rechecked repeated labels with parent, row identity, checked state and raw bounds. S means pixels, R a recorded emulator action and result, C source, X tree, U test assertion. No new run. Scripts under `input/` include connect, tour, matrix, extras, probes, cap, repeat and lifecycle. These are automated transition observations. The pauses (including 0.65 s before many snapshots) and sequential tree/image reads cannot establish a 500 ms causal boundary, intermediate loading frames, a latency percentile or typing cadence. No timed repetitions. Tolerance for unrequested movement is 2 dp.

| Target | Pairs | px per dp | Windows actually seen |
|---|---:|---:|---|
| P | 133 | 2.625 | 411 × 914 compact, 914 × 411 expanded width with compact height |
| T | 135 | 2 | 1280 × 800 large, 800 × 1280 medium, 388 × 690 compact desktop window |
| F | 141 | 2.4375 | 852 × 883 inner, 883 × 852 landscape, 443 × 994 cover |

### Results and measurements

1. **F1 · Playlist to playback.** `light/10-f1-01-playlists → 11-f1-02-queue → 12-f1-03-playing`. Default shows four Entries. Current Entry moves from Market Hours to Now playing on the first Deep Field row, and the mini player changes to Pause. Good combination of text, leading rule and fill. The first Play from here stays at x 786/2336/1803 px but y changes 580→607, 369→382, 547→572 px (+10.3/+6.5/+10.3 dp). The cursor label changes rows. This exceeds tolerance, but the person chose that row and onset time is unknown. FLOW-01 remains N/O. In `dark,large/10,12–15` the queue is already open. Entry actions shows Add, Remove and directional moves, with Move up disabled at the top. On return → Play → Pause the same first control moves 0 dp in both axes on all three. The mini transport is also stationary within each run.
2. **F2 · Library to Episode and Add.** `light/30–38` goes through Subscriptions grouped by Download Rule, Deep Field, Episode, overflow, return, Back, Add and dismissal. P 33 shows Episode choices including Download and Share Episode. T/F 33 shows Refresh all feeds from Library. Two More actions nodes exist in T 31 at x 880 and 2456 px. The script chose the first. `dark,large/23-f2-04-more` verifies the detail menu. T/F 31→32→35 loses and restores the source selection (finding 2). The retained detail at T/F dark and large 28 is an Episode despite the directory filename. P dark 20 includes a keyboard. Different starting stacks preclude a pooled Back failure.
3. **F3 · View to Add.** `light/40–44` opens Under 30 minutes, six Episodes, then the same Add sheet as F2. Default is selected and marked active. Play Last starts at (765,2169)/(1678,1408)/(1522,1918) px in **both** 36 and 42. Play Next precedes it. Dismissal restores the list. Dark and large 30–32 show View and return only. The action to actually add an Entry, its confirmation and Undo weren't exercised.
4. **F4 · Paused player.** `player, dark, large/01–07` opens Now Playing → Sleep → return → Entries → player → mini. The title Sleep repeats immediately above Duration (minutes), 30, End of Episode and Start timer. Entries offers Switch Playlist. In flows.csv F4 steps 02/04/06 Play has identical leading/top coordinates within every run. At 1× they are (149.7,552.8)/(924,372.5)/(603.1,429.1) dp, at 2× (149.7,539.8)/(928.5,374)/(418.9,598.2). The inner fold stacks at large text. The duration conflict in 02→05 is real in these images, with a fixture caveat below.
5. **F5 · Search.** `editing/10–15` goes from 15 results to one for “quiet”, offers Save as a View, opens the matching Episode and returns with “quiet” intact. The field starts at (16,131.8)/(532,104)/(480.4,135.8) dp in 10, 11, 12 and 14, zero drift. X focused through typing and IME dismissal, unfocused after the deliberate detail trip. SearchScreen.kt debounces changed text by 150 ms. No forced stale-result race.
6. **F6 · Draft.** `editing/22–26` retains “Weekend” at the same original field origin in 23, 25 and 26. At 24 T portrait and F cover still have a focused field. P landscape loses the entire visible editor while the IME remains, then recovers. This is a window defect, with no demonstrated data loss. The extra.log processes survived the background attempt (5098/6220/6371). See F9 for actual death.
7. **F7 · Selection.** P `repeat/02–06`, T/F `probes/01–05`. Long press gives one selected of five, count, actions and Select all. Injected Ctrl+A leaves one selected on all three. No focused list node in X. Back exits selection. The attempted scroll moves the first Episode top by −55/0/−41 px. This short list does not test sustained scrolling.
8. **F8 · Playlist tabs.** P `repeat/08–11`, T/F `probes/07–10`. Entries → History with an empty explanation and Show Entries → Listening Timeline with rewind guidance → Entries. The selected tab changes in place and the queue returns. No evidence of a successful rewind.
9. **F9 · Process death.** `lifecycle/00–03`, especially `02-f9-02-draft → 03-f9-03-reopen`. In lifecycle.log PID 10950→absent→11164, 12196→absent→12446 and 13534→absent→13744. “Outdoors” is in the focused Name field in all three new processes. MainActivity.kt restores draft checkpoints across process identities. Strong evidence for this draft, limited evidence for general session restoration.

**Other routes.** `setup/01-welcome,02-server,03-first` separates a filled local start from outlined server setup. The example and disabled empty submit help. The debug loopback connection lands on New this week, Under 30 minutes and Starred with a paused player. Local `probes/20–24` instead offers a dismissible guide, empty Library, Add podcasts with and without IME and a Default Playlist of zero Entries. `light/50–51`, `dark,large/33` and `editing/02–07` cover Settings, Listening stats and New View. Stats has per-metric About buttons. ListeningStatsScreen.kt also offers day controls, text totals and a table. These alternatives matter for a 30-bar chart.

**Windows and input.** In `behaviour/02–04` Pause persists and elapsed progresses 2:32→2:39→2:46 P and 2:20→2:26→2:33 T. P landscape splits the podcast screen but retains the bar, T portrait becomes one content pane with rail. `behaviour/09→10` Tab moves Back → Subscription settings with tooltip on P, Views → Playlists on T/F. T/F 11-hover lights Play Now. 11-right navigates. In T `probes/11-window-request` the desktop is 2560 × 1600 px, the window rect (892,102)–(1668,1482) is 776 × 1380 px. The queue sits inside it with a bottom bar. `12-full` restores the expanded layout with the same task. Caption interactions remain N/O.

**Fold sequence.** F `behaviour/02 → 03-0-book → 03-1-tabletop → 03-2-closed → 03-3-flat` retains Pause with elapsed 2:19→2:30→2:47→2:58→3:15. Logged rotations for the four changes are 0, 3, 0, 2. Book art ends near x 999 and controls start around 1093 across midpoint 1038. Tabletop art ends near y 999, seek begins at 1072 and Pause spans 1286–1501. The cover stacks the player. Podcast 07-0-book actually ran landscape rotation 1. Use `probes/01b-half-open` for verified portrait book, source to x 1038 and detail content starting at 1097. `probes/11-closed → 12-opened` retains the queue. Midpoints here are inferred geometry. Physical occlusion remains unverified.

### What the pixels and tests establish

- **Type and dimensions.** MainActivity.kt defines default system faces, 17/24 sp medium titles, body and support at 16/24, 14/21 and 12/18, 14/20 medium labels. Line boxes in the ledger upper-bound size. `probes/22-add-podcasts` first three lines on P run about 56, 59, 59 characters and F about 44, 45, 47. T fits the entire 234 characters into two lines, averaging 117. At 200% lettering grows, tabs can scroll and the player reflows. F `large/10` spends four lines on “The quiet edge of the solar system” in a 432 px (177 dp) text lane. Only one complete Entry fits and the next Play node exposes 6 px. This is viewport clipping.
- **Color.** Across 1,512/2,307/2,405 ledger rows, 35/20/8 estimates below 4.5 warrant inspection. Disabled Move up (3.02 light, 2.32 dark), empty Create Playlist and Check and connect (1.86) are exempt. Very low navigation and Commute samples coincide with IME pixels. T editing/06 X puts Create View at y 1424 under keyboard pixels while S visibly places the action above the IME. Partial Listening stats (P large/33), In your Playlists (T large/20,22,24,28) and Slow Build metadata (F large/05) are clipped at scroll boundaries. These samples do not establish unreadable full labels. No confirmed enabled text failure. In light/32 the title is 16.27:1, metadata 8.86 and white Play Now on #2B50C8 6.81. Dark/22 gives 14.35 and 7.70 for title and Play. Sleep support on #F4F3FC is 8.48, End of Episode 6.18. White on subscribed green #176B39 is 6.56. Non-text controls need 3:1. Pixel samples checked with the guidelines contrast tool give much lower ratios for seek extent, selection and rail focus (findings 3–4).
- **AX-01.** I checked all three controls.csv files (2,106/2,713/2,867 rows including scroll containers) and app nodes in the trees, tracing empty text through content descriptions and descendants. Only P behaviour/07 (Search field edge, 28 px), P editing/06 (condition edge, 29 px) and F editing/10 (part of a search result at the keyboard boundary) lack all three in the index. Adjacent states and source identify the groups. No isolated fully visible unnamed action established. Merged rows carry title and metadata, navigation has label and selection, Default is checkable, and the Volume boost row owns switch state. EditorComponents.kt supplies button names, roles and actions at icon level. PlayerPresentation.kt names artwork with show and Episode, gives Play/Pause/Retry distinct actions and seek a Position label and time value. Two nested Drag handle records in Add warrant a TalkBack traversal check. A plain View class alone cannot prove loss of role or duplicate speech.
- **Targets.** Repeated full icon bounds are 126/96/117 px square, all 48 dp. The seek node is about 44 dp tall in X, which does not settle its touch expansion. Small exposed parts of scrollable items and nested sheet handles aren't evidence of tiny independent buttons. The system handle actually intersects the T/F Play rectangle (finding 3).
- **Tests.** All three tests.txt report five successes apiece. UiStabilityTest checks sampled merged/unmerged Compose and Android node roles, names, focus, geometry at 1×/2×, including entry, Episode and mini actions, buffering/error alternatives, expansion, tooltip and action tiles after scroll. SheetFeedbackTest exercises a synthetic light 1× Appearance sheet. It clears preceding feedback, holds background feedback through Done, keeps a sheet message clear of actions and exercises Undo. It cannot establish every snackbar, theme or keyboard combination.
- **Local checks.** 65 passing cases in ten XML suites under checks/. AdaptiveLayoutTest's 22 cases include controlled mdpi windows, selected detail e2 across shrink/grow, no invented root detail, rail/bar changes, synthetic separating center folds, control widths and scrolling to “Last action” while art stays fixed. The portrait tabletop scaffold assertion exercises a single pane, unlike the wide real emulator posture. EpisodeSwipeGestureTest checks release, custom alternatives, cancellation and scroll interplay. UiPerfReviewFixesTest checks content and state correctness including stale ticks and artwork. None measures refresh-rate performance or physical crease usability.

## Cross-screen inventory

Cells describe the captured state unless marked C or U. **None** means absent in the sampled state. Inline body text is neutral on surface, help muted neutral, filled actions primary blue with contrasting text, tonal actions pale secondary with dark text, text actions blue, reversed as appropriate in dark. C error means inline error color, C snack means a bottom inverse-surface sentence naming the change with contrasting Undo where applicable. The position in a sheet is above its actions. System Back is available in the observed modal paths.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | Views replaces form | C under address, check address or network | None | None | Labelled blank address | None | Center Start on this device filled, Connect outlined. Trailing Check and connect disabled until input | HTTPS example under field, server scope below |
| Views / first use | List replaces setup | None | None | None | Local guide above starter Views | None | Open named row, tonal Add podcasts in guide | Numbered Getting started card, Hide at top right |
| Library / podcast | Green checked subscription icon in bar | C failed subscription under result with retry advice | None | C snack on edit | No Subscriptions yet with tonal Add podcasts. T/F adjacent choose prompt | None | Add in bar or empty body, open podcast row | Download Rule grouping, Show podcast details under creator |
| Add podcasts | C subscription snack | C near failing result, connection advice | None | C snack when reversible | Empty name or feed field | None | Trailing search glyph and IME Search | Import paragraph above, example under field |
| View / podcast results | Count over rows | None | None | None | C explanation and action | None | Trailing Add and Play Now per row | View criteria or scoped Search Episodes |
| Episode | Play state in mini player | C playback snack with retry | None | C edits via snack | None | C centered “Show download progress?” Continue / Not now | Filled Play Now below metadata | Show notes, Playlist position and Resume below |
| Add sheet from F2/F3 | None | None | Active Playlist radio and alternatives in sheet | None | New Playlist option below rows | None | Bottom trailing Play Next / Play Last | Active Playlist beside name |
| Playlist / tabs | Leading rule and Current Entry or Now playing. C moved-item snack | None | None | C snack, toolbar Undo | History explanation with Show Entries | None | Trailing Play from here, menu beside | Timeline explains tapping to review rewind |
| Player / Entries | Position, Pause and count in place | C inverse playback snack, Try again on transport | None | C toolbar Undo | None | None | Central tonal mini or filled expanded Play. Switch Playlist in Entries | Artwork identity spoken, elapsed and remaining under track |
| Sleep sheet | C remaining time replaces Sleep in player | C range under duration | Duration or End of Episode in sheet | None | None | None | Bottom trailing Start timer filled | Repeated Sleep heading, minutes in label |
| Search | Count below field | C naming issue under field | C Name after Save as a View | None | 15 results with blank field | None | Top field, Save as a View below | Search the Library label |
| New View | C created-name snack | C under Name | None | Discard draft is a text action | Prefilled New View | None | Filled Create View pinned above IME at end | Kept-conditions hint and live count |
| New Playlist | C created-name snack | C under Name | None | C discard recovery via snack | Empty Name, inactive Create | None | Filled Create Playlist just under Name at end | None |
| Settings / stats | Switch reflects setting inline | None | None | U sheet snack above Done | C no listening with find action | None | Value rows, info beside metric | Inheritance text, About buttons, C Getting started under Help |

**Mismatches.** Create View and Create Playlist use the same action order but switch regions across sibling editors (FLOW-07). Player and Entries disagree on the same item's duration (APPEAR-11). Empty Library gives opposing instructions across the two panes (COPY-03). Add podcasts fronts unrelated import help while search and setup place relevant examples by their fields (START-03). Both Add sheets match exactly. Changing Current Entry to Now playing is deliberate. Filled versus tonal Play communicates transport priority. The evidence does not support a global verdict on success, error or Undo placement.

## Checklist

One verdict per core ID per target, 81 IDs each. P is the base below. Passes are bounded to observed flows and directly inspectable implementations. N/O counts in the denominator, N/A does not. Android signals are separate. No Mac or web extensions apply.

| Target | Pass | Fail (major + minor) | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| P | 40 | 6 (3 + 3) | 31 | 4 | 46/77 = 59.7% |
| T | 38 | 10 (5 + 5) | 29 | 4 | 48/77 = 62.3% |
| F | 39 | 9 (5 + 4) | 29 | 4 | 48/77 = 62.3% |

**Phone passes**

| IDs | Evidence |
|---|---|
| FLOW-02, FLOW-05, FLOW-06 | Focus remains in F5 input as results arrive and F6 text survives. Landscape peer top actions align at y 95 px. History and blank Search retain contents or explanatory states. F6 rotation obstructs the field, with no proof of focus transfer. |
| KEY-08 | MainActivity.onProvideKeyboardShortcuts exposes Undo and Redo in Android's system shortcuts panel for the app. Credited as Android's equivalent. |
| DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | IncomingContent.kt permission rationale gives a question, consequence and two choices. F4 and F2 sheets dismiss, anchored Entry menu returns to the same queue without another menu layer. |
| CTRL-03, CTRL-06, CTRL-07 | Server address, Name, minutes and search labels persist. Direct Play/Add plus related overflow. Library and Episode scope explicit. |
| LIST-01, LIST-02, LIST-03, LIST-06 | Ordinary lists, C Day and Time listened table, ViewEditor.kt:134,204 Sort choice panel for the feed, tab indicator, current cursor and selected radio. Adjacent persistent source selection belongs to SIDE-04 separately. |
| DATA-01, DRAG-01, DRAG-03 | F6 and F9. EntryDragging.kt uses reorder with visible menu alternatives and accessible Move up/down. AppModel.moveEntry records the original predecessor and inverse move in history. |
| PTR-04, APPEAR-09, APPEAR-10 | Named tooltip at second Tab, reusable action tooltips, matching toolbar and transport symbols, outlined inputs and differentiated button states. Motion quality unverified. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-06, TYPE-07, TYPE-08 | System scale and measured passages above, long titles wrap, abbreviations such as DF stay short, quoted Playlist names and typographic apostrophes. |
| COPY-01, COPY-02, COPY-03, COPY-04 | Play from here, Mark Played and Show Entries explain action. C ServerScreen, sleep and naming errors offer relevant corrections. Consistent domain capitals and concise action labels. |
| AX-01, AX-02 | Semantic inspection above. Checked state, matching detail name, count, rule, Pause shape and error text supplement hue. Contrast of the locating cue assessed separately. |
| START-02, START-04, START-05, START-06, TOOL-06, SET-01 | GettingStarted.kt stores Hide and SettingsScreen.kt offers Help. AndroidDownloads and IncomingContent request notifications in context to show progress and stop a download. Local start without account. Playlist pencil and Subscription settings keep local options separate from global settings. |

**Phone failures.** Major WIN-03 (F6 hidden editor), APPEAR-04 (seek extent), EDIT-02 (F7 Ctrl+A). Minor FLOW-07 (creation actions), APPEAR-11 (duration), START-03 (import help). No verified blocker.

**Phone N/O.** FLOW-01, FLOW-03, FLOW-04, KEY-01, KEY-04, KEY-06, KEY-07, DLG-04, DLG-05, CTRL-04, CTRL-05, CTRL-08, LIST-04, LIST-05, LIST-07, DATA-04, DATA-05, DATA-06, DRAG-05, DRAG-06, PTR-03, APPEAR-03, APPEAR-05, AX-04, AX-05, START-01, EDIT-05, SIDE-04, RESP-01, RESP-02, FOOT-02.

**All N/A.** CTRL-02 (no mixed checkbox hierarchy), COPY-05 (no generated output), START-07 → no account creation, SIDE-03 → no manually hidden navigation pane.

**Tablet and foldable overrides.** All remaining phone verdicts carry over. WIN-03 passes on T/F for window adaptation and editor survival. SIDE-04 changes from N/O to major failure on both (F2). PTR-03 changes from N/O to major failure on both (secondary click). DRAG-01 changes to major failure on both for external file transfer. COPY-03 changes to minor failure on both for the empty Library prompt. T alone changes TYPE-06 to minor failure for reading measure. APPEAR-04 on both includes the faint focus and selection cues. F's tabletop scroll boundary and T/F gesture overlap are assessed under Android signals separately. No blocker established.

**Scope of uncertainty.** A code path for undo, reveal, selection keys, 64 dp edge autoscroll and temporary retained emphasis cannot establish actual multi-step Undo/Redo, offscreen recovery, failed-drop feedback or all-keyboard operation. Two Tabs don't test reverse order, arrow selection, international shortcuts or a full task. No real delayed error or Undo at the narrowest width, high contrast plus other display preferences, reduced motion, live TalkBack, switch or voice control, physical mouse, real media equivalence, external display, launch timings, frame traces, release footprint or production sync. F9 covers one draft. Local tests and silent fixture playback cannot establish publisher accuracy or audio quality.

### Android side-by-side and platform signals

I opened these published Android images in UI_Guidelines. Sol's gallery measurements are reference proportions, never inferred dp.

- **Phone** · Niagara `02-home-plum.jpg` repeats a single leading text line every ~140 source pixels. PodList's 72 dp source rows earn their extra line with criteria. Starred can stand alone. BuzzKill `01-pick-action-top.jpg` explains each consequence at 5.20:1 in tall blocks. PodList's Add sheet fits three choices and New Playlist at 48 dp apiece and keeps both placement outcomes visible. Its Sleep repeat spends space without explaining anything. The available phone references do not supply a current Google podcast client.
- **Tablet** · Google Calendar `02-week-with-month-pane.jpg` leaves ~69% for the working week. T light/31 gives the detail about 60% of the display and preserves a useful directory. Its weaknesses are overlong fields and loss of the active row on drill-in. Solid Explorer `01-selection-context-menu.png` reinforces its batch count with marks and row fills. PodList's batch count is clear, but its pane selection relies on a very pale fill. Calendar's low-contrast grid is also a useful warning for the seek track.
- **Fold** · Calendar `01-month-with-event-detail.jpg` gives each pane about 46%, with a weak indication of the opened event. PodList similarly balances the book view and similarly loses a locator. YouTube `04-tabletop-pixel-fold.webp` makes good use of a media surface over controls. PodList does this for the main transport, leaving little sign of the final action row. Calendar references are earlier published captures with unverified OS versions.

I found no borrowed desktop or iOS navigation idiom. Android departures are hidden editing space, system-bar overlap, a wide unbounded form, incomplete mouse and keyboard handling and a posture-specific list crossing. Plain Material 3, no Expressive effects, and fixed blue are appropriate choices.

| Signal | Phone | Tablet | Foldable |
|---|---|---|---|
| L1 navigation | Native · three equal roots, inner Up, top actions S light/00,31 | Native · rail at 1280 and 800, bar at 388 S/R | Native · rail flat, bar in compact height and on cover S/R |
| L2 visual language | Adapted · blue primary, standard fields and sheets, custom numbered skips S player/02 | Adapted · same grammar in split view and bounded Sleep sheet S | Adapted · consistent across reflow, large action labels and artwork S |
| L3 density and frame | Foreign · IME hides the active landscape editor S/X editing/24 | Foreign · Play intersects system handle S/X light/31 | Foreign · same overlap on inner display, cover bar separates controls S/X |
| B1 system navigation | Native · Back dismisses Add, Sleep, nested Entries, search detail and selection R. Predictive handling in PlayerPresentation and AdaptiveFrame C | Native · same nested returns, F2 table of menus accounted for R/C | Native · same F4 returns and back stack on changing panes R/C |
| B2 preferences and access | Adapted · system theme default, light/dark, scalable type, spoken identity, resources C/S/X | Adapted · 2× rail grows and buttons retain labels, weak focus cue C/S/X | Adapted · 2× stacked player, scrollable tabs, matching access names C/S/X |
| B3 system surfaces and lifecycle | Native · F9 R, Android chooser, shortcut handling, download channels and contextual permission C | Native · F9 and same integrations R/C | Native · F9 plus cover draft continuity R/C |
| L4 uses window | — | Adapted · rail and panes, setup capped at 560 dp, bounded modal, overextended in-pane fields S/C | Adapted · useful paired panes, stack on cover, crowded large-text queue S/R |
| B4 input parity | — | Foreign · some focus and hover, secondary opens detail, Ctrl+A ineffective R | Foreign · same observed outcomes R |
| B5 windowing and transfer | — | Adapted · verified freeform resize and return R, reorder C, OPML drop gap C | Adapted · window changes retain task R, simulated resize U and same transfer gap C. Freeform untested |
| B6 connected displays | — | N/O | N/O |
| L5 fold-aware layout | — | — | Adapted · book divides media and controls, tabletop separates transport but list crosses midpoint S/R |
| B7 continuity | — | — | Adapted · clock, Episode task, queue and Weekend survive the captured changes R. Exact long-list offset N/O |
| B8 cover and inner | — | — | Native · compact and expanded content layouts at measured widths R probes/11–12, behaviour/03-2–3 |

B1 does not certify gesture-preview animation. B2 does not certify other locales or spoken traversal. B3 combines actual lifecycle results with integration evidence from code. Physical attachment, pointer zoom and stylus handling are unobserved.

## Scores

Scores are out of ten. C means Competent (5.0–6.9) and S Strong (7.0–8.9) in the grade tables. Behavioral judgments are partial, based on the recorded run and implementation. Stability is reported in light / dark / large order. The last two strips cover fewer tasks. No verified major FLOW failure. The lowest stability band limits Consistency & polish. Major checklist failures cap the mapped category at 6.9, minor ones carry no numeric cap. Overall is holistic and at most two points above the lowest category.

### Android phone

Stability **6.6 / 7.8 / 7.5**. Light F5 and F9 hold, but editing/06 versus 23 changes commit placement and 23→24 temporarily removes the field. Dark and large 13→15 and 02→04→06 hold both transports. The conflict in 02→05 and missing late-result probes limit confidence. Lowest band C, polish ceiling 6.9. Platform Looks 7.6, Behaves 7.7, (7.6 + 15.4) / 3 = 7.7 rounded, reduced to 6.9 by WIN-03 and EDIT-02.

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.1 S | 17 sp titles over 14 sp support, generous 1.5× body leading. Landscape Library breaks to a lone final letter | craft |
| Hierarchy | 7.8 S | A single filled Play Now leads Episode. The import warning leads Add podcasts instead of the field | content-first |
| Spacing & density | 7.1 S | Four queue rows at normal scale, 48 dp actions. Very little podcast content survives landscape chrome | adaptability |
| Color & contrast | 6.9 C | Primary and metadata well above threshold, track extent 1.17:1. APPEAR-04 cap | accessibility |
| Iconography | 8.0 S | Good skip numerals, clear play and checked states. Queue glyph needs familiarity | conventions |
| Consistency & polish | 6.7 C | Stability 6.6 / 7.8 / 7.5. Mirrored Add sheets, uneven editor action placement and duplicate Sleep | stability |
| Clarity | 7.3 S | Criteria, Save as a View and Play Next explain the model. Same-show fallback and two duration totals slow identification | plain-language |
| Platform fit | 6.9 C | Native Back and lifecycle carry substantial weight. Editor disappears on rotation, selection shortcut fails. Capped above | conventions |
| Interaction & feedback | 7.2 S | Accurate cursor changes and verified draft recovery. No visual way to tell similar Episodes apart in the player and poor keyboard handoff | feedback |
| **Overall** | **7.1 S** | Everyday browse, queue and transport work well. The disappearing editor is the main interruption. Lowest polish 6.7, ceiling 8.7 | user-control |

### Android tablet

Stability **7.1 / 7.3 / 7.2**. F5, F6 and probes/10→11→12 preserve task or input. F2 light/31→32 and dark, large/21→22 lose the source marker. The 02→05 time mismatch persists. Lowest band S, polish ceiling 8.9. Looks 7.2, Behaves 6.6, (7.2 + 13.2) / 3 = 6.8. EDIT-02 and SIDE-04 cap at 6.9, already respected.

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 7.5 S | Full queue title stays on one line even enlarged. Help averages 117 characters per line | craft |
| Hierarchy | 6.8 C | Useful directory and clear Play Now, but the open Episode has no persistent source highlight and the two overflow icons have identical labels | hierarchy |
| Spacing & density | 6.7 C | Productive two-pane browsing and bounded player controls. A 732 dp Play Now and widely separated mini controls waste reach | content-first |
| Color & contrast | 6.6 C | Strong copy, selected fill 1.22:1, weak rail focus and track. APPEAR-04 cap 6.9 | accessibility |
| Iconography | 7.8 S | Consistent rail states and action pairs, ambiguous matching overflow buttons across panes | discoverable-commands |
| Consistency & polish | 7.1 S | Stability 7.1 / 7.3 / 7.2. Good real resize and return, inconsistent empty guidance and editor placement | stability |
| Clarity | 6.9 C | Detailed click targets, useful episode count. Empty Library asks for an impossible choice, OPML text precedes search | plain-language |
| Platform fit | 6.8 C | Real window adaptation earns credit, secondary click and task context fall short. Formula above | conventions |
| Interaction & feedback | 6.5 C | Hover and selection toolbar work. PTR-03 and DRAG-01 cap at 6.9. Input changes break a common selection task | keyboard-efficiency |
| **Overall** | **6.8 C** | Efficient touch browsing, less dependable with a pointer and keyboard. Interaction 6.5 limits the result to 8.5 | direct-manipulation |

### Android foldable

Stability **7.4 / 7.3 / 7.0**. F6 and behaviour/03-0→3 preserve intent unusually well. F2 loses its locator and F4 disagrees on time in all modes. The large player returns to exactly the same stacked arrangement despite the heavier queue wrapping. Lowest band S, polish ceiling 8.9. Looks 7.3, Behaves 7.0, (7.3 + 14.0) / 3 = 7.1, capped at 6.9 by EDIT-02 and SIDE-04.

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 7.3 S | Type remains readable across cover and book. Four-line 2× first title leaves little room to compare Entries | adaptability |
| Hierarchy | 7.1 S | Tabletop puts transport under art, but Episode and Entries almost vanish, and navigating loses the parent | hierarchy |
| Spacing & density | 6.5 C | Productive flat pair and compact cover. One complete 2× Entry and 7 px of the last tabletop actions constrain use | content-first |
| Color & contrast | 6.6 C | Legible dark detail labels, weak locator, focus and inactive seek span. APPEAR-04 cap 6.9 | accessibility |
| Iconography | 7.9 S | Skip and pause silhouettes stay recognizable through all postures. Artwork initials alone have little item specificity | character |
| Consistency & polish | 7.2 S | Stability 7.4 / 7.3 / 7.0. Controls return reliably but crease handling differs between browsing and playback | stability |
| Clarity | 7.0 S | Named count and current-state cue help on cover. Hidden tabletop detail action increases the cost of artwork-only identity | discoverable-commands |
| Platform fit | 6.9 C | Strong fold continuity and display-specific navigation, incomplete secondary input and source context. Capped above | conventions |
| Interaction & feedback | 6.6 C | Clock and active draft survive folding. PTR-03 and DRAG-01 cap at 6.9. Last control row has poor discovery | feedback |
| **Overall** | **7.0 S** | Listening survives demanding transitions. Space allocation in tabletop and large type is the largest constraint. Lowest density 6.5, ceiling 8.5 | adaptability |

## Next step

### Findings in priority order

No blocker confirmed. The major findings below concern observed usability or missing implementation. Causes are inferences from source unless directly stated. The smallest change proposed keeps the three roots, View language, PodList blue and the artwork-first player.

1. **Major · P · WIN-03, L3 · New Playlist.** `phone/editing/23-f6-02-draft → 24-f6-03-rotated → 25-f6-04-restored`. In a 411 dp high window the header ends near y 242 px and the keyboard begins around 385 px. Roughly 54 dp remain before other reservations. There is no EditText, Discard or Create in X and no field in S. “Weekend” in keyboard suggestions is insufficient. PlaylistSettingsScreen.kt:93 applies imePadding inside a scaffold already reserving space for the 72 dp player and navigation (PlayerPresentation.kt:59,156). First consume the IME inset once, let the editor use contextual chrome in compact height and bring the focused field into view. Keep IME Done and a reachable action row. In `phone/behaviour/07-rotated` the same height pressure breaks Library after “Librar” and exposes only 28 px of Search Episodes. Collapse the podcast header earlier.
2. **Major · T/F · SIDE-04 · Library.** `light/31-f2-02-podcast → 32-f2-03-episode → 35`. Deep Field changes checked true→false→true in fixed bounds [160,391]–[984,535] T and [195,553]–[1073,729] F. The same failure occurs at dark and large 21→22. PodListScreens.kt:407–443 compares the current leaf route to the directory item. Drive NameRow from the nearest collection ancestor in the current stack. Clear it when the destination really changes. Check View and Playlist drill-in as well. Add a narrow leading primary marker without shifting text.
3. **Major platform departure · T/F · L3, accessibility · mini player.** `light/31`, `dark/21`, `large/21`. The system handle occupies y 1564–1571 T and about 2108–2117 F within Play bounds y 1478–1574 and 2004–2121. It crosses the lower part of the 48 dp target. The triangle remains clear. No failed tap proven. PlayerPresentation.kt pads the expanded top but the rail layout leaves the collapsed row at the system edge. Add the unconsumed navigation-bar bottom inset to peek height and row padding together. Do not double-pad when a bottom bar already consumes it.
4. **Major · all · APPEAR-04 · position and focus.** `player/02`, `large/02`, `dark/02` Position has a visible thumb but the actionable remaining track is #DFE1F9 on #F4F3FC (1.17:1) and #434659 on #1A1B23 (1.84:1). Its extent matters for seeking. T/F `light/31` selected fill on #FAF8FF is 1.22:1 and `dark/21` on #121318 is 2.00:1. P landscape also uses the light fill. T/F `behaviour/09→10` rail focus #E4E2E8 on #FAF8FF is 1.22:1. The inactive track and low-emphasis state layers carry too much information alone. Keep soft fills, give Slider a contrasting inactive track and use a distinct focus outline and selected leading edge. Primary on those selected fills already gives 5.28:1 light and 5.48:1 dark. Recheck against both adjacent colors.
5. **Major · T/F · PTR-03, B4 · Episode row.** `behaviour/11-hover → 11-right` and matrix.log. Hover highlights Play Now. Secondary on the first title opens detail like a primary tap. The log targets the title itself (T x 1064–1587, y 684–724), outside Play. The row's combined click/long-click path lacks secondary handling. Consume the secondary event once and open an anchored menu of existing Episode actions. Maintain ordinary primary and touch behavior. Verify with a physical pointer as well.
6. **Major · all · EDIT-02 · selection.** P `repeat/03→04`, T/F `probes/02→03`. After long press, Ctrl+A (113 + 29) leaves “1 selected” and Select all instead of five. Selection.kt:68 expects key events bubbling from a focused list descendant. The long press in PodListScreens.kt changes the set without ensuring this. Handle the chord in the active selection scope when no text field owns it, or focus the selected row without merging the list. Keep native text selection. The failed transition is observed, key delivery and the proposed cause need a focused keyboard test.
7. **Major · T/F · DRAG-01 · OPML transfer.** `editing/02-settings`, SettingsScreen.kt, IncomingContent.kt:19 and docs/design/android.md under OPML. The design offers choose or drop. Found picker and SEND/VIEW routes, zero app file-drop targets in main source. This is an implementation gap where a Files window can sit beside PodList. Connect URI drop to the same preview as Choose. Preserve explicit Import, cancellation and the picker. No physical drop attempted. Phone reorder has both a gesture and commands.
8. **Minor · all · FLOW-07 · sibling editors.** `editing/06-new-view` pins Create above the IME, `23-f6-02-draft` places it immediately after Name. P y 1370 versus 549 px, a 313 dp region change. F y 1235 versus 519, about 294 dp. T shows the same difference visually, with timestamp mismatch in X. ViewEditor.kt uses a weighted scroller and footer. PlaylistSettingsScreen.kt scrolls the entire form. Share the trailing action region and provide a compact-height fallback that prioritizes the caret.
9. **Minor · all · APPEAR-11 · inconsistent time.** `player/02-f4-02-expanded → 05-f4-05-up-next`. P 2:25 elapsed plus 34:54 remaining implies 37:19. Entries says 2:25 / 45:12. T/F show 2:13 + 35:06 versus 2:13 / 45:12. Same paused item, 7:53 difference. PlaybackService.kt prefers known media duration while rows use stored metadata. Silent test media can create this discrepancy. Reproduce with a known-duration feed, then use the resolved length for both current-item displays or label the catalog estimate. No production timing claim.
10. **Minor · all · START-03, plus T TYPE-06 · Add podcasts.** `probes/22-add-podcasts → 23-back`. Six sentences about import precede the actual podcast search, occupying 80/38/102 dp. T wraps 234 characters into two lines. AddPodcastsScreen.kt:85 always inserts opml_lifecycle. Put that help by the file choice in Settings or show relevant progress only during import. Keep the feed example next to the field and constrain help to a comfortable reading column.
11. **Minor · T/F · COPY-03 · first Library.** `probes/21-empty-library`. With zero subscriptions the left pane offers Add podcasts while the right asks “Choose a podcast to see its Episodes”. AdaptiveFrame.DirectoryPrompt uses only the destination. Pass availability too. Give one useful next action and defer the choice instruction until a podcast exists.
12. **Minor · all · simplicity-not-minimalism · Sleep.** `player/03-f4-03-sleep`. Two adjacent Sleep labels, P y 1642 and 1725 px. PlayerPresentation.kt:442–443 renders both the title and the off-state label. Show the second line only for a running timer, when it can state time remaining.

### Design opportunities and side-by-side acceptance

These are proposed comparisons against the frozen baseline. No implementation or improvement is claimed.

- **Phone · recover editing space first.** Compare P editing/23–25 and behaviour/07 with the same keyboard, draft and active player. The new landscape frame should show Name, Weekend and caret, offer commit without dismissing the IME and restore the unchanged mini transport on exit. Spend less on fixed headers while typing. Expect better adaptability and consistency, the same player identity, and temporarily less immediate access to transport.
- **Tablet · keep the working source visible and operable.** Compare T light/31–35, probes/02–04 and behaviour/09–11 with Solid Explorer's redundant selection cues. The parent remains marked across Episode and Back. Distinct accessible names such as “Library actions” and “Episode actions” identify the two overflows. Right-click stays in place and Ctrl+A selects all five without intercepting field selection. Keep the existing two panes and 48 dp actions. A bounded form column and grouped mini controls should shorten eye and pointer travel while preserving list width. This addresses the keyboard-afterthought pattern without adding another toolbar.
- **Foldable · reserve a visible route to details in tabletop.** In F `behaviour/03-1-tabletop`, Episode and Entries expose only y 1738–1745, under 3 dp before the navigation bar. PlayerPresentation.ControlPane scrolls, so permanent loss is unproven. Reduce vertical gaps in the lower half first, retain touch size and make overflow apparent. In `behaviour/07-1-tabletop` the first Episode spans y 877–1093 and its actions 927–1044 across midpoint 1038. Check a separating horizontal feature in the list scaffold and place actions wholly on one side. At 2× consider a single detail pane when the text lane collapses to 177 dp. Compare with 03-0, 03-2, 03-3, probes/01b and large/10. Keep the clock advancing, artwork on its own side and every secondary action discoverable. Accept reduced simultaneous directory visibility only if queue reading improves and Back preserves selection.

**Shared preference.** Preserve the owner's artwork-only identity. Where art is absent, an Episode-specific visual variation or a small queue ordinal on the fallback could distinguish successive DF items. Keep the full spoken name, strong contrast and one-step Episode access. Test identification with two consecutive Episodes from one show before adding any new mark.
