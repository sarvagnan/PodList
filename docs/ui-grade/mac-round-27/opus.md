## Calibration

Scored from the two images before reading the guide's grades or opening any PodList image.

| Image | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity |
|---|---|---|---|---|---|---|---|
| Things, 02-project-headings | 9.2 | 9.2 | 9.3 | 8.7 | 8.9 | 9.1 | 9.0 |
| BBEdit, 30-settings-menus-and-shortcuts | 7.2 | 6.9 | 7.1 | 7.6 | 7.0 | 6.7 | 7.6 |

# PodList for Mac, round 27

**Overall 7.3.** Coverage: 70% (pass 99 · fail 4 · N/O 45 · N/A 21). No blockers. Two major failures: response time (RESP-01) and text contrast (APPEAR-04).

My calibration means are 9.06 for Things and 7.16 for BBEdit. The guide's Opus averages are 8.64 and 6.73, so I score about 0.4 high against them. I haven't adjusted the scores below.

**Independence.** I used only the frozen evidence and the local guide. Startup messages showed me part of a project memory list (Android, deployment and process notes, and one line naming a "Sol" grading setup) and a git status naming `UI-GRADE.md` and changed source files. I saw no PodList grade and opened no other report, issue or history.

## 1. Frame

- **Target:** current Mac app. The build uses the macOS 27 look: Xcode 27.2, SwiftPM debug, on macOS 27.2 (26B123).
- **Task:** find Episodes, manage Playlists and control playback while browsing.
- **Evidence:** 75 PodList PNGs opened (47 Light, 23 Dark, 5 Show Borders) of 178. I read 7 accessibility trees closely and checked all 178 by script for control names and sizes. I also used `anchors.csv`, `timings.csv`, `menus.txt`, the test results and the frozen source.
- **Widths:** 1180 × 760 pt at opening, 960 × 1080 tiled (`t` frames), 760 × 552 minimum (`m` frames). Settings is 640 pt wide.
- **Appearance:** Light and Dark set in the app; Show Borders in both. Full keyboard UI was on. Increase Contrast, Reduce Transparency and VoiceOver speech weren't recorded.
- **Nearest exemplars:** Apple Podcasts and Music for the player and sidebar, Mimestream for the list and Inspector.
- **Signature elements:** the bottom glass player; ordered Playlists whose Entries keep their own Position; the status row with named Undo; the Inspector that follows selection; the blue brand accent.

## 2. Flows

### What was recorded

| Flow | Frames | Result |
|---|---|---|
| Browse, select, hide the Inspector, leave, return, reselect, Down Arrow | 01–09, t, m | The Inspector stays hidden on return, and opens on a click or arrow key, as the owner wants |
| Filter a list, clear it, search the Library | 10–13, m02b, m02c | Scope tokens show; the query stays; an empty result offers a way out |
| Playlist tabs, another Playlist, New Playlist | 16–22 | The Name field has focus; the sheet has Cancel and Create |
| Podcast page, Now Playing, Up Next | 23–26b | Now Playing covers the content; its bar moves up by 602 pt at the opening size |
| Remove an Entry, select another, Undo with a delayed completion while typing | 40–45b | Nothing in the table moved, typing survived, and the restored Entry was found in one click |

Dark and both Show Borders runs passed. The Light run failed one check: a five-second wait at m02b for the compact filter to keep "rice". The value was "rice" and the PNG looks right.

**Stability.** From 40 to 45b the table, sidebar, Inspector, player and title moved 0.0 pt (`anchors.csv`). The status text moved up 4.5 pt when the Undo button appeared. Between lists, the toolbar action group moves by up to 38 pt and Library Search starts its table 28 pt lower; both follow the listener's own navigation.

### Response times

Input to the first frame of the result, p75 / maximum in ms, five of five samples each (`timings.csv`).

