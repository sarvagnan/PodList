| Independent calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things 02 | 9.5 | 9.6 | 9.5 | 8.7 | 9.2 | 9.3 | 9.4 |
| BBEdit 30 | 8.5 | 8.9 | 9.3 | 8.3 | 8.0 | 8.6 | 8.8 |


# PodList for Mac · Round 29 · Astra

I saw the assignment and brief in advance. No prior PodList grade, history, issue record, reviewer input or live app informed this review. I opened and scored both original references before viewing PodList, then compared against UI_Guidelines at 0c0e8dd. My visual means are 9.31 and 8.63 against the guide’s two model averages of 8.64/8.64 and 7.81/6.73 respectively. I gave considerable credit to Things’ 28 pt rhythm and blue project headings despite its faint trial badge, and to BBEdit’s two easily compared command panes at roughly 20 pt pitch despite the low-key hint and mixed pictorial weights. My visual baseline is generous, especially for dense layouts. I use measured contrast and the guide’s anchors and caps below, without subtracting a calibration offset.

## Frame

1. **Task** — Find Episodes through Subscriptions, Views and Search, arrange Playlists and keep controlling playback while browsing.
2. **Target** — Current native Mac app using AppKit and SwiftUI.
3. **Era** — macOS 27.2 (26B123), Xcode 27.2, current optimized SwiftPM tour build of the uncommitted candidate based on 2cb8fe03. A 27-series SDK is inferred from the toolchain, exact linked SDK unverified. Separate Light and Dark runs at 100% text, plus Show Borders in each. No other accessibility or accent variants demonstrated.
4. **Posture** — Sovereign while organizing and browsing, background while listening.
5. **Audience** — Perpetual intermediates who repeatedly find, queue and resume audio.
6. **Exemplar** — Things for personal lists, focus and recovery. Mimestream is the closer three-pane density comparison, BBEdit the command reference. I also compared the local macOS 27 Apple Podcasts show/playing frame 23 with Light 24 and Settings 34 with Dark 27.
7. **Character** — Five owner-fixed signatures are the leading sidebar and trailing Inspector that trade places when narrow, grouped Playlist toolbar controls in a fixed native toolbar, the status strip with screen-scoped Undo, the rounded bottom player, and the blue accent including Dark Settings within System/Light/Dark.

Keep the Episode, View and Playlist vocabulary, explicit selection opening the Inspector, remembered manual dismissal and later user intent winning over Undo. Also fixed are two-click Unsubscribe, deletion with Restore and Close in place, selection-based Rewind to Here, omitting Mark All Played from Subscription Settings, release integration policy and MCP initially off. These choices remain in scope for scoring.

### Evidence boundaries

All PodList references below are relative to the frozen evidence directory. I used README, screens.csv, the actual PNGs in paired sequence strips with enlarged detail inspections and original-pixel sampling, and **188/188 images and 188/188 corresponding XCUI trees** (85 each Light/Dark and 9 each with borders). I checked role, label/title and value across 25,035 exported nodes against the trees, reviewed control combinations by screen and read targeted raw lines. I used reduced sequence views for the full set and full-resolution data for selected details. The tour, four successful test records, menus.txt, anchors.csv, measurements.csv, timings.csv, per-run timings and frozen apps/apple sources supply behavioral evidence. Swift basenames below refer to that snapshot. No new run.

Bare step numbers refer to both ordinary appearances unless qualified. Opening window 1180 × 760 pt, t = 960 × 1080, m = 760 × 552 (actual outer minimum captured), 2 pixels per point. Settings 27–32 measure 640 pt wide by 664, 480, 379, 262, 344 and 573 pt respectively. Coordinates below subtract each window’s origin from measurements.csv. The original opening, t and m pairs remain the baseline. A synthetic shared Library in a clean Tart VirtualMac2,1 guest with four virtual CPUs and 8 GiB cannot establish physical Mac latency. No owner data, live sessions or outside services.

## Recorded flows and stability

I traced drivers/PodListUITour.swift, especially 144–385, 1542–1605, 2317 onward and 3222 onward. The 350 ms wait before a grade frame samples settled states. The guide’s 2 px tolerance is 1 pt here. These records can expose endpoint movement and deliberate interventions. They cannot rule out movement between frames or establish the time since each input to within 500 ms throughout.

| Sequence | What changed and what stayed put |
|---|---|
| 01–09, 02a–c | Three Subscriptions grouped by Download Rule → six Episodes in New this week. Clicking Length puts Inflation (22:02) first, reversing puts the 45:12 item first, Published restores rice. Click rice → Inspector. ⌥⌘I → hide. Navigate away and back → retained gray selection without Inspector. Reselect → opens. Hide then Down → Joinery and Inspector. The mouse and keyboard both express new intent. |
| t/m01–08, m02b–c | t02 already has an Inspector, so t03 demonstrates a focused selection. At m03 the sidebar gives way to the Inspector, at t03 both fit. Hide, away, return and reselect repeat correctly. Down at 08 changes the inspected item with the pane already open. WindowRestoration.swift around 186 sets the 950 pt boundary. The compact List field keeps its label, its inner AX width changes 72.5 → 45.5 pt as rice is entered and the clear control appears, x 626.5 → 629.5 → 626.5 over focus/typing, recovering on clear. Input caused that reflow. |
| 10–15, t/m09–10 | rice → one row, ricezzz → No Matching Episodes with Edit View… and Clear Search, Escape restores six at 12. Clearing selection collapses the wide/t Inspector while m keeps Select an Episode and the sidebar stays out. ⌘F navigates to Library Search, the test clicks the field before typing rice, sees one result and Create View…, then visits Starred and All Views. Automatic keyboard focus on ⌘F is unproved. |
| 16–19, t/m11–12 | Default Entries → selection → empty History with Play This Playlist → Listening Timeline. Across 17–19 tabs start at (455.5,8), toolbar Play (725,0), Inspector (1136,0). List search disappears intentionally outside Entries. Both narrower pairs actually show Listening Timeline and a selected Rewind action (t12 tree 70/75, m12 76/81). The filenames alone would overstate Entries coverage. Tabs move into content at y 60. |
| 20–22, t/m13–15 | Commute → New Playlist… → Weekend → Cancel. Wide and t start blank. m13 already holds Weekend selected and m14 retains it (Name lines 147–148). This agrees with draft retention in PlaylistSettingsViews 13–41 and PlaylistEditingModel around 723. At m14 the sheet is (170,181,420,189), Name 213 × 29, Create Playlist (455,322,111,24), above the player beginning at y 454. No actual create submission. |
| 23–26b, t/m16–17 | Show Description expands the Market Hours reading area to 520 × 135.5 pt with internal scrolling. Expand player → No Chapters → hover Speed and Timer, exposing 32 × 20 step controls, exercise 1 → 1.25 → 1× and Off → +5 → Off (driver plus 25a), open Playlist › Switch Playlist, Default selected, Done, Details with notes and Up Next. Narrow pairs enter already on Details. 26b and 46b exercise Open Podcast in Subscriptions from playing and selected Episode contexts. |
| 27–32, 38–39 | Six native Settings panes resize to content. The Light menu traversal leaves Commute’s three Entries intact, with Play from Here for Inflation at (744,169.5) and search (938.5,17) before and after. Dark gives the corresponding endpoints, without a second recorded full menu walk. |
| 40–46 | Delete When a currency disappears, select Inflation, click Undo Remove from Playlist, type Inflation while Undo is held, release by test signal, then explicitly choose Edit › Show Restored Entries. Only that last command clears the filter and selects the restoration. Inflation moves down one 43 pt pitch then remains stable at 45b. 46 has no stray prior-screen Undo. |

