| Independent visual calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · Project Headings | 9.4 | 9.6 | 9.5 | 8.7 | 9.2 | 9.2 | 9.1 |
| BBEdit · Menus & Shortcuts | 8.3 | 8.7 | 9.0 | 8.1 | 8.0 | 8.4 | 8.3 |

I scored the two reference PNGs before seeing the published calibration or PodList. Things gives the task column an exceptionally clear beat, with faint notes and trial controls. BBEdit fits a whole command map beside a searchable pane list. The dim “click to set” hint and truncated submenu names take more work to read. These are single-screen visual judgments.

My means are 9.24 and 8.40. The guide’s Sol and Opus means are 8.64 and 8.64 for Things, 7.81 and 6.73 for BBEdit. I was more generous, especially about small marks in a crowded pane. I keep the ordering, use the guide’s measured contrast and control rules below, and apply no mechanical offset.

## Frame

- **Task** · Find an Episode by Subscription, saved View or Search, inspect it, arrange Entries, play and recover from an edit without losing the current search.
- **Target and era** · Current native Mac, macOS 27.2 (26B123), Xcode 27.2 SwiftPM Debug with the UI tour flag. I use the current-build reading from the brief and visible system chrome. Exact linked SDK metadata wasn’t separately captured.
- **Posture** · A personal library that occupies a window while sorting and recedes while listening. The queue and the selection can refer to different Episodes.
- **Audience** · A returning listener who learns a few keys and still relies on names, position and menus to discover less frequent actions.
- **Nearest exemplar** · Things for scanning and acting on a selected object. Two lines and about 43 pt per Episode earn their space next to Things’ shorter task rows. BBEdit is the closer benchmark for command coverage. Apple Podcasts 23 and 30 show the same floating playback idiom over scrolled content. Its larger artwork and hero treatment would displace useful rows here. Settings 34 provides a Dark accent comparison.
- **Character** · Leading source list with counts, trailing Inspector that can take its place, grouped Playlist modes, quiet action status with scoped Undo, and the persistent glass player with its own queue.
- **Owner decisions** · Retain those five elements, fixed native toolbar, explicit selection reopening and remembered dismissal, later navigation and filters over late Undo, brand under Multicolor including Dark Settings, System/Light/Dark and domain terms. Also retain two-click Unsubscribe, in-place delete with Restore and Close, selected-row Rewind to Here, no bulk played action in Subscription Settings, release-only Spotlight and donations, and opt-in MCP. A retained decision can still incur a score cap.

**Independence and evidence.** No advance PodList exposure beyond the assignment and brief. I used UI_Guidelines at 0c0e8dd and only the frozen round 27 evidence for the app. I examined **178 real PNGs and 178 paired XCUI trees** (80 regular and nine Show Borders per appearance), using contact sheets and individual originals for detail. I checked role, identifier, name/title, value, state and geometry across the paired records (23,336 element rows), with raw-tree checks and the separate menus.txt. Numbers below denote paired files by prefix in light/ and dark/ unless qualified. Line numbers for elements are the one-based tree lines in measurements.csv. Swift references are in frozen apps/apple/Sources/PodListUI unless qualified. No live run, prior reviews or issue records.

## Flows

The supplied drivers/PodListUITour.swift, screens.csv, anchors.csv, measurements.csv and xcuitest-results.txt document these runs. The guest used separate fresh app identities and local stores, a synthetic demo server and the shared Library engine. The app chose Light or Dark, text at 100%. The window sizes were **1180 × 760**, **960 × 1080** (tiled t) and **760 × 552** (minimum m), all in points. PNGs are 2×. I compare like windows and user actions, excluding deliberate pane changes and window moves from drift.

- **Browse and inspect, 01–09.** Three Subscriptions lead to six Episodes in New this week. Click the rice Episode, hide the Inspector, leave and return. 06 retains a quiet selection with the pane hidden. Clicking that row again opens it at 07. ⌥⌘I hides it, then Down opens the next Episode at 09. The second title differs between fixture runs. The Inspector follows the selected row in each.
- **Find, 10–15.** List search for “rice” narrows to one. “ricezzz” exposes No Matching Episodes with Edit View and Clear Search. Escape clears. ⌘F and field interaction take the query to Library scope, then Starred and All Views. The scope word survives typing. The driver also clicks the field, so shortcut-only text focus is unproved.
- **Arrange, 16–22.** Default → select Entry → History with No History → Listening Timeline → Commute → ⇧⌘N → empty Name with disabled Create Playlist → Weekend with enabled action → Cancel. In 16/17/18/19 playlist.section stays at (824.5,197) and toolbar.play at (1095,190) even when search drops out (lines 144/176/87/120 and 148/180/91/124). MacWindow.swift 424–450 reserves the slot. Timeline disables the Inspector.
- **Listen, 23–26b, 46–46b.** Expand Market Hours, open Now Playing, see No Chapters with directions to Details and Up Next alongside it. The two 25a frames show hover targets. The driver checks containment and 20 pt minima, conditionally steps speed by 0.25× and timer by five minutes and returns to 1× and Off. 25b shows Switch Playlist with Default checked and selected. Details follows. Episode → Open Podcast in Subscriptions resolves the playing item at 26b and the selected item at 46b.
- **Settings, 27–32.** ⌘, opens a separate 640 pt window. Playback, Playlists and Podcasts, Appearance, Help, Server and Automation use heights 664, 480, 379, 262, 344 and 573 pt respectively. In borders-light/ and borders-dark/ 02, 03, 13 and 27–30 including 28a/b, the sidebar creation controls, row Add/Play, Inspector tools, transports, sheet and switches gain clearer boundaries without obvious displacement. Selected pane ink remains weak in Dark. Show Borders does not establish Increase Contrast.
- **Delayed Undo, 40–45b.** Delete “When a currency disappears” in Commute, select Inflation, invoke Undo and type “Inflation” while completion is held. The driver releases it by notification (1522–1585). 42 → 44 restores the third Entry, leaves Inflation selected and the query intact, and offers Show Restored Entries and Redo. Explicit reveal through Edit clears the filter and selects the restored Episode. 45b repeats 45. This is a good reason to leave scoped recovery alone.
- **Repeat at t and m.** 01–08 repeat navigation, dismissal, return, reselection and Down. t02 already has details. t03 accommodates three panes. m02 → m03 trades the sidebar for the Inspector. At both widths 06 respects dismissal and 07–08 reopen/update. 09–10 filter and clear, retaining field focus where sampled. m shows Select an Episode while t keeps the pane closed. 11–12 return to the remembered Timeline with Rewind to Here on selection. 13–15 open and cancel the sheet. Name is empty at t13 and already contains Weekend at m13 in both runs, consistent with PlaylistSettingsViews.swift 13–41 preserving the draft. 16–17 show Details already selected.
- **Exception.** Light m02b logged a five-second predicate timeout (driver 317, 2540–46). The diagnostic reports Optional(rice). The PNG shows “List rice” and one result. Tree line 115 is a focused search field named Search this list with value rice in a 45.5 × 18 pt editing area at (629.5,47). Escape clears at m02c. Dark passed. The failed wait remains unexplained. There is no evidence here of dropped characters.

