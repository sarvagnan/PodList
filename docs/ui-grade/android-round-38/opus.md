# PodList for Android, round 38: independent grade (Opus)

Reviewer: Claude Opus 5.5, acting as the review sub-agent. Method: UI_Guidelines at `0c0e8dd`, full audit per `CRITIQUE.md`. Evidence: frozen `podlist-grading/android-38/` only. I ran no builds, launched no devices, did no capture, delegated nothing, and made no commits or syncs.

## Calibration (seven visual categories, before viewing PodList)

| Category | Things `02-project-headings` | BBEdit `30-settings-menus-and-shortcuts` |
|---|---:|---:|
| Typography | 8.8 | 6.8 |
| Hierarchy | 8.7 | 6.4 |
| Spacing & density | 8.8 | 6.3 |
| Color & contrast | 7.4 | 6.2 |
| Iconography | 8.4 | 5.8 |
| Consistency & polish | 8.5 | 6.0 |
| Clarity | 8.6 | 7.0 |
| Mean | 8.46 | 6.36 |

BBEdit was marked down for the sidebar labels truncated despite spare room ("FTP/SFTP Bro…", "Preview Wind…"), the light-grey "click to set" placeholders, mixed skeuomorphic pane icons, and the sidebar clipped under the title bar.

## Disclosure of prior exposure

- The SessionStart hook printed `bd` project memories. I saw only its preview: build, emulator and lint notes, with no PodList scores. I did not open the persisted full output.
- The auto-memory index holds one line about "grill-with-docs". It is unrelated.
- The git status listed `UI-GRADE.md` as modified, and the worktree list includes a branch named `t3/grade-mac-round-19`. I saw the names only, not their contents.
- `examples/grades/README.md` shows the reference calibration averages and the published Android example grades (Niagara, BuzzKill, Solid Explorer, Google Calendar). None of these is a PodList grade.
- I did not read `BRIEF-draft.md`, `BRIEF-indexed.md`, any other review, any past PodList grade, issue records or history.

## Evidence used and images reviewed

**Images reviewed:** about 700 distinct PNG frames out of 885 pairs. Most were read as labelled contact sheets. About 25 were read at full resolution or as measured crops.
- **APKsim (`sim/`):**
  - phone light and dark: all;
  - tablet light and dark: most;
  - fold light: all;
  - fold dark: 12 frames.
- **Phone emulator:** `behaviour`, `editing`, `probes`, `lifecycle`, `feedback`, `large`, `player`, dark F1–F4, plus `settings`, `audio`, `trim`, `reveal`, `fallback` and `supplement` for the phone.
- **Tablet emulator:** `behaviour` (including `03-rotated` at full size), `probes`, `lifecycle`, `editing`, `feedback`, `large`, `player`, `supplement`.
- **Fold emulator:**
  - `behaviour`, all 17 frames, with `03-1-tabletop` and `07-1-tabletop` at full size;
  - `probes`, all 30 frames, covering cover, tabletop before and after scroll, and cover Search;
  - `large` (27), `editing` (20), `lifecycle` (4), `feedback` (22), `player` (9) and dark F4 (9);
  - `settings`, `audio`, `trim`, `reveal`, `fallback` and `supplement` for the fold: 54 frames.
- **Partly reviewed:** tablet `settings`, `audio`, `trim`, `reveal` and `fallback` frames, and tablet light and dark emulator F1–F3. For these I relied partly on the matching sim frames and on the phone and fold sequences, which run the same scripts.

**Reliance on trees:** I read names, roles, checked state and bounds from UI Automator XML (emulator) and Compose JSON (sim). No verdict rests on a tree alone. Every accessibility claim was checked against the matching PNG.

**Other sources:**
- logs: `feedback.log`, `lifecycle.log`, `probes.log`, `settings.log`, `matrix.log`, `extra.log`, `fold-*.log`, `no-cover-server.log`;
- `measurements.log` and `focus-measurements.log`, used only as cross-checks: I re-measured on pixels myself;
- `comparison.tsv`;
- `tests.txt` (all three devices: `OK (9 tests)`);
- `checks/`: 61 JUnit reports, 659 tests, 0 failures. I read the assertions in `AdaptiveLayoutTest.kt`, `UiStabilityTest.kt` and `SheetFeedbackTest.kt`;
- frozen Compose source.

**Scripted steps actually reached:**
- The optional Listening stats tap in `editing` was reached on the phone and the fold (`editing/03-listening`: the "Time listened" tiles and the 30-day chart).
- The `settings` pass reached the enabled audio toggles. Each was toggled on, then back off. The stats screen showed "No listening yet…" on the fresh profile.
- Trim, reveal and Undo/Redo outcomes were checked against the trees and the visible value, not the step names.

**Runtime split:** `comparison.tsv` has 93 reference anchors, and none differs from its APKsim counterpart by more than 0.41 dp. So no emulator fallback was triggered, and APKsim `visual` frames carry settled 100% light and dark content. System edges, keyboard, focus, large text, recovery, resizing and every fold transition are judged from emulator frames and XML.

---

## Frame