**Delayed completion.** In both 42 → 44 pairs, Search this list (tree 149 → 150) stays at (953.5,17,131.5,18) with Inflation intact. The table (67 → 68) stays at (224,83), matching row Play (73 → 74) at (529,126.5), toolbar Play Now at (725,0), sidebar control at (229,0), Inspector control at (1136,0) and bottom Play at (144,682). Zero measured displacement, matching selection, Inspector and zero scroll retained. The driver checks focus before capture. The CSV alone does not establish continuous first responder ownership. Undoing… becomes Undone with Show Restored Entries at (541.5,56) and Redo available in the reserved feedback area. Light 44 PNG catches the confirmation, tree line 64 already reads Up to date, Dark 44 line 64 still has Undone: Remove from Playlist. The notice expires independently of the action. Compare EpisodeEditingViews 433–490, LibraryModel 1642–71 and PlaylistEditingModel around 174 for the reserved row and post-await origin checks. No delayed navigation race, nonzero scroll stress, or narrow held Undo was recorded.

### Response evidence

Nearest-rank p75 in **milliseconds**, five successful samples per cell per appearance, typical window without the artificial hold, timings.csv lines 2–8 and 9–15. The fourth ordered observation sets p75. Host load varied widely. No additional throttling was reported.

| Input to measured endpoint | Light | Dark |
|---|---:|---:|
| Sidebar destination | 874.1 | 971.7 |
| Select Episode, open Inspector | 500.2 | 800.5 |
| Select with Inspector visible | 449.9 | 368.8 |
| ⇧⌘N to New Playlist sheet | 1344.8 | 863.5 |
| ⇧⌘N to editable Name with keyboard focus | 522.5 | 278.0 |
| ⌘, to Settings | 446.4 | 539.5 |
| Last e in rice to filtered list | 572.9 | 556.0 |

TourResponseTiming.swift 114–163 uses event time and the first display-link target after the instrumented condition, potentially about one frame late. Focus is a readiness condition. None of the result-frame p75s reaches 200 ms. In light/dark timings.txt, opening selection spends 173.8/149.4 ms to handling, 18.7/30.6 to shell and 300.7/344.7 from shell to frame. With Inspector open those pairs are 194/293, 54.4/53.3, 112.7/197.2. These are independent percentiles, not additive. EpisodeInspector 300–337 defers cancellable row detail by 17 ms. MacWindow 1179–1263 has several state readers. This warrants measuring invalidation and display latency separately. Neither the code nor this virtual display proves a CPU cause. Press highlights, typed-glyph echo, busy-indicator onset, full detail settlement and hitch rates are missing.


### Cross-screen inventory

Sampled states only. “Strip” means the reserved line under the toolbar, with muted neutral text and symbol. “Button” means neutral system styling unless blue is specified. Empty explanations are centered neutral heading plus secondary text. Error and blocker columns describe what was actually caught.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions 01 | Strip Up to date | none | none | none | none | none | Above list Edit Download Rules… button | Above list gray Grouped by Download Rule |
| Views 02–12, 14–15 and narrow | Strip Up to date | none | none | none | No Matching Episodes, Clear Search and Edit View… buttons in body | none | Play Now triangle in row, Inspector at right when selected | Gray rule summary above list |
| Search 13 | Strip Up to date | none | none | none | none | none | Same row Play, Create View… button by count | Neutral 1 result above table |
| Inspector 03, m09–10 | none | none | none | none | Select an Episode in pane | none | Large Play triangle under Episode facts | Muted download status and Show Notes below |
| Playlist 16–19, 38–46 | Strip Up to date, Undoing… then Undone with action name | none | none | Strip Undo or Redo Remove from Playlist beside Show Restored Entries | No History, Play This Playlist button | none | Toolbar Play, row Play from Here, selected Timeline Rewind | History explains finished Entries versus manual marks |
| New Playlist 21–22, t/m13–15 | none | none | Center sheet Name above field | none | none | Parent dimmed, Cancel and Create Playlist | Trailing Create Playlist gray until valid then blue | none |
| Podcast 23–24 | Strip Up to date | none | none | none | none | none | Subscribed beside header, row Play below | Blue Show/Hide Description below prose |
| Player 25–26b, t/m16–17 | none | none | none | none | No Chapters, Choose Details for show notes | none | Transport Play at leading end of bar, Details Play in content | Active Playlist and count at Up Next |
| Switch Playlist 25b | none | none | Inline queue choices with selected Default | none | none | none | Done button at queue header | Open Active Playlist below choices |
| Settings 27–29 | none | none | none | none | none | none | Live switches and pop-ups aligned trailing in groups | Muted local explanations below Playback, feed and Text Size rows |
| Help 30 | none | none | none | none | none | none | Grouped Getting Started, Listening Stats and PodList Help and Keyboard Shortcuts buttons | Same three routes |
| Server 31 | none | none | none | none | none | none | Pair This Mac button under secure entry, Disconnect below | Server Address value in group |
| Automation 32 | none | none | none | none | none | none | Trailing Enable MCP Server and command-line switches off | Local gray access and scope explanations under groups |

