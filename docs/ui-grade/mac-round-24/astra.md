| Independent visual calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · Project headings | 9.5 | 9.6 | 9.4 | 8.7 | 9.1 | 9.2 | 9.3 |
| BBEdit · Menus & Shortcuts | 8.1 | 8.6 | 8.8 | 7.7 | 7.0 | 7.8 | 8.4 |

# PodList for Mac · Astra · original layout · round 24

I opened the two prescribed PNGs first and fixed these visual scores before consulting the calibration means or viewing PodList. No advance exposure to PodList beyond the assignment and brief. Things 02 earns its 9.26 mean from the project title, aligned checkboxes, blue headings, repeating rhythm and instructional verbs. The faint trial offer and quiet footer tools cost it some clarity and contrast. BBEdit 30 earns 8.06 for keeping menu, item, visibility and key equivalent simultaneously legible in very little space. Perspective icons, truncated menu names and pale “click to set” hold it back. My readings run high against the guide’s Sol / Opus means of 8.64 / 8.64 and 7.81 / 6.73 respectively. These are single-screen judgments before app caps. I use the published thresholds and posture anchors below without a blanket offset.

## Frame

- **Task** — Find Episodes through Subscriptions, saved Views or Search, organize Playlist Entries and keep control of playback while browsing.
- **Target** — Native Mac, SwiftUI with AppKit tables and event handling. Original merge `2cb8fe03f62225a65b87a1b8893e0acaef330a69`, audited against UI_Guidelines `0c0e8dd`.
- **Era** — Current macOS 27.2 (26B123), SwiftPM debug UI-tour build produced by Xcode 27.2. The exact linked SDK is unreported. App-selected Light and Dark, Text Size 100% (29), plus Show Borders runs. System following is in source. No paired tests of fixed system accent, glass tint, Increase Contrast, Reduce Transparency, Reduce Motion or VoiceOver.
- **Posture** — Sovereign personal library while choosing, background listener after Play. Frequent switches between the two make the visible distinction between selection and playback valuable.
- **Audience** — Perpetual intermediates who revisit lists and build queues, with enough inline explanation for a first-time listener.
- **Nearest exemplar** — Things for repeat selection, calm lists and recovery. BBEdit for command coverage. For density, the guide’s Mimestream grade and sidebar gallery provide the closer three-pane analogy. I compared Apple’s macOS 27 Podcasts screenshots 23, 30 and 34 directly with PodList 23, 03 Dark and 29 Dark. Both use leading sources and floating playback, but PodList spends more space on precise position, lists and the Inspector. Its bar crosses the sidebar. Its muted Settings highlight is much harder to read. No displaced traffic lights, browser-style widgets or phone navigation. The extra horizontal strain comes from the grouped actions and expanding Search sharing one run.
- **Character fixed by owner** — Full-width bottom player with centered Episode and progress, native sidebar and Inspector, branded blue accent, selectable appearance, and the Episode / Entry / View / Playlist vocabulary. Keep all five.

**Evidence key.** All PodList paths below are relative to `podlist-grading/mac-round-24/evidence/`. Numbers are the step prefixes in `screens.csv`, both appearances unless qualified. A step plus line number references its TXT and the same `measurements.csv` appearance, step and line. M denotes `menus.txt` lines. Swift basenames refer to `apps/apple/Sources/PodListUI/` unless qualified. I inspected **178 PNGs and 178 corresponding trees** (80 regular and 9 Show Borders per appearance). I viewed ordered image grids with original-size checks and crops of key cases, read every paired tree programmatically, checked node counts and roles against all 24,046 measurement rows, grouped label/title/value combinations, and inspected raw entries for exceptions and key actions. This is an audit of recorded runs, with no local rerun. XCUI roles are public element types. Native subroles, actual speech and key equivalents are outside those dumps. The driver explicitly filters Services and Apple (PodListUITour.swift 2875–89, 3046–64).

## Flows

Baseline is 01–03. All PNGs are 2×. Library measured **1180 × 760 pt** opening, **960 × 1080 pt** Tile Left, **760 × 552 pt** minimum. Settings is 640 pt wide with heights 664, 480, 379, 262, 341 and 573 pt in capture order. Only the 1180 window has the delayed edit run and timing data. Each observation below refers to the corresponding image strip and TXT lines. I matched identities before comparing positions. The CSV predecessor may belong to another run. Coordinates are screen-relative points, with origin (370,190) for the opening window and (0,30) for t/m. Tolerance is 2 pt for unprompted top/left movement. Deliberate navigations, toggles, expansion on focus and resizes are excluded. Settled snapshots do not resolve every 500 ms boundary.

### What moved and what stayed put

1. **Browse and inspect.** `drivers/PodListUITour.swift` 154–228. Subscriptions → New this week → click first Episode → click Hide Inspector → Subscriptions → return → click selected row → ⌥⌘I → Down. At 02→03 the Episodes table narrows 957→687 pt at (594,309). Play Now stays (1118,190), Search (1308.5,207), player Play (514,872), heading (643,190) (02 lines 153/166/172/179, 03 lines 185/198/204/211). Hiding keeps the selected row (04), returning restores selection **and reopens the Inspector** (05→06). The click in 07 is on an already visible Inspector state. It cannot demonstrate reopening by re-click alone. The explicit keyboard toggle hides it in 08 and Down opens it on row two in 09. The second Episode differs across seeds. The selected title and Inspector agree within each run. `MacWindow.swift` 299–309 reopens on nonempty selection changes. This behavior weakens the permanence of Hide for serial browsing.
2. **Find.** 09→10→11→12 clicks the field, types “rice”, adds “zzz”, then presses Escape. Six rows become one, then a designed empty state, then six. Focus flag stays true in 10–12. Search is (1248.5,207) in 10:112 and 11:94, then returns 60 pt right at 12:172. ⌘F goes to Library Search, then a separate click precedes typing (13:112). Starred and All Views follow in 14–15. Scope survives in AX, but compare the identical visible “rice” fields in 10 and 13. “Search” alone in the latter title does little to distinguish the two scopes.
3. **Manage and listen.** Default → select Entry → History → Listening Timeline → Commute (16–20). “Current Entry” in 16:85 identifies playback position independently of highlighted selection in 17. ⇧⌘N opens a 420 × 189 sheet, Name (934,540) and Create Playlist (1035,616) stay fixed as “Weekend” enables creation (21–22:151–158). Cancel, open Market Hours, expand Description (23→24), then Default → click Open Now Playing → Details → click player title to collapse (25–26). Chapters and Up Next start at y353 (25:20/23), Play moves deliberately to (514,270) and stays there on tab change. ⌘, opens Settings and pointer selection visits six panes (27–32). No playback start, continuous seeking or creation commit is established by these steps.
4. **Delayed Undo.** The first 40→41→42 runs end with an unresolved Search locator after release. Separately, `drivers/Supplement.swift` 1332–72 selects “When a currency disappears”, presses Delete, selects “Inflation, explained with sandwiches”, clicks Undo, clicks the prelocated Search point, types “Inflation”, captures 42b and releases the hold by notification. At 40b→41b, three Entries become two and Undo is visible. At **41b→42b**, Search and Inspector controls already give way to overflow. The pending frame still shows two rows, with no exposed field value. **42b→44 is the late change.** With no further user action, the Inspector returns and the same selected Entry’s Play from Here moves **270 pt left** from (1114,359.5) to (844,359.5), Light 87→88 and Dark 88→89. Its row stays at y350 and shrinks 955→685 pt. That row’s primary play target fails FLOW-01. The Commute heading, toolbar Play Now and player Play stay at (643,190), (1077,190) and (514,872). The status line fits Undone, Show Restored Entries and Redo above the table (44 Light 64–66). The restored third row is present, the second remains selected. Clicking Show Restored Entries in 45 selects the third and closes the Inspector. No evidence proves the full query reached a field or was subsequently erased. The guard in `LibraryModel.swift` 1635–66 checks origin and matches before automatic reveal. It offers a manual reveal on divergence. This is consistent with 44, without identifying what triggered that guard.
5. **Width and input.** Supplement 46→51 shrinks the window, clicks, toggles, shows the sidebar and opens Subscriptions. The scripted return stops with the earlier View above the visible sidebar. `drivers/Widths.swift` 154–218 separately scrolls to targets and completes t01–17 then m01–17. The minimum inherits the preceding tiled session, explaining why m13 already shows selected “Weekend” and m16 already shows Details. At t03 the 467 pt table keeps Published but sheds Length and State. At m03 the sidebar yields to the Inspector, leaving 492 pt and Length. State reduces to a small progress symbol (EpisodeTableLayout.swift 32–39). Source list scroll is 0.984 at m05. m06 returns to the selected item. Mouse re-selection and Down move to the second row in m07→08 and t07→08.
6. **Lost visible filter.** t08:172→t09:112 shows Search expanding left from x718.5 to 658.5 with “rice”, one match, focus true. Escape restores six at t10. At **m08:143→m09:142** a visible field at (518.5,47,180.5,18) is replaced by “more toolbar items” at (715,37,38,38). After identical click/type steps, six rows remain, row two is gray, and the field is still absent at m10 after Escape, in both appearances. Table and Inspector scroll values stay zero. The precise first responder is unknown. This is a visible failure to complete the same filter, even without a proven focus transfer or data loss. New Playlist stays fully on-screen at m13–14, Name (354,276) and Create (455,352), Cancel returns to the list (m15). Player panel tops align at y193 tiled and 269 minimum (t16:20/23, m16:20/31). Collapsed player height grows **86→162 pt** (t03:150, m03:121). The last row starts at y398 behind the player from y408 (m03:65/121). The scroller and bottom insets suggest a way out, but there is no end-scroll capture.