- **Task:** find Episodes through Views or Library, build and order Playlists, and control playback of the active Playlist. This works standalone on one device or against a private server.
- **Targets:** Android phone (Pixel 7, 411 dp compact); Android tablet (Pixel Tablet, 1280 × 800 dp expanded landscape, 800 × 1280 dp portrait); Android foldable (Pixel 9 Pro Fold: inner 852 × 883 dp, cover 443 × 994 dp).
- **Era:**
  - captures on Android 16 (API 36, Google APIs x86_64, SwiftShader), plus APKsim Android 17 (API 37);
  - build: compile SDK 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. This is plain M3, not Expressive;
  - current build: debug 0.1.0, SHA-256 `1c9820b9…cab5`;
  - settings in effect: light and dark at 100% font, light at 200% font, and the system contrast level 1.0 probe.
- **Posture:** sovereign media and library app, used in short, repeated sessions.
- **Audience:** perpetual intermediate.
- **Nearest exemplars:**
  - the Android gallery's Google Calendar, for adaptive rail and list-detail;
  - Pocket Casts-class players, for the domain;
  - Things, for craft. It is a reference, not a look to converge on.
- **Character (owner-fixed items marked ★):**
  - ★ three destinations: Views, Playlists, Library;
  - ★ View terminology and capitalised domain nouns (Episode, Entry, Playlist);
  - ★ PodList blue `#2b50c8` (light) and `#b8c4ff` (dark) as the single accent;
  - ★ artwork-led players without visible podcast or Episode names;
  - a quiet, Material-3 grammar with "Current Entry" markers;
  - an always-present mini player with a position counter ("1/4").
- **Owner decisions respected:** all ★ items. I score their effects but do not propose undoing them.

## Flows

**Tasks run:** these were automated by the capture team. I reviewed the frames and logs and ran nothing myself.
- F1 start playback from a Playlist;
- F2 Podcast → Episode → Add sheet (from both detail and row);
- F3 View → Add;
- F4 Now Playing → Sleep → Entries → Switch Playlist → back to mini;
- F5 Search;
- F6 Playlist draft across rotation or fold and background;
- F7 selection: long press and Ctrl+A;
- F8 Playlist tabs;
- F9 draft through process death;
- F10 validation, submit, Ctrl+Z and Ctrl+Shift+Z, system contrast, Tab and Shift+Tab, dark and 200% traversal, Help → Keyboard shortcuts;
- Settings audio controls, Trim silence Undo and Redo (with reveal), missing-cover fallback, and HTTP 503 sync failure and recovery.

**Widths:** phone 411 dp, plus landscape (rail). Tablet 1280 dp landscape, 800 dp portrait, and a freeform small window (`tablet/probes/11-window-request`), which reflows to the compact bottom-bar layout. Fold inner 852 dp in flat, book and tabletop postures, and the cover at 443 dp.

**Appearances:** light, dark, and 200% font (light). Contrast level 1.0 was tried in F10.

**Timing:** there were no timed runs and frames carry no timings, so RESP-01, RESP-02 and FOOT-02 are N/O. Step bounds come from each step's XML.

**Measurements (all re-measured by me unless marked):**

| What | Phone | Tablet | Fold | Source |
|---|---|---|---|---|
| Draft field and actions before → after rotate or fold and back | Name field 42,346 → 42,346 px (identical) | 1236,208 → 1236,208 | 1093,331 → 1093,331; on the cover it lays out to the cover width and returns exactly | `editing/23→25` XML, `measurements.log` cross-check |
| Process death | PID 12191 → killed → 12407; draft "Outdoors" restored | 12249 → 12469; restored | 14488 → none → 14707; restored | `*/lifecycle.log`, `lifecycle/03-f9-03-reopen.png` |
| Contrast level 1.0 on pixels ("Make active" / secondary label) | `#2b50c8` 6.46 → `#002781` 12.40 → 6.46; secondary 8.86 → 16.27 → 8.86; 3,908 px changed | 8.86 → 16.27 → 8.86; 4,115 px changed | 8.86 → 16.27 → 8.86; 5,238 px changed | `*/feedback/06,07,08` crops |
| Light text on `#faf8ff` | primary `#1b1b21` 16.27; secondary `#46464f` 8.86; unselected nav 8.06; time label 15.57 | same palette | same palette | sim and emulator crops |
| Accent | Play glyph white on `#2b50c8` 6.81; "Current Entry" 5.97 on `#efeffc`; "Episode · Nov 5" 6.18; Subscribed check `#176b39` 6.23 | same | same | crops |
| Non-text | slider inactive track `#777680` 4.07; focus outline 6.46 (vs page) / 5.55 (vs fill); selection checkbox 5.28; unchecked outline 8.86 | | checkbox 5.28 / 8.86 (`fold/probes/02-f7-02-selected`) | crops |
| Dark on `#121318` | primary 14.35; secondary 10.89; Play `#b8c4ff` 8.43–10.10; Subscribed `#80db9a` 11.06; slider 5.39; dark focus ring 10.93 | | | crops |
| Sizes | top bar 64 dp; mini player 72 dp; bottom bar 80 dp; targets 48 dp; expanded Play 112 × 88 dp; titles 16 sp; metadata and times 12 sp (`bodySmall`); labels 14 sp | Play 112 × 88 dp; landscape artwork about 512 dp in an 800 dp-high window; portrait artwork about 320 dp in an 800 dp-wide window, content spanning y ≈ 341–941 dp of 1280 | targets 48 dp at 390 dpi | XML bounds, `MainActivity.kt:226–229`, `PlayerPresentation.kt:535` |

