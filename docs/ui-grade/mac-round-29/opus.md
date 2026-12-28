# PodList for Mac, round 29: independent review (Opus)

## 0. Calibration

Scored before I opened the guide's own grades or any PodList image.

| Category | Things 02 | BBEdit 30 |
|---|---:|---:|
| Typography | 9.1 | 7.6 |
| Hierarchy | 9.2 | 7.4 |
| Spacing & density | 9.2 | 7.6 |
| Color & contrast | 8.5 | 8.0 |
| Iconography | 8.9 | 6.9 |
| Consistency & polish | 9.0 | 7.3 |
| Clarity | 8.9 | 8.4 |
| **Mean** | **8.97** | **7.60** |

The guide's Things mean is 8.64 from both of its graders, so I ran about 0.3 high. Its BBEdit means are 6.73 (Opus) and 7.81 (Sol), so I sit 0.9 above one and 0.2 below the other. Expect my visual scores to be slightly generous. I did not adjust them.

## Result

**Overall 7.6. Coverage 76.3% (116 of 152 applicable checks). No blockers. Two major failures:**

- **APPEAR-04:** the selected Settings label in Dark measures 1.73:1, below the guide's 2.5:1 floor. The owner chose this accent.
- **RESP-01:** every timed action misses 200 ms at p75, on a VM.

Three failures are minor: TOOL-03, PTR-05 and COPY-04.

## 1. Frame

- **App:** a podcast client built around saved Views, ordered Playlists and a persistent player.
- **Target and era:** Mac, macOS 27.2 (26B123), built with Xcode 27.2. This is a current build, so the Liquid Glass checks apply.
- **Appearances:** Light and Dark as app settings, plus a short Show Borders pass in each. Default accent (Multicolor), 100% text size.
- **Widths:** 1180×760 opening, 960×1080 tiled, 760×552 minimum. Settings is 640 pt wide.
- **Posture:** a library app kept open for long periods, moderately dense.
- **Nearest exemplar:** Mimestream for the source list, table and detail structure. Apple Podcasts is the reference for the playback bar.

**Signature elements**

1. A full-width player that expands upward into Now Playing.
2. Playlists that each keep their own Position, with a labeled Current Entry.
3. A status row with a named, screen-specific Undo.
4. An Inspector that follows row clicks and swaps places with the sidebar in narrow windows.
5. Search with its scope written inside the field.

**Evidence examined**

- All **188 screenshots**: 85 Light, 85 Dark, 9 Borders Light, 9 Borders Dark. I opened seven at full size and the rest on contact sheets, with pixel measurements taken from the originals.
- All **188 accessibility trees**, through the 25,035 rows of `measurements.csv`. I opened only a few raw tree files directly.
- `anchors.csv`, `timings.csv`, `timings.txt`, `menus.txt`, the test results, and the relevant parts of the frozen Mac source.
- **Guide:** the critique process, rubric, both checklists, principles, color, exemplars and the Mac fit section in full or nearly so. I read parts of the anti-patterns, gallery and research files, and only the headings of `contrasts.md`.

**Advance exposure.** Session hooks showed a truncated list of project notes, commit titles, and a git status naming a modified `UI-GRADE.md`. I saw no grades in them and did not open that file. Another reviewer's report was in this folder when I came to write mine; I saw its file name only. The brief itself lists the owner's decisions.

## 2. Flows

### Stability

| Flow | Rows or frames | Result |
|---|---|---|
| Hide Inspector, leave, return, reselect, Down Arrow | 03–09, t03–t08, m03–m08 | A hidden Inspector stays hidden on return. A click or arrow key opens it. Same in both appearances. |
| Sort by Length, reverse, restore | 02a–02c | Order changes; no anchor moves. |
| Filter, empty result, clear | 10–12, t09–t10, m09–m10 | The search field grows 16–24 pt in place. Selection clears and is not restored. |
| Remove, Undo, type while Undo is held | 41 → 42 → 44 | **0 of 156 matched nodes moved more than 2 pt** in either appearance. “Inflation” and the row selection stayed; the driver asserts focus just before 44. |
| Show Restored Entries | 44 → 45 → 45b | Clears the filter and selects the restored row. “Up to date” returns and Redo stays. |
| Pane swap at minimum width | m02 → m03 → m05 | The list shifts 225 pt after a row click, as designed. |

