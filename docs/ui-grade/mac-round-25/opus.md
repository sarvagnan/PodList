# PodList for Mac · Round 25 · Opus

## Calibration (scored before opening PodList or the guide's grades)

| Image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things `02-project-headings.png` | 9.1 | 9.2 | 9.1 | 8.6 | 8.7 | 8.8 | 8.4 |
| BBEdit `30-settings-menus-and-shortcuts.png` | 7.2 | 6.9 | 7.1 | 7.4 | 6.4 | 6.6 | 7.9 |

Mean: Things **8.84**, BBEdit **7.07**. The guide's Opus grades are 8.64 (range 8.13–9.00) and 6.73 (6.10–7.29); its Sol grades are 8.64 and 7.81. My numbers sit inside the Opus range for both images, toward the generous end. I did not adjust them.

## Result

**Overall 7.3.** Coverage 57.0%: 82 pass, 3 fail, 64 N/O, 20 N/A. No blocker failed. Two major checks and one minor check failed:

- **APPEAR-04, major, owner-decided:** the selected tab label in Dark Settings is 1.68–1.74:1.
- **TYPE-04, major:** the + and − buttons on the player's Sleep and Speed controls are 17 pt high.
- **APPEAR-11, minor:** in Light, Show Restored Entries briefly shows a layout without the Inspector while the toolbar says it is open.

Every measured response step was slower than the 200 ms limit. The runs came from a loaded VM, so RESP-01 is N/O and stays a serious risk.

## Frame

- **Task:** find Episodes through Subscriptions, Views and Search; manage Playlists; control playback while browsing.
- **Target:** Mac app. **Posture:** a main window kept open beside other work. **Audience:** people with many Subscriptions and several Playlists.
- **Era:** current build. macOS 27.2 (26B123), Xcode 27.2, SwiftPM debug build with the UI tour flag, in a Tart guest with a synthetic server.
- **Settings:** Light and Dark as app settings, Multicolor accent, Text Size 100%. Show Borders in two extra runs. Increase Contrast, Reduce Transparency and VoiceOver were not recorded.
- **Widths:** opening 1180×760 pt, tiled 960×1080, minimum 760×552. Settings is 640 wide and 262–664 high.
- **Nearest exemplar:** Mimestream for the three-pane, list-and-detail window. Apple Podcasts on macOS 27 is the reference for the playback bar.
- **Signature elements:** (1) the floating glass player with Sleep, Speed and Up Next; (2) Views stated as plain-language rules; (3) named Playlists with their own position, History and Timeline; (4) the reserved status row with labeled Undo; (5) the deep blue brand accent. The owner has fixed 1, 4 and 5.
- **Owner decisions:** those listed in BRIEF.md. The only direct conflict with a check is the Dark Settings accent (APPEAR-04). Release-only Spotlight leaves SYS-05 unobserved.

### Evidence examined

- **Screenshots:** all 164 PNGs: 73 in each regular appearance and nine in each Show Borders run. I opened 33 individually. I viewed the other 131 in contact sheets, some reduced to about half or two-thirds of their pixel size.
- **Accessibility trees:** all 164 parsed by script for roles, names, values and frames. I read a few directly.
- **Other evidence:** README.md, screens.csv, measurements.csv, anchors.csv, timings.csv, menus.txt, the driver, test results and the frozen `apps/apple` source.
- **Contrast:** sampled from the original pixels.
- **Not captured:** open context menus, tooltips, drags, errors, downloads, relaunch, live resize, enlarged text, full screen, an inactive Library window, the Help window, and an Undo at 760.

### Advance exposure

Session context injected before I started showed changed file names, recent commit titles and truncated project memories about Android, deployment and tests. It also showed that earlier grade files exist. I saw no PodList Mac score or finding in it. I opened no other PodList grade, reviewer report, issue or history.

## Flows

The recorded runs cover both appearances at 1180, 960 and 760 pt. The driver is `drivers/PodListUITour.swift`. All four test cases passed.