| Task | Light | Dark | 200 ms limit |
|---|---|---|---|
| Sidebar → Episode list | 860.7 / 2972.2 | 1072.7 / 2950.6 | over |
| Select → Inspector opens | 435.0 / 1646.3 | 386.5 / 480.6 | over |
| Select → Inspector already open | 227.0 / 426.9 | 293.2 / 340.7 | over |
| ⇧⌘N → New Playlist sheet | 828.3 / 1512.3 | 586.1 / 1076.6 | over |
| ⇧⌘N → Name field has focus | 199.2 / 362.5 | 128.5 / 498.9 | within |
| ⌘, → Settings | 462.8 / 10972.7 | 293.1 / 1141.7 | over |
| Last letter of "rice" → filtered list | 492.7 / 1294.4 | 284.3 / 734.4 | over |

**Limits.** These come from a debug build in a VirtualMac2,1 guest (4 CPUs, 8 GiB) on a busy host, with a local demo server. Five samples make p75 the fourth-slowest value. An earlier acknowledgment, such as a highlighted row, wasn't timed. They show what this build did, not what listeners get.

### Cross-screen inventory

"Not seen" means the state wasn't captured.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Help |
|---|---|---|---|---|---|---|---|---|
| Subscriptions | "Up to date" | Not seen | None | Status row, not seen in use | Not seen | None | Open a podcast; Edit Download Rules… | None |
| View | "Up to date" | Not seen | None | Status row, not seen in use | "No Matching Episodes" with Clear Search | None | Play in toolbar | Rule summary under the title |
| Playlist | List changes, plus status text | Not seen | None | Named Undo and Redo, top right | Not seen | None | Play in toolbar | None |
| History, Timeline | – | Not seen | None | – | Message with an action | None | Play This Playlist | Text in the empty state |
| Library Search | Result count | Not seen | None | – | Not seen | None | Search field | Scope token |
| Podcast page | Button state | Not seen | Second click to Unsubscribe | In source | – | None | Subscribed button in the page | Tooltips |
| Now Playing | Player state | Not seen | None | – | "No Chapters", no action | Covers the content | Play in the bar and in Details | Tooltips |
| New Playlist | Sheet closes | Not seen | None | In source | – | Sheet | Create, bottom trailing | None |
| Settings | Applies live | Not seen | None | – | – | None | Per pane | Row explanations, Help pane |

**Mismatches**
- "1 selected" appears in a View's subtitle but not a Playlist's (46 and 40).
- Playlist tabs are neutral in the wide toolbar but filled with the accent in the content at 960 and 760 pt.
- The sidebar says "All Views"; the window says "Views".
- The main action is in the toolbar on lists, in the page on a Podcast, and twice in Now Playing Details.
- Most empty states use the app's readable gray and offer an action. "No Chapters" does neither.

## 3. Checklist

Coverage: 70% (pass 99 · fail 4 · N/O 45 · N/A 21). All 169 IDs appear once. N/A rows give the missing feature as the reason. "Source" marks a verdict from the frozen code, not a recorded action. No failure depends on another, so none is marked "→ parent".

