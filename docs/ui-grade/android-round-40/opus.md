# PodList Android — round 40 independent grade (Opus)

Reviewer: Claude Opus 5.5, acting as the review sub-agent. Method: the full audit in `~/Documents/UI_Guidelines` at `0c0e8dd` (checked), in CRITIQUE.md's report format, per `docs/ui-grade/android-round-40/BRIEF.md`. Evidence: frozen `podlist-grading/android-40/`. App and design sources were read from `podlist-grading/android-40/frozen/`.

## Calibration (scored before any PodList image was opened)

| Category | Things `02-project-headings.png` | BBEdit `30-settings-menus-and-shortcuts.png` |
|---|---|---|
| Typography | 8.7 | 6.8 |
| Hierarchy | 8.8 | 6.5 |
| Spacing & density | 8.6 | 6.4 |
| Color & contrast | 8.0 | 6.3 |
| Iconography | 8.3 | 5.6 |
| Consistency & polish | 8.5 | 6.2 |
| Clarity | 8.5 | 6.9 |
| **Mean** | **8.49** | **6.39** |

- **Things:** the only weakness was the low-contrast gray "15 days left" / Buy now trial text.
- **BBEdit:** truncated "FTP/SFTP Bro…" and "Preview Wind…", light-gray "click to set", mixed illustrative icons, a top row clipped under the title bar, and empty striped rows.
- **Offset from the published Opus means:** Things −0.15 against 8.64, BBEdit −0.34 against 6.73. I read slightly stricter than the reference set, more so at the middle of the scale. I didn't adjust the PodList scores for this; read them with that offset in mind.

## Disclosures

- **Prior score exposure.**
  - `examples/grades/README.md`, which the brief requires, shows the existing model calibration means and the published Android platform-fit grades (Niagara, BuzzKill, Solid Explorer, Google Calendar). I saw them. None of it is a PodList score.
  - The startup hook showed a ~2 KB preview of bd memories: build, emulator, lint and bench notes, with no PodList scores. I didn't open the full output or use bd.
  - While looking for measurement logs I saw the first five lines of `changes-check.log`: "identical preview titles pass", "adjacent toolbar controls pass", "empty Library guidance pass" on tablet and fold. They name earlier fix checks but carry no scores. I stopped reading there.
  - I didn't open other reviews, past grades, issues, `BRIEF-draft.md`, `BRIEF-indexed.md` or `audit.log`.
- **Evidence-folder anomaly.** An ImageMagick `compare` command wrote `diff.png` into `phone/feedback/`. I deleted it straight away. No other evidence file was created, changed or removed. All other scratch output went to the session scratchpad.
- **A reading I corrected.** From a downscaled montage I first read the fold tabletop player as putting the scrubber and transport above the hinge. The tree (`fold/behaviour/03-1-tabletop.xml`) shows Position at y 1212–1319 and transport from y 1397, all below the hinge at y≈1038. The art is above. That fits `PlayerLayout` in `PlayerPresentation.kt` lines 427–447. No finding.
- **Fixture artefact, not a finding.** One silent MP3 serves every Episode, so rows show their feed duration (for example 12:34 / 29:08) while the player reports 37:20.

## Frame

- **Task:** choose what to hear next (from Views, a Podcast or search), arrange it in a Playlist, and control playback, with undo for every change.
- **Targets:** Android phone (compact), Android tablet (expanded, plus a freeform window), Android book-style foldable (inner expanded or medium, cover compact).
- **Era:** current build. Debug APK 0.1.0, SHA-256 34de48c0…32fa. Compile SDK 37.2, target 37, min 34. Compose BOM 2026.09.00, Material 3 1.4.0.
  - Emulators run Android 16 / API 36: Pixel 7 1080×2400 @420 dpi; Pixel Tablet 2560×1600 @320 dpi; Pixel 9 Pro Fold 2076×2152 @390 dpi with a 1080×2424 cover.
  - APKsim runs Android 17 / API 37, light and dark.
  - Settings exercised: System default, Dark, 200% font, contrast requested (`UiModeManager.contrast`), hardware keyboard and pointer.
- **Posture:** sovereign while curating and listening at length; transient when glancing at the mini player.
- **Audience:** perpetual intermediate.
- **Nearest exemplar:** Google Calendar on Android, from the published platform-fit set, for its adaptive Material 3 grammar (rail, list–detail, bounded sheets). It's a reference, not a look to copy.
- **Character:** calm, plain Material 3 on a cool lavender-white surface. PodList blue #2B50C8 carries the accents. The system type scale has a few custom line heights. Content leads.
- **Owner decisions (scored for their effects):**
  - three destinations (Views, Playlists, Library);
  - "View" terminology;
  - PodList blue;
  - artwork-led players with no visible podcast or Episode name.

