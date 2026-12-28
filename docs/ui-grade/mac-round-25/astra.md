| Independent visual calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things 02 · Project headings | 9.4 | 9.6 | 9.5 | 8.5 | 9.1 | 9.2 | 9.2 |
| BBEdit 30 · Menus & Shortcuts | 8.4 | 8.8 | 9.1 | 7.6 | 8.0 | 8.3 | 8.2 |

I scored the two original reference PNGs before opening the grade index or any PodList image. Things earns its separation with heading weight, one blue baseline per section and generous inter-group gaps. Its trial and note marks are faint. BBEdit fits a directory and two linked lists into a small window. The scannable shortcut column earns its density, though two menu titles trail off and “click to set” recedes almost to invisibility.


My seven-score means are 9.21 and 8.34. The guide’s calibration means (Sol / Opus) are 8.64 / 8.64 and 7.81 / 6.73. I give dense, legible grouping more credit, particularly in BBEdit. I keep the original scores and use the guide’s explicit thresholds and caps below. No advance PodList exposure beyond the assignment, its owner decisions and workspace instructions. I used the local UI_Guidelines at 0c0e8dd, including the Mac platform grades, galleries, contrasts and implementation guidance.

# PodList for Mac · Independent audit · Round 25

## Frame

- **Task** — Find an Episode through Subscriptions, a saved View or Search, inspect it, manage its Playlist and keep control of playback while browsing.
- **Target** — Current native Mac app, SwiftUI with AppKit lists, text and window integration. Frozen uncommitted candidate based on 2cb8fe03.
- **Era** — macOS 27.2 (26B123), SwiftPM Debug with UI tour and Xcode 27.2. Current SDK inferred from the build description and chrome. Original 2× captures at default content size (100%). App Light and Dark, each also sampled with Show Borders. Brand consistent with Multicolor. No separate accent-setting evidence, fixed accent, live System switch, glass tint variation, inactive sequence, Increase Contrast, Reduce Transparency, Reduce Motion, enlarged text or VoiceOver recording.
- **Posture** — Inferred sovereign Library during browsing and organization, with a persistent player for intermittent attention during listening.
- **Audience** — Inferred repeat listeners who know their shows, move between lists and build keyboard habits. They need to distinguish the selected Episode from the one actually playing.
- **Nearest exemplar** — Things 02 for organizing a personal collection, Apple Podcasts 23 and 30 for playback above scrolled content, Podcasts 34 and BBEdit 30 for settings. I opened the reference images. Things can afford one line per item. Here a second line identifies the Podcast.
- **Character** — Five owner-fixed signatures are the leading source list and trailing Inspector that trade places when narrow, the grouped native Playlist toolbar, the status row with scoped Undo, the bottom player that expands into Now Playing, and deep blue emphasis under Multicolor with System, Light and Dark choices.
- **Owner decisions** — Retain the fixed toolbar, glass treatments, Dark Settings accent, domain names, click/reselection/arrow and return rules, later navigation and filters after Undo, two-click Unsubscribe, inline Playlist deletion with Restore and Close, selection-specific Rewind to Here, and the boundary around Mark All Played in Subscription Settings. Assume release-only Spotlight and donations, MCP off by default. A retained choice can still cost points. Unexercised paths receive no runtime credit.

**Evidence key.** All PodList references are relative to podlist-grading/mac-round-25/evidence/. I read README.md and screens.csv, examined **164 PNGs and all 164 matching XCUI trees** (73 Light, 73 Dark, nine of each with borders), using ordered image strips, full-resolution views and crops. I checked the trees against 20,862 measurements.csv nodes, including role, identifier, label, title, value, enabled and selected fields, grouping repeated controls for review. Also used menus.txt, timings.csv, the two timings.txt files, xcuitest-results.txt and the frozen driver and source. No live run. A number such as 03 means both regular appearances unless qualified. Tree line references use Light unless specified. B means Show Borders. A suffix like 03:164 is the one-based tree line, also the measurements row key with appearance and step. Coordinates below are window-relative points after subtracting the window origin. Bare source names denote Swift files under apps/apple/Sources/PodListUI, except PodListMac under the sibling PodListMac directory.

## Flows

The four capture cases completed. See drivers/PodListUITour.swift, grade and gradeWidth (145–325), checkDelayedEntryUndo (1452–1510), recordResponseTimings (2220 onward) and captureShowBorders (2414 onward). These are settled strips, often after a 0.35 s wait. The driver takes conditional branches. A filename alone cannot establish which action ran.

| Strip in Light and Dark | What changed and what stayed put |
|---|---|
| 01–09, 46 · opening 1180 × 760 | Three Subscriptions grouped by download rule → New this week with six Episodes → click rice to inspect. Hide, visit Subscriptions, return. 06 restores the row with Inspector hidden. 07 re-click opens it. 08 ⌥⌘I hides it. 09 Down selects and opens the next Episode. The second title differs between stores on the same displayed date. The player remains on the shipping container Episode throughout. |
| 10–15 | In-list rice → ricezzz → No Matching Episodes → Escape restores six. ⌘F searches the Library, with one result and Create View…. Starred shows the star in text as well. All Views opens Views. 10 and 13 establish different scopes. |
| 16–22 | Default Entries → selected Entry with Inspector → empty History → Listening Timeline → Commute → ⇧⌘N → enter Weekend and cancel. In 16–19 the section control starts at (454.5, 7), toolbar Play at (725, 0), status near (240, 60.5). The reserved search slot keeps the controls steady when the section changes (MacWindow 424–447). |
| 23–26 including 25b | Market Hours expands Show Description inline. Now Playing moves the header from y=662 to about 60 on request. No Chapters points to Details. Up Next says two after current. Switch Playlist replaces the right list, checks Default and offers Done. Returning to Details reveals the show notes. No playback advance or actual switch is demonstrated. |
| 27–32 · Settings | Playback, Playlists and Podcasts, Appearance, Help, Server, Automation. Width 640, respective heights 664, 480, 379, 262, 341, 573. Toolbar anchored while the window fits each pane. |
| 40–45 · delayed Undo | Remove “When a currency disappears” from Commute, select Inflation, invoke the status Undo and type Inflation while the operation is held. Release restores the other Entry without replacing the new selection or query. Only Edit › Show Restored Entries in 45 clears the filter and reveals the restored selection. Navigation to a different destination during Undo was untested. |
| t01–10 · tiled 960 × 1080 and m01–10 · minimum 760 × 552 | Repeat selection, hiding, return, reselection, Down, filtering and clearing. t03 fits three panes with about 465 pt for the table. m02→03 exchanges about 225 pt of sidebar for 270 pt of Inspector and leaves 490 pt for content. m09→10 retains the empty Inspector when the selected row is filtered out. The preceding explicit pane change explains the layout. |
| t11–17 and m11–17 | The “entry” sequence is **Listening Timeline**. t12:66,71–75,129 and m12:8–20 show a selected event with Rewind. At m12 and m15 the sidebar gives way to “Select an Episode” even while the Voyager event is highlighted. At t12 no detail opens. Neither proves a narrow Entries click. m13 retains Weekend after t14’s canceled draft (PlaylistSettingsViews 13–41). Both 16s already show Details. The 17s confirm the end state only. |