| Flow | Frames | Result |
|---|---|---|
| Browse, select, hide the Inspector, return, reselect, Down Arrow | `01`–`09`, `t01`–`t08`, `m01`–`m08` | A click opens the Inspector. Returning respects a hidden one. Down Arrow moves the selection. At 760 the sidebar and Inspector swap. |
| Filter, empty result, clear, Library Search | `10`–`13`, `t09`–`t10`, `m09`–`m10` | The query and scope stay visible. No result has a useful next step. |
| Playlist modes and New Playlist | `16`–`22`, `t11`–`t15`, `m11`–`m15` | Name takes focus. Reserved rows hold still. |
| Remove, Undo while typing, reveal | `40`–`45` | Later typing survives. Light `45` shows the transient below. |
| Podcast page and Now Playing | `23`–`26`, `t16`–`t17`, `m16`–`m17` | Description opens in place. Now Playing covers the browsing content. |

### Stability

- **Held:** from `40` to `42` the table stays at x 594 and 687 pt wide, with the same columns in both appearances. Undo and Show Restored Entries both use y 246, so rows do not move when a notice arrives.
- **Caused by the person:** opening the Inspector at 1180 takes 270 pt from the table (`02`→`03`, 957→687). At 760, selecting a row hides the sidebar and moves the list 225 pt left (`m02`→`m03`). Show Description pushes the list down 79 pt (`23`→`24`).
- **Light only, minor:** in `45` the table is 957 pt wide and Published is at x 1156. In `44` they were 687 and 886. The Inspector is absent, yet its toolbar button says "Hide Inspector". Dark `45` holds 687 and 886. Rows: measurements.csv, light `45-revealed`, tree lines 67 and 107; light `44-delayed-entry-undo`, lines 68 and 82.
- **Likely cause:** revealing an Entry clears the selection and then sets it again. At this width the Inspector is shown only while something is selected (`WindowRestoration.swift:192`). The Dark frame probably missed the same moment.

### Response times

Input event to first presented result frame. Five samples per row; p75 by nearest rank. VirtualMac2,1, 4 CPUs, 8 GiB, local demo server, 1180 pt window.

| Step | Light p75 / max, ms | Dark p75 / max, ms |
|---|---:|---:|
| Sidebar → New this week list | 657.8 / 1380.2 | 1517.6 / 2407.2 |
| Select → Inspector opens | 445.6 / 515.1 | 658.3 / 681.9 |
| Select → Inspector already open | 236.0 / 1013.4 | 699.3 / 856.5 |
| ⇧⌘N → New Playlist sheet | 741.1 / 747.0 | 1089.8 / 1384.1 |
| ⇧⌘N → Name accepts typing | 226.8 / 254.2 | 344.2 / 357.8 |
| ⌘, → Settings | 280.0 / 316.6 | 614.7 / 695.3 |
| Last letter of "rice" → filtered list | 315.3 / 759.9 | 574.4 / 1100.8 |

- **Limits:** README.md says host load varied substantially and that this is no controlled speed comparison. The same build is usually about two to three times slower in Dark, which also points to load. These rows time the result, not an earlier pressed or selected state.
- **Verdict:** the guide keeps RESP-01 N/O when the hardware is not like the audience's. The same timings on a physical Mac, with no acknowledgment inside 200 ms, would fail it and cap Interaction & feedback at 6.9. The Dark sidebar step also passed 1 s with no busy indicator recorded.

## Cross-screen inventory

"Not captured" means the state may exist but has no frame.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions `01`, `05` | Status row, "Up to date" | Not captured | None | Not captured | Source: Add Podcasts… | None | Add Podcasts…, sidebar | None |
| View list `02`–`12` | Status row | Not captured | None | Status row, when an edit exists | Centered in list, `11` | None | Play, toolbar | Plain-language rule |
| Library Search `13` | Status row | Not captured | None | Not captured | Not captured | None | Play, toolbar | Scope token |
| All Views `15` | Status row | Not captured | None | Not captured | Source: New View… | None | New View…, sidebar | Rule per View |
| Playlist `16`–`20` | Status row | Not captured | None | Status row, `41` | Not captured | None | Play, toolbar | None |
| New Playlist `21`, `22` | Not captured | Not captured | The sheet | None | None | Sheet | Create Playlist, bottom trailing | None |
| Podcast page `23`, `24` | Status row | Not captured | None | Not captured | Not captured | None | Play, toolbar | Description |
| Now Playing `25`, `26` | None | Source: in the player | None | None | "No Chapters", centered in pane | None | Play, player | None |
| Settings `27`–`32` | Live change | Not captured | None | None | None | None | None | Captions |