| ID | Verdict | Severity | Evidence |
|---|---|---|---|
| APP-01 | pass | – | About PodList leads the app menu |
| APP-02 | pass | – | Settings… opens a separate Settings window at ⌘, (27) |
| APP-03 | N/O | – | A 24 pt gap in the menu dump is probably Services; no service was run |
| APP-04 | pass | – | Hide, Hide Others, Show All and Quit in order |
| APPEAR-01 | pass | – | Light and Dark are coherent across 80 pairs each; System is the default. A live switch wasn't recorded |
| APPEAR-02 | pass | – | Brand accent under Multicolor; the source follows a chosen system accent. See the Show Borders mismatch below |
| APPEAR-03 | N/O | – | Show Borders is recorded; Increase Contrast and Reduce Transparency aren't |
| APPEAR-04 | fail | major | Selected Settings pane label in Dark 1.73:1 (27–32); Light toolbar subtitle 3.95:1 on every list; Light "No Chapters" text 3.86:1 (25) |
| APPEAR-05 | pass | – | Source: Reduce Motion is honored for Now Playing and search expansion |
| APPEAR-06 | pass | – | Glass is on the player, toolbar and Inspector controls, not on lists |
| APPEAR-07 | pass | – | `MacGlass.swift` uses regular glass, with an opaque bordered fallback |
| APPEAR-08 | pass | – | System toolbar and sidebar material; rows fade under the title bar |
| APPEAR-09 | fail | minor | The sidebar speaker marks the Active Playlist even while paused, where a speaker usually means sound is playing (every sidebar frame) |
| APPEAR-10 | pass | – | Bars, capsules and dividers separate controls from lists |
| APPEAR-11 | N/O | – | Transitions weren't sampled |
| AX-01 | pass | – | Every button, menu button, field and slider wider than 11 pt has a name in all 178 trees. Defect: the Position slider's value is raw seconds. VoiceOver speech wasn't recorded |
| AX-02 | pass | – | State is in words; selection, Current Entry and status add shape or text |
| AX-03 | pass | – | `MacTextSize.swift`: 100–200% through View, Bigger and Smaller. Enlarged layouts weren't captured |
| AX-04 | N/O | – | Voice Control and Switch Control weren't tested |
| AX-05 | pass | – | Playback never starts by itself, and its state and time are visible |
| COPY-01 | pass | – | Specific verbs and steady domain terms |
| COPY-02 | N/O | – | No error was captured |
| COPY-03 | pass | – | No History offers Play This Playlist (18); an empty filter offers a way out (11) |
| COPY-04 | fail | minor | Settings labels mix cases: "Server Address" with "Pairing code or link", "Enable MCP Server" with "Normalize volume". Tooltips mix "Next Chapter" with "Play this chapter" |
| COPY-05 | N/A | – | No generated content |
| CTRL-01 | pass | – | Checkboxes, pop-ups, sliders and segments suit their choices (27–32) |
| CTRL-02 | N/A | – | No checkbox hierarchy |
| CTRL-03 | pass | – | Name and pairing fields keep labels; the pairing code is secure |
| CTRL-04 | N/O | – | Invalid input wasn't captured |
| CTRL-05 | N/O | – | Pressed states weren't captured |
| CTRL-06 | pass | – | More holds related Episode commands; Play and Add stay outside |
| CTRL-07 | pass | – | Search tokens show List or Library scope (10, 13) |
| CTRL-08 | N/O | – | No long download, import or refresh captured |
| DATA-01 | N/O | – | Quitting or closing mid-edit wasn't recorded |
| DATA-02 | N/A | – | No documents |
| DATA-03 | N/A | – | No documents |
| DATA-04 | pass | – | Undo and Redo of an Entry removal recorded (41–45), with ⌘Z and ⇧⌘Z |
| DATA-05 | pass | – | 45: the restored Entry is selected and in view |
| DATA-06 | N/O | – | Restoration is in the source; the captures ignore saved window state |
| DATA-07 | N/O | – | OPML dialogs weren't captured |
| DATA-08 | N/A | – | Not a document app |
| DLG-01 | pass | – | Source: alerts only for a bad link, Library recovery and permanent deletion; other edits use the status row |
| DLG-02 | pass | – | Source: "Delete “…” Permanently?" names what goes and what stays |
| DLG-03 | pass | – | Source: one verb plus Cancel; OK only for the bad-link notice |
| DLG-04 | pass | – | Source: Cancel role on each destructive dialog; the New Playlist sheet closes on cancel (m15) |
| DLG-05 | pass | – | Source: permanent deletion uses the destructive role |
| DLG-06 | pass | – | New Playlist is one window sheet (22). Other-window use wasn't tested |
| DLG-07 | pass | – | Cancel and Create (22) |
| DLG-08 | N/A | – | The Inspector is a pane; there are no floating panels |
| DLG-09 | N/A | – | No popovers in the source; timer and speed are menus |
| DRAG-01 | pass | – | Source: native table drag and drop, with Add, Move Up and Move Down as alternatives |
| DRAG-02 | pass | – | Source: move within a list, copy across lists, Option read at drop |
| DRAG-03 | pass | – | Source: drops use the same undoable edits |
| DRAG-04 | N/O | – | No multi-item transfer recorded |
| DRAG-05 | N/O | – | No drag recorded |
| DRAG-06 | N/O | – | No drag recorded |
| DRAG-07 | N/O | – | No drag recorded |
| EDIT-01 | pass | – | 41, 45 and Edit: "Undo Remove from Playlist", "Redo Remove from Playlist" |
| EDIT-02 | pass | – | Cut to Select All present; `EpisodePasteboardProviders.swift` copies the selection |
| EDIT-03 | pass | – | Standard Find submenu, dimmed when it doesn't apply; ⌘F is an object search |
| EDIT-04 | pass | – | Spelling, Substitutions, Transformations, Speech, Dictation and Emoji present |
| EDIT-05 | pass | – | Source: ⌘C supplies the Episode title and share URL |
| EXTRA-01 | N/A | – | No menu bar extra |
| EXTRA-02 | N/A | – | No menu bar extra |
| EXTRA-03 | N/A | – | No menu bar extra |
| EXTRA-04 | N/A | – | Not a quick-access utility |
| FILE-01 | pass | – | New Window, New View…, New Playlist… and Import at ⌘O |
| FILE-02 | N/A | – | Not a document app |
| FILE-03 | pass | – | Close and Close All in File |
| FILE-04 | N/A | – | No documents to duplicate |
| FILE-05 | N/A | – | Printing isn't part of the task |
| FLOW-01 | pass | – | `anchors.csv`: table, sidebar, Inspector, player and title moved 0.0 pt across 40 → 41 → 42 → 44 → 45 → 45b. Only the status group moved, 4.5 pt up when Undo appeared. Other shifts follow navigation or a pane swap |
| FLOW-02 | pass | – | 42 → 44: the query and field focus stayed through the delayed Undo; the driver checks focus just before 44 |
| FLOW-03 | pass | – | 42 → 44: "Inflation" was typed while Undo was held, and it survived the completion |
| FLOW-04 | N/O | – | Undo, Redo and Show Restored Entries are in view at 1180 pt (41, 44, 45). No edit was recorded at 960 or 760 pt |
| FLOW-05 | pass | – | 25, 26: Chapters or Details and Up Next share one panel, top edge and height |
| FLOW-06 | pass | – | 11, 18, 19, 25: empty areas have a message; none disappears when typing starts |
| FLOW-07 | pass | – | Play leads the toolbar action group on Views and Playlists; Create sits bottom trailing in the sheet (22) |
| FMT-01 | N/A | – | No formatted-text editing |
| FMT-02 | N/A | – | No formatted-text editing |
| FOOT-01 | N/O | – | No size, launch or idle measurements |
| FOOT-02 | N/O | – | No hang or hitch trace; long maximums suggest a check |
| HELP-01 | pass | – | PodList Help opens task help written for this app (`PodListHelp`) |
| HELP-02 | N/O | – | Help search wasn't run |
| KEY-01 | N/O | – | Arrows, typing, Escape and shortcuts were driven. No keyboard-only pass through every view |
| KEY-02 | pass | – | `KeyboardShortcuts.swift`: standard bindings keep their meanings; ⌘F searches the Library |
| KEY-03 | pass | – | Shortcuts for play, queue, star, played, Inspector and Now Playing, all in menus. Download has none |
| KEY-04 | N/O | – | The Name field takes focus (22) and focus rings show (dark m16). Tab and Shift-Tab order wasn't recorded |
| KEY-05 | pass | – | Help and tooltips in the source use ⌃⌥⇧⌘ order and system glyphs |
| KEY-06 | N/O | – | No international layout tested |
| KEY-07 | N/O | – | No Page Up, Page Down, Home or End recording |
| KEY-08 | pass | – | `PodListHelp`: shortcut table, including when Space plays and when it types |
| LIST-01 | pass | – | Flat Episodes and Entries use a table |
| LIST-02 | pass | – | Episode, Entry, Published, Position, Length, State |
| LIST-03 | N/A | – | Column sorting isn't offered |
| LIST-04 | pass | – | 43 pt rows; titles truncate in the middle |
| LIST-05 | N/O | – | Collapsed sections are stored in the source; expansion wasn't recorded |
| LIST-06 | pass | – | Sidebar selection stays; menus mark the current choice (25a) |
| LIST-07 | pass | – | Click and arrows drive selection (03, 09); source adds type-select and Return to play |
| MENU-01 | pass | – | `menus.txt`: PodList, File, Edit, View, app menus, Window, Help |
| MENU-02 | pass | – | Row, toolbar, Inspector, player and Podcast page commands have menu items, including Copy Feed Address, Edit Download Rules… and Subscribe/Unsubscribe |
| MENU-03 | pass | – | Unavailable items stay and dim; Hide Sidebar and Show Inspector follow state |
| MENU-04 | pass | – | Title-style verbs, with ellipses where input follows |
| MENU-05 | pass | – | One submenu level at most |
| MENU-06 | pass | – | Only system alternates such as Close All, each with one modifier |
| PTR-01 | pass | – | `EpisodeTableContextMenu.swift`: row commands, with unavailable downloads omitted |
| PTR-02 | pass | – | Source: about three groups, no shortcut glyphs |
| PTR-03 | N/O | – | Pointer shapes weren't recorded |
| PTR-04 | pass | – | Icon buttons have specific tooltips in the source |
| PTR-05 | N/O | – | Secondary-clicking an unselected row wasn't recorded |
| RESP-01 | fail | major | Six of seven recorded results exceed 200 ms p75 in both appearances (227.0–1072.7 ms). See the measurement limits |
| RESP-02 | N/O | – | Per-character and scroll latency weren't measured |
| SET-01 | pass | – | App options in Settings; Playlist, View and Subscription options stay with their items |
| SET-02 | pass | – | Theme offers System, Light and Dark, with System as default |
| SET-03 | pass | – | Pane toolbar stays visible, height follows the pane, minimize and zoom are dimmed (27–32) |
| SET-04 | pass | – | Titles match panes; the pane is stored in `ConnectionViews.swift`. Reopening wasn't recorded |
| SET-05 | pass | – | No Save step on ordinary settings |
| SET-06 | N/O | – | Relaunch wasn't recorded |
| SIDE-01 | pass | – | Leading and visible at launch (01) |
| SIDE-02 | pass | – | One level inside three sections |
| SIDE-03 | pass | – | Toolbar button, View item and shortcut for both side panes |
| SIDE-04 | pass | – | The current list stays highlighted in every navigation frame |
| SIDE-05 | pass | – | Thin dividers between panes; splitters in the trees |
| SIDE-06 | N/O | – | The system sidebar-size setting wasn't varied |
| START-01 | N/O | – | Launch wasn't recorded |
| START-02 | N/O | – | Getting Started wasn't captured |
| START-03 | pass | – | Help covers current tasks and opens from Help and Settings |
| START-04 | N/A | – | No Mac permission request found in the source |
| START-05 | N/A | – | No permission request |
| START-06 | N/O | – | Welcome and pairing weren't captured |
| START-07 | N/A | – | No account creation |
| SYS-01 | pass | – | Source: App Intents and App Shortcuts for playback and Playlists |
| SYS-02 | N/O | – | An "Add to PodList" provider is in the source; registration can't be confirmed |
| SYS-03 | pass | – | Source: `podlist://` links with Copy PodList Link commands |
| SYS-04 | pass | – | System share picker from the Inspector, Podcast page and row menu |
| SYS-05 | N/O | – | Spotlight indexing is release-only by owner decision, and this is a debug build |
| SYS-06 | N/O | – | Receiving shared links wasn't recorded |
| SYS-07 | N/A | – | Nothing in the task needs a Dock badge |
| TEXT-01 | N/O | – | Cocoa bindings weren't exercised |
| TEXT-02 | N/O | – | Substitutions and spelling weren't exercised |
| TOOL-01 | pass | – | Sidebar and title leading, actions central, search and Inspector trailing |
| TOOL-02 | pass | – | At 960 and 760 pt the Playlist tabs move into the content; Inspector stays trailing |
| TOOL-03 | pass | – | Text tabs and symbol actions sit in separate capsules (16) |
| TOOL-04 | pass | – | Borderless symbols; no competing prominent action |
| TOOL-05 | pass | – | Toolbar items only in the window frame |
| TOOL-06 | pass | – | The toolbar is non-customizable by owner decision, so Customize Toolbar doesn't apply. Actions have tooltips and menu items |
| TYPE-01 | pass | – | About 13 pt body and 11 pt secondary, with bold headings |
| TYPE-02 | pass | – | One family, Regular to Bold |
| TYPE-03 | pass | – | System font throughout |
| TYPE-04 | pass | – | Row buttons about 29.5 × 26 pt, Inspector buttons 28 × 28, player Play 46 × 46. Risk: toolbar More reports 23 × 17 |
| TYPE-05 | N/O | – | Leading is fine; enlarged text wasn't captured |
| TYPE-06 | N/O | – | Demo Show Notes run one or two lines, too short to judge measure |
| TYPE-07 | pass | – | No long all-caps text; underline isn't used for emphasis |
| TYPE-08 | pass | – | Curly quotes, … and – in the app's own text |
| VIEW-01 | pass | – | View has panes, text size and Full Screen |
| VIEW-02 | pass | – | Hide Sidebar / Show Inspector match the state in `screens.csv` |
| WIN-01 | pass | – | Standard close, minimize and zoom on the main window |
| WIN-02 | N/O | – | No inactive-window capture; gray list selection when focus moves is right (45) |
| WIN-03 | pass | – | Panes swap at 760 and 960 pt with no overlap. Defect: Details opens scrolled about 11 pt at 760 × 552, cutting its title (m16) |
| WIN-04 | pass | – | Titles name the list. Slip: "All Views" opens "Views" |
| WIN-05 | pass | – | The playback bar holds only playback; its actions are in Controls; lists and Inspector scroll clear |
| WIN-06 | N/O | – | Full screen wasn't captured |
| WIN-07 | pass | – | Open in New Window in File |
| WIN-08 | pass | – | New Window (⌥⇧⌘N); the Inspector keeps the list visible at the opening size |
| WIN-09 | N/O | – | Title-bar dragging and double-click weren't recorded |
| WIN-10 | N/O | – | Live resize wasn't recorded |
| WMENU-01 | pass | – | Minimize, Zoom and system tiling present |
| WMENU-02 | N/O | – | Zoom wasn't run |
| WMENU-03 | N/O | – | Only one content window was open, so order can't be judged |

