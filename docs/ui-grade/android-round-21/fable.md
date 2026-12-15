# PodList Android round 21: independent review (Fable)

## Calibration

Scored before opening any PodList evidence. Order: Typography, Hierarchy, Spacing & density, Color & contrast, Iconography, Consistency & polish, Clarity.

| Reference | Typ | Hier | Spacing | Color | Icons | Polish | Clarity | Mean |
|---|---|---|---|---|---|---|---|---|
| Things `02-project-headings.png` | 9.1 | 9.0 | 9.0 | 8.4 | 8.6 | 8.8 | 8.5 | 8.77 |
| BBEdit `30-settings-menus-and-shortcuts.png` | 7.0 | 6.6 | 6.6 | 6.8 | 5.6 | 6.4 | 7.4 | 6.63 |

Method: `~/Documents/UI_Guidelines` at `05ce726`, full audit in `CRITIQUE.md`, Android tolerance 2dp.

## Summary

| Target | Overall | Platform fit | Core coverage | Limiting category |
|---|---|---|---|---|
| Phone (Pixel 7) | **7.9** | 8.2 | 71% (52 of 73) | Iconography 7.6 |
| Tablet (Pixel Tablet) | **7.7** | 8.1 | 74% (56 of 76) | Spacing & density 7.3 |
| Foldable (Pixel 9 Pro Fold) | **7.6** | 8.0 | 74% (56 of 76) | Spacing & density 7.2 |

No blocker or major checklist failure was found on any target, so no category cap binds. One minor check fails on all three (COPY-04, capitalisation). The scores are held down by design weaknesses and by what the evidence could not show, not by rule failures.

The three most consequential findings:

1. **Foldable, tabletop list and detail.** The detail pane below the fold has a 150dp content viewport. No Episode row is visible, before or after one scroll.
2. **Tablet, Entries page inside Now Playing.** Rows and progress bars stretch to about 1,160dp. It is the only wide page that ignores the 592dp and 560dp caps used everywhere else.
3. **Phone, New Playlist in landscape with the keyboard open.** The field's "Name" label is clipped to 9.1dp of its 18.3dp height and the page has no title.

## Frame

- **Task:** find Episodes through Views or the Library, build Playlists, control playback. One device or a private server.
- **Target:** native Kotlin and Compose client, `apps/android/app/src/main`. Debug APK 0.1.0, SHA-256 `7de9d2b5…ece8b0`, the same on all three profiles.
- **Era:** working tree on `4fd683e0`. Compile SDK 37.2, target API 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0. Platform captures on Android 16 (API 36) x86_64 with SwiftShader.
- **Posture:** phone 411×914dp; tablet 1280×800dp; foldable inner 851×883dp and cover 443×994dp.
- **Audience:** podcast listeners who curate queues; comfortable with Views as saved filters.
- **Nearest exemplar:** stock Material 3 list and detail apps. Calibration anchors were Things (hierarchy, calm) and BBEdit (utility density).
- **Character:** plain, quiet, text-first lists; one blue; artwork carries identity in the players.
- **Owner decisions respected:** three destinations (Views, Playlists, Library); the word "View"; PodList blue `#2b50c8`; artwork-led players with no visible podcast or Episode name. I score the effects of these and propose changes only inside them.
- **Fixture limits:** fictional demo data with silent media. Artwork is initials on a flat colour, so the artwork-led players cannot show their intended richness. Audio quality, publisher behaviour and production sync are not established.

### Evidence used and how

- `inventory.tsv` lists 589 frames: 177 APKsim `visual`, and 412 emulator frames (129 control, 247 platform, 36 reference). There are no `fallback` rows.
- `comparison.tsv`: all 93 anchors agree between APKsim and emulator. Largest difference is 0.38dp on phone, 0.00dp on tablet and 0.41dp on foldable. No fallback was needed, so APKsim frames stand for settled content at 100%.
- I viewed about 181 frames: phone 100, tablet 45, foldable 36. They were viewed as downscaled contact sheets (roughly 0.36 to 0.48 scale), not one by one at full size. The two calibration images were opened at full resolution. All pixel measurements were made on the full-resolution files.
- All 412 emulator XML trees were audited by script for target size and names. Where a claim rests on a tree alone, it says so.
- Not viewed: about 408 frames, mostly repeats of the same screens in return steps, and most of the large-text and dark duplicates on tablet and foldable.

## Flows

**Tasks run in the evidence** (action logs `matrix.log`, `light.log`, `extra.log`, `probes.log`, `repeat.log`, `lifecycle.log` per target):

