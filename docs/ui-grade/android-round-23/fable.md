# PodList Android, round 23: independent grade (Fable)

Reviewer: Claude Fable 5.2, working alone from `BRIEF.md`, the frozen evidence in `podlist-grading/android-23/`, the app source, and UI_Guidelines at `05ce726`. No other review, past grade, issue or history was opened. One disclosure: a session-start hook preview showed a single line of project memory that mentions earlier phone scores from two other graders. I did not open the hook output or any grade file, and the scores below were built from the evidence, not from that line.

## 1. Calibration

Scored before opening any PodList evidence, seven visual categories each.

| Reference | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---|---|---|---|---|---|---|
| Things 02 (`things/02-project-headings.png`) | 9.0 | 9.1 | 9.0 | 8.2 | 8.6 | 8.8 | 8.9 |
| BBEdit 30 (`bbedit/30-settings-menus-and-shortcuts.png`) | 7.2 | 7.0 | 7.4 | 7.0 | 6.0 | 6.8 | 7.6 |

Things loses a little on faint glyphs and the low-contrast badge. BBEdit loses on truncated labels, a clipped sidebar row, low-contrast hint text and dated icons. My means are 8.8 and 7.0.

## 2. Frame

- **Product and task:** PodList, a podcast client. Main tasks: find Episodes through Views and the Library, queue them in Playlists, play, and manage drafts and settings.
- **Targets:** Android phone, tablet and foldable, graded separately.
- **Build:** debug APK 0.1.0, SHA-256 `dadc707f…9587c4`, working tree on `f98800b0`. Compile SDK 37.2, target API 37, minimum 34.
- **Era:** Compose BOM 2026.09.00, Material 3 1.4.0, plain Material 3 with a PodList blue seed (`#2B50C8`). Material 3 Expressive is not used, which costs nothing.
- **Windows judged:** phone 411 × 914 dp (and 914 × 411 landscape); tablet 1280 × 800 dp, 800 × 1280 portrait and a 388 × 690 dp freeform window; foldable inner 852 × 883 dp flat, book and tabletop, and the 443 × 994 dp cover.
- **Input:** touch on all three; hardware keyboard on all three; pointer hover and secondary click on tablet and foldable.
- **Appearances:** light, dark, 200% font scale, and the system increased-contrast setting.
- **Owner decisions respected:** three destinations, View terminology, PodList blue, artwork-led players with no visible podcast or Episode name. I score their effects and propose changes only inside them.

### Evidence used and its limits

- `comparison.tsv`: all 93 anchors agree between APKsim and the emulator within 0.41 dp on every target, so the `sim/` visual frames are valid for settled content and no fallback was needed.
- I opened about 235 of the 658 frames as images, mostly as contact sheets at 0.6–1.0 px per dp: roughly 115 phone, 61 tablet and 60 foldable, plus the two calibration images. Fine text detail was judged at that reduced size. All pixel measurements were taken from the full-resolution files.
- All 481 emulator XML trees were audited by script for target size, accessible names and control positions. The roughly 420 frames I did not open as images were covered by tree only.
- Fixture artwork is initials on a flat tile. This limits how well the artwork-led players can be judged.
- `extra.log` shows the F6 process was still alive ("after kill 4765", 4956, 5373), so F6 is a rotation and fold test, not a kill. F9 is the real process-death test.
- Foldable instrumentation: `fold/tests.txt` failed 4 of 5 while a launcher "Application Not Responding" dialog held window focus (`fold/launcher-focus.txt`, `fold/system-dialogs.txt`). `tests-retry.txt` failed 2 of 5. `tests-touch.txt` and `tests-keyboard.txt` then passed 5 of 5. I treat the failures as environmental and give no credit or penalty for them. Phone and tablet passed 5 of 5 first time.
- `checks/` holds JVM tests with real assertions (for example `AdaptiveLayoutTest`, 38 tests, checks pane and hinge geometry). I cite them as supporting evidence only, marked (S).