## Evidence used

- **Inventory:** `inventory.tsv` has 932 image–tree pairs.
- **Rig agreement:** `comparison.tsv` shows APKsim and emulator anchors within 0.41 dp everywhere except phone/player (Position, Play and Sleep off by 6.476 dp; Collapse off by 24 dp).
  - So the phone light player is scored from the emulator frames `phone/light/13–19` and `phone/player/01–07`. The APKsim phone light 15–20 frames are diagnostic only.
- **Images reviewed:** about 260 frames opened. Most were in reduced montages; single frames were opened where detail mattered (focus rings, hinge placement, sheets).
  - **Phone:** setup 01–03; APKsim light 00, 10–12, 30–33, 35, 36, 38, 40–42, 50, 51; dark 00, 11, 12, 15, 16, 18–20, 30, 41, 42, 50; emulator behaviour 00–10, large 01–05a, 10, 12, 21–23, 26, 28, 30, 31, 33, player 01–07, feedback 00–17, lifecycle, editing, probes, settings, trim, reveal, fallback, supplement 18–20.
  - **Tablet:** APKsim light 00, 11, 12, 15, 16, 18, 31–33, 38, 41, 50; dark 00, 15, 36, 50; behaviour 02, 03, 06, 07, 09–11; editing 03, 06, 12, 23, 24, 26; feedback 01, 04, 07, 09, 13, 17; probes 10–12; supplement 18.
  - **Fold:** APKsim light 00, 12, 15, 18, 33, 50; dark 00, 16, 19, 32, 42, 50; behaviour 02, 03-0..3, 06, 07-0..3, 09, 10, 11; probes 01b, 05a, 05b, 11, 11a, 11b, 13, 14, 16; supplement 18, 20.
- **Trees and logs only (no image opened):**
  - the remaining tablet and fold editing, large, feedback, lifecycle, player and settings frames, read through their XML, `matrix.log`, `feedback.log`, `lifecycle.log` and `extra.log`;
  - every tree on every device for the AX-01 sweep (phone 252, tablet 243, fold 260);
  - `measurements.log` and `focus-measurements.log`.
- **Tests read (names and results only):** `tests.txt` reports OK (9 tests) on each device for `UiStabilityTest` (8) and `SheetFeedbackTest` (1). Test names include independent Entry and mini-player controls at 1× and 2×, platform-node names for player icons, the enlarged Add sheet keeping both placement actions, Sleep rejecting invalid minutes, and the sheet keeping Undo reachable. `checks/` holds JUnit XML; `AdaptiveLayoutTest` reports 89 tests, 0 failures. I didn't credit anything from the tests that frames or trees didn't also show.

## Flows

- **Tasks run:**
  - F1 Playlist Entries and actions;
  - F2 Library → Podcast → Episode → Add;
  - F3 Views → View;
  - F4 player, Sleep, Entries, Switch Playlist;
  - F5 search and Save as a View;
  - F6 New Playlist draft across rotation or fold, and reopen;
  - F7 selection, Ctrl+A, Back;
  - F8 Entries / History / Timeline tabs;
  - F9 draft across process death;
  - feedback: duplicate name, create, Ctrl+Z, Ctrl+Shift+Z, contrast, Tab order, help;
  - settings, Trim and reveal undo stacks;
  - fallback: missing artwork, 503 sync, Ctrl+P, Ctrl+F.
- **Conditions:** phone portrait and landscape; tablet landscape, portrait and a freeform window (388×690 dp); fold book, tabletop, flat and closed (cover). Light and dark, 200% font, contrast requested.
- **Timed runs:** none. RESP and FOOT are N/O on emulators, per the brief.
- **Measurements:**
  - core anchors: `comparison.tsv`;
  - F6 and F9 field and action boxes: `measurements.log`. "Weekend" and Create Playlist hold identical boxes before rotation or fold and after restore: phone (42,346,1038,587); tablet (1236,208,2356,390); fold (1093,331,2037,554).
  - focus: `focus-measurements.log`. The tab focus ring #2B50C8 measures 5.55:1 against its fill and 6.46:1 against the surface; under contrast it's #002781 at 10.25 and 12.40. The button ring is #171B2C on #CACDE4 at 10.87:1. Dark tab focus is #B8C4FF at 8.98 and 10.93.