| Flow | Content | Used for |
|---|---|---|
| F1 | Playlists → queue → Entry menu → play | Lists, menus. The moving F1 player gave no stable light frame at step 13; I used F4 and the behaviour sequences instead. |
| F2 | Library → podcast → Episode → overflow → Add sheet | Detail, menus, sheets |
| F3 | Views → View → Add sheet | Lists |
| F4 | Mini player → Now Playing → Sleep → Entries → back | Player (paused) |
| F5 | Search the Library, typed query, result, detail | Typing, live results |
| F6 | New Playlist draft across rotation or fold, restore, reopen | Draft survival |
| F7 | Long press, Ctrl+A, Back | Selection |
| F8 | Entries, History, Listening Timeline tabs | Tabs |
| F9 | Type "Outdoors", Home, `am kill`, reopen | Process death |

**Widths and appearances:** compact, medium and expanded; light and dark; 200% font; rotation; freeform window on tablet; book, tabletop, closed and flat on foldable.

**Stability measurements** (my script over emulator XML; top-left edge of every labelled node common to both frames):

| Comparison | Phone | Tablet | Foldable |
|---|---|---|---|
| Return to the same screen (7 pairs: podcast after back, after sheet dismiss; Episode after menu; View after sheet; Views after return and after Settings; Library after back) | 0.0dp | 0.0dp | 0.0dp |
| Light against dark, same screen (5 pairs) | 0.0dp, one exception below | 0.0dp | 0.0dp |
| Player: expanded light against dark, expanded after Entries, mini after collapse, Sleep, Entries (5 pairs) | 0.0dp | 0.0dp | 0.0dp |
| Playing against paused queue | 0.0dp | 0.0dp | 0.0dp |

Failures: none.

**One anomaly, not scored.** `phone/dark/21-f2-02-podcast.png` shows the Search Episodes field focused with the keyboard open on arrival, which moves its label 25.1dp. The other 7 phone arrivals at this page, and all tablet and foldable arrivals, are unfocused. The row tapped on the previous screen sits at the same coordinates as the field, so a second tap from the capture script is the likely cause. I could not confirm it. If the app passed the tap through during the transition, that would be a FLOW-02 failure.

**Process death.** `lifecycle.log` on each target shows a real kill: a pid before `am kill`, "none" after, a new pid on reopen, and the draft "Outdoors" back with Discard draft and Create Playlist (phone 10648 → 10858, tablet 11662 → 11931, foldable 12911 → 13145). The F6 "after kill" lines in `extra.log` still list a pid (phone 4787, tablet 4909), so F6 does not prove a kill. I credit only F9.

**Window resize.** `tablet/probes.log` shows the task really in freeform at 388×690dp (`mBounds=Rect(892,102-1668,1482)`, `mWindowingMode=freeform`). `tablet/probes/11-window-request.png` shows the compact layout with the bottom bar; `12-full.png` shows two panes again.

**Orientation.** Several foldable requests settled in the opposite rotation (log lines "display rotation is 3, wanted 1" and similar). `fold/behaviour/07-0-book` settled in landscape, so it is a second tabletop frame. The book posture for list and detail comes from `fold/probes/01b-half-open`.

## Measurements

### Contrast, rendered pixels

Sampled on `sim/phone/light/*` using emulator node bounds, and on `phone/dark/*` (system dark). Tablet and foldable use the same colours.

| Element | Light | Dark | Target |
|---|---|---|---|
| Primary text on page | 16.27 | 14.35 | 4.5 |
| Secondary text (metadata, summaries, helper) | 8.86 | 10.89 | 4.5 |
| "Current Entry" label on the tinted row | 8.19 | 9.98 | 4.5 |
| Blue text actions and links | 6.46 | 10.93 | 4.5 |
| Selected tab label | 6.46 | 10.93 | 4.5 |
| Play Now label on its button | 6.81 | 7.70 | 4.5 |
| Unselected destination label | 8.06 | 9.63 | 4.5 |
| Play Next and Play Last labels | 13.24 | 7.20 | 4.5 |
| Artwork initials: blue, green, brown tile | 6.81, 6.48, 5.94 | same | 4.5 |
| Disabled "Move up" | not sampled | 3.02 | exempt |
| Inactive progress track on page | 4.25 | not sampled | 3.0 |
| Inactive progress track on the Current Entry tint | 3.93 | not sampled | 3.0 |
| Inactive seek track in Now Playing | 4.07 | 5.39 | 3.0 |
| Inactive track in the mini player | 3.66 | 4.50 | 3.0 |
| Played against remaining segment | 1.52 | 1.88 | not colour alone |

Text and non-text misses: **0**. Played and remaining differ by only 1.5:1 to 1.9:1, but a gap separates them and the position is also written out ("12:34 / 29:08"), so AX-02 passes.