**Flow failures:** one, `[FLOW-07]`, tablet and fold.
- On the Playlists destination, the History (Undo or Redo) action sits in the list-pane header while no detail route is open (`tablet/feedback/04c-after-snackbar.png`: "↷ + ⚙"). It moves to the detail-pane header at x = 2188–2284 px (1094–1142 dp) once a Playlist is open (`tablet/feedback/06-normal.png`).
- The fold shows the same switch: `fold/feedback/04c-after-snackbar.png` → `06-normal.png`.
- Settings shows it in the detail header (`supplement/tablet/18-toolbar.png`).
- The 48 dp slot is reserved with a Spacer, so nothing else shifts (FLOW-01 still passes). The action itself changes region within one destination.

## Cross-screen inventory

| Element | Phone | Tablet (expanded) | Fold inner | Fold cover |
|---|---|---|---|---|
| Destinations | bottom bar, 80 dp, 3 items | rail, 3 items | rail | bottom bar (`probes/11-closed`) |
| Screen title and add / search / settings | top bar, trailing icons | list-pane header | list-pane header | top bar |
| History action (Undo/Redo) | top bar, trailing, always | **list header when no detail; detail header when a detail is open** | **same as tablet** | top bar |
| Undo after an edit | snackbar above the mini player, then toolbar icon | snackbar bottom-centre of the window | same | same |
| Mini player | above the bottom bar | bottom of the content area | same | above the bottom bar |
| Expanded player | full-height sheet, bottom bar stays visible | artwork left, controls right; Entries opens as a left list | same; tabletop puts artwork above the hinge and controls below | phone layout |
| Sheets (Sleep, Add, Trim) | bottom sheet, full width | bounded bottom-right or detail-pane sheet | sheet in the detail pane | full-width bottom sheet |
| Settings-change feedback | Normalize and Mono get a snackbar; **Volume boost gets none** (toolbar Undo only) | same | same | – |
| Change-message wording | "Created…", "Moved…", "Restored…" vs "**Set** Normalize volume to On" | same | same | same |
| Selected navigation row | – | fill `#dfe1f9` plus a 4 dp blue leading bar | same | – |
| Episode detail action | "Episode · Nov 5" (date, not a name ★) | same | same | same |

**Mismatches:**
1. **History action region.** It changes region within a destination on two-pane layouts (tablet and fold). Screens: Views, Library, Directory and Playlists with no detail (list header) versus Podcast, View, Playlist and Settings detail (detail header).
2. **Settings-change feedback.** Volume boost confirms silently, while the adjacent Normalize volume and Mono audio show snackbars (`settings/*/02a-volume-after` vs `02b-normalize-after`, on all three devices). Undo is still available on the toolbar ("Undo: Set Volume boost to On").
3. **Message grammar.** Messages mix "Set X to On" with past-tense "Created/Moved/Restored".
4. **Shortened tab label.** At 200% the tab "Listening Timeline" is shortened to "Timeline" (`*/feedback/13-large-*`, `*/large/10-f1-01-playlists`). This is defensible, but the same tab has two names.

---

## Checklist

### Phone: full list (81 core IDs)

**Flow stability**
- **FLOW-01 pass.** Field and action bounds are identical across rotate and restore. The first-progress controls hold ("Play from here" and "Entry actions" bounds, asserted in `UiStabilityTest`).
- **FLOW-02 pass.** Search typing keeps focus. The first Back hides the keyboard and the second navigates (`matrix.log`). Undo scrolls only on request.
- **FLOW-03 N/O.** No asynchronous completion was probed during typing.
- **FLOW-04 pass.** The duplicate-name error sits inline under the field with the keyboard up (`phone/feedback/01-duplicate`). Snackbars sit above the mini player.
- **FLOW-05 N/A.** The phone shows no peer panels.
- **FLOW-06 pass.** Empty states exist: "No History yet…", "This Playlist has no Entries yet."
- **FLOW-07 pass.** One region per action on the phone.

**Keyboard**
- **KEY-01 pass (partial).** Tab reaches the toolbar, tabs and buttons, with no trap. Ctrl+P plays. Ctrl+F searches. Enter submits.
- **KEY-04 pass.** The focus outline is visible (6.46:1). Shift+Tab reverses (`feedback/11-reverse` → History). New Playlist focuses the Name field.
- **KEY-06 N/O.**
- **KEY-07 N/O.**
- **KEY-08 pass.** Settings → Help → Keyboard shortcuts lists Ctrl+F, Ctrl+P, Ctrl+A, Ctrl+Z and Ctrl+Shift+Z.

**Alerts, sheets, panels and popovers**
- **DLG-01 pass.** Routine actions use snackbars with Undo. No alerts were seen.
- **DLG-02 N/O and DLG-03 N/O.** No alert was observed.
- **DLG-04 pass.** Back dismisses sheets and menus (`player/05b-switch-dismissed`). "Discard draft" is not the default.
- **DLG-05 pass.** Destructive moves are undoable (Trash). Discard is a text button beside the filled Create.
- **DLG-07 pass.** Sleep, Trim and Shortcuts sheets have one completion action each, never Cancel, Done and Back together.
- **DLG-09 pass.** The Switch Playlist menu anchors to its button, and the row menu anchors to its row.

