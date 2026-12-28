| Independent reference | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings | 9.4 | 9.6 | 9.5 | 8.3 | 9.1 | 9.2 | 9.2 |
| BBEdit · 30-settings-menus-and-shortcuts | 8.3 | 8.5 | 8.8 | 7.2 | 7.8 | 8.2 | 8.1 |

I scored the two original PNGs before looking at PodList or the guide's calibration numbers. No earlier PodList grades or other advance exposure beyond the assignment and brief. My seven-category means were 9.19 and 8.13. The guide's Sol and Opus means were 8.64 and 8.64 for Things, 7.81 and 6.73 for BBEdit. I rewarded BBEdit's compact paired menu and shortcut columns (roughly 20 pt pitch) more generously despite the crowded source icons and faint “click to set” hint. Things earns its lead with a single reading edge, blue headings and a roughly 28 pt task rhythm. The trial text is faint. I retained my independent scores and used the guide’s anchors, measured thresholds and caps below.

# PodList for Mac · Round 26 · Independent audit

## Frame

- **Task** — Find an Episode through Subscriptions, Views or Search, organize it in a Playlist and control playback while browsing.
- **Target** — Installed Mac app with SwiftUI scenes and AppKit tables.
- **Era** — Current build per brief, macOS 27.2 (26B123), Xcode 27.2 SwiftPM debug UI tour. Exact linked SDK unverified. App Light and Dark, each repeated in part with Show Borders. No controlled accent switch, live System change, glass tint, increased contrast, reduced transparency, reduced motion or enlarged-text run.
- **Posture** — Sovereign Library with background playback and transient editors.
- **Audience** — Perpetual intermediate who may use the queue daily and edit rules only occasionally.
- **Nearest exemplar** — Things for a personal collection with fast selection. Mimestream is a better density comparison for list plus detail, BBEdit for command coverage. I also used Apple's macOS 27 Podcasts scrolled Light/Dark views 23 and 30, Settings 34 and the Font Book borders reference 12. Podcasts lets the bottom capsule float over content. PodList reserves room for a wider transport and more queue information.
- **Character, all owner-fixed** — Leading source list and trailing Inspector that swap at narrow widths, grouped native fixed toolbar, scoped status and Undo strip, bottom player with glass styling, brand blue and domain-specific names including Episode, Entry and Active Playlist.

Keep System/Light/Dark, Multicolor branding including Dark Settings, the glass treatments, explicit clicks/reselection/arrows opening the Inspector and a hidden Inspector staying hidden on return. New navigation and filters outrank delayed Undo. Other constraints are two-click Unsubscribe, in-place deletion with Restore and Close, Rewind to Here on a selected Timeline row, no Mark All Played in Subscription Settings, release-only Spotlight and donations, and MCP initially off. Conflicts still count. None is a redesign target.

## Flows

I inspected **178 original PNGs and 178 corresponding XCUI trees**, 80 per appearance including n01–n10 and nine more per appearance with borders. I reviewed the images in strips and at source resolution for details, checked role, name, value, identifier and state across the trees against the 22,369 measurement records, and grouped repeated controls for review. The escaped slashes in the Server URL are serialization differences. I used the frozen README, screens.csv, anchors.csv, measurements.csv, menus.txt, timings.csv, both timings.txt files, drivers and apps/apple source. No new runs. Guide revision 0c0e8dd. All PodList references below are relative to the frozen evidence. A number identifies the matching PNG and tree in both appearances unless qualified. A colon followed by a line number identifies the tree line, also the source-line key in measurements.csv. Swift names default to Sources/PodListUI under apps/apple. M denotes menus.txt lines.

### What the frames establish

| Strip and window in points | Recorded action and outcome |
|---|---|
| 01–09 · 1180 × 760 | Subscriptions grouped by Download Rule → New this week → click “Who sets the price of rice?” opens the Inspector. Hide, visit Subscriptions, return. 06 retains the gray row with Inspector hidden. Clicking it again opens 07. ⌥⌘I hides 08 and Down opens “The quiet edge of the solar system” in 09. Selection and title agree. |
| 10–15 · 1180 × 760 | “rice” leaves one match, “ricezzz” offers Edit View… and Clear Search. Escape restores six. ⌘F routes to Library Search, then the driver explicitly focuses the field separately, so initial automatic focus is unproven. 13 shows the same query in Library scope, then Starred and All Views. |
| 16–22 · 1180 × 760 | Default Entries → click an Entry for its Inspector → empty History with an explanation → populated Listening Timeline → Commute. ⇧⌘N, type Weekend, see Create Playlist change from disabled to blue. The tour cancels. No creation or sync outcome shown. |
| 23–26 · 1180 × 760 | Market Hours expands its description in place. Expand the player, switch from Chapters to Details, inspect Up Next. Playlist › Switch Playlist… in 25b replaces Switch Playlist with Done and checks Default beside the other choices. 25a speed and timer hover expose independent minus/plus controls. The driver tests availability and conditionally exercises 1× ↔ 1.25× and Off ↔ five minutes (PodListUITour around 1470). The stills show the hover targets. |
| 27–32 · 640 wide | Playback, Playlists and Podcasts, Appearance, Help, Server, Automation measure 664, 480, 379, 262, 341 and 573 high respectively. The selected toolbar tab and title change together. The content ends near the last group even on short Help. |
| 40–45b, 46 · 1180 × 760 | Remove “When a currency disappears” from Commute, select Inflation, click Undo, type Inflation while completion is held, release via test notification. Only the explicit Edit › Show Restored Entries action clears the query and selects the restored Entry. 45b repeats the result. 46 is the post-timing wide window. |
| t01–t10 · 960 × 1080 | t02 already has a selection and Inspector. t03 click, t04 hide, t05 away. Dark t06 returns with hidden Inspector, t07 reopens, t08 Down changes Episode, t09 filters, t10 clears. **Light t06–t10 stay in Subscriptions.** Deep Field is selected in t08 and t09 says No Matching Subscriptions. t10 restores three. The driver sent a click after checking hittability. It did not assert the resulting destination. This is a missed test path with an unexplained outcome. |
| m01–m04 and n01–n10 · 760 × 552 | One scroll missed Subscriptions in the original run, so m05–m10 do not exist. Fresh supplemental runs in both appearances reach it by sidebar click. n02 shows six Episodes with sidebar, n03 trades sidebar for Inspector, n04 hides both, n05 shows Subscriptions, n06 returns to the selected rice row with Inspector hidden, n07 reopens on reselection, n08 Down opens the next Episode, n09 filters to rice with focus and no selected match, n10 clears to six. The prompt for an Episode in n09 makes sense. |
| t/m11–17 · both smaller sizes | Despite the “entry” filename these are Default **Listening Timeline** events. Voyager is selected. t12 has no Inspector. m12 shows “Select an Episode” beside the selected event and the prompt remains at m15 after cancel. The selected event supports Rewind, so these frames cannot verify Entry selection. m13 already contains Weekend. t/m16–17 already show Details, so there is no second observed tab change. |

