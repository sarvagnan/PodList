# PodList for Mac, round 26: independent review (Opus)

**Overall 7.5. Coverage 67.8%. No blockers. Three major failures: APPEAR-04 (owner-decided), RESP-01 and LIST-03.**

Guide: UI_Guidelines at `0c0e8dd`. Paths such as `light/42` are frames in `podlist-grading/mac-round-26/evidence`. Source paths are relative to `apps/apple/Sources/PodListUI` in that evidence copy.

## Calibration

I scored two guide examples before opening any PodList image.

| Example | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity | Mean |
|---|---|---|---|---|---|---|---|---|
| Things (02) | 8.4 | 8.6 | 8.7 | 7.5 | 8.1 | 8.4 | 7.9 | 8.23 |
| BBEdit (30) | 6.1 | 6.3 | 6.5 | 6.7 | 5.7 | 5.9 | 6.9 | 6.30 |

I read the guide's published calibration after fixing these numbers. Its Opus averages are 8.64 for Things (range 8.13–9.00) and 6.73 for BBEdit (range 6.10–7.29). Its Sol averages are 8.64 and 7.81. Both my means are inside the Opus range, near the low end, so these scores may run a few tenths strict. I did not adjust them.

**Advance exposure.** My startup context listed modified file names, the existence of other round directories, recent commit titles, and project memories about builds and deploys. I saw no PodList grade, finding, other review or issue record.

## Frame

- **Target:** Mac app, SwiftUI with AppKit tables, judged against the Mac checklist.
- **Era:** current. SwiftPM debug build with the tour flag, Xcode 27.2, macOS 27.2 (26B123).
- **Primary task:** find an Episode, put it in a Playlist in the right order, and play it.
- **Posture and audience:** a main window kept open for listening and triage, used by people who manage many Podcasts by hand.
- **Settings:** Light and Dark, Multicolor accent, default text size, plus Show Borders in both appearances. Local demo Library.
- **Nearest exemplars:** Apple's Podcasts and Music for the sidebar and player; Things for restraint in lists.

**Evidence examined**

- 178 screenshot and tree pairs: 80 Light, 80 Dark, 9 Show Borders Light, 9 Show Borders Dark.
- **Screenshots:** I looked at 175 of 178, mostly on contact sheets, with full-size originals or native-resolution crops for about 14. Not viewed: `light/45b` (its file hash equals `light/45`), `dark/01` and `dark/45b`.
- **Trees:** all 178 were parsed by script from `measurements.csv` (22,369 rows). I read parts of ten directly.
- I also read the menus, focus files, timings, drivers and frozen source.

| Window | Frames per appearance |
|---|---|
| 1180 × 760 pt | 36 |
| 960 × 1080 pt | 17 |
| 760 × 552 pt | 21, including the n01–n10 supplement |
| Settings, 640 pt wide, 262–664 pt high | 6 |

The regular run skipped m05–m10. The minimum-width findings use n01–n10 for that sequence.

**Signature elements**

1. A three-pane window where a click or arrow key fills the trailing Inspector.
2. The glass player along the bottom of the content.
3. A fixed status row that holds sync state and the screen's Undo.
4. Playlists as ordered lists with their own Entries, History and Listening Timeline.
5. A blue brand accent on native selection and controls.

**Owner decisions, scored but not proposed for reversal:** the fixed native toolbar with grouped Playlist controls, leading sidebar, trailing Inspector, status row Undo, bottom glass player, terminology, pane swapping in narrow windows, Inspector opening rules, Undo that keeps later navigation and filters, brand accent under Multicolor including Dark Settings, appearance choices, glass treatments, two-click Unsubscribe, in-place Playlist deletion, selected-row Rewind to Here, no Mark All Played in Subscription Settings, release-only Spotlight and donations, and MCP off by default.

**Not in evidence:** VoiceOver speech, Increase Contrast, Reduce Transparency, live resizing, drags in motion, first launch, permission prompts, and any release build or physical Mac.

## Flows

### Timings

These are input-to-result times from `timings.csv`: 5 of 5 samples each, at 1180 pt. The Mac was a Tart virtual machine (VirtualMac2,1, 4 CPU, 8 GiB) on a host with heavy, varying load.