**Controls**
- **CTRL-02 pass.** Selection uses checkboxes. Toggles use `Role.Switch` or `Role.Checkbox` with checked state in the tree (`EditorComponents.kt:253,260`).
- **CTRL-03 pass.** Floating labels persist: "Name", "Search the Library", "Minutes", "Podcast name or feed address".
- **CTRL-04 pass.** Feedback is field-specific: the duplicate name, and Sleep rejecting invalid minutes (test).
- **CTRL-05 pass.** Prominence comes from style (filled Play and Create). Pressed states come from M3 ripple (code).
- **CTRL-06 pass.** Add and Play stay on the row, and the overflow holds Remove, Move up and Move down.
- **CTRL-07 pass.** Scope is named: "Search the Library", "Search Episodes" inside a Podcast. There is no history to clear.
- **CTRL-08 N/O.**

**Lists**
- **LIST-01 N/A.** No column data.
- **LIST-02 pass.** Contextual headings: "Latest Episodes", "5 Episodes", "Stream".
- **LIST-03 N/A.** No sortable columns.
- **LIST-04 N/A.**
- **LIST-05 N/A.** No disclosure rows observed.
- **LIST-06 pass.** Radios mark the chosen Trim value and Playlist. The selected destination is highlighted.
- **LIST-07 N/O.** Arrow keys and type-select were not probed.

**Documents and data safety**
- **DATA-01 pass.** Drafts survive rotation, background, fold and process death.
- **DATA-04 pass.** Ctrl+Z and Ctrl+Shift+Z work over several steps (`feedback/04`, `05`, `14-undo-again`). The toolbar labels name the step: "Undo: Move Playlist “Outdoors” to Trash".
- **DATA-05 pass.** Trim Undo scrolls the row back into view showing "Off", and Redo shows "Gentle" (`trim/phone/04-away → 05-undo → 06-redo`; `reveal/phone/01–04`).
- **DATA-06 pass (partial).** The screen and draft are restored after process death. A cold-launch scroll position was not probed.

**Drag and drop**
- **DRAG-01 pass.** The "Drag to reorder Entry" handle has a non-drag Move up and Move down (`large/12-f1-03-actions`). Settings also accepts an OPML drop (code).
- **DRAG-03 N/O, DRAG-05 N/O and DRAG-06 N/O.** No drag was performed.

**Pointer**
- **PTR-03 N/O.** The phone has no pointer probe.
- **PTR-04 pass.** Tooltips appear on keyboard focus: "Back", "Subscription settings", "New Playlist".

**Appearance**
- **APPEAR-03 pass.** The contrast change was confirmed on pixels, and dark is usable.
- **APPEAR-04 pass.** Every measured text value is ≥ 5.97 and every non-text element ≥ 4.07.
- **APPEAR-05 N/O.**
- **APPEAR-09 pass.** One consistent Material Symbols set.
- **APPEAR-10 pass.** Tonal buttons and blue actions are distinct from content.
- **APPEAR-11 N/O.** No mid-transition frames were sampled.

**Typography**
- **TYPE-02 pass.**
- **TYPE-03 pass.** The minimum is 12 sp (`bodySmall`).
- **TYPE-05 pass.** At 200% text reflows without clipping, and actions wrap 2×2 (`phone/large/*`).
- **TYPE-06 pass.** Show-notes measure is fine.
- **TYPE-07 pass.** No all-caps text.
- **TYPE-08 pass.** Curly quotes in “Outdoors”, "couldn’t", and the "×" in 1.0×.

**Writing and copy**
- **COPY-01 pass.** Labels are specific: Create Playlist, Play next, Play last, Start timer.
- **COPY-02 pass.** Errors give a reason and a next step: "There’s already a Playlist called “Default”."; "The server couldn’t sync. Showing local data. / Try again"; "Update your PodList server to change these settings."
- **COPY-03 pass.** Empty states have actions: Find Episodes, Show Entries, Add podcasts.
- **COPY-04 pass.**
- **COPY-05 N/A.** The app generates no content.

**Accessibility**
- **AX-01 pass.** Every icon control in the trees has its own name, for example:
  - "Back 15 seconds", "Speed 1.0×", "Sleep, Off";
  - "Open Playlist “Default” · 3 Entries after the current one";
  - "Now Playing: Deep Field · The quiet edge of the solar system · Entry 1 of 4".

  Switches are checkable with their state, and I found no unnamed clickable node. Live TalkBack was not observed.
- **AX-02 pass.** Selection shows a checkbox, the current item shows the "Current Entry" text, and errors are text plus outline.
- **AX-04 pass.** Every gesture has a button: Move up and down for drag, and Play and Star buttons for swipes.
- **AX-05 pass.** Nothing autoplays.

**Launch, onboarding, help, permissions and accounts**
- **START-01 pass.** Local data shows during the sync failure. Missing covers fall back to initials.
- **START-02 pass (partial).** The guide hides (`probes/20b-hide`) and stays findable in Help. Persistence across a later launch is not observed.
- **START-03 pass.** The guide and the Timeline explanation help in context.
- **START-04 N/O and START-05 N/O.** No permission prompt was seen.
- **START-06 pass.** "Start on this device" needs no account.
- **START-07 N/A.** The app offers no account creation.