### Response evidence

`timings.csv` rows 2–8 and 9–15, supplemental `recordResponseTimings` and each `timings.txt`. Each cell is nearest-rank **p75 ms, 5/5 samples** in that appearance, without the deliberate hold. Tart VirtualMac2,1, four virtual CPUs, 8 GiB, local seeded demo Library, no CPU throttling or injected network faults. Event to target timestamp of first display-link frame after the **named result** appears, potentially up to a frame late (TourResponseTiming.swift 129–163). Editor focus is a separate event.

| Step | Light | Dark |
|---|---:|---:|
| Sidebar → New this week list | 533.8 | 623.2 |
| Click → selected title, opening Inspector | 323.4 | 289.9 |
| Click → selected title, already open | 192.4 | 219.9 |
| ⇧⌘N → New Playlist sheet | 567.9 | 653.4 |
| ⇧⌘N → editable Name focus | 161.3 | 149.7 |
| ⌘, → Settings window | 287.7 | 238.4 |
| Final e in rice → filtered result | 203.1 | 134.6 |

The list and sheet are consistently slow to appear in this VM. All six p75 results for list, sheet and Settings exceed 200 ms. Focus precedes the visible sheet. The Inspector opening phases (input to handling / handling to body / body to frame) are 179.4 / 10.7 / 143.0 Light and 183.0 / 9.5 / 95.4 Dark. With the pane open they are 126.9 / 21.6 / 52.4 and 125.8 / 20.7 / 60.4. Independent percentiles cannot be summed. Deferred facts fall outside the title interval. The runner times selected **results** and never excludes an earlier highlight, pressed state or other acknowledgment. I therefore leave the rubric’s first-visible-response test unresolved. No refresh rate, key echo, busy onset, final settle, sustained hitch or main-thread stall trace. Results do not predict production hardware.

## Cross-screen inventory

“None” means absent in the recorded state. Grouped siblings share the listed treatment in both appearances and their width variants. **Sync** is the small neutral cloud and “Up to date” at top leading under the toolbar, distinct from an edit confirmation. **Transport** is the neutral leading circular Play in the bottom player with title, time and queue to its right. **Tools** means the symbolic toolbar play action before Add and More, dark/light primary ink or dim when unavailable. **Pane strip** is the top Settings icon-and-title row with blue selected label.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions 01/05/51/t05/m05 | None, Sync | None | None | None | None | None | Leading Podcast rows, blue trailing chevrons, Transport | Neutral grouping line above list |
| Views 02–12/14/46–50/t02–10/m02–10 | None, Sync | None | None | None | 11 center gray magnifier, No Matching Episodes, Edit View… / Clear Search | None | Tools, trailing row Play, Transport | Gray rule summary above table, recovery sentence at 11 |
| Search 13 | None, Sync | None | None | None | None | None | Tools, trailing row Play, Transport | Count and neutral Create View… above results |
| All Views 15 | None, Sync | None | None | None | None | None | Named rows with counts, Transport | None |
| Episode / Entry Inspector 03/17/m03 | None | None | None | None | None | None | Centered Play under facts, small action group below | Download state, Position and membership below actions |
| Entries 16/17/20/40–45/t11–12/m11–12 | 44 upper leading “Undone: Remove from Playlist”, neutral | None | None | 41/b upper trailing Undo Remove from Playlist, 44 Show Restored Entries + Redo, 45 Redo | None | None | Tools, Play from Here per row, Transport | Blue icon plus Current Entry next to podcast |
| History / Timeline 18/19 | None, Sync | None | None | None | 18 center gray clock, No History | None | Top section picker, Play This Playlist centered in empty History, Transport | Explains which plays count below empty title |
| New Playlist 21/22/t13–15/m13–15 | None | None | Name above footer, blue focus ring | None | None | Dimmed parent, white/charcoal sheet | Create Playlist bottom trailing, gray → blue, Cancel alongside | Name plus Playlist Name prompt |
| Podcast 23/24 | None, Sync | None | None | None | None | None | Tools, row Play, Transport | Description disclosure and local download choice above table |
| Now Playing 25/26/t16–17/m16–17 | None | None | None | None | No Chapters, gray list symbol in left pane | None | Transport moves to top, Switch Playlist right, Details Play and Add inline | Show Notes under Details, queue count under Up Next |
| Playback 27 | None | None | None | None | None | None | Pane strip, trailing choices and switches | Gray playback placement and ordering explanations |
| Playlists and Podcasts 28 | None | None | None | None | None | None | Pane strip, trailing retention/refresh choices, neutral Import/Export below | Gray sync and import continuity copy |
| Appearance 29 | None | None | None | None | None | None | Pane strip, trailing Theme, Text Size, swipes | Gray size and View shortcut-path explanation |
| Help 30 | None | None | None | None | None | None | Pane strip, leading neutral buttons | Getting started, Listening stats, PodList Help and keyboard shortcuts |
| Server 31 | None | None | None | None | None | None | Pane strip, pairing field, disabled Pair This Mac, Disconnect below | Address above pairing |
| Automation 32 | None | None | None | None | None | None | Pane strip, Open Shortcuts and trailing switches | Consequences beside MCP and command-line choices |

