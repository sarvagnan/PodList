# PodList for Mac · Round 24 · Opus grade

## Blind calibration (scored from the two images, before the rubric anchors, reference grades or any PodList capture)

| Reference | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things, 02-project-headings | 9.0 | 9.0 | 9.0 | 8.0 | 8.5 | 8.5 | 8.5 |
| BBEdit, 30-settings-menus-and-shortcuts | 6.0 | 5.5 | 5.5 | 6.0 | 5.0 | 5.5 | 6.5 |

### Comparison with the guide

| Reference | My mean | Guide, Opus graders | Guide, Sol graders | Reading |
|---|---:|---:|---:|---|
| Things 02 | 8.64 | 8.64 (8.13–9.00) | 8.64 | Matches |
| BBEdit 30 | 5.71 | 6.73 (6.10–7.29) | 7.81 | 1.0 below the Opus mean and 0.4 below its lowest grader |

I may score dense, utilitarian screens too low. I did not adjust the PodList scores for this. Read the density and hierarchy scores with that in mind.

### Advance exposure

Session-start hooks showed me truncated project notes about deployment, Android and build systems. The parts I saw held no PodList interface grades or findings. Git status showed the names of changed Mac interface files and five recent merge titles. I did not open those files or commits. I did not read other reviews, issue records, further project history or the live app source.

## Summary

**Overall 6.7.** PodList is a real Mac app, with a deep menu bar, native tables, named Undo and a persistent player. The largest problem is that **Search This List can remove itself as you start typing**. It happens in a Playlist at the opening window size and in a View at the minimum size, in Light and Dark. The query is lost without a message.

Checklist: 80 pass, 13 fail, 60 not observed, 16 not applicable. Coverage is 60.8%. There are 5 major failures, 8 minor failures and no confirmed blocker.

## Frame

- **Task:** find an Episode, inspect it, play it, and manage the Playlist it belongs to.
- **Target and era:** Mac, current build, macOS 27.2. Source snapshot `2cb8fe03`. Guide `0c0e8dd`.
- **Posture and audience:** a main-window app kept open for long periods by people with a sizable podcast library.
- **Nearest exemplar:** Apple Podcasts and Music for the player, sidebar and Inspector. Things for calm lists.
- **Widths measured:** 1180×760 pt (opening), 960×1080 pt (tiled) and 760×552 pt (minimum). Settings is 640 pt wide.
- **Appearance and settings:** Light and Dark, chosen in the app, and both again with Show Borders. Text size 100%.
- **Character to keep:**
  1. The bottom player that opens into Now Playing.
  2. The native sidebar of Views, Playlists and Library with counts.
  3. The two-line Episode table with Play and Add in each row.
  4. The Inspector for Episode details.
  5. Brand blue, and the vocabulary of View, Playlist, Entry, Position and Listening Timeline.
- **Owner decisions respected:** bottom player, native sidebar and Inspector, branded accent, choice of appearance, domain vocabulary.

**Evidence examined.** I viewed all 178 screenshots: at least 43 at full size, and the rest in reduced contact sheets. A script parsed all 178 accessibility trees for names, roles, sizes and positions. I did not read each tree line by line. I also used the measurement, timing and menu files, the drivers and the frozen source. I did not run the app.

## Flows

**Tasks:** browse and select; hide and return; filter a list; search the Library; browse Playlist sections; remove an Entry and undo; create a Playlist; use the podcast page and Now Playing; change Settings.

**Scripts and data:** [drivers](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/drivers), [measurements.csv](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/measurements.csv), [anchors.csv](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/anchors.csv), [Light](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light) and [Dark](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/dark) captures.

Positions below are measured from the window's left edge. Each result is the same in Light and Dark.

### Stability failures

- **[FLOW-02] Filter a Playlist, 1180 pt · Search field · removed.** Before: 41b, field at x 938 and Inspector button at x 1136. After: 42b, both are gone, an overflow button is at x 1135, the title still says "2 Entries" and "Inflation" appears nowhere as a query. It is still missing in 44 and 45. An Undo was pending in this run.
- **[FLOW-02] Filter a View, 760 pt · Search field · removed.** Before: m08, field at x 518. After: m09, the field is gone and the title still says "6 Episodes · 1 selected" after typing "rice". No Undo is involved. The field stays missing through m17.
- **[FLOW-01] Entries → History, 1180 pt · section control and Play · +228 pt.** 17→18: the control moves from 482 to 710, and Play from 752 to 980. 19→20 moves them back. The control moves away from the pointer that clicked it.
- **[FLOW-01] Select an Episode, 760 pt · sidebar and list.** m02→m03: the sidebar closes and the list's left edge moves from 224 to −1 pt.
- **[FLOW-07] Same action, different place, 1180 pt.** Play is at x 748, 752, 786, 726 and 980 on different screens.