### Stability and access

In **both 42 → 44 pairs**, library.search line 149 → 150 stays at (1323.5,207), 131.5 × 18 pt. Play from Here 73 → 74 stays at (899,316.5), toolbar.play 143 → 144 at (1095,190), sidebar control 137 → 138 at (599,190), playlist.section 139 → 140 at (824.5,197) and Commute 157 → 158 at (643,190). Status line 63 moves one point left at y246, within tolerance. 41 → 42 adds the scope while typing and shifts the editing origin 15 pt and the remaining row up 43 pt as filtering removes a row. Both changes precede the release. 42 has focus, the driver asserts it immediately before 44, and 44 itself lacks a separate focus attachment. 45 → 45b keeps the restored title at (1288,458), line 119, and focus is recorded. No measured unprompted core displacement beyond 2 pt. There is only one controlled late completion, no delayed cross-destination or narrow Undo trial, no continuous scroll trace and no intermediate-frame guarantee.

**Minimum-size defect.** In m16 and m17 the upper part of the Details title is cut away with ample space below. In m17 lines 22 and 24 the visible scroll region begins at y227 and is 343 pt high. The 23 pt title begins at 216.25 in Light and about 216.47 in Dark. That loses **10.75 and 10.53 pt** at the top. t17 aligns 227/227 and 26 aligns 387/387. The transport itself shortens the title. This is a settled viewport defect, counted once under window adaptation. NowPlayingDetails.swift 178–200 constrains intrinsic hosted content to the clip view. An old scroll origin or a short document positioned above the clip is plausible. The snapshots cannot distinguish them.

XCUI shows selected Episode rows (03 line 68), distinct Add and Play buttons, a named Inspector toggle, Playback State with “In progress”, selected Default in 25b, pane titles, popup values, and a secure pairing field. The unnamed enabled buttons in the element data are system window controls. Subscriptions and Views outlines rely on identifiers and adjacent headings. The Settings toolbar’s selection flags do not reliably convey its visible highlight. The position slider exposes 754 where the player reads 12:34, despite elapsed text in PlayerViews.swift 500–526. Actual VoiceOver phrasing remains unknown. In 03 Add is 30 × 25 pt, Play 29.5 × 26, Inspector 28 × 28 and the main transport 46 × 46. m02b Clear is 20 × 24 and 25a step buttons 32 × 20. An 18 pt field editor or 12 pt slider track alone cannot establish the full clickable area.

### Responsiveness

Nearest-rank p75 in **milliseconds**, **5/5 samples per cell**, 1180 pt only. Source is timings.csv rows 2–15 and both timings.txt files. Clean Tart VirtualMac2,1, four virtual CPUs, 8 GiB, heavy variable host load. No controlled throttling or comparable shipping baseline is documented.

| Input → measured endpoint | Light | Dark |
|---|---:|---:|
| Sidebar → New this week list | 860.7 | 1072.7 |
| Episode → opening Inspector | 435.0 | 386.5 |
| Episode → already open Inspector | 227.0 | 293.2 |
| ⇧⌘N → sheet | 828.3 | 586.1 |
| ⇧⌘N → editable Name owns focus | 199.2 | 128.5 |
| ⌘, → Settings | 462.8 | 293.1 |
| Final e → filtered list | 492.7 | 284.3 |

TourResponseTiming.swift 130–170, 188–212, 258 uses a display-link target following the instrumented view’s appearance. Focus is a separate event. There is no per-glyph latency, earlier pressed-state trace, time to busy or final settle. All measured discrete result frames exceed 200 ms, including the keyboard-opened surfaces. I count the latter as the best recorded visible response to those shortcuts. Earlier selection feedback on clicks could change that reading. Dark list p75 passes a second and one Light Settings sample reaches 10,972.7 ms. Indicator coverage at those times is unknown. No inference of a production hang or comparative speed.

For Inspector opening, independent Light/Dark p75 phases are 197.5/156.5 ms to handling, 26.6/20.0 to shell and 258.7/237.4 to display target. With the pane present they are 145.6/162.1, 23.8/34.8 and 63.4/93.7. Percentiles cannot be added. EpisodeInspector.swift 300–337 reserves artwork and defers detail work. MacWindow.swift 281–307, StoredEpisodeList.swift 92–148 and StoreEpisodeRows.swift 306–344, 397–437 key requests and check generations. Later descriptions could still change occupied height. No measured shift is attributed to that risk.

## Cross-screen inventory