**Edit commands, windows, toolbars, sidebars and settings**
- **EDIT-02 pass.** Ctrl+A selects all in the list, and text fields keep their own editing commands.
- **EDIT-05 N/O.** Share Episode exists but was not opened.
- **WIN-03 pass.** Rotation, landscape rail and 200% all work.
- **TOOL-06 pass.** Hidden Entries come back via "Entries · 3 next". The hidden guide is in Help.
- **SIDE-03 N/A and SIDE-04 N/A.** The phone has no split view.
- **SET-01 pass.** App settings are in one place, with per-podcast settings on the Podcast.

**Responsiveness**
- **RESP-01, RESP-02 and FOOT-02: N/O** (emulator).

**Phone totals:** pass 53, fail 0, N/O 19, N/A 9. **Coverage 53 / 72 = 73.6 %.**
- **N/O:** FLOW-03, KEY-06, KEY-07, DLG-02, DLG-03, CTRL-08, LIST-07, DRAG-03, DRAG-05, DRAG-06, PTR-03, APPEAR-05, APPEAR-11, START-04, START-05, EDIT-05, RESP-01, RESP-02, FOOT-02.
- **N/A:** FLOW-05, LIST-01, LIST-03, LIST-04, LIST-05, COPY-05, START-07, SIDE-03, SIDE-04.

### Tablet: differences from the phone

- **FLOW-05 pass.** The list and detail headers share a top edge ("Playlists" and "Outdoors" titles on the same baseline: `tablet/feedback/06-normal`).
- **FLOW-07 fail (minor).** The History action changes region, as described under Flows.
- **PTR-03 pass.** Hover highlights the row and its Play circle (`tablet/behaviour/11-hover`). Right-click opens "Play now / Add to a Playlist / Select Episode" at the pointer (`11-right`).
- **SIDE-03 N/O.** The Entries pane has a visible toggle, but no keyboard route was shown.
- **SIDE-04 pass.** The selected Playlist or Podcast keeps its fill plus a 6.46:1 leading bar.
- **WIN-03 pass, strengthened.** The freeform small window reflows to compact (`probes/11-window-request`). Rotation keeps the detail and playback.

**Tablet totals:** pass 55, fail 1 (minor), N/O 19, N/A 6. **Coverage 56 / 75 = 74.7 %.**

### Fold: differences from the tablet

- **FLOW-05 pass.** The panes share a top edge, and the split sits at x ≈ 1038 px, the hinge line.
- **FLOW-07 fail (minor).** Same as the tablet (`fold/feedback/04c` → `06`).
- **PTR-03 pass.** `fold/behaviour/11-hover` and `11-right`.
- **SIDE-04 pass. WIN-03 pass.** Inner flat, book, tabletop and cover each get their own layout.
- **DATA-01 pass, fold-specific.** The "Weekend" draft survives closed → cover → reopen (`editing/23 → 24-f6-03-closed → 25 → 26`).

**Fold totals:** pass 55, fail 1 (minor), N/O 19, N/A 6. **Coverage 74.7 %.**

**Failures by severity, all targets:** no blocker or major failures.
- **Minor:** `[FLOW-07]` on tablet and fold.

### Android platform signals

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | **Native.** Bottom bar with 3 equal destinations; top app bar with Up on inner screens; no Up at roots. | Native. The rail at expanded width replaces the bar. | Native. Rail inner, bar on cover. | `sim/phone/*`, `tablet/light/*`, `fold/probes/11-closed` |
| L2 Visual language | **Native.** Deliberate M3 with a single brand accent. Icons read clearly. | Native | Native | all appearances |
| L3 Density, text, frame | **Native.** 48 dp targets, 12 sp minimum, edge to edge, controls clear of the gesture bar and keyboard, 200% without clipping. | Native | Native, including the cover at 200% (`probes/11b-cover-large`) | XML bounds, `large/*` |
| B1 System navigation | **Native.** Back hides the keyboard first, then follows history. Back dismisses sheets and menus. Predictive-Back animation N/O. | Native | Native | `matrix.log`, `player/05b` |
| B2 Preferences and access | **Native.** Named controls, text scales, System default/Light/Dark appearance, system contrast followed. Live TalkBack N/O. | Native | Native | trees, `feedback/07` |
| B3 System surfaces and lifecycle | **Native (partial).** Process-death restore shown. Share Episode exists, but the Sharesheet was not opened. Notifications and permissions N/O. | Native (partial) | Native (partial) | `lifecycle.log` |
| L4 Uses the window | – | **Adapted.** Rail plus list-detail, and the Entries list beside the player. The portrait player uses only about 320 dp artwork, with content filling 600 of 1280 dp height. | **Native.** List-detail on the inner display; the player uses both halves in tabletop. | `tablet/behaviour/03-rotated`, `tablet/player/02` |
| B4 Input parity | – | **Native.** Visible focus, documented Ctrl shortcuts, right-click menu at the pointer, row hover. The hover tooltip timing is uncertain (550 ms caveat). | Native | `behaviour/09–11` |
| B5 Windowing and transfer | – | **Adapted.** The freeform small window reflows and rotation keeps state. Caption-bar clearance and cross-app drag were not shown. | Adapted | `probes/11-window-request` |
| B6 Connected displays | – | **N/O** | N/O | – |
| L5 Fold-aware layout | – | – | **Native.** The pane boundary falls on the fold. Tabletop puts the artwork above the hinge and the slider and transport below (`behaviour/03-1-tabletop`), and Library above with Podcast detail below (`07-1-tabletop`). No control straddles the hinge line. A physical hinge is N/O. | full-size crops |
| B7 Fold continuity | – | – | **Native.** Playback continues through book, tabletop, closed and flat. The Podcast detail and the Default Playlist detail are kept on the cover. The draft survives folding. Tabletop pre- and post-scroll frames agree (`probes/05a/05b`). | `behaviour/03-*`, `07-*`, `editing/24` |
| B8 Cover and inner | – | – | **Native.** The cover gets a true compact layout (bottom bar, full-width search with "quiet" query, dark and 200% variants), not a shrunk inner UI. | `probes/11–16` |