**Mismatches and limits.** Play in Episode lists and Podcast rows has different spoken phrasing (03 vs 23, “Play Now: …” versus “Play … now”). At 26 the transport and detail both expose “Play” (lines 6 and 27), relying on surrounding context. At 25–26 the underlying Default title, Listening Timeline choice and Playlist controls remain in the toolbar tree while Now Playing covers the list (25 lines 35–61, NowPlayingSheet around 120). Body hiding alone leaves two contexts. This is a potential orientation cost, with no demonstrated misfire. The narrow empty Inspector versus wide collapse in 10–11 and m09–10 is a deliberate trade to avoid swapping panes mid-filter. The Light 44 text difference is timing. Play from Here has different ordering semantics and merits its own name. No repeatable same-task action relocation or contradictory success color observed. Error consistency remains untested.

### Contrast, materials and accessibility

I converted the embedded display profile to sRGB, sampled solid glyph interiors and the local modal backing in the original 2× images, then used relative luminance ratios. For Settings I isolated y 62–75 pt and inset each selected button 3 pt on either side, excluding its icon. A repeated saturated blue interior avoids averaging antialiased edges. Playback x 98–151.5, Help x 493.5–542.5. Ratios are approximate.

| Selected pane | Light 27–32 | Dark 27–32 | Show Borders Dark 27, 28, 28a, 28b, 29, 30 |
|---|---:|---:|---:|
| Playback | 7.69 | 1.73 | 1.73 |
| Playlists and Podcasts | 7.69 | 1.73 | 1.75 |
| Appearance | 7.69 | 1.73 | 1.71 |
| Help | 7.69 | 1.68 | 1.68 |
| Server | 7.69 | 1.71 | 1.71 |
| Automation | 7.69 | 1.73 | 1.76 |

Dark Help #435FDD over #4A4946 gives 1.68:1, confirmed with the guide’s contrast tool. Every measured Dark selection fails even the special 2.5:1 Dark native-accent floor (Light 3.8, ordinary small text 4.5). The title and backing aid orientation without repairing ink contrast. This is the fixed accent decision. In contrast, 03 selected Episode white on #193CAD / #1C35A6 measures 9.17 / 9.96. At 03 Up to date measures 6.29 / 6.05, Not downloaded on this Mac 5.38 / 5.70, player subtitle 5.83 / 5.46. At 24 Hide Description gives 6.81 / 7.66 and at 27 the helper 5.87 / 5.55. These are samples, not universal minima.

Show Borders makes secondary links, row actions, sidebar add controls, Inspector symbols, transport, pills, grouped settings and switches easier to distinguish, with more visual competition and no evident rearrangement. It does not repair selected text. The glass-like player has a bounded, **opaque** #F6F6F8 / #2A2A2F backing with white/black high-contrast variants (NowPlayingSheet 325, 402). Actual regular glass is used for functional surfaces such as search (MacWindow 1482), Inspector controls (EpisodeInspector 584) and floating sheet furniture (PodListSheet 194). Frame 24 shows content reaching under the player. Final scroll clearance and arbitrary toolbar backdrops remain unverified.

The tree audit found meaningful app control names in the sampled states. For example 03:161–173 includes a titled Play Now with state, Star / Not starred, Played checkbox 0, Download / not downloaded and Resume in Commute at 22:00. Position is a slider with value 754. History is radio value 1 at 18. At 27 the two skip fields each read 0 with separate names, Speed reads 1× and the sound toggles have distinct names and values. Theme and Text Size at 29, the secure pairing control at 31, both automation switches at 32 and Name at m14 are identified. XCUI serializes some types generically, so I used the corresponding controls in ConnectionViews and LibrarySettingsScreens. Blank system window controls, structural containers and scrollbar parts are distinct from unlabeled app buttons. “More” depends on row context. Exact VoiceOver speech and navigation order remain untested.

At 03 the row Add and Play boxes are approximately 30 × 25 and 29.5 × 26 pt, podcast link 75 × 22, Inspector Play 40 × 40 and other Inspector actions 28 × 28. NativeEpisodeCell around 570 also allocates 28 pt targets. Neither the small glyph nor the 23 × 17 More AX box, the thin slider or hover steppers alone defines pointer hit testing.

## Checklist verdicts

Pass means supported within the stated evidence, including direct source contracts where sufficient. N/O leaves a material observation open. N/A gives the absent feature or dependency. A code failure identifies an implemented branch even when no capture triggered it. There is no generative workflow here.