**Mismatches.** The zero-content treatment changes from centered title, guidance and actions in 11/18 to a bare upper-pane No Chapters in 25/t16. The absence of publisher chapters needs less instruction, but the difference is visible. At the same minimum width the list filter is visible on m08 and inaccessible inline on m09–10 and m11–12. That mismatch affects the search task. In contrast, 16 “Play This Playlist” becoming 17 “Play Now” occupies the same toolbar position and reflects a different target. The expanded player is a different mode. 30 also changes the capitalization of Getting Started and Listening Stats from the menu wording. No further same-kind placement or semantic color mismatch is established. No observed errors to compare.

### Contrast and boundaries

I sampled the original 2× PNGs with ImageMagick, converted Apple Virtual ICC to sRGB, and computed WCAG relative luminance. The rectangles below are pixel x,y,w,h. I used repeated interior ink and local dominant background, excluding antialiasing fringes. The Settings pill has a slight gradient. Ratios are local estimates, with the lower passing/failing comparison shown to two decimals. These same samples repeat with Show Borders (03 and 28a). No claim covers arbitrary scrolling backdrops.

| Role and crop | Light foreground / background | Dark foreground / background |
|---|---|---|
| 03 sync 524,120,100,30 and row subtitle 555,440,130,30 | 606060 / FFFFFF · 6.29 | A0A0A0 / 242222 · 6.05 |
| 03 selected Episode 557,319,192,30 | FFFFFF / 193CAD · 9.17 | FFFFFF / 1C35A6 · 9.96 |
| 03 player subtitle 1090,1396,140,25 and elapsed time 605,1442,65,30 | 606060 / F6F6F8 · 5.83 | A0A0A0 / 2A2A2F · 5.46 |
| 03 toolbar count 550,52,106,25 | 808080 / FFFFFF · **3.95** | 959494 / 2B2A2A · 4.73 |
| 29 Appearance pane label 584,120,124,32 | 2146BE / FDFDFD · 7.69 | 435FDD / 494846 · **1.71** |

The count is recurring small text below 4.5 in Light. This also appears across the list family (02/03/16), so the contrast failure is major under the recurring-role rule. The Dark selected Settings label falls even below the guide’s 2.5 system-accent floor. The pane title above remains readable. Borders 02/03 visibly outline sidebar creation, row Add/Play and Inspector actions. The transport gets an extra small outline inside its existing Play circle. Settings groups, fields and switches gain edges, with the same paired dimensions. The border change does little for the blue ink. Borders 13 also outlines the sheet controls with the Inspector visible behind the sheet, a different parent state from regular 21. The bar still overlaps scrollable content. `MacIconLabel.swift` 5–29 and `MacGlass.swift` 6–39 provide shape overlays and opaque fallbacks. Show Borders is a distinct preference from Increase Contrast.

## Checklist

**58.0% coverage** · 87 decided of 150 applicable · 71 pass · 16 fail · 63 N/O · 19 N/A · 169 total.

- **2 blocker failures** — AX-01, MENU-02.
- **8 major failures** — FLOW-01, CTRL-03, CTRL-07, DRAG-04, APPEAR-04, TYPE-04, WIN-05, TOOL-02.
- **6 minor failures** — LIST-04, PTR-04, COPY-03, COPY-04, MENU-05, TOOL-03.
- **N/O** — FLOW-02, FLOW-03, FLOW-04, KEY-01, KEY-04, KEY-05, KEY-06, KEY-07, DLG-02, DLG-03, DLG-06, DLG-08, CTRL-05, LIST-05, DATA-01, DATA-06, DRAG-03, DRAG-05, DRAG-06, DRAG-07, PTR-03, PTR-05, APPEAR-03, APPEAR-05, APPEAR-08, APPEAR-11, TYPE-05, COPY-02, AX-03, AX-04, AX-05, START-01, START-04, START-05, EDIT-02, RESP-01, RESP-02, FOOT-02, MENU-06, APP-01, APP-03, FILE-03, WMENU-02, WMENU-03, HELP-01, HELP-02, TEXT-01, TEXT-02, WIN-01, WIN-02, WIN-03, WIN-06, WIN-09, WIN-10, SIDE-05, SIDE-06, SET-06, SYS-01, SYS-02, SYS-05, SYS-06, SYS-07, FOOT-01.
- **N/A** — DLG-09, CTRL-02, LIST-03, DATA-02, DATA-03, DATA-08, COPY-05, START-06, START-07, FILE-01, FILE-02, FILE-04, FILE-05, FMT-01, FMT-02, EXTRA-01, EXTRA-02, EXTRA-03, EXTRA-04. See the corresponding rows for dependencies.

Evidence is scoped to the given captures and implemented paths. N/O rows state the missing observation. N/A rows identify the absent feature or parent. Failures include the checklist severity. M references the frozen menu inventory. Code references without extensions are Swift files.