- **Failures:** none. The one >2 dp anchor difference (phone player) is between the APKsim and emulator rigs, not between steps of a flow, so it isn't a FLOW-01 movement.

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Playlists list / detail | Snackbar, bottom, above mini player: "Created Playlist “Outdoors”" | none | none | Snackbar action, then an app-bar icon labelled "Undo: …" / "Redo: …" | "This Playlist has no Entries yet." + Find Episodes (tonal) | none | + in the app bar | Help in Settings |
| New Playlist / New View | Created → snackbar | Inline red under the field: "There’s already a Playlist called “Default”." Create disabled | none | as above | n/a | none | Bottom action bar above the keyboard: Discard draft (text) + Create (filled), trailing | "15 Episodes match", live |
| Podcast / Episode detail | Snackbar | none | none | Snackbar + app-bar icon | n/a | none | Per-row Play; Resume button on Episode | Show podcast details link |
| Add to a Playlist sheet | Snackbar "Undo: Added 1 Entry to “Default”" | none | none | as above | n/a | Notice in the sheet: "Already in this Playlist. Moving the Entry keeps your progress." | **Play next / Play last, equal tonal pair** | Close sheet |
| Sleep sheet | Snackbar | Invalid minutes rejected (test) | none | n/a | n/a | none | Start timer (filled), trailing | Chips 15–60, End of Episode |
| Trim silence sheet | Snackbar "Changed Trim silence to Gentle / Undo" | none | none | Snackbar; Ctrl+Z scrolls the row into view | n/a | none | Done | Explanatory copy per option |
| Settings | Snackbar "Changed Volume boost to On / Undo" | Inline row status "Server update required" | none | as above | n/a | Row: "Audio effects unavailable — Update your PodList server…" | n/a | Help: Getting started, Keyboard shortcuts |
| Views root | n/a | Snackbar "The server couldn’t sync. Showing local data. / Try again" | none | as above | "No Subscriptions yet…" + Add podcasts | none | n/a | Getting started guide (3 steps, Hide) |
| History / Timeline | n/a | none | none | n/a | "No History yet. Finish an Episode from Entries to build it." + Show Entries | none | n/a | Timeline intro copy |
| Tablet / fold spare detail pane | n/a | none | none | n/a | Preview heading: "Now in “Default”" + Open Playlist, or "Latest Episodes" | none | Open Playlist / Open View text button | n/a |

**Mismatches**
1. **Main action emphasis in sheets.** Sleep has one filled Start timer and New Playlist one filled Create. The Add sheet presents Play next and Play last as an equal tonal pair with no default, so the main action has no consistent emphasis. Screens: Add sheet vs Sleep and New Playlist. Minor.
2. **Spare-pane heading vs selected detail.** On tablet and fold the root detail pane shows a preview headed "Now in “Default”" or "Latest Episodes", with no list row highlighted. Once a row is selected, the same pane shows that item with the row highlighted. The heading tells the two apart, but "Now in" is the weakest phrase in the app. Screens: Playlists and Views roots vs selected detail. Minor.
3. **Undo carrier changes with time.** Undo starts as a snackbar action, then moves to an app-bar icon once the snackbar times out (`supplement/*/18–20`). It's consistent across screens and labelled each time, so it's a designed two-stage pattern rather than a mismatch. Noted only because it adds a fourth or fifth app-bar action on Library (see finding 3).

## Checklist

All 81 core IDs. P pass · F fail · O N/O · A N/A. Columns: phone / tablet / fold.