| Check | Verdict | Evidence or limiting condition |
|---|---|---|
| FLOW-01 | pass | 42→44 table, search, navigation and player Δ0 pt. 17→19 toolbar anchored. m02 reflow follows input. |
| FLOW-02 | pass | 42→44 field focus assertion and same zero offset, 45 movement requested. Limited to sampled endpoints. |
| FLOW-03 | pass | 42→44 retains Inflation and selection through held Undo. Origin guard in LibraryModel 1642–71. |
| FLOW-04 | pass | 41→44 actions visible above list, m14 Name and footer clear of bottom controls. |
| FLOW-05 | pass | 25→26 notes/chapters and Up Next occupy a common band below the bar, likewise t/m16–17. Inspector has its own hierarchy. |
| FLOW-06 | pass | 11, 18, 25 show body explanations under empty titles. Status strip survives 41→44. |
| FLOW-07 | pass | 02→13 row actions and 16→19 Playlist Play keep their regions. t/m13→14 default action stays trailing. |
| RESP-01 | N/O | All measured result p75s exceed 200 ms. Earlier selection/press or busy response and representative hardware missing, including for the 1344.8 ms Light sheet. |
| RESP-02 | N/O | Last e to filtered table in timings.csv excludes direct measurement of glyph echo. No continuous drag frames. |
| KEY-01 | N/O | Down, Escape, ⌘F and ⌥⌘I worked in 04–13. No full keyboard-only traversal with Full Keyboard Access. |
| KEY-04 | N/O | Name gets focus in timing probe. No complete Tab and reverse-Tab circuit or unassisted Search focus record. |
| KEY-06 | N/O | KeyboardShortcuts 42–73 defines key equivalents. No alternate layout exercised. |
| KEY-07 | N/O | No paging, boundaries or space-scrolling probe in description or notes. Space is context-sensitive in PlaybackCommands. |
| KEY-08 | pass | Help 30 and ConnectionViews 139–155 document Return, Space and arrows. PlaybackCommands 116–176 protects editors and sheets. |
| DLG-01 | pass | 40–41 deletion goes straight to Undo. SharedLibraryRecoveryViews 49–55 reserves confirmation for genuine loss. PodcastScreens 489 uses the retained arming gesture. |
| DLG-02 | N/O | PlayingDevice 472–481 names device and Episode in the question, but two-line fit with long names is unseen. |
| DLG-03 | pass | PlayingDevice 472–481 uses at most three outcomes including Cancel, recovery alert has Open Without Them and Cancel. |
| DLG-04 | pass | 21–22, m14–15 trailing default and safe cancellation. PodListSheet 212–220 and PlayingQuestion 40–44 wire Escape. |
| DLG-05 | pass | SharedLibraryRecoveryViews 49–55 declares destructive and cancel roles with no destructive default. PlaylistSettingsViews around 311 separates permanent deletion. |
| DLG-07 | pass | 21 and m14 pair Cancel with Create Playlist only. 25b Done exits an inline picker. |
| DLG-09 | N/O | 25b is inline. No captured automatic popover dismissal with work in progress. |
| CTRL-02 | N/A | No parent/child checkbox hierarchy in the independent Playback and Episode settings, 03 and 27. |
| CTRL-03 | pass | Name remains above Weekend at m14, compact List persists at m02c, 27 and 31 keep labels. ConnectionViews 6–13 uses SecureField. |
| CTRL-04 | N/O | 27 shows short seconds fields, FormNumbers handles locale. Invalid entry and feedback timing unexercised. |
| CTRL-05 | N/O | 03 and m14 establish prominence. No held press frame for the custom controls. |
| CTRL-06 | pass | 25a Speed and Timer keep related choices with direct steppers. PlayerViews 551 onward and 03 expose primary Play separately. |
| CTRL-07 | pass | 10–13 differentiate list from Library. m02b–c retains List. No history presented. |
| CTRL-08 | N/O | OPMLImportContent 58–64 has progress and cancellation. No long-running import, refresh or download to verify accuracy. |
| LIST-01 | pass | 02 and 17 are flat native Episode and Entry tables, sidebar uses section hierarchy (MacWindow 904). |
| LIST-02 | pass | 17 and 20 use Entry, Position, Length, State. 01 labels the grouping. |
| LIST-03 | pass | 02a–c demonstrate ascending, reverse and reset. NativeEpisodeTable 417–535 implements resizable columns. |
| LIST-04 | pass | 03 and m03 keep aligned secondary lines and distinct row pitch. NativeEpisodeCell middle truncates names and podcast links. |
| LIST-05 | N/O | MacWindow 904 binds section expansion. No disclosure persistence or Option-click run. |
| LIST-06 | pass | 03→06 retains a neutral selection after a focus change. 25b distinguishes Default, 18 marks History. |
| LIST-07 | pass | 07–09 mouse and arrow selection, NativeEpisodeTable 203, 334 and 656 plus Help in ConnectionViews 141 implement double-click, type selection and Return. |
| DATA-01 | N/O | Weekend returns in m13 and AddPodcastsWindow 78 saves drafts. No quit, failed save and recovery sequence. |
| DATA-04 | pass | 41–45 named Undo and inverse Redo, PlaylistEditingModel 95, 245, 325 history and EpisodeEditingViews 625–733 command routing, MacTextUndo 36–48 respects local edits. |
| DATA-05 | pass | 44 shows named result plus Show Restored Entries. 45 reveals the hidden restoration on request while preserving intervening work until then. |
| DATA-06 | N/O | WindowRestoration 22–39 stores context, 05→06 is navigation alone. No relaunched window or scroll trace. |
| DRAG-01 | pass | EpisodeTransfer 47–55 exposes transferable URLs/text, LibraryDrops 42–108 accepts feed input. Episode and Playlist menus list Add and Move Up/Down. |
| DRAG-03 | pass | EpisodeDrop in EpisodeTransfer 106–200 passes entries through reversible Playlist edits. LibraryDrops stages incoming feeds before subscription. |
| DRAG-05 | N/O | NativeEpisodeTable 803–846 has validation and insertion paths. Threshold, image and reset not sampled. |
| DRAG-06 | N/O | EpisodeTransfer 106–200 models pending rows and retry. Autoscroll and selection after a slow drop unseen. |
| PTR-03 | N/O | Trackpad intent is coded in NowPlayingSheet 180–289. Cursor shapes and gesture coexistence untested. |
| PTR-04 | N/O | PlayerViews 260–270 and NativeEpisodeCell 230–245 supply targeted help. No hover over truncated input. |
| APPEAR-03 | N/O | MacGlass and MacAppearance have fallbacks. Show Borders is a separate setting from Increase Contrast or Reduce Transparency. |
| APPEAR-04 | fail | **Major** — All six Dark Settings toolbar labels at 1.68–1.73, also 1.68–1.76 with borders, below even the 2.5 native exception. Owner-fixed. |
| APPEAR-05 | N/O | No Reduce Motion run or paired evidence of the player expansion under that preference. |
| APPEAR-09 | pass | 03, 23 and 25a use coherent aligned transport, star, share, chevron and download symbols, distinguishable with borders. |
| APPEAR-10 | N/O | Controls separate clearly at 03 and 25a, but temporal purpose and legibility through animation unobserved. |
| APPEAR-11 | N/O | 350 ms wait in gradeFrame skips early transient frames. No continuous transition trace. |
| TYPE-02 | pass | 02, 24 and 27 use restrained system faces, regular prose, stronger titles and section labels. |
| TYPE-03 | pass | System body and caption roles in PlayerViews 82, 153–157 and 03/24 support small text at default scale. |
| TYPE-05 | N/O | 24 has adequate leading. t/m16 show reflow at 100% only, no enlarged long-passage sample. |
| TYPE-06 | pass | Three full 24 description lines average roughly 75 characters in 520 pt, pitch about 19 pt for 13 pt text, above 120%, no doubled paragraph treatment. |
| TYPE-07 | pass | 27–32 use mixed-case headings with short acronyms OPML and MCP, no caps passages or underline for emphasis. |
| TYPE-08 | pass | 18 uses typographic possessive, 21 and menus use single ellipses, PlayingDevice 454 uses curly quotes. Exclude supplied Episode prose. |
| COPY-01 | pass | 11 Clear Search, 21 Create Playlist and 44 Show Restored Entries describe outcomes. ConnectionViews 136–142 uses click. |
| COPY-02 | N/O | AddPodcastsWindow 86–90 supplies a retry, LibrarySettingsScreens 204–211 includes dynamic error strings. No actual error copy captured. |
| COPY-03 | pass | 11 offers Clear Search, 18 Play This Playlist and 25 directs to Details. 03 podcast link names its destination. |
| COPY-04 | fail | **Minor** — PlayerViews 104, 138, 266 title-cases Close Now Playing and Open Chapters amid sentence-case Previous chapter and Go back 15 seconds at 260, 461. |
| COPY-05 | N/A | No model-generated content presented. The optional MCP server in 32 is an integration. |
| AX-01 | pass | Tree audit above, especially 03:161–173, 18, m14, 25–32. Controls have meaningful names, values and state in context. Speech untested. |
| AX-02 | pass | 03 check and state text, 18 selected segment, 41–44 explicit Undoing and restored action, 27–32 pane title supplements accent. |
| AX-04 | N/O | Move Up/Down and Play are alternatives to gestures. No Switch Control or Voice Control operation recorded. |
| AX-05 | pass | 03 and 25–26 expose playing title, position, progress and transport visually. PlaybackCommands 36–44 supplies play/pause and stop for user-started audio. |
| START-01 | N/O | 01 already has a loaded demo Library. No first usable frame or concurrent startup work measured. |
| START-02 | pass | LibraryEditingModel 103–120 persists introduction visibility, Help and Settings 30 can reopen Getting Started. |
| START-03 | pass | 18 explains History where empty, 25 points to Details, 30 and ConnectionViews 136–155 provide task help in a separate closable window. |
| START-04 | N/O | 32 shows opt-in automation. No first-use system permission sequence. |
| START-05 | N/O | No permission dialog or matched purpose-string display captured. |
| START-06 | pass | ConnectionViews around 41 and LibrarySettingsScreens 211–232 support standalone use and optional secure pairing. |
| START-07 | N/A | Device pairing and disconnect only, no account creation workflow. |
| EDIT-02 | N/O | 40 deletion and standard Edit selectors are present. Clipboard preservation and all editor/row destinations untested. |
| EDIT-05 | pass | MacWindow 669–672 and 736–746 provide named selection providers, web, feed and PodList links. EpisodeTransfer 47–55 adds text. |
| WIN-03 | pass | 03, t03 and m03 swap panes gracefully, m14 fits sheet, m17 retains transport and sections at 760 × 552. |
| TOOL-06 | pass | Fixed native toolbar. View commands, sidebar and Inspector buttons and 04–09 restore hidden panes. No customization mode to strand. |
| SIDE-03 | pass | Hide Sidebar and Show Inspector in View, LibraryCommands 117–122, visible toggles and ⌥⌘I in 04–09. |
| SIDE-04 | pass | 01, 03, 06, 17 and t03 keep the controlling source and row highlighted when present. |
| SET-01 | pass | 27–32 group app defaults, 17 has Playlist Settings, 23 has Subscription Settings. Mark All Played stays in Podcast. |
| FOOT-02 | N/O | Five discrete action samples do not establish long-list hitch rate, frame pacing or hang frequency. |
| MENU-01 | pass | menus.txt orders PodList, File, Edit, View, Podcast, Saved Views, Episode, Playlist, Controls, Window, Help. |
| MENU-02 | fail | **Blocker** — Close Now Playing, Dismiss resume offer and Open Without Latest Changes… lack menu counterparts. See command trace below. |
| MENU-03 | pass | menus.txt preserves disabled Restore, recovery, retry and Inspector items. LibraryCommands and EpisodeEditingViews distinguish contextual titles and state. |
| MENU-04 | pass | New Playlist…, Go to Time…, Rewind to Here… solicit input, Move Up and Show Restored Entries act immediately (menus.txt). |
| MENU-05 | N/O | App submenus such as Play Next In are one level deep. No rendered menus for icon or checkmark collision inspection. |
| MENU-06 | N/A | No custom modifier-only menu alternates identified. Close All and Zoom All are system commands. |
| APP-01 | N/O | menus.txt:7 has a separate About PodList with standard selector. Version and copyright display unseen. |
| APP-02 | pass | menus.txt:9, PodListMac 163, timings.csv Settings and 27–32 demonstrate ⌘, with a separate native Settings window. |
| APP-03 | N/O | Driver treeText around 3052 filters Services. Registering a provider in PodListMac 189–219 does not test consuming Services from a selection. |
| APP-04 | pass | menus.txt PodList has Hide PodList, Hide Others, Show All and Quit in order via standard system selectors. No custom replacement in PodListMac. |
| FILE-01 | N/A | No file document creation/opening model. LibraryCommands 136–146 creates Views and imports OPML into the Library. |
| FILE-02 | N/A | No recent document set to reopen, same Library model. |
| FILE-03 | pass | File Close and Close All use system window actions in menus.txt, WindowGroup in PodListMac 107. No separate file views. |
| FILE-04 | N/A | No document duplication/export lifecycle. OPML exports subscription data. |
| FILE-05 | N/A | No printing or page setup feature in File. |
| EDIT-01 | pass | menus.txt Edit begins Undo, Redo. EpisodeEditingViews 625–733 and MacTextUndo 36–67 provide operation names and field-editor precedence. |
| EDIT-03 | pass | Standard Find submenu in Edit, MacWindow 987 routes text Find or Search Library. 13 exercises the Library route. |
| EDIT-04 | pass | Edit includes Spelling and Grammar, Substitutions, Transformations, Speech, Start Dictation and Emoji & Symbols. PodListMac 147 installs text commands. |
| FMT-01 | N/A | No rich text editor. Description and notes are reading surfaces. |
| FMT-02 | N/A | No formatting feature, same dependency as FMT-01. |
| VIEW-01 | pass | View lists sidebar, Inspector, size, Description and Enter Full Screen in menus.txt. |
| VIEW-02 | pass | Hide Sidebar and Show Inspector match 38–39. MacWindow 1136 provides visibility. Window carries resize and tab management. |
| WMENU-01 | pass | Window includes separate Minimize, Zoom and Bring All to Front in menus.txt. |
| WMENU-02 | N/O | Window Zoom is exposed. No zoom and restore cycle. |
| WMENU-03 | N/O | Window lists Commute (3 Entries). Only one Library in the menu walk, so ordering and panel exclusion unproved. |
| HELP-01 | N/O | Help is last, PodList Help opens task material per PodListMac 153–167. System ⌘? behavior unobserved. |
| HELP-02 | N/O | Getting Started is a small separated supplement. No Help search interaction or command-location proof. |
| KEY-02 | pass | Standard ⌘, and ⌘F have recorded routes, AppKit text Undo wins when editing, PlaybackCommands 116–176 protects Return and ⌘. in sheets. |
| KEY-03 | pass | LibraryCommands 136–142 and KeyboardShortcuts 42–59 bind common tasks with Command variants. LibraryCommands 121 uses the standard sidebar chord. |
| KEY-05 | fail | **Minor** — ConnectionViews 144–153 hardcodes glyph strings and KeyboardShortcuts 60–73 concatenates prefixes with uppercased characters. No system localization or mirroring for this reference. |
| TEXT-01 | N/O | PlaybackKeyboardGuard sends text events to interpretKeyEvents. No custom key dictionary or kill/yank test. |
| TEXT-02 | N/O | Edit menus exist, but replacement, spelling, smart punctuation and disabled preferences were not exercised. |
| WIN-01 | pass | 01, t01 and m01 show standard traffic lights in a normal WindowGroup with native close, minimize, zoom and full-screen actions in menus.txt. |
| WIN-02 | N/O | 03→06 and 21 show secondary selection and dimming. No inactive-app versus main-but-not-key matrix. |
| WIN-04 | pass | 02 New this week, 20 Commute with count, 27 Playback name the view. 25 retains Library title under an expanded player. |
| WIN-05 | fail | **Major** — PlayerViews 70, 221 renders a distinct Dismiss in the bottom bar. PlaybackCommands 45–52 omits that choice. No final-row scroll test. |
| WIN-06 | N/O | View has Enter Full Screen. No actual full-screen transition or Dock-edge test. |
| WIN-07 | pass | LibraryCommands 140 and MacWindow 692–721 offer Open in New Window for comparison. Add Podcasts has its own utility window in PodListMac 161. |
| WIN-08 | pass | File New Window in menus.txt, LibraryCommands 136 and PodListMac WindowGroup support simultaneous Libraries/views. |
| WIN-09 | N/O | No drag or double-click test on empty unified toolbar material. |
| WIN-10 | N/O | Three settled widths supply no live reflow frames or edge/corner cursor evidence. |
| TOOL-01 | pass | 02, 17 and t12 show leading source/title, center section choice when room permits and trailing search/Inspector. |
| TOOL-02 | N/O | m03 and m12 preserve essentials by adaptation. No active overflow-menu or continuous resize trace. |
| TOOL-03 | pass | 17–19 keep section choice, compact Playlist action cluster and trailing utilities visually distinct. Narrow t12 relocates section choice as a unit. |
| TOOL-04 | pass | 17, 20 and 23 use standard navigation, gear and pane symbols with no competing row of tinted defaults. |
| TOOL-05 | pass | 03, 17 and 27 keep Inspector toggles in toolbar and Played checkbox and preference switches in body. |
| SIDE-01 | pass | 01, t01 and m01 start with leading source list. m03 swap follows selection. |
| SIDE-02 | pass | 01 and 20 show Views, Playlists, Library sections and their direct children only. |
| SIDE-05 | N/O | 03 and t03 show thin split boundaries. No dragging to either pane limit. |
| SIDE-06 | N/O | 29 explains system size following. No alternate system sidebar-size sample or long sidebar end state. |
| SET-02 | pass | 29 offers app appearance and content size. MacAppearanceController delegates System to AppKit, sidebar size remains a system preference. |
| SET-03 | pass | 27–32 show persistent tab toolbar, selected pane, dim window controls and measured pane heights. ConnectionViews 90–104 hosts native tabs. |
| SET-04 | pass | Titles correspond to tabs in 27–32. ConnectionViews 75–104 uses persisted pane selection. Reopen supported by code. |
| SET-05 | pass | LibrarySettingsScreens 168, 360, 460 and 27–32 bind ordinary choices live. Connection and OPML operations are explicit tasks. |
| SET-06 | N/O | Fixed pane controls appear dim. No app relaunch with Settings previously open. |
| DLG-06 | fail | **Major** — PlayingQuestion 32–45 walks to the deepest attached sheet and requests another sheet there. Source-defined stacking path, runtime occurrence unobserved. |
| DLG-08 | N/O | PodListMac 161 declares Add Podcasts as UtilityWindow. Draggability and deactivate/return behavior unobserved. |
| CTRL-01 | pass | 17 three mutually exclusive sections, 25 Chapters/Details, 27 independent grouped settings, 27–32 six visible toolbar panes at the guidance boundary. |
| DATA-02 | N/A | No dirty file document state. Library edits have immediate storage and history. |
| DATA-03 | N/A | No autosaved document version browser dependency. |
| DATA-07 | pass | LibrarySettingsScreens around 612–623 uses native open/save panels for OPML. No new Untitled document workflow. |
| DATA-08 | N/A | No editable Finder document type. OPML interchange does not create a document window. |
| DRAG-02 | pass | EpisodeTransfer 87–100 chooses move for same-playlist reordering without Option, otherwise copy. NativeEpisodeTable 803–846 checks modifiers at drop. |
| DRAG-04 | pass | EpisodeTransfer 47–66, 92–106 offers native payload first, URL then text, validates and deduplicates multi-item references. |
| DRAG-07 | N/O | No inactive-window, unselected-row or select-and-drag trace. |
| PTR-01 | pass | MacWindow 687–746 scopes sidebar commands and omits Delete for Default. NativeEpisodeTable 721–736 targets the clicked Episode. |
| PTR-02 | pass | EpisodeEditingViews 73–155 keeps shortcut-bearing variants for the menu bar. MacWindow 687–746 groups contextual operations with few dividers. |
| PTR-05 | fail | **Minor** — NativeEpisodeTable 721–736, 912–927 computes the right IDs but presents a positioned popup directly, bypassing normal row tracking with no context outline drawn in this path. Visual effect unconfirmed. |
| APPEAR-01 | N/O | Light/Dark pair and System override exist per 29 and MacAppearanceController. Separate launches cannot show live system transitions. |
| APPEAR-02 | N/O | MacAppearance supplies accent variants. No non-Multicolor preference run. |
| APPEAR-06 | pass | 03, 17, 24 keep material in functional layers. MacWindow 1482 and EpisodeInspector 584 leave row content plain. |
| APPEAR-07 | pass | MacGlass fallback and regular search and sheet surfaces in MacWindow 1482 and PodListSheet 194 avoid clear text fields or glass stacking. |
| APPEAR-08 | N/O | 01 and 24 show current edge sidebar and content by the opaque player. No complete system toolbar scroll-edge or variable-background sequence. |
| TYPE-01 | pass | MacTextSize 39–64, PlayerViews 82, 153–157 and 24 use semantic Mac roles at 100%, with 13 pt body and smaller supporting text. |
| TYPE-04 | N/O | 03 has ample 28 pt Inspector slots. Exact More, slider, adjacent stepper hit boundaries and padding untested. |
| AX-03 | N/O | MacTextSize and View size commands allow 100–200% in 10-point increments. Retained content at enlargement unverified. |
| SYS-01 | N/O | AppIntents and 32 describe repeatable playback and edits. ActionDonations 20–40 gates release donations. No Shortcuts inventory or execution. |
| SYS-02 | pass | PodListMac 189–219 registers a selection service. ConnectionViews 138 describes staging the selected feed in Add Podcasts before Subscribe. |
| SYS-03 | pass | Episode and Playlist Copy PodList Link, MacWindow 687–746 and PodListMac 121–139 supply stable destinations and link intake. |
| SYS-04 | pass | 03:166 and 23 expose sharing. EpisodeEditingViews 139–149 supplies a supported web URL conditionally to the system share path. |
| SYS-05 | pass | SpotlightIndex 41, 286 and ActionDonations 32–40 supply release indexing with tour exception. No custom document type requiring previews. Live retrieval untested. |
| SYS-06 | pass | PodListShare/ShareViewController around 36 receives shared content, LibraryDrops 42–108 stages feeds. No credential workflow for ordinary listening. |
| SYS-07 | N/O | Audio can persist after window close per ConnectionViews 136. No minimized window or Dock capture. |
| EXTRA-01 | N/A | No menu bar extra in the PodListMac scenes. |
| EXTRA-02 | N/A | No extra to open, same absent feature as EXTRA-01. |
| EXTRA-03 | N/A | No extra visibility or fallback setting, same absent feature as EXTRA-01. |
| EXTRA-04 | N/A | Sovereign Library with background audio, no summonable menu bar utility. |
| FOOT-01 | N/O | No comparable installed size, first usable launch and idle CPU/memory baseline. |