The tabletop step logged "display rotation is 3, wanted 1" before "verified rotation tabletop 1". This is a rig correction before the size settled, so it does not count against the app.

---

## Scores

Caps: no blocker or major failure on any target, so no category is capped. FLOW-07 is minor and counts only toward the stability sub-score.

### Phone

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.8 | Roboto at a restrained scale: 16 sp titles, 14 sp labels, 12/18 `bodySmall` metadata and times. Weight and colour (`#1b1b21` vs `#46464f`) carry the hierarchy. 200% reflows, actions wrap 2×2, and "Listening Timeline" shortens to "Timeline". Long metadata strings ("Market Hours · Nov 6 · In progress · 22:00 / 25:34") get dense. | legibility |
| Hierarchy | 7.5 | Clear title → list → metadata order, with the mini player subordinate. The artwork-led player (★) makes the cover the focal point, but the only text identity on the player is "Episode · Nov 5", so sighted people cannot confirm what is playing without opening it. The bottom bar stays visible under the expanded player, which weakens the player as a mode. | focus, ★ cost |
| Spacing & density | 7.5 | 72 dp rows, 48 dp targets, a consistent 16 dp gutter, an 80 dp bar. Listening-stats tiles break "Under 1 minute" across lines (`phone/editing/03-listening`). | rhythm |
| Color & contrast | 8.0 | Every measured pair passes with margin (16.27, 8.86, 6.46, 6.81; dark 14.35, 10.89, 8.43+). The single accent has one meaning. System contrast is honoured on pixels (12.40). The large saturated blue initials block in dark mode (fallback "DF") is the loudest surface in the app. | contrast, restraint |
| Iconography | 7.5 | One Material Symbols family; replay-15 and forward-30 glyphs with numerals; a clear queue glyph on "Entries · 3 next". The document glyph on "Episode · Nov 5" is generic. | familiar meaning |
| Consistency & polish | 7.5 (stability 7.8 light, 7.8 dark) | Components are consistent and the toolbar slot is reserved by a Spacer. Change confirmation is inconsistent (Volume boost silent vs Normalize and Mono snackbars), and message grammar is mixed ("Set … to On" vs "Created…"). | consistency, stability |
| Clarity | 7.6 | View and Playlist terms are used consistently. Empty states and errors give next steps, and the protocol-11 server state is explained in place ("Audio effects unavailable · Update your PodList server…"). The ★ no-names player costs glanceability for sighted users. TalkBack gets full names in "Now Playing: …", so the accessibility cost is compensated. | plain language |
| Platform fit | 8.4 | Looks 8.5 (L1–L3 Native). Behaves 8.3 (B1–B2 Native, B3 Native, partial). (8.5 + 2 × 8.3) ÷ 3 = 8.37. | conventions |
| Interaction & feedback | 8.3 | Ctrl+Z and Ctrl+Shift+Z over several steps with reveal-on-undo; a keyboard shortcut reference; drafts survive process death; inline validation disables Create; long-press selection, Ctrl+A and a select bar; focus rings with tooltips. Timings and drag are N/O. | forgiveness, feedback |
| **Overall** | **7.9** | It serves the main task well. It is calm, coherent and forgiving, and at home on Android. The holding weakness is Hierarchy and Spacing (7.5): the player's identity and the residual density polish. The 2.0-above-lowest cap (9.5) is not binding. | |

### Tablet

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.8 | Same scale as the phone, comfortable in panes. At 200%, list-detail remains (`tablet/large/*`). | legibility |
| Hierarchy | 7.3 | List-detail is clear and the selected row carries a bar plus fill. The player is weaker: in landscape the 512 dp artwork dominates and a 448 dp control cluster floats right with large empty bands (`tablet/player/02`). In portrait the content occupies y ≈ 341–941 dp of 1280 with about 320 dp artwork (`behaviour/03-rotated`). | focus, use of space |
| Spacing & density | 7.0 | Pane gutters and rows are good. The player's whitespace looks unplanned rather than calm, and the Sleep sheet covers the transport. | rhythm |
| Color & contrast | 8.0 | Same measurements as the phone. Contrast change confirmed (8.86 → 16.27 → 8.86). | contrast |
| Iconography | 7.5 | As phone. Hover and focus states read clearly. | familiar meaning |
| Consistency & polish | 7.0 (stability 7.0 light, 7.0 dark) | FLOW-07: the History action changes pane within one destination. The phone's feedback inconsistencies also apply. Otherwise components carry over cleanly. | consistency |
| Clarity | 7.5 | As phone. "Now in “Default”" usefully fills an empty detail pane. | plain language |
| Platform fit | 8.2 | Looks 8.0 (L1–L3 Native, L4 Adapted). Behaves 8.3 (B1–B4 Native, B5 Adapted, B6 N/O). (8.0 + 16.6) ÷ 3 = 8.2. | conventions |
| Interaction & feedback | 8.3 | Everything on the phone plus a right-click menu at the pointer, hover highlight, and Tab through the rail. | feedback |
| **Overall** | **7.7** | A strong adaptive app whose library side is better than its player. The holding category is Spacing & density (7.0), driven by the player composition. No cap binds (lowest 7.0 → 9.0). | |