| ID | Ph | Tb | Fd | Evidence or reason |
|---|---|---|---|---|
| FLOW-01 | P | P | P | Anchors hold across steps; F6/F9 boxes identical (`measurements.log`) |
| FLOW-02 | P | P | P | Focus stays in Name through rotation or fold; Tab focus lands predictably (`focus-measurements.log`) |
| FLOW-03 | O | O | O | No late-arrival-while-typing probe |
| FLOW-04 | P | P | P | Undo/Redo and the 503 snackbar sit above the mini player; New Playlist actions sit above the IME |
| FLOW-05 | A | P | P | Phone is single-pane; list and detail app bars share a top edge on tablet and fold |
| FLOW-06 | P | P | P | Empty states on Views, Library, Playlist, History; the preview pane labels suggestions |
| FLOW-07 | P | P | P | Create actions trailing in a bottom bar on every editor |
| KEY-01 | P | P | P | Tab, rail focus, Ctrl+F/P/A/Z, Shift+Tab; menus have keyboard alternatives (Move up/down) |
| KEY-04 | P | P | P | Ring 5.55/6.46:1; Shift+Tab reverses; New Playlist focused after undo |
| KEY-06 | O | O | O | International layouts not tested |
| KEY-07 | O | O | O | Page Up/Down, Home/End not probed |
| KEY-08 | P | P | P | Keyboard shortcuts sheet in Help, with a text-field note |
| DLG-01 | P | P | P | No alerts for routine undoable actions; delete goes to Trash with Undo |
| DLG-02 | O | O | O | No alert observed |
| DLG-03 | O | O | O | No alert observed |
| DLG-04 | O | O | O | No destructive alert observed |
| DLG-05 | O | O | O | No destructive alert observed |
| DLG-07 | P | P | P | Sheets use Close + one action, or Done alone |
| DLG-09 | P | P | P | Anchored overflow and context menus; Switch Playlist popup dismisses cleanly |
| CTRL-02 | A | A | A | No checkbox hierarchies |
| CTRL-03 | P | P | P | Outlined fields keep "Name", "Search the Library", "Minutes" labels |
| CTRL-04 | P | P | P | Inline duplicate-name error; Sleep minutes validated |
| CTRL-05 | P | P | P | Prominence by filled/tonal/text style, not size |
| CTRL-06 | P | P | P | Row overflow holds related commands; Play stays outside |
| CTRL-07 | P | P | P | "Search the Library" / "Search Episodes" name the scope; no history shown |
| CTRL-08 | O | O | O | No long operation captured |
| LIST-01 | A | A | A | No column data |
| LIST-02 | P | P | P | "Stream", "5 Episodes", "Latest Episodes" headings |
| LIST-03 | P | P | P | Sorting set in View conditions ("Shortest first") |
| LIST-04 | A | A | A | No dense multi-column rows |
| LIST-05 | A | A | A | No disclosure rows |
| LIST-06 | P | P | P | Selected rows get a fill and a leading bar (measured 3.14:1 phone, 4.39:1 tablet/fold); radios in sheets |
| LIST-07 | P | P | P | Tap opens, long-press selects, Ctrl+A; arrow keys not shown (O within) |
| DATA-01 | P | P | P | Drafts survive rotation, fold and process death (PIDs 12235→12457 phone, 12285→12507 tablet, 14542→14757 fold) |
| DATA-04 | P | P | P | Multi-step LIFO Undo/Redo, Ctrl+Z / Ctrl+Shift+Z (`reveal/*`) |
| DATA-05 | P | P | P | Ctrl+Z scrolls the Trim row back into view and shows "Off" (`trim/phone`) |
| DATA-06 | P | P | P | Destination and draft restored after kill; scroll kept across appearance change |
| DRAG-01 | P | P | P | Drag handles plus Move up / Move down |
| DRAG-03 | O | O | O | No drag performed |
| DRAG-05 | O | O | O | No drag performed |
| DRAG-06 | O | O | O | No drag performed |
| PTR-03 | O | P | P | Hover highlight and right-click menu on tablet and fold; phone pointer not tested |
| PTR-04 | P | P | P | Focus tooltips: "Back", "Subscription settings", "New Playlist" |
| APPEAR-03 | P | P | P | Contrast preference moves blue #2B50C8→#002781 and secondary text #46464F→#1B1B21, then restores; dark works |
| APPEAR-04 | P | P | P | See the measurement table below |
| APPEAR-05 | O | O | O | Remove animations not probed |
| APPEAR-09 | P | P | P | Material symbols, one weight |
| APPEAR-10 | P | P | P | Tonal and filled controls clearly separate from rows |
| APPEAR-11 | P | P | P | Rotation, fold-pose and 503 frames coherent; fallback art instead of holes |
| TYPE-02 | P | P | P | One family, Regular/Medium |
| TYPE-03 | P | P | P | Smallest text 12 sp; 200% font without clipping |
| TYPE-05 | P | P | P | 24/16 and 21/14 leading; hierarchy holds at 200% |
| TYPE-06 | P | P | P | Show notes and settings copy within measure; tablet detail pane bounded |
| TYPE-07 | P | P | P | No all-caps text |
| TYPE-08 | P | P | P | “ ” ’ … · used throughout |
| COPY-01 | P | P | P | Specific verbs (Create Playlist, Discard draft, Play next); View/Entry/Playlist used consistently |
| COPY-02 | P | P | P | Sync error near the content with Try again; inline name error |
| COPY-03 | P | P | P | Each empty state names its next step |
| COPY-04 | P | P | P | Sentence case, with product nouns capitalised consistently |
| COPY-05 | A | A | A | No generated content |
| AX-01 | P | P | P | 0 unnamed actions in 755 trees; the 34 unnamed clickables are clipped rows at viewport edges |
| AX-02 | P | P | P | Selection uses fill + bar + text ("Current Entry"); errors in text |
| AX-04 | P | P | P | Swipe actions duplicated in overflow; drag has Move up/down |
| AX-05 | P | P | P | No autoplay; transport always available |
| START-01 | P | P | P | Local start shows Views with a guide at once |
| START-02 | P | P | P | Hide removes the guide; Getting started stays in Help |
| START-03 | P | P | P | Three-step guide in context; dismissible |
| START-04 | O | O | O | No permission request observed |
| START-05 | O | O | O | No permission request observed |
| START-06 | P | P | P | No account; "None. This device keeps everything itself." |
| START-07 | A | A | A | No account creation |
| EDIT-02 | P | P | P | Ctrl+A in lists; platform text editing in fields |
| EDIT-05 | O | O | O | Copy representations not probed |
| WIN-03 | P | P | P | Portrait, landscape, 200% font, freeform 388 dp, fold poses, cover |
| TOOL-06 | A | A | A | No hideable toolbar |
| SIDE-03 | A | A | A | Panes are never hidden by the person |
| SIDE-04 | A | P | P | Selected Playlist/Podcast row highlighted. The root preview is labelled as a preview, not a selection (see mismatch 2) |
| SET-01 | P | P | P | One Settings place; Playlist settings with the Playlist; Podcast settings on the Podcast |
| RESP-01 | O | O | O | Emulator, per brief |
| RESP-02 | O | O | O | Emulator, per brief |
| FOOT-02 | O | O | O | Emulator, per brief |