**Mismatches**

1. A selected Listening Timeline row sits beside an Inspector that says "Select an Episode" (`m12`, `m15`). A selected Entry shows its details (`17`).
2. "No Chapters" uses the stock empty state with lighter text. Other screens use the app's own, darker one (light `25` against `11`).
3. Up Next reads "2 next" in the player and "2 after current" in its accessible value and the open pane (`25`, `m12`).
4. The Playlist mode picker is a gray capsule in the toolbar at 1180 and a blue segmented control in content at 960 and 760 (`17`, `t11`, `m11`).
5. With Show Borders on, sidebar symbols change from brand blue to system blue, and the active Playlist speaker loses its color (`borders-light/`, `borders-dark/`).

## Checklist

**Coverage: 57.0%** (82 pass, 3 fail, 64 N/O, 20 N/A; 169 IDs). "Source" marks a verdict based on frozen code rather than a frame. Frame numbers cover both appearances unless one is named.

| ID | Verdict | Evidence |
|---|---|---|
| APP-01 | N/O | About PodList has its own group. Its panel was not opened. |
| APP-02 | Pass | Settings… is in the app menu and ⌘, opens the window: `27`, timings.csv. |
| APP-03 | N/O | The driver leaves Services out of menus.txt. |
| APP-04 | Pass | Standard items, order and selectors: menus.txt. |
| APPEAR-01 | N/O | Both appearances are coherent. No live system change was recorded. |
| APPEAR-02 | N/O | Only Multicolor was captured. |
| APPEAR-03 | N/O | Light, Dark and Show Borders were captured. Increase Contrast and Reduce Transparency were not. |
| APPEAR-04 | **Fail** | **Major; owner-decided.** Dark Settings selected label is 1.68–1.74:1 on all six panes, below the guide’s 2.5:1 floor: dark `27`–`32`. Also Light "No Chapters" body at 3.86:1, below 4.5:1: light `25`, `25b`. |
| APPEAR-05 | N/O | Reduce Motion is read in source. No reduced-motion run. |
| APPEAR-06 | Pass | Glass is limited to toolbar controls and the player: `03`, `17`. |
| APPEAR-07 | Pass | Regular glass, no stacking, sparse color: `03`, source. |
| APPEAR-08 | N/O | No content scrolled beneath the toolbar or player was captured. |
| APPEAR-09 | Pass | Consistent SF Symbols with familiar meanings: `02`, `17`, `25`. |
| APPEAR-10 | Pass | Toolbar groups, player and buttons are distinct from content: `03`, `17`. |
| APPEAR-11 | **Fail** | **Minor.** Light `45`: the toolbar says "Hide Inspector" while the Inspector is absent and the table is 957 pt wide, up from 687 in `44`. Published moves from x 886 to 1156. Dark `45` stays at 687. |
| AX-01 | Pass | 164 trees parsed: no unnamed app control. Names are specific, including row buttons. VoiceOver speech was not recorded, and two outlines have no label. |
| AX-02 | Pass | Selection has fill; states use text or symbols: `03`, `17`, `41`. |
| AX-03 | N/O | 100–200% exists in source. No enlarged frame. |
| AX-04 | N/O | Voice Control and Switch Control were not run. |
| AX-05 | N/O | No transcript or spoken-content equivalent was tested. |
| COPY-01 | Pass | Specific verbs and steady domain terms: toolbar, `21`, menus.txt. |
| COPY-02 | N/O | Source wording is plain and gives recovery steps. No error was captured. |
| COPY-03 | Pass | No Matching Episodes offers a next step (`11`); source does the same for empty Subscriptions and Views. The Timeline Inspector exception is under Clarity. |
| COPY-04 | Pass | Title case for commands, short sentence-case tooltips in source. |
| COPY-05 | N/A | No generated content. |
| CTRL-01 | Pass | Segments for modes, pop-ups for choices, switches for settings: `17`, `27`. |
| CTRL-02 | N/A | No parent and child checkbox hierarchy. |
| CTRL-03 | Pass | Labels persist beside Name and the Settings fields: `22`, `27`, `31`. Pairing uses `SecureField`. |
| CTRL-04 | Pass | Short numeric fields carry a unit (`27`). Source validates and formats per field. |
| CTRL-05 | N/O | No pressed frame. |
| CTRL-06 | Pass | More holds related commands; Play and Add stay outside it: `03`, `16`. |
| CTRL-07 | Pass | The scope shows in the field and as a token: `10`, `13`. No history is offered. |
| CTRL-08 | N/O | No long download, import or refresh was captured. |
| DATA-01 | N/O | Quit, close and failed-save paths were not run. |
| DATA-02 | N/A | No documents. |
| DATA-03 | N/A | No documents. |
| DATA-04 | N/O | One Undo ran and Redo is offered. Several steps and Redo itself were not run. |
| DATA-05 | Pass | A filtered-out result is offered as Show Restored Entries, then revealed: `44`→`45`. |
| DATA-06 | N/O | Restoration exists in source. No relaunch was captured. |
| DATA-07 | N/O | OPML panels were not captured. |
| DATA-08 | N/A | No documents. |
| DLG-01 | Pass | Source: alerts cover invalid links, permanent deletion and playback on another device. Routine edits use the status row (`41`). |
| DLG-02 | Pass | Source: short, specific alert titles and useful message text. |
| DLG-03 | Pass | Source: verb buttons with Cancel; OK only for information. |
| DLG-04 | N/O | Esc and ⌘. on destructive alerts were not run. |
| DLG-05 | Pass | Source: Delete Permanently has the destructive role and is not the default. |
| DLG-06 | N/O | The sheet is on its parent (`21`). Other windows were not tested. |
| DLG-07 | Pass | New Playlist has Cancel and Create Playlist only: `21`, `22`. |
| DLG-08 | N/O | The Add Podcasts utility window was not captured. |
| DLG-09 | N/A | No popovers found in the Mac source. |
| DRAG-01 | N/O | Drag and menu equivalents exist in source. No drag was run. |
| DRAG-02 | N/O | Copy and move rules exist in source only. |
| DRAG-03 | N/O | Drop Undo was not run. |
| DRAG-04 | N/O | Multi-row drag was not run. |
| DRAG-05 | N/O | No drag image or insertion cue captured. |
| DRAG-06 | N/O | Autoscroll was not run. |
| DRAG-07 | N/O | Inactive-window drag was not run. |
| EDIT-01 | Pass | Undo and Redo head Edit and take operation names: menus.txt, "Undo Remove from Playlist" in `41`. |
| EDIT-02 | N/O | Commands exist and dim correctly (menus.txt). Their effects were not run. |
| EDIT-03 | Pass | Standard Find submenu; ⌘F searches the Library: menus.txt, source. |
| EDIT-04 | Pass | Spelling, Substitutions, Transformations, Speech, Dictation and Emoji are present: menus.txt. |
| EDIT-05 | N/O | Copy representations exist in source. The pasteboard was not inspected. |
| EXTRA-01 | N/A | No menu bar extra. |
| EXTRA-02 | N/A | No menu bar extra. |
| EXTRA-03 | N/A | No menu bar extra. |
| EXTRA-04 | N/A | No menu bar extra. |
| FILE-01 | Pass | New View, New Playlist and Import OPML… (⌘O) head File: menus.txt, source. |
| FILE-02 | N/A | No documents. |
| FILE-03 | Pass | Close uses `performClose:`: menus.txt. |
| FILE-04 | N/A | No documents. OPML export is a Library export. |
| FILE-05 | N/A | Nothing to print. |
| FLOW-01 | Pass | List, title, status row and player hold at every step not caused by the person. `40`→`42`: table x 594, columns unchanged (measurements.csv, `tableColumn` rows). Pane swaps follow clicks. Light `45` is counted under APPEAR-11. |
| FLOW-02 | Pass | Search keeps focus through the late Undo: `42`, `44`, `45` (`search_focus`, driver assertion). Observed at 1180 only. |
| FLOW-03 | Pass | "Inflation" is intact after the delayed Undo completes, both appearances: `42`→`44`. Observed at 1180 only. |
| FLOW-04 | N/O | Undo is in view at 1180 (`41`, y 246). No edit was captured at 760, the width this check names. |
| FLOW-05 | Pass | Table, Inspector and Now Playing panes share top edges: `03`, `17`, `25`, `26`. |
| FLOW-06 | Pass | Empty sections show an empty state: `11`, `25`. Nothing disappears on typing. |
| FLOW-07 | Pass | Play, Add and More stay in one toolbar group at each width: `16`, `t11`, `m11`. The mode picker moves between widths, which the rule allows. |
| FMT-01 | N/A | No formatted-text editing. |
| FMT-02 | N/A | → FMT-01. |
| FOOT-01 | N/O | No size, launch or idle baseline. |
| FOOT-02 | N/O | No scroll hitch or main-thread trace. |
| HELP-01 | N/O | Help is last and source holds real documentation. The window and ⌘? were not run. |
| HELP-02 | N/O | Menu search was not captured. |
| KEY-01 | N/O | Arrow keys and shortcuts ran. A complete Full Keyboard Access pass did not. |
| KEY-02 | Pass | Source keeps ⌘N, ⌘O, ⌘F, ⌘Z, ⌘,, ⌘W and ⌘Q in their usual roles. |
| KEY-03 | Pass | Frequent commands have shortcuts and Help lists them. The set relies on many ⌥⌘ pairs. |
| KEY-04 | N/O | New Playlist focuses Name (`21`, `22`). Tab and Shift-Tab order was not recorded. |
| KEY-05 | Pass | Source notation uses ⌃⌥⇧⌘ order; menus are native. |
| KEY-06 | N/O | No international layout run. |
| KEY-07 | N/O | Page Up/Down, Home and End were not run. |
| KEY-08 | Pass | Source: Help lists the shortcuts and explains when Space keeps its text meaning (`ConnectionViews.swift:117`). Window not captured. |
| LIST-01 | Pass | Flat tables for Episodes and Entries: `02`, `17`. |
| LIST-02 | Pass | Short noun headings in title case: `02`, `17`, `19`. |
| LIST-03 | N/A | The app does not offer column sorting. Columns resize in source. |
| LIST-04 | Pass | Rows stay trackable and titles keep both ends with a middle ellipsis: `03`, `m03`. Width is criticized under Hierarchy. |
| LIST-05 | N/O | Sidebar sections collapse in source. Persistence was not run. |
| LIST-06 | Pass | Selected rows stay highlighted; pop-ups show the chosen value: `03`, `28`. |
| LIST-07 | Pass | Click and Down Arrow run in `03`, `09`. Type-select, Return and double-click are in `NativeEpisodeTable.swift`. |
| MENU-01 | Pass | System order with domain menus between View and Window: menus.txt. |
| MENU-02 | Pass | Toolbar, row, player and context commands match menu items: menus.txt against source. |
| MENU-03 | Pass | Unavailable items stay and dim; Show/Hide titles reflect state: menus.txt. |
| MENU-04 | Pass | Concise title-case verbs with ellipses: menus.txt. |
| MENU-05 | Pass | App menus use one submenu level: menus.txt. File, Playlist and Window contain a doubled separator. |
| MENU-06 | N/O | The export does not expose modifiers. |
| PTR-01 | Pass | Source builds a target-specific menu and omits irrelevant items (`EpisodeEditingViews.swift:70–160`). No open menu was captured. |
| PTR-02 | Pass | Source: two groups, shortcuts omitted. |
| PTR-03 | N/O | Pointer shapes and gestures were not recorded. |
| PTR-04 | Pass | Source: specific `.help` text on toolbar, row, player and Inspector buttons. No tooltip was captured. |
| PTR-05 | N/O | Source targets the clicked row and keeps the selection. It opens the menu with `popUp`, so the row outline may be missing. |
| RESP-01 | N/O | Measured only in a loaded VM, not on audience-like hardware. All p75 values exceed 200 ms. See Flows. |
| RESP-02 | N/O | No per-keystroke or hitch measurements. |
| SET-01 | Pass | App options in Settings; View and Playlist options stay with their objects: `27`–`32`, toolbar. |
| SET-02 | Pass | Theme offers System, Light, Dark with System as the default: `LibrarySettingsScreens.swift:169–173`; `29`. |
| SET-03 | Pass | Fixed pane toolbar, size follows the pane, controls dimmed: `27`–`32`. |
| SET-04 | N/O | Titles match panes. Reopening to the last pane was not run. |
| SET-05 | Pass | No commit button for ordinary options; captions state scope: `27`–`29`. |
| SET-06 | N/O | No relaunch. |
| SIDE-01 | Pass | Leading and visible at opening: `01`. |
| SIDE-02 | Pass | Section and item only: `01`. |
| SIDE-03 | Pass | Toolbar, View menu and shortcuts for both panes: `04`, `08`, `m04`. |
| SIDE-04 | Pass | The active View or Playlist stays selected: `02`, `16`, `20`. |
| SIDE-05 | Pass | Thin divider visible: `03`, `m03`. |
| SIDE-06 | N/O | System sidebar size was not changed. |
| START-01 | N/O | Launch time and loading were not recorded. |
| START-02 | N/O | Getting Started can be hidden and reopened in source. A later launch was not run. |
| START-03 | N/O | Help was not captured in use. |
| START-04 | N/A | No Mac permission request found in source. |
| START-05 | N/A | → START-04. |
| START-06 | Pass | Source: a Library can run on this Mac, or pair with a server; no account. |
| START-07 | N/A | No account creation. |
| SYS-01 | Pass | Source defines App Intents and App Shortcuts; `32` leads to Shortcuts. Not run in Shortcuts. |
| SYS-02 | N/O | The provider exists in source. Registration was not verifiable. |
| SYS-03 | N/O | `podlist://` links exist in source. None was opened. |
| SYS-04 | Pass | Source uses the system share interface; Share Episode… and Share Podcast… are in the menus. |
| SYS-05 | N/O | Spotlight is release-only by decision and this is a debug build. |
| SYS-06 | N/O | No extension or browser handoff evidence. |
| SYS-07 | N/A | No meaningful Dock state. |
| TEXT-01 | N/O | Cocoa bindings were not run. |
| TEXT-02 | N/O | Substitutions and spelling were not run in a field. |
| TOOL-01 | Pass | Navigation and title lead; actions, search and Inspector trail: `02`, `17`. |
| TOOL-02 | Pass | At 760 and 960 essentials remain and search narrows: `m02`, `t02`. |
| TOOL-03 | Pass | Mode picker, Entry actions, and search with Inspector: `17`. |
| TOOL-04 | Pass | Borderless standard symbols: `02`, `17`. |
| TOOL-05 | Pass | Frame controls are toolbar items: `02`, `17`. |
| TOOL-06 | Pass | The sidebar and Inspector have toolbar, menu and shortcut routes back: `04`, `08`, menus.txt. The toolbar is not customizable by decision. |
| TYPE-01 | Pass | 13 pt body and system styles, with captions at 10 pt or more: `03`, `27`, source. |
| TYPE-02 | Pass | San Francisco, Regular to Bold: all frames. |
| TYPE-03 | Pass | System font for body and captions: `03`, `27`. |
| TYPE-04 | **Fail** | **Major.** The custom + and − buttons on Sleep and Speed are 32×17 pt, with a hit shape set to that size, below the 20×20 minimum: `m01` "Add 5 minutes" and "Remove 5 minutes"; `PlayerViews.swift:378–391`. |
| TYPE-05 | N/O | Text Size above 100% was not captured. |
| TYPE-06 | N/O | Show Notes in the fixture are one line. Some Settings captions run about 100–115 characters (`28`, `32`). |
| TYPE-07 | Pass | No long all-caps text; underline only on links. |
| TYPE-08 | Pass | Curly apostrophes, real ellipses and minus signs: `32`, `21`, player time. |
| VIEW-01 | Pass | Sidebar, Inspector, text size and full screen: menus.txt. |
| VIEW-02 | Pass | "Hide Sidebar" and "Show Inspector" match state: menus.txt. |
| WIN-01 | Pass | Standard controls on the main window; Settings dims minimize and zoom: `01`, `27`. |
| WIN-02 | N/O | No inactive Library window was captured. |
| WIN-03 | Pass | 760, 960 and 1180 show no overlap or lost control: m, t and main sequences. Titles truncate rather than clip. |
| WIN-04 | Pass | Titles name the View, Playlist or pane: `02`, `16`, `28`. |
| WIN-05 | Pass | The bar holds only playback; its commands are in Controls; the subtitle reads "Playback stopped" on error; source adds scroll clearance (`PlayerViews.swift:26`). The error and last-row states were not captured. |
| WIN-06 | N/O | Full screen was not run. |
| WIN-07 | Pass | Open in New Window is in File: menus.txt. |
| WIN-08 | Pass | New Window is in File; details stay in the Inspector: menus.txt, `03`. |
| WIN-09 | N/O | Title bar drag and double-click were not run. |
| WIN-10 | N/O | No live resize recording. |
| WMENU-01 | Pass | Minimize, Zoom and Bring All to Front: menus.txt. |
| WMENU-02 | N/O | Zoom was not run. |
| WMENU-03 | N/O | Only one Library window was open. |