Evidence marks: (R) observed on rendered pixels or the emulator tree, (S) source or local test only.

## 3. Flows reviewed

| Flow | What it covers | Phone | Tablet | Foldable |
|---|---|---|---|---|
| F1 | Playlists, queue, Entry actions, transport | sim light and dark, `phone/light` | sim light, `tablet/light` | sim light and dark |
| F2 | Library → Podcast → Episode → overflow → Add to a Playlist | same | same | same |
| F3 | Views → View → Add | same | same | same |
| F4 | Mini player → Now Playing → Sleep → Entries → collapse | same, plus rotation | plus rotation | plus book, tabletop, cover |
| F5 | Search the Library | `phone/editing` | `tablet/editing` | `fold/editing` |
| F6 | New Playlist draft through rotation or fold | `editing/22–26` | `editing/22–26` | `editing/22–26` (fold to cover and back) |
| F7 | Long-press selection, Ctrl+A, Back | `probes/02–04` | `probes/02–04` | `probes/02–04` |
| F8 | Entries, History, Listening Timeline | `probes/07–10` | `probes/07–10` | `probes/07–10` |
| F9 | Draft through process death | `lifecycle/` | `lifecycle/` | `lifecycle/` |
| F10 | Duplicate name, Enter, Undo, Redo, contrast, Tab | `feedback/` | `feedback/` | `feedback/` |

## 4. Measurements

**Position stability (FLOW-01).** Across every full-window frame of the light, dark, player and behaviour runs, the persistent controls did not move at all:

| Element | Phone (px) | Tablet (px) | Foldable (px) |
|---|---|---|---|
| Navigation "Views" | `[0,2127][346,2337]` in 63 frames | `[0,56][160,176]` in 64 | `[0,146][195,293]` in 66 |
| Mini player Play | `[477,1967][603,2093]` in 49 | `[1312,1414][1408,1510]` in 50 | `[1077,1926][1194,2043]` in 51 |
| Detail Back | `[11,157][137,283]` in 31 | `[1212,64][1308,160]` in 32 | `[1064,155][1181,272]` in 32 |

The only Back movement is on the foldable in book posture (`[1107,155]…`), which the posture change causes.

**Touch targets.** Icon controls measure 48 dp on each target (126, 96 and 117 px). Out of 2,244, 2,920 and 3,121 actionable nodes, the only real miss is the Material bottom-sheet drag handle at 32 × 48 dp (8 files per target, for example `phone/dark/03-f4-03-sleep.xml`). Every other small node is a row clipped by its scroll container.

**Accessible names.** No real unnamed actionable node. The mini player announces "Now Playing: Deep Field · The quiet edge of the solar system" although no name is drawn, which offsets part of the owner decision's cost for TalkBack users.

**Text contrast**, from full-resolution pixels:

| Text | Light | Dark |
|---|---|---|
| Titles `#1B1B21` / `#E4E1E9` | 16.3:1 | 14.4:1 |
| Metadata `#46464F` / `#C7C5D0` | 8.9:1 (8.2 on the current row) | 10.9:1 |
| Blue actions and links `#2B50C8` / `#B8C4FF` | 6.5:1 (6.2 in Now Playing) | 10.9:1 |
| Filled button label | 6.8:1 | 7.7:1 |
| Error text `#BA1A1A` | 6.1:1 | not sampled |
| Snackbar text and action | 11.6:1 and 7.7:1 | not sampled |

**Non-text contrast (light):** progress track 3.9:1, played progress 6.0:1, field outline 4.3:1, switch outline 4.3:1, Subscribed check 6.2:1, icons 15:1. Dark: track 5.4:1, switch outline 5.8:1. All meet 3:1. The selected navigation pill is only 1.1:1 against the bar, but selection is also carried by a filled icon and a darker label.

**Increased contrast.** After the contrast request, link text changes from `#2B50C8` (6.5:1) to `#002781` (12.4:1) on phone, tablet and foldable, and returns afterwards (`feedback/06`, `07`, `08`).