### Target size and names, from trees

| | Phone | Tablet | Foldable |
|---|---|---|---|
| XML files | 134 | 135 | 143 |
| Clickable app nodes | 1,883 | 2,461 | 2,604 |
| Real targets under 48dp | 0 | 0 | 0 |
| Unnamed actions | 0 | 0 | 0 |
| Nodes clipped by a scroll edge or the mini player | present | present | present |

Clipped nodes are recorded separately and are not misses. Examples: "Play Now" 48×35.4dp in `phone/editing/10-f5-01-search.xml`; "Play from here" 48×31dp in `tablet/large/05-f4-05-up-next.xml`; "Add to a Playlist" 48×33.6dp in 15 foldable frames. Three unnamed clickable fragments are clipped strips, not actions: `phone/editing/06-new-view.xml` (411×11dp), `fold/editing/10-f5-01-search.xml` (387×48dp) and `fold/probes/05a-tabletop.xml` (the Search Episodes field cut to 560×23dp).

One real clipped node: the "Name" label in `phone/editing/24-f6-03-rotated.xml`, bounds `[680,74][762,98]`, which is 9.1dp tall. The same label is 18.0 to 18.3dp in every other editing, lifecycle and probes frame on all targets.

### Tests

- On-device (`tests.txt`): `UiStabilityTest` (4) and `SheetFeedbackTest` (1) pass on all three targets. I read the assertions. `UiStabilityTest` checks at font scale 1 and 2 that mini player, Now Playing and Episode row controls are named, clickable, focusable `android.widget.Button` leaves of at least 48dp. `SheetFeedbackTest` checks that a snackbar never overlaps sheet options and stays above Done, and that Undo fires.
- JVM (`checks/`): 71 tests, 0 failures. `AdaptiveLayoutTest` (28) asserts real geometry, for example list right edge ≤ hinge and detail left edge ≥ hinge in book posture, and controls width within 304 to 560dp on tablet. These are not target-specific and I use them only as support for what frames show.

### Foldable geometry, from trees

| Frame | Hinge | Measured |
|---|---|---|
| `probes/01b-half-open` (book) | x = 426dp | Directory ends near 410dp; detail starts at 454dp |
| `behaviour/03-0-book` (book, Now Playing) | x = 426dp | Artwork 96–410dp; controls 448–829dp |
| `behaviour/03-1-tabletop` (Now Playing) | y = 426dp | Artwork 128–410dp; seek from 467dp |
| `probes/05a-tabletop` (list and detail) | y = 426dp | Directory to about 410dp; detail bar 434–482dp; mini player from about 632dp; bottom bar 716–796dp |

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome, Connect | none seen | N/O | none | none | none | none | Filled "Start on this device", centred column; "Check and connect" disabled until valid | One helper line; example address under the field |
| Views (root) | N/O | N/O | none | Undo icon in the bar (APKsim dark frames only) | "Getting started" card on a fresh profile | none | "+" in the app bar | Card with three numbered points and Hide |
| View | N/O | N/O | none | as above | N/O | none | Per-row Play, trailing | Condition summary under the count |
| Playlists (root) | N/O | N/O | none | as above | Default and Trash rows always present | none | "+" in the app bar | none |
| Playlist | N/O | N/O | none | as above | History: text plus "Show Entries" | none | Per-row Play, trailing | Timeline helper sentence |
| Library | N/O | N/O | none | as above | Text plus tonal "Add podcasts", top-leading | none | "+" in the app bar | none |
| Podcast | N/O | N/O | none | as above | N/O | none | Per-row Add and Play, trailing | none |
| Episode | N/O | N/O | none | as above | none | none | Filled full-width "Play Now" under the headline | none |
| Add to a Playlist sheet | Asserted by test, not seen | N/O | none | Snackbar action (test) | none | none | Two tonal buttons, bottom-trailing | Episode name under the title |
| Sleep sheet | N/O | N/O | none | none | none | none | Filled "Start timer", bottom-trailing | none |
| Now Playing | none | N/O | none | Undo icon (APKsim dark) | none | none | Large filled Play, centre | none |
| New Playlist | N/O | N/O | none | "Discard draft" text button | none | none | Filled "Create Playlist", trailing, directly under the field | none |
| New View | N/O | N/O | none | "Discard draft" text button | none | none | Filled "Create View", trailing, in a pinned tinted footer | "Your conditions are kept until you create the View." and a live match count |
| Search the Library | Live count ("1 Episode") | N/O | none | Clear button in the field | N/O | none | "Save as a View" link | none |
| Selection | "5 selected" in the bar | N/O | none | Close (X), Select none | none | none | Four icon-and-label actions in a bottom bar | none |
| Two-pane detail, nothing chosen | none | none | none | none | Centred sentence ("Choose a View to see its Episodes") | none | none | none |