| ID | Verdict | Severity if failed | Evidence or limit |
|---|---|---|---|
| FLOW-01 | fail | major | Late selected-row action moves 270 pt, 42b→44 Light 87→88, Dark 88→89. See Flows. |
| FLOW-02 | N/O | — | 10–12 focus true, m08→09 scroll values stable but Search disappears and recipient is unknown. No full focus or announcement log. |
| FLOW-03 | N/O | — | 42b already lacks Search before release. No readable before/after draft for 44 despite a protective origin check. |
| FLOW-04 | N/O | — | m13–14 Name and both actions clear the dimmed bar. 41b/44 follow-ups wholly visible at the tested Undo width. Minimum-width Undo and errors unobserved. |
| FLOW-05 | pass | — | 25, t16 and m16 section picker and Up Next tops agree exactly. The shared nowPlaying.layout.sections region is 602, 922 and 318 pt high respectively. The queue reserves footer space below its independent scroll area. |
| FLOW-06 | pass | — | 10→11 replaces results with actionable empty content. 18 and 25 explain absence. Sheet label survives typing. |
| FLOW-07 | pass | — | 02/13/14/23 Play precedes Add, row play stays at title-cell end, 21/22/t14/m14 create trailing. Selection changes target in 16–17. |
| KEY-01 | N/O | — | No Full Keyboard Access traversal or trap test. Widths 177–204 uses a pointer to focus Search. |
| KEY-02 | pass | — | LibraryCommands 135–145 and 193–195, EpisodeEditingViews 608–617, PlaybackCommands 120–153 retain New, Import/Open, Find, Undo, text navigation and sheet cancellation. |
| KEY-03 | pass | — | KeyboardShortcuts 10–64 and LibraryCommands 117–145 group ⌘ and ⇧⌘ commands. ⌃⌘S is the system sidebar binding. |
| KEY-04 | N/O | — | Name focused on open (21, timings), text caret visible at 10. No reverse Tab loop or focus destination at m09. |
| KEY-05 | N/O | — | Help uses ordered ⌥⌘I and ⇧⌘N (ConnectionViews 116–130). Menu equivalents, localization and mirroring unavailable. |
| KEY-06 | N/O | — | No alternate keyboard layout. MenuCommandActions 49 uses bracket for Back. |
| KEY-07 | N/O | — | MacRowScroll 224–262 handles list keys. No Page/Home/End or error-sound run. |
| KEY-08 | pass | — | Help grid and prose cover Space, Return and shortcuts (ConnectionViews 103–135), editing protected by PlaybackCommands 80–153. |
| DLG-01 | pass | — | Delete acts inline 40b→41b. Permanent deletion and opening without changes warn (PlaylistSettingsViews 311, SharedLibraryRecoveryViews 52). |
| DLG-02 | N/O | — | Specific recovery title in SharedLibraryRecoveryViews 52. Runtime question copy and wrapping absent (PlayingQuestion 38–39). |
| DLG-03 | N/O | — | Permanent delete has two verbs. PlayingQuestion 40 iterates runtime answers. No observed full button set. |
| DLG-04 | pass | — | Cancel exits at t14→15 and m14→15. PodListSheet footer and PlaybackCommands 120–154 route Escape and ⌘. with trailing default at 22. |
| DLG-05 | pass | — | Destructive and cancel roles, no destructive default binding (PlaylistSettingsViews 311–314, SharedLibraryRecoveryViews 52–55). |
| DLG-06 | N/O | — | One usable 420 × 189 sheet at 21/t13/m13. Other-window interaction during modality untested. |
| DLG-07 | pass | — | 21–22 and m14 pair Cancel and Create Playlist, no third exit. PodListSheet 37–45 shares footer. |
| DLG-08 | N/O | — | Add Podcasts is a UtilityWindow (PodListMac 160). Activation, dragging and Mission Control untested. Inspector is embedded. |
| DLG-09 | N/A | — | No app-owned editing popover in the scoped Mac paths. Menus and system sharing pickers have separate rules. |
| CTRL-01 | pass | — | 16–19 three section choices, 25–26 two text segments, 27–29 exclusive pop-ups and independent toggles. Six Settings tabs. |
| CTRL-02 | N/A | — | No parent/child checkbox hierarchy in settings or captured forms. Independent toggles only. |
| CTRL-03 | fail | major | 10/13 show just a magnifier and query after prompts vanish. MacWindow 1397–1427 supplies AX scope only. Name persists at 22 and pairing is secure. |
| CTRL-04 | pass | — | LibrarySettingsScreens 440–476 uses 88 pt localized seconds fields, staged validation and specific inline errors. Blank Name disables creation (21). |
| CTRL-05 | N/O | — | Custom subtitle NSButton clears cell highlights (NativeEpisodeCell 202–210). No pressed capture to establish remaining feedback. |
| CTRL-06 | pass | — | 03 and EpisodeEditingViews 75–153, 315–347 keep Play and Add visible outside the related More actions. |
| CTRL-07 | fail | major | Same visible query in 10 and 13, no persistent local versus Library marker. MacWindow 1372–1428 defines caption but renders only prompt. No history shown. |
| CTRL-08 | pass | — | OPMLImportContent 29–68 gives per-feed results, measured progress and cancel-after-current. StoredEpisodeList 101 shows indefinite loading for unknown work. |
| LIST-01 | pass | — | 01 sidebar outline, 02/16 flat Episodes and Entries tables, 19 Episode/Date. NativeEpisodeTable 846–853. |
| LIST-02 | pass | — | 02 Episode, Published, Length, State and 16 Entry, Position are concise title-case nouns. 15 titled Views. |
| LIST-03 | N/A | — | Tables offer column resizing, no header sort action found. View rules set sort order (02), Entries have authored order (16). |
| LIST-04 | fail | minor | m09 “Who sets t…” and “The long lif…” lose endings. 19 clips date endings. NativeEpisodeCell uses tail truncation. |
| LIST-05 | N/O | — | Sidebar section disclosure visible in Dark 42b. No Option-click or persistence sequence. |
| LIST-06 | pass | — | 03/06 retain current source and list selection across focus. 16–19 segment state follows section, 29 shows current Theme. |
| LIST-07 | pass | — | Click and Down work in 07–09 and t07–08. NativeEpisodeTable 197, 251–254, 323–326, 377 onward wires activation and custom type select. MacRowScroll 224–262 routes keys. |
| DATA-01 | N/O | — | m13 retained Weekend and LibrarySettingsScreens 447–475 stores drafts. No failed-save or quit-during-edit round trip. |
| DATA-02 | N/A | — | No editable file document or document dirty state. The Library is managed data. |
| DATA-03 | N/A | — | No autosaved document model, so no Revert To or version browser. |
| DATA-04 | pass | — | EpisodeEditingViews 605–617 and MacTextUndo 90–136 route ⌘Z/⇧⌘Z to text or named history. PlaylistEditingModel 290–394 maintains inverses. 41b→44 demonstrates one Undo. |
| DATA-05 | pass | — | 44 shows restored row and offers Show Restored Entries. 45 selects it. LibraryModel 1635–66, 1712–15 protects a later selection. |
| DATA-06 | N/O | — | WindowRestoration 123–143 and MacWindow 310–314 persist context. No relaunch proving scroll, geometry and selection together. |
| DATA-07 | pass | — | LibrarySettingsScreens 612–638 uses NSOpenPanel/NSSavePanel and meaningful PodList.opml export name, default browsing and extension behavior. |
| DATA-08 | N/A | — | No document windows or registered editable documents. OPML is interchange. |
| DRAG-01 | pass | — | LibraryDrops 23–108 accepts feed URLs/files, EpisodeTransfer 47–79 exports data, PlaylistContentView 105–114 supports insertion. M File Import, Episode Add/Move provide alternatives. |
| DRAG-02 | pass | — | EpisodeTransfer 84–88 chooses same-list move versus copy, NativeEpisodeTable 761–778 reads Option at acceptance. LibraryDrops 32 proposes copy. |
| DRAG-03 | N/O | — | Import review precedes commitment (OPMLImportContent 18–25). No conclusive coverage of undo across all drop types, including partial batches. |
| DRAG-04 | fail | major | EpisodePasteboardProviders 138–143 advertises plain string, URL, then typed Episode for stored drags, least specific first. NativeEpisodeTable 770–778 does accept multiple typed items. |
| DRAG-05 | N/O | — | NativeEpisodeTable 763–766 draws insertion cue, M Episode offers drop retry. No observed onset, drag image or source reset. |
| DRAG-06 | N/O | — | PlaylistContentView 110–121 supplies placeholders. No edge-autoscroll, slow-drop and selection trace. |
| DRAG-07 | N/O | — | No one-motion drag or inactive-window selection trial. |
| PTR-01 | pass | — | MacWindow 677–740 and NativeEpisodeTable 678–694 target objects. EpisodeEditingViews 104–151 filters unavailable membership, download and share commands in context. |
| PTR-02 | pass | — | EpisodeTableContextMenu 15–39 uses empty key equivalents and separators. EpisodeEditingViews 75–153 keeps destination subgroups in the menu bar and one main context divider. |
| PTR-03 | N/O | — | MacEpisodeSwipes and NowPlayingSheet have gesture handling. No pointer-shape or trackpad test. |
| PTR-04 | fail | minor | PlayerViews 144–159 uses only the Episode title for the title button tooltip. Action Open/Close is in an AX hint. NativeEpisodeCell 208–224 has stronger action text. |
| PTR-05 | N/O | — | NativeEpisodeTable 678–694 resolves the clicked ID without first selecting. No screenshot of target outline or dispatch across multiple selections. |
| APPEAR-01 | pass | — | LibrarySettingsScreens 167–181 and MacAppearanceController observe defaults and restore nil application appearance for System. 03/29 demonstrate both overrides. Live OS flip untested. |
| APPEAR-02 | pass | — | MacAppearance uses accentColor and appearance-dependent Multicolor handling. NativeEpisodeCell 720–736 uses selection ink. No observed fixed-accent override test. |
| APPEAR-03 | N/O | — | Borders 02/03/13 and Settings show added edges. MacGlass 6–39 supplies fallback. No Increased Contrast / transparency matrix or combined run. |
| APPEAR-04 | fail | major | 29 Dark 1.71 under 2.5 floor, 03 Light count 3.95 under 4.5. See measurement ledger. Unbounded backdrops unverified. |
| APPEAR-05 | N/O | — | NowPlayingSheet 335 reads Reduce Motion, MacWindow 1427 animates field width. No motion-preference run. |
| APPEAR-06 | pass | — | 03 separates controls from flat tables and notes. MacGlass 35 and EpisodeInspector 556 apply glass to actions. |
| APPEAR-07 | pass | — | MacGlass 26–39 uses regular material and opaque fallback. 03 Inspector tools use one surface with plain symbols. |
| APPEAR-08 | N/O | — | Current edge-to-edge sidebar and bar in 03/m05. No full scroll-through test under all floating controls. |
| APPEAR-09 | pass | — | 03/23/25 consistent familiar Inspector, play, share, star, timer and skip marks aligned to labels. |
| APPEAR-10 | pass | — | 03/25 distinguish transport by tone and placement. Borders 03 adds outlines. NowPlayingSheet uses a mode transition. |
| APPEAR-11 | N/O | — | End states only. No refresh-by-refresh loading or flash evidence. |
| TYPE-01 | pass | — | NativeEpisodeCell 294–302, 514–523 uses system body and small caption metrics, Settings uses semantic roles. The 9.52 pt initials at 811–815 are artwork, redundant with adjacent names. |
| TYPE-02 | pass | — | 03/24/27 regular body and secondary copy, semibold/bold titles, aligned digits. NativeEpisodeCell 70/522. |
| TYPE-03 | pass | — | NativeEpisodeCell 294–302 and MacTextSize 36–55 use system text, including caption roles. |
| TYPE-04 | fail | major | NativePodcastLinkButton is a plain AppKit button laid out at subtitle height with direct NSButton hit testing, NativeEpisodeCell 187–213, 294–301, 424–428. 03 Market Hours is 75 × 16 pt, under 20 pt tall. See target distinction below. |
| TYPE-05 | N/O | — | 24 has legible leading and 03→m03 retains identity through Inspector. No enlarged captures verifying hierarchy and retention. |
| TYPE-06 | pass | — | 24 expanded description, first three full lines about 79/77/75 characters, about 19 pt pitch on body type. No dense paragraph block. |
| TYPE-07 | pass | — | 03/24/27–32 use weight alone for emphasis. NativeEpisodeCell underlines the podcast link on hover. Only abbreviations and artwork initials in caps. |
| TYPE-08 | pass | — | 18 “Playlist’s”, 21 “New Playlist…” launcher and M typographic ellipses, 03 title/subtitle separator in tree. Feed copy excluded. |
| COPY-01 | pass | — | 11 Clear Search, 21 Create Playlist, 41 Undo Remove from Playlist, Help “Click” and “Double-click” (ConnectionViews 109–117). |
| COPY-02 | N/O | — | No fault capture. LibraryDrops 59–108 and LibrarySettingsScreens 430–436 have specific retry text, but cross-surface recovery untested. |
| COPY-03 | fail | minor | 11/18 have useful next steps. 25 and t16 No Chapters gives no explanation or direction to Details. |
| COPY-04 | fail | minor | 30 Getting started / Listening stats versus M Getting Started / Listening Stats. PlayerViews 116/132 uses title-case help alongside sentence-case skip help at 430. |
| COPY-05 | N/A | — | No model-generated content in these workflows. The Automation pane configures tools. |
| AX-01 | fail | blocker | 31:9–10 and Borders 29:9–10 in both themes show static Pairing code or link followed by enabled unnamed type 50. LibrarySettingsScreens 203 confirms SecureField. See AX note below. |
| AX-02 | pass | — | 16 Current Entry text and symbol, 03 filled row plus count and Inspector, 14 Starred text and 44 Undone wording. |
| AX-03 | N/O | — | MacTextSize 7–28, 55–83 supports 100–200% in 10% steps. StoredEpisodeList 117 switches to reading list. No enlarged retention test. |
| AX-04 | N/O | — | M Controls and Episode offer gesture alternatives. Voice Control and Switch Control not exercised. |
| AX-05 | N/O | — | 03 and 26 show transport, times and Show Notes. No audible cues, auto-advance or equivalence trial. |
| START-01 | N/O | — | 01 already populated after readiness checks. No cold-start trace. |
| START-02 | pass | — | LibrarySettingsScreens 479–533 Hide Getting Started persists on disappearance through LibraryEditingModel 111–140. M Help reopens it. |
| START-03 | pass | — | 11/18 contextual next steps, Help at 30, dismissible Getting Started and matching tasks in ConnectionViews 103–135. |
| START-04 | N/O | — | No first-use permission requests or launch permission timeline captured. |
| START-05 | N/O | — | No native prompt or Mac purpose-string set in this evidence. |
| START-06 | N/A | — | No required account sign-in. M Connection offers Start on This Mac. Server pairing is optional. |
| START-07 | N/A | — | No account creation, so no account deletion dependency. |
| EDIT-01 | pass | — | M49–50 Undo/Redo lead. MacTextUndo 90–101 and EpisodeEditingViews 608–617 derive contextual titles, consistent with 41b/44. |
| EDIT-02 | N/O | — | M Edit standard selectors and Delete at 40b→41b. No complete active-responder clipboard and insertion test. |
| EDIT-03 | pass | — | M60–68 Edit › Find includes standard system selectors. PodListMac 147 installs TextEditingCommands, ⌘F searches Library (13). |
| EDIT-04 | pass | — | M Edit exposes spelling, substitutions, transformations, speech, dictation and emoji. Text dispatch tested separately. |
| EDIT-05 | pass | — | EpisodePasteboardProviders 122–157 exports useful selection text and URL. ShareLinks 13–16 writes both. No styled destination. |
| RESP-01 | N/O | — | Named results exceed 200 ms repeatedly, including 533.8/623.2 for sidebar. Earlier visible acknowledgment and busy onset not instrumented. See timing table. |
| RESP-02 | N/O | — | Final e → filtered list is not key echo. No two-frame or gesture hitch trace, refresh rate unrecorded. |
| FOOT-02 | N/O | — | No sustained scroll trace or measured 250 ms main-thread hang. End-to-end display latency alone cannot establish one. |
| MENU-01 | pass | — | M5–367 PodList, File, Edit, View, Podcast, Saved Views, Episode, Playlist, Controls, Window, Help. Appropriate for managed content. |
| MENU-02 | fail | blocker | 25:25 / 26:33 Switch Playlist and dark/m01:108 relative timer step have no counterpart in M217–300 or the command sources. See parity analysis. |
| MENU-03 | pass | — | M111–129, 172–215, 245–300 retain disabled commands and groups alongside available ones. PlaybackCommands 16–24 and MacWindow 1481 update Play/Pause and Inspector actions. |
| MENU-04 | pass | — | M31–41 New Window, New View…, Import OPML…, M235–242 Delete Permanently…, Rewind to Here…, Rename Playlist… use action and input distinctions. |
| MENU-05 | fail | minor | M253–271 Controls › Playback Speed › This Podcast › 0.5× requires two submenu layers. Icon alignment unseen. |
| MENU-06 | N/O | — | M44–45 Close/Close All and Window alternates present. Modifier count and separate discovery unknown. |
| APP-01 | N/O | — | M7 isolated About PodList. Version and copyright in opened panel unseen. |
| APP-02 | pass | — | M9 Settings…, recorded ⌘, → 27, own standard SwiftUI Settings scene (../PodListMac/PodListMac 164). |
| APP-03 | N/O | — | Services intentionally filtered from M. No selection-to-service round trip. |
| APP-04 | pass | — | M23–27 Hide PodList, Hide Others, Show All, Quit in order, system handling retained by PodListMac 143–159. |
| FILE-01 | N/A | — | No file-backed creation or opening workflow. OPML goes through import staging (PodListMac 133–136). |
| FILE-02 | N/A | — | No recent document model → FILE-01. Recent feeds are not documents. |
| FILE-03 | N/O | — | M44 Close, M View/Window include tab actions. No tabbed capture or close dispatch test. |
| FILE-04 | N/A | — | No document duplication or document export → FILE-01. Library OPML interchange only. |
| FILE-05 | N/A | — | No Print or Page Setup workflow in M29–46. |
| FMT-01 | N/A | — | No formatted-text editor. Read-only notes in 26. |
| FMT-02 | N/A | — | No formatting controls → FMT-01. |
| VIEW-01 | pass | — | M111–129 tab handling, Sidebar, text sizing, Inspector, Description, Listening Stats and system Enter Full Screen. |
| VIEW-02 | pass | — | M118–129 and Window M301 onward separate visibility from management. LibraryCommands 97–121, MenuCommandActions 247 and MacWindow 1481 compute titles. |
| WMENU-01 | pass | — | M301–358 has Minimize, Zoom and Bring All to Front. |
| WMENU-02 | N/O | — | Standard Zoom exposed separately from Full Screen. No observed toggle and restore. |
| WMENU-03 | N/O | — | M358 lists Commute (3 Entries). Single eligible window cannot test sort or excluded panel behavior. |
| HELP-01 | N/O | — | M359 onward last menu and genuine PodList Help scene with task guidance (ConnectionViews 102–138). ⌘? behavior unverified. |
| HELP-02 | N/O | — | M361–367 search field, table, documentation, divider and one supplement. No Help search results or Help Book run. |
| TEXT-01 | N/O | — | Search is a SwiftUI TextField and 22 accepts edits. Control bindings and user overrides untested. |
| TEXT-02 | N/O | — | M Edit contains spelling etc. No replacement, disablement or dispatch proof in a live field. |
| WIN-01 | N/O | — | 01–26 standard primary frame from WindowGroup. Tiling recorded, no minimize, zoom/full-screen and close exercise. |
| WIN-02 | N/O | — | 03 vs 10 and 21 show active, secondary selection and attached sheet cues. No complete key, main/non-key and inactive comparison. |
| WIN-03 | N/O | — | 03/t03/m03 reflow columns, m03 player covers lower row at rest. Cannot prove loss at full scroll or on other displays. Focused Search loss counted under TOOL-02. |
| WIN-04 | pass | — | 03 New this week, 16 Default with count and status, M358 Commute (3 Entries), 27–32 pane-specific titles. |
| WIN-05 | fail | major | Bottom transport contains playback information and actions only. Relative adjustments have no menu counterparts (M245–300, PlayerViews 392–410). Error duplication and final-row clearance unresolved. |
| WIN-06 | N/O | — | M129 system full screen and Window tiling entries. Tile Left alone cannot establish full-screen reach or Dock reveal. |
| WIN-07 | pass | — | M31/34, LibraryCommands 140, MacWindow 685/710 open a second comparison destination. PodListMac 160–168 names auxiliary purposes. |
| WIN-08 | pass | — | PodListMac 107–113 WindowGroup for LibraryWindowTarget and M31 New Window. 21 sheet preserves working context and 03 uses embedded detail. |
| WIN-09 | N/O | — | Native title region visible at 02. Drag, double-click preference and full-screen controls untested. |
| WIN-10 | N/O | — | 46–51 and t/m only record settled sizes, no live frame or pointer trajectory. |
| TOOL-01 | pass | — | 03/16 sidebar toggle and title lead, section picker and common actions follow, Search and Inspector trail. |
| TOOL-02 | fail | major | Opening 03 fits. t09 works. m08→09 loses Search and Inspector controls to system overflow on attempting to type, retained through m10. MacWindow 423–449, 1394–1427. |
| TOOL-03 | fail | minor | 16–19 have four distinct groups even after excluding leading navigation. Section picker, symbol group, Search, Inspector. MacWindow 423–449 separates them. 03 fits three on this reading. |
| TOOL-04 | pass | — | 03/17 neutral system symbols with no competing prominent fills, 25 Close (PlayerViews 116). |
| TOOL-05 | pass | — | MacWindow 408–449 ToolbarItems for navigation and Episode actions. 27–32 switches stay in forms. |
| TOOL-06 | pass | — | No user-customizable toolbar evident. Hidden Inspector has View, ⌥⌘I and a toolbar item (04/08, MacWindow 1196/1481), Now Playing via M296 and title. |
| SIDE-01 | pass | — | 01 visible leading Views, Playlists, Library. m01 preserved where feasible. |
| SIDE-02 | pass | — | 01/16 section and item only. Detail proceeds in table then Inspector. |
| SIDE-03 | pass | — | 03/04 and m08 show Inspector and Sidebar toggles. M118–129, LibraryCommands 117–122 and MacWindow 1481 bind ⌃⌘S and ⌥⌘I. Overflow at m09 accounted under TOOL-02. |
| SIDE-04 | pass | — | 02–04/06/17/23 source matches heading, and persistent row selection agrees with detail. Hidden pane at m03. |
| SIDE-05 | N/O | — | Fine vertical rules at 03/t03. No explicit divider stop test. |
| SIDE-06 | N/O | — | m05 shows a scrollable list. No Sidebar Icon Size or reach-at-bottom test. |
| SET-01 | pass | — | 27–32 share one Settings window. 23 local downloads and 16 Playlist settings stay near their object. |
| SET-02 | pass | — | 29 and LibrarySettingsScreens 167–181, MacAppearanceController restore System as the default. MacIconLabel 5–29 reads Show Borders. |
| SET-03 | pass | — | 27–32 stable selected noncustomizable pane row, heights vary by pane with dimmed window controls. ConnectionViews 58–97. |
| SET-04 | pass | — | 27–32 matching pane titles. Selection backed by PodList.settingsPane in AppStorage (ConnectionViews 60–80). |
| SET-05 | pass | — | 27–29 changes bind directly or commit on field validation without a page-level Save. LibrarySettingsScreens 167–183, 440–476. |
| SET-06 | N/O | — | 29 zoom dimmed, reopening after relaunch untested. |
| SYS-01 | N/O | — | ../PodListMac/AppIntents 79–208 provides Play, Pause, Now Playing and Add Current Episode. Listing and execution in Shortcuts untested. |
| SYS-02 | N/O | — | ../PodListMac/PodListMac 189–213 receives selected feed addresses, ConnectionViews 112 describes Add to PodList. Installed Services registration and actual availability unverified. |
| SYS-03 | pass | — | M145–148/240 Copy PodList Link and PodListMac 115–135 route typed links to Library. ConnectionViews 112 documents browsing-only semantics. |
| SYS-04 | pass | — | MacWindow 740 ShareLink and ShareLinks expose supported links in the system interface, M146 Share Podcast…. No collaboration permissions. |
| SYS-05 | N/O | — | PodListMac 33–38, 115–120 wires Spotlight indexing and continuation. Release only (ConnectionViews 112). Debug evidence cannot show it. No custom document type. |
| SYS-06 | N/O | — | Feed sharing from browser relevant, PodListMac 126–135 handles incoming addresses. No extension delivery test. No browser session transfer, password or Finder editing task. |
| SYS-07 | N/O | — | Listening progress could matter when minimized. No Dock or minimized tile capture. |
| EXTRA-01 | N/A | — | No menu bar extra scene (PodListMac 107–169). |
| EXTRA-02 | N/A | — | No click surface → EXTRA-01. |
| EXTRA-03 | N/A | — | No extra preference → EXTRA-01. |
| EXTRA-04 | N/A | — | Library with background playback, no quick-summon utility mode → EXTRA-01. |
| FOOT-01 | N/O | — | No release size, cold launch, idle CPU, memory or WindowServer baseline. VM timings measure other events. |