## Scores

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | **7.3** | Strong. System type, clear weight steps and readable captions (`03`, `27`). Titles are cut to very few characters beside an open Inspector (`m03`). Enlarged text is unobserved. | hierarchy, accessibility |
| Hierarchy | **7.0** | Low Strong. Sidebar, list, Inspector and player have clear roles. Metadata keeps its width while titles shrink to 132 pt at 1180 and 81 pt at 760 (`03`, `m03`). | hierarchy, content-first |
| Spacing & density | **6.9** | 7.1 before the TYPE-04 cap. Good Mac density and steady rows. The step buttons are too short, the Inspector has about 8 pt of side padding, and Up Next indents do not share an edge (`26`). | density, accessibility |
| Color & contrast | **6.9** | 7.3 before the APPEAR-04 cap. Restrained accent; row secondary text is 6.05:1 or better and selected rows 9.17:1 or better. Dark Settings labels are 1.68–1.74:1. | color-restraint, accessibility |
| Iconography | **7.5** | Strong. Consistent SF Symbols at matching weights. All Views and each saved View share one icon (`01`, `15`). | craft, conventions |
| Consistency & polish | **7.2** (stability Light **7.3**, Dark **7.8**) | Strong. Reserved status space and close Light/Dark parity. Losses: the Light `45` transient, mismatches 1–5 and the off-center "No Chapters" state (`25`). The lower stability score sits in the Strong band, so no band limit applies. | craft, stability |
| Clarity | **7.3** | Strong. Specific commands, View rules and useful empty states. The Timeline Inspector contradicts the selection (`m12`), and dimmed Edit Download Rules… gives no reason. | plain-language, feedback |
| Interaction & feedback | **7.3** (partial) | Strong on what ran: focus, scoped Undo and typing during a late result (`40`–`45`). Full Keyboard Access, drags, errors and VoiceOver did not run. Slow timings hold it down. | forgiveness, feedback |
| Platform fit | **8.0** (partial) | Looks 8.3, Behaves 7.9: (8.3 + 15.8) ÷ 3. No cap applies. Signals below. | conventions |
| **Overall** | **7.3** | Strong. A coherent Mac app with a distinct player and Playlist model. Cap: lowest category 6.9 + 2.0 = 8.9, not reached. | character |