**Type.** The theme's smallest style is 12 sp (`MainActivity.kt:203`). Metadata lines measure 16 dp tall on the phone, consistent with 12 sp.

**Panes and hinge.** Tablet: rail 80 dp, directory to about 490 dp, detail column from 606 dp with a 592 dp maximum. Foldable flat: detail starts at 1064 px, just past the fold line at 1038 px. Book: the list ends at 1028 px and the detail starts at 1107 px. The mini player's controls sit either side of the fold (Back 15 ends at 902 px, Play starts at 1077 px).

## 5. Cross-screen inventory

| Kind | Where and how | Consistent? |
|---|---|---|
| Success confirmation | Snackbar above the navigation bar: "Created Playlist “Outdoors”" with Undo | Yes |
| Error | Inline under the field, red outline, main button disabled: "There’s already a Playlist called “Default”." | Yes |
| Undo | Snackbar action, top-bar Undo icon with a named tooltip, Ctrl+Z and Ctrl+Shift+Z | Yes; result differs on phone (finding 2) |
| Empty state | Sentence plus tonal button at the top of the pane: Entries, History, Library | Yes |
| Main action | Filled pill, trailing: Create Playlist, Create View, Start timer; Play Now full width on Episode | Yes |
| Help | Helper text under fields, info buttons in Listening stats, a Getting started card with Hide | Yes |
| Waiting question, blocking notice | None captured. The app prefers undo to confirmation | Not observed |

Mismatches: section headings and button labels mix title case and sentence case (finding 4). The rail is disabled during New View but not during New Playlist or Search (finding 7).

## 6. Core checklist

The checklist at `05ce726` has 81 distinct IDs. Verdicts are for the phone; tablet and foldable differences follow.

### Phone

**Fail (4)**

| ID | Severity | Evidence |
|---|---|---|
| FLOW-02 | major | Finding 1: Podcast page reopens with the search field focused and the keyboard up (R, two runtimes; cause inferred) |
| DATA-05 | minor | Finding 2: Undo result is a blank placeholder (R) |
| APPEAR-11 | minor | Findings 2 and 8: incoherent frame after Undo; app bar keeps its scrolled tint after rotation (R) |
| COPY-04 | minor | Finding 4: capitalisation differs within one element type (R) |

**Pass (41)**

- Flow: FLOW-01 (measured, R), FLOW-04 (snackbar, inline error and the editor footer all stay above the keyboard, R), FLOW-06, FLOW-07.
- Keyboard: KEY-04 (focus ring, Tab and Shift+Tab order, Name field focused on New Playlist, R).
- Dialogs and sheets: DLG-01 (undo used instead of alerts), DLG-07, DLG-09 (menus open from their control).
- Controls: CTRL-03, CTRL-04, CTRL-06, CTRL-07.
- Lists: LIST-06.
- Data: DATA-01 (F9: process 11429 killed, draft "Outdoors" restored with caret, R), DATA-04 (Ctrl+Z and Ctrl+Shift+Z, R), DATA-06 (destination, editor and draft restored; scroll position not observed).
- Drag: DRAG-01, on the non-drag half only: Move up and Move down exist beside the handle. The drag gesture was not exercised.
- Pointer: PTR-04 (named tooltips on focus).
- Appearance: APPEAR-03, APPEAR-04 (measured), APPEAR-09, APPEAR-10.
- Type: TYPE-02, TYPE-03, TYPE-05 (200% frames: nothing clipped or overlapping), TYPE-06, TYPE-07, TYPE-08 (curly quotes, real minus, en dash, ×).
- Copy: COPY-01, COPY-02, COPY-03.
- Accessibility: AX-01 (tree only; live TalkBack not observed), AX-02, AX-04.
- Launch: START-01 (content shown; timing not judged on a software-rendered emulator), START-02, START-03, START-06.
- Edit, windows, settings: EDIT-02, WIN-03 (rotation), SET-01.