“—” means none shown. Unless marked otherwise, text and symbols are neutral in both appearances, hints secondary, links and default actions accented, and current selection uses system emphasis. Code-only states are identified separately.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions 01 | — | — | — | — | — | — | Leading sidebar Add Podcasts… | Table heading Download Rule |
| View, Starred and Library Search 02–15 | Result count in header | — | — | — | Center No Matching Episodes, icon + explanation | — | Row Play/Add, top scope field | Center Edit View and Clear Search |
| All Views 15 | — | — | — | — | — | — | Leading New View… | Row summaries |
| Inspector 03, m09 | — | — | — | — | Center Select an Episode | — | Top detail controls beside selection | Notes below title |
| Entries 16–17, 40–45b | Above rows, “Undone” + edit name | — | — | Same strip, Undo/Redo | — | — | Row Play from Here | Adjacent Show Restored Entries |
| History and Timeline 18–19, t12 | — | — | — | — | Center No History | — | Play This Playlist or selected Rewind to Here | Center explanation |
| New Playlist 21–22, t/m13–15 | — | — | Name field in sheet | — | — | — | Lower trailing Create Playlist, dim until valid | Name beside input |
| Podcast 23–24, 26b, 46b | — | — | — | — | — | — | Row Play/Add | Expandable description above rows |
| Player and Now Playing 25–26, t/m16–17 | Time and speed in bar | — | — | — | Left No Chapters | — | Persistent transport, queue Switch Playlist | Choose Details, Open Active Playlist |
| Switch Playlist 25b | Check by current choice | — | Playlist choice in list | — | — | — | Select a row, Done | Active choice marked |
| Playback, Playlists and Podcasts, Appearance 27–29 | Current values in rows | — | — | — | — | — | Inline switches and choices | Secondary text under options |
| Help 30 | — | — | — | — | — | — | Read in pane | Task headings and shortcuts |
| Server and Automation 31–32 | Connection and service status in pane | — | — | — | — | — | Devices… and Open Shortcuts in related groups | Inline connection and command instructions |

**Mismatches.** 02 and 23 describe the same row operation to accessibility clients as “Play Now: [Episode]” and “Play [Episode] now”. Help also calls the Saved Views menu “Views”. No repeated success, error or question changes region or status color in the observed pairs. There is only one delayed success and no captured runtime error comparison. The centered no-results state and the left-pane no-chapters message occupy the same role inside different containers. Reveal after Undo deliberately requires a choice when it would replace a newer query.


## Checklist

The table gives severity on every failure. N/O indicates a missing observation or an unverified part of the rule. N/A gives the absent feature or parent in the evidence column. Code establishes wiring where visible behavior alone cannot. Native controls do not by themselves establish successful assistive input.