**Movement audit.** In 42→44, search 149→150 at (953.5, 17), Play from Here for Inflation 73→74 at (474, 126.5), toolbar Play 143→144 at x=725, sidebar 137→138 at x=229 and player 122→123 at (14, 662) move 0 pt in both appearances. Status moves 1 pt or less. This is the strongest test of an unsolicited change and passes the 2 pt tolerance. The driver checks search focus just before saving 44. There is no separate 44 focus trace. In 41→42 the query shifts right 15 pt as the scope appears and the matching row rises 43 pt as filtering removes the preceding row. Both occur across explicit input. The strip cannot date the first moving frame against the 500 ms rule. I found no demonstrated unprompted jump or overwritten input. Continuous focus, scroll offsets and the visibility of delayed recovery at 760 pt remain unverified.

**Response under recorded load.** Nearest-rank p75 in milliseconds, fourth of five, **5/5 samples per row per appearance**, default window, local synthetic demo server and separate stores using the shared Library engine. Tart VirtualMac2,1 guest, 4 CPUs, 8 GiB. Host contention varied. No added CPU/network throttle reported. The held Undo is a separate test. These observations cannot establish production speed, the cost of Dark appearance or a change from an earlier build.

| Input → observed endpoint | Light p75 | Dark p75 | Light max | Dark max |
|---|---:|---:|---:|---:|
| Sidebar → New this week list | 657.8 | 1517.6 | 1380.2 | 2407.2 |
| Select → Inspector title, opening | 445.6 | 658.3 | 515.1 | 681.9 |
| Select → Inspector title, already open | 236.0 | 699.3 | 1013.4 | 856.5 |
| ⇧⌘N → New Playlist sheet | 741.1 | 1089.8 | 747.0 | 1384.1 |
| Same shortcut → editable Name owns focus | 226.8 | 344.2 | 254.2 | 357.8 |
| ⌘, → Settings | 280.0 | 614.7 | 316.6 | 695.3 |
| Last e of rice → filtered result | 315.3 | 574.4 | 759.9 | 1100.8 |

TourResponseTiming 129–165, 221 onward measures from the event to the first display-link target after appearance, potentially a frame late. The Name focus endpoint records an event and has no frame timestamp. Inspector excludes deferred details. Every result p75 exceeds 200 ms. I count a major response miss on the direct keyboard presentations in this run, where the sheet/window is the first identified visual answer and no intermediate app acknowledgment is provided. The system might highlight a menu earlier. Earlier row selection, pressed state, glyph echo, busy feedback at one second, full settling and motion hitches are unmeasured. A 1.52 s list result alone cannot prove 1.52 s of silence. No timed playback start, Undo, narrow-width, cold-launch or release run was supplied.

Independent phase p75s (input to selection / selection to shell body / body to frame) are 195.2 / 19.5 / 230.1 Light and 162.7 / 23.3 / 435.7 Dark opening, then 125.5 / 39.8 / 74.9 and 207.0 / 55.4 / 479.4 staying open. Do not add percentiles. StoreEpisodeRows 889–905, 1019–1058 already exploits known IDs and pins summaries. MacWindow 1010–1073 can render a shell before details. In three of four series the longest phase follows shell evaluation. Layout, presentation scheduling, shared invalidation and VM load remain possible costs without a causal trace.

## Cross-screen inventory

Grouped siblings share the indicated pattern in both appearances. “none” means absent from those frames. Default ink means adaptive primary, muted means secondary gray, accent means PodList blue. Ordinary “Up to date” is a neutral status, separate from action confirmation. The persistent bottom transport is common to Library views.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions 01, 05 | none | none | none | none | none | none | List row, Podcast name and arrow, ink | Muted group rule above rows |
| Views 02–12, 14 and t/m equivalents | none | none | none | none | 11 centered No Matching Episodes, muted guidance and Edit View… / Clear Search buttons | none | Row Play Now triangle and toolbar Play, ink | Muted conditions under status |
| Inspector 03, 07, 09, 17, m10/12/15 | none | none | none | none | Centered Select an Episode with muted explanation | none | Play Now above grouped icons, ink | Inline State and Length, muted labels |
| Search Library 13, directory 15 | none | none | none | none | none | none | Result Play or named View row, ink | Search scope in field, muted. Create View… near results |
| Entries 16–17, 20, 40–45 | 44 top status, neutral “Undone” plus operation and Show Restored Entries | none | none | 41–42 top status trailing Undo plus operation, 44–45 Redo, ink | none | none | Toolbar Play This Playlist or Play Now, row Play from Here, ink | Current Entry marker in row |
| History 18, Timeline 19, t/m11–15 | none | none | none | none | 18 centered No History, muted reason and Play This Playlist | none | Play in toolbar, Rewind on selected event, ink | 18 explanation under title, 19 event labels in rows |
| New Playlist 21–22, t/m13–14, B13 | none | none | Center sheet Name field with Cancel and Create Playlist, accent when ready | none | none | none | Bottom trailing Create Playlist, accent when enabled | none |
| Podcast 23–24 | none | none | none | none | none | none | Episode Play Now in list and toolbar, ink | Inline Show / Hide Description, ink |
| Now Playing 25–26, t/m16–17 | none | none | none | none | Left No Chapters and muted “Choose Details” instructions | none | Top transport Play, contextual Play in Details, ink | Show Notes below metadata, right queue count muted |
| Playlist chooser 25b | none | none | Right column named choices, checkmark and Done, ink | none | none | none | Choose row or Done upper trailing, ink | Active Playlist above list |
| Settings 27–29 | none | none | none | none | none | none | Inline named choices and switches, accent | Muted consequences below fields, e.g. device sync and Text Size |
| Settings 30–32 | none | none | none | none | none | none | Grouped links or buttons such as Devices… and Open Shortcuts, ink | Muted access scope under each Automation switch |