**N/O (23):** FLOW-03; KEY-01 (Tab, Enter, Ctrl+A and Ctrl+Z seen, but no complete keyboard-only task), KEY-06, KEY-07, KEY-08 (source registers a system shortcuts panel, S); DLG-02, DLG-03, DLG-04, DLG-05 (no alert captured); CTRL-05, CTRL-08; LIST-03, LIST-07; DRAG-03, DRAG-05, DRAG-06; APPEAR-05; START-04, START-05 (source shows an explanation before the notification prompt, S); EDIT-05; RESP-01, RESP-02; FOOT-02.

**N/A (13):** FLOW-05, CTRL-02, LIST-01, LIST-02, LIST-04, LIST-05, PTR-03, COPY-05, AX-05, START-07, TOOL-06, SIDE-03, SIDE-04.

### Tablet differences

- Pass instead of fail: FLOW-02, DATA-05, APPEAR-11. Undo shows the directory and prompt with Trash at "1 Playlist" (`tablet/feedback/04-undo.png`).
- Pass instead of N/A: FLOW-05 (both pane bars share a top edge, y 64–160 px), SIDE-03, SIDE-04 (selected row tinted with a blue leading bar).
- N/O instead of N/A: PTR-03 (hover feedback seen; pointer shape is not in screenshots).
- WIN-03 also covers portrait and the 388 × 690 dp freeform window (R).

### Foldable differences

Same verdicts as the tablet. WIN-03 covers flat, book, tabletop and cover (R). FLOW-02 passes for the captured flows, but the cover display was never tested with a tap revisit of a Podcast page, so finding 1 is untested there.

### Totals

| Device | Pass | Fail | N/A | N/O | Coverage |
|---|---|---|---|---|---|
| Phone | 41 | 4 (1 major, 3 minor) | 13 | 23 | 45 of 68 = 66% |
| Tablet | 47 | 1 (minor) | 9 | 24 | 48 of 72 = 67% |
| Foldable | 47 | 1 (minor) | 9 | 24 | 48 of 72 = 67% |

## 7. Android platform-fit signals

Scores are 0–10. A foldable takes the phone and tablet signals plus its own.

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native, 9.0 | Native, 9.0 | Native, 9.0 | Bottom bar with three destinations; rail on wide windows; top bar with title, Back and actions (R) |
| L2 Visual language | Native, 9.0 | Native, 9.0 | Native, 9.0 | Consistent Material 3 with one brand colour; standard sheets, menus, snackbar (R) |
| L3 Density, text, system frame | Native, 8.5 | Native, 8.5 | Native, 8.2 | 48 dp targets, 12 sp minimum, edge to edge, clear of bars and keyboard, 200% holds (R). Foldable is cramped at 200% (finding 3) |
| L4 Uses the window | n/a | Adapted, 7.5 | Native, 8.4 | Rail, list-detail at 840 dp, bounded detail and sheets (R). Tablet Now Playing and mini player leave much of the window empty |
| L5 Fold-aware layout | n/a | n/a | Native, 8.8 | Book: panes split at the fold, artwork moves off it. Tabletop: artwork above, controls below; list above, detail below (R; geometry also asserted, S) |
| B1 System navigation | Native, 8.0 | 8.0 | 8.0 | System Back used through every flow, exits selection and sheets (R). Predictive Back handler in source (S); animation not observed |
| B2 Preferences and access | Native, 8.3 | 8.3 | 8.3 | Names and roles in the tree, 200% scale, light and dark, increased contrast (R). Live TalkBack and language not observed |
| B3 System surfaces and lifecycle | 7.5 | 7.5 | 7.5 | Draft restored after process death (R). Sharesheet and permission explanation in source only (S). Notifications, media controls and widgets not observed |
| B4 Input parity | n/a | Native, 8.5 | Native, 8.5 | Focus ring, Tab order, hover state, secondary-click menu, Ctrl+A, Ctrl+Z, Enter (R). Arrow-key list movement not observed |
| B5 Windowing and transfer | n/a | 8.0 | N/O | Tablet: freeform window turns compact and returns with the Playlist kept (R). Split-screen and drag between apps not observed |
| B6 Connected displays | n/a | N/O | N/O | Not captured |
| B7 Fold continuity | n/a | n/a | Native, 8.8 | Playback ran on through flat, book, tabletop, cover and flat (0:29 → 1:44); draft and selection kept (R, emulator profile Pixel 9 Pro Fold; physical hinge not observed) |
| B8 Cover and inner displays | n/a | n/a | Native, 8.7 | Cover uses the compact layout with a bottom bar; inner uses rail and two panes (R) |