**Totals**

| Device | Pass | Fail | N/O | N/A | Coverage |
|---|---|---|---|---|---|
| Phone | 52 | 0 | 19 | 10 | 52 / 71 = **73.2%** |
| Tablet | 55 | 0 | 18 | 8 | 55 / 73 = **75.3%** |
| Fold | 55 | 0 | 18 | 8 | 55 / 73 = **75.3%** |

- **Failures by severity:** none among the verified items on any target. "No failures" holds only for the ~73–75% that the evidence covers. Keyboard paging, dialogs, drag mechanics, permissions, reduced motion and timing are unverified.
- **N/O:** FLOW-03, KEY-06, KEY-07, DLG-02, DLG-03, DLG-04, DLG-05, CTRL-08, DRAG-03, DRAG-05, DRAG-06, APPEAR-05, START-04, START-05, EDIT-05, RESP-01, RESP-02, FOOT-02, plus PTR-03 on phone.
- **N/A:** CTRL-02, LIST-01, LIST-04, LIST-05, COPY-05, START-07, TOOL-06, SIDE-03 (all targets); FLOW-05 and SIDE-04 (phone, single pane).
- **Also N/O per the brief:** physical hinge feel, live TalkBack, physical performance, timed typing, footprint, B6 connected displays. The Sharesheet and notifications weren't exercised.

### Contrast measured (WCAG 2, `tools/contrast.py`)

| Pair | Ratio | Use | Result |
|---|---|---|---|
| #46464F on #FAF8FF | 8.86 | secondary text | pass |
| #46464F on #EFEDF7 | 8.06 | secondary text on mini player / sheet | pass |
| #2B50C8 on #FAF8FF | 6.46 | links, "Current Entry", tab label | pass |
| #2B50C8 on #EFEDF7 | 5.88 | blue on container | pass |
| #2B50C8 on #DDE1FF | 5.28 | blue on primary container | pass |
| #FFFFFF on #2B50C8 | 6.81 | filled button text, "DF" tile | pass |
| #777680 on #FAF8FF | 4.25 | outline (field borders, off-switch track), non-text | pass ≥3:1 |
| #C7C5D0 on #FAF8FF | 1.62 | outlineVariant dividers | decorative, exempt |
| #176B39 on #FAF8FF | 6.23 | Subscribed green | pass |
| #BA1A1A on #FAF8FF | 6.13 | error text | pass |
| White on cover inks #874021 … #274BAA (8 colours) | 7.15–7.86 | initials on fallback art | pass |
| #C7C5D0 on #121318 | 10.89 | dark secondary text | pass |
| #B8C4FF on #121318 / #1E1F27 | 10.93 / 9.67 | dark accent | pass |
| #918F9A on #121318 | 5.83 | dark outline | pass |
| #80DB9A on #121318 | 11.06 | dark Subscribed | pass |
| #002781 on #B8C4FF | 7.70 | dark filled button text (onPrimary on primary) | pass |
| Selected-row indicator vs fill | 3.14 phone / 4.39 tablet and fold | `measurements.log` | pass ≥3:1, narrowly on phone |