**Mismatches counted in stability.** m02 and m06 use “Search” where 02 and 06 identify the local list, though the accessible label retains its scope. m12 and m15 use the same empty instruction as m10 for a different condition. The highlighted event has a title and Rewind, yet the adjacent panel asks for a selection. t12 presents the event without that invitation. The first mismatch removes help at the smallest width. The second makes the result of selecting an event depend on the pane arrangement. No conflicting success color or competing Undo location observed. 11 and 18 share a recovery pattern. The shorter hint at 25 belongs to a different, content-only pane.

## Evidence behind the verdicts

**Selection and targeting.** PlaylistContentView 302–315 binds timelineSelection to events. NativeEpisodeTable 625–644, 788 and 894–902 handles selection and repeat clicks when navigation actions are present, while MacWindow 1040–1060 resolves Episode details and WindowRestoration 192–210 governs narrow overrides. Separate selection domains plausibly explain m12. This is a misleading instruction, with no evidence the event itself was lost. The second narrow problem is independent. In m16–17 Show Notes ends visibly at “An episode of…” despite room below. t17 and 26 finish with “Market Hours.” The complete value is present in m17:30 in a 319.5 × 20.5 box. NowPlayingDetails 108–123, 167–194 embeds hosted content with a constrained width. Single-line height negotiation could explain the clipping.

**Control semantics and size.** In 03:68–79 the table and cells report selection, Play identifies the Episode and the Podcast name exposes a destination. The Inspector identifies Star, Download and Share. In all 37 appearances of the Inspector button named “Mark Played, Unplayed”, the XCUI button has an empty value and selected=true, even on an explicitly Unplayed Episode (09:164, m08:97). 03:164 also collapses In progress into Unplayed. The neighboring unfilled Star reports false. In 25b:29 selected=true correctly identifies Default. I count the contradictory state at the exported accessibility boundary. VoiceOver phrasing, the cause of the selected trait and the underlying stored Played flag are separate questions. The six Settings pane buttons export false even for the active pane, but the window title identifies it. Native window controls expose system identifiers, and anonymous scroll children and slider parts are not additional unnamed author commands. 27:7,10,13 has named pop-ups with concrete values. 22 has a Name text field containing Weekend, and 31:10 has a named empty secure input.

The tiny Add and Play glyphs in 03:72–73 have boxes about 30 × 25 and 29.5 × 26. NativeEpisodeCell 553–555 allocates 28 × 28. Inspector icons in 03:162–166 have 28 × 28 targets (MacIconLabel 4–15). I do not infer a failure from a native mini bezel or slider thumb. In contrast, m01:123 Add 5 minutes at (484, 464.5) measures 32 × 17. PlayerViews 377–390 applies that outer frame and a rounded content shape to the plain button, even around the larger inner label. The 66 pt stack includes separate actions. This one is below the 20 pt minimum. 25b’s shallow choice rows warrant hit testing before drawing a similar conclusion (NowPlayingQueue 276–289).

**Material and borders.** B02/03/13 and B27/28/28a/28b/29/30 correspond to View, Inspector, sheet and Settings 27–32. Outlines strengthen the sidebar add commands, table actions, Inspector palette and player skips without a visible change of layout. The B29 Server pane still leaves little indication of where to click across the blank right side of Pairing code or link (31:10, x=290, y=202.5, 321 × 18). The field has a name. MacWindow 1455 and MacGlass 20–38 use system regular glass and a fallback. The floating player’s base itself is opaque in both themes (NowPlayingSheet 324–330, 399–410, alpha 1, stroke and shadow). It bounds the backdrop nicely, but the custom surface maps high contrast to the same two RGB values. No claim that a high-contrast run was observed.

**Rendered contrast.** Approximate WCAG luminance ratios after embedded-profile conversion to sRGB. I compared repeated solid ink samples with the local dominant background in 2× crops, excluding fringe pixels. Coordinates are x, y, width, height in points. This samples the rendered backdrop. It does not bound arbitrary scrolling, focus and hover combinations. Normal text target 4.5:1. The selected system Settings label has special major-failure floors of 3.8 Light and 2.5 Dark.

| Sample | Light | Dark |
|---|---|---|
| 03 status (262,60,51,16) and secondary Podcast (278,218,60,17) | #606060 on #ffffff 6.29 | #a0a0a0 on #242222 6.05 |
| 03 selected title (278,158,131,16) | White on #193cad 9.17 | White on #1c35a6 9.96 |
| 03 elapsed (300,719,33,14), timer (920,698,18,14) | 5.83 on #f6f6f8, timer 5.09 | 5.46 on #2a2a2f, timer 4.53 |
| 03 toolbar subtitle (282,28,116,12) and search prompt (944,18,100,15) | 3.95 and 3.88 | 4.73 and 3.65 |
| m02 Search (637,18,55,16), 10 This list (878,19,41,14) | 3.86 and 6.18 | 3.67 and 3.60 |
| m01 Off (503,490,20,14), 25 No Chapters guidance (64,302,340,46) | 4.73 and 3.86 | 4.07 and 5.40 |
| 27 Playback selected (100,60,48,15), body caption | #2146be on #fdfdfd 7.69, caption 5.87 | #435fdd on #484747 1.73, caption 5.55 |
| 27–32 selected label, inset 4 pt at y=62, h=13 | All six 7.69, also with borders | 1.73, 1.73, 1.71, **1.68**, 1.71, 1.73. With borders 1.73, 1.75, 1.71, **1.68**, 1.71, 1.76 |

The lowest measured pair is Dark Help, #435fdd on #4a4946 (30 and B28b). Show Borders leaves the search prompt around 3.88 / 3.67 and does not cure these label failures. The selected Settings label is an owner-retained conflict even under the guide’s system exception. APPEAR-04 also fails independently on repeated prompts and control text.

## Checklist