Platform fit = (Looks + 2 × Behaves) ÷ 3, each the mean of the scored signals:

| Device | Looks | Behaves | Platform fit |
|---|---|---|---|
| Phone | 8.8 | 7.9 | **8.2** |
| Tablet | 8.5 | 8.1 | **8.2** |
| Foldable | 8.7 | 8.3 | **8.4** |

No failed check maps to Platform fit, so no cap applies.

## 8. Scores

### Phone

| Category | Score | Evidence and principle |
|---|---|---|
| Typography | 8.0 | One family, a clear scale, 12 sp floor, strong contrast. Wrapped metadata leaves stray separators (finding 5). Craft |
| Hierarchy | 8.0 | Title, metadata and one filled action read in order; the current Entry is marked by label, tint and bar. The Library bar carries four icon actions |
| Spacing & density | 8.1 | 16 dp margins, regular row pitch, 48 dp targets, nothing crowded at 100% or 200% |
| Color & contrast | 8.5 | Every sampled text pair is 6.2:1 or better and non-text 3.9:1 or better; dark and increased contrast hold |
| Iconography | 7.8 | Consistent Material symbols. The mini player's five unlabelled icons include two similar list glyphs |
| Consistency & polish | 6.9 | Capped. Uncapped estimate 7.7. See stability below |
| Clarity | 7.6 | Terms are steady and empty states give a next step. Neither player shows what is playing in words (owner decision); the reader gets only initials and a Playlist name |
| Platform fit | 8.2 | Section 7 |
| Interaction & feedback | 7.8 | Inline validation, undo and redo, durable drafts, selection mode. The phone's Undo lands on a dead-end screen. Response timing not observed |
| **Overall** | **7.6** | |

Stability by appearance: light 7.3 (finding 2, finding 8), dark 6.9 (finding 1 was captured in dark; FLOW-02 major caps it), 200% 8.0. Consistency & polish cannot exceed the top of the lowest stability band, so it is 6.9. The limiting category is 6.9, which allows an Overall up to 8.9; the holistic 7.6 sits inside it. Without finding 1 the phone would score about 7.9.

### Tablet

| Category | Score | Evidence and principle |
|---|---|---|
| Typography | 8.0 | Same scale; show notes run a comfortable measure in the 592 dp column |
| Hierarchy | 7.7 | List and detail read clearly. Now Playing and the mini player have little to rank: five controls centred in a 1,200 dp bar |
| Spacing & density | 7.3 | Phone-sized rows and a 592 dp column leave wide gutters; root screens and Now Playing are mostly empty. Economy of space |
| Color & contrast | 8.5 | As phone |
| Iconography | 7.8 | As phone |
| Consistency & polish | 8.0 | No stability defect seen. Rail state differs between editors (finding 7); tooltip covers a summary line (finding 9); capitalisation (finding 4) |
| Clarity | 7.6 | With this much room, the missing Episode name is a larger loss than on the phone (owner decision) |
| Platform fit | 8.2 | Section 7 |
| Interaction & feedback | 8.2 | Keyboard, hover and secondary click all answer; Undo and Redo show their result; drafts survive process death |
| **Overall** | **7.8** | |

Stability by appearance: light 8.4, dark 8.4 (trees and positions identical; dark tablet frames were not opened as images), 200% 8.2. No cap applies. Limiting category 7.3 allows up to 9.3.

### Foldable