Mismatches:

1. **Create button region.** New Playlist puts it inline under the field; New View puts it in a pinned tinted footer. Both are trailing, so FLOW-07 passes, but the two editors do not look like siblings.
2. **Empty states.** Library's sits top-leading with a button; detail placeholders are centred with no action. On tablet the empty Library leaves the detail pane with no placeholder at all (`tablet/probes/21-empty-library.png`).
3. **Label wording and case.** The queue row says "Current Entry" when paused and "Now playing" when playing, while the player title is "Now Playing".
4. **Player action labels.** "1.0×" is drawn in the secondary text colour; Sleep, Episode and Entries labels are blue.
5. **Undo.** An Undo icon appears in top bars in APKsim dark frames (after the in-app appearance change) and Undo is also a snackbar action in the test. I did not see a snackbar in a captured frame, so the relationship between the two is an evidence gap, not a finding.

## Checklist

Verdicts apply to all three targets unless a cell says otherwise. P pass, F fail, N/O not observed, N/A not applicable.

| ID | Phone | Tablet | Fold | Evidence or note |
|---|---|---|---|---|
| FLOW-01 | P | P | P | 0.0dp across 19 pairs per target |
| FLOW-02 | P | P | P | Typed text kept in F5, F6, F9. Phone dark step 21 anomaly noted above |
| FLOW-03 | N/O | N/O | N/O | No late completion during typing in the fixture |
| FLOW-04 | P | P | P | Editor footers stay above the keyboard; snackbar test |
| FLOW-05 | N/A | P | P | Both pane bars start at y = 32dp (tablet) |
| FLOW-06 | P | P | P | Empty Library and History show empty states |
| FLOW-07 | P | P | P | Mismatch 1 noted, both trailing |
| KEY-01 | N/O | N/O | N/O | Only two Tab presses and Ctrl+A were run |
| KEY-04 | P | P | P | Ring and tooltip on focus (`behaviour/09`, `10`); new editors focus Name |
| KEY-06 | P | P | P | Code: Ctrl+A, Ctrl+Z, Ctrl+Shift+Z |
| KEY-07 | N/O | N/O | N/O | |
| KEY-08 | P | P | P | Code: `onProvideKeyboardShortcuts` in `MainActivity.kt:96`. Panel not captured |
| DLG-01 | P | P | P | No alert in any flow |
| DLG-02 | N/O | N/O | N/O | One alert exists in code, not seen |
| DLG-03 | N/O | N/O | N/O | |
| DLG-04 | P | P | P | Back and scrim close sheets; Esc N/O |
| DLG-05 | P | P | P | Remove and Discard are never default |
| DLG-07 | P | P | P | |
| DLG-09 | P | P | P | Menus open at their triggers; context menu at the pointer |
| CTRL-02 | P | P | P | |
| CTRL-03 | P | P | P | Floating labels on every field |
| CTRL-04 | P | P | P | Invalid-input feedback not seen |
| CTRL-05 | P | P | P | Hover state seen on tablet and foldable |
| CTRL-06 | P | P | P | Library overflow holds one item, noted below |
| CTRL-07 | P | P | P | "Search the Library", "Search Episodes" |
| CTRL-08 | N/O | N/O | N/O | |
| LIST-01 | N/A | N/A | N/A | No columnar data |
| LIST-02 | P | P | P | |
| LIST-03 | P | P | P | Sort lives in the View editor |
| LIST-04 | N/A | N/A | N/A | |
| LIST-05 | N/A | N/A | N/A | |
| LIST-06 | P | P | P | Tint, leading bar and `selected` state |
| LIST-07 | N/O | N/O | N/O | Arrow keys not run |
| DATA-01 | P | P | P | Draft survives rotation, fold and process death |
| DATA-04 | P | P | P | Code plus test; not seen running |
| DATA-05 | N/O | N/O | N/O | |
| DATA-06 | P | P | P | Destination, editor and text restored after kill; scroll position N/O |
| DRAG-01 | P | P | P | Move up and Move down in the menu; drag itself not run |
| DRAG-03 | N/O | N/O | N/O | |
| DRAG-05 | N/O | N/O | N/O | |
| DRAG-06 | N/O | N/O | N/O | |
| PTR-03 | N/O | P | P | Right-click menu and hover (`behaviour/11-right`, `11-hover`) |
| PTR-04 | P | P | P | Tooltips "Back", "Subscription settings" |
| APPEAR-03 | P | P | P | Light and dark; contrast preference N/O |
| APPEAR-04 | P | P | P | Table above, 0 misses |
| APPEAR-05 | N/O | N/O | N/O | |
| APPEAR-09 | P | P | P | Notes under Iconography |
| APPEAR-10 | P | P | P | |
| APPEAR-11 | N/O | N/O | N/O | No stable transition frames |
| TYPE-02 | P | P | P | |
| TYPE-03 | P | P | P | Smallest text is about 12sp (16dp line, from node heights) |
| TYPE-05 | P | P | P | 200%: no lost text. Cost on foldable noted below |
| TYPE-06 | P | P | P | |
| TYPE-07 | P | P | P | |
| TYPE-08 | P | P | P | Curly quotes, true minus, ×, en dash in ranges |
| COPY-01 | P | P | P | |
| COPY-02 | N/O | N/O | N/O | No error seen |
| COPY-03 | P | P | P | |
| COPY-04 | **F** | **F** | **F** | Minor. See finding 4 |
| COPY-05 | N/A | N/A | N/A | No generation |
| AX-01 | P | P | P | Trees and instrumentation test. Live TalkBack N/O |
| AX-02 | P | P | P | |
| AX-04 | P | P | P | Menu alternatives to drag and long press |
| AX-05 | P | P | P | |
| START-01 | P | P | P | Not timed |
| START-02 | P | P | P | "Hide" on the card; persistence N/O |
| START-03 | P | P | P | |
| START-04 | N/O | N/O | N/O | No permission prompt in any frame |
| START-05 | N/O | N/O | N/O | |
| START-06 | P | P | P | "Start on this device" |
| START-07 | N/A | N/A | N/A | |
| EDIT-02 | P | P | P | Ctrl+A selects all (5 selected) |
| EDIT-05 | N/O | N/O | N/O | |
| WIN-03 | P | P | P | Judgement call on phone, see below |
| TOOL-06 | P | P | P | Mini player and bar return when the keyboard closes |
| SIDE-03 | N/A | P | P | |
| SIDE-04 | N/A | P | P | |
| SET-01 | P | P | P | |
| RESP-01 | N/O | N/O | N/O | No timing |
| RESP-02 | N/O | N/O | N/O | |
| FOOT-02 | N/O | N/O | N/O | |