**Coverage 53.0%** · 79 of 149 applicable checks decided. All 169 IDs accounted for. 64 pass, 15 fail, 70 N/O, 20 N/A. Failures include 2 blockers, 6 major and 7 minor. N/O marks missing evidence. N/A gives the absent feature or dependency. Source-backed verdicts describe the implemented paths. Runtime claims are confined to the tour. Menu numbers refer to menus.txt.

| ID | Verdict | Severity | Evidence or limit |
|---|---|---|---|
| FLOW-01 | N/O | — | 16–19 and 42→44 hold. No time-resolved 500 ms attribution for 41→42 or every width. |
| FLOW-02 | N/O | — | Focus asserted at 44 and query retained. No continuous focus, announcement or scroll record. |
| FLOW-03 | pass | — | 42→44 in both stores preserves Inflation and its selected row through held Undo. |
| FLOW-04 | N/O | — | 44 recovery fits wide and m14 sheet actions fit minimum. No 760 pt Undo or failure path. |
| FLOW-05 | pass | — | 25–26 and m17 pair independent sections. m17 tabs and Up Next tops y=162 and 163. |
| FLOW-06 | pass | — | 11, 18, 25 and m10 have populated empty states. 23→24 expansion is explicit. |
| FLOW-07 | pass | — | 02/10/14 keep Play by the row and in the toolbar. 16–19 keep toolbar Play at x=725. |
| KEY-01 | N/O | — | Down, Escape and menu shortcuts exercised. No complete keyboard-only pass or trap test. |
| KEY-02 | N/O | — | ⌘F opens Search Library at 13. MacWindow 990 puts it ahead of Find. No applicable editable text Find context exercised. |
| KEY-03 | pass | — | KeyboardShortcuts 9–55 groups Play Next/Last, Star and Played. LibraryCommands 118 uses system ⌃⌘S. |
| KEY-04 | N/O | — | Search focus evidence and editable Name alone cannot establish Tab and reverse order. |
| KEY-05 | fail | minor | KeyboardShortcuts 59 onward constructs uppercase and literal arrows for Help. ConnectionViews 135–151 hard-codes glyph strings without layout localization or mirroring. |
| KEY-06 | N/O | — | No alternate keyboard layout or IME input run. |
| KEY-07 | N/O | — | Native scrolling exists at 03:66. No paging, Home/End or applicable Space scrolling test. |
| KEY-08 | pass | — | 30 and ConnectionViews 124–151 document Return and Space. PlaybackCommands 73 onward restricts Space by responder and sheet. |
| DLG-01 | pass | — | Ordinary removal has Undo at 41. Permanent deletion and recovery loss get confirmation (PlaylistSettingsViews 311, SharedLibraryRecoveryViews 52). |
| DLG-02 | pass | — | PlaylistSettingsViews 311–316 names the Playlist, what disappears and what survives. |
| DLG-03 | pass | — | Delete Permanently and Cancel, or Open Without Them and Cancel, are short, distinct results in those dialogs. |
| DLG-04 | N/O | — | 22 has trailing default and PodListSheet 214–229 cancel shortcuts. Destructive alert default, Escape and ⌘. untested. |
| DLG-05 | pass | — | Explicit destructive and cancel roles, no destructive default assignment in both loss paths above. |
| DLG-06 | N/O | — | One usable sheet at 21, t13 and m13. No second-window interaction while presented. |
| DLG-07 | pass | — | 21–22 pair Create Playlist with Cancel. 25b has Done alone on an inline chooser. |
| DLG-08 | N/O | — | Add Podcasts is a UtilityWindow (PodListMac 160). Its inactive behavior and repeated use are unobserved. |
| DLG-09 | N/A | — | No app popover flow. 25b replaces a column inline and 21 is a sheet. |
| CTRL-01 | pass | — | 16–19 single-choice three-text segment, six Settings tabs and labeled pop-ups and switches at 27–32. |
| CTRL-02 | N/A | — | No mixed parent-child checkbox hierarchy in these forms. |
| CTRL-03 | pass | — | Persistent Name at 22, labeled numeric fields at 27 and secure Pairing code or link at 31. Search retains its AX name. |
| CTRL-04 | N/O | — | Skip fields have units at 27. No invalid entry, locale or recovery capture. |
| CTRL-05 | fail | minor | NativeEpisodeCell 197–255 clears highlightsBy for the Podcast link and styles only hover, leaving no distinct press treatment. |
| CTRL-06 | pass | — | EpisodeEditingViews 307–349 keeps Play and Add visible alongside More. Related play, queue and metadata choices at 75–152. |
| CTRL-07 | fail | major | m02 and m06 show only Search. MacWindow 1424–1433 drops scope from short prompts and withholds typed scope below 180 pt. Local and Library searches differ. |
| CTRL-08 | N/O | — | 28 explains import persistence, menus 39–41 include Cancel. No live long operation or progress accuracy observation. |
| LIST-01 | pass | — | 01 sidebar outline with sections, 03:67 Episode table and 19 event table. |
| LIST-02 | pass | — | 02–03 short noun headings including Episode, Published, Length and State. No redundant sidebar column header. |
| LIST-03 | N/A | — | Saved View order is a query rule (ViewEditorScreen 135–138), Playlist order is authored. No interactive column sort offered. |
| LIST-04 | pass | — | 03 aligned times, two-line title/Podcast and middle truncation preserve ends. t03 strains the title column. |
| LIST-05 | N/O | — | MacWindow 900–912 binds disclosure state. Option expansion and relaunch persistence unverified. |
| LIST-06 | pass | — | 02→03 retains the sidebar highlight as table gains focus. 25b checks the active Playlist, 16–19 mark the segment. |
| LIST-07 | N/O | — | 03→09 exercises clicks and Down. NativeEpisodeTable 201,327,381 provides activation and type select. No combined focus/type/Return test across lists. |
| DATA-01 | N/O | — | t14→m13 retains a canceled draft, but no quitting or interrupted edit test. |
| DATA-02 | N/A | — | No editable file document or unsaved-document window. Library writes are transactions. |
| DATA-03 | N/A | — | No versioned document model to expose through Revert To. |
| DATA-04 | pass | — | 41–45 and PlaylistEditingModel 290–404 maintain named inverse steps and the opposite stack. EpisodeEditingViews 608–617 binds ⌘Z / ⇧⌘Z. Only one reversal filmed. |
| DATA-05 | pass | — | 44 explicitly names the reversal and offers Show Restored Entries. 45 brings the restored row into view without prematurely displacing a later filter. |
| DATA-06 | N/O | — | 06 is within-session return. No relaunch showing restored panes, scroll and selection. |
| DATA-07 | N/O | — | LibrarySettingsScreens 615–626 uses NSOpenPanel and NSSavePanel for OPML, suggested PodList.opml. Extension preference untested. |
| DATA-08 | N/A | — | Library windows do not edit registered file documents. OPML is import/export. |
| DRAG-01 | N/O | — | Table drags, Move Up/Down, imports and sidebar drops exist (NativeEpisodeTable 769–818, MacWindow 229,925). Finder, Dock and outbound use untested. |
| DRAG-02 | pass | — | NativeEpisodeTable 241–244,769–773,864–865 uses same-table move unless Option, copies externally and across tables. |
| DRAG-03 | N/O | — | PlaylistContentView 246 uses the edit path and LibraryDrops stages import. No proof of reversal or confirmation for every accepted payload. |
| DRAG-04 | pass | — | EpisodePasteboardProviders 55–75,138–163 supplies Episode, URL and text in order for selection transfers. NativeEpisodeTable 776–810 handles row payloads. |
| DRAG-05 | N/O | — | No moving drag image, destination highlight or canceled drag sequence. |
| DRAG-06 | N/O | — | Drop placeholders in StoreEpisodeRows and retry commands 167–169. No edge scrolling, progress or final selection run. |
| DRAG-07 | N/O | — | No inactive-window, unselected-row or one-motion drag test. |
| PTR-01 | N/O | — | NativeEpisodeTable 690–702 targets clicked IDs and EpisodeEditingViews 103–150 filters actions. No runtime secondary-click coverage across objects. |
| PTR-02 | N/O | — | EpisodeTableContextMenu 13–42 omits key equivalents. Actual grouping across conditional and loaded submenus unobserved. |
| PTR-03 | N/O | — | No cursor or gesture recording. Static hover at m01 cannot establish pointer changes. |
| PTR-04 | fail | minor | PlayerViews 340–390 reveals timer and speed steps only via onHover. Focus does not reveal them. Menus 254–303 offer alternatives. |
| PTR-05 | N/O | — | NativeEpisodeTable 690–702,875–890 targets the clicked row and pops a positioned menu. No outline or preservation capture. |
| APPEAR-01 | N/O | — | MacAppearance 279–302 supports live System and 29 offers the choice. No live system flip in the run. |
| APPEAR-02 | N/O | — | MacAppearance 164–183 considers system accent. No fixed-color override capture to verify all selections and controls. |
| APPEAR-03 | fail | major | NowPlayingSheet 324–330 uses identical custom fills for normal and high contrast. The guide requires variants. Borders help other controls. Combined overrides untested. |
| APPEAR-04 | fail | major | Dark 27–32 selected labels 1.68–1.73 below 2.5, also with borders. Repeated prompt and caption failures above. Arbitrary backdrops unverified. |
| APPEAR-05 | N/O | — | No reduced-motion run of 23→24 or the large player reveal at 25. |
| APPEAR-06 | pass | — | 03 floating navigation and Inspector controls, 25 content on a bounded standard-looking reading plane. MacGlass and MacWindow 1455 confine glass to controls. |
| APPEAR-07 | pass | — | Custom search uses regular glass, Inspector groups adjacent controls in a GlassEffectContainer (EpisodeInspector 550). Opaque player base avoids stacked translucent text. |
| APPEAR-08 | N/O | — | 03 has edge-to-edge sidebar and current system bars. No controlled worst-case content scrolling beneath the toolbar. |
| APPEAR-09 | pass | — | 03 add, star, play and download symbols match their weights and keep meaning across 17 and 26. |
| APPEAR-10 | fail | minor | 31 and B29 Pairing code or link has a virtually blank 321 pt input area. Its boundary is hard to locate even with borders. |
| APPEAR-11 | N/O | — | Settled 01 and later art occupy the same slots. No frame sequence for flashes or partial rendering. |
| TYPE-01 | pass | — | 03 body and 24 prose follow Mac system metrics around 13 pt. MacTextSize 38–50 and NativeEpisodeCell 197–208 use semantic and system fonts. |
| TYPE-02 | pass | — | 03, 24, 27 show one system family with regular metadata and stronger headings, no thin body face. |
| TYPE-03 | pass | — | 03 State, lengths and 27 captions retain recognizable small system forms. Contrast scored separately. |
| TYPE-04 | fail | major | m01:123 and PlayerViews 377–390 constrain the custom + action to 32 × 17, short of the 20 × 20 minimum. |
| TYPE-05 | N/O | — | 24 has comfortable roughly 19 pt leading. Enlargement untested. The specific minimum-size hosting clip is counted once under WIN-03. |
| TYPE-06 | pass | — | 24 first full prose lines span roughly 80–85 characters including spaces, inside 45–90. |
| TYPE-07 | N/A | — | No authored all-caps passage or styled uppercase heading. OPML and MCP are acronyms. |
| TYPE-08 | pass | — | 18 Playlist’s and the named confirmations in PlaylistSettingsViews 311 use typographic punctuation. 21 and menus 32–38 use ellipses for entry points. |
| COPY-01 | pass | — | 11 Clear Search, 23 Show Description, 44 Show Restored Entries and Help’s click/press language name concrete actions. |
| COPY-02 | N/O | — | PlayerViews 87 supplies Retry Playback. No actual error copy, placement under load or recovery exchange. |
| COPY-03 | fail | minor | m12 and m15 say Select an Episode beside a selected Timeline event. The instruction never explains why this selection cannot fill the panel. |
| COPY-04 | pass | — | 21–22 and 27–32 keep command and field capitalization distinct. EpisodeEditingViews 323–349 uses short action help. |
| COPY-05 | N/A | — | No model-authored content feature. Automation 32 exposes controls only. |
| AX-01 | fail | blocker | 09:164 and m08:97 say Mark Played, Unplayed with selected=true. All 37 occurrences contradict the named state. No speech claim. |
| AX-02 | pass | — | 03 selection count and Inspector, 14 Starred text, 25b check and 44 named Undo result supplement color. |
| AX-03 | N/O | — | MacTextSize 6–29 offers 100–200% by tens, menus 120–122. No 200% capture of important content. |
| AX-04 | N/O | — | Rewind and movement have menu alternatives (213–214,237). Voice Control and other assistive input untested. |
| AX-05 | pass | — | 03 and m01:115–125 show title, position, timer and visible Play. PlaybackCommands 30–47 supplies Pause and Stop. No audible-only app warning identified. |
| START-01 | N/O | — | 01 is settled. No launch-to-usable timing or loading interactivity trace. |
| START-02 | N/O | — | Help 377 exposes Getting Started. No first-launch skip and repeat-launch run. |
| START-03 | fail | minor | ConnectionViews 131 directs narrow users to View › Show Inspector without explaining automatic click and arrow opening in m03, m07–08. |
| START-04 | N/O | — | No first-use authorization or denied access flow in this prepared Library. |
| START-05 | N/O | — | No recorded purpose string for a triggered Mac permission. |
| START-06 | pass | — | Local use via Start on This Mac (menu 14) does not require a remote account. Pairing is separate in 31. |
| START-07 | N/A | — | No in-app account creation. 31 pairs devices to a server. |
| RESP-01 | fail | major | Direct keyboard sheet and Settings p75 exceed 200 ms under VM load. See endpoint qualifications above. |
| RESP-02 | N/O | — | Last e → results is not key → glyph. No refresh-rate or continuous gesture hitch track. |
| FOOT-02 | N/O | — | Six-row lists and stills supply neither long-scroll hitch time nor main-thread hang duration. |
| MENU-01 | pass | — | menus.txt 5–377 has PodList, File, Edit, View, Podcast, Saved Views, Episode, Playlist, Controls, Window, Help in task order. |
| MENU-02 | fail | blocker | 03:71,154 and 26:25 offer Open Market Hours in Subscriptions. No Episode-targeted equivalent (menus 138,165–215). See command trace below. |
| MENU-03 | N/O | — | 138,202–205 retain disabled commands and PlaybackCommands changes Play to Pause. All-disabled menus and checked states not exercised. |
| MENU-04 | pass | — | 31–44, 196, 237 distinguish immediate actions from New Playlist…, Add to a Playlist… and Rewind to Here…. |
| MENU-05 | pass | — | 175–196 and 254–286 use one submenu with destinations or section headings. No deeper app-authored command branch found. |
| MENU-06 | N/A | — | No app-defined modifier-only menu alternates. System alternates such as Zoom All are platform-owned. |
| APP-01 | N/O | — | About PodList heads the app menu (7). Version and copyright window unopened. |
| APP-02 | pass | — | Settings… at 9, ⌘, timing and distinct native Settings window at 27–32 (PodListMac 163). |
| APP-03 | N/O | — | No Services entry in this Commute snapshot. No text/image selection service test. Providing a service is separate. |
| APP-04 | pass | — | 23–27 have standard Hide, Hide Others, Show All and Quit actions in order. PodListMac 144–158 preserves the system group. |
| FILE-01 | N/A | — | No editable file type. File 31–38 creates Library objects and imports or exports OPML. |
| FILE-02 | N/A | — | No recently opened document set under this Library model. |
| FILE-03 | N/O | — | Close and Close All at 44–45. No active tab/window close test. |
| FILE-04 | N/A | — | No Duplicate or Export As operation on an editable document. Export OPML is a Library snapshot. |
| FILE-05 | N/A | — | No print or page setup feature in File 29–45. |
| EDIT-01 | pass | — | 49–50 lead Edit. EpisodeEditingViews 605–617 resolves named reversals from text or Library context. 41/44 show the operation. |
| EDIT-02 | N/O | — | Delete worked in 40–41. Editing a field versus multi-row Cut/Paste and Select All untested. |
| EDIT-03 | N/O | — | 61–68 keep Find command names. Search Library wins ⌘F in Library (MacWindow 990). Editable Find routing not observed. |
| EDIT-04 | pass | — | 69–109 expose spelling, substitutions, transformations, speech, AutoFill, dictation and symbols. |
| EDIT-05 | pass | — | EpisodePasteboardProviders 31–47,138–163 offers readable title/link and URL. MacWindow 666–670 copies selected subscriptions. |
| FMT-01 | N/A | — | No rich-text editing surface requiring Format. |
| FMT-02 | N/A | — | No supported rich-text attributes or corresponding toggles. |
| VIEW-01 | pass | — | 111–128 contains sidebar, sizes, Inspector, description and Enter Full Screen. |
| VIEW-02 | pass | — | 118 Hide Sidebar and 123 Show Inspector match Commute. LibraryCommands 114–123 derives visibility title. Window management at 313 onward. |
| WMENU-01 | pass | — | 315,317,363 supply separate Minimize, Zoom and Bring All to Front. |
| WMENU-02 | N/O | — | Native Zoom is present, no round trip through a user-set size. |
| WMENU-03 | N/O | — | 367 lists only Commute. Cannot check ordering or exclusion with panels open. |
| HELP-01 | pass | — | 369–377 is last and opens PodList Help via PodListMac 154–157. ConnectionViews 120–151 explains actual Library tasks. |
| HELP-02 | N/O | — | No Help search invocation or successful command lookup recorded. |
| TEXT-01 | N/O | — | Weekend and rice typing work. No Cocoa movement, kill/yank or custom binding tests. |
| TEXT-02 | N/O | — | 69–89 lists system preferences, without field-level substitutions, proofing or opt-out tests. |
| WIN-01 | N/O | — | 03 has system lights and a native WindowGroup. Minimize, zoom/full-screen and close not operated as a set. |
| WIN-02 | N/O | — | 03 gray sidebar is an unfocused pane in a key window. No inactive or main-but-not-key pair. |
| WIN-03 | fail | major | 26/t17 → m16–17 clips the last words of Show Notes at 760 × 552 with unused room below. m17:30 contains the missing text. |
| WIN-04 | pass | — | 03 window identifies New this week, Episode and selection counts. 20 identifies Commute. Settings titles track each pane. |
| WIN-05 | N/O | — | Player-only content, Controls 248–310 including retry, and playbackBarScrollClearance in PlaylistContentView 353. Last-row reach, equivalent chapter focus and duplicate error visibility unproven. |
| WIN-06 | N/O | — | 128 offers standard full screen. No entry, exit or essential-control capture in full screen. |
| WIN-07 | pass | — | 31,34 New Window and Open in New Window support comparison. Named Help and Add Podcasts are distinct tasks in PodListMac 155–169. |
| WIN-08 | pass | — | PodListMac 107–144 WindowGroup, File 31 and 34 and 21 sheet over the intact Commute list support parallel contexts. |
| WIN-09 | N/O | — | No empty toolbar drag, double-click preference or edge test. No document proxy needed. |
| WIN-10 | N/O | — | Three settled sizes give no live resize, corner cursor or blank-frame evidence. |
| TOOL-01 | pass | — | 03 and 16 lead with navigation/title, center common commands and trail with Search and Inspector. |
| TOOL-02 | N/O | — | m02 and m12 retain key controls by moving the section picker below. No system overflow exercise. |
| TOOL-03 | fail | minor | 16–19 visibly separate navigation, Playlist section, Episode commands, Search and Inspector beyond the three-group aim. Grouping is owner-fixed. |
| TOOL-04 | pass | — | 03,16 show native symbol buttons, no competing tinted primary buttons or text Back substitute. |
| TOOL-05 | pass | — | MacWindow 405–454 and EpisodeEditingViews 313–349 use toolbar items. Settings switches stay inside the form. |
| TOOL-06 | pass | — | View 118,123 and toolbar toggles in 03/08 restore panes. No toolbar customization or removable custom items by design. |
| SIDE-01 | pass | — | 01 and 46 show a leading sidebar on opening at 1180 pt. |
| SIDE-02 | pass | — | MacWindow 900–925 uses sections and destinations. Subscriptions drill into a separate list at 01. |
| SIDE-03 | pass | — | 03–09 toolbar/menu and ⌥⌘I restore Inspector. View 118 and LibraryCommands 118 provide ⌃⌘S plus visible sidebar button. |
| SIDE-04 | pass | — | 03, 06 and 17 preserve the determining row when focus moves. m12 highlights the event even though details are unavailable. |
| SIDE-05 | N/O | — | Fine splits visible in 03 and t03. No pane dragged to both limits. |
| SIDE-06 | N/O | — | MacWindow 342–344 preserves system sidebar metrics and 29 explains it. System size extremes untested. |
| SET-01 | pass | — | 27–32 group app preferences, while Playlist Settings… 242 and Subscription Settings… 143 are object-scoped. |
| SET-02 | pass | — | 29 offers System, Light and Dark. MacAppearance 279–302 defaults to System and leaves NSApp appearance nil then. |
| SET-03 | pass | — | 27–32 keep a selected, fixed six-pane toolbar at 640 pt, fit heights and disable minimize and zoom. ConnectionViews 75–94. |
| SET-04 | pass | — | Each pane title matches 27–32. ConnectionViews 76 stores the selected pane in AppStorage. |
| SET-05 | pass | — | 27–29 have direct bindings and no commit step. MacTextSize 8–29 and MacAppearance 279–302 propagate changes live. |
| SET-06 | N/O | — | Zoom disabled at 27 and 31. No relaunch with Settings previously open. |
| SYS-01 | N/O | — | PodListMac/AppIntents 79–135 defines play, pause and Playlist actions. 32 explains them. No installed Shortcuts discovery or execution. |
| SYS-02 | N/O | — | PodListMac 189–213 registers a provider and Help describes Add to PodList. Services invocation from another app not recorded. |
| SYS-03 | N/O | — | 147,162,208,241 offer PodList links and PodListMac 126 receives them. No installed scheme round trip. |
| SYS-04 | pass | — | 03 Share Episode, EpisodeInspector 568–573 ShareLink and EpisodeTableContextMenu 34–41 use system sharing with a URL when available. |
| SYS-05 | N/O | — | PodListMac 33–50 gates Spotlight and donations. Debug evidence cannot establish release indexing or deletion. |
| SYS-06 | N/O | — | PodListMac 55–102 stages incoming shared content. Extension handoff and file-open behavior untested. |
| SYS-07 | N/O | — | Background playback offers meaningful state. No running Dock tile evidence. |
| EXTRA-01 | N/A | — | No menu bar extra scene in PodListMac 107–169. |
| EXTRA-02 | N/A | — | Depends on an extra, absent by design. |
| EXTRA-03 | N/A | — | Depends on an extra, absent by design. |
| EXTRA-04 | N/A | — | Full Library app with a player, outside the dual-mode quick utility case. |
| FOOT-01 | N/O | — | No installed bundle size, usable launch, matched baseline, idle CPU or memory measurements. |