### How I interpreted the evidence

**Accessible controls.** I used the app control’s own label, title, value and role, checking any adjacent label separately. The enabling state, alignment beside the static text at (670,508.5), and frame (793,508.5,458,18) identify the Server input unambiguously. All four trees leave its label, title, identifier and value blank. The missing **name** is the defect under the guide’s snapshot rule. Keeping a secret value private is appropriate. The SwiftUI initializer includes a title and the dump omits native relationships, so actual VoiceOver speech remains unknown. I did not count anonymous slider parts, scroll furniture or system window buttons identified by `_XCUI` as separate app commands.

For comparison, 03:71–73 exposes the Subscription link, Add and Play with the objects in their names. The player includes a Play button (`play.fill`), a Position slider with value 754 and an Up Next button with value “Default, 2 after current”. The sheet text field has label Name and value Weekend in 22. Playback 27:15/18 names both Skip fields, value 0. The Theme pop-up at 29:7 reads Light or Dark and the Text Size pop-up 100%. The two enabled type 40 switches in 32 have distinct MCP and command-line labels and value 0. The Settings pane selection is visible by highlight and window title, though the public tree does not reliably encode its selected state.

**Hit regions.** The row Add and Play glyphs in 03 have XCUI frames 28.5 × 24 and 29.5 × 26 pt, with 28 pt control sizing in NativeEpisodeCell 554, and the bottom Play frame is 46 × 46. MacIconLabel 10–28 includes an explicit content shape. I would not flag those icons by visible area. The subtitle button at 03:71 is exactly fitted and has no outward hit expansion in the scoped implementation. A row selection in surrounding space is a different operation. This makes its 16 pt height actionable evidence. The 32 × 17 timer buttons (dark/m01:108–110, PlayerViews 371–384) merit a boundary test because their inner label and outer frame differ. Their frames alone do not settle it.