### Foldable

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.8 | As phone. The cover at 200% is legible (`probes/11b-cover-large`), and so is the inner display at 200% (`fold/large/*`). | legibility |
| Hierarchy | 7.5 | Inner list-detail is clear. The tabletop player is well ordered (artwork above, controls below). The cover gets a phone hierarchy. | focus |
| Spacing & density | 7.2 | The 852 dp inner display fits list-detail without crowding. The player is better proportioned than on the tablet. The phone's stats-tile wrap also appears in the narrow pane. | rhythm |
| Color & contrast | 8.0 | Contrast change confirmed (8.86 → 16.27 → 8.86). Selection checkbox 5.28. | contrast |
| Iconography | 7.5 | As phone. | familiar meaning |
| Consistency & polish | 7.0 (stability 7.0 light, 7.0 dark) | Same History-action region change (`fold/feedback/04c` vs `06`). In list headers it can crowd to five icons. | consistency |
| Clarity | 7.5 | As tablet. Cover Search shows the actual query "quiet" with its one result. | plain language |
| Platform fit | 8.5 | Looks 8.6 (L1–L5 Native). Behaves 8.5 (B1–B4, B7, B8 Native; B5 Adapted; B6 N/O). (8.6 + 17.0) ÷ 3 = 8.53. | conventions |
| Interaction & feedback | 8.3 | As tablet, plus continuity across every posture. | forgiveness |
| **Overall** | **7.9** | The most convincing of the three. Each posture and display gets its own layout, and nothing is lost between them. The holding categories are Consistency (7.0) and Spacing (7.2). No cap binds. | |

**Each foldable layout on its own:**
- **Inner flat:** strong list-detail.
- **Book:** the player is the same as flat, with the artwork left of the fold and controls right.
- **Tabletop:** the best player layout in the round.
- **Cover:** an honest compact app, not a shrunk inner layout. Dark and 200% both work.

---

## Findings, ranked by severity

1. **[FLOW-07, minor] The History action moves between panes.**
   - **Targets:** tablet and fold, Playlists, Views, Library and Settings.
   - **Evidence:** `tablet/feedback/04c-after-snackbar.png` (Redo in the list header) vs `tablet/feedback/06-normal.png` (Undo in the detail header at 1094–1142 dp); `fold/feedback/04c` vs `06`; `supplement/tablet/18-toolbar.png`.
   - **Problem:** within one destination, the only global edit control switches region whenever a detail opens or closes.
   - **Likely cause:** `PodListScreens.kt:234` passes `showUndo = route == null` to the list frame, and the detail frame shows it otherwise (`ScreenFrame` line 350). This is a single-instance rule keyed to the route, not to the window.
   - **Smallest fix:** on two-pane widths, always render `UndoAction()` in one frame, for example the list-pane header slot, which already reserves 48 dp. Leave the phone unchanged.
2. **[Consistency, polish] Volume boost confirms silently, unlike its neighbours.**
   - **Targets:** all three, Settings.
   - **Evidence:** `settings/{phone,tablet,fold}/02a-volume-after` shows no snackbar, with the tree holding only "Undo: Set Volume boost to On". `02b-normalize-after` shows the "Set Normalize volume to On / Undo" snackbar, and so does `02c-mono-after`. The capture script runs the same steps for all three, so the difference is not timing.
   - **Likely cause:** `AppModel.edit()` sets `notify = change !is Change.SetPlaybackSettings && …` while `SetAudioSettings` notifies.
   - **Smallest fix:** treat every toggle on this one screen the same way. Either notify for all of them, or confirm none and rely on the switch state plus the toolbar Undo.
3. **[Copy, polish] Change messages mix grammar.**
   - **Targets:** all three.
   - **Evidence:** "Set Normalize volume to On", "Set Trim silence to Gentle" (`trim/*/03-selected`) vs "Created Playlist “Outdoors”", "Moved Playlist “Outdoors” to Trash", "Restored Trim silence to Off".
   - **Problem:** "Set" reads as an instruction rather than a report.
   - **Smallest fix:** use past participles: "Turned on Normalize volume", "Changed Trim silence to Gentle".
4. **[Hierarchy and spacing, design] The tablet player underuses the window.**
   - **Evidence:** `tablet/behaviour/03-rotated.png` (portrait, 800 × 1280 dp) has about 320 dp artwork, with content between y ≈ 341 and 941 dp. `tablet/player/02-f4-02-expanded.png` (landscape) has 512 dp artwork and a 448 dp control cluster with empty bands.
   - **Likely cause:** the compact player column is reused at expanded width. Size comes from fixed caps rather than the window.
   - **Smallest fix:** size the artwork to roughly min(45% width, 55% height). At ≥ 840 dp, open Entries as a supporting pane by default, which the app already supports through "Entries · 3 next".
