# PodList for Android, round 35: independent review (Fable)

Reviewed 18 December 2026 against `docs/ui-grade/android-round-35/BRIEF.md`, the frozen evidence in `podlist-grading/android-35/`, and UI_Guidelines at `05ce726`.

## Calibration

Scored before opening any PodList image. Order: Typography, Hierarchy, Spacing & density, Color & contrast, Iconography, Consistency & polish, Clarity.

| Reference | Typ | Hier | Space | Color | Icon | Polish | Clarity | Mean |
|---|---|---|---|---|---|---|---|---|
| Things 02 (project headings) | 9.0 | 9.1 | 9.0 | 8.4 | 8.4 | 8.8 | 8.3 | 8.71 |
| BBEdit 30 (settings, menus and shortcuts) | 6.8 | 6.6 | 6.5 | 6.6 | 6.0 | 6.5 | 7.2 | 6.60 |

Both means sit within 0.15 of the family averages in `examples/grades/README.md` (8.64 and 6.73), so no offset is applied to the scores below.

## Results at a glance

| Target | Overall | Platform fit (Looks / Behaves) | Checklist coverage | Failures |
|---|---|---|---|---|
| Phone (Pixel 7, 411 dp) | **7.6** | 8.3 (8.4 / 8.2) | 84% (pass 63 · fail 0 · N/O 12 · N/A 6) | none among verified items |
| Tablet (Pixel Tablet, 1280 dp) | **7.5** | 8.2 (8.1 / 8.2) | 86% (pass 65 · fail 0 · N/O 11 · N/A 5) | none among verified items |
| Foldable (Pixel 9 Pro Fold, 852 dp inner, cover) | **7.6** | 8.3 (8.2 / 8.3) | 86% (pass 65 · fail 0 · N/O 11 · N/A 5) | none among verified items |

No checklist cap applies to any target. "No failures" means none among what the evidence could show: response timing, live TalkBack, the physical hinge and several other items are unobserved (see Evidence gaps).

## Disclosures

- **Prior score exposure:** none. I did not open `astra*.md`, `neon.md`, `UI-GRADE.md`, other rounds, issues or git history. The session's startup hook printed a truncated list of project memories about build tooling and review process (it names reviewers, not scores). I saw no PodList grade or finding from any earlier review and set that text aside.
- **Images reviewed:** about 320 of the roughly 800 inventoried frames, on 47 contact sheets, plus 12 frames at reading scale (phone 7, tablet 3, fold 2) and the two calibration images. Diagnostic frames (`diagnostics/`) were read for the key-injection question only and did not affect scores.
- **Reliance on trees alone:** target sizes, accessible names and focus state were scanned by script across all 622 emulator XML files (phone 207, tablet 199, fold 216). Position stability was measured from XML bounds for the light flows on all three targets. Dark and 200% emulator control frames were checked on contact sheets and trees, not each at full size.
- **APKsim validity:** all 93 anchors in `comparison.tsv` are within 0.41 dp of their emulator counterparts, so APKsim `visual` frames were used for settled 100% light and dark content on all three targets. System edges, keyboard, focus, input, large text, lifecycle, resizing and fold transitions were judged from emulator frames and XML only.
- **Not done, as instructed:** no builds, devices, capture, delegation, commits or sync. The only file written is this one.

## Frame

- **Task:** find Episodes through Views and the Library, queue them into a Playlist, and listen. Repeated tasks: Add to a Playlist, transport, reorder Entries, search.
- **Target:** Android phone, tablet and book-style foldable, each graded on its own window.
- **Era:** Compose Material 3 1.4.0 (BOM 2026.09.00), target API 37, plain Material 3 (not Expressive). Emulator API 36, APKsim API 37.
- **Posture:** daily utility, used in short sessions, often one-handed, often while audio is already playing.
- **Audience:** podcast listeners who curate queues; some self-host a sync server.
- **Nearest exemplars:** gallery Android references (Niagara, Solid Explorer, Google Calendar on tablet and fold) for craft level; Things for restraint.
- **Character:** quiet, text-first lists, one PodList blue accent on near-neutral surfaces, artwork-led players.
- **Owner decisions respected:** three destinations, View terminology, PodList blue, artwork-led players without visible podcast or Episode names. Their effects are scored; proposals stay inside them.