| Category | Score | Evidence and principle |
|---|---|---|
| Typography | 7.9 | Titles wrap to two lines in the 390 dp detail pane; at 200% the two-pane layout wraps heavily (finding 3) |
| Hierarchy | 7.9 | Panes split at the fold and each reads on its own; tabletop gives the player a clear top and bottom |
| Spacing & density | 7.8 | The inner display is well filled at 100%. Cramped at 200% |
| Color & contrast | 8.5 | As phone |
| Iconography | 7.8 | As phone |
| Consistency & polish | 8.0 | Stable through every posture. Shares findings 4, 5, 7 and 9 |
| Clarity | 7.6 | As tablet |
| Platform fit | 8.4 | Section 7 |
| Interaction & feedback | 8.2 | As tablet, plus continuity of playback and drafts across folds |
| **Overall** | **7.9** | |

Stability by appearance: light 8.4, dark 8.4, 200% 7.8. Cover and each posture were judged separately: cover 8.0 (compact layout, state kept; finding 1 untested there), book 8.4, tabletop 8.2. No cap applies. Limiting category 7.6 allows up to 9.6.

## 9. Findings, most severe first

**1. Phone: reopening a Podcast page puts focus in "Search Episodes" and raises the keyboard.** Major, FLOW-02. Probable defect, cause inferred.
- Evidence: `phone/dark/21-f2-02-podcast.png` and `.xml` (EditText `[42,652][1038,823]` focused, keyboard covering all but one Episode); `sim/phone/dark/31-podcast.png` and `.json` (same field focused in the second runtime).
- It does not appear in `phone/light/31-f2-02-podcast`, in the 200% run, or in any tablet or foldable frame. Both capture scripts send a single tap. The field has no autofocus in source (`PodcastPageScreen.kt:571`).
- Likely cause: the pattern fits a second visit in the same process on a single pane. The dark switch does not recreate the activity (`configChanges="uiMode"`), so the page cache is warm; the list-detail scaffold then moves focus into the newly shown pane, and the first node that can take focus in touch mode is the text field. The 200% run recreates the activity, so its cache is cold. This is an inference, not a trace.
- Smallest fix: give the detail pane a non-text focus target (or clear focus after navigation in touch mode), and add a test that opens a Podcast page twice on a compact window and asserts no focused text field.
- If a manual check shows it is a capture effect, FLOW-02 passes, the cap lifts, and the phone moves to about 7.9.

**2. Phone: undoing "Created Playlist" leaves a blank screen.** Minor, DATA-05 and APPEAR-11.
- Evidence: `phone/feedback/04-undo.png` and `.xml`. After Ctrl+Z the screen shows only the centred prompt "Choose a Playlist to see its Entries and History", a stray "Settings" tooltip, the snackbar and the navigation bar. No top bar, title, directory or Back. The tree has 37 nodes and none for the prompt. The frame was taken more than a second after the key press.
- Tablet and foldable show the directory beside the prompt, correctly.
- Likely cause: `PodListScreens.kt` calls `navigator.navigateBack` inside `LaunchedEffect(session, revision, route)`. The pop changes `route`, which cancels the effect mid-navigation, so the single pane stays on Detail and renders `DirectoryPrompt`.
- Smallest fix: run the pop outside the route-keyed effect, or never render `DirectoryPrompt` when only one pane is shown. Whether system Back recovers the screen was not captured.

**3. Foldable: two panes are kept at 200% font scale.** Minor, principle (density under enlargement); TYPE-05 itself passes.
- Evidence: `fold/large/10-f1-01-playlists.png`, `fold/large/31-f3-02-view.png`. The detail pane is about 327 dp wide; titles take three lines and metadata four, with separators at line ends and starts.
- Likely cause: the single-partition rule looks at height (`compactHeight()`), not font scale.
- Smallest fix: use one pane when font scale is 1.5 or more and the window is under about 1,000 dp.