## 4. Scores

| Category | Score | Why | Cap |
|---|---|---|---|
| Typography | **7.6** | Mac sizes, clear bold and gray levels, and middle truncation that keeps both ends of a title. The Inspector title is large beside its 11 pt facts. Below Things, above BBEdit. `conventions`, `hierarchy` | None |
| Visual hierarchy | **7.3** | Selection, list and player read in the right order. The 180 pt artwork pushes Play and "In Your Playlists" down, so the player covers the latter in Dark 41. The Podcast page has five buttons of equal weight. `hierarchy`, `content-first` | None |
| Spacing & layout | **7.1** | Steady rows and panes at three widths. Episode titles sit about 2 pt right of the podcast name in every artwork row (663 and 665 pt). Subscription separators start at different x positions. The Details title is cut at minimum size. `craft`, `adaptability` | None |
| Color | **6.7** | One restrained accent, matched Light and Dark structure, strong selected rows (9.17:1 and 9.96:1). Contrast fails in three places. `color-restraint`, `accessibility` | 6.9, APPEAR-04 |
| Iconography | **7.3** | One SF Symbols set at even weight, all with tooltips. The speaker shows while paused, and five Inspector actions rely on icons alone. `conventions`, `craft` | None |
| Consistency & polish | **7.2** (stability: Light 8.2, Dark 8.2) | The delayed Undo holds everything still. Small mismatches remain: tab style, "1 selected", label case, and the Podcast page's More symbol tight against its capsule. `stability`, `craft` | None |
| Clarity | **7.8** | State in words, named Undo, visible search scope, useful empty states. "Edit Download Rules…" is dimmed with no visible reason, and Up Next repeats its count and name. `plain-language`, `feedback` | None |
| Interaction | **6.8** | Broad shortcuts, menu coverage, safe Undo and native table behavior. Six of seven timed results miss the limit. `feedback`, `keyboard-efficiency`, `forgiveness` | 6.9, RESP-01 |
| Platform fit | **8.2** | Looks 8.3, Behaves 8.1; (8.3 + 2 × 8.1) ÷ 3 = 8.2. Real source list, toolbar, Settings panes, menus and system player pattern. Restoration, Services and dragging weren't seen running. `conventions` | None |
| **Overall** | **7.3** | It serves its task and would look at home on a current Mac. Response time and contrast hold it below Mimestream (7.4) and Things (7.7). The limit is 8.7, 2.0 above Color | None applied |