**Comparison:** the guide's Opus grades give Mimestream 7.4 overall, Things 7.7 and BBEdit 6.9. PodList is close to Mimestream in structure and native behavior. It shows less of each title at narrow widths and has more loose ends in secondary states.

### Platform signals

| Signal | Verdict | Signal | Verdict |
|---|---|---|---|
| L1 Window frame | Native | B1 Menu bar | Native |
| L2 Type | Native | B2 Settings | Native |
| L3 Controls | Native, with adapted player pills | B3 Shortcuts | Native, from source |
| L4 Menus | N/O, none captured open | B4 Text | N/O; menus present |
| L5 Shortcut notation | Native, from source | B5 Keyboard and lists | Native where run |
| L6 Sidebar and selection | Native with brand accent | B6 Context menus | Adapted, from source |
| L7 Symbols | Native | B7 Windows and state | Commands Native; restoration N/O |
| L8 Settings | Native; Dark label fails contrast | B8 Drag and drop | N/O; implemented |
| L9 Density | Native; step buttons too short | B9 System integration | Native, from source |
| L10 Materials and era | Native bars, adapted player | B10 Undo and help | Undo Native; Help N/O |
| L11 Appearance | Native; System is the default | B11 Footprint | N/O |

### Observed behavior, risks and preferences