The same filter works at 960 pt (t09) and in a View at 1180 pt (10), although the toolbar buttons beside Search shift 60 pt left as it grows. At 1180 and 960 pt, headings, the status row, the sidebar and table edges otherwise hold within 0–1 pt.

**Cause seen in source.** The Search field grows from 200 to 260 pt when focused, or 220 to 280 pt with padding. It does so whether or not the toolbar has room (`MacWindow.swift`, `LibraryToolbarSearch`). When it does not fit, the system moves it to overflow, and focus and text go with it. That last step is my inference from the captures.

### Response times

p75 in ms, five of five samples each. Hardware: VirtualMac2,1, 4 virtual CPUs, 8 GiB, macOS 27.2, debug build.

| Task, timed to the finished result | Light | Dark |
|---|---:|---:|
| Sidebar → Episode list | 533.8 | 623.2 |
| Select → Inspector opens | 323.4 | 289.9 |
| Select → Inspector already open | 192.4 | 219.9 |
| ⇧⌘N → New Playlist sheet | 567.9 | 653.4 |
| ⇧⌘N → Name has focus | 161.3 | 149.7 |
| ⌘, → Settings | 287.7 | 238.4 |
| Last letter → filtered list | 203.1 | 134.6 |

These are not a pass or a fail. RESP-01 asks for the first visible response on hardware like the audience's, and this is a virtual Mac timed to the result. The sidebar and New Playlist figures are a risk to check on a real Mac.

## Cross-screen inventory

| Element | Where | Form | Consistent? |
|---|---|---|---|
| Sync status | Row under the toolbar on list pages | Cloud and "Up to date" | Yes, but it takes a row even when nothing needs attention |
| Counts | Toolbar subtitle, Search, Now Playing | "6 Episodes", "1 result", "2 next", "2 after current" | No: four wordings |
| New View | Sidebar and File; Views page | "New View…" and "Create View…" | No |
| Views page | Sidebar and page title | "All Views" and "Views" | Small mismatch |
| Empty state | View, History, Chapters | Title, reason and action; Chapters is plain text | Mostly |
| Undo | Edit menu and status row | Names the action | Yes |
| Selection | Sidebar and tables | Blue with focus, gray without | Yes |
| Section switch | Playlist: toolbar at 1180 pt, below it at 960 pt | Segmented control | Planned by width, but it also jumps within 1180 pt |
| Row height | Episodes 43 pt, Views 60 pt, Subscriptions 62 pt | Two-line rows | Differs by list type |
| Heading case | "Show Notes", "Up Next", "Episode swipes" | Title and sentence case | No |

**Other observed behavior**

- **Hide Inspector does not stick.** After it is hidden, returning to the list (04→06) or pressing Down Arrow (08→09) opens it again. The same happens at 960 and 760 pt. Source also sets the saved default back to visible. No checklist rule covers this directly, so it counts under Interaction only.
- **Titles give way first.** At 1180 pt with the Inspector open, a title reads "Who sets the price…"; at 760 pt it reads "Who sets t…". Dates, lengths and row buttons keep their full width.
- **Timeline dates are cut off** ("Dec 27, 2026 at 9:21 A…") beside hundreds of points of empty space (19).
- **At minimum size the player takes about 160 of 552 pt**, with much of its lower band empty (m09). Five full Episode rows remain.

## Checklist

**Coverage: 60.8%** (pass 80 · fail 13 · N/O 60 · N/A 16; 169 total). Coverage is (pass + fail) ÷ (pass + fail + N/O).

**Failures by severity**
- Blocker: none confirmed.
- Major (5): FLOW-01, FLOW-02, APPEAR-04, LIST-03, TOOL-02.
- Minor (8): FLOW-07, TYPE-06, APPEAR-09, COPY-01, COPY-04, LIST-04, MENU-05, TOOL-03.