### Contrast, measured from pixels

| Text | Light | Dark |
|---|---|---|
| Selected Settings pane label | 7.69 | **1.73** |
| Toolbar subtitle | **3.95** | 4.73 |
| "No Chapters" text | **3.86** | 5.40 |
| Secondary text in lists | 6.29 | 6.05 |
| Current Entry and links | 6.81 | 7.66 |
| Player secondary text | 5.83 | 5.46 |

- **Settings label:** its icon is 1.45:1. The guide allows a system-drawn label as minor down to 2.5:1 in Dark, and this is below that. It conflicts with the owner's decision to keep the brand accent there. I scored it and don't propose changing the decision.
- **Toolbar subtitle:** the system draws it. Apple Mail's subtitle in the reference capture is the same gray, (128,127,128).

### Show Borders

Borders draw correctly around rows, fields, player buttons and groups. The accent splits, though: sidebar symbols and the text caret turn system blue, and the Active Playlist speaker turns black or white, while selection and row accents keep the brand blue. In regular runs all of them are brand blue.

### Implementation risks, not scored as failures

- The toolbar More button reports a 23 × 17 pt frame inside a 36 × 52 pt toolbar item. Whether the whole item responds to clicks wasn't tested.
- VoiceOver may read the Position slider as raw seconds ("754").
- Column identifiers in the Playlist table say Episode and Published while the headers say Entry and Position.
- The ⌘, maximum of 10,972.7 ms in Light may be host load or a hang. One sample can't tell.