**Command parity.** M217–300 was recorded with Commute visible. I checked the dynamic paths too.

- In 25/26 the queue’s Switch Playlist reveals a local chooser. NowPlayingQueue 160, 271–283, 306–320 changes the Active Playlist and sets a missing cursor when possible, with no play request. EpisodeEditingViews 653–658 and 680–685 navigate for Open Playlist and initiate playback for Play This Playlist. Neither operation supplies the chooser’s semantics. Open Active Playlist visits the already active one.
- The bar offers Add/Remove 5 minutes and Increase/Decrease speed by 0.25× (PlayerViews 392–410, PlaybackController 477/567, PlayerControlPolicy 7–9 and 29–33). Controls uses SpeedMenu and SleepMenu in PlaybackCommands 36–66. M253–293, PlaybackSpeedItems 6 and PlayerViews 528–548 list **presets**. At 2× one up-step reaches 2.25× and another step from 2.5× reaches 2.75×. Both values are absent. With 12:17 remaining, adding five minutes preserves the remaining seconds and yields 17:17. No preset does that. This is enough to fail the playback-bar exception on a known condition. MacWindow 347 and NativeEpisodeTable 306 indicate intended scroll clearance. Neither an end-scroll test nor a real playback error is present.
- The system’s search box is present in Help (M361–364). Commands outside the menu inventory lose that route. No claim about successful search indexing of the commands that do exist.