## Flows

Evidence root for all paths below: `podlist-grading/android-35/`.

- **Tasks run (capture scripts in `input/`, logs per target):** F1 Playlist, transport and mini player; F2 Library → Podcast → Episode → Add; F3 Views → View → Add; F4 Now Playing, Sleep, Entries, Switch Playlist; F5 Search and New View with the keyboard; F6 draft through rotation, fold and background; F7 selection and Ctrl+A; F8 Playlist tabs; F9 process death; F10 validation, Undo/Redo, contrast preference and focus; the no-cover run (sync error, Ctrl+P, Ctrl+F, insert, switch); the toolbar supplement.
- **Widths:** phone 411 dp portrait and 914 dp landscape; tablet 1280 dp landscape, 800 dp portrait and a 388 × 690 dp freeform window; fold 852 dp inner, 883 × 852 dp tabletop, book posture, and the 443 dp cover.
- **Appearances:** light, dark, 200% font scale, contrast preference 1.0.
- **Timed runs:** none. RESP-01, RESP-02 and FOOT-02 are N/O.
- **Automated checks in evidence:** `*/tests.txt` (UiStabilityTest 5, SheetFeedbackTest 1, passing on each emulator), `checks/` (115 local tests, 0 failures, including 63 in AdaptiveLayoutTest).
- **FLOW failures:** none measured.

Measurements I took or confirmed:

| What | Result | Source |
|---|---|---|
| Persistent controls across flow steps | Bottom bar, rail, mini player transport, Back and top-bar actions keep identical bounds at every step of F1–F4 on each target | XML bounds, `{phone,tablet,fold}/light/*.xml`, `*/player/*.xml` |
| Undo/Redo slot | Appears to the left of existing actions; +, Settings, edit and collapse do not move | `phone/feedback/04c-after-snackbar`, `06-normal`, `fallback/phone/9-player` |
| Search and Settings between roots | 48 dp further left on Library than on Views and Playlists on all three targets (phone x 943 → 817 px, tablet 880 → 784 px, fold 868 → 751 px) | `*/light/00-start.xml` vs `30-f2-01-library.xml` |
| Touch targets | No genuine target under 48 dp. Every hit was a row clipped by a pane or mini player edge, or the sheet drag handle (32 × 48 dp, with a separate "Close sheet") | script over all emulator XML |
| Text contrast, light | Primary 16.3:1, secondary #46464F 8.9:1, blue #2B50C8 6.0–6.5:1, Resume label 6.8:1 | pixels, `sim/phone/light/{11-queue,15-expanded,32-episode}.png` |
| Text contrast, dark | Primary 13.2–14.4:1, secondary 9.6–10.9:1, blue #B8C4FF 10.0–10.9:1, Resume label 7.7:1 | pixels, `sim/phone/dark/` same frames |
| Non-text | Remaining-progress track 3.9–4.3:1 light and 5.4–5.8:1 dark; text-field outline 4.3:1 and 5.8:1; seek track the same | pixels, `sim/phone/{light,dark}/{11-queue,31-podcast,15-expanded}.png` |
| Below 3:1 (recorded, not failed) | Unselected Sleep chip outline 1.55:1 light and 1.84:1 dark; mini player Play fill against its bar 1.05:1 light and 1.54:1 dark (the glyph is 14:1 or better) | `sim/phone/{light,dark}/16-sleep.png`, `20-mini.png` |
| Contrast preference | Applied on rendered pixels on all three targets: secondary text #46464F → #1B1B21, blue #2B50C8 → #002781 (12.4:1), restored afterwards | `{phone,tablet,fold}/feedback/06-normal`, `07-contrast-requested`, `08-normal-restored` |
| Focus ring | Visible on tabs, buttons and rail in light, dark and 200%; ring against fill 5.6:1 light, 9.0:1 dark | `*/feedback/09-tab` … `13-large-next`, `focus-measurements.log` |
| Selected-row progress track on fold | The capture log's 1.32:1 is a sampling artefact of one antialiased pixel. The track core is #666672 on #DFE1F9, about 4.4:1 | pixels, `fold/probes/02-f7-02-selected.png` |
| Process death (F9) | PID gone after `am kill` and a new PID on reopen on all three; the "Outdoors" draft and its screen return | `*/lifecycle.log`, `*/lifecycle/03-f9-03-reopen` |
| F6 | Not a kill: `extra.log` shows the PID still present. It demonstrates rotation, fold-close and background only; the "Weekend" draft survives | `*/extra.log`, `*/editing/23`–`25` |
| Tablet resize | Real: task bounds 388 × 690 dp in freeform mode, compact layout with bottom bar | `tablet/probes.log`, `tablet/probes/11-window-request.png` |
| Fold postures | HALF_OPENED committed for book; tabletop verified at 2152 × 2076 after one rotation retry; cover 1080 × 2424 | `fold/probes.log` |
| Setup typing | `htttp://10.0.2` in `diagnostics/fold-block.xml` is an injection artefact. `ServerInputProbe` shows typed and pasted values equal on both probes. Physical typing is N/O | `original-probe.log`, `fold-original-probe.log` |
| Fold cover Search "quietquiet" | Script appended to a restored query; it shows the designed no-results state, not a defect | `fold/probes/15-cover-query` |

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Views root | none | sync snackbar, bottom, "The server couldn’t sync. Showing local data." + Try again | none | top-bar slot, left of Search | "New this week · No matches" + Edit this View; "No Subscriptions yet…" + Add podcasts | none | + in top bar | Getting started card (3 steps, Hide) |
| View page | snackbar above mini player, "Added 1 Entry to “Default”" | none | none | snackbar Undo, then top-bar Undo | not captured | none | per-row Add and Play | none |
| Playlists root, Playlist page | snackbar "Created / Restored Playlist “Outdoors”" | none | none | snackbar, then top-bar Undo/Redo with a named label | "This Playlist has no Entries yet." + Find Episodes; "No History yet…" + Show Entries | none | + in top bar; per-row Play | none |
| New Playlist, New View | navigates to the new item + snackbar | inline under field, red outline and text, Create disabled | none | Discard draft (text button) | none | none | filled Create, trailing, pinned above the keyboard | "Your conditions are kept until you create the View." |
| Library, Podcast page | none | sync snackbar | two-tap Unsubscribe on the subscribed check | top-bar slot | "No Subscriptions yet…" + Add podcasts | none | per-row Add and Play | "Show podcast details" |
| Episode detail | snackbar | none | none | top-bar slot | none | none | filled Resume, full width | none |
| Search | result count under field | none | none | none | "No Episodes match this Search. Try another word or clear Search." + Clear search | none | field; Save as a View link | none |
| Add to a Playlist sheet | closes + snackbar | none | none | snackbar Undo | none | none | tonal Play next and Play last, trailing bottom | "Already in this Playlist. Moving the Entry keeps your progress." |
| Now Playing, Entries, Sleep | state change in place | playback error message with retry (code) | none | header slot, left of collapse | none | none | filled Play; Start timer, trailing bottom | none |
| Settings, Shortcuts sheet | value shown in row | none | none | top-bar slot | none | none | Done, trailing bottom | row subtitles |
| Welcome, server, Add podcasts | navigates | not captured | none | Discard draft | none | none | filled Start on this device; Check and connect | "For example, https://podlist.example" |

Mismatches:

1. **Global actions change slot on Library (all targets).** Search and Settings sit 48 dp further left on the Library root because only that root has an overflow. A habitual tap on Settings lands on the overflow.
2. **Undo wording changes verb for the same object.** Create → "Created Playlist", Ctrl+Z → "Moved Playlist “Outdoors” to Trash", Ctrl+Shift+Z → "Restored Playlist". Each is accurate, but "Undo create" reads as a delete and "Redo" as a restore.
3. **Position counter has three forms.** "1/4" on artwork and mini player, "Entries · 3 next" in the player, "3 Entries after the current one" in the accessible label.
4. **Two section-header styles on the Views root.** "New this week · No matches" is set like a row title; "Latest Episodes" directly below is set as a grey section header.

Not mismatches: sheets and forms keep the main action trailing at the bottom everywhere (FLOW-07); snackbars sit above the mini player on every screen; error colour is used only for the field error.

## Checklist

All 81 core IDs. Channels: S screenshot, R emulator run, T accessibility tree, C frozen source.

### Phone: coverage 84% (pass 63 · fail 0 · N/O 12 · N/A 6)