### Preferences, not scored

- Smaller Inspector artwork would bring Play and Playlist membership higher.
- The Settings Help pane is only three buttons.

## 5. Next step

**Priority: RESP-01, time to the first visible response.**

There is no blocker, so the guide looks for a major failure in the lowest category. That is Color at 6.7. Its two majors aren't good targets: the Dark Settings label is an owner decision, and the system draws the Light subtitle. The next is RESP-01 in Interaction at 6.8. It also touches the main task on almost every step.

**Likely cause.** Partly the debug build and the loaded VM; how much is unknown. The Inspector phases point to two costs. Handling the click takes 145.6–197.5 ms at p75 before any Inspector work. Opening the pane then takes 237.4–258.7 ms to its first frame, against 63.4–93.7 ms when it is already open. The list, sheet and Settings results have no phase breakdown.

**Candidates**

1. **Measure again under listener conditions.** Use a release build on a physical Mac, at least 20 samples per task, and time the first acknowledgment (row highlight, sidebar selection) apart from the result.
   - *Outcome:* a p75 for each that can be judged against 200 ms.
   - *Tradeoff:* no visible gain by itself, but it may show that some tasks already pass.
   - *Affects:* Interaction. *Keeps:* everything.
2. **Acknowledge at once, fill in after.** Highlight the sidebar item or row and change the title in the first frame, then load the list or Inspector content.
   - *Outcome:* first response at or below 200 ms p75 for sidebar → list and select → Inspector.
   - *Tradeoff:* a brief state between old and new content; it must not flash or move the table.
   - *Affects:* Interaction, Consistency. *Keeps:* click and arrow keys opening the Inspector.
3. **Prepare the New Playlist sheet and Settings before they are asked for**, if candidate 1 still shows them over the limit.
   - *Outcome:* both visible within 200 ms p75.
   - *Tradeoff:* some memory and launch work.
   - *Affects:* Interaction, Platform fit. *Keeps:* the current sheet and panes.

**Smaller fix worth pairing:** give "No Chapters" the app's readable gray. That should take it from 3.86:1 to about 6:1 in Light. It won't lift the Color cap.

**Reasons to leave the design as it is.** The measurements can't yet separate the app from its test setup, so a redesign for speed would be premature. The layout, delayed Undo and pane behavior already work and held still under test. None of these candidates needs a change to the toolbar, player, accent or terminology.