**Totals** — 169 unique checks, 88 pass, 7 fail (1 blocker, 3 major, 3 minor), 57 N/O and 17 N/A. **Coverage 95/152 = 62.5%** of applicable checks. No measured FLOW failure. Both RESP checks remain open. Successful UI tests establish their assertions only.

### Command and presentation findings

- **Blocker, command coverage.** At 25 and 26, tree line 16 exposes Close Now Playing. PlayerViews 96–105 and 150–165 provide a button and title toggle. NowPlayingSheet 72–104, 431–434 shows this is a persistent in-window presentation with its own close and focus return. Controls › Now Playing (menus.txt 311, PlaybackCommands 60, MacWindow 278) calls open even when already expanded. Back to Now Playing changes Details to Chapters (NowPlayingSheet 596). File › Close targets the window (menus.txt 48). Escape works by design and cannot be found as this action in the menu bar. Separately, the recovery launcher Open Without Latest Changes… in SharedLibraryRecoveryViews 49–55 is offered on Welcome and Server. The Connection group (menus.txt 11–19, MenuCommandActions 7–45, 227–266) exposes Show Kept Files after recovery, with no equivalent to initiate recovery. Server’s Pair This Mac at 31 also calls pairCurrentServer in LibrarySettingsScreens 201, while its menu context at 260–270 offers connect only in the disconnected state. I counted initiating operations, excluding a dialog’s own Cancel or confirmation buttons. XCUI does not export key equivalents or subroles reliably. Shortcut judgments use driver and source bindings. The menu recording alone could miss contextual additions. The frozen builders establish the omissions.
- **Major, bottom controls.** Most routes are strong. Controls includes Go to Time, skips, stop, speed changes, timer, Playlist and chapter navigation. Retry Playback also appears in menus.txt 314 and an error can be surfaced near the title (MacWindow 885, 1304). But PlayingStatus 49 splits Jump and dismissJump, PlayerViews 70 and 210–224 renders both, and PlaybackCommands 45–52 loops only over actions. A listener can accept a remote position from the menu and cannot dismiss that same offer there. This independently fails the playback-bar exception. The bottom location itself matches Podcasts. The tour did not generate the offer.
- **Major, sheet ownership.** PlayingDevice 244, 449–481 can prepare a playback conflict asynchronously, including waiting for two Episode titles. PlayingQuestion 14, 28–45 accepts a visible attached sheet as the front window and explicitly starts a sheet-modal alert there. An intervening sheet can therefore become the parent. This is a source-level violation of the one-sheet rule. None of the New Playlist captures demonstrates stacking or a trapped user.
- **Major, selected Settings labels.** The measured repeated Dark failure above affects controls in both border states. Retain the owner’s choice. The remaining minor findings concern hand-built shortcut notation, tooltip case and context targeting. No observed loss of edits or wrong-Episode playback.