| Step | Light p75 / max, ms | Dark p75 / max, ms |
|---|---|---|
| Sidebar to New this week list | 813.4 / 1867.3 | 1067.4 / 1354.5 |
| Select Episode, Inspector opens | 325.5 / 461.1 | 1003.8 / 1243.9 |
| Select Episode, Inspector already open | 264.8 / 417.9 | 767.3 / 985.3 |
| ⇧⌘N to New Playlist sheet | 1588.6 / 3624.8 | 1455.9 / 5459.9 |
| ⇧⌘N to focused Name field | 394.9 / 1216.9 | 834.1 / 2176.2 |
| ⌘, to Settings | 516.1 / 728.1 | 786.9 / 806.2 |
| Last letter of "rice" to filtered list | 358.2 / 381.2 | 751.5 / 1250.9 |

**What they can show.** Every p75 result is above 200 ms. Results took more than 1 s at p75 for the sheet in both appearances, and in Dark for the sidebar step and for opening the Inspector. In Dark, handling the selection alone took 236.9 ms at p75 with the Inspector opening and 369.8 ms with it already open.

**What they cannot show.** RESP-01 times the first visible response, which can be a pressed or selected state. That was not timed. The check also asks for hardware like the audience's, and this was a debug build in a loaded virtual machine. Light and Dark ran under different load, so the gap between them is not a finding about Dark. I treat the table as a risk to re-measure, not as the reason for the RESP-01 verdict.

### Delayed Undo

This flow ran at 1180 pt only: frames 41, 42, 44, 45 and 45b, in both appearances.

1. Delete removes an Entry. The status row offers "Undo Remove from Playlist".
2. The tester clicks Undo, which the driver holds open, then clicks Search and types "Inflation".
3. While Undo is pending (`light/42`, `dark/42`), the row reads "Up to date" beside a dimmed Undo button. Nothing says that Undo is running.
4. On completion, the query, focus and selected row all survive. The row offers "Show Restored Entries" and "Redo Remove from Playlist" (`light/44`, `dark/44`).
5. Show Restored Entries brings the Entry back into view and selects it (`light/45`, `dark/45`).

Steps 4 and 5 are very good. Step 3 is the RESP-01 failure.

### Stability

| Flow | Measurement rows compared | Result |
|---|---|---|
| Delayed Undo, 41 → 45b | Player, sidebar button, Play, Playlist Settings, table and status group | Same position in every frame, both appearances |
| Same flow, search field | Text area starts at x 938.5, then 953.5 | Makes room for the scope token after typing; caused by the person |
| Subscriptions to an Episode list | Search field, 48 pt | Caused by navigation |
| Inspector shown or hidden | Table width, 270 pt | Caused by the toggle |
| List to Playlist | Toolbar group, 35–38 pt | Caused by navigation |
| Minimum width, n02–n10 | Core elements | Light and Dark positions match |

Settled frames cannot show movement between states, so animation and loading frames remain unobserved.

**Unresolved.** In `light/t06` the driver clicked New this week, but the app stayed on Subscriptions through `t10`. The same step worked in `dark/t06`. The evidence cannot say whether the app or the virtual machine lost the click, so I did not score it.

## Cross-screen inventory

"Source" marks states that were read in code and not captured.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Episode list | Status row, text (source) | Status row, error color, Retry (source) | none | Status row, trailing | Centered: "No Matching Episodes", with Edit View… and Clear Search | none | Row play button; Play Now in toolbar | Filter summary in status row |
| Playlist, Entries | Status row: "Undone: Remove from Playlist" (driver check) | Status row, Retry (source) | none | Status row, trailing: "Undo Remove from Playlist" | Centered: "No Entries" (source) | none | Play This Playlist in toolbar | none |
| Playlist, History | Status row (source) | Status row (source) | none | Status row | Centered: "No History", with Play This Playlist | none | Play This Playlist in toolbar | Empty state explains what counts |
| Listening Timeline | Status row (source) | Status row (source) | Rewind sheet with preview (source) | Status row | Centered: "No Listening Timeline" (source) | none | Play This Playlist in toolbar | none |
| Subscriptions | Status row (source) | Status row, Retry Sync (source) | none | Status row | Centered: "No Matching Subscriptions" | none | Open the Podcast | "Grouped by Download Rule" |
| Podcast page | Status row (source) | Status row (source) | Two-click Unsubscribe | Status row | Centered: "No Episodes Yet" (source) | none | "Play … now" on each row | Description, expandable |
| Library Search | none | Status row (source) | none | Status row | Centered (source) | none | Row play button; Create View… in status row | "1 result" |
| All Views | Status row (source) | Status row (source) | none | Status row | Centered: "No Views" (source) | none | Open the View | none |
| Now Playing | none | Player, with retry (source) | none | none | "No Chapters", system gray, off center | none | Play in the player | Points to Details |
| New Playlist sheet | Sheet closes | In sheet (source) | none | none | n/a | Sheet blocks its window | Create Playlist, bottom trailing | Label only |
| Playlist Trash | Status row (source) | Status row (source) | "Delete … Permanently?" dialog (source) | Restore | Centered: "Trash Is Empty" (source) | Dialog | Restore | Says how long items are kept |
| Settings | Changes apply at once | In the Server pane (source) | none | none | n/a | none | Pair This Mac, in Server | Notes under groups |