| Group | Pass | Evidence and coverage |
|---|---|---|
| Flow stability | FLOW-01, 02, 03, 04, 05, 06, 07 | R, T. FLOW-03 rests on C (drafts are held apart from sync revisions) and was not provoked by typing during a sync |
| Keyboard | KEY-01, 04, 06, 08 | R: Tab, Shift+Tab, Enter, Ctrl+F/P/A/Z/Shift+Z; shortcut sheet in Settings › Help. KEY-01 is partial: not every view was traversed |
| Alerts and sheets | DLG-01, 02, 03, 04, 05, 07, 09 | R for sheets, menus and Back; DLG-02 and DLG-03 from C only (the notification rationale alert was not captured). Esc not probed |
| Controls | CTRL-03, 04, 05, 06, 07 | S, R. CTRL-05 pressed state from C |
| Lists | LIST-02, 03, 04, 06 | S, R |
| Data safety | DATA-01, 04, 05, 06 | R: F6, F9, F10. DATA-06 scroll position from C only |
| Drag and drop | DRAG-01, 03 | C plus the Move up / Move down menu (S). No drag in motion was captured |
| Pointer | PTR-04 | R: tooltips on keyboard focus |
| Appearance | APPEAR-03, 04, 09, 10 | pixels, light, dark and contrast preference |
| Typography | TYPE-02, 03, 05, 06, 07, 08 | S at 100% and 200%. TYPE-06 partial: fixture notes are one sentence |
| Writing | COPY-01, 02, 03, 04 | S |
| Accessibility | AX-01, 02, 04 | T, C. Live TalkBack speech N/O |
| Launch | START-01, 02, 03, 04, 05, 06 | R for 01–03 and 06; C for 04–05 |
| Edit, Windows, Toolbars, Panes, Settings | EDIT-02, EDIT-05, WIN-03, TOOL-06, SIDE-03, SET-01 | R. EDIT-05 partial: the Sharesheet itself was not captured |

- **Failures:** none.
- **N/O:** KEY-07, CTRL-08, LIST-05, LIST-07, DRAG-05, DRAG-06, PTR-03, APPEAR-05, APPEAR-11, RESP-01, RESP-02, FOOT-02.
- **N/A:** CTRL-02, LIST-01, COPY-05, AX-05, START-07, SIDE-04 (single pane).

### Tablet: coverage 86% (pass 65 · fail 0 · N/O 11 · N/A 5)

Same verdicts as the phone, with these differences:

- **PTR-03 pass (R):** hover highlights the row and its Play; right-click opens a menu at the pointer (`tablet/behaviour/11-right`). Pointer shape is N/O.
- **SIDE-04 pass (S, R):** the directory keeps its tinted, barred selection through Podcast and Episode detail.
- **FLOW-05:** directory and detail top bars share a top edge (both 32 dp from the window top).
- **WIN-03:** also covers portrait and the 388 dp freeform window.
- **LIST-07 stays N/O:** Tab focus reaches lists, but arrow-key movement was not probed.

### Foldable: coverage 86% (pass 65 · fail 0 · N/O 11 · N/A 5)

Same verdicts as the tablet on the inner display. The cover display matches the phone list (SIDE-04 N/A there, PTR-03 not probed there). WIN-03 also covers book, tabletop and cover, in light, dark and 200%.

### Android signals

| # | Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|---|
| L1 | Navigation | Native | Native | Native | Three-destination bottom bar or rail, top bar with Up on inner screens (S) |
| L2 | Visual language | Native | Native | Native | Consistent Material 3 with a custom blue seed; clear icons (S) |
| L3 | Density, text, system frame | Native | Native | Native | 48 dp targets, 12 sp minimum, edge to edge, bars and keyboard clear, nothing clipped at 200% (R, T) |
| B1 | System navigation | Native, partial | Native, partial | Native, partial | Back closes keyboard, sheet, then screen (R, `fallback/phone/15-1-back`, `15-2-back`); predictive Back enabled in the manifest and handled on the player (C). The gesture animation is N/O |
| B2 | Preferences and access | Native, partial | Native, partial | Native, partial | Names, states and custom actions (T, C); 200% (R); Light, Dark and System default; contrast preference (pixels). Live TalkBack and language N/O |
| B3 | System surfaces and lifecycle | Native, partial | Native, partial | Native, partial | Draft and screen restored after process death (R); system chooser for Share, permission asked at first download with a reason, app shortcuts, media session (C). Sharesheet, prompt and notification not captured |
| L4 | Uses the window | n/a | Native, with a composition weakness | Native | Rail, list-detail, capped sheets and fields (S). Tablet detail column stops 142 dp short of the edge; sheets centre on the window |
| B4 | Input parity | n/a | Native | Native | Focus ring, shortcuts, right-click, hover (R). Pointer zoom and stylus N/O |
| B5 | Windowing and transfer | n/a | Native, partial | Native, partial | Freeform resize keeps the task (R, tablet); no locked orientation (C); OPML drop target (C). Drag between apps N/O |
| B6 | Connected displays | n/a | N/O | N/O | Not run |
| L5 | Fold-aware layout | n/a | n/a | Native, one Adapted case | Pane boundary and player split sit at the fold line; book and tabletop used (R, emulator). Tabletop Library leaves about 2.5 rows in the top half. No physical hinge |
| B7 | Fold continuity | n/a | n/a | Native | Task, draft and playback carry through fold, unfold, book and tabletop (0:30 → 1:49 across postures) (R) |
| B8 | Cover and inner displays | n/a | n/a | Native | Cover uses the phone layout and keeps the open task in light, dark and 200% (R) |

## Scores

Stability sub-score is the same in light and dark on each target unless noted. The APKsim dark frames show an Undo arrow that the light frames lack; that is capture state, not a defect.

### Phone

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.6 | Roboto in three weights, a clear 22/20/16/14/12 scale, typographic quotes, minus and × throughout. Metadata often wraps to a third line | hierarchy |
| Hierarchy | 7.3 | One filled Resume on Episode detail and one filled Play in the player are clear. The mini player's Play fill is 1.05:1 against its bar, and the Views root mixes two header styles | hierarchy |
| Spacing & density | 7.2 | Consistent 16 dp margins and 48 dp targets. Mini player plus bottom bar take about 150 dp, and three-line rows leave four to six Episodes per screen | content-first |
| Color & contrast | 8.0 | Near-neutral surfaces, one accent, every text pair above 5.9:1 in both appearances, a working contrast variant | restraint |
| Iconography | 7.4 | One consistent icon family with outlined and filled navigation pairs. The Podcast page top bar is three unlabelled icons | discoverable-commands |
| Consistency & polish | 7.7 (stability 8.3) | No measured movement within flows; four inventory mismatches; a progress track that reads as a second divider at 0% | stability |
| Clarity | 7.2 | Consistent vocabulary and useful empty states. Players show no title by owner decision, so with unfamiliar artwork "1/4" is the only visible identity | clarity |
| Interaction & feedback | 8.0 (partial: untimed) | Inline validation, snackbar Undo, multi-step Ctrl+Z and Ctrl+Shift+Z, drafts through process death, sync error with retry | forgiveness |
| Platform fit | 8.3 | Looks 8.4, Behaves 8.2: (8.4 + 2 × 8.2) ÷ 3 | conventions |
| **Overall** | **7.6** | Lowest category 7.2, so the ceiling of 9.2 does not bind; no cap applies | |

### Tablet

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.5 | Same system; single-line rows at this width read well, 12 sp metadata is small for the viewing distance | hierarchy |
| Hierarchy | 7.2 | Library shows eight unlabelled icons across two top bars; the 1200 dp mini player bar holds a 260 dp cluster | hierarchy |
| Spacing & density | 6.9 | Detail column capped at 592 dp against the directory leaves 142 dp unused on the right; portrait player leaves the lower half empty | content-first |
| Color & contrast | 8.0 | As phone | restraint |
| Iconography | 7.4 | As phone | discoverable-commands |
| Consistency & polish | 7.6 (stability 8.3) | Same stability; sheets and snackbars centre on the window and straddle the pane boundary | stability |
| Clarity | 7.3 | Persistent directory selection and a root preview pane add context | clarity |
| Interaction & feedback | 8.1 (partial: untimed) | Phone behaviours plus focus rings, hover, right-click menu and a real window resize | forgiveness |
| Platform fit | 8.2 | Looks 8.1, Behaves 8.2: (8.1 + 2 × 8.2) ÷ 3 | conventions |
| **Overall** | **7.5** | Lowest category 6.9, ceiling 8.9, not binding; no cap applies | |