**Command trace.** The 03 Podcast button navigates from an Episode to its subscription via NativeEpisodeTable 573–580 and MacWindow 142–146. Podcast › Open Subscription (menus 138, LibraryCommands 155) reads a different focused context. In the Library that is the Subscriptions list’s own selection (MacWindow 677, 747–766). Opening the same named destination by first finding it elsewhere loses the useful part of the command. EpisodeEditingViews 75–152 and 619–651 offer details, playback, queue, downloads and links with no corresponding jump. MenuCommandActions 1–56 also omits the stand-alone Open Shortcuts and Devices… actions visible in 32 and 31 and the conditional Link podlist Command (LibrarySettingsScreens 20, 53, 200). I excluded dialog submission and routine value changes from this finding. Unlike BBEdit 30’s browsable command hierarchy, this extensive index has a gap on a primary route.

## Scores

**Side by side before scoring.** Apple Podcasts 23 and 30 have the same leading edge-to-edge sidebar, compact transport above the scroll and system title controls. The differences that stand out are PodList’s almost full-width, opaque rounded player with stacked timer adjustments, the dense status and rule lines, and the repeated Play symbols in the table, toolbar, Inspector and player. The four placements have different targets, a useful distinction when organizing a queue. The extra visual weight is the cost. Podcasts 34 has more legible blue pane emphasis and an active green light where PodList’s fixed Settings panes dim zoom. The guide favors the latter behavior. None of these differences justifies removing the player or changing the accent.