**N/O:** FLOW-03, FLOW-04, RESP-01, RESP-02, FOOT-01, FOOT-02, KEY-01, KEY-04, KEY-05, KEY-06, KEY-07, TYPE-04, TYPE-05, APPEAR-01, APPEAR-03, APPEAR-05, APPEAR-08, APPEAR-11, COPY-02, AX-03, AX-04, CTRL-04, CTRL-05, CTRL-06, DLG-08, DLG-09, LIST-05, DATA-01, DATA-06, DATA-07, DRAG-03, DRAG-04, DRAG-05, DRAG-06, DRAG-07, PTR-03, PTR-04, PTR-05, START-01, START-02, START-03, START-04, START-05, MENU-02, APP-03, EDIT-05, WMENU-02, WMENU-03, HELP-02, TEXT-01, TEXT-02, WIN-02, WIN-06, WIN-09, WIN-10, SIDE-06, SET-06, SYS-02, SYS-06, SYS-07.

**N/A:** COPY-05, CTRL-02, DATA-02, DATA-03, DATA-08, START-07, MENU-06, FILE-02, FILE-04, FILE-05, FMT-01, FMT-02, EXTRA-01, EXTRA-02, EXTRA-03, EXTRA-04.

Evidence codes: **S** screenshot, **T** accessibility tree or menu file, **M** measurement, **C** frozen source. A pass marked only C means the source settles the rule's structure; the behavior was not seen running.