**Mismatches**

1. **Now Playing's empty states** use the plain system view, while other Mac screens use `PodListEmptyState`. In Light, "No Chapters" is paler than every other empty state (`NowPlayingSheet.swift:630`; `NowPlayingQueue.swift:220` does the same).
2. **Pending work looks different by kind.** Sync shows a small spinner and "Syncing…" in the status row. A pending edit in the same row shows only a dimmed button (`EpisodeEditingViews.swift:384` against the `feedbackRow` function below it).
3. **Play labels:** "Play Now: X" in lists, "Play X now" on the Podcast page.
4. **Queue counts:** "2 next", "2 after current" and "Upcoming Entries" describe the same thing.
5. **Settings symbols:** sliders open Playlist Settings and Edit View, while a gear opens Subscription Settings.
6. **Settings label case:** "Skip intro", "Volume boost", "Check feeds" and "Swipe right" sit beside "Text Size", "Server Address" and "Enable MCP Server".

## Checklist

**Coverage: 67.8%** (pass 98 · fail 5 · N/O 49 · N/A 17; 103 of 152 applicable checks judged; 169 IDs in all).

### Failures

| ID | Severity | Evidence |
|---|---|---|
| APPEAR-04 | **Major, owner-decided** | The selected pane label in Dark Settings measures 1.40–1.76:1 on all six panes. The guide's Dark floor for this system-drawn text is 2.5:1. The brief fixes this accent as an owner decision, so I record the conflict and its cap only. Separately, "No Chapters" in Light is 3.86:1 against 4.5:1 (`light/25`); alone, that would be minor. |
| RESP-01 | **Major** | A pending edit shows no busy indicator at any duration. `EditingFeedback.feedbackRow` only disables its buttons while `editing.busy`, and `light/42` and `dark/42` show "Up to date" during a held Undo. The guide requires an indicator for anything still working at 1 s. The hold was artificial and its length was not logged, but no code path adds an indicator later. |
| LIST-03 | **Major** | Views can sort by Newest, Oldest, Shortest or Longest (`ViewEditorScreen.swift:135–138`), but clicking a column heading does not sort. The headings are enabled buttons in the tree, and `NativeEpisodeTable.swift` has no sort descriptor or heading action. Columns do resize. Playlists are ordered by hand, so this applies to Episode lists only. |
| APPEAR-10 | Minor | "Pairing code or link" in Settings › Server has no visible field edge, placeholder or prompt in Light, Dark or Show Borders (`light/31`; `ConnectionViews.swift:6–17`). Only its label shows. |
| COPY-04 | Minor | Settings labels mix sentence case and title case within one window (`light/27`, `light/28`, `light/29`, `light/31`). |

### Passes

"C" means the verdict rests mainly on source or the menu dump, not on a captured interaction.