**4. All targets: capitalisation differs within one element type.** Minor, COPY-04.
- Evidence: `sim/phone/light/50-settings.png` ("Playback Settings" beside "Your listening" and "Your podcasts"); buttons "Play Now", "Play Next", "Mark Played" beside "Start timer", "Discard draft", "Add podcasts" (`32-episode`, `36-add`, `16-sleep`, `phone/editing/23-f6-02-draft.png`).
- Smallest fix: sentence case for headings and buttons, keeping capitals only for the owner's domain nouns.

**5. All targets: wrapped metadata ends a line on a separator.** Minor, craft.
- Evidence: `sim/phone/light/11-queue.png` ("Deep Field · Nov 5 · 37 min ·" then "In progress · 0:01 / 37:20"); `sim/fold/light/11-queue.png`, `41-view.png`.
- Smallest fix: lay the segments out as wrapping items and drop the separator at a break.

**6. Tablet: Now Playing and the mini player under-use the window.** Design opportunity, L4; partly an owner decision.
- Evidence: `sim/tablet/light/15-expanded.png` (a 300 dp tile and one control column in a 1,200 dp sheet); `sim/tablet/light/00-start.png` (five controls in a full-width bar).

**7. Tablet and foldable: the rail is disabled during New View but not during New Playlist or Search.** Minor, consistency.
- Evidence: `tablet/editing/06-new-view.xml` (rail nodes not enabled) against `tablet/editing/23-f6-02-draft.xml`; same on the foldable.
- Smallest fix: one rule for all draft editors.

**8. Phone: the app bar keeps its scrolled tint after a rotation round trip.** Minor, APPEAR-11.
- Evidence: `phone/editing/25-f6-04-restored.png` and `26-f6-05-reopen.png` sample `#EFEDF7` in the bar where `23-f6-02-draft.png` samples `#FAF8FF`; layout bounds are identical.

**9. All targets: a keyboard-focus tooltip covers the first summary line.** Minor, consequence of placing tooltips below the bar.
- Evidence: `tablet/feedback/07-contrast-requested.png` ("Back" over "0 Entries · Keeps Entries"); `phone/feedback/03-enter.png`.
- Smallest fix: delay the tooltip on focus.

**10. Tablet and foldable: after Enter creates a Playlist, focus moves to the first rail item.** Minor, KEY-04 note.
- Evidence: `tablet/feedback/03-enter.png`, `fold/feedback/03-enter.png` (ring on "Views").
- Smallest fix: move focus into the new Playlist page.

**Nits.** Download appears both as a visible action and in the Episode overflow (`sim/tablet/light/33-menu.png`). The Material sheet drag handle is 32 dp wide.

## 10. Highest-impact design opportunity

- **Phone:** make the Podcast page calm on every visit (finding 1) and make Undo land somewhere real (finding 2). A better side-by-side result would show the Library → Podcast → Back → Podcast loop with the Episode list fully visible each time, and Undo returning to the Playlists list with the snackbar over it.
- **Tablet:** give Now Playing a supporting pane on wide windows. The "Entries · 3 next" list is already one tap away; showing it beside the artwork and transport fills the empty half, keeps the player artwork-led, and puts names in view through the list without adding them to the player. A better result would show artwork, transport and upcoming Entries in one frame at 1280 dp, against today's half-empty sheet.
- **Foldable:** treat large text as a narrow window. A better result at 200% would show one full-width pane with one- or two-line titles, against today's two panes of three- and four-line rows, while book and tabletop keep their current splits at normal sizes.

## 11. Not observed

Physical hinge feel; live TalkBack; predictive Back animation; the Sharesheet; notifications, media controls and widgets; the notification permission prompt; alerts for destructive actions; drag reordering and drops; arrow-key and Page Up/Down list keys; pointer shape; reduced motion; split-screen and connected displays; language and right-to-left; timed typing and response (RESP-01, RESP-02); scrolling smoothness and release footprint (FOOT-02); real artwork in the players; finding 1 on the foldable cover and in a compact tablet window; whether system Back recovers finding 2.