The prompt at m12 (selected row lines 16–18, prompt 55) is a real mismatch with the visible selection. PlaylistContentView.swift 297–315 stores Timeline selection separately with no Episode activation. MacWindow.swift 1466–1499 and WindowRestoration.swift 189–210 allow a narrow pane without a selected Episode. That explains how the prompt can arise. It does not establish an ignored Episode click. Similarly, PodListUITour.swift gradeWidth around 280 contains conditional steps, while Minimum.swift around 154 retries scrolling and checks the destination. I give the supplement full credit at minimum width and leave the missing tiled Light return unverified.

### Stability measurements

Both appearances, 42 → 44, held reply → released reply. Window origin (370,190) subtracted. These are left and top in pt, with the same values before and after. The 2× pixel images and trees agree on the stable layout.

| Core anchor | Source lines 42 → 44 | Relative x, y | Absolute Δx, Δy |
|---|---|---|---|
| Search containing Inflation | 149 → 150 | 953.5, 17 | 0, 0 |
| Toolbar Play | 143 → 144 | 725, 0 | 0, 0 |
| Selected row | 68 → 69 | 225, 117 | 0, 0 |
| Play from Here | 73 → 74 | 529, 126.5 | 0, 0 |
| Inspector title | 93 → 94 | 918, 268 | 0, 0 |
| Player | 122 → 123 | 14, 662 | 0, 0 |

Search stays 131.5 pt wide. The driver asserts keyboard focus immediately before 44 (checkDelayedEntryUndo around 1491). There is no separate focus sample at 44. The 24 pt follow-ups at 44:65–66 start at (541.5,56) and (730.5,56). They fit the existing strip. Dark 44 shows “Undone: Remove from Playlist”, Light shows “Up to date”. Both trees at line 64 already say “Up to date”. A five-second EditingNotice can expire between acquisitions. The driver checks the acknowledgment. There is no basis for calling it missing in Light. LibraryModel.swift 1635–1666 defers reveal when the origin or visible set changed. EpisodeEditingViews.swift 434–471 keeps the strip mounted.

45 → 45b holds the revealed row at y 203 (line 94), title 119, player 148 and cleared field 175. Its x change to 938.5 from 44 follows the requested reveal. The pane swaps in n02–04 and n06–08, expanded description in 23–24 and toolbar reflow between widths are likewise user-caused. In 25b peer headings at y 162 and 163 (19,24) differ by 1 pt. I found no demonstrated unsolicited displacement over the 2 pt tolerance. The usual gradeFrame wait of 0.35 s (around 145) and the direct capture at 44 (1544) supply settled observations. They cannot prove every intermediate position, focus transition or exact input-to-change interval against the guide’s 500 ms causality window. There is no delayed narrow-window replay or separate interrupted navigation run.

### Response evidence

PodListUITour.swift recordResponseTimings around 2262, TourResponseTiming.swift 131–178 and timings.csv rows 2–15. Clean Tart VirtualMac2,1 guest, four vCPUs, 8 GiB, synthetic local demo server, separate stores and identities, varying host contention including heavy CPU load. No specified fixed network or CPU throttle. Each cell is **p75 / maximum in ms, 5 of 5 samples per appearance per task**, nearest rank, opening size only. The timing endpoint is a display-link target timestamp after the result appears, potentially a frame late. Keyboard readiness is a separate endpoint.

| Input → endpoint | Light | Dark |
|---|---:|---:|
| Sidebar → New this week list | 813.4 / 1867.3 | 1067.4 / 1354.5 |
| Selection → Inspector title, opening | 325.5 / 461.1 | 1003.8 / 1243.9 |
| Selection → Inspector title, already open | 264.8 / 417.9 | 767.3 / 985.3 |
| ⇧⌘N → sheet | 1588.6 / 3624.8 | 1455.9 / 5459.9 |
| ⇧⌘N → editable Name owns focus | 394.9 / 1216.9 | 834.1 / 2176.2 |
| ⌘, → Settings | 516.1 / 728.1 | 786.9 / 806.2 |
| Last e → filtered rice list | 358.2 / 381.2 | 751.5 / 1250.9 |

Every measured p75 exceeds 200 ms. The most persuasive failures are the keyboard commands with no separate acknowledgment in their command paths. The sheet result exceeds a second in both appearances. No timed evidence establishes when a menu flash, selection highlight, busy indicator or animation first appeared, or whether a busy indicator was visible by one second. The filter timer ends at results. Character echo has no separate measurement. No 10 s sample, hitch trace, physical machine, release, cold launch or cross-appearance speed comparison is available.

Opening Inspector phase p75s in ms (Light/Dark) are 193.3/236.9 to selection handling, 14.6/28.4 from handling to shell body, 155.0/528.5 from body to display. Already open gives 141.8/369.8, 34.0/73.7 and 73.2/332.7. These percentiles cannot be added. NativeEpisodeTable.swift 627–647 routes selection, MacWindow.swift 1120–1264 updates command and Inspector context and EpisodeInspector.swift 307–318 already defers details. The timing ends at the title. The evidence cannot assign the delay to a particular query, render step or theme.

### Visual and accessibility evidence

At 03 the 225 pt source list, 685 pt table and 270 pt Inspector form a clear progression. Two-line rows on 43 pt centers justify their extra height over Things. t03 leaves 465 pt for rows, n08 490 pt after the swap. Secondary columns yield before the title. Middle truncation keeps ends visible and the tree retains whole names. The most attention-grabbing detail is the 180 pt artwork above the title. I would keep the strong artwork for podcast recognition. Its cost is less visible Show Notes in short windows.

The tree separates the Market Hours link (03:71, 75 × 22 pt), Add (72, 30 × 25), row Play (73, 29.5 × 26), Inspector Play (161, 40 square), icon actions (162–166, 28 square) and transport Play (185, 46 pt). MacIconLabel.swift 4–13 supplies a content shape. Hover adjustment buttons are 32 × 20 (25a speed 14/16 and timer 12/14). Slider, menu and search bounds at 03:188,201,204 are only 12, 17 and 18 pt high. Those are AX bounds. Native target expansion and pointer edges are unmeasured. The 18.5 pt choice rows in 25b:29–31 have explicit label padding and content shapes (NowPlayingQueue.swift 273–289). No failure inferred from a glyph or bezel.

I checked AX names against the pictures, including the New Playlist text field with Weekend at 22:156, selected Default at 25b:29, labeled speed and effect pickers, type 40 toggles with value 0 in these samples, the secure field at 31:10 and off MCP switch at 32:12. The raw slider position 754 at 03:188 has a time representation in PlayerViews.swift around 520. I excluded scroll internals, system traffic lights and disabled 1 × 1 layout probes such as nowPlaying.layout.bar from the count of app commands. XCUI does not report full AX subroles, spoken output or menu key equivalents.