**Observed**

- Titles become hard to tell apart when the Inspector is open. At 760 "Who sets the price of rice?" has 81 pt, while Published keeps 127 and Length 89.
- Typing and focus survive a delayed Undo.
- Accessible names are complete and specific.

**Implementation risks**

- Response times may fail on a physical Mac.
- The context menu may not outline the clicked row (PTR-05).
- The step buttons are transparent until hover, so keyboard focus could land on something invisible. Speed and Sleep also have menu commands and an adjustable accessibility action.
- Player legibility over dense or bright scrolling content was not tested.

**Preferences, not scored as failures**

- The Podcast name repeats on every row of its own page.
- Automation puts captions in separate rows, unlike the other Settings panes.
- The Help pane has only three buttons.

## Next step

**Priority: TYPE-04, the Sleep and Speed step buttons.** No blocker failed. Spacing and Color & contrast tie as the lowest categories, each with a major failure. The guide skips owner-decided items, which leaves TYPE-04.

- **Element:** the + and − buttons above and below the Sleep and Speed pills.
- **Root cause:** the player fits three stacked controls into 66 pt. Each step button gets a fixed 17 pt frame, and its hit shape is set to the same size (`PlayerViews.swift:378–391`).
- **Nearest pattern:** the guide notes that small system controls have hit regions larger than their visible bezels. These custom buttons do not.