## Android signals

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native (R,S) | Native | Native | Bottom bar for three destinations on phone and cover; top app bar with Up on inner screens; rail on expanded windows. No Up at roots |
| L2 Visual language | Native | Native | Native | Consistent Material 3 with a custom blue; symbols read clearly |
| L3 Density, text, frame | Native | Native | Native | Row actions 48 dp (126 px @2.625, 96 px @2.0, 117 px @2.4375); 12 sp minimum; 200% without clipping; edge to edge; actions above the IME |
| L4 Uses the window | — | Native | Native | Rail plus list–detail; bounded sheets (Add, Keyboard shortcuts); detail pane bounded. Now Playing leaves a large idle lower area at 1280 dp (finding 5) |
| L5 Fold-aware layout | — | — | Native | Book: art ends x≈993 and controls start x≈1078, around the hinge at x≈1038. Tabletop: list above / detail below with the divider at y≈1037, and the player puts art above and all controls below (`03-1-tabletop.xml`) |
| B1 System Back | Native (R) | Native | Native | Back exits selection, closes the IME then returns, and returns to Views at 200%. Predictive-Back animation not observed |
| B2 Preferences and access | Native | Native | Native | Names on every action; sp scaling to 200%; Light, Dark and System default; contrast preference honoured. TalkBack live N/O |
| B3 System surfaces and lifecycle | Native | Native | Native | State restored after a true process death on all three. Share Episode exists (Sharesheet not opened); notifications and permissions N/O |
| B4 Input parity | — | Native | Native | Visible focus, Ctrl shortcuts, hover, right-click menu (Play now / Add to a Playlist / Select Episode) |
| B5 Windowing and transfer | — | Adapted | Adapted | Freeform 388×690 dp keeps the Playlist and playback and switches to a bottom bar; full screen restores the selection. Split-screen and caption-bar overlap not tested |
| B6 Connected displays | — | N/O | N/O | Not exercised |
| B7 Fold continuity | — | — | Native | Playback 0:24→1:26 across book, tabletop, closed and flat; detail kept on the cover; Weekend draft kept through fold |
| B8 Cover and inner displays | — | — | Native | Cover gets its own phone layout with bottom bar, 200% and dark; search works there |

**Looks / Behaves**

| Target | Looks | Behaves | Platform fit |
|---|---|---|---|
| Phone | 8.0 | 7.8 | (8.0 + 15.6) ÷ 3 = **7.9** |
| Tablet | 7.8 | 7.8 | (7.8 + 15.6) ÷ 3 = **7.8** |
| Fold | 8.0 | 8.0 | (8.0 + 16.0) ÷ 3 = **8.0** |

## Scores

No checklist caps apply: there are no verified failures. The stability sub-score is 8.0 in light and dark on every target. No FLOW failure was measured; two minor inventory mismatches keep it out of the Exemplary band. FLOW-03 is unprobed.

### Phone

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.8 | System face on a tidy M3 scale (16/24, 14/21, 12/18, 20/28); curly punctuation; holds at 200%. Metadata lines are small and dense ("Nov 3 · In progress · 12:34 / 29:08") | Legibility, restraint |
| Hierarchy | 7.3 | Clear title → row → metadata. But the Add sheet's equal Play next / Play last pair has no lead. The expanded player's only visible identifier is "Episode · Nov 5 · 37:20", so the artwork carries identity. Library holds up to five app-bar actions once Undo appears | Visual hierarchy, one main action |
| Spacing & density | 7.4 | 8 dp rhythm, 48 dp targets. Mini player + bottom bar take ≈17% of height at default, and much more at 200%, where row actions wrap below the text | Density appropriate to task |
| Color & contrast | 7.9 | PodList blue used sparingly; every text pair ≥5.28:1; contrast preference implemented. The phone selected-row indicator is only 3.14:1 | Contrast, meaning over decoration |
| Iconography | 7.6 | Consistent Material symbols. The green filled check for Subscribed and the list icon for Entries need their labels to be read correctly | Familiar meaning |
| Consistency & polish | **7.7 (stability 8.0)** | One undo grammar everywhere; editors share a bottom action bar; same snackbar placement. Sheet action emphasis varies (mismatch 1) | Consistency |
| Clarity | 7.0 | Specific copy, good empty states, honest protocol messages ("Update your PodList server…"). Owner decision: no visible podcast/Episode name in either player, so the art and a date stand in for "what is playing" | Recognition over recall |
| Interaction & feedback | 8.1 | Multi-step undo with reveal, drafts through process death, keyboard shortcuts with a reference, inline validation, sync error with retry. Partial: TalkBack live, timing and drag N/O | Forgiveness, feedback |
| Platform fit | 7.9 | Table above | Platform grammar |
| **Overall** | **7.6** | Lowest 7.0 + 2.0 = 9.0 cap, not binding | |