| ID | Evidence |
|---|---|
| APP-02 | Settings… is in the app menu; ⌘, opened it in all ten timed runs |
| APP-04 | Hide, Hide Others, Show All and Quit in standard order (`menus.txt`) |
| APPEAR-01 | Light and Dark captures are complete and coherent |
| APPEAR-02 | Brand accent under Multicolor on selection and controls, as decided |
| APPEAR-05 | C: Reduce Motion gates search expansion and Now Playing; one 0.14 s hover fade is not gated |
| APPEAR-06 | Glass is on the toolbar, sidebar and player; lists stay plain |
| APPEAR-07 | C: `MacGlass.swift` has Reduce Transparency and Increase Contrast fallbacks |
| APPEAR-08 | System bars keep the current look and stay legible |
| APPEAR-09 | Familiar symbols at even weight; the slider and gear split is noted above |
| AX-02 | Status, selection and errors use text or shape as well as color |
| AX-05 | The player shows title, state and time, and starts only on request |
| COPY-01 | Specific verbs throughout; two label patterns noted above |
| COPY-02 | C: errors appear in the row where the work happened, with Retry |
| COPY-03 | Empty states name a next step (`light/11`, `light/18`) |
| CTRL-01 | Segments, pop-ups, checkboxes and switches match their choices |
| CTRL-03 | Every field has a separate label; pairing uses a secure field |
| CTRL-04 | C: numbers follow the locale and errors appear in place |
| CTRL-06 | Menu buttons hold related commands; Play stays outside |
| CTRL-07 | A scope token names the searched list (`light/42`) |
| CTRL-08 | C: imports and downloads show measured progress and can be canceled |
| DATA-04 | Undo and Redo captured in 41–45b; C: app-wide named history |
| DATA-05 | Show Restored Entries reveals and selects the row (`light/45`) |
| DATA-06 | C: panes, widths, selection, scroll, search and tab are restored |
| DLG-01 | C: dialogs are kept for permanent deletion and failed links |
| DLG-02 | C: "Delete "X" Permanently?" with the exact consequences |
| DLG-03 | C: Delete Permanently and Cancel |
| DLG-04 | C: a cancel role is present on destructive dialogs; Cancel captured in m15 and t15 |
| DLG-05 | C: Delete Permanently has the destructive role |
| DLG-06 | One sheet at a time, at a usable size (`light/21`) |
| DLG-07 | New Playlist pairs Cancel with Create Playlist |
| DRAG-01 | C: rows drag; Move Up, Move Down and Add to a Playlist… match |
| DRAG-02 | C: moves within a Playlist, copies with Option |
| DRAG-04 | C: several rows and several data types |
| EDIT-01 | Undo and Redo lead Edit; the app names the operation |
| EDIT-02 | Standard editing commands present; Delete removed the selected Entry |
| EDIT-03 | Standard Find submenu; ⌘F goes to Search Library, a sound object search |
| EDIT-04 | Spelling, Substitutions, Transformations and Speech present |
| EDIT-05 | C: rows copy as text and links |
| FILE-01 | New Window, New View…, New Playlist… and Import OPML… |
| FILE-03 | Close and Close All present |
| FLOW-01 | No unrequested movement in the compared settled frames |
| FLOW-02 | Search kept focus and text through a late Undo |
| FLOW-03 | The late Undo left the typed query and selection alone |
| FLOW-05 | Content and Inspector share a top edge |
| FLOW-06 | Empty sections show an explanation |
| FLOW-07 | Play leads the toolbar on lists and Playlists alike |
| HELP-01 | Help is last; PodList Help opens task help (`light/30`) |
| HELP-02 | Help menu keeps the system search; extra items are few |
| KEY-02 | Standard shortcuts keep their meanings |
| KEY-03 | C: frequent commands use Command or Command-Shift |
| KEY-05 | Shortcuts use standard symbols and order in menus, tooltips and Help |
| KEY-08 | Help lists shortcuts; C: bare keys are blocked in text fields and sheets |
| LIST-01 | Tables for flat lists, an outline for groups |
| LIST-02 | Short noun headings in one case style |
| LIST-04 | Rows stay trackable; titles keep both ends at 760 pt |
| LIST-06 | Navigation keeps its highlight; chooser rows use a checkmark |
| LIST-07 | Click and arrows captured; C: type-select and double-click |
| MENU-01 | Standard order, with Podcast, Saved Views, Episode, Playlist and Controls between View and Window |
| MENU-02 | Toolbar and row commands also appear in menus |
| MENU-03 | Unavailable commands stay visible and dimmed |
| MENU-04 | Title-case verb phrases, with ellipses where input follows |
| MENU-06 | Only system alternates such as Close All and Minimize All appear; no app task depends on one |
| PTR-01 | C: row context menus hold relevant commands |
| PTR-02 | C: context menus are grouped and omit shortcuts |
| PTR-04 | Tooltips name actions; C: truncated text shows in full |
| SET-01 | App options in Settings; Playlist and Subscription options stay with their object |
| SET-02 | Follows the system; adds appearance and text size choices for the app |
| SET-03 | Six panes with a selected toolbar item; the window fits each pane |
| SET-05 | No Save or Apply step |
| SIDE-01 | Leading sidebar, visible by default |
| SIDE-02 | Two levels at most |
| SIDE-03 | Toolbar button and View menu command; C: a shortcut |
| SIDE-04 | The source of the current list stays highlighted |
| SIDE-05 | Thin system dividers |
| START-06 | Works with a local Library; a server is optional |
| SYS-01 | C: App Intents for playback and Library actions |
| SYS-03 | C: `podlist://` links; Copy PodList Link in four menus |
| SYS-04 | C: Share Episode… and Share Podcast… use system sharing |
| TOOL-01 | Navigation and title lead; search and Inspector trail |
| TOOL-02 | At 760 pt every toolbar item remains and search shrinks |
| TOOL-03 | A few clear groups |
| TOOL-04 | Standard borderless symbols |
| TOOL-05 | Frame controls are toolbar items |
| TOOL-06 | Fixed toolbar, as decided; hidden panes have a way back |
| TYPE-01 | System text styles at Mac sizes |
| TYPE-02 | System font, regular to bold |
| TYPE-03 | Captions stay legible; C: text scales from 100% to 200% |
| TYPE-07 | No long passages in capitals |
| TYPE-08 | Curly quotes, real ellipses and × signs |
| VIEW-01 | View has panes, text size and Enter Full Screen |
| VIEW-02 | Hide Sidebar and Show Inspector match the current state |
| WIN-01 | Standard window controls |
| WIN-03 | No controls overlap at 960 or 760 pt; panes swap as decided |
| WIN-04 | Titles name the View or Playlist, with a count |
| WIN-05 | The last sidebar and list rows scroll clear of the player (`dark/n05`) |
| WIN-07 | Open in New Window is in File |
| WIN-08 | New Window is in File |
| WMENU-01 | Minimize, Zoom and Bring All to Front |