**Contradictory state.** In 09:160,164 the Inspector says Unplayed while the “Mark Played, Unplayed” button reports selected=true. This occurs on all 40 instances of that label, including two disabled, across both themes and borders variants (also 03:164). Star, Not starred at 03:163 reports false. “In progress” at 03:160 is compatible with a binary unplayed flag. The defect is the extra selected state on the action, even for an untouched Episode. EpisodeInspector.swift 565,577–579 uses a checkmark circle for both states with different fills, and names a plain button without explicitly controlling selection. Whether the symbol, framework or snapshot bridge introduces this bit is unresolved. I score the supplied state contract. I have no recording of VoiceOver saying “selected”.

**Contrast.** I sampled solid glyph interiors and their local background in the original captures, converted the embedded display profile to sRGB and used relative luminance. Rectangles are source pixels x,y,w,h. These are local measurements, with no claim about unrecorded backdrops.

| Target | Light foreground/background and ratio | Dark foreground/background and ratio |
|---|---|---|
| 27 selected Playback, 200,126,102,28 | #2146BE / #FDFDFD · 7.69 | #435FDD / #484747 · **1.73** |
| 03 title-bar count, 553,54,278,31 | #808080 / #FFFFFF · **3.95** | #959494 / #2B2A2A · 4.73 |
| 03 status, 518,121,113,31 | #606060 / #FFFFFF · 6.29 | #A0A0A0 / #242222 · 6.05 |
| 03 selected title, 554,314,409,62 | #FFFFFF / #193CAD · 9.17 | #FFFFFF / #1C35A6 · 9.96 |
| 03 player elapsed, 599,1440,68,32 | #606060 / #F6F6F8 · 5.83 | #A0A0A0 / #2A2A2F · 5.46 |

Dark's selected Settings label is below even the 2.5 native Dark accent floor, including the borders sample. The Light recurring small count misses 4.5. The owner retains the accent. Borders 02/03 add edges to row Add/Play, sidebar creation, Inspector controls and transport skip, while Settings groups and 13's sheet controls gain definition. The row podcast text and player title still look like content. NativeEpisodeCell.swift 207–263,682–690,953–974 outlines Add/Play only. PlayerViews.swift 148–166 exposes title activation. Search uses regular glass (MacWindow.swift 1458) and Inspector controls have an opaque accessibility fallback (MacGlass.swift 24–36). The player's glass-like silhouette includes an opaque backing, fine edge and shadow (NowPlayingSheet.swift 323–333,389–410). A floating appearance alone cannot establish translucency or scroll-edge behavior.

## Cross-screen inventory

Grouped only where the patterns match. **S** means inline neutral “Up to date” under the toolbar at leading, a sync status. **P** means dark/light foreground transport symbols on the pale/dark bottom capsule. **R** means neutral row-end Add and Play symbols. **G** means neutral, labeled grouped form controls with an accent selection or active switch. **H** means secondary explanatory text directly below its group. “none” means absent from these frames. No failure or recovery run is pictured. Empty search results are ordinary states.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions 01,05,n05,t05 | S | none | none | none | Light t09 centered neutral No Matching Subscriptions with Add Podcasts… and Clear Search | none | Leading list, highlighted show, P | Group headings give Download Rule |
| Views and filtered list 02–12,14,t/n/m | S | none | none | none | 11 centered No Matching Episodes, neutral Edit View… and Clear Search | none | R, Inspector Play, P | Centered “Change this View or Search…” |
| Library Search 13 | S | none | none | none | none | none | Top search with scope, Create View… and R | Scope in field |
| All Views 15 | S | none | none | none | none | none | Named rows, sidebar New View… symbol, P | Counts by name |
| Entries 16–17,20,40–46 | S or leading “Undone…” in neutral ink | none | none | Trailing strip, named Undo then Show Restored Entries + Redo | none | none | Top Play This Playlist → Play Now on selection, row Play from Here, P | Drag and Move alternatives in table name |
| History 18 | S | none | none | none | Centered No History, explanatory text | none | Center Play This Playlist plus toolbar, P | “Play an Entry to begin…” explains exclusions |
| Timeline 19,t/m11–12,15 | S | none | none | none | m12/15 Inspector “Select an Episode” | none | Neutral Rewind on selected event, P | Event description and time, Inspector hint |
| New Playlist 21–22,t/m13–14, borders 13 | none | none | Attached sheet, Name, neutral Cancel | none | Empty field in 21 | none | Lower right Create Playlist, dim → blue | Name stays visible |
| Podcast 23–24 | S | none | none | none | none | none | Header subscription and description controls, R, P | Inline expanded prose |
| Now Playing 25,25a,25b,26,t/m16–17 | Active name and check in right chooser | none | none | none | Left No Chapters with neutral guidance | none | Top transport, right Switch Playlist ↔ Done, row Play from Here | Left Choose Details for show notes, lower Open Active Playlist |
| Playback 27 | none | none | none | none | none | none | G, placement, speed, effects | H on play behavior and sync |
| Playlists and Podcasts 28 | none | none | none | none | none | none | G, Refresh Now and Import/Export | H on cadence, progress and resumption |
| Appearance 29 | none | none | none | none | none | none | G, Theme, Text Size and swipes | H on sidebar size and View shortcuts |
| Help 30 | none | none | none | none | none | none | Neutral grouped destination buttons | PodList Help and Keyboard Shortcuts |
| Server 31 | none | none | none | none | none | none | Grouped Devices…, Pair This Mac dim, Disconnect | Server Address and pairing label above input |
| Automation 32 | none | none | none | none | none | none | Open Shortcuts and G, MCP and CLI off | H on privileges and scope |

**Mismatches counted in stability.** Search keeps its location but drops scope in m02/n02 compared with 02,10,13 and n09. The m12/m15 prompt offers the same advice as an unselected Episode list while a selected Timeline event is actionable. Light t06–10 changes which object the same search sequence acts on, with causation unresolved. I discounted confidence in that path. The Dark 44 acknowledgment difference is a sampling issue. Centered History adds a local action without moving the toolbar command. The expanded transport moves to the top on explicit expansion. No competing success color, error-location comparison or unexplained primary-button jump is established.

## Checklist

**Coverage 59.6%** — 90 of 151 applicable checks resolved. Of 169 total, **78 pass · 12 fail · 61 N/O · 18 N/A**. The 12 failures comprise **2 blockers** (AX-01, MENU-02), **6 majors** (RESP-01, CTRL-07, DRAG-02, APPEAR-03, APPEAR-04, EDIT-03) and **4 minors** (CTRL-05, PTR-04, APPEAR-10, COPY-03).

Each row gives the verdict and basis. Failure severity follows the applicable checklist. “Source” indicates an implementation finding or risk, separate from an exercised failure. A pass refers to the sampled task or a directly verifiable implementation property. Unrecorded runtime behavior stays N/O. N/A rows identify the absent prerequisite. No missing parent was counted twice.