| ID | Verdict | Evidence and limits |
|---|---|---|
| FLOW-01 | pass | 42 → 44, six core targets stationary in each run. 16 → 19 holds the mode group. No unprompted move over 2 pt in matched steps. |
| FLOW-02 | N/O | 42 and pre-44 focus checks agree. Continuous scroll position and focus through all completions are missing. |
| FLOW-03 | pass | The held completion at 42 → 44 leaves Inflation intact twice. StoreEpisodeRows guards its request generation. |
| FLOW-04 | N/O | Undo and reveal fit at 41–45. No corresponding delayed follow-up at m or t. |
| FLOW-05 | pass | 25/26 and t/m16–17 align the two section tops and shared panel edges. Inner document clipping is separate. |
| FLOW-06 | pass | 11, 18, 25 and m09 give the empty container content. The status strip survives 42 → 44. |
| FLOW-07 | pass | Row actions stay with the title, 02/23. Sheet actions stay lower trailing, 21/t13/m13. |
| KEY-01 | N/O | Down, Escape, ⌥⌘I and ⇧⌘N exercised. No Full Keyboard Access traversal. |
| KEY-04 | N/O | 21 has an obvious Name ring, m02b has focus. Reverse Tab order untested. |
| KEY-06 | N/O | No alternate keyboard layout run for custom shortcuts. |
| KEY-07 | N/O | No Page, Home, End or shifted Space scroll probe. |
| KEY-08 | pass | ConnectionViews 132–155 enumerates commands and explains Space, Return and text exceptions. PodListMac/PodListMac 153–157 exposes Help. |
| DLG-01 | pass | MacWindow 70 reserves an alert for a failed link. SharedLibraryRecoveryViews 49–56 warns before opening without changes. Ordinary removal at 41 uses Undo. |
| DLG-02 | pass | Recovery names the specific loss in the question and supplies recovery.warning for detail. |
| DLG-03 | pass | Open Without Them and Cancel in that alert, Delete Permanently in PlaylistSettingsViews 312. |
| DLG-04 | pass | PodListSheet 214–217 uses cancelAction and trailing defaultAction, 21–22. Recovery explicitly assigns Cancel. |
| DLG-05 | pass | Recovery’s risky action has destructive role and no default shortcut. PlaylistSettingsViews 297–312 confirms permanent loss separately. |
| DLG-07 | pass | 21–22 pair Cancel with Create Playlist. 25b uses a choice and Done. No overlapping Back/Cancel/Done. |
| DLG-09 | N/O | The chooser is captured, automatic dismissal with pending work and popover chaining are untested. |
| CTRL-02 | N/A | No hierarchical checkbox family in the Mac settings or task forms reviewed. |
| CTRL-03 | pass | 21–22 keep Name beside input, 31 retains Pairing code or link with a secure editor. List and Library persist as search scope. ViewEditorScreen 141 marks the optional limit. |
| CTRL-04 | N/O | 21–22 and PlaylistSettingsViews 37 validate Name. No invalid number or locale sequence. |
| CTRL-05 | N/O | 25a shows hover. Custom pressed feedback has no sampled frame. |
| CTRL-06 | pass | Speed and timer group related changes, with direct buttons on hover at 25a. Playback and Add remain visible outside menus at 02. |
| CTRL-07 | pass | 10, 13 and m02b preserve List or Library. No search history is surfaced. |
| CTRL-08 | N/O | LibraryEditingModel 95–104 has import progress and cancellation. No long import, stop or recovery run. |
| LIST-01 | pass | 02 and 16 use flat tables with separate fields. MacWindow 891–926 uses first-level sidebar sections. |
| LIST-02 | pass | Episode, Published, Length and State in 02/24, Entry and Position in 16. Short noun headings. |
| LIST-03 | fail · major | New this week displays a Published ordering at 02. ViewEditorScreen 135–139 offers both orders for Published and Length. NativeEpisodeTable 855–871 permits resizing but installs no header sorting or reversal. I count user-selectable saved View order here, excluding manual Playlists. |
| LIST-04 | pass | 02/t03/m03 align time and state, retain identification in title plus podcast, and keep a readable two-line rhythm without striping. |
| LIST-05 | N/O | MacWindow 901–908 and WindowRestoration preserve collapsed sections. No Option-disclosure or relaunch observation. |
| LIST-06 | pass | 03 and 06 distinguish active and retained selection. 25b marks Default visually and in XCUI. |
| LIST-07 | pass | 03–09 and t/m07–08 show click and arrow selection. NativeEpisodeTable 327–330, 381, 894–906 and MacRowScroll handle key dispatch and type matching. ConnectionViews 133 documents Return and double-click. |
| DATA-01 | pass | PlaylistEditingModel 714 onward stores scoped drafts. LibraryEditingModel 148 persists field edits. t14 → m13 shows Weekend survived dismissal. Edits go through the local database. |
| DATA-04 | pass | PlaylistEditingModel 95, 164–170, 317–404 keeps named history. EpisodeEditingViews 608–620 and MacTextUndo route ⌘Z/⇧⌘Z to the right owner. 41–44 exercises reversal. |
| DATA-05 | pass | 44 confirms restoration immediately. Show Restored Entries at 45 makes the excluded item visible and selected without clearing a newer search unasked. |
| DATA-06 | N/O | WindowRestoration stores panes, origin, selection, query and scroll anchor. MacWindow 797–816 and MacRowScroll 132 support return. No quit/relaunch verification. |
| DRAG-01 | pass | MacWindow 918–926 accepts Playlist drops. NowPlayingQueue 261–282 offers reorder by drop or Move Up/Down. |
| DRAG-03 | pass | NowPlayingQueue 310–317 routes reordering through the editor. PlaylistEditingModel 547 onward uses named reversible moves. Library drops stage input for review. |
| DRAG-05 | N/O | No threshold, source image, destination highlighting or reset frames. |
| DRAG-06 | N/O | No edge dwell, slow drop or selection-after-drop observation. |
| PTR-03 | N/O | No cursor or system gesture trace. |
| PTR-04 | N/O | NativeEpisodeCell 224, 497 and PlayerViews 104, 138 supply specific help. Full truncated field hover is absent. |
| APPEAR-03 | N/O | MacGlass 14–39 has an opaque fallback. Neither accessibility preference alone or together was captured. |
| APPEAR-04 | fail · major | Repeated selected Settings label below the Dark platform floor in 27–32 and Show Borders. Pixel measurements below. |
| APPEAR-05 | N/O | NowPlayingSheet 344 and MacWindow 1420 read Reduce Motion. No full transition sample with it enabled. |
| APPEAR-09 | pass | 02, 03, 16 and 25 pair familiar playback, sidebar and pane symbols with text of compatible weight. |
| APPEAR-10 | pass | Header groups and the inset player separate from rows in 02/24. Borders 03 and 13 strengthen edges while preserving groups. |
| APPEAR-11 | N/O | Settled pairs omit transient loads and reveal frames. |
| TYPE-02 | pass | 02, 24 and 27 use regular system copy, heavier headings and aligned digits. NativeEpisodeCell 74, 518. |
| TYPE-03 | pass | 03 and 24 keep compact captions readable. NativeEpisodeCell 300–310, 368 uses a separate caption role. No custom display face in body text. |
| TYPE-05 | N/O | 24 has readable leading. Enlargement and dynamic reflow with long notes were not recorded. |
| TYPE-06 | pass | 24 first three full description lines run about 77, 73 and 74 characters, roughly 19 pt pitch for 13 pt body, with no indent crowding. |
| TYPE-07 | pass | 02 and 24 restrict capitals to short artwork initials and 32 to abbreviations. No all-caps prose or combined emphatic styling. |
| TYPE-08 | pass | Menus use … and 25a uses ×. ConnectionViews 125–155 uses curly apostrophes and typographic arrows. |
| COPY-01 | fail · minor | ConnectionViews 154 directs listeners to Rename under Views. menus.txt 150 calls the menu Saved Views. |
| COPY-02 | N/O | 31 is connected. LibrarySettingsScreens 205–214 has inline error slots, but no captured failure shows actual recovery wording. |
| COPY-03 | pass | 11 offers Clear Search, 18 Play This Playlist, 25 points to Details and names Open Active Playlist. |
| COPY-04 | fail · minor | PlayerViews 165, 319 appends unrestricted titles to help. A 60-character title plus the open action exceeds the 75-character ceiling. Several tooltips use title case. |
| COPY-05 | N/A | No generated copy or response surface in the listener workflow. |
| AX-01 | pass | Paired roles, names, values and states above include selected rows, named custom playback actions and secure input. Numeric position is usable as seconds. Speech and pane announcements remain unverified. |
| AX-02 | pass | 16 marks Current Entry with icon and text, 25b uses a check, 44 names the edit and result. |
| AX-04 | N/O | Menus duplicate row gestures. No Voice Control, Switch Control or equivalent exercise. |
| AX-05 | pass | 25 shows play/pause, progress, remaining time and state. No app alert depends on sound alone. Publisher audio is the content. |
| START-01 | N/O | 01 is already populated. No launch-to-usable or unrelated-work trace. |
| START-02 | pass | LibraryEditingModel 105–122 persists dismissal. LibrarySettingsScreens 531 clears the offer. Help and 30 reopen Getting Started. |
| START-03 | pass | 11 and 25 give next actions in place. 30 links task help and the separate closable Help window. |
| START-04 | N/O | The demo starts connected. No first-use OS permission sequence. |
| START-05 | N/O | No purpose-string prompt captured to establish copy in use. |
| START-06 | pass | LibrarySettingsScreens 215 onward offers standalone use. Server pairing at 31 is separate and uses secure input. |
| START-07 | N/A | No account creation in this Mac client. Pairing attaches a device. |
| EDIT-02 | N/O | menus.txt 47–60 includes the standard set. Delete works in Commute. No full field versus list clipboard exercise. |
| EDIT-05 | pass | EpisodePasteboardProviders 10–53 offers meaningful text plus the available web URL per Episode. Copy Link and Copy PodList Link in EpisodeEditingViews 140–148. |
| WIN-03 | fail · major | Both m16–17 pairs clip about half of the Details title at 760 × 552. See lines 22/24 and comparison with t17 and 26. |
| TOOL-06 | pass | View offers sidebar and Inspector restoration in menus.txt 111–129. The fixed toolbar offers no customization mode to lose. |
| SIDE-03 | pass | Visible pane controls, View commands, ⌥⌘I and LibraryCommands 121 sidebar shortcut. 04–09 and m03–08 exercise restoration. |
| SIDE-04 | pass | 02–06 keep View and Episode context through the change of focus. m03–04 restores the leading selection when the pane returns. |
| SET-01 | pass | 27–32 group app choices. Playlist and Subscription controls are scoped to objects in 16 and 23. |
| RESP-01 | fail · major | Five samples each. Keyboard sheet and Settings p75 result frames exceed 200 ms in both runs. Earlier acknowledgment is unmeasured, as detailed above. |
| RESP-02 | N/O | Final e to result measures filtering. No individual echo, gesture or resize hitch timing. |
| FOOT-02 | N/O | Six Episodes do not establish long-list performance. No refresh-rate or hitch trace. |
| MENU-01 | pass | menus.txt 5–379 preserves App, File, Edit, View, domain menus, Window, Help in that order. |
| MENU-02 | fail · blocker | Devices… in 31 and Open Shortcuts in 32 have no corresponding command. Conditional linking and recovery also bypass the index. See scope audit below. |
| MENU-03 | N/O | Disabled actions remain present at 05–27 and 165–217. MenuCommandActions 153–174 validates them. Opening an all-disabled menu and active checkmarks are untested. |
| MENU-04 | pass | File 29–46 distinguishes New Playlist… from New Window. Episode distinguishes Add to a Playlist… from immediate Play Now. |
| MENU-05 | pass | Episode → Play Next In → playlist and Controls → Playback Speed → choices stop after one submenu. Section labels organize the latter. |
| MENU-06 | N/A | No app-defined modifier alternate in the command sets. System window variants are system-owned. |
| APP-01 | N/O | About PodList at line 7. No opened panel showing version or copyright. |
| APP-02 | pass | Settings… in PodList, ⌘, timing and separate system Settings window 27–32. PodListMac 163. |
| APP-03 | N/O | No Services entry surfaced for Commute. No selected text or image menu exercise. Providing Add to PodList does not verify consumption. |
| APP-04 | pass | menus.txt 5–28 has Hide PodList, Hide Others, Show All and Quit PodList in system order with standard AppKit actions. No replacement in PodListMac 144–159. |
| FILE-01 | N/A | No user file documents. File has object creation and OPML exchange, not an open-document workflow. |
| FILE-02 | N/A | No document history or Open Recent parent. |
| FILE-03 | N/O | Close and Close All appear at 29–46. Active tab and multiple-view closing untested. |
| FILE-04 | pass | LibrarySettingsScreens 624–635 exports a generated OPML copy via NSSavePanel without replacing or closing the Library. No document duplication. |
| FILE-05 | N/A | No printing or page setup feature. |
| EDIT-01 | pass | Undo and Redo head Edit at 47–51. EpisodeEditingViews 608–620 and MacTextUndo derive titles from history and focused text. |
| EDIT-03 | pass | Standard Find submenu at 61–68, distinct Search Library at 60, ⌘F exercised at 13 for objects. |
| EDIT-04 | pass | PodListMac 147 installs TextEditingCommands. Spelling, substitutions, transformations and speech are in Edit 69–110. |
| FMT-01 | N/A | No formatted-text editing surface. |
| FMT-02 | N/A | No formatting commands because text editing is plain. |
| VIEW-01 | pass | menus.txt 111–129 contains sidebar, Inspector, sizing and Enter Full Screen. |
| VIEW-02 | pass | Hide Sidebar and Show Inspector match the Commute state. LibraryCommands 114–122 uses the current toggle title. Window 314–369 manages windows. |
| WMENU-01 | pass | Window 316, 318, 364 has separate Minimize, Zoom and Bring All to Front. |
| WMENU-02 | N/O | performZoom is present. No toggle-and-restore sequence. |
| WMENU-03 | N/O | Only Commute appears in the captured window list. No multiwindow ordering evidence. |
| HELP-01 | pass | Help last, 370–379, PodList Help opens the task and shortcut guide in ConnectionViews 125–156 through PodListMac 153–168. |
| HELP-02 | N/O | Search in Help is exposed. No command search hit or Help Book navigation trial. |
| KEY-02 | pass | Standard editing, settings, new-object, import and cancel actions use Mac equivalents. LibraryCommands 136–145, MacTextUndo and PodListSheet 214–217. |
| KEY-03 | pass | ⌘N and ⇧⌘N distinguish View and Playlist. Related queue variants and Inspector keys are listed in ConnectionViews 132–155. |
| KEY-05 | N/O | Help uses familiar modifier order. XCUI omits equivalent glyphs. No localized or mirrored rendering test. |
| TEXT-01 | N/O | Native field editor use is supported by MacTextUndo. Custom bindings, kill/yank and word movement were not exercised. |
| TEXT-02 | N/O | Edit includes controls for spelling and substitutions. Actual replacements and underlines unrecorded. |
| WIN-01 | pass | 01/t01/m01 show standard enabled primary window controls. PodListMac 107 uses WindowGroup and Window 316–319 uses system selectors. |
| WIN-02 | N/O | 21 dims the covered parent. No complete app-inactive versus main-but-not-key comparison. |
| WIN-04 | pass | 01 Subscriptions, 02 New this week and 20 Commute identify view and count. Settings title tracks its pane. |
| WIN-05 | N/O | Controls 247–313 includes seek, speed, timer, chapters, Now Playing and retry. MacWindow 1292 repeats Playback stopped. Insets support clearance, but no end-scroll proof across panes. |
| WIN-06 | N/O | System full screen offered at 129. Entry, exit and restored content unobserved. |
| WIN-07 | pass | File 31–34 includes Open in New Window. Add Podcasts and Listening Stats have distinct tasks in PodListMac 160–166. |
| WIN-08 | pass | New Window and the typed Library WindowGroup at PodListMac 107 allow independent views. |
| WIN-09 | N/O | No title-bar drag or system double-click test. |
| WIN-10 | N/O | t and m are settled. No live resize or edge pointer data. |
| TOOL-01 | pass | 02/16 show navigation leading, grouped mode and transport actions, search and Inspector trailing. MacWindow 408–450. |
| TOOL-02 | N/O | m11 keeps essentials and moves sections below the bar via MacWindow 356–363. No induced system overflow trial. |
| TOOL-03 | pass | 16 groups Playlist modes with related controls, separates text from icons and leaves search and Inspector distinct. No cluster of competing primary buttons. |
| TOOL-04 | pass | 23 uses symbolic Back. 02 and 16 keep common actions neutral with no competing tinted toolbar buttons. |
| TOOL-05 | pass | MacWindow 408–450 uses ToolbarItems. Switches and settings choices stay in the body at 27–32. |
| SIDE-01 | pass | 01 and m01 open with a leading source list. |
| SIDE-02 | pass | 01 shows sections and destinations only. Episodes open in the adjacent table. |
| SIDE-05 | N/O | 03/t03 show thin boundaries. Extreme divider stops not exercised. |
| SIDE-06 | N/O | MacWindow 891–953 uses native sections and labels. No alternate system sidebar size. |
| SET-02 | pass | LibrarySettingsScreens 167–181 defaults to System. MacAppearanceController maps overrides to Aqua/Dark Aqua and leaves system mode automatic. |
| SET-03 | pass | 27–32 retain native selected toolbar, match pane heights and dim minimize and zoom, e.g. 27 lines 42 and 45. ConnectionViews 82–99. |
| SET-04 | pass | Titles follow all six selections. ConnectionViews 77 persists PodList.settingsPane through AppStorage. |
| SET-05 | pass | Appearance is bound directly, Playback and Playlist use setters in LibrarySettingsScreens 167–181, 318–345, 388–418. No commit footer. |
| SET-06 | N/O | 27 Zoom is disabled. No relaunch showing Settings stays closed. |
| DLG-06 | N/O | 21–22 show one attached 420 × 189 pt sheet. No interaction with a second Library window. |
| DLG-08 | N/O | PodListMac 160 uses UtilityWindow for Add Podcasts. Inactivity, activation and drag unobserved. |
| CTRL-01 | pass | 16 has three exclusive text segments, 27–29 use current-value popups, 32 independent switches, 27–32 native pane tabs. |
| DATA-02 | N/A | No manual-save documents with unsaved close decisions. |
| DATA-03 | N/A | No autosaved document versions or Revert To parent. |
| DATA-07 | N/O | LibrarySettingsScreens 615–635 uses native OPML panels. No extension visibility or file dialog exercise. |
| DATA-08 | N/A | No registered editable document type. Multiple Library views are covered under Windows. |
| DRAG-02 | pass | NowPlayingQueue 55–60, 310–317 moves only within its source Playlist. NativeEpisodeTable 864–866 offers copy out. Cross-list additions retain the source. |
| DRAG-04 | N/O | EpisodePasteboardProviders 56 onward supports a multi-Episode payload, URL and text. No receiving-end fidelity negotiation observed. |
| DRAG-07 | N/O | No single-motion or inactive-window drag sequence. |
| PTR-01 | fail · major | EpisodeEditingViews 144–148 always adds Copy PodList Link, disabled for multiple rows. NowPlayingQueue 269–278 keeps impossible boundary moves dimmed. These are contextual commands outside the clipboard-edit exception. |
| PTR-02 | N/O | Native EpisodeTableContextMenu 15–38 uses separators and empty key equivalents. No populated long-menu rendering to check grouping across states. |
| PTR-05 | N/O | NativeEpisodeTable 687–702 picks the clicked row without changing selection. Its positioned popup at 878–893 leaves the contextual outline unverified. |
| APPEAR-01 | N/O | 01–32 are coherent in separate appearances. MacAppearanceController follows defaults, but no running automatic switch was observed. |
| APPEAR-02 | pass | MacAppearance 137–183 and NativeEpisodeCell 789 distinguish Multicolor from user accent. System tint remains the fallback. No alternate accent screenshot. |
| APPEAR-06 | pass | 02 and 25 keep float material on chrome. Ordinary text, notes and table rows have reading surfaces. |
| APPEAR-07 | pass | MacGlass 14–39 uses regular glass or opaque system background. MacWindow 1470 uses regular search glass. No clear glass over paragraphs. |
| APPEAR-08 | N/O | 01–03 show current edge-to-edge sidebar and bars. No controlled scrolled-under-bar sequence to assess scroll-edge labels. |
| TYPE-01 | pass | NativeEpisodeCell 74, 300–310, 368 and 518 use system body, captions and digit metrics. 02/24 show desktop scale. |
| TYPE-04 | N/O | Sampled controls meet the sizes detailed above. Full hit areas for compact editor, slider and all icon targets unverified. |
| AX-03 | pass | MacTextSize 6–29 offers 100–200% by tens. StoredEpisodeList 115–123 switches to a reading layout above 100%. Retention is supported in code, with no 200% visual trial. |
| SYS-01 | pass | PodListMac/AppIntents defines Episode and Playlist queries, PlayIntent and PauseIntent. PodListMac 215–220 gates donations and shortcut refresh. |
| SYS-02 | pass | PodListMac 189–199, 213 registers a provider and validates selected URL/text before staging Add to PodList. |
| SYS-03 | pass | EpisodeEditingViews 146–148 emits stable PodListLink URLs. PodListMac 126 handles incoming links, with an explicit failure alert in MacWindow 70. |
| SYS-04 | pass | 24 exposes Share Podcast, the Inspector offers sharing, and EpisodeTableContextMenu 33–37 uses the system picker with a usable URL. |
| SYS-05 | pass | Release implementation in PodListMac/SpotlightIndex uses IndexedEntity, journal and reindex delegate, gated by ActionDonations. Release search results untested in this Debug run. |
| SYS-06 | N/O | URL intake, OPML and Finder recovery exist. No cross-app round trip observed. |
| SYS-07 | N/O | Playback can outlive the window. No Dock or minimized-window evidence. |
| EXTRA-01 | N/A | No menu bar extra in the Mac scene list. |
| EXTRA-02 | N/A | No extra to open a menu or popover. |
| EXTRA-03 | N/A | No extra to hide or enable. |
| EXTRA-04 | N/A | This is a Library app with background playback, without a dual-mode quick utility. |
| FOOT-01 | N/O | No task-comparable bundle size, launch or idle CPU/memory baseline. |