| Mac Looks | Verdict and basis | Mac Behaves | Verdict and basis |
|---|---|---|---|
| L1 Frame | Native · 01 unified top and system lights | B1 Menu bar | Foreign on completeness · 03 jump omitted despite correct menu anatomy |
| L2 Type | Native · 03 and 24 system text, Mac scale | B2 Settings | Native · ⌘, opens separate 27 |
| L3 Controls | Adapted · 16 segments, 27 native forms, custom 25 transport | B3 Shortcuts | Adapted · 09, 13, 21 and Help grid. Localization gap |
| L4 Menus | N/O · tree reveals separators, no open menu pixels for material or key columns | B4 Text | N/O · menus 61–109, no bindings or Services exercise |
| L5 Notation | Native in English · ⌥⌘I, ⇧⌘N in ConnectionViews 135–151 | B5 Keyboard and lists | Adapted on observed path · 06–09 repeat click and Down. Full Keyboard Access unverified |
| L6 Sidebar | Native · 02→03 accent yields to gray with table focus | B6 Context menus | N/O · selected-ID logic present, no live right-click target or full menu comparison |
| L7 Symbols | Native · 03 icon family and text weights | B7 Windows and state | Native on observed structure · WindowGroup, menu 313–367 and 06 return. Relaunch N/O |
| L8 Settings | Native · 27–32 pane toolbar and changing height | B8 Drag | N/O · AppKit types and operation masks, no feedback run |
| L9 Density | Adapted · 32 pt sources, 43 pt two-line rows, 28 pt actions | B9 Integration | Adapted in source · system Share, links and App Intents. Installed and release services N/O |
| L10 Material | Adapted in paired views · 03 and B03 current controls, own opaque player. No distinct high-contrast fill | B10 Undo/help | Native · 41–45, named stack and task-specific Help |
| L11 Appearance | Native · System default, 29 overrides | B11 Footprint | N/O · no resource baseline |