| Totals | Pass | Fail | N/O | N/A | Coverage |
|---|---|---|---|---|---|
| Phone | 51 | 1 | 21 | 8 | 52 of 73 = 71% |
| Tablet | 55 | 1 | 20 | 5 | 56 of 76 = 74% |
| Foldable | 55 | 1 | 20 | 5 | 56 of 76 = 74% |

Failures by severity: blocker 0, major 0, minor 1 (COPY-04, all targets).

**WIN-03 judgement call.** I pass it on phone although the "Name" label is half clipped in landscape with the keyboard open. The typed text, Create Playlist and Discard draft are intact, so no essential content is lost. I record the clip as its own minor finding. A stricter reading would fail WIN-03 as major and cap phone Platform fit at 6.9.

### Android signals

| Signal | Target | Verdict | Evidence |
|---|---|---|---|
| L1 navigation | Phone | Pass | Bottom bar, three destinations, filled and outlined icon pairs, Up arrows |
| L2 visual language | Phone | Pass | Material 3 tonal surfaces, Roboto, one seed colour, light and dark |
| L3 density, text, system frame | Phone | Pass, two notes | 0 real targets under 48dp; edge to edge; 200% keeps all text. Notes: clipped "Name" label; indicator pill 0 to 2dp from the progress line at 200% |
| B1 Back and predictive back | Phone | Partial | Back closes sheets, selection and pages in the logs. Opt-in set in the manifest. Gesture animation N/O |
| B2 TalkBack, scaling, themes, language | Phone | Partial | Scaling and themes observed. Names, roles and states from trees and tests. Live TalkBack and other languages N/O |
| B3 Sharesheet, notifications, permissions, process death, widgets | Phone | Partial | Process death observed. "Share Episode" item seen; chooser in code only. Notification, permission prompt N/O. No widget (optional) |
| L4 uses the window | Tablet | Pass, with costs | Rail, list and detail, 592dp detail, max-width sheets. Costs: finding 2, empty-state placement |
| B4 input parity | Tablet | Pass | Focus ring, Ctrl+A, right-click menu, hover all observed. Arrow keys and Enter N/O |
| B5 windowing and transfer | Tablet | Partial | Freeform 388×690dp and back observed; rotation observed. Drag between apps in code only (`SettingsScreen.kt:86`). Multi-instance N/O |
| B6 connected displays | Tablet | N/O | |
| L4, B4 | Foldable | Pass | Two panes at 851dp; hover, right-click, Tab, Ctrl+A observed |
| B5, B6 | Foldable | N/O | No resize or external display run |
| L5 fold-aware layout | Foldable | Partial | Book: panes and player split at the hinge. Tabletop Now Playing: artwork above, controls below. Tabletop list and detail: finding 1 |
| B7 fold continuity | Foldable | Pass (emulator) | Playback continued through book, tabletop, closed, flat (2:34 → 3:20). Draft "Weekend" kept on the cover and back. Physical hinge N/O |
| B8 cover and inner | Foldable | Pass | Cover 443dp compact layout with bottom bar; inner two panes |