**Coverage 60.8%** · 85 pass, 8 fail, 60 N/O, 16 N/A. That is 93 verified of 153 applicable, 169 unique checks. One blocker concerns the menu index. Five majors concern View sorting, selected pane contrast, minimum-size clipping, response and contextual relevance. Two minors concern terminology and help length. No dependent failure is charged again for missing menu entries.

### Command scope and severity

I count independently invokable operations, including launching a utility, acting on a file, or opening device management. I exclude individual preference values, selection, sheet-local submission and dismissal. A narrower interpretation limited to Library commands would materially change the cap.

- **Observed.** Server 31 offers Devices… and Automation 32 offers Open Shortcuts. The PodList menu in menus.txt 5–27 includes a Connection group for checking, standalone use, disconnecting and bringing over a Library. Automation lists Copy Configuration and Retry MCP Server. The remaining menus through 379 provide neither missing action.
- **Implementation.** This snapshot has Commute in front, so absence there alone would be inconclusive. PodListMac/PodListMac.swift 144–159 installs the command sets. MenuCommandActions.swift 7–44, 153–174, 218–246 and LibrarySettingsScreens.swift 263–270 establish what the focused Settings scene can publish. Devices opens a management URL directly at 200–204 and Open Shortcuts launches a separate app at 20. The same gap exists for Link podlist Command at 53, which creates a filesystem link (AutomationSettings 91–112), and Show Kept Files in Finder (SharedLibraryRecoveryViews 63–70). Those last two are conditional code paths, unseen here. Even if opening a URL were considered just following a link, creating a command link is an app operation.
- **Limits.** The principal listening commands are well represented. Episode 165–217 covers queue placement, chapters, downloads, links and movement. Controls 247–313 covers playback including speed and timer increments. The owner’s fixed toolbar does not cause this failure. The guide assigns blocker severity to an incomplete command index even when the missing commands are peripheral.