Looks **8.8**, a strong current Mac shell with an unusually heavy transport and crowded narrow controls. Behaves **7.6**, strong on verified paths including contextual Undo, weaker on reaching every command from the menu bar. Weighted result (8.8 + 2 × 7.6) ÷ 3 = **8.0** before caps. These are judgments about the measured and source-backed subset. Missing tests do not become passes or deductions.

| Category | Score | Anchor and evidence | Principle |
|---|---:|---|---|
| Typography | 8.2 | Strong. Like Things 02, weight separates the object from its metadata. 24 has comfortably led 13 pt prose. Subtitles and tiny transport labels work harder than BBEdit’s single-line shortcuts. | hierarchy, craft |
| Hierarchy | 7.9 | Strong. 02→03 clearly moves attention into the selected row and full title. Things has one dominant action per row. Here four Play locations need context to disambiguate. | content-first, hierarchy |
| Spacing & density | 6.9 | Competent after TYPE-04 cap. 43 pt for two lines versus roughly 28 for one in Things earns its space. With Inspector open, 03:70 leaves just 132 pt for the title. m01’s 17 pt step is too short. | conventions, accessibility |
| Color & contrast | 6.0 | Competent, major ceiling 6.9 from APPEAR-03/04. The selected row clears 9:1 in both modes. Unlike Podcasts 34, the Dark tab falls below even the special floor. Light secondary text also misses. | color-restraint, accessibility |
| Iconography | 8.2 | Strong. 03 keeps add, star and download optically aligned like Things’ light row accents. The same triangle can target a different Episode in the bar. | conventions, plain-language |
| Consistency & polish | 6.8 | **Stability Light 6.8, Dark 6.8**, Competent. Excellent reserved space through 16–19 and delayed 42→44, like POLISH-09. The two narrow inventory mismatches keep stability in Competent. Its band and CTRL-07 each limit polish to 6.9. | stability, craft |
| Clarity | 7.6 | Strong. 18 says exactly what populates History and 44 names its reversal, comparable to BBEdit’s inline instructions. m12’s invitation and narrow Help are less reliable. | plain-language, feedback |
| Platform fit | 4.9 | Weak by MENU-02 blocker cap, with WIN-03 also major. The underlying 8.0 reflects a genuine Mac workspace. The missing Episode command falls below BBEdit’s command coverage. | conventions, discoverable-commands |
| Interaction & feedback | 4.8 | Weak by AX-01 blocker. Visible, named recovery in 44 and correct return in 06 carry real value. The contradictory control state hits a common decision. RESP-01 separately caps at 6.9 under measured load. | accessibility, forgiveness, feedback |
| Overall | **6.8** | High Competent. It serves the Library task and looks at home beside Things and BBEdit. Confidence in the Inspector’s Played state is the biggest constraint. The weakest category plus 2.0 sets 6.8 as the ceiling. | user-control, character |