`anchors.csv` has 40 steps per appearance with a move over 2 pt. Each follows a user action or a test resize.

### Response times

Input to the first frame showing the result, five samples each at 1180 pt. Hardware: Tart VM, VirtualMac2,1, 4 CPUs, 8 GiB, local demo server.

| Action | Light p75 / max (ms) | Dark p75 / max (ms) |
|---|---:|---:|
| Sidebar → New this week | 874.1 / 1657.3 | 971.7 / 1442.0 |
| Select Episode → Inspector opens | 500.2 / 731.0 | 800.5 / 813.2 |
| Select Episode → Inspector already open | 449.9 / 777.0 | 368.8 / 632.6 |
| ⇧⌘N → New Playlist sheet | 1344.8 / 2113.4 | 863.5 / 927.1 |
| ⇧⌘N → Name field has focus | 522.5 / 619.9 | 278.0 / 335.3 |
| ⌘, → Settings | 446.4 / 686.6 | 539.5 / 555.6 |
| Final “e” in rice → filtered list | 572.9 / 711.5 | 556.0 / 800.2 |

**Limits.** Host load varied widely, and the same action differs by up to 481 ms between appearances. The timings end at the result, so they cannot show an earlier pressed or selected state. They do not establish speed on a physical Mac. Keystroke echo, scrolling, hangs and dragging were not measured.

### Cross-screen inventory

“Source” means I read the code but have no capture.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| View / Starred | Status row | Status row, Retry (source) | None | Status row | No Matching Episodes, two actions | None | Toolbar Play | Rule summary above the table |
| Library Search | Status row | Status row (source) | None | Status row | Not captured | None | Toolbar Play; Create View… | Scope token |
| Playlist | “Undone: …” in status row | Status row (source) | Rewind sheet (source) | Status row, named | No History, Play This Playlist | None | Toolbar Play | Text in the empty state |
| Subscriptions | Status row | Status row (source) | None | Status row | Not captured | None | Open a row | None for the dim Download Rules button |
| Podcast page | Status row | Not captured | Two-click Unsubscribe (source) | Status row | Not captured | None | Toolbar Play | None |
| Now Playing | Not captured | Player and window subtitle (source) | Device choice (source) | Not captured | No Chapters, points to Details | None | Player Play | None |
| New Playlist | Opens the new Playlist (source) | In the sheet (source) | None | – | – | Sheet | Create Playlist, trailing | Placeholder |
| Settings | Change applies live | Under the field, Retry (source) | Bring Over sheet (source) | – | – | None | None | Footers |

**Mismatches**

- **Filtering closes the Inspector at 1180 and 960 but not at 760.** There it stays open on “Select an Episode” (10 and t09 against m09).
- **The Inspector button follows the same split.** With no selection it is dim at wide sizes and enabled at 760 (02 against m02).
- **Playlist tabs change place and style.** They are gray in the toolbar at 1180 and accent-colored in the content at 960 and 760.
- **All Views icons use a darker blue than the sidebar's in Dark.**
- **“2 next” and “2 after current”** name the same count on one Now Playing screen.

## 3. Checklist

S = screenshot, F = flow measurement, C = frozen source. A pass on C alone describes the implementation; I did not see it run.