### Tablet

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.8 | As phone; detail pane keeps a reading measure | |
| Hierarchy | 7.2 | List–detail reads well. The root preview pane ("Now in “Default”") looks like a selected detail with no list highlight. Now Playing centres art left and controls right with an idle lower half | Hierarchy, focus |
| Spacing & density | 7.2 | Rail + list + detail use the width. Mini player floats full-width under both panes. Now Playing leaves large empty space at 1280 dp | Use of space |
| Color & contrast | 8.0 | As phone; selected-row indicator 4.39:1 | |
| Iconography | 7.6 | As phone | |
| Consistency & polish | **7.7 (stability 8.0)** | As phone; same mismatches | |
| Clarity | 6.9 | As phone, plus the "Now in “Default”" spare-pane heading, which doesn't say it's a preview | Plain language |
| Interaction & feedback | 8.2 | Adds hover, right-click and visible rail focus; freeform window keeps the task | Input parity |
| Platform fit | 7.8 | Table above | |
| **Overall** | **7.5** | Cap 8.9, not binding | |

### Fold

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.8 | As phone; the cover at 200% holds | |
| Hierarchy | 7.2 | Book and tabletop layouts organised by the hinge. In dark (after an in-app appearance change) the ~350 dp list pane carries five actions (Undo, Refresh, Search, +, Settings): title ends at x 383, Undo starts at x 400, a 7 dp gap. Same preview-pane issue as tablet | |
| Spacing & density | 7.4 | Tabletop split uses the hinge as the pane gap; the tabletop list column ends short of the window's right edge (`probes/05a`) | |
| Color & contrast | 8.0 | As tablet | |
| Iconography | 7.6 | As phone | |
| Consistency & polish | **7.7 (stability 8.0)** | Same grammar on cover and inner displays | |
| Clarity | 6.9 | As tablet | |
| Interaction & feedback | 8.2 | Playback, detail and drafts carry across poses and the cover | Continuity |
| Platform fit | 8.0 | Table above | |
| **Overall** | **7.6** | Cap 8.9, not binding | |

**Owner decisions, scored for effect.**
- **Three destinations:** fit the bottom bar and rail well. No cost.
- **"View" terminology:** used consistently, and the guide explains it ("Views find Episodes for you"). Small learning cost, no consistency cost.
- **PodList blue:** passes everywhere, including the contrast variant. No cost.
- **Artwork-led players without names:** this costs Clarity about 0.4–0.6 on every target.
  - Sighted users identify the Episode by art or initials and "Episode · Nov 5".
  - The accessibility cost falls on low-vision users using magnification, on people with memory or cognitive differences, and on shows whose art looks alike: the patterned initials tiles are distinct but abstract.
  - TalkBack users are fine: the names are in content descriptions and tooltips ("Now Playing: Deep Field · The quiet edge of the solar system · Entry 1 of 4").

## Findings (ranked)

1. **Players carry no visible Episode or podcast name** (owner decision). All targets.
   - **Evidence:** `phone/player/02-f4-02-expanded.png`, `tablet` APKsim `light/15`, `fold/behaviour/03-*`.
   - **Measurement:** the only text identifier is "Episode · Nov 5 · 37:20"; the name exists only in the content description and tooltip.
   - **ID:** none fails; affects Clarity and Hierarchy.
   - **Cause:** owner direction.
   - **Smallest fix (if the owner revisits):** keep the art leading but add a one-line Episode title under the art in the expanded player only, at bodyMedium, so the mini player stays art-led.
2. **Add to a Playlist: two equal choices, no lead.** All targets.
   - **Evidence:** `phone/large/23-f2-04-add-from-detail.png`, APKsim `phone/light/36`.
   - **Measurement:** Play next and Play last share the same tonal style and size.
   - **ID:** inventory mismatch 1; Hierarchy.
   - **Cause:** both placements are treated as primary.
   - **Smallest fix:** make the more common choice (or the last-used one) filled and the other tonal, as Sleep and New Playlist do.
3. **App-bar crowding when Undo or Redo joins Library.** Phone and fold list pane.
   - **Evidence:** APKsim `fold/dark/30-library.json` and `phone/dark/30`.
   - **Measurement:** five actions; title-to-first-icon gap 17 px (≈7 dp) on the fold pane.
   - **ID:** none fails; Hierarchy, L2.
   - **Cause:** the timed-out Undo becomes a persistent icon in addition to four fixed actions.
   - **Smallest fix:** move Refresh all feeds into overflow on compact panes, or fold Undo into the snackbar only while it's showing.
4. **Spare detail pane reads as a selection.** Tablet and fold.
   - **Evidence:** `tablet/feedback/04-undo.png` ("Now in “Default”" + Open Playlist, no row highlighted); APKsim `tablet/light/00` ("Latest Episodes").
   - **ID:** inventory mismatch 2; Clarity. SIDE-04 passes on the reading that it's a labelled preview.
   - **Cause:** `DirectoryPreview.kt` deliberately never writes a selection; the string `preview_playlist` = "Now in “%1$s”".
   - **Smallest fix:** retitle it to say what it is ("Up next in “Default”" / "Preview of “Default”"), or give the source row a light outline while the preview shows.