### Not observed

APP-01, APP-03, APPEAR-03, APPEAR-11, AX-01, AX-03, AX-04, CTRL-05, DATA-01, DATA-07, DLG-08, DRAG-03, DRAG-05, DRAG-06, DRAG-07, FLOW-04, FOOT-01, FOOT-02, KEY-01, KEY-04, KEY-06, KEY-07, LIST-05, MENU-05, PTR-03, PTR-05, RESP-02, SET-04, SET-06, SIDE-06, START-01, START-02, START-03, START-04, START-05, SYS-02, SYS-05, SYS-06, TEXT-01, TEXT-02, TYPE-04, TYPE-05, TYPE-06, WIN-02, WIN-06, WIN-09, WIN-10, WMENU-02, WMENU-03

FLOW-04 is here because Undo was never captured at 760 pt, the width that check asks about.

### Not applicable

| IDs | Reason |
|---|---|
| COPY-05 | No generated content |
| CTRL-02 | No checkbox hierarchy |
| DATA-02, DATA-03, DATA-08, FILE-02, FILE-04, FILE-05 | Not a document app, and nothing to print |
| DLG-09 | No popovers in the Mac code |
| EXTRA-01, EXTRA-02, EXTRA-03, EXTRA-04 | No menu bar extra |
| FMT-01, FMT-02 | No formatted text editing |
| START-07 | No account creation |
| SYS-07 | No Dock state that needs a badge |

## Scores

| Category | Score | Basis |
|---|---|---|
| Typography | **8.0** | Strong. System styles separate title, Podcast name and metadata clearly. At 760 pt with the Inspector open, titles shorten to "Who se…of rice?" while icons and date keep their width. |
| Hierarchy | **8.1** | Strong. Sidebar, list and Inspector read in task order, and the title area carries count and selection. The player stays secondary to the list. |
| Spacing & density | **7.6** | Strong. Rows are compact and even. "No Chapters" sits about 68 pt left of its pane's center, Episode titles start 1.5–2 pt right of the name beneath, and a sliver of the "Views" heading shows above Now Playing. |
| Color & contrast | **6.9** | **Capped by APPEAR-04; 7.3 without the cap.** Body and secondary text pass: 5.09–6.29:1 in Light, 4.53–6.05:1 in Dark. The Dark Settings label and Light "No Chapters" do not. |
| Iconography | **7.6** | Strong. One familiar symbol family. Sliders and a gear both mean settings. Dark "+" icons (3.20:1) and All Views icons (2.47:1) are faint, though text beside them carries the meaning. |
| Consistency & polish | **7.5** | Strong, within the stability band below. Held back by the six inventory mismatches. |
| Clarity | **7.9** | Strong. Consequences, counts, scope and empty states are plainly worded. The disabled "Edit Download Rules…" does not say that it needs a selection. |
| Platform fit | **6.9** | **Capped by LIST-03; 8.2 without the cap.** (Looks 8.3 + 2 × Behaves 8.1) ÷ 3 = 8.2. |
| Interaction & feedback | **6.9** | **Capped by RESP-01; 7.3 without the cap.** Late Undo handling and keyboard selection are strong. Pending edits are nearly silent. |
| **Overall** | **7.5** | A capable, Mac-native podcast manager. The limit from the lowest category is 8.9, so the cap does not bind. Feedback during slow work holds it down most. |