**Observed versus inferred.** The lost inline field, unchanged result count, moving row action, and low-contrast strokes are measured. The 180 ms expansion on focus competes with section and symbol groups for width (MacWindow 408–449, 1394–1427). That is a plausible explanation for overflow, with no trace proving the precise layout or responder sequence. The transfer representation order is a source finding, with no observed external drop failure. Keeping the generous title/progress slot and accepting sparse space below six results are posture judgments. A larger list or dismissal of the Inspector might change that preference.

## Scores

### Platform signals

S denotes a screenshot, R the recorded input sequence, B the captured menu hierarchy, C the archived implementation. A signal describes the evidenced part of a convention. Unknown subtests remain unscored in the checklist. Nine of eleven behavior signals have evidence. The side-by-side comparisons in Frame found no imported visual idiom. The break in Mac grammar is behavioral.

| Looks | Verdict and evidence | Behaves | Verdict and evidence |
|---|---|---|---|
| L1 Frame | Native · S01/03 unified controls and traffic lights | B1 Menus | Foreign on completeness · B217–300 and C PlaybackCommands omit available operations, despite strong organization |
| L2 Type | Native · S03/24, C NativeEpisodeCell system roles | B2 Settings | Native · B9, R27 ⌘, opens its own window |
| L3 Controls | Native · S16/21/27 pop-ups, picker, sheet and switches | B3 Shortcuts | Native · R08/13/21/27 and C LibraryCommands standard keys, B lacks glyphs |
| L4 Menus | N/O · B has structure only, no rendered menu | B4 Text | N/O · B Edit, no binding or Services trial |
| L5 Notation | Native · C KeyboardShortcuts 60–72 ordered glyphs | B5 Lists | Adapted · R07–09 and t07–08 click and arrow, C custom type-select. Full traversal unknown |
| L6 Sources | Native · S02/03/10/21 source and secondary selection, inactive application untested | B6 Context | Adapted · C NativeEpisodeTable 678–694 and EpisodeTableContextMenu target row and reuse actions. Outline unseen |
| L7 Symbols | Native · S03/25/29 consistent standard family | B7 Windows | Native · B31/34/129/358, R Tile Left, C WindowGroup. Restore unverified |
| L8 Settings | Native · S27–32, C ConnectionViews pane sizing | B8 Drag | Adapted · C LibraryDrops and NativeEpisodeTable give insert and transfer semantics with fidelity risk |
| L9 Density | Adapted · S03/17 repeatable 43 pt two-line rows, m03 constrained | B9 Integration | Adapted · C AppIntents, link handler and system Share. Release discovery unverified |
| L10 Era | Adapted · S03/21 and Borders 03, C MacGlass regular control surfaces, no combined fallback trial | B10 Undo/help | Native · R41b–45 recovery, B359–367 and C ConnectionViews task documentation |
| L11 Appearance | Native · S29 both modes and C System default | B11 Footprint | N/O · no launch and idle comparison |