## Scores

### Side-by-side Mac fit

Beside Apple Podcasts 23 the traffic lights, edge-to-edge leading source list, floating transport and toolbar geometry read as the same generation of Mac UI. PodList devotes more space to sortable data and simultaneous queue information. Apple’s airier show rows fit browsing, PodList’s paired lines fit comparison. Against Apple Settings 34 the six-pane strip is familiar, but PodList’s selected blue is much harder to read than the reference accent. The opaque player has a stronger boundary than Apple’s material. No imported title bar, phone navigation rail, web control or foreign visual shortcut syntax stood out. The foreign behavior is the incomplete command index. The fixed toolbar is not inherently foreign.

| Signal | Reading | Basis |
|---|---|---|
| L1 frame | Native | 01, t01, m01 unified frame and traffic lights |
| L2 type | Native | 03 and 24 system text at Mac scale |
| L3 controls | Adapted | 17 segments, 27 grouped controls and compact custom player steppers at 25a |
| L4 menus | N/O | Native menu trees and builders, no rendered menus for material and alignment |
| L5 notation | Adapted | Standard glyph order in Help, manual localization limitation |
| L6 sidebar | Native | 01 leading source and 03→06 focus change, fixed-accent override untested |
| L7 symbols | Native | 03, 23 and 25 consistent transport and action family |
| L8 Settings | Native | 27–32 separate live toolbar panes |
| L9 density | Native | 32 pt sources, 43 pt two-line Episode rhythm, compact forms |
| L10 era | Adapted (looks only) | Current edge sidebar and custom opaque rounded transport, accessibility transitions untested |
| L11 appearance | Native | System delegation and paired explicit themes at 29, live switch N/O |
| B1 menu bar | Foreign | Extensive standard order with independent app commands outside its index, trace above |
| B2 Settings | Native | ⌘, to 27, timed in both appearances |
| B3 shortcuts | Adapted | Selection-aware Return, Space and protected text routing |
| B4 text | N/O | Standard editing hooks, no binding, Services or substitution trial |
| B5 keyboard and lists | Adapted | Recorded click and arrow path plus implemented type selection, FKA unresolved |
| B6 context | Adapted | Object-specific commands, scoped clicked IDs, missing secondary target cue |
| B7 windows | N/O | New Window and standard management present, relaunch and full screen unseen |
| B8 transfer | Adapted | Native multi-item representations and copy/move routing, live feedback unseen |
| B9 integration | Adapted | Services, sharing, deep links and release Spotlight paths, end-to-end discovery untested |
| B10 Undo and help | Native | Named inverse commands, recovery action, task-specific PodList Help |
| B11 footprint | N/O | VM endpoints do not measure footprint or smooth scrolling |