**Stability sub-score: 7.8 in Light, 7.8 in Dark (Strong).** Core elements held still in every compared flow in both appearances. The mismatches and the untested motion between states keep it from the top band. Consistency & polish cannot exceed 8.9 and does not.

**Principles behind the scores:** feedback (RESP-01), direct manipulation (LIST-03), accessibility (APPEAR-04), content first (APPEAR-10) and plain language (COPY-04).

### Platform fit signals

| Looks | Verdict | Behaves | Verdict |
|---|---|---|---|
| L1 Window frame | Native | B1 Menu bar | Native |
| L2 Type | Native | B2 Settings | Native |
| L3 Controls | Native, except the edgeless pairing field | B3 Shortcuts | Native |
| L4 Menus | Native | B4 Text | N/O; native fields, not exercised |
| L5 Shortcut notation | Native | B5 Keyboard and lists | Adapted; headings do not sort |
| L6 Sidebar and selection | Native, with brand accent | B6 Context menus | Native by source |
| L7 Symbols | Native | B7 Windows and state | Native, partly by source |
| L8 Settings | Native, with the Dark accent conflict | B8 Drag | Native by source |
| L9 Density | Native | B9 System integration | Native by source |
| L10 Materials and era | Native bars; adapted glass player | B10 Undo and help | Native |
| L11 Appearance | Native | B11 Footprint | N/O |

### Observed, inferred and preference

**Implementation risks, not scored as failures**

- "Mark Played, Unplayed" reports itself as selected in all 40 occurrences, although the Episode is unplayed. VoiceOver may announce the wrong state.
- The table shows its context menu without calling the system handler, so the outline on a right-clicked row may not draw.
- I found no Page Up or Page Down handling in source; the native table may supply it.
- Several buttons have accessibility frames under 20 pt high. Their click areas may be larger.
- With Show Borders on, sidebar icons turn system blue while selection stays brand blue.

**Preferences, not scored**

- "Upcoming Entries" is indented from "Up Next", and "Downloads on This Mac" sits about 8 pt off the artwork edge.
- Tooltips cover part of the next row.
- The New Playlist sheet reopens with the last canceled name selected. This protects work but may surprise some people.

## Next step

**Priority: make a pending edit visible in the status row (RESP-01).**

There is no blocker. Three categories tie at 6.9, each with a major failure. The Dark Settings accent is owner-decided, so it is skipped. Between the other two, RESP-01 is closer to the primary task: it affects every Playlist edit and its Undo, while LIST-03 affects sorting in Episode lists.

**Root cause.** The status row has a state for results, errors and sync, but none for an edit in progress. `editing.busy` reaches the row only as a disabled button, so the row falls back to "Up to date". The closest guide contrast is INTER-06, "Progress describes the actual operation".

### Candidate 1, recommended: show the pending edit in the existing row

- **Change:** when an edit is still running shortly before 1 s, replace "Up to date" with the small spinner and text form already used for "Syncing…", for example "Undoing…".
- **Measure:** in the held Undo flow, the indicator is visible by 1.0 s and gone on completion. The row stays 32 pt high at default text size, and the player, table and toolbar positions match frames 41–45b. Faster edits never show it.
- **Affects:** Interaction & feedback up; Consistency up slightly.
- **Tradeoff:** a changing message in a quiet row. The delay prevents flicker on fast edits.
- **Character kept:** same row, same Undo position, no new surface.

### Candidate 2: time the first response on a real Mac

- **Change:** none to the design. Run a release build on audience-like hardware, with at least five runs per step, and log the first pressed, selected or busy state separately from the result.
- **Measure:** first response at or under 200 ms at p75, and an indicator on anything past 1 s. Start with the New Playlist sheet and the sidebar step.
- **Affects:** may confirm or clear the timing risk in Interaction & feedback. It does not fix the silent pending edit.
- **Tradeoff:** effort without a visible change.
- **Character kept:** entirely.

**Reasons to leave it as is.** Ordinary local edits may finish well under 1 s, in which case few people would ever see the indicator. The dimmed button already prevents a second Undo, and the completed state is clear. The case for a change is strongest for large edits and slow disks or servers.

**After this one:** LIST-03 is the next open major failure. It needs a decision first: whether clicking a heading should change a View's saved order or only the current display.