5. **Tablet Now Playing leaves the lower half idle.**
   - **Evidence:** APKsim `tablet/light/15`, `tablet/behaviour/02`.
   - **Measurement:** art and controls centred in two columns at 1280 dp; the queue isn't shown until Entries is tapped.
   - **ID:** L4 (still Native); Spacing.
   - **Cause:** `PlayerLayout` uses the three-column branch only at ≥1200 dp *including* the queue. Without `entries`, two columns stay vertically centred.
   - **Smallest fix:** on expanded windows open the Entries column by default, or top-align the two columns and put Entries below the controls.
6. **Mini player plus bottom bar dominate at 200% on phone.**
   - **Evidence:** `phone/large/01-f4-01-base.png`, `10-f1-01-playlists.png`.
   - **Measurement:** chrome takes roughly a third of the height; row actions wrap below the text.
   - **ID:** TYPE-05 still passes; Spacing.
   - **Cause:** sp-scaled labels in both bars.
   - **Smallest fix:** cap the bottom-bar label scale (as Material allows) or hide its labels at ≥1.5× font scale; keep the mini player to one row.
7. **Phone selected-row indicator is close to the 3:1 floor.**
   - **Evidence:** `measurements.log` "ratio 3.14" (phone) vs 4.39 on tablet and fold.
   - **ID:** APPEAR-04 passes narrowly.
   - **Cause:** the indicator samples paler on the 420 dpi phone.
   - **Smallest fix:** use `primary` for the leading bar on phone as on tablet.

## Next step (one per target, design opportunity)

- **Phone.**
  - **Anti-pattern:** the expanded player uses its art to say "what is this?".
  - **Change:** within the owner's art-led direction, add one bodyMedium Episode title line under the art in the expanded player and drop the duplicated date line.
  - **Principle:** recognition over recall.
  - **Expected effect:** Clarity +0.4, Hierarchy +0.2, no Platform fit change.
- **Tablet.**
  - **Root cause:** Now Playing doesn't use the expanded window, and the spare pane is ambiguous.
  - **Change:** show Entries beside the transport by default at ≥840 dp (the code already reserves transport width for this), and rename the spare-pane heading to say it's a preview.
  - **Principle:** use the window; plain language.
  - **Expected effect:** Spacing +0.4, Clarity +0.2.
- **Fold.**
  - **Opportunity:** tabletop is already correct. The gain is in the narrow book-pose list pane.
  - **Change:** collapse Refresh into overflow when the list pane is under 400 dp, and make the Add sheet lead with one filled action.
  - **Principle:** one main action; density.
  - **Expected effect:** Hierarchy +0.3.

## Gaps

- **N/O on every target:**
  - RESP-01/02 and FOOT-02 (emulator);
  - physical hinge feel and live TalkBack;
  - timed typing and footprint;
  - B6 connected displays;
  - split-screen and caption-bar overlap (only freeform was tested);
  - the Sharesheet, notifications and permission prompts;
  - drag mechanics (DRAG-03/05/06) and reduced motion;
  - keyboard paging (KEY-07), international layouts (KEY-06), alerts (DLG-02–05);
  - late completion during typing (FLOW-03);
  - copy representations (EDIT-05).
- **Phone pointer (PTR-03)** wasn't exercised.
- **Tablet and fold** editing, large, player and settings flows were judged mostly from trees and logs. Their key frames were opened, but not every frame.
- **Hover tooltips** weren't captured (timing). Focus tooltips were.

## Reply

- **Report:** `docs/ui-grade/android-round-40/opus.md`.
- **Results:**

  | Target | Overall | Platform fit | Coverage |
  |---|---|---|---|
  | Phone | 7.6 | 7.9 | 73.2% |
  | Tablet | 7.5 | 7.8 | 75.3% |
  | Fold | 7.6 | 8.0 | 75.3% |

  No verified checklist failures, so no caps. Stability 8.0 on all three.
- **Key findings:**
  - the player without visible names (owner decision; Clarity cost, TalkBack unaffected);
  - the Add sheet's equal-weight actions;
  - five-action app bars once Undo persists;
  - the ambiguous "Now in “Default”" spare pane on large screens;
  - an idle lower half in tablet Now Playing;
  - chrome dominance at 200% on phone.
- **Strengths:** undo/redo with reveal, process-death draft restore, keyboard and pointer parity, contrast-preference support, and a fold-aware tabletop with art above and controls below the hinge.
- **Gaps:** as above. Timing, live TalkBack, physical hinge, connected displays, split-screen, drag and dialogs are unverified.