**Looks 8.7** — high Strong, recognizably current throughout the paired sample, held below Exemplary by weak selected ink and competing detail in the expanded player. **Behaves 7.5** — Strong before caps. The list, native editing, Undo and integration paths exceed the basic-menu Competent anchor. Incomplete command discovery and modal ownership keep it down. (8.7 + 2 × 7.5) ÷ 3 = **7.9** before Platform fit caps.

### Category judgments

Scores cover both ordinary appearances unless split. Show Borders is a stress comparison, with no independent full flow. Anchors refer to the local rubric.

| Category | Score | Anchor, evidence and principle |
|---|---:|---|
| 1 Typography | 8.5 | Strong. 03 and 24 give titles, metadata and prose separate weights and comfortable leading like Things’ role changes. Inspector state and dense secondary lines demand closer reading than the main list. Hierarchy, accessibility. |
| 2 Hierarchy | 8.1 | Strong. 02 makes the Episode the first stop, followed by facts and actions at 03. Compared with Podcasts 23, the extra toolbar state and Up Next alongside Details at 26 divide attention more evenly than the Exemplary single focus. Content-first, hierarchy. |
| 3 Spacing & density | 8.6 | High Strong. The 43 pt pitch buys two aligned lines versus Things’ 28 pt single task. m03 trades panes intelligently and m14 keeps the sheet compact. m16–17 have limited vertical reading room under the expanded transport. Craft, adaptability. |
| 4 Color & contrast | 6.9 | Light 8.5, Dark 6.9. Restrained color, readable neutral metadata and strong selection outperform generic Competent. Dark toolbar ink across six panes invokes the major 6.9 cap for the combined grade. Color-restraint, accessibility. |
| 5 Iconography | 8.4 | Strong. 03 and 25a pair familiar playback, star, download and share shapes with aligned text. The small More affordance and the row of adjacent Inspector actions require context. Less pictorial variance than BBEdit 30. Craft, conventions. |
| 6 Consistency & polish | 8.2 | **Stability 8.5 Light, 8.5 Dark**, Strong band ceiling 8.9. 42→44 has reserved feedback and stable targets, 45→45b stays put. 03/23 spoken phrasing and overlapping contexts at 25/26 cost polish. Endpoint evidence and missing narrower delay probes limit claims of exemplary stability. Stability, feedback. |
| 7 Clarity | 8.1 | Strong. 18 explains what counts and 44 offers precisely Show Restored Entries, closer to Things’ specific labels than generic success copy. Two Play controls at 26 and the terminology of Cursor versus Position require context. Plain-language, simplicity-not-minimalism. |
| 8 Platform fit | 4.9 | Upper Weak by blocker cap on 7.9. Bottom parity and the sheet branch would independently limit it to 6.9. The strong native frame and routes earn the ceiling. Conventions, discoverable-commands, user-control. |
| 9 Interaction & feedback | 7.2 | Low Strong. Explicit reselection, keyboard navigation and delayed recovery in 03–09 and 40–45 exceed basic shortcuts. Every measured result endpoint is slow in this VM, with particularly high sheet and sidebar costs. The absent first-response measurement precludes both an instant-feedback claim and a timing cap. Context outline is minor. Feedback, forgiveness, keyboard-efficiency. |
| 10 Overall | **6.9 / 10** | Upper Competent after the weakest-category limit of 4.9 + 2.0. Purposeful list craft and respect for subsequent input justify the ceiling. Listeners still lose menu access to specific player and recovery actions, encounter dim Dark settings labels and wait for measured results. Character, discoverable-commands, user-control. |