## Scores

Platform fit is (Looks + 2 × Behaves) / 3. Overall cannot exceed the lowest category plus 2.0. Consistency & polish cannot exceed the top of its stability band. None of these limits binds on any target; I show the arithmetic so that is checkable.

### Phone: Overall 7.9

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 8.0 | Clear title and metadata pair; 12sp floor; typographic punctuation. Player time labels and title are small against the artwork | accessibility, craft |
| Hierarchy | 7.7 | Play Now and the large Play are unmistakable. The 4.07:1 grey seek track is the heaviest shape on Now Playing at 0:01. Library carries four bar actions | hierarchy |
| Spacing & density | 7.9 | 16dp margins, 48dp targets. Entry rows give up width to handle, Play and overflow, so common titles wrap. "Starred" row is shorter than its siblings | content-first |
| Color & contrast | 8.2 | 0 misses in about 60 samples across light and dark; smallest text ratio 5.94. One blue; coherent dark. A green "Subscribed" check is the only third hue in chrome | accessibility |
| Iconography | 7.6 | Standard symbols with selected pairs. Two gears with different scope (app and Subscription); a filled green check beside outline icons; add-to-Playlist and queue glyphs are near twins | conventions, craft |
| Consistency & polish | 8.0 (stability 9.6 light, 9.4 dark) | 0.0dp movement. Polish losses: clipped label; bar stays tinted `#efedf7` after rotating back with content unscrolled (`editing/25`, `26` against `23`); title duplicated after scroll (`repeat/06`); mismatches 1, 3, 4 | stability, craft |
| Clarity | 7.7 | Good empty states and helper lines. The mini player says nothing about what is playing (owner decision; the screen-reader name does). "Clear on Played", "Entries · 3 next" need learning. COPY-04 | plain-language |
| Platform fit | 8.2 | Looks 8.6, Behaves 8.0 → (8.6 + 16.0) / 3 | conventions, adaptability |
| Interaction & feedback | 8.1 (partial) | Drafts survive process death; selection, tooltips, focus ring. Drag, timing and errors unobserved | forgiveness, feedback |
| **Overall** | **7.9** | Lowest 7.6 → limit 9.6, not binding. Stability band top 10, not binding. No caps | |

Limit on this score: Iconography, Hierarchy and Clarity, all tied to the player and its unnamed controls, and 21 unobserved checks.

### Tablet: Overall 7.7

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 8.0 | As phone; one-line Entry rows at this width | accessibility |
| Hierarchy | 7.4 | Three-level structure reads well when populated. Welcome, empty Library and short lists leave most of 1280×800dp blank with content pinned top-leading. A blank band sits between the Now Playing title and its content | hierarchy |
| Spacing & density | 7.3 | Detail is left-packed with about 86dp spare on the right. Entries inside the player stretch to about 1,160dp; the mini player spans the full width for a 560dp control group | content-first |
| Color & contrast | 8.2 | Same palette and results | accessibility |
| Iconography | 7.6 | As phone. Two "More actions" buttons in one window | conventions |
| Consistency & polish | 7.8 (stability 9.6 both) | 0.0dp movement. The stretched Entries page breaks the app's own width rule. Detail shows a Back arrow while its parent list is visible | consistency |
| Clarity | 7.7 | As phone. Selected directory row makes context clearer than on phone | plain-language |
| Platform fit | 8.1 | Looks 8.0, Behaves 8.2 → (8.0 + 16.4) / 3 | adaptability |
| Interaction & feedback | 8.2 (partial) | Hover, right-click menu, Ctrl+A, focus ring, live resize and process death all observed | feedback, keyboard-efficiency |
| **Overall** | **7.7** | Lowest 7.3 → limit 9.3, not binding. No caps | |

Limit on this score: use of the wide window. Behaviour is the tablet's strength.