| ID | Verdict | Severity on failure | Evidence or limit |
|---|---|---|---|
| FLOW-01 | pass | | 42→44 six stationary anchors and 45→45b settled. 03→04 and n02→03 resize by explicit action. |
| FLOW-02 | pass | | 42 focused, pre-44 assertion, same row and title position at 44, 45b focused. No spontaneous scroll in the recorded reply. |
| FLOW-03 | pass | | Inflation survives release in both runs. LibraryModel 1635–1666 compares origin and matches before revealing. |
| FLOW-04 | N/O | | 44 follow-ups fit wide and m13–14 buttons fit minimum. No 760 pt delayed Undo or error. |
| FLOW-05 | pass | | 25b peer headings differ by 1 pt. 25→26 keeps Up Next aligned. |
| FLOW-06 | pass | | 11,18,25 each fill the empty region with a state. 42→44 keeps the status slot. |
| FLOW-07 | pass | | 16–20 Play retains its toolbar slot. 21–22 and t/m13–14 keep creation lower trailing. |
| RESP-01 | fail | major | Observed result latency. ⇧⌘N at 1588.6/1455.9 ms and ⌘, at 516.1/786.9 exceed 200. No earlier app acknowledgment identified for these shortcuts. An unmeasured system cue could change the first-response judgment. |
| RESP-02 | N/O | | Last e to results excludes neither filtering nor list presentation. No timed typing echo or drag frames. |
| KEY-01 | N/O | | Down, Escape, Delete, ⌘W, ⇧⌘N, ⌘F and ⌥⌘I sampled. No full keyboard-only circuit of panes, controls and sheets. |
| KEY-02 | pass | | 41–45 Undo, 13 Search, Settings and sheet cancellation use familiar actions. PlaybackCommands 119–169 protects editing and sheet defaults. Find collision graded under Edit. |
| KEY-03 | pass | | LibraryCommands 136–144, KeyboardShortcuts 52–69 and Help 134–152 expose related Command families. Some advanced queue and chapter actions need Option. |
| KEY-04 | N/O | | 10 and 22 show active fields. No forward and reverse traversal with keyboard navigation on. |
| KEY-05 | N/O | | KeyboardShortcuts 60–69 assembles ordered glyphs. Localization, mirroring and rendered menu equivalents unrecorded. |
| KEY-06 | N/O | | No international layout run, particularly for ⌘[. |
| KEY-07 | N/O | | Down verified, paging and document extremes untested. Space is deliberately transport in Library. |
| KEY-08 | pass | | 30 and M375 lead to ConnectionViews 130–153 explaining Space, Return, Delete and focus exceptions. PlaybackCommands 80–99,119–169 guards them. |
| DLG-01 | pass | | MacWindow 70 invalid link, PlaylistSettingsViews 311 permanent deletion and SharedLibraryRecoveryViews 52 potential loss. Routine Entry removal goes directly to Undo at 41. |
| DLG-02 | pass | | Permanent deletion names the Playlist and explains loss of History and retention of Episodes, PlaylistSettingsViews 311–315. |
| DLG-03 | pass | | Delete Permanently or Cancel, Open Without Them or Cancel, informational link error with OK. Same sites. |
| DLG-04 | pass | | Cancel and trailing Create Playlist at 22:157–158, t/m15 closed. PlaybackCommands 119–169 routes ⌘. to sheet cancel and respects disabled actions. |
| DLG-05 | pass | | Both loss confirmations use destructive roles with separate Cancel and no affirmative default shortcut. |
| DLG-06 | N/O | | 21–22 and m13 fit one attached sheet. A second window’s interactivity and sheet contention were not exercised. |
| DLG-07 | pass | | 21–22 Cancel/Create pair. Done in 25b ends an inline chooser, outside a modal stack. |
| DLG-08 | N/A | | No floating input-and-observe panel. Add Podcasts is a separate task window. |
| DLG-09 | N/A | | No app popover flow. The Playlist chooser is inline and speed choices use menus. |
| CTRL-01 | pass | | 16–19 three exclusive text segments, 27 nine-speed pop-up, 29 three-state Theme and 32 independent grouped switches. LibrarySettingsScreens 173,318–354. |
| CTRL-02 | N/A | | No hierarchical checkbox family or evidenced checkbox conversion in these independent settings. |
| CTRL-03 | pass | | 22:155–156 persistent Name, 31:9–10 labeled secure pairing field, 10 and 13 magnifier and named search field. Scope is a separate problem. |
| CTRL-04 | N/O | | FormNumbers 5–81 parses full localized drafts and ranges. Invalid-entry timing and field-level recovery not captured. |
| CTRL-05 | fail | minor | Source. NativeEpisodeCell 207–263 sets highlightsBy empty on the podcast button and updates for hover, with no distinct press drawing. |
| CTRL-06 | pass | | 25a speed and timer have focused menus, while Play, skip, seek and queue access remain visible. M246–310 mirrors the groups. |
| CTRL-07 | fail | major | m02/n02 show only “Search” beside an active sidebar. MacWindow 1380–1461 substitutes the generic prompt below 140 pt and suppresses the typed scope below 180. AX and tooltip still specify this list. n09 regains room after the swap. |
| CTRL-08 | N/O | | M39–41 and 133–137 expose cancellation. No sustained operation showing progress accuracy or cancellation outcome. |
| LIST-01 | pass | | 03 outline rows in the sidebar, flat native table for Episodes, 19 event table, 25 Up Next. |
| LIST-02 | pass | | 03 Episode, Published, Length, State and m12 Episode, Date are compact noun labels. |
| LIST-03 | N/A | | No user-facing ad hoc column sort in these lists. Saved View rules, chronology and explicit Playlist order determine order. NativeEpisodeTable 417–419,861 permits resizing. |
| LIST-04 | pass | | 03 two-line tracks and aligned columns, t03/n08 middle ellipses, retained full titles in AX. |
| LIST-05 | N/O | | MacWindow 901–910 binds expanded sections. No relaunch or Option-disclosure run. |
| LIST-06 | pass | | 06/n06 gray retained selection, 09/n08 new active row and 25b:29 check plus selected=true. |
| LIST-07 | pass | | 03,07,09,n07–08 click and arrow results. MacRowScroll 188–261 takes first responder and handles type-select and Return. NativeEpisodeTable 655–660,894–905 handles activation and reselection. |
| DATA-01 | N/O | | m13 retains Weekend, SheetSettingsDrafts and PlaylistEditingModel preserve drafts. No quit during an edit or interrupted save. |
| DATA-02 | N/A | | No manual-save documents or autosave-off mode. |
| DATA-03 | N/A | | No versioned document editor. OPML is interchange. |
| DATA-04 | pass | | 40–44 removes and undoes with named Redo at 44. PlaylistEditingModel 164–171,290–404 and MacTextUndo 71–106 define session history and field precedence. Redo not separately timed. |
| DATA-05 | pass | | 44 exposes Show Restored Entries without overwriting a later search. 45–45b brings the restored row and matching Inspector into view. |
| DATA-06 | N/O | | WindowRestoration 150–210 has identity/index fallback and pane sizes. 06 is within one session. No relaunch. |
| DATA-07 | N/O | | LibrarySettingsScreens 615–626 uses NSOpenPanel and NSSavePanel with PodList.opml. No extension preference or browsing run. |
| DATA-08 | N/A | | No open document set. Multiple Library windows are assessed separately. |
| DRAG-01 | N/O | | MacWindow 229, NativeEpisodeTable 770–784, M196,213–214 and NowPlayingQueue 249–269 provide drop and command paths. Finder, Dock and external round-trip not captured. |
| DRAG-02 | fail | major | Source risk. NowPlayingQueue 55–60,249–251,295–303 takes a same-Playlist drop straight to moveInQueue without Option. NativeEpisodeTable 784 and PlaylistContentView 226–247 check Option at drop and preserve the existing unique Entry in place. No physical Option drag recorded. |
| DRAG-03 | N/O | | Playlist moves go through editing, and LibraryDrops stages input. No actual completed drop reversed, including external data. |
| DRAG-04 | pass | | EpisodeTransfer 47–72,93–101 provides rich payload then URL/text and a deduplicated multi-item receiver. LibraryDrops 23 excludes misreading rich Episode drags as feeds. |
| DRAG-05 | N/O | | No drag image, threshold, destination highlight or teardown observation. |
| DRAG-06 | N/O | | NativeEpisodeTable 687–702 recognizes drop slots. Autoscroll, pending feedback and final selection not shown. |
| DRAG-07 | N/O | | MacRowScroll 206–212 preserves multi-selection for a drag. No inactive-window or cross-space test. |
| PTR-01 | pass | | NativeEpisodeTable 687–702 resolves actual clicked IDs. EpisodeEditingViews 80–134 filters by membership and context. Up Next has a separate four-action menu at NowPlayingQueue 254–263. |
| PTR-02 | pass | | EpisodeEditingViews 80–134 separates actions with limited dividers and omits shortcut variants in contextual use. EpisodeTableContextMenu builds native items. |
| PTR-03 | N/O | | NativeEpisodeCell 266 sets pointing hand and NativeEpisodeTable 709 supplies row swipes. No pointer shape and gesture sweep. |
| PTR-04 | fail | minor | Source. 25–25b Switch Playlist/Done and Open Active Playlist lack action help in NowPlayingQueue 161–177. Play from Here has it at 240. |
| PTR-05 | N/O | | NativeEpisodeTable 687–702,876–891 targets the clicked row without changing selection. No live outline or dismissal frame. |
| APPEAR-01 | N/O | | Separate Light/Dark sessions and 29's System choice. No following an OS change while running. |
| APPEAR-02 | N/O | | MacAppearance 140–172 and NativeEpisodeCell 781–784 branch for Multicolor. Only the blue case exercised. |
| APPEAR-03 | fail | major | Both borders 03 captures leave the custom podcast link without an edge. NativeEpisodeCell 207–263,682–690 explicitly treats neighboring controls differently. Other accessibility combinations unknown. |
| APPEAR-04 | fail | major | 27 Dark selected label 1.73 below 2.5 system floor. 03 Light recurring count 3.95 below 4.5. See measured regions above. |
| APPEAR-05 | N/O | | MacWindow 1461 and NowPlayingSheet 381 disable positional animations under reduced motion. No preference-on transition recording. |
| APPEAR-06 | pass | | 03,21,25,27 use materials for navigation, transport and tools. Table content, reading text and Settings groups have solid or standard substrates. |
| APPEAR-07 | pass | | MacWindow 1458 and MacGlass 24–36 apply regular glass to tools. 03 and 25 show separated control regions. The opaque player base is distinct from the glass controls. |
| APPEAR-08 | N/O | | No controlled scroll beneath chrome, edge transition, tinted glass or rich background comparison. |
| APPEAR-09 | pass | | 03/17 shared play, add, star, download and pane glyphs. 25a plus/minus pair has balanced weight. Checkmark shape carries some ambiguity. |
| APPEAR-10 | fail | minor | Market Hours at 03:71 is indistinguishable from secondary metadata at rest, including borders 03. NativeEpisodeCell 207–263 reveals the interactive styling on hover. |
| APPEAR-11 | N/O | | Settled images and first-result timing cannot reveal flashes, torn frames or intermediate shells. |
| TYPE-01 | pass | | NativeEpisodeCell 296 onward uses system title and small caption metrics, MacWindow 403 uses body, and 03/24 show Mac-scale 13 pt body with smaller captions. |
| TYPE-02 | pass | | 03,24,27 regular, medium and semibold system text. 32 separates technical paths from prose. |
| TYPE-03 | pass | | Default 03 row captions, 25 elapsed and 28 notes remain decipherable at actual size. Contrast exceptions scored separately. |
| TYPE-04 | N/O | | Named target sizes above meet 20 pt where established. Native slider, menu, field and chooser hit boundaries remain unprobed. |
| TYPE-05 | N/O | | 24 has roughly 19 pt leading for 13 pt text. Enlarged wrapping and clipping were not exercised. |
| TYPE-06 | pass | | 24's first three description lines from “Market Hours follows…” through “…starts with something” average about 76 characters, inside 45–90. |
| TYPE-07 | pass | | 18,24,27–32 use mixed-case headings and single weight emphasis. MCP and OPML are short technical initials. |
| TYPE-08 | pass | | 18 “Playlist’s”, 11 and 28 ellipses on follow-on commands, curly quotes at PlaylistSettingsViews 311. |
| COPY-01 | pass | | 17 Play from Here, 18 Play This Playlist and 44 Show Restored Entries distinguish action targets. Entry and Episode remain distinct. |
| COPY-02 | N/O | | FormNumbers has recovery text and EpisodeEditingViews 443–461 supplies Retry. No validation, sync or playback failure PNG. |
| COPY-03 | fail | minor | Source. NowPlayingQueue 220 gives only “No Upcoming Entries” in the empty body. Open Active Playlist is available separately, with no explanation of how to add to Up Next. 11,18,25 teach the next action directly. |
| COPY-04 | pass | | 21–22 title-style buttons, 27–32 sentence labels, PodcastScreens 497–521 and EpisodeInspector 560–579 concise action tips. |
| COPY-05 | N/A | | No generated content interface. Optional MCP service is off and the Library is a podcast client. |
| AX-01 | fail | blocker | 09:160,164 Unplayed with selected=true on Mark Played. Same contradictory command state in 40 snapshots. This is an XCUI finding, with spoken effect unknown. |
| AX-02 | pass | | 03 State column and Inspector text, player time, active marker and 25b selection check supplement color. 44 names the operation. |
| AX-03 | N/O | | 29 and M120–122 provide sizing. MacTextSize supports 100–200% in 10% steps. Retention at the largest size unobserved. |
| AX-04 | N/O | | Move Up/Down and named play commands substitute for gestures. No Voice Control, Switch Control or equivalent input run. |
| AX-05 | pass | | 03,25 show transport, title, elapsed position, speed, timer and queue visually. No critical app cue relies on sound in these tasks. Publisher-provided audio accessibility unassessed. |
| START-01 | N/O | | 01 is already loaded. No time to usable content or concurrent startup activity. |
| START-02 | pass | | LibrarySettingsScreens 488–531 has Hide Getting Started, Escape, task links and dismissal state. M377 and 30 reopen it. LibraryEditingModel 111 stores visibility. |
| START-03 | pass | | 18 explains how History is produced, 25 points to Details, and GettingStartedSteps teaches Views and Playlist placement. |
| START-04 | N/O | | No first-use permission sequence in this demo. |
| START-05 | N/O | | No displayed permission prompt or verified production purpose string. |
| START-06 | pass | | ConnectionViews 48–62 and M13–16 offer Start on This Mac alongside optional server connection. 31 supports pairing. |
| START-07 | N/A | | No account creation flow. Server pairing and Disconnect are device operations. |
| MENU-01 | pass | | M5,29,47,111,130,150,165,217,246,313,369 preserve App/File/Edit/View, domain menus, Window and Help. No rich-text Format needed. |
| MENU-02 | fail | blocker | Source and menu gap. 03:71,154 open Market Hours directly, M132 opens the collection and M138 needs separate Podcast focus. M165–215 has no corresponding Episode route. 31:8 Devices… and 32:8 Open Shortcuts are also absent from M11–21. See diagnosis. |
| MENU-03 | pass | | M49–58,138–148,202–215 retain unavailable commands with disabled state. LibraryCommands 135–164 guards the target. Dynamic content such as chapter names depends on actual items. |
| MENU-04 | pass | | M31–38,160–163,232–244 use short title-style actions. New Playlist…, Rename View… and Rewind to Here… signal further input. |
| MENU-05 | pass | | M175–195 and 254–284 go one submenu deep. All Podcasts and This Podcast are inline Section headings on Mac, PlaybackSpeedItems 16–34. Sparse app icon use in these declarations. |
| MENU-06 | N/O | | M44–45 and 315–318 include related All commands. Alternate masks and presentation cannot be read from the snapshot. |
| APP-01 | N/O | | M7 About PodList has its own group and standard selector. Panel build and copyright text unavailable. |
| APP-02 | pass | | M9 Settings…, timed ⌘, opens a separate native Settings scene at 27–32. PodListMac 159–167. |
| APP-03 | N/O | | No Services subtree in M5–27 or selected-text service exercise. PodListMac 213 registering a provider only covers vending. |
| APP-04 | pass | | M23–27 standard hide, hide others, unhide and terminate selectors in order, system-supplied shortcuts. |
| FILE-01 | pass | | M31–38 and LibraryCommands 135–145 supply ⌘N New View and ⌘O Import OPML for the supported file-opening operation. PodListMac 53–61 stages external files for preview. |
| FILE-02 | N/A | | No persistent opened documents for Open Recent. An OPML import is staged into the Library. |
| FILE-03 | N/O | | M44–45 Close and Close All exist. No multi-tab close exercise. |
| FILE-04 | N/A | | No editable document duplication or Export As lifecycle. OPML export is a Library snapshot. |
| FILE-05 | N/A | | No print or page setup feature. |
| EDIT-01 | pass | | M49–50 head Edit, 41 and 44 name Remove from Playlist. EpisodeEditingViews 605–617 and MacTextUndo choose the current operation. |
| EDIT-02 | N/O | | M54–58, 40→41 Delete, NativeEpisodeTable 744–767 and MacRowScroll 231–244 cover selection paths. No cross-focus Cut/Paste matrix. |
| EDIT-03 | fail | major | Source conflict. M60 Search Library precedes M61–68 standard Find. LibraryCommands 191–197 intentionally gives both ⌘F and resolves in menu order. 13 exercises the first. Text Find loses its independent equivalent when both apply. No assertion about a specific untested editor. |
| EDIT-04 | pass | | M69–109 contain spelling and grammar, substitutions, transformations, speech, dictation and Emoji & Symbols. PodListMac 147 installs TextEditingCommands. |
| EDIT-05 | pass | | NativeEpisodeTable 744–759 copies resolved IDs to pasteboard items, MacWindow 666–670 supplies selected titles and feed URLs. ConnectionViews 146 describes Episode title and share URL. |
| FMT-01 | N/A | | No rich-text authoring. Show Notes are read. |
| FMT-02 | N/A | | No formatting commands or attributes to toggle. |
| VIEW-01 | pass | | M111–128 includes sidebar, text size, Inspector, description and Enter Full Screen. |
| VIEW-02 | pass | | 03→04 and 23→24 change Hide/Show state. View contains presentation commands and M313 onward contains tiling and window navigation. |
| WMENU-01 | pass | | M315,317,363 separate Minimize, Zoom and Bring All to Front. |
| WMENU-02 | N/O | | M317 Zoom present. No return-to-user-size run. |
| WMENU-03 | N/O | | M367 lists one Commute window. No multi-window alphabetical comparison or modal exclusion test. |
| HELP-01 | pass | | M369–377 trailing Help opens PodList Help via PodListMac 154–157. ConnectionViews 125–153 teaches queue, focus, shortcuts and recovery. |
| HELP-02 | N/O | | M371–377 search field and results table plus separated Getting Started. No query or production Help Book lookup. |
| TEXT-01 | N/O | | Native text input at 22 and focus guards in PlaybackCommands. Cocoa kill/yank and custom DefaultKeyBinding not run. |
| TEXT-02 | N/O | | M69–95 exposes commands. No replacement, smart punctuation or spelling-underlines exercise. |
| WIN-01 | N/O | | Native WindowGroup and traffic lights at 01 and 03. No exercise of all three window controls including full screen. |
| WIN-02 | N/O | | 06 selection recedes, 21 parent is behind a sheet. No controlled app-inactive and main-but-not-key comparison. |
| WIN-03 | pass | | 03,t03,n03 and m12–17 retain the central task and controls at 1180,960,760. Narrow sidebar scroll reaches Subscriptions in n05. Multidisplay use not sampled. |
| WIN-04 | pass | | 01 Subscriptions, 03 New this week, 20 Commute plus counts. 27–32 pane names are concise. |
| WIN-05 | N/O | | 03:182–195 playback-only content, M246–310 transport, MacWindow 1300 “Playback stopped” and 657 clearance. Up Next opens with queue focus, whereas Now Playing opens with section focus (NowPlayingSheet 75–80,431–433 and MacWindow 277). Both show the queue. No live error needing action or last-row scroll under every expanded state. 25b's bottom Open Active Playlist has M307. |
| WIN-06 | N/O | | M128 system command and Window tiling entries, no actual enter/exit sequence. |
| WIN-07 | pass | | M34 and LibraryCommands 140 expose Open in New Window for eligible content. PodListMac 107–167 separates discovery, Settings and Help. |
| WIN-08 | pass | | M31, LibraryCommands 136 and PodListMac 107 give independent Library targets. 21–22 keep the working list visible behind its sheet. |
| WIN-09 | N/O | | Native frame visible. No empty-area drag or system double-click preference test. |
| WIN-10 | N/O | | Three settled sizes. No continuous resize, edge-hit or frame-time trace. |
| TOOL-01 | pass | | 03,16,23 leading sidebar/back and title, grouped actions then search and trailing Inspector. MacWindow 408–457. |
| TOOL-02 | N/O | | 16 vs t/m11 switch the section picker below the bar at the layout breakpoint. No actual overflow menu or continuous squeeze run. |
| TOOL-03 | pass | | 16–19 organize navigation, section and playback tools, and trailing search/pane controls. MacWindow 423–449 separates the text picker with a fixed spacer. |
| TOOL-04 | pass | | 03 and 23 use familiar sidebar, chevron, Play and Inspector symbols without competing prominent fills. |
| TOOL-05 | pass | | MacWindow 408–457 places frame controls in ToolbarItem slots. No inappropriate form switches or checkbox group there. |
| TOOL-06 | pass | | 04→07,08→09,n04→05 and M118,123 show pane recovery. Fixed native toolbar offers no customization mode by design. |
| SIDE-01 | pass | | 01 default leading source list, retained at t03 and initially present at n02. |
| SIDE-02 | pass | | 01 and MacWindow 901–930 show section → destination. Episodes and Entries use the adjacent column. |
| SIDE-03 | pass | | n03–05 and 07–09 visible toggles, M118,123, LibraryCommands 121 ⌃⌘S and ConnectionViews 138 ⌥⌘I. |
| SIDE-04 | pass | | 03 and 06 source highlight remains when focus leaves. 17 retains Default and 23 retains the Subscriptions parent. n03 intentionally hides the source. |
| SIDE-05 | N/O | | Fine dividers at 03 and t03. No manually dragged minimum or maximum divider positions. |
| SIDE-06 | N/O | | MacWindow 347 native sidebar, 29 explains system size, n05 scroll succeeds. No changed sidebar-size sample. |
| SET-01 | pass | | 27–32 consolidate app options. M143 Subscription Settings… and M242 Playlist Settings… stay object-specific. |
| SET-02 | pass | | 29 offers System/Light/Dark with System default in LibrarySettingsScreens 169–173. Sidebar sizing follows macOS. No duplicate system accessibility switches. |
| SET-03 | pass | | 27–32 six fixed selected tabs and measured pane heights. ConnectionViews 73–99 tracks per-pane content. Contrast graded separately. |
| SET-04 | pass | | 27–32 window titles match selected tabs. ConnectionViews 75 persists PodList.settingsPane in AppStorage. |
| SET-05 | pass | | LibrarySettingsScreens 45–55,169–174,388,418 bind switches, Theme and policies directly. No ordinary commit step in 27–32. |
| SET-06 | N/O | | 30:17 Zoom disabled. Relaunch with Settings previously open unavailable. |
| SYS-01 | N/O | | PodListMac/AppIntents 79–186 declares play, pause, search and Library actions. 32 links Shortcuts. No installed actions or production donation check. |
| SYS-02 | N/O | | PodListMac 213 servicesProvider and ConnectionViews 127 describe Add to PodList. No service registration or execution from another app observed. |
| SYS-03 | pass | | M147,162,208,241 Copy PodList Link. PodListMac 113–132 routes typed URLs when ready and rejects invalid ones without autoplay. |
| SYS-04 | pass | | 03:166,23, EpisodeInspector 567–571, PodcastScreens 514–521 and EpisodeTableContextMenu 32–36 use system sharing for available URLs. |
| SYS-05 | N/O | | PodListMac 33–48 and SpotlightIndex 41 gate production indexing. No release search, update or removal evidence. |
| SYS-06 | N/O | | PodListMac 73–103 stages a shared feed. Installed Mac share extension untested. Browser-specific handoff, password login and Finder document actions have no demonstrated task here. |
| SYS-07 | N/O | | Playback continues with closed windows per Help. No Dock playback or live minimized-window capture. |
| EXTRA-01 | N/A | | No menu bar extra in the Mac scene set. |
| EXTRA-02 | N/A | | No extra → no click surface. |
| EXTRA-03 | N/A | | No extra → no visibility preference or hidden commands. |
| EXTRA-04 | N/A | | Sovereign Library with background audio, no dual-mode quick utility. |
| FOOT-01 | N/O | | No release bundle weight, cold launch, idle memory, CPU or WindowServer comparison. |
| FOOT-02 | N/O | | No representative sustained scroll, refresh rate or hitch milliseconds per second. |

## Scores

### Mac fit by signal

S = image, R = recorded interaction, B = XCUI menu or tree, C = frozen source. I use “foreign” for an identified break in the Mac command contract even inside an otherwise native app. The signal scores judge the observable subset before the checklist ceilings.

| Signal | Verdict | Basis |
|---|---|---|
| L1 frame | Native | S 01,03 traffic lights, unified title and toolbar. Drag behavior untested. |
| L2 type | Native | S/C 03,24 SF role hierarchy and standard caption sizes. |
| L3 controls | Native | S 16,21,27–32 exclusive segments, pop-ups, grouped switches and sheet actions. |
| L4 menus | Native | B/C M47–109,175–195 and EpisodeTableContextMenu system items, separators and submenu structure. No live menu pixels. |
| L5 notation | Native | C ConnectionViews 134–152 and KeyboardShortcuts 69 use ordered Mac glyphs. Other locales unknown. |
| L6 sidebar | Native | S 01,03,06 leading source selection and differentiated active row. Inactive app untested. |
| L7 symbols | Native | S 03,25a familiar SF playback, sidebar and timer symbols. |
| L8 Settings | Native | S/R 27–32 separate, titled pane window, resized to content. |
| L9 density | Adapted | S 03,t03,n08 deliberate two-line table and compact action footprints. |
| L10 materials | Adapted | S/C 03,25, borders 03, MacGlass and NowPlayingSheet. System chrome, distinctive backed player. Custom link edges lag system controls. |
| L11 appearance | Native | S/C 29 and LibrarySettingsScreens 169–173 include default System. Live switching N/O. |
| B1 menu bar | Foreign | B/C strong system order and task organization, with a break in complete indexing at 03:71,154 and M132,138. |
| B2 Settings | Native | R/B ⌘, timings and M9. |
| B3 shortcuts | Adapted | R/C 08,13,21 and Help. Good command families with duplicate ⌘F precedence. |
| B4 text | N/O | B M69–109 exposes editing services. Bindings and live substitutions unknown. |
| B5 keyboard and lists | Adapted | R/C 07–09,n07–08, MacRowScroll 188–261, focused table and selection routing. Full Keyboard Access N/O. |
| B6 context menus | Native | C NativeEpisodeTable 687–702 and NowPlayingQueue 254–269 target clicked IDs, with queue equivalents M212–215. Outline behavior N/O. |
| B7 windows and state | Native | B/C M31–34,128,313–367 and WindowGroup, restore model. Relaunch fidelity unknown. |
| B8 transfers | Adapted | C EpisodeTransfer and PlaylistContentView support richer transfers and command alternatives. Option-drop risk in Up Next. |
| B9 integration | Native | C ShareLink, NSSharingServicePicker, typed URL routing and App Intents. Production indexing, distribution and discovery N/O. |
| B10 Undo and help | Native | R/B/C 41–45b, M49–52 and 375–377. Named operations with scoped recovery and task help. |
| B11 footprint | N/O | Timings contain no comparable resource or scrolling trace. |

**Looks 8.4** is Strong. The standard frame, type and pane grammar carry through the short window, while the border response and Dark label keep it below exemplary. **Behaves 6.7** is high Competent. Window commands, contextual editing and the guarded Undo path go beyond defaults. Holes in the command index, overlapping Find behavior and divergent drop handling make it less dependable than BBEdit. (8.4 + 2 × 6.7) ÷ 3 = **7.3** rounded before caps. Behavioral evidence includes recordings, so the grade is broader than a screenshot-only assessment.

### App grade

Shared numbers cover both appearances where they judge alike. Major ceilings are 6.9, blocker ceilings 4.9. Minor findings influence placement within a band. The lower stability band sets the additional Consistency limit.

| Category | Score | Evidence, anchor and limit | Principle |
|---|---:|---|---|
| Typography | 8.3 | Strong. 03 titles, captions and Inspector facts separate three levels with a restrained scale. 24 has comfortable leading. Several alike caption lines compete in the rule/status area compared with Things' cleaner heading break. | hierarchy, craft, accessibility |
| Hierarchy | 7.8 | Strong. Selection directs attention from source to list to Inspector. 03's 180 pt artwork and repeated Play symbols compete with the text, most clearly at n08. The transport still distinguishes the playing Episode from the selection. | content-first, hierarchy |
| Spacing & density | 8.1 | Strong. 43 pt two-line rows, a 225 pt source list and aligned time/state columns suit scanning. 27–32 use space according to the pane. t03 loses columns and 760 pt leaves little margin for the search cue. | hierarchy, craft, conventions |
| Color & contrast | Light 6.8 · Dark 6.1 | Competent, capped at 6.9 by APPEAR-03/04. Selected text above 9:1 and status above 6:1 give a clear working surface. Light count 3.95 and especially Dark pane name 1.73 weaken navigation. Borders leave custom links exposed. | color-restraint, accessibility |
| Iconography | 8.0 | Strong. 25a skip intervals and stepper pairs are immediately recognizable. 03 uses a coherent family, though both played states carry checks and the compact row asks the listener to distinguish a small state mark. | conventions, craft, plain-language |
| Consistency & polish | **6.9** (stability **Light 7.5 · Dark 8.2**) | Competent after CTRL-07 cap. Stability itself is Strong in both. 42→44 zero movement, 45→45b steady, n06→08 repeatable and 25b within 1 pt. The visibility of scope and m12/15 prompt weaken continuity. Light also loses the intended destination at t06–10, lowering confidence in that sequence. Neither appearance establishes minimum-width delayed follow-ups. Lower stability band would allow 8.9. | craft, conventions, stability |
| Clarity | 7.4 | Strong. 18's explanation and 44's exact reversal label make a subtle domain distinction teachable. The m12 prompt, scope loss and isolated No Upcoming Entries heading require inference. | plain-language, feedback, discoverable-commands |
| Platform fit | **4.9** | Weak by MENU-02 blocker cap, from 7.3. EDIT-03 would independently cap at 6.9. Native windowing and useful menus place it at the top of the capped band, but the menu cannot follow a selected Episode back to its show. | conventions, discoverable-commands, stability |
| Interaction & feedback | **4.8** | Weak under AX-01's 4.9 cap. RESP-01 and DRAG-02 independently impose 6.9. The later query wins, with a precise recovery action and real arrow navigation. Inconsistent action state and long waits for common keyboard results cost more than a cosmetic rough edge. | keyboard-efficiency, forgiveness, feedback, user-control |
| Overall | **6.6 / 10** | High Competent. Finding and organizing Episodes works well, especially the return and delayed Undo paths. The missing menu route most limits dependable Mac operation. The AX contradiction and measured latency make regular interaction less certain than the polished stills imply. Holistic ceiling 4.8 + 2.0 = 6.8. | content-first, discoverable-commands, accessibility, character |

## Next step

**One priority — complete menu access for commands already on the surface (MENU-02).** Both blockers matter. This one directly affects the supplied primary task of moving between an Episode and its Subscription, and the absence is corroborated by the command declarations. The exact spoken consequence of the other blocker is less certain. The nearest contrast is PLAT-01, “Menus are the complete command index”, with INTER-01 on preserving the selection target. Things' persistent list target and BBEdit's menu-based command system are the relevant techniques. The closest anti-pattern is *Default-menu drift* in the narrow sense of diverging command inventories. There is no broad stock-menu problem here.

**Likely cause.** The row and Inspector buttons call a direct navigation closure (NativeEpisodeCell 197–234, NativeEpisodeTable 573–584, EpisodeInspector 339–342, MacWindow 142–146). It validates the active subscription, closes Now Playing and navigates to that specific ID. LibraryEpisodeFocus publishes podListEpisodes (MacWindow 1135–1155). Podcast › Open Subscription reads podListPodcast (LibraryCommands 128–155), supplied by Subscriptions, discovery and podcast surfaces (MacWindow 677,761, AddPodcastsWindow 134, PodcastScreens 308,736). Show Subscriptions is only the root. EpisodeEditingViews 618–654 offers details and actions without that navigation target. The Settings commands at LibrarySettingsScreens 20,55,200 similarly dispatch directly, outside the Connection and Automation lists in MenuCommandActions 7–48. This diagnosis excludes local form submission and field editing.

| Minimal candidate within this priority | Measurable result | Benefit, tradeoff and preservation |
|---|---|---|
| **First choice** — Let the existing Podcast › Open Subscription consume a single eligible Episode's subscription when there is no direct Podcast target. Reuse the row's validation and navigation. Keep the item dim for missing, stale, ambiguous or covered selection. | At 03,07,09,n07,n08 and a filtered single selection, Help search and the menu reach exactly the same subscription ID as the visible link. Zero actions on a covered Library selection under Now Playing, in a sheet or in the wrong window. No new toolbar item. | Improves Platform fit and Clarity through discoverable commands. A stale fallback would harm Interaction, so test a rapid change of selection and two windows. Preserves row links, pane swapping, grouping and vocabulary. |
| **Alternative if target precedence is ambiguous** — Give Episode one named Open Podcast in Subscriptions command backed by the same closure. Leave Podcast's own target alone. | One additional item at the first level, no additional submenu. The same destination and disabled-state matrix must pass. | More explicit ownership improves Clarity and Platform fit. Adds one row to a long menu. Keeps the visual hierarchy and player unchanged. |
| **Companion coverage for either choice** — Index Devices… in Connection and Open Shortcuts and Link podlist Command in Automation using existing availability guards. | Three actions discoverable through the menu tree when applicable. CLI linking stays disabled until enabled in Settings. Opening menus must never change settings, connect, launch a tool or enable MCP. | Improves Platform fit at a small menu-density cost. Retains the six Settings panes, consent choices and all defaults. |

Leave the row and Inspector links in place because they are efficient direct routes. Keep the current player, accent, fixed toolbar and stable status strip. No extra permanent button, palette or rearrangement is needed. Completing the menu inventory alone would leave the separate accessibility, timing and contrast limits in place. These are recommendations only.