### Contrast measurements

I converted original pixels through the embedded display profile to sRGB and compared solid repeated foreground pixels with the modal local backing inside the selected label, using relative luminance. For example, Playback in 27 uses x202–297 and Help in 30 x993–1079 at y123–155 in **image pixels**. The label strip avoids the icon. Results use displayed color, including the surface behind the text.

| Selected pane | Dark frame · background under #435fdd | Ratio | Borders Dark frame · background | Ratio |
|---|---|---:|---|---:|
| Playback | 27 · #484747 | 1.728 | 27 · #484747 | 1.728 |
| Playlists and Podcasts | 28 · #484746 | 1.730 | 28 · #484646 | 1.750 |
| Appearance | 29 · #494846 | 1.705 | 28a · #494846 | 1.705 |
| Help | 30 · #4a4946 | 1.680 | 28b · #4a4946 | 1.680 |
| Server | 31 · #494846 | 1.705 | 29 · #494846 | 1.705 |
| Automation | 32 · #484747 | 1.728 | 30 · #474646 | 1.756 |

The minimum is **1.68:1** in both Dark runs. All twelve are below the guide’s 2.5:1 Dark floor even for system-drawn accent labels. Podcasts 34 reaches 2.70:1. The corresponding Light samples (#2146be or #2146bf on #fdfdfd) are 7.67–7.69:1, above the 3.8:1 Light floor and 4.5:1 normal text target. The selected pill and matching window title help orientation. This is still a repeated control label and the owner retains the accent.

In 02 the Up to date sample is 6.29:1 Light (#606060 on white) and 6.05:1 Dark (#a0a0a0 on #242222). In 03 the selected white rice title reaches 9.17:1 and 9.96:1 on #193cad and #1c35a6. Current Entry at 16 reaches 6.81:1 and 7.66:1. Arbitrary content beneath floating glass, high contrast and all hover backgrounds remain unbounded. These spot checks give no global pass.

## Scores

### Mac signals

Side by side with Things, BBEdit and the current Podcasts captures, the only initially unfamiliar shapes are the speed, timer and queue capsules and the expanding two-pane playback surface. They carry current state in a familiar location. The clipped document and weak selected pane ink are defects within that language. The more significant departure emerges when looking for commands. S denotes the paired images, R the recorded interaction, B the menu/element evidence and C the frozen implementation.

| Signal | Verdict | Basis |
|---|---|---|
| L1 Frame | Native | S01/t01, C WindowGroup, unified title and traffic lights |
| L2 Type | Native | S02/24, C system fonts and tabular digits |
| L3 Controls | Adapted | S16/25a/27, Mac segments and switches plus compact hover steppers |
| L4 Menus | N/O | B menu roles present, no open menu raster showing material and equivalents |
| L5 Notation | Native | C ConnectionViews 132–155 uses ⇧⌘N, ⌥⌘I and arrow glyphs |
| L6 Sidebar | Native | S02/03/06, leading list, active and quiet selection |
| L7 Symbols | Native | S03/16/27, familiar pane, transport and setting symbols |
| L8 Settings | Native | S27–32, own window with selected pane and live choices |
| L9 Density | Native | S02/21, C 43 pt two-line rows, compact regular sheet |
| L10 Material | Adapted | S24–26/borders 03, C MacGlass fallback, native bars and custom floating player |
| L11 Appearance | Native | S29 both, C System default plus local override |
| B1 Menu bar | Foreign | B5–379/C command sets, standalone Settings actions outside the index |
| B2 Settings | Native | R ⌘, opens 27 from app menu command |
| B3 Shortcuts | Native | R08/13/21, C LibraryCommands and shortcut guide |
| B4 Text | N/O | C field editor and standard commands, no bindings or Services run |
| B5 Lists | Adapted | R03–09, C MacRowScroll and native table targeting, Full Keyboard Access unverified |
| B6 Context | Adapted | C targeted IDs and shared Episode actions, inapplicable commands remain |
| B7 Windows | Native | B31–34/314–369, C WindowGroup and stored context, relaunch unverified |
| B8 Transfer | Adapted | C EpisodeTransfer, native pasteboard and queue moves, live feedback unverified |
| B9 Integration | Native | C Intents, service provider, Spotlight index, links and sharing, release gates respected |
| B10 Undo and help | Native | R41–45b, B47–51/370–379, C history and task guide |
| B11 Footprint | N/O | No launch, idle or scroll baseline |

**Looks 8.6**, upper Strong for system scale, grouped actions and a distinctive player, held below reference level by the minimum view and Dark label. **Behaves 7.7**, Strong for keyboard selection, history, windows and integration, reduced by holes in coverage of commands, saved sorting and contextual targeting. (8.6 + 2 × 7.7) ÷ 3 = **8.0** before the blocker. The 4.9 cap determines the reported Platform fit.

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.5 | Upper Strong. 02 title and source scan as a unit, digits line up and 24 has a comfortable measure. Very small secondary labels in the player and crowded minimum-width text fall short of reference ease. | hierarchy, craft |
| Hierarchy | 8.6 | Upper Strong. 03 cleanly separates what is selected from what is playing. 16 keeps the mode close to action. At m17 the full Episode identity loses its lead. | content-first, hierarchy |
| Spacing & density | 8.1 | Strong. The two-line table preserves six items with direct controls at 02. t03 handles three panes. m02b has very little query room even for a short word. | adaptability, simplicity-not-minimalism |
| Color & contrast | 6.9 | Top Competent under the major cap. Selection, secondary copy and Current Entry work well in both modes. Every selected Dark Settings label falls below the system floor. | accessibility, color-restraint |
| Iconography | 8.4 | Upper Strong. 03 and 25 use a consistent symbol vocabulary, reinforced by named actions. The small row queue mark takes more interpretation than the transport. | conventions, craft |
| Consistency & polish | 8.0 | Strong. **Stability Light 8.5, Dark 8.5**. 16–19 and 42–44 reserve space and protect input. The row action wording mismatch and limited delayed probe keep stability below Exemplary. Both set an 8.9 band ceiling. m16–17 and the small copy differences weaken finish. | stability, craft |
| Clarity | 8.1 | Strong. 11, 18, 25 and 44 tell listeners what they can do next. The wrong menu name and unbounded title help add friction for someone learning the terms. | plain-language, feedback |
| Platform fit | 4.9 | Top Weak by blocker cap. Weighted 8.0 before caps. Rich object menus, genuine Settings and multiple windows earn the ceiling. Missing commands bind more tightly than the 6.9 major limits for sorting and clipping. | discoverable-commands, conventions |
| Interaction & feedback | 6.9 | Top Competent under major caps. 06–09 and 42–45b preserve intent unusually well. Slow measured responses to keyboard actions and inapplicable contextual actions prevent Strong. | feedback, forgiveness, keyboard-efficiency |
| **Overall** | **6.9** | **Top Competent, limited by Platform fit + 2.0.** Finding, inspecting, listening and recovering an Entry all work in the recorded tasks. The incomplete menu index is the binding weakness. Minimum-size readability and time to visible results matter more often during everyday use. | character, discoverable-commands, user-control |

## Next step

**One priority — complete the existing menu index.** This is the only blocker. The nearest anti-pattern is *Default-menu drift* in its consequence, an incomplete account of available actions. The implementation has deliberate validation and extensive custom groups. The specific cause is parallel routing. Some buttons directly dispatch an operation that the menu action set cannot represent. The closest contrast is PLAT-01. BBEdit derives command discovery from one tree. Things keeps titles and availability tied to the object in focus. Both ideas fit here without importing either app’s interface.

**One candidate.** Extend the existing PodList → Connection group with Devices… and Show Kept Files in Finder, and Automation with Open Shortcuts and Link podlist Command. Reuse the corresponding action and availability rule for both entry points, including connected state, retained files and CLI enablement. Keep the titles stable and dim unavailable actions. Do not activate a service or link anything just by opening a menu.

**Acceptance.** For the four operations, go from four missing equivalents to zero. Check the menu and Help search with the Library, relevant Settings pane and recovery surface focused. Each eligible invocation should reach the same target exactly once. Ineligible states should produce zero side effects. Recheck the main listening commands, including current versus selected Episode, with no new toolbar items or changed shortcuts. This addresses discoverable-commands and should lift Platform fit and its Overall ceiling. The other major limits still apply.

**Tradeoff and restraint.** Two extra lines per existing group lengthen infrequently used menus and could hurt clarity if their scope is ambiguous. Keeping local preference choices and dialog buttons local preserves the uncluttered Library. There is good reason to keep the main window intact. The side-by-side views earn their space, the player stays available during browsing, and the measured Undo sequence protects new work. All five signature elements, the retained Dark accent and opt-in automation survive. No implementation was made.