The result is holistic. The command rule drives the low ceiling even though the common browsing flow feels substantially more complete than the Weak platform band suggests. My preference for a little more breathing room in expanded Details is not a checklist failure.

## One priority — complete the menu routes for existing commands

The blocker comes first. The likely cause is separate local button closures and focused menu builders describing different subsets of the same operations. The clearest evidence is the split between status.actions and status.dismiss, plus the opener-only callback in MacWindow. This shares the discoverability problem of the guide’s **Hamburger in a window** anti-pattern without the literal hamburger. **PLAT-01** is the direct contrast. BBEdit derives multiple routes from one command inventory. Things keeps object-level actions available in its Items menu. Tensions 1, 6 and 15 favor making commands present without adding visible toolbar weight or changing character.

Three small, complementary candidates for that single gap, in order of proximity to listening:

1. **Add one Controls › Close Now Playing command** using the existing close path, enabled only for the owning expanded Library without a sheet. Keep Now Playing and its current shortcut. From Chapters, Details and the chooser, require one menu action to collapse to the same opener as Escape, with zero window closures or playback changes. This serves user-control and improves Platform fit and Interaction. One extra menu row costs scan time. The bottom surface, focus behavior and grouped toolbar survive intact.
2. **Include the single conditional Dismiss Resume Offer command** from the same status that exposes Jump. Enable only while that offer exists. Require a one-to-one match between offered bar actions and menu actions, no seek on dismissal and no command targeting a stale offer. Check the player’s direct Chapters route separately from a seek when verifying parity. Discoverable-commands and consistency improve Platform fit and Clarity. A more specific menu label costs width. Keep the compact bar glyph and vocabulary.
3. **Index two Connection operations**, Pair This Mac and Open Without Latest Changes…, with the same validation, disabled states and existing confirmation as their source controls. Require both to be findable, neither enabled outside its valid context, and Cancel to leave files untouched. Forgiveness and discoverable-commands improve Platform fit. Two more rarely used rows add density, contained within the existing submenu. Server settings and the recovery warning remain where they are.

There is good reason to leave the visible design alone. Escape and the disclosure button already make dismissal fast, and rare recovery actions should remain subordinate. The priority is a zero-gap comparison between enabled UI operations and menu equivalents across those states, preserving the fixed toolbar, pane swap, reserved Undo strip, branded appearance and bottom player. No implementation or regrade in this review.