## Next step

**One priority — make the Inspector’s Played control expose one unambiguous state.** Both blockers precede performance and visual majors. This one arises while deciding what to listen to, across Views, Search and Playlists, before the listener needs any secondary navigation. It touches no fixed owner choice. There is no exact named anti-pattern for a contradictory accessibility trait. ICON-03 is the closest contrast. A meaningful action name is only part of the job when the same button also reports state. Things 02’s completion affordance is a useful visual reference for distinguishing the current mark from the next action. I make no claim about Things’ spoken output.

**Likely cause.** EpisodeInspector 548, 565 and 579 derives the verb and a binary description from badge.played, passes both as a single label, and leaves the symbol-backed button’s selected semantics implicit. Neither that label nor MacIconLabel supplies an independent state value. An inferred checkmark trait or XCUI’s own mapping could explain the flag. The binary wording also discards In progress. Verify which layer contributes the flag with the Mac accessibility inspector and VoiceOver before changing the control.

**Minimal candidate.** Keep the action button and its 28 × 28 hit area, symbol, placement, shortcut and edit handler. Give the button sole ownership of its accessibility description. Expose “Mark Played” or “Mark Unplayed” as the next action, the same State string as the Inspector as its value, and no independent selected trait for this momentary command. Keep the decorative symbol out of state inference. This applies accessibility and feedback while preserving the owner’s Inspector, domain language and glass treatment.

**Acceptance and tradeoff.** Repeat the 37 sampled unplayed or partially played cases with zero false selected states. Add a played case and its inverse, checking the action and value after click, Down, Undo and reselection at all three widths in Light and Dark, including Show Borders. Confirm one comprehensible announcement per focus and no duplicate glyph, no movement and no change to the stored edit. Interaction and clarity should improve. A longer announcement or loss of useful toggle feedback would be a regression. If the native AX state and speech already agree with the row and only XCUI synthesizes the flag, leave the visual and control design intact and correct the test interpretation. The current compact group, stable direct manipulation and scoped recovery are worth keeping.

Diagnosis only. No implementation or iteration performed.