| ID | Result | Evidence |
|---|---|---|
| FLOW-01 | **Fail** · major | M, S. Clicking History moves the section control +228 pt and toolbar Play +228 pt (17→18). At 760 pt, selecting an Episode removes the sidebar and moves the list edge from 224 to −1 pt (m02→m03). Both appearances. |
| FLOW-02 | **Fail** · major | S, T. Typing in Search This List removes the field that has focus, and the query with it (41b→42b at 1180 pt, m08→m09 at 760 pt). Both appearances. |
| FLOW-03 | N/O | The query is already gone before the held Undo completes (42b), so the late completion could not be tested against typed text. |
| FLOW-04 | N/O | The status-row "Undo Remove from Playlist" button is in view at 1180 pt (42b). No error, question or Undo was captured at 760 pt. |
| FLOW-05 | Pass | S. The two Now Playing panes share a top edge and full height (26). |
| FLOW-06 | Pass | S. Empty Views, History and Chapters show their own empty text. No help block vanishes in the 178 frames. |
| FLOW-07 | **Fail** · minor | M. Toolbar Play is at x 748 (View), 752 (Entries), 786 (podcast page), 726 (Library Search) and 980 (History, Timeline) in the same 1180 pt window. |
| RESP-01 | N/O | Timed on a virtual Mac with a debug build, to the finished result rather than the first response. See the risk under Flows. |
| RESP-02 | N/O | No per-keystroke or gesture trace. |
| FOOT-01 | N/O | No bundle, launch, idle memory or CPU record. |
| FOOT-02 | N/O | No scroll or hang trace. |
| KEY-01 | N/O | No Full Keyboard Access run. Arrow selection and several shortcuts do work in the captures. |
| KEY-02 | Pass | C, S. ⌘F, ⌘Z, ⇧⌘Z, ⌘,, ⌘. and ⌘[ keep standard meanings. ⌘← and ⌘→ yield to text fields through a guard. |
| KEY-03 | Pass | C. Frequent commands have ⌘ or ⇧⌘ shortcuts. Option is used more than ideal. Search This List has no shortcut of its own (risk). |
| KEY-04 | N/O | New Playlist opens with Name focused and Details shows a focus ring (22, 26), but no Tab and Shift-Tab trace exists. |
| KEY-05 | N/O | XCUI omits key equivalents, and no open menu was photographed. |
| KEY-06 | N/O | No international-layout run. |
| KEY-07 | N/O | No Page Up, Home, End or Space scrolling run. |
| KEY-08 | Pass | C. PodList Help contains a shortcut table. The bare keys (Space, Return) are guarded during text entry. |
| TYPE-01 | Pass | S, T. 13 pt table and body text with smaller secondary text and larger titles, by role. |
| TYPE-02 | Pass | S. System font, Regular to Bold. |
| TYPE-03 | Pass | S, C. System font for body and captions, with an app Text Size setting. |
| TYPE-04 | N/O | Hit regions cannot be established from frames. Risk: podcast links 16–18 pt high, sidebar New and Add buttons 18 pt, sleep and speed steppers 32×17 pt. |
| TYPE-05 | N/O | Leading looks sound (24), but no capture shows enlarged text. |
| TYPE-06 | **Fail** · minor | S, T. Inspector show notes wrap at about 31 characters in a pane that fits about 36 at the default size (03). The podcast description is good, at about 65. |
| TYPE-07 | Pass | S. No all-caps running text. Bold and italic are not combined. |
| TYPE-08 | Pass | C, S. A source search found no straight apostrophes or three-dot ellipses in the app text. The player shows a true minus. |
| APPEAR-01 | N/O | Light and Dark are both coherent and System is the default in source. A live system appearance change was not captured. |
| APPEAR-02 | Pass | C, S. Selection follows a chosen accent. The brand blue applies under multicolor. |
| APPEAR-03 | N/O | Increase Contrast and Reduce Transparency were not captured. Under Show Borders the custom controls gain edges. |
| APPEAR-04 | **Fail** · major | M. Dark: selected Settings pane label 1.73:1, against a 2.5:1 floor. Light: toolbar subtitle 3.95:1, Open Active Playlist 3.92:1 and search placeholder 3.86–3.99:1, against 4.5:1. Recurring, so major. |
| APPEAR-05 | N/O | No Reduce Motion run. Risk: Now Playing honors it, but the Search expansion animation does not check it. |
| APPEAR-06 | Pass | S, C. Glass is on toolbar, player and grouped actions. Tables and text sit on standard backgrounds. |
| APPEAR-07 | Pass | C, S. Custom glass uses the regular material with an opaque fallback. No stacked glass seen. |
| APPEAR-08 | N/O | The sidebar and toolbar keep the current look, but no frame isolates labels with content passing beneath the toolbar. |
| APPEAR-09 | **Fail** · minor | S, C. Add to a Playlist uses text.line.last.and.arrowtriangle.forward, the system Play Last picture, although Play Last is a separate PodList command. |
| APPEAR-10 | Pass | S. Controls are distinct from content by bezel, glass or position. |
| APPEAR-11 | N/O | Every frame is settled. No transition or loading frames. |
| COPY-01 | **Fail** · minor | S, T. Create View… and New View…; 1 result and 1 Episode; 2 after current and 2 next. |
| COPY-02 | N/O | No error was captured. |
| COPY-03 | Pass | S. No Matching Episodes offers Edit View… and Clear Search. No History offers Play This Playlist. |
| COPY-04 | **Fail** · minor | S. "Episode swipes" is sentence case beside title-case headings such as "Show Notes" and "Up Next". Settings Help buttons differ from the title-case menus. |
| COPY-05 | N/A | The app generates no content. |
| AX-01 | Pass | T. In 178 trees every app control has a name, with roles, values and selected states. The unnamed buttons are system window and scroll-bar parts. VoiceOver itself was not run. |
| AX-02 | Pass | S. State is in words, or a half-circle shape when the State column drops out. Current Entry has a mark and a label. |
| AX-03 | N/O | Source offers 100–200%, but no enlarged capture shows what is retained. |
| AX-04 | N/O | Gestures have menu equivalents in source. Voice Control and Switch Control were not run. |
| AX-05 | Pass | S, C. Playback starts only on request, with Play and Pause always present and show notes available as text. |
| CTRL-01 | Pass | S. Segments, pop-ups and switches match their jobs. Six Settings panes is the recorded limit and acceptable here, as each is distinct. |
| CTRL-02 | N/A | No checkbox hierarchy found. |
| CTRL-03 | Pass | S, C. Name keeps its label, and pairing uses a secure field. The pairing field shows no visible edge (31), a preference-level concern. |
| CTRL-04 | N/O | No invalid input was captured. |
| CTRL-05 | N/O | No pressed state was captured. |
| CTRL-06 | N/O | The toolbar More menu was not opened in the captures. |
| CTRL-07 | Pass | S. Placeholders name the scope: Search This List, Search Episodes, Search Library. No search history is shown. |
| CTRL-08 | Pass | C. OPML import shows measured progress and can be cancelled. Downloads and feed refresh can too. Not seen running. |
| DLG-01 | Pass | C. Alerts cover links that cannot open, permanent deletion and Library recovery. Routine removal uses Undo. |
| DLG-02 | Pass | C. Titles are short and specific, and the text adds consequences. |
| DLG-03 | Pass | C, S. Few buttons with result verbs and Cancel. OK is used only for information. |
| DLG-04 | Pass | S, C. Cancel leaves the New Playlist sheet safely (m15), and ⌘. and Esc cancel sheets. |
| DLG-05 | Pass | C. Delete Permanently uses the destructive role with Cancel. |
| DLG-06 | Pass | S, C. One native, usefully sized window sheet at a time. |
| DLG-07 | Pass | S. New Playlist pairs its action with Cancel only. |
| DLG-08 | N/O | Add Podcasts is a utility window in source, but its panel behavior was not captured. |
| DLG-09 | N/O | No popover was captured. |
| LIST-01 | Pass | S. Flat data in tables. |
| LIST-02 | Pass | S. Short noun headings in title case. |
| LIST-03 | **Fail** · major | S, C. Views offer a sort order through Edit View, but clicking a heading does nothing: the table has no sort descriptors or header action. Columns do resize. |
| LIST-04 | **Fail** · minor | S, C. Titles use tail truncation only, down to "Who sets t…" at 760 pt. Tooltips show the full title. |
| LIST-05 | N/O | Collapsed sidebar sections are saved in source, but no expand, relaunch or Option-click run exists. |
| LIST-06 | Pass | S. The sidebar keeps its selection, in the active and unfocused styles. |
| LIST-07 | Pass | S, C. Click focuses and selects, and Down Arrow moves (09). Type-select, Return and double-click are in source. |
| DATA-01 | N/O | The New Playlist draft survives Cancel (m13, m15). Quit, crash and close were not run. Loss of the unsubmitted Search text is judged under FLOW-02. |
| DATA-02 | N/A | No documents. |
| DATA-03 | N/A | No documents. |
| DATA-04 | Pass | S, C. Undo Remove from Playlist restores the Entry (42b→44). Several levels and Redo are in source. |
| DATA-05 | Pass | S, C. The restored Entry is shown (45), with Show Restored Entries for off-screen rows. |
| DATA-06 | N/O | Source saves panes, selection, scroll and destination. No relaunch was captured. |
| DATA-07 | N/O | OPML import and export use system panels in source. None was captured. |
| DATA-08 | N/A | No documents. |
| DRAG-01 | Pass | C. Rows drag within and between lists and to other apps, with Move and Add to a Playlist commands. Not seen running. |
| DRAG-02 | Pass | C. Move within a Playlist and copy elsewhere. Option is read at the drop. |
| DRAG-03 | N/O | Drops go through the Library editor, which has Undo, but no drop and Undo was captured. |
| DRAG-04 | N/O | Multi-row drag is in source. Fidelity order was not tested. |
| DRAG-05 | N/O | No drag in progress was captured. |
| DRAG-06 | N/O | No autoscroll or drop result was captured. |
| DRAG-07 | N/O | No inactive-window drag was captured. |
| PTR-01 | Pass | C. Sidebar items, Views, Subscriptions, Episodes and Entries have context menus. |
| PTR-02 | Pass | C. Grouped, and no shortcuts are shown. |
| PTR-03 | N/O | No pointer-shape record. |
| PTR-04 | N/O | Many tooltips exist in source, but complete coverage was not established. |
| PTR-05 | N/O | Source applies the menu to the clicked row and keeps the selection. The outline was not captured. |
| START-01 | N/O | No launch sequence or launch time. |
| START-02 | N/O | Getting Started can be reopened from Help. Skipping and later launches were not captured. |
| START-03 | N/O | No in-context help was captured. |
| START-04 | N/O | No request found in Mac source. The Mac bundle settings are not in the snapshot. |
| START-05 | N/O | The Mac purpose strings are not in the snapshot. |
| START-06 | Pass | C. Start on This Mac needs no account or server. |
| START-07 | N/A | No account creation. |
| MENU-01 | Pass | T. PodList, File, Edit, View, app menus, Window, Help. |
| MENU-02 | N/O | Coverage is very broad, but full parity was not established. Switch Playlist in Now Playing has no same-named menu command. See Limits. |
| MENU-03 | Pass | T. Unavailable commands stay, dimmed. Titles follow state. |
| MENU-04 | Pass | T. Short title-case verbs, with ellipses where input follows. |
| MENU-05 | **Fail** · minor | T. Controls › Playback Speed › This Podcast is a second submenu level. |
| MENU-06 | N/A | No app-defined modifier alternates found. |
| APP-01 | Pass | T. About PodList is alone in its group. The panel was not opened. |
| APP-02 | Pass | S, T. Settings… opens a movable Settings window. ⌘, was exercised in the timed runs. |
| APP-03 | N/O | There is a gap where Services belongs, but the tree does not name it. |
| APP-04 | Pass | T. Hide PodList, Hide Others, Show All, Quit PodList, in order. |
| FILE-01 | Pass | T, C. New commands and Import OPML… (⌘O). |
| FILE-02 | N/A | No documents. |
| FILE-03 | Pass | T. Close and Close All. |
| FILE-04 | N/A | No document duplicate or export-as format. |
| FILE-05 | N/A | No printable document. |
| EDIT-01 | Pass | T, S, C. Undo and Redo head Edit and take the action's name. |
| EDIT-02 | Pass | T, C. Copy, Delete and Select All act on table selection or text. |
| EDIT-03 | Pass | T, C. Standard Find submenu and Search Library. Risk: both claim ⌘F, and neither goes to the visible Search This List. |
| EDIT-04 | Pass | T. Spelling, Substitutions, Transformations, Speech, Dictation, and Emoji & Symbols are present. |
| EDIT-05 | N/O | Copy and Copy PodList Link exist. Clipboard contents were not recorded. |
| FMT-01 | N/A | No formatted text editing. |
| FMT-02 | N/A | → FMT-01 |
| VIEW-01 | Pass | T. View has sidebar, Inspector, text size and Enter Full Screen. |
| VIEW-02 | Pass | T. Show and Hide titles follow the current state. |
| WMENU-01 | Pass | T. Minimize, Zoom, Bring All to Front. |
| WMENU-02 | N/O | Zoom was not run. |
| WMENU-03 | N/O | Only one Library window was open. |
| HELP-01 | Pass | T, C. Help is last, and PodList Help covers this app's tasks. ⌘? was not tested. |
| HELP-02 | N/O | Help is an in-app window. Help search was not captured. |
| TEXT-01 | N/O | Native fields, but Cocoa bindings were not run. |
| TEXT-02 | N/O | Menu items exist. Their effect on text was not run. |
| WIN-01 | Pass | S, T. Standard window with working controls. |
| WIN-02 | N/O | No inactive Library window was captured. |
| WIN-03 | Pass | S. Content adapts at 1180, 960 and 760 pt without overlap. Title and toolbar losses are judged under LIST-04 and TOOL-02. |
| WIN-04 | Pass | S. Titles name the View, Playlist, podcast or pane. |
| WIN-05 | Pass | S, T, C. The bar holds only playback, its actions are in Controls, and tables and Inspector reserve space for scrolling clear. |
| WIN-06 | N/O | Full screen was not run. |
| WIN-07 | Pass | T. Open in New Window. |
| WIN-08 | Pass | T, C. New Window, with details in the Inspector or a sheet. |
| WIN-09 | N/O | Dragging and double-clicking the title bar were not run. |
| WIN-10 | N/O | No live-resize trace. |
| TOOL-01 | Pass | S. Navigation and title lead, with common actions and Inspector trailing. |
| TOOL-02 | **Fail** · major | S, T, C. Focusing Search sends Search and Inspector, the trailing essentials, to overflow at 1180 pt in a Playlist and at 760 pt. Overflow is also needed at 760 pt with the sidebar open (m02). |
| TOOL-03 | **Fail** · minor | S. A Playlist at 1180 pt shows five groups (sidebar, sections, actions, Search, Inspector) against about three. |
| TOOL-04 | Pass | S. Borderless symbols, symbolic Back, and no competing prominent buttons. |
| TOOL-05 | Pass | S, C. Toolbar controls are toolbar items. |
| TOOL-06 | Pass | S, T. Sidebar and Inspector return from the toolbar or menu. |
| SIDE-01 | Pass | S. Leading and visible by default. |
| SIDE-02 | Pass | S. One level under headings. |
| SIDE-03 | Pass | S, T, C. Toolbar button, menu command and shortcut for both panes. |
| SIDE-04 | Pass | S. The destination stays highlighted. |
| SIDE-05 | Pass | S. Thin standard dividers. |
| SIDE-06 | N/O | Source follows the system size. Other sizes were not captured. |
| SET-01 | Pass | S, T. App options are in Settings. Playlist, View and podcast options stay with their object. |
| SET-02 | Pass | S, C. Theme includes System, the default. |
| SET-03 | Pass | S, M. The pane bar stays visible, the window fits the pane, and minimize and zoom are dimmed. The weak selected label is judged under APPEAR-04. |
| SET-04 | Pass | S, C. The title matches the pane, and the last pane is stored. |
| SET-05 | Pass | C, S. Changes apply at once. Pairing and connection are explicit actions. |
| SET-06 | N/O | No relaunch was captured. |
| SYS-01 | Pass | C. App Intents cover play, pause, add, mark, search and list, with App Shortcuts. |
| SYS-02 | N/O | A Service provider is in source. Its declaration is not in the snapshot. |
| SYS-03 | Pass | C. podlist:// links, with Copy PodList Link in menus. |
| SYS-04 | Pass | S, C. Share uses the system picker from the Inspector and podcast page. |
| SYS-05 | Pass | C. Library content is indexed for Spotlight. Results were not tested. |
| SYS-06 | N/O | OPML opens from Finder in source. Not run. |
| SYS-07 | N/O | The Dock tile and minimized window were not captured. |
| EXTRA-01 | N/A | No menu bar extra. |
| EXTRA-02 | N/A | → EXTRA-01 |
| EXTRA-03 | N/A | → EXTRA-01 |
| EXTRA-04 | N/A | → EXTRA-01 |

### Contrast measurements

Measured from original pixels, using the strongest text color against the main background.

| Element | Light | Dark | Target |
|---|---:|---:|---:|
| Selected Settings pane label | 7.69 | **1.73** | 3.8 Light, 2.5 Dark (platform floor) |
| Toolbar subtitle | **3.95** | 4.71 | 4.5 |
| Open Active Playlist | **3.92** | 5.40 | 4.5 |
| Search placeholder | **3.86–3.99** | **4.10–4.14** | 4.5 |
| Status, description, podcast name | 6.29 | 6.00 | 4.5 |
| Inspector labels | 5.29 | 5.65 | 4.5 |
| Selected row title | 9.17 | 9.96 | 4.5 |

## Scores

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | **7.5** | Strong. System type, clear roles and a good measure on the podcast page. Titles are cut early, and Inspector notes are narrow (TYPE-06). | hierarchy, craft |
| Hierarchy | **7.2** | Strong. Sidebar, list and details read in order, and the player is easy to find. The permanent status row and the podcast page's stack of controls compete with Episodes. | content-first |
| Spacing & density | **6.8** | Competent. Table edges and rhythm are steady. Fixed metadata squeezes titles, and the minimum window gives too much height to the player. | hierarchy, craft |
| Color & contrast | **6.3** (Light 6.7, Dark 6.3) | Restrained palette, and state never relies on color alone. Capped at 6.9 by APPEAR-04. | color-restraint, accessibility |
| Iconography | **7.3** | Strong. One symbol family and all controls named. Add to a Playlist borrows the Play Last symbol. | conventions, plain-language |
| Consistency & polish | **4.9** (stability 4.8 Light, 4.8 Dark) | Visual finish alone would earn about 6.8. The stability band limits it to 4.9. | craft, stability |
| Clarity | **7.2** | Strong. Empty states, scopes and titles are specific. Wording varies, and lost Search text gets no explanation. | plain-language, feedback |
| Platform fit | **6.9** | Computed 7.8, then capped at 6.9 by TOOL-02 and LIST-03. | conventions, discoverable-commands |
| Interaction & feedback | **6.9** (partial) | Good shortcuts, named Undo, menus and drag support. The Inspector reopens against the person's choice, Search loses input and headings do not sort. No cap applies. | user-control, forgiveness |
| **Overall** | **6.7** | A capable, recognizable Mac app held back by movement and lost input. Limit: 4.9 + 2.0 = 6.9. | content-first, stability |

**Why stability is 4.8.** FLOW-01 and FLOW-02 are majors, so the cap is 6.9. The score is lower because the Competent anchor requires core elements to hold and nothing typed to be lost. Neither is true here, including at the opening size. It is not in the Broken band because browsing, selecting and playing mostly hold still, and the same filter works at 960 pt. If another grader placed stability at 5.0 or above, Consistency could rise to about 6.8. I would still give Overall 6.7.

### Platform fit working

| Looks | Verdict | Score | Behaves | Verdict | Score |
|---|---|---:|---|---|---:|
| L1 Window frame | Native | 9.0 | B1 Menu bar | Native | 8.0 |
| L2 Type | Native | 8.0 | B2 Settings | Native | 9.0 |
| L3 Controls | Native | 8.0 | B3 Shortcuts | Native | 8.0 |
| L4 Menus and popovers | Native, menus only | 7.5 | B4 Text | Native, partial | 7.5 |
| L5 Shortcut notation | N/O | – | B5 Keyboard and lists | Adapted | 7.5 |
| L6 Sidebar and selection | Native | 8.5 | B6 Context menus | Native, source only | 8.0 |
| L7 Symbols | Adapted | 7.0 | B7 Windows and state | Adapted | 5.5 |
| L8 Settings | Native | 8.0 | B8 Drag and drop | Native, source only | 7.5 |
| L9 Density | Adapted | 7.0 | B9 System integration | Native, source only | 8.5 |
| L10 Materials and era | Native | 8.0 | B10 Undo and help | Native | 8.5 |
| L11 Appearance | Adapted | 7.5 | B11 Footprint | N/O | – |
| **Mean** | | **7.85** | **Mean** | | **7.80** |

(7.85 + 2 × 7.80) ÷ 3 = 7.8, before the cap.

### Observed, risk and preference

- **Observed:** Search removing itself, control movement, the Inspector reopening, low contrast, and cut-off titles and dates.
- **Implementation risks, not graded as failures:** two commands claim ⌘F; the Search animation ignores Reduce Motion; several custom targets have small frames; virtual-Mac timings are slow for two tasks.
- **Preferences:** hide "Up to date" when all is well; drop the repeated podcast name on a podcast's own page; make "Open Active Playlist" look like a button; give the pairing field an edge.

## Next step

- **Target:** Consistency & polish, through FLOW-02, with TOOL-02 sharing the same cause. There is no confirmed blocker, so the guide's order picks a major failure in the lowest-scoring category.
- **Anti-pattern:** a control that changes the layout it depends on.
- **Root cause:** Search asks for 60 pt more on focus, even in a full toolbar.
- **Principle:** stability, user-control.

**Candidates, for the owner to choose from**

| Change | Measurable outcome | Tradeoff | Categories affected |
|---|---|---|---|
| **1. Keep Search at its resting width when focused** (recommended) | Search and Inspector stay in the toolbar tree at 760 and 1180 pt after typing. The query is visible and applied. Neighbors move 0–2 pt. | Long queries scroll within about 180 pt of text space. | Consistency, Platform fit, Interaction |
| **2. Expand only when the toolbar has 60 pt free** | Same as 1, and wide Views keep the larger field. | More layout logic. Search behaves differently by screen, and neighbors still move when it grows. | Consistency, Platform fit |
| **3. In Playlists, put the section control below the toolbar at every width** | 17→18→20 moves the control 0–2 pt. The toolbar drops from five groups to four. | Costs one row of list height at 1180 pt. Does not fix 760 pt alone. | Consistency, Spacing, Hierarchy |

**Expected effect.** Candidate 1 should clear the captured FLOW-02 failures and the focus-triggered part of TOOL-02. FLOW-01 needs candidate 3, or Search's space held in History and Timeline, plus a decision about the sidebar at 760 pt. Search and Inspector would still start in overflow at 760 pt with the sidebar open (m02), so TOOL-02 needs a recheck. Repeat 41b→42b, m08→m09 and 17→18 in both appearances.

**Character preserved:** none of these changes the player, sidebar, Inspector, accent, appearance choices or vocabulary.

**Reasons to leave the design as is**
- The larger field gives longer queries more room, and it works in Views at 1180 pt and at 960 pt.
- The section control in the toolbar saves a row of Episodes at the opening size.
- Opening the Inspector on selection suits people who always want details. That is an argument for the default, but not for ignoring Hide Inspector.
- Closing the sidebar at 760 pt gives the list and Inspector usable widths.

These support keeping the overall layout. They do not outweigh losing typed text.

## Limits

- **MENU-02 could change the grade.** I found no menu command with the same name as Switch Playlist in Now Playing. Opening another Playlist and choosing Play This Playlist may do nearly the same job, but it also starts playback. I did not establish full parity, so it is N/O. If confirmed as missing, it is a blocker: Platform fit would be capped at 4.9. Overall's limit would stay at 6.9.
- VoiceOver, Full Keyboard Access, Increase Contrast, Reduce Transparency, Reduce Motion, larger text, relaunch, live resize, drag, full screen, inactive Library windows, scrolling, footprint and real-Mac speed were not observed.
- Captures show settled states, so brief flashes or jumps between them would be missed.
- The Playlist Search failure at 1180 pt was captured only just after an Undo. The 760 pt case shows that Undo is not needed for the failure.

No product files, builds or other reviews were touched.