### Foldable

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.4 | Narrower panes wrap most Entry titles to two lines and metadata to two | hierarchy |
| Hierarchy | 7.2 | As tablet for top bars; the player split gives artwork and controls equal halves, which works | hierarchy |
| Spacing & density | 7.0 | Inner panes fill the window with no dead margin. Tabletop Library shows about 2.5 directory rows above the fold | content-first |
| Color & contrast | 8.0 | As phone | restraint |
| Iconography | 7.4 | As phone | discoverable-commands |
| Consistency & polish | 7.7 (stability 8.4) | Cover, inner, book and tabletop keep the same task and control order | stability |
| Clarity | 7.2 | As phone on the cover; as tablet on the inner display | clarity |
| Interaction & feedback | 8.1 (partial: untimed) | As tablet, plus playback and drafts carried through every posture | forgiveness |
| Platform fit | 8.3 | Looks 8.2, Behaves 8.3: (8.2 + 2 × 8.3) ÷ 3 | conventions |
| **Overall** | **7.6** | Lowest category 7.0, ceiling 9.0, not binding; no cap applies | |

Layouts considered separately: phone portrait, phone landscape (rail, side-by-side player), tablet landscape, tablet portrait, tablet freeform compact, fold inner, book, tabletop player, tabletop Library, and cover. The cover and the freeform tablet window grade as the phone does. Tabletop Library and tablet portrait player are the weakest layouts.

## Findings, ranked

No blocker or major defect was found. Items 1–3 are design opportunities with the largest effect; 4–9 are minor defects or polish; 10 is an implementation risk that was not observed.

| # | Target | Screen and evidence | Measured problem | ID or principle | Likely cause | Smallest useful fix | Kind |
|---|---|---|---|---|---|---|---|
| 1 | Tablet | Two-pane screens, `sim/tablet/light/20-mini.png`, `32-episode.png` | Detail column ends at 1138 dp of 1280, leaving 142 dp empty on one side; the mini player bar is about 1200 dp wide with a 260 dp control cluster | L4, content-first | Detail max width of 592 dp anchored to the directory | Centre the column in its pane at 1200 dp and wider, or give the spare width to a supporting pane | Design preference |
| 2 | Tablet, fold | Add and Sleep sheets, `sim/tablet/dark/36-add.png`, `sim/fold/light/36-add.png` | Sheet is centred on the window and covers part of the directory, away from the row that opened it | L4, stability | One window-level sheet host | Anchor the sheet to the pane that opened it | Design preference |
| 3 | Fold | Tabletop Library, `fold/behaviour/07-1-tabletop.png`, `fold/probes/05a-tabletop.png` | Top half shows about 2.5 podcast rows; the "Slow Build" row is cut at the fold | L5, content-first | Full root header kept in a half-height pane | In tabletop, collapse the directory header to one line, or show the detail list on top and transport below | Defect, minor |
| 4 | All | Root top bars, `*/light/00-start` vs `30-f2-01-library` | Search and Settings move 48 dp left on Library | Inventory mismatch 1, stability | Overflow exists only on Library | Give all three roots the same trailing slots: keep the overflow on each, or move Library's extra commands elsewhere | Defect, minor |
| 5 | All | Mini player, `sim/phone/light/20-mini.png` | Play fill #DFE1F9 on bar #E9E7F1 is 1.05:1 (dark 1.54:1), so the main transport control looks like its neighbours | hierarchy | Tonal button on a near-identical container tone | Use the filled primary style used in the expanded player, or a container at 3:1 or more | Defect, minor |
| 6 | All | Now Playing and mini player, `sim/phone/light/15-expanded.png`, `fallback/phone/1-expanded.png` | No visible title; with fallback or unfamiliar artwork, identity is initials plus "1/4". The accessible label is complete | clarity (owner decision) | Decision of 9 Nov 2026 | Keep names off the surface. Show the full label as a tooltip on long-press, hover and focus of the artwork, and spell the counter "1 of 4" | Owner decision, cost recorded |
| 7 | Phone, cover | Views root, `sim/phone/light/00-start.png` | "New this week · No matches" is styled as a row; "Latest Episodes" below it is a grey header | Inventory mismatch 4, hierarchy | Preview block reuses title style | One section-header style for both; put "No matches" in body text with the link | Defect, minor |
| 8 | All | Episode rows and Episode detail at 0% progress, `sim/phone/light/31-podcast.png`, `32-episode.png` | A 1 dp track about 10 dp above the 1 dp divider reads as a double rule | craft | Track drawn for any in-progress Episode | Hide the track below about 2% progress, or inset it with rounded ends | Polish |
| 9 | All | Sleep sheet chips, `sim/phone/{light,dark}/16-sleep.png` | Unselected outline 1.55:1 light, 1.84:1 dark | APPEAR-04 note (label carries identification, so not failed) | Outline-variant colour role | Use the outline role (4.3:1) | Polish |
| 10 | All | `PodListScreens.kt:164`, `PlayerPresentation.kt:162` and `:648`, `ReadModel.kt:64` | Every database change bumps `revision`; the visible route and two player readers re-read `ScreenData`, whose deep `equals` over all rows can run during recomposition | RESP-01, FOOT-02 (unmeasured) | One coarse invalidation signal | Time a scroll during playback on a library of several thousand Episodes before changing anything | Implementation risk, not observed |