5. **[Owner decision ★, effect scored] The player carries no visible identity.**
   - **Targets:** all three, Now Playing and the mini player.
   - **Evidence:** "Episode · Nov 5" is the only text identity (`player/02`).
   - **Effect:** sighted people cannot confirm the Episode at a glance. The accessibility cost is compensated: TalkBack reads "Now Playing: Deep Field · The quiet edge of the solar system · Entry 1 of 4".
   - **Within the decision:** add duration to the existing button ("Episode · Nov 5 · 37 min"). It is a second distinguishing cue without a name.
6. **[Design preference] The phone keeps the bottom bar under the expanded player.**
   - **Evidence:** `phone/player/02-f4-02-expanded`.
   - **Effect:** it costs 80 dp of player height and blurs the player as a mode. Collapse and Back already exist.
7. **[Spacing nit] The phone's Listening-stats tiles wrap "Under 1 minute".**
   - **Evidence:** `phone/editing/03-listening.png`.
   - **Fix:** let the tile value use the shorter form "< 1 min", or let tiles grow to two lines evenly.
8. **[Alignment nit] Radios are centred against two-line labels in the Add sheet.**
   - **Evidence:** the radio for “Default” beside "Already in this Playlist. Moving the Entry keeps your progress." (`fold/large/26-f2-07-add`, `tablet/large/23`).
   - **Fix:** top-align the radio with the first label line.
9. **[Behaviour, design question] Undoing a creation moves the Playlist to Trash.**
   - **Evidence:** `*/feedback/04-undo`: "Moved Playlist “Outdoors” to Trash", Trash shows 1 Playlist.
   - **Effect:** it is reversible and labelled, but "undo create" leaving an item in Trash is surprising. Deleting outright (with Redo) would match the person's model better.

**Evidence gaps (not defects):**
- No timed runs, so RESP-01, RESP-02 and FOOT-02 are N/O.
- Live TalkBack, Voice Control and Switch Access were not observed.
- No drag was performed (reorder or OPML drop), so DRAG-03, DRAG-05 and DRAG-06 are N/O.
- No physical hinge, connected display (B6), Sharesheet, notification or permission prompt was captured.
- Predictive-Back animation was not observed.
- The hover tooltip is uncertain: the PNG is taken 550 ms after the pointer command.
- Arrow keys and type-select in lists were not probed (LIST-07).
- Persistence of a hidden guide across relaunch, cold-launch scroll position, and reduced motion were not shown.
- F6 "after kill 5031" has no before-PID, so it is not established as a kill. F9 kills are established on all three devices.
- Tablet `settings`, `audio`, `trim` and `reveal` were reviewed less closely than phone and fold. I relied on identical scripts and the sim.

## Next step, per target

- **Phone.**
  - **Target:** Hierarchy, the lowest category, on the primary task's player. It is not an anti-pattern.
  - **Root cause:** within the ★ no-names choice, the expanded player shares the screen with the bottom bar and carries a single date cue.
  - **Change:** hide the bottom bar while Now Playing is expanded (Back and collapse return). Use the recovered 80 dp to enlarge the artwork and transport, and add duration to the Episode button.
  - **Expected effect:** Hierarchy and Spacing +0.3 to +0.5, with no category worse.
  - **Side by side:** `phone/player/02` today vs a full-height player in which the artwork, the slider and the 112 dp Play read as one focal stack.
- **Tablet.**
  - **Target:** Spacing & density, the lowest category.
  - **Root cause:** the compact player column is reused at expanded width.
  - **Change:** size the artwork to the window and open Entries as a supporting pane by default at ≥ 840 dp.
  - **Expected effect:** Hierarchy and Spacing +0.5, and L4 moves from Adapted toward Native.
  - **Side by side:** `tablet/behaviour/03-rotated` vs a portrait player whose artwork spans about 60% of the width, with the queue beneath. The window would then be used for the task instead of empty bands.
- **Foldable.**
  - **Target:** Consistency & polish (stability), from FLOW-07.
  - **Root cause:** History action placement is keyed to the route, not the window.
  - **Change:** pin `UndoAction()` to the list-pane header on two-pane widths. The same fix applies to the tablet.
  - **Expected effect:** stability rises to about 8, and the inventory row becomes one region per window class.
  - **Side by side:** `fold/feedback/04c` and `06` showing Undo and Redo in the same place.
  - **Design opportunity:** use the tabletop lower half for Entries beside the transport, which the posture leaves partly empty.

## Summary

| Target | Overall | Platform fit | Coverage | Failures |
|---|---:|---:|---:|---|
| Phone | 7.9 | 8.4 | 73.6 % (53 pass · 0 fail · 19 N/O · 9 N/A) | none |
| Tablet | 7.7 | 8.2 | 74.7 % (55 · 1 · 19 · 6) | FLOW-07 minor |
| Foldable | 7.9 | 8.5 | 74.7 % (55 · 1 · 19 · 6) | FLOW-07 minor |