### Foldable: Overall 7.6

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.9 | Clean at 100%. In 325 to 360dp panes titles wrap and metadata orphans ("45:12" alone on a line, `sim/fold/light/31-podcast.png`) | craft |
| Hierarchy | 7.5 | Flat and book postures read well. In tabletop the lower half is mostly bars | hierarchy |
| Spacing & density | 7.2 | Finding 1. At 200% two panes leave a 166dp title column: three-line titles, four-line metadata, about 1.3 Entries visible (`fold/large/10-f1-01-playlists.png`) | content-first, adaptability |
| Color & contrast | 8.2 | Same palette and results | accessibility |
| Iconography | 7.6 | As tablet | conventions |
| Consistency & polish | 7.8 (stability 9.6 both) | 0.0dp movement in flat. Sheets are centred across the hinge line in flat posture, which is acceptable on a seamless panel | stability |
| Clarity | 7.6 | As phone. Tabletop hides what the selected podcast contains | plain-language |
| Platform fit | 8.0 | Looks 7.6, Behaves 8.2 → (7.6 + 16.4) / 3 | adaptability |
| Interaction & feedback | 8.2 (partial) | Playback and drafts continue through four posture changes and the cover display | stability, forgiveness |
| **Overall** | **7.6** | Lowest 7.2 → limit 9.2, not binding. No caps | |

**Cover and posture effects.** The cover display behaves as a slightly wider phone and would score as the phone does. Book posture is the best state on this device: panes and the player both split at the hinge and titles fit one line. Tabletop Now Playing is good. Tabletop list and detail is the weakest state on any target and is why Spacing & density is the lowest score in the review.

## Findings, ranked

All are minor by checklist severity. Order is by cost to the person.

| # | Target | Screen | Evidence | Measured problem | Check or principle | Likely cause | Smallest useful fix |
|---|---|---|---|---|---|---|---|
| 1 | Foldable | Library with a podcast open, tabletop | `fold/probes/05a-tabletop.png`, `05b-tabletop-scrolled.png` and their XML | Detail content viewport is 482 to 632dp, which is 150dp of an 851dp window. No Episode row before or after one scroll. Bars take 48 + 72 + 12 + 80dp of the lower half. Detail is also capped to 592dp of 883dp width | L5; content-first | The tabletop branch puts the full detail scaffold, mini player and bottom bar below the fold and keeps the large headline. The under-480dp rule tests window height, not pane height | Apply the existing compact-height treatment to the lower pane: title in the bar from the start, no headline block. That frees about 110dp, which brings the search field, the count and the top of the first Episode row into view |
| 2 | Tablet | Now Playing → Entries | `sim/tablet/light/18-entries.png`, `tablet/player/05-f4-05-up-next.png` | Rows about 1,160dp wide; Play and overflow about 1,000dp from the title; progress bars about 1,100dp | L4; consistency | This page does not use the 592dp column | Cap the list at 592dp, aligned with the player title |
| 3 | Phone | New Playlist, landscape, keyboard open | `phone/editing/24-f6-03-rotated.png` and XML | "Name" label 9.1dp of 18.3dp; no page title; the rail's Library item is under the keyboard | L3; craft | The app bar is removed while typing at compact height and the field starts at the top inset | Add 8 to 12dp top padding when the bar is hidden |
| 4 | All | Labels | `phone/dark/14-f1-05-transport` ("Now playing" in `matrix.log`) against player title; sheets and editors | "Now playing" and "Now Playing"; "Play Now", "Play Next", "Play Last" in title case beside "Start timer", "Discard draft", "Add podcasts"; "Current Listening streak" | COPY-04 (fail, minor); plain-language | Domain nouns are capitalised by rule, but some non-domain words follow | Keep capitals for domain nouns and named commands only; change the row label to "Now Playing" |
| 5 | All | Now Playing | `sim/*/light/15-expanded.png` | "1.0×" label in secondary grey, the other three in blue. A 16dp grey track at 4.07:1 reads as a full bar near 0:00 | hierarchy; consistency | Speed shows a value, not a name, and takes the value style. Default inactive track colour | One label colour for all four. Lighten the inactive track toward 3:1 or thin it |
| 6 | Tablet, foldable | Library with Episode open | `tablet/light/32-f2-03-episode.xml`: `[880,64]` and `[2284,64]` | Two buttons named "More actions". The capture script opened the Library one at light step 33 ("Refresh all feeds") and the Episode one at dark step 23 ("Download", "Share Episode"). Both menus open at their own triggers | AX-01 note; accessibility | One shared string | "More Library actions", "More Episode actions" |
| 7 | Foldable, phone | Playlist at 200% | `fold/large/10-f1-01-playlists.png`, phone `large/` queue frames | Entry rows keep handle, Play and overflow inline. Foldable: 166dp title column. Phone: about one Entry per screen. Episode rows already move actions to their own line | TYPE-05 passes; adaptability | Entry row has no large-text variant; two panes are kept at any font scale | Reuse the Episode row's wrap for Entries. On foldable, drop to one pane at font scale 1.5 and above |
| 8 | Phone | New Playlist after rotating back | `phone/editing/25`, `26` against `23` | Bar `#efedf7` with unscrolled content; was `#faf8ff` | craft | Scroll state not reset on configuration change | Reset the bar's scroll behaviour state when the pane recomposes |
| 9 | Tablet | Empty Library, Welcome | `tablet/probes/21-empty-library.png`, `sim/tablet/setup/01-welcome.png` | Empty state top-leading in a 400dp pane; detail blank with no placeholder | hierarchy | Empty directory replaces the list only | Show the usual detail placeholder, or centre the empty state across both panes |
| 10 | All | Library bar | `sim/phone/light/30-library.png` | Four bar actions, and the overflow holds one item | CTRL-06 note; discoverable-commands | Refresh was added to a new menu | Design preference: move Refresh into the bar's place of the overflow, or pull to refresh |
| 11 | Tablet, foldable | Any two-pane detail | all two-pane frames | Detail shows a Back arrow while the list is beside it | conventions | Same scaffold as phone | Design preference: hide the arrow at the first detail level when two panes show |
| 12 | Phone | Podcast after scroll | `phone/repeat/06-scrolled.png` | "Deep Field" in the bar while the headline is still fully visible | craft | Collapse threshold | Show the bar title only after the headline leaves |