| Candidate | Measurable outcome | Tradeoff | Categories | Character kept |
|---|---|---|---|---|
| **1. Extend each hit shape 3 pt outward,** away from the pill. Leave glyphs, pills and the bar unchanged. *Preferred.* | Both buttons accept clicks across 32×20 pt or more at 100%. The bar stays 86 pt and the pills 80×27. | The target exceeds the visible hover area by 3 pt. Check that it does not catch clicks meant for the bar behind it. | Spacing up; Interaction may rise | Player unchanged |
| **2. Make each step row 20 pt** and the stack 71 pt. | 32×20 pt frames in the accessibility tree. | Uses 5 pt more height. If the 86 pt bar grew, list clearance would change. | Spacing up; Consistency at risk | Same pills and hover behavior |

**Reasons to leave it as it is:** clicking the pill already cycles each value, and the Controls menu has every step. The controls are secondary, so this is a small ergonomic fault that the checklist rates as major. Fixing it removes the Spacing cap, but Overall would barely move.

**A larger gain for the main task:** protect Episode titles when the Inspector is open. The 200 pt minimum in `EpisodeTableLayout.swift:17` includes artwork, gaps and row buttons, so the text itself gets as little as 81 pt. It fails no check, so the guide's order does not select it.

The Dark Settings accent remains an owner decision. I record its cap and do not propose changing it.