| ID | Verdict | Severity | Evidence |
|---|---|---|---|
| FLOW-01 | pass | – | F: 40 steps per appearance have an anchor move over 2 pt; each follows a click, key press, navigation or test resize. 42→44, the only unprompted completion, moved 0 of 156 matched nodes per appearance. |
| FLOW-02 | pass | – | F: search_focus is true at 42; the driver asserts focus just before 44. Field stays at x 1323.5, w 131.5; list does not scroll. |
| FLOW-03 | pass | – | F: “Inflation”, typed while Undo was held, is unchanged at 44 in both appearances. |
| FLOW-04 | N/O | – | Undo, Redo and Show Restored Entries are fully visible at 1180 (41, 44). That flow was not run at 960 or 760, the width the check asks for. |
| FLOW-05 | pass | – | S: Chapters/Details and Up Next share a top edge (25, t16, m16); list and Inspector meet the toolbar together. |
| FLOW-06 | pass | – | S/C: empty sidebar sections print “No …”; captured headings all have content or an empty state. |
| FLOW-07 | pass | – | S: Play leads the same toolbar group on every list; sheet action is trailing. Drift is 3–38 pt between screen kinds. |
| MENU-01 | pass | – | menus.txt: PodList, File, Edit, View, Podcast, Saved Views, Episode, Playlist, Controls, Window, Help. |
| MENU-02 | pass | – | menus.txt + C: toolbar, row, context, player and recovery actions each have a menu item. Column-header sorting has none; I treat it as a table control. |
| MENU-03 | pass | – | menus.txt: unavailable items stay listed and dimmed; Play/Pause, Show/Hide and Star/Unstar titles follow state (C). |
| MENU-04 | pass | – | menus.txt: verb phrases, ellipses where input follows. “Devices…” and “Now Playing” are nouns. |
| MENU-05 | pass | – | menus.txt: one submenu level. No app-supplied menu icons in source. |
| MENU-06 | pass | – | menus.txt: only the system alternates (Close All, Minimize All, Zoom All). |
| APP-01 | N/O | – | About is present; its panel and copyright text were not captured. |
| APP-02 | pass | – | S/F: ⌘, opened a separate Settings window in 10 of 10 timed runs. |
| APP-03 | N/O | – | XCUI lists no Services item (24 pt gap in the App menu); selection services were not exercised. |
| APP-04 | pass | – | menus.txt: Hide, Hide Others, Show All, Quit in order; standard system items. |
| FILE-01 | pass | – | C/menus: New View ⌘N, New Playlist ⇧⌘N, Import OPML ⌘O. The app has no document type. |
| FILE-02 | N/A | – | Not a document app; no recent documents. |
| FILE-03 | pass | – | menus.txt: Close and Close All present; native tab commands in Window. |
| FILE-04 | N/A | – | No documents to duplicate. OPML export is a library copy. |
| FILE-05 | N/A | – | No printing feature. |
| EDIT-01 | pass | – | S/menus: Undo and Redo lead Edit; the status row and C name the edit (“Undo Remove from Playlist”). |
| EDIT-02 | pass | – | C/menus: Cut, Copy, Paste, Delete, Select All; the table implements copy, delete and select all. |
| EDIT-03 | pass | – | C/menus: Find submenu kept. ⌘F goes to native Find in document text, otherwise Library Search. |
| EDIT-04 | pass | – | menus.txt: Spelling, Substitutions, Transformations, Speech, Dictation, Emoji. |
| EDIT-05 | pass | – | C: Copy writes text and URL; drags add an Episode type. |
| FMT-01 | N/A | – | No formatted-text editing. |
| FMT-02 | N/A | – | Depends on FMT-01. |
| VIEW-01 | pass | – | menus.txt: sidebar, Inspector, text size, full screen. |
| VIEW-02 | pass | – | menus.txt/C: Show/Hide titles match pane state. |
| WMENU-01 | pass | – | menus.txt: Minimize, Zoom, Bring All to Front. |
| WMENU-02 | N/O | – | Zoom present; its toggle was not exercised. |
| WMENU-03 | N/O | – | Only one Library window was open, so list order is unseen. |
| HELP-01 | pass | – | menus.txt/C: Help is last; PodList Help is task help with shortcuts. |
| HELP-02 | pass | – | menus.txt: system search field kept; one extra item, Getting Started. |
| KEY-01 | N/O | – | Arrow, Return, Space and menu routes are in source and partly driven. Full Keyboard Access was not run. |
| KEY-02 | pass | – | C: standard keys keep their meaning; ⌘E and D combinations deliberately left alone. ⌥⌘F (focus the search field) is unused. |
| KEY-03 | pass | – | C: frequent commands use ⌘ and ⇧⌘; no custom Control key. Option appears in about ten pairs, the upper end of “sparingly”. |
| KEY-04 | N/O | – | The new sheet focuses Name with a visible ring (21, m13). Tab order and other focus rings were not recorded. |
| KEY-05 | pass | – | C: symbols ordered ⌥⇧⌘; menu glyphs are system drawn. |
| KEY-06 | N/O | – | SwiftUI may remap ⌘[ and ⌘+; no other layout was tested. |
| KEY-07 | pass | – | C: native table and scroll views; Space is the documented playback key in lists. |
| KEY-08 | pass | – | C: PodList Help has a shortcut table, including Space and Return. |
| TEXT-01 | N/O | – | Native fields and interpretKeyEvents in source; bindings not exercised. |
| TEXT-02 | N/O | – | Menus present; effects on text not exercised. |
| WIN-01 | pass | – | S/trees: close, minimize and full screen on every Library frame; Settings dims two as intended. |
| WIN-02 | N/O | – | Gray unfocused lists are visible (06, 44). No inactive window was captured. |
| WIN-03 | pass | – | S: 1180, 960 and 760 frames show no overlap; panes swap at 760. Long player titles truncate. |
| WIN-04 | pass | – | S: titles name the View, Playlist or Podcast. |
| WIN-05 | pass | – | S/C: playback-only bar; actions are in Controls; a playback error also reaches the subtitle; lists get a bottom inset equal to the bar. |
| WIN-06 | N/O | – | Full screen not entered. |
| WIN-07 | pass | – | C/menus: Open in New Window for Views and Playlists. |
| WIN-08 | pass | – | C/menus: New Window; Add Podcasts and Help are separate windows. |
| WIN-09 | N/O | – | Title-bar drag and double-click not exercised. |
| WIN-10 | N/O | – | Only settled sizes were captured. |
| TOOL-01 | pass | – | S: navigation and title lead; actions central; search and Inspector trail. |
| TOOL-02 | pass | – | S: no overflow at the default width; search narrows and tabs move below at 960 and 760. |
| TOOL-03 | **fail** | minor | S 16, 20: tabs, actions, search and Inspector form four groups after the leading controls; the guide asks for about three. Conflicts with the owner’s grouped toolbar; not proposed for change. |
| TOOL-04 | pass | – | S: borderless symbols, including Back; no false primary. |
| TOOL-05 | pass | – | S: toolbar items in the frame; switches stay in Settings. |
| TOOL-06 | pass | – | S/C: fixed toolbar; sidebar and Inspector each return by button, menu and key. |
| SIDE-01 | pass | – | S 01: leading and visible at launch size. |
| SIDE-02 | pass | – | S: section and item, two levels. |
| SIDE-03 | pass | – | S 04–08/C: button, menu and shortcut for both panes. |
| SIDE-04 | pass | – | S: selected destination stays highlighted, gray without focus. |
| SIDE-05 | pass | – | S: hairline dividers at all widths. |
| SIDE-06 | N/O | – | C: sidebar opts out of app text scaling to follow macOS. No other system size was captured. |
| SET-01 | pass | – | S 27–32: app options in Settings; Playlist and Subscription options stay with their object. |
| SET-02 | pass | – | C: Theme is System, Light or Dark; default is System. |
| SET-03 | pass | – | S/trees: six fixed panes, selection shown, size follows pane, two window buttons dimmed. |
| SET-04 | pass | – | S/C: title matches pane; the last pane is stored. |
| SET-05 | pass | – | C: controls save on change; server connection is an explicit action. |
| SET-06 | N/O | – | Relaunch not recorded. |
| DLG-01 | pass | – | C: alerts cover a bad link, permanent deletion, recovery and choosing a playback device. |
| DLG-02 | pass | – | C: titles state the situation; messages state the consequence. |
| DLG-03 | pass | – | C: Delete Permanently/Cancel, Open Without Them/Cancel. |
| DLG-04 | pass | – | S/C: Cancel leading, action trailing; Esc and ⌘. route to Cancel. |
| DLG-05 | pass | – | C: destructive roles; Cancel is available. |
| DLG-06 | pass | – | S 21, m13: one compact sheet attached to its window. |
| DLG-07 | pass | – | S: Cancel with Create Playlist. |
| DLG-08 | N/O | – | Add Podcasts is a utility window in source; activation behavior unrecorded. |
| DLG-09 | N/A | – | No popovers in the Mac source. |
| CTRL-01 | pass | – | S: pop-ups, switches and segments suit their choices. |
| CTRL-02 | N/A | – | No checkbox hierarchy. |
| CTRL-03 | pass | – | S/C: Name label persists; pairing code uses a secure field. |
| CTRL-04 | pass | – | C: 88 pt number fields, locale parsing, field-level error. |
| CTRL-05 | N/O | – | No pressed frame. |
| CTRL-06 | pass | – | S/C: More holds Episode commands; Play and Add stay outside. |
| CTRL-07 | pass | – | S 10, 13, m02b: “This list”, “List” or “Library” token; no history. |
| CTRL-08 | pass | – | S 42/C: “Undoing…” spinner; imports show progress and can be cancelled. |
| LIST-01 | pass | – | S/trees: outline for the sidebar, tables for Episodes. |
| LIST-02 | pass | – | S: Episode, Published, Length, State. |
| LIST-03 | pass | – | F 02a–02c: Length sorts, then reverses; columns are resizable (C). |
| LIST-04 | pass | – | S: 43 pt rows; middle ellipsis keeps both ends, though m03 is down to “Who se…of rice?”. |
| LIST-05 | N/O | – | Section state is stored (C); collapse and relaunch not recorded. |
| LIST-06 | pass | – | S: selection and the chooser’s checkmark are clear. |
| LIST-07 | pass | – | F/C: click focuses, Down moves (09); type-select, Return and double-click in source. |
| DATA-01 | pass | – | C/F: drafts and pending edits persist; the held Undo lost nothing. Quit was not driven. |
| DATA-02 | N/A | – | No manual document saving. |
| DATA-03 | N/A | – | No document versions. |
| DATA-04 | pass | – | F/C: Undo then a named Redo (41–45b); history has several steps in source. |
| DATA-05 | pass | – | F 45: Show Restored Entries clears the filter and selects the restored row. |
| DATA-06 | N/O | – | Destination, selection, scroll and pane widths are saved in source; relaunch not recorded. |
| DATA-07 | pass | – | C: native open and save panels; name PodList.opml offered. |
| DATA-08 | N/A | – | Not a document app. |
| DRAG-01 | pass | – | C: Episodes drag to Playlists and other apps; OPML and links drop in; menus do the same. |
| DRAG-02 | pass | – | C: same table moves, otherwise copies; Option is read at drop. |
| DRAG-03 | pass | – | C: drops use the undoable edit path. |
| DRAG-04 | pass | – | C: one item per row; Episode type, URL, then text. |
| DRAG-05 | N/O | – | No drag captured. |
| DRAG-06 | N/O | – | No drag captured. |
| DRAG-07 | N/O | – | No drag captured. |
| PTR-01 | pass | – | C: Episodes, Views, Playlists, Podcasts and history rows have context menus. |
| PTR-02 | pass | – | C: Episode menu has two groups and sets no key equivalents. |
| PTR-03 | N/O | – | Pointer shapes not recorded. |
| PTR-04 | pass | – | C: tooltips on toolbar, row, Inspector and player icons. |
| PTR-05 | **fail** | minor | C, inferred: the table overrides menu(for:) and pops its own NSMenu without calling super, so AppKit’s target outline is bypassed. Commands do target the clicked row and keep the selection. No capture. |
| APPEAR-01 | pass | – | S/C: both appearances coherent; System leaves macOS in charge. Live switching not recorded. |
| APPEAR-02 | pass | – | S/C: brand color under Multicolor, user accent otherwise. With Show Borders on, sidebar icons turn system blue beside brand-blue selection. |
| APPEAR-03 | N/O | – | Show Borders adds edges to custom controls. Increase Contrast and Reduce Transparency are coded but not captured. |
| APPEAR-04 | **fail** | major | Measured: Dark selected Settings label 1.73:1, below the guide’s 2.5:1 floor; its icon 1.44:1. Also Dark All Views icons 2.47:1; search placeholder 4.05 Light, 3.65 Dark; Light toolbar subtitle 3.95. |
| APPEAR-05 | pass | – | C: Reduce Motion removes the Now Playing and search animations. |
| APPEAR-06 | pass | – | S/C: glass on player, search and action strip; rows and notes are plain. |
| APPEAR-07 | pass | – | C: regular glass, with an opaque bordered fallback. |
| APPEAR-08 | pass | – | S: native bars and sidebar. Sidebar rows blur under the window buttons at 760, as the system draws them. |
| APPEAR-09 | pass | – | S: consistent SF Symbols. |
| APPEAR-10 | pass | – | S: controls read apart from rows. |
| APPEAR-11 | N/O | – | Frames are settled; transitions were not sampled. |
| TYPE-01 | pass | – | S/C: 13 pt body, 10 pt captions; hierarchy by weight and gray. |
| TYPE-02 | pass | – | S: Regular to Bold; one family. |
| TYPE-03 | pass | – | S/C: system font. |
| TYPE-04 | pass | – | S/trees: 28 pt Inspector actions, 32×20 pt steppers, 43 pt rows. |
| TYPE-05 | pass | – | S/C: normal leading; row limits lift above 100%. |
| TYPE-06 | pass | – | S 24, 26: description about 77 characters a line, Details about 65. The one full Inspector line is about 42. |
| TYPE-07 | pass | – | S: no all-caps text; underline only for links. |
| TYPE-08 | pass | – | S/C: curly quotes, … and dashes. |
| RESP-01 | **fail** | major | F: all 14 p75 rows exceed 200 ms, from 278.0 (Dark, Name focus) to 1,344.8 ms (Light, New Playlist sheet). No busy sign is recorded for the case past 1 s. VM timings of the result; an earlier highlight may exist. |
| RESP-02 | N/O | – | The rice test times filtering, not character echo. |
| AX-01 | N/O | – | All enabled app controls in the 188 trees have a name; only native window buttons are blank. Speech, and the View editor, Add Podcasts, Stats, Subscription Settings and Help windows, were not captured. |
| AX-02 | pass | – | S: State text or symbol, Current Entry label, checkmark, speaker. |
| AX-03 | N/O | – | C: text scales 100–200%. No enlarged frame shows content retained. |
| AX-04 | N/O | – | Move Up/Down and menus replace gestures (C); assistive input not run. |
| AX-05 | pass | – | C: playback starts by request; Play, Pause and Stop always available; Show Notes as text. |
| COPY-01 | pass | – | S: specific verbs; Episode and Entry are used distinctly. Menu “Saved Views” is “Views” in the sidebar. |
| COPY-02 | pass | – | C: authored messages say what failed and what to try. No error frame. |
| COPY-03 | pass | – | S 11, 18, 25: empty states offer Edit View, Clear Search, Play This Playlist or point to Details. |
| COPY-04 | **fail** | minor | S 27–32: sentence-case “Volume boost”, “Check feeds”, “Pairing code or link” sit beside title-case “Text Size”, “Server Address”, “Enable MCP Server”. Some tooltips are full sentences. |
| COPY-05 | N/A | – | No generated content. |
| START-01 | N/O | – | Launch not recorded. |
| START-02 | pass | – | C: Getting Started can be hidden and reopened from Help, Window or Settings. |
| START-03 | pass | – | C: three short task steps; Help is one click away. |
| START-04 | N/O | – | No Mac permission request found in source; the bundle’s privacy keys are absent. |
| START-05 | N/O | – | Same limit as START-04. |
| START-06 | pass | – | C: works on this Mac without an account; pairing is only for a server. |
| START-07 | N/A | – | The app creates no accounts. |
| SYS-01 | pass | – | C: play, add, mark, search and list intents, plus App Shortcuts. |
| SYS-02 | N/O | – | C: an Add to PodList service handler exists; its bundle declaration is not in the evidence. |
| SYS-03 | pass | – | C: podlist:// links for Episodes, Playlists, Views, Subscriptions. |
| SYS-04 | pass | – | S/C: system Share for Episodes and Podcasts. |
| SYS-05 | pass | – | C: Spotlight items in release builds, by owner decision. |
| SYS-06 | pass | – | C: shared podcast links and OPML files route into Add Podcasts. |
| SYS-07 | N/A | – | No Dock state is needed; Now Playing carries playback. |
| EXTRA-01 | N/A | – | No menu bar extra. |
| EXTRA-02 | N/A | – | Depends on EXTRA-01. |
| EXTRA-03 | N/A | – | Depends on EXTRA-01. |
| EXTRA-04 | N/A | – | Depends on EXTRA-01. |
| FOOT-01 | N/O | – | No size, launch, memory or CPU record. |
| FOOT-02 | N/O | – | No scroll or hang trace. |

**Totals:** 111 pass, 5 fail, 36 N/O, 17 N/A; 169 IDs. **Coverage: (111 + 5) ÷ (111 + 5 + 36) = 76.3%.**

The two blocker-severity checks left open are KEY-01 and AX-01. Neither has a contrary finding, but the evidence cannot clear them.

## 4. Scores

| Category | Score | Cap |
|---|---:|---|
| Typography | 8.0 | – |
| Hierarchy | 7.4 | – |
| Spacing & density | 7.4 | – |
| Color & contrast | 6.7 | 6.9, APPEAR-04 |
| Iconography | 7.6 | – |
| Consistency & polish | 7.5 (stability: Light 8.3, Dark 8.3) | Strong band limit, 8.9 |
| Clarity | 7.6 | – |
| Platform fit | 8.5 | – |
| Interaction & feedback | 6.9 | 6.9, RESP-01 |
| **Overall** | **7.6** | 8.7 (lowest + 2.0) |

**Typography 8.0.** *Strong; `hierarchy`, `craft`.* Weight and gray carry the structure from title to podcast name to metadata, and durations align. At 760 pt, titles shrink to “Who se…of rice?”. Much supporting text is 10 pt, the minimum.

**Hierarchy 7.4.** *Strong; `content-first`.* The table leads and glass stays on controls. Four Play controls can be in view at once: toolbar, row, Inspector and player. At 1180 the 180 pt artwork pushes In Your Playlists down to the player and Show Notes below it (03). Behind Now Playing, a clipped “Views” heading and slivers of the sidebar remain visible (25).

**Spacing & density 7.4.** *Strong; `craft`.* Rows are 43 pt throughout and columns reflow sensibly. Small misalignments keep it from going higher:

- Row titles and podcast names start about 2 pt apart (03).
- Subscriptions has a doubled header rule (01).
- “Downloads on This Mac” is indented differently from its neighbors (23).
- “Upcoming Entries” is inset from “Up Next” (25).

**Color & contrast 6.7.** *Competent, capped; `color-restraint`, `accessibility`.* Restraint is good: one accent, meaningful selection, and secondary text from 4.53:1 to 6.29:1. Light alone would be about 7.8. Dark is lower because the selected Settings label is 1.73:1, its icon 1.44:1, and the All Views icons 2.47:1.

**Iconography 7.6.** *Strong; `conventions`.* One SF Symbols family with names and tooltips. Every View shares one glyph, so those icons do not help tell Views apart. The five-icon Inspector strip relies on tooltips.

**Consistency & polish 7.5.** *Strong; `stability`, `craft`.* Pending, done, Undo and Redo share one place and one wording pattern. The width-dependent Inspector behavior and the slivers behind Now Playing hold it back.

- **Stability 8.3 in both appearances.** The held Undo is excellent. The Inspector mismatch and the untested narrow Undo keep it below Exemplary.

**Clarity 7.6.** *Strong; `plain-language`, `feedback`.* Search scope, Current Entry and named Undo are easy to understand. Weaker spots are the unexplained dim “Edit Download Rules…”, the bare “Stream” group heading, the setting “Play puts an Episode”, and “Newest Published first” beside “This window: Shortest first”.

**Platform fit 8.5.** *Strong; `conventions`, `discoverable-commands`.* Looks 8.4 and Behaves 8.6 give (8.4 + 2 × 8.6) ÷ 3 = 8.5. **Verdict: Native.** The menu bar is complete, Settings is a real six-pane window, and the source supports extra windows, drag and drop, links, Share, Shortcuts and Spotlight. The player is heavier and more opaque than the bar in Apple Podcasts, which is plainly the app's own design.

**Interaction & feedback 6.9.** *Capped; `feedback`, `forgiveness`, `keyboard-efficiency`.* Without RESP-01 I would give about 8.2, for keyboard-driven lists, named multi-step Undo and recovery that respects current work.

**Overall 7.6.** PodList serves its main task well and belongs on a Mac. Slow recorded results hold it down most.

### What kind of claim each point is

**Observed:** contrast values, response times, positions, focus and query retention, the Inspector mismatch, truncation, and the slivers behind Now Playing.

**Implementation risks, not observed:**

- The context menu probably lacks the system's target outline (PTR-05).
- Full Keyboard Access, spoken VoiceOver output, relaunch, 200% text, Increase Contrast and Reduce Transparency are untested.
- ⌘F leaves the current list for Library Search. I found no shortcut that focuses “Search This List”.

**Preferences, not failures:** smaller Inspector artwork, a lighter player, distinct View icons, and one phrase for the queue count.

### Conflicts with owner decisions

These are scored as the brief asks. I do not propose reversing any of them.

| Decision | Guide conflict | Effect |
|---|---|---|
| Brand accent in Dark Settings | APPEAR-04, major | Caps Color at 6.9 |
| Grouped Playlist toolbar | TOOL-03, minor | No cap |

The guide allows the other listed choices, or the evidence does not test them.

## 5. Next step

**Priority: RESP-01, response time.** There is no blocker. The lowest category is Color, but the failure that caps it is the owner's Dark accent. The next major failure is response time, and opening a list is the primary task.

**Likely cause.** This is inference from a few phase timings:

- **Inspector:** a large part of the time falls after the Inspector body is evaluated and before its first frame. That phase is 300.7 ms Light and 344.7 ms Dark when the pane opens, against 112.7 and 197.2 ms when it is already open. The rest is mostly input reaching the selection handler.
- **Lists and New Playlist:** there is no phase data, so I cannot name a cause.
- **VM load** may account for much of all of these.

**Candidates**

1. **Measure the first acknowledgment on a physical Mac.** Record when the sidebar or row highlight first appears, along with the result, over at least five runs.
   - *Success:* p75 of 200 ms or less to the first visible response for each action, and a busy sign for anything unfinished at 1 s.
   - *Tradeoff:* it may show there is nothing to fix. It changes no interface.
   - *Affects:* Interaction, and possibly Overall.
2. **If the highlight is late, show it and the new title before loading rows.**
   - *Success:* highlight at 200 ms or less p75, with no anchor moving more than 2 pt when rows arrive.
   - *Tradeoff:* the list may be briefly empty, so old rows must not appear under a new title.
   - *Affects:* Interaction and stability.
3. **If the Inspector is late, draw its heading and summary first, then the rest.**
   - *Success:* the open-pane phase drops to about the already-open figure, and artwork and buttons stay put.
   - *Tradeoff:* lower sections fill in later, so they need reserved space.
   - *Affects:* Interaction and stability.

All three keep the layout, glass, accent, terminology and pane behavior.

**Reasons to leave it as is:** the misses come from a loaded VM, an earlier highlight may already meet the limit, and the current flow is unusually stable. Do candidate 1 before changing any code.

**Small follow-ups that conflict with no owner decision:** give the Dark All Views icons the sidebar's lighter blue, make filtering treat the Inspector the same at every width, and use one capitalization style for Settings labels.