Defects: 1, 2, 3, 4, 5, 6, 7, 8, 9, 12. Design preferences: 10, 11. Evidence gaps are listed at the end.

**Accessibility cost of the owner's unnamed players.** Measured effect: none in the trees. The mini player artwork is named "Now Playing: Market Hours · The long life of a shipping container" and the queue button "“Default” · 2 Entries after the current one". The cost is to sighted people, and it is larger in this fixture because every tile is two letters. I score that under Clarity, not Accessibility.

## Highest-impact design opportunity per target

**Phone: make the artwork, not the seek bar, the first thing seen on Now Playing.** Keep the unnamed, artwork-led design. A side-by-side of the current screen and one with a lighter or thinner inactive track, one label colour for the four actions, and the Chapter name row filled, would show the eye going artwork → Play → position, where now it goes to the grey bar first. Show it at 0:01 and at mid-Episode, light and dark, with real artwork, not initials.

**Tablet: put Entries beside the player.** With 1,280dp there is room for artwork and controls on the left and the Entries list on the right at 592dp. A side-by-side with the current full-width Entries page would show reordering and switching Playlist without leaving the player, and pointer travel of about 100dp where it is now about 1,000dp.

**Foldable: treat the lower half in tabletop as a short window.** A side-by-side at the same posture, current against a compact header with the title in the bar, would show the search field, the count and the start of the Episode list where there is none. A further variant could fold the mini player's five controls and the three destinations into one row for this posture only, which would add about 80dp and show two full rows.

## Evidence gaps

Marked N/O and not credited:

- Physical hinge feel, crease and half-fold angles on hardware. Simulated unfolded frames have no hinge.
- Live TalkBack speech and traversal order. Names, roles and states come from trees and the instrumentation test.
- Timing: RESP-01, RESP-02, FOOT-02, launch time, typing latency. No physical performance.
- Drag to reorder, autoscroll, drop feedback and undo of a drop.
- Full keyboard-only run of a core task; arrow keys in lists; Page and Home keys; the system shortcuts panel.
- Errors and recovery, long operations, feed refresh, sync, permission prompts, the notification and media controls, the Sharesheet itself, Android Auto.
- Predictive back animation; reduced motion; contrast and bold-text preferences; languages other than English and right-to-left.
- Connected displays, multi-instance and drag between apps. Window resize was run on tablet only.
- Release footprint and audio.
- F1 at light step 13 on every target (no stable frame).
- The cause of the focused Search Episodes field in `phone/dark/21-f2-02-podcast`.
- Whether a snackbar appears in the captured flows; I saw none in the frames I viewed.

## Next step

Target: foldable, tabletop list and detail · Anti-pattern: chrome crowding out content · Root cause: compact-height rule keyed to window height · Change: apply it to pane height in tabletop · Principle: content-first, adaptability · Expected effect: the Episode list begins inside the first viewport below the fold; foldable Spacing & density from 7.2 toward the tablet's 7.3 to 7.5, and L5 from partial to pass.