Smaller notes: the Podcast page top bar is three unlabelled icons, including a green subscribed check whose two-tap Unsubscribe is discoverable only by trying it (tooltips and accessible names are present); at 200% the top bar always drops its actions to a second row, even beside the short title "Views"; Undo wording (mismatch 2) could read "Undid creating Playlist “Outdoors”".

Source reading that lowers risk: database work runs off the main thread throughout `AppModel.kt`; edits are serialised behind one lock and re-check the session before applying, so a result for a previous session is dropped; route reads are keyed so a superseded read is cancelled; state is cached per data version.

## Next step: highest-impact opportunity per target

**Phone**
- **Root cause:** the Views root spends its first screen on three View names and a preview of the first View, which here says "No matches".
- **Change:** put the live match count and next Episode on each View row, and drop the separate preview block. Tighten Episode metadata to one line so a row is two lines, not three.
- **Principle:** content-first, hierarchy.
- **A better side by side would show:** the start screen answering "which View has something for me" without a tap, and two more Episodes visible per screen, with no change to the three destinations or View terminology.

**Tablet**
- **Root cause:** at 1280 dp the layout is the 840 dp layout with a margin.
- **Change:** at 1200 dp and wider, add a supporting pane for the active Playlist's Entries (the queue), fed by the same Add actions, in place of the dead margin and the sparse mini player bar.
- **Principle:** content-first, L4.
- **A better side by side would show:** browsing and the queue visible together, an Episode added from the detail pane appearing in the queue without a sheet, and no unused band on either side.

**Foldable**
- **Root cause:** tabletop is handled per screen, well for the player and poorly for lists.
- **Change:** treat the fold as one rule: content above (list or artwork), transport and Entries below. For tabletop Library, show the Episode list above and the directory as a compact switcher.
- **Principle:** L5, stability.
- **A better side by side would show:** five or more rows above the fold, every transport control below it, and nothing cut at the fold line.

## Evidence gaps

- **Timing:** no timed runs. RESP-01, RESP-02 and FOOT-02 are N/O; finding 10 is unverified either way.
- **Assistive technology:** live TalkBack speech, Switch Access and Voice Access. Names and states come from trees and source.
- **Hardware:** physical hinge and crease, physical typing, physical performance, connected display, stylus, pointer zoom.
- **Motion:** predictive Back animation, transitions, loading frames (APPEAR-11), reduced motion (APPEAR-05), drag in motion (DRAG-05, DRAG-06).
- **System surfaces:** the Sharesheet, the notification permission prompt, the media notification, downloads and other long operations (CTRL-08).
- **Keyboard:** Page Up/Down, Home/End, arrow keys in lists, Esc (KEY-07, LIST-07).
- **Content:** fictional fixture with one silent MP3, initials in place of real cover art, one-sentence show notes, 15 Episodes. Real artwork, long notes, long titles in other languages and large libraries are untested. Audio quality, publisher behaviour and production sync reliability cannot be established.
- **Other:** release footprint; right-to-left and localisation; APKsim bottom bars hide the bottom edge and its unfolded display has no hinge, so those were read from emulator frames only.