**Looks 8.3** is Strong for the coherent current frame and the panes. Cramped controls at 760 pt and the difficult selected pane label prevent Exemplary. **Behaves 6.7** is upper Competent. Window, Edit and Help integration plus named recovery carry it above basic framework defaults. Gaps directly affect listening and filtering. (8.3 + 2 × 6.7) / 3 = **7.2** rounded, then the menu blocker governs.

### Limits and judgments

- Platform fit has a **4.9** ceiling from MENU-02, tighter than 6.9 from TOOL-02 and WIN-05. Interaction & feedback has **4.9** from AX-01, tighter than DRAG-04 at 6.9.
- TYPE-04 limits Spacing & density to **6.9**. APPEAR-04 limits Color & contrast to **6.9**. CTRL-03 and CTRL-07 limit Consistency & polish to **6.9** before stability.
- FLOW-01 sets a **6.9** ceiling on stability. I rate stability **4.6 Light and 4.6 Dark**, Weak. The playback and title anchors survive 02→03 and 42b→44, and the sheet holds at m13→14. The same selected Entry’s play target shifts by a pane width on late completion in 42b→44. A main action moving under a stationary pointer puts this below Competent, even with the toolbar alternative. m08→09 and 11/18 versus 25 add the inventory mismatches. There is no confirmed overwritten draft. The weaker band sets **4.9** for Consistency & polish.
- Minor findings and N/O carry no numeric caps. Shared scores cover both appearances. The contrasting color misses are judged together. The lowest category is 4.7, giving **6.7** as the Overall ceiling.

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.2 | Strong. In 03 the title, caption and aligned time can be followed independently. 24 gives long prose breathing room. Narrow multi-line titles lose useful endings in m09 and the status text is very small. | hierarchy, craft |
| Hierarchy | 7.7 | Strong. 03 carries the eye from source to row to supporting facts. 16 marks Current Entry separately. At m03 the player claims 162 of 552 pt and competes with the short visible list. | content-first, hierarchy |
| Spacing & density | 6.5 | Competent. 43 pt rows in 03 make good use of a sovereign window, with aligned secondary lines. The 16 pt links and squeezed title column at m03 raise aiming and recognition costs. | craft, conventions |
| Color & contrast | 6.1 | Competent. Selected title exceeds 9:1 and daily metadata clears 5:1 in both. The Dark pane ink and Light count fail at default size. | accessibility, color-restraint |
| Iconography | 8.0 | Strong. Skip intervals, chapter navigation and playback read together at 03/25. Add to a Playlist versus queue and the several sizes of ellipsis require more context than Play. | conventions, plain-language |
| Consistency & polish | 4.9 (stability 4.6 both) | Weak after band limit. The aligned sheet and repeated tools look finished. A late moving action and disappearing Search defeat that predictability during use. | stability, craft |
| Clarity | 7.2 | Strong at the low end. 11 and 18 explain recovery and the History rule. The matching fields in 10/13, bare No Chapters in 25 and case shifts in Help cost precision. | plain-language, feedback |
| Platform fit | 4.9 | Weak after cap. Rich, organized menus, genuine Settings and windows earn the top of this band. Command parity breaks for a listening task. | discoverable-commands, conventions |
| Interaction & feedback | 4.7 | Weak after cap. 41b–45 preserves selection and offers explicit recovery. The unnamed secure input, m09 failed filter and slow visible results make this less dependable than the command breadth suggests. | accessibility, user-control, forgiveness |
| **Overall** | **6.5** | **Competent.** At 1180 and 960 pt this is recognizably a Mac library and an effective way to choose Episodes while keeping playback close. The greatest practical obstacle is losing a working filter at the minimum width. Playback command omissions and the inaccessible name constrain the grade even where the layout is spacious. | character, discoverable-commands, accessibility |

## Next step

**One target — make playback and queue operations discoverable from the menu bar.** Two blockers outrank the width issue in the guide’s order. This one concerns routine listening while the Server field belongs to occasional pairing. The owner’s choice of a bottom player is compatible with complete commands.

**Likely cause.** The view owns the queue chooser state and the steppers invoke relative operations directly. The command groups expose navigation, play requests and absolute choices. There is no shared list of those precise operations. The closest contrast is PLAT-01, BBEdit’s searchable menu index. The catalog’s Hamburger in a window has a related discovery cost, though there is no hamburger replacing navigation here. Stock-menu fossil does not fit the extensive task menus. Borrow BBEdit’s coverage, retaining PodList’s names and surface.

**Recommended candidate.** Connect one focused **Switch Playlist…** command in Playlist to the existing chooser. In Controls expose **Increase Speed by 0.25×**, **Decrease Speed by 0.25×**, **Add 5 Minutes** and **Remove 5 Minutes** through the same controller methods and enablement as the bar. Keep the presets. Expose Cycle Speed and Cycle Sleep Timer alongside them for the two primary button activations (PlayerViews 345–355, 392–410). Use the existing top level or one submenu deep. The principle is discoverable commands, with direct manipulation preserved. Expected gains are Platform fit and Interaction & feedback. The extra items may slow scanning and lower Clarity. Keep speed and timer actions adjacent to their existing groups and dim unavailable actions. Focus the chooser on the invoking Library window to avoid changing a different queue.

**Acceptance.** In Light and Dark at 760, 960 and 1180 pt, compare the enabled player and queue commands with the menu tree and Help search. Require zero missing operations, including relative and cycle behavior. Check 2→2.25×, speed bounds 0.5× and 3×, 12:17→17:17 within elapsed time, and Off with decrement unavailable. Switching preserves a stored cursor, starts no playback, and supports the same named Undo. Check a second window and a sheet. Across five ordinary trials per action, p75 first acknowledgment should be ≤200 ms and the same stable targets should move ≤2 pt on completion. Recheck the complete menu inventory before lifting the cap. No prediction that this alone clears the other blocker or the other playback-bar conditions.

**Leave intact.** Preserve the bottom geometry, centered title and progress, sidebar, Inspector, accent, theme options and terminology. The bar already keeps Play fixed during late Undo, and the two modes in 25/26 make queue and Episode information easy to compare. Removing those capabilities to fit the menus would lose value. No implementation or live re-test was performed.
