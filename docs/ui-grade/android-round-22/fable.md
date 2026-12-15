# PodList for Android, round 22: independent grade (Fable)

15 December 2026. Graded against `~/Documents/UI_Guidelines` at `05ce726`, full audit, from the frozen `podlist-grading/android-22/` evidence, the current source in `apps/android/app/src/main` and `docs/design/android.md`. I did not read other reviews, earlier PodList grades, issues or history, and I did not build, capture or run anything.

## Calibration (scored before opening any PodList image)

| Category | Things 02 (project headings) | BBEdit 30 (menus and shortcuts settings) |
|---|---|---|
| Typography | 9.0 | 7.0 |
| Hierarchy | 9.1 | 6.6 |
| Spacing & density | 9.0 | 6.8 |
| Color & contrast | 8.3 | 6.9 |
| Iconography | 8.6 | 6.0 |
| Consistency & polish | 8.8 | 6.8 |
| Clarity | 8.4 | 7.6 |
| Mean | 8.74 | 6.81 |

## Result

| Target | Window judged | Overall | Platform fit | Core checklist (pass / fail / N/A / N/O) | Coverage |
|---|---|---|---|---|---|
| Phone (Pixel 7) | 411 × 914 dp | **8.3** | 8.9 | 49 / 1 / 10 / 21 | 70% |
| Tablet (Pixel Tablet) | 1280 × 800 dp | **8.1** | 8.6 | 53 / 1 / 7 / 20 | 73% |
| Foldable (Pixel 9 Pro Fold) | inner 852 × 883 dp, cover 443 × 994 dp | **8.0** | 8.8 | 53 / 1 / 7 / 20 | 73% |

No blocker or major failure was found on any target, so no category cap applies. The one checklist failure (COPY-04, minor) is shared by all three. What separates the targets is how well each uses its window: the phone is the most finished, the tablet leaves space unused and squeezes the View editor under the keyboard, and the foldable's flat detail pane and tabletop list are the tightest layouts in the set.

## Frame

- **Task:** queue and play podcast Episodes. Find them with Views, hold them in Playlists, manage Subscriptions in the Library.
- **Targets:** Android phone, tablet and book-style foldable, each graded as its own window.
- **Era:** debug APK 0.1.0 (SHA-256 `6a9188fc…291`), compile SDK 37.2, target API 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0 (plain Material 3; no Expressive components seen). Emulator captures on Android 16 (API 36), APKsim on Android 17 (API 37).
- **Posture and audience:** a personal, self-hosted or local podcast client for someone who curates a queue. Touch first; keyboard and pointer on large screens.
- **Nearest exemplar and character:** Things for calm lists and one accent; Material 3 for structure. The app's own character is quiet, text-led lists with one blue accent and an artwork-led player.
- **Owner decisions respected:** three destinations, the term View, PodList blue, and artwork-led players with no visible podcast or Episode name. I score their effects and suggest changes only inside them.

## Evidence used

- **Images opened:** 2 calibration images, then about 355 of the 616 PodList frames, nearly all through contact sheets I assembled at reduced size, plus two at full resolution (`phone/behaviour/03-rotated.png`, `07-rotated.png`).
  - APKsim `visual`: phone light 28, setup 3, dark 20; tablet light 28, setup 3, dark 4; fold light 22 (the nine `diagnostic` Library frames were seen but not scored), setup 3, dark 6.
  - Emulator: phone large 24, behaviour 11, editing 20, probes 16, player 7; tablet behaviour 13, probes 18, editing 20, large 25, lifecycle 4; fold behaviour 17, probes 22, light 30–38 (9), large 24, editing 12.
- **Trees alone:** phone and fold lifecycle frames, tablet player frames, eight fold editing frames, and the emulator light and dark control frames were judged from XML and logs only. All stability, target-size, naming and geometry figures below come from the XML trees; contrast figures come from PNG pixels.
- **Logs read:** each profile's `run-info.txt`, `tests.txt` (5 instrumented tests pass on each), `light.log`, `library.log`, `extra.log`, `lifecycle.log`, `probes.log`, `matrix.log`; `comparison.tsv`, `inventory.tsv`, `measurements.log`.
- **Test reports:** the ten `checks/` reports show 77 tests, none failing. I read the assertions of four `AdaptiveLayoutTest` cases (book split at the fold, tabletop one pane, short tabletop header, inner portrait one pane). They corroborate the emulator frames, but no verdict below rests on a test report alone.

### Evidence rules that changed a reading

- **F6 is not a process kill.** `extra.log` prints a live PID after `am kill` on all three profiles (4882, 4901, 5036), so F6 shows a draft surviving Home and return. Only F9 (`lifecycle.log`: PID 11306 → none → 11520 on phone, 11733 → 11951 on tablet, 12888 → 13140 on fold) shows recovery from process death.
- **Fold light Library flow** uses emulator steps 30–38 only. Those trees report `rotation="1"` and a 2152 × 2076 frame, so they show the inner display in landscape (883 × 852 dp), not the portrait window of the APKsim frames. That explains the 15.59 dp anchor difference in `comparison.tsv`; I verified the other 91 anchors are within 0.41 dp.
- **Fold posture frames:** `matrix.log` records rotation mismatches. `behaviour/07-0-book` was captured in landscape, so it shows tabletop, not book. Book posture for the Library is evidenced only by `probes/01b-half-open`. `behaviour/03-3-flat` and `07-3-flat` are at rotation 2, so their 21.7–23.8 dp offsets from the earlier flat frames are inset changes, not app movement.
- **Light run failure:** `light.log` fails at "missing control ^Library$" while the Entry menu was still open. That is the script tapping behind a popup, not an app fault. I did not compare frames across the reconnect.
- **Tablet resize:** `probes.log` shows the task in freeform with `mBounds=Rect(892, 102 - 1668, 1482)` and `w388dp h690dp`, so the resize happened.

## Flows

| Flow | What was observed | Result |
|---|---|---|
| F1 Playlist and playback | Playlists → Default → Entry menu → Play → pause; expanded player | Works on all three; mini player and tabs hold position |
| F2 Library | Library → podcast → Episode → overflow → back → Add sheet → dismiss → directory | Works; every return step lands at 0.00 dp from its earlier position |
| F3 Views | Views → "Under 30 minutes" → Add sheet → back | Works |
| F4 Player | Mini → Now Playing → Sleep sheet → Entries page → back → mini | Works; paused before the expanded still, as the brief says |
| F5 Search | Search the Library → "quiet" → result → Episode → back | Query and result kept on return |
| F6 Draft and configuration | New Playlist "Weekend" → rotate (phone, tablet) or close to cover (fold) → restore → Home and return | Draft, focus and keyboard kept |
| F7 Selection | Long press → 1 selected → Ctrl+A → 5 selected → Back | Works; `probes.log` confirms "5 selected" |
| F8 Playlist tabs | Entries → History (empty) → Listening Timeline → Entries | Works; clear empty state |
| F9 Process death | Local profile, draft "Outdoors" → Home → kill → reopen | Draft restored on all three |
| Behaviour | Playback through rotation and fold postures; Tab focus; hover; right-click; freeform resize | Playback continued (phone 0:29 → 0:44; fold 0:32 → 1:41 through book, tabletop, closed, flat) |

## Measurements

**Flow stability.** I compared every labelled node between each step and its return state (about 33 pairs per target across light, dark, 200% text, editing, probes, player and lifecycle). Maximum movement was **0.00 dp** on all pairs for all three targets. Examples: `light/31-f2-02-podcast` vs `35-f2-06-back` and `37-f2-08-dismiss`; `player/02` vs `04` and `06`; `editing/23-f6-02-draft` vs `25-f6-04-restored`; `lifecycle/02` vs `03`.

**Targets and names.** Every clickable node in every emulator tree is at least 48 × 48 dp when fully on screen; the smaller boxes the scan found are rows cut by the scroll viewport (clipped nodes, not small targets). Unnamed actions: none. One unnamed clickable strip (411 × 11 dp on phone, 387 × 14 dp on fold) is a row clipped at the viewport edge. At 200% text, Entry actions stack as two 48 × 48 dp targets (`measurements.log`, "first loaded controls").

**Contrast on rendered pixels** (emulator PNGs; the APKsim frames use the same tokens):

| Element | Light | Dark | Target |
|---|---|---|---|
| Metadata and secondary text on surface | 8.86 | 10.89 | 4.5 |
| Blue links, selected tab, text buttons | 6.46 | 10.93 | 4.5 |
| Blue label on the selection action bar | 5.28 (lowest text value found) | n/m | 4.5 |
| Metadata on a selected row | 7.24 | n/m | 4.5 |
| Player action labels | 6.18 | 10.10 | 4.5 |
| Unselected navigation label | 8.06 | 9.63 | 4.5 |
| White initials on the blue tile | 6.81 | 6.81 | 4.5 |
| Green Subscribed button against the surface | 6.23 | 11.06 | 3.0 |
| Progress and seek track | 4.07–4.25 (mini player 3.66) | 5.39–5.83 | 3.0 |
| Disabled "Move up" | 2.32 | 3.02 | exempt |

`measurements.log` reports 4.39 for metadata on a selected row; it sampled an anti-aliased edge pixel `(102,102,114)`. The glyph core is `(70,70,79)` on `(223,225,249)`, which is 7.24.

**Type.** The theme's smallest style is 12 sp (`MainActivity.kt:194–205`); labels are 14 sp. No text below 12 sp was found.

**Pane geometry (from trees).**

| Target and state | Rail | List pane | Gap | Detail pane | Unused at the trailing edge |
|---|---|---|---|---|---|
| Tablet landscape | 80 dp | 412 dp | 110 dp | 592 dp (maximum) | 86 dp |
| Fold flat, portrait | 80 dp | 360 dp | 24 dp | 387 dp | 1 dp |
| Fold book (`probes/01b-half-open`) | 80 dp | ends at the fold | — | starts at the fold, about 400 dp | — |
| Fold tabletop (883 × 852 dp) | bottom bar | top half, y 100–426 | — | lower half; list viewport y 494–644 (**150 dp**) | — |

## Cross-screen inventory and mismatches

| Element | Where | Consistent? |
|---|---|---|
| Top-level navigation | Bottom bar on compact and tabletop; rail from 600 dp | Yes, three destinations everywhere |
| Top app bar | Title, then 2–4 icon actions; Back on inner screens | Yes. On the Connect form at wide sizes the bar is inset with the 528 dp column (Back at x = 364 dp of 1280) |
| Mini player | Artwork, back 15, Play, forward 30, Playlist; 48 dp controls | Yes, identical in every window; hidden during selection and editing |
| Episode row | Title, metadata, progress, Add, Play | Yes. Artwork appears in Views and Search rows but not on the podcast page, which is reasonable there |
| Entry row | Handle, title, metadata, Play, overflow | Yes |
| Sheets | Bounded width, centred, drag handle, trailing action | Yes |
| Empty states | Sentence plus one tonal button | Yes |
| Drafts | Outlined field, "Discard draft", filled primary | Yes; the View editor pins its footer, the Playlist form does not need to |

Mismatches found:

1. **Capitalisation of "Device".** Welcome says "all on this device" and "Start on this device", then "your other Devices"; the server screen says "on this Device" (`sim/phone/setup/01`, `02`; `tablet/setup/02-server.xml`).
2. **"Queue" appears once.** The tablet and fold placeholder reads "Choose a Playlist to see its queue and history" while the tabs say Entries and History.
3. **"Playback Settings"** is a heading inside Settings; the design note calls the section "Playback".
4. **Tabletop pane edges.** The directory's text starts at 16 dp and the stacked detail column at 162 dp (`fold/probes/05a-tabletop.xml`).
5. **Design note versus build.** The note caps artwork at min(320 dp, 45% of height, width); the tablet's side-by-side player draws it at 400 × 400 dp (`tablet/light/13-f1-04-expanded.xml`). It looks right; the note is stale or the cap differs for two columns.

## Core checklist

Verdicts are phone / tablet / fold. P = pass, F = fail, N/A, N/O = not observed.

| ID | Phone | Tablet | Fold | Evidence or reason |
|---|---|---|---|---|
| FLOW-01 | P | P | P | 0.00 dp on all return pairs, three appearances |
| FLOW-02 | P | P | P | Focus stays in the Name field through rotation, fold and return; search query kept |
| FLOW-03 | N/O | N/O | N/O | No late completion arrived during typing |
| FLOW-04 | P | P | P | "Discard draft" and Create stay above the keyboard; Undo snackbar itself not seen |
| FLOW-05 | N/A | P | P | List and detail bars share y = 32 dp (tablet), 64 dp (fold) |
| FLOW-06 | P | P | P | History, empty Library and empty detail states |
| FLOW-07 | P | P | P | Primary action trailing under forms and in sheets; Play Now full width |
| KEY-01 | N/O | N/O | N/O | Two Tab stops and Ctrl+A seen; a full keyboard-only pass was not run |
| KEY-04 | P | P | P | Visible focus ring (`behaviour/09-tab`, `10-second-tab`); new input screens focus their field. Shift-Tab not seen |
| KEY-06 | P | P | P | Ctrl+A, Ctrl+Z, Ctrl+Shift+Z only (code) |
| KEY-07 | N/O | N/O | N/O | Paging keys not exercised |
| KEY-08 | P | P | P | Listed through `onProvideKeyboardShortcuts` (`MainActivity.kt:94`); the list has three entries |
| DLG-01 | P | P | P | No alert in any routine flow |
| DLG-02, 03, 04, 05 | N/O | N/O | N/O | No alert or destructive confirmation captured |
| DLG-07 | P | P | P | Sheets show a handle and one action set |
| DLG-09 | P | P | P | Menus open from their control; the context menu opens at the pointer |
| CTRL-02 | N/A | N/A | N/A | No checkbox hierarchy |
| CTRL-03 | P | P | P | Floating labels persist (Name, Server address, Duration, Search) |
| CTRL-04 | P | P | P | Fields are bounded on wide windows; "Check and connect" disabled until valid. The Sleep field is wide for two digits |
| CTRL-05 | P | P | P | Material states; hover state seen on tablet and fold |
| CTRL-06 | P | P | P | Primary actions are outside menus. The Episode overflow repeats Download |
| CTRL-07 | P | P | P | Scope is in the label: "Search the Library", "Search Episodes" |
| CTRL-08 | N/O | N/O | N/O | No download or refresh in progress |
| LIST-01, 03, 05 | N/A | N/A | N/A | No columns, no user sort control, no disclosure rows |
| LIST-02 | P | P | P | Lists carry a count or heading |
| LIST-04 | P | P | P | Titles wrap, never truncate |
| LIST-06 | P | P | P | Directory selection keeps a tint and leading bar; option lists use radios |
| LIST-07 | P | P | P | Tap opens; right-click and hover on large screens. Arrow-key movement not seen |
| DATA-01 | P | P | P | F6 and F9 |
| DATA-04 | P | P | P | Multi-step history with Ctrl+Z and redo in code (`HistoryActions.kt:148`); the Undo slot shows in APKsim dark bars. A reversal was not seen at runtime |
| DATA-05 | N/O | N/O | N/O | |
| DATA-06 | P | P | P | Destination, pane and draft return after process death; scroll position not tested |
| DRAG-01 | P | P | P | Drag handle plus Move up and Move down |
| DRAG-03, 05, 06 | N/O | N/O | N/O | No drag captured; autoscroll exists in code (`EntryDragging.kt:93`) |
| PTR-03 | N/O | P | P | Hover highlight and right-click menu (`behaviour/11-hover`, `11-right`) |
| PTR-04 | P | P | P | Tooltip "Back" on keyboard focus (phone); every icon button has a specific name |
| APPEAR-03 | P | P | P | Light and dark both coherent; contrast preference not tested |
| APPEAR-04 | P | P | P | Table above; lowest text 5.28, lowest needed non-text 3.66 |
| APPEAR-05 | N/O | N/O | N/O | No reduced-motion run |
| APPEAR-09 | P | P | P | One icon family; see Iconography for look-alikes |
| APPEAR-10 | P | P | P | |
| APPEAR-11 | N/O | N/O | N/O | No transition frames |
| TYPE-02, 03, 06, 07, 08 | P | P | P | Roboto Regular to SemiBold; 12 sp floor; “ ”, ’, −, – and × used correctly |
| TYPE-05 | P | P | P | 200% keeps hierarchy and content. Tabs scroll, so the third tab is cut at the edge by design |
| COPY-01 | P | P | P | Specific verbs: Play Next, Play Last, Mark Played, Create Playlist |
| COPY-02 | N/O | N/O | N/O | No error shown |
| COPY-03 | P | P | P | Each empty state names the next step |
| COPY-04 | **F (minor)** | **F (minor)** | **F (minor)** | "Device" and "device" on adjacent onboarding screens |
| COPY-05 | N/A | N/A | N/A | |
| AX-01 | P | P | P | Trees: every action named, states described ("Sleep, Off", "Subscribed to Deep Field. Activate to show Unsubscribe."). Live TalkBack N/O |
| AX-02 | P | P | P | Current Entry has a label and a bar; Played and Starred are words |
| AX-04 | P | P | P | Menu route for reorder; buttons for swipe actions |
| AX-05 | P | P | P | Transport controls always present |
| START-01, 02, 03, 04, 06 | P | P | P | Local start is immediate; "Getting started" can be hidden; permission asked at first download (code). Whether the hidden card can be found again was not tested |
| START-05 | N/O | N/O | N/O | Explainer text not captured |
| START-07 | N/A | N/A | N/A | No account |
| EDIT-02 | P | P | P | Ctrl+A acts on the list; fields keep their own shortcuts |
| EDIT-05 | N/O | N/O | N/O | |
| WIN-03 | P | P | P | Rotation, freeform 388 × 690 dp, four fold states |
| TOOL-06 | N/A | N/A | N/A | Nothing user-hideable |
| SIDE-03 | N/A | P | P | The list pane returns with Back in one-pane windows |
| SIDE-04 | N/A | P | P | |
| SET-01 | P | P | P | |
| RESP-01, RESP-02, FOOT-02 | N/O | N/O | N/O | No timed run; emulator rendering is not a performance measure |

Totals: phone 49 pass, 1 fail, 10 N/A, 21 N/O (coverage 50 of 71, 70%). Tablet and fold 53 pass, 1 fail, 7 N/A, 20 N/O (54 of 74, 73%). The tablet and fold differ from the phone only at FLOW-05, PTR-03, SIDE-03 and SIDE-04.

## Android signals

| # | Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|---|
| L1 | Navigation | Native | Native | Native | Bottom bar or rail with three destinations; Up only on inner screens |
| L2 | Visual language | Native | Native | Native | Consistent Material 3 with one seed colour |
| L3 | Density, text, system frame | Native | Native | Native | 48 dp targets, 12 sp floor, nothing clipped at 200%, controls clear of the gesture bar and keyboard |
| B1 | System navigation | Native | Native | Native | Back followed history in every flow. Predictive Back is wired only for the player (`PlayerPresentation.kt:178`); the gesture preview is N/O |
| B2 | Preferences and access | Native | Native | Native | Names and roles in trees, text scaling, light and dark. Language N/O |
| B3 | System surfaces and lifecycle | Native | Native | Native | Draft restored after process death; Share Episode; permission in context (code). Notifications N/O |
| L4 | Uses the window | — | Native | Native | Rail, list-detail, 592 dp detail, bounded sheets and fields |
| B4 | Input parity | — | Adapted | Adapted | Focus ring, hover, right-click, Ctrl+A. Only three shortcuts exist; there is no Space for play or pause and no search shortcut (code) |
| B5 | Windowing and transfer | — | Native | N/O | Tablet: freeform resize kept the Playlist; rotation kept the selection. Not run on the fold |
| B6 | Connected displays | — | N/O | N/O | |
| L5 | Fold-aware layout | — | — | Native | Book splits list and detail at the fold; tabletop player keeps artwork above (y 128–410) and controls below (from y 467) a fold at 426 dp |
| B7 | Fold continuity | — | — | Native | Playback, podcast page, Playlist and draft carried through book, tabletop, closed and flat |
| B8 | Cover and inner displays | — | — | Native | Cover gets the one-pane phone layout; inner gets rail and two panes |

Physical hinge behaviour is N/O. The emulator profile is `fold36`, Pixel 9 Pro Fold.

## Grades

Stability sub-score is 9.6 for light, dark and 200% text on every target (0.00 dp movement), so it does not limit Consistency & polish. Overall may not exceed the lowest category plus 2.0.

### Phone: Overall 8.3

| Category | Score | Evidence and principle |
|---|---|---|
| Typography | 8.4 | A small, disciplined scale; titles wrap instead of truncating; 200% text reflows actions under titles without clipping. Entry titles often run to two lines beside two trailing controls |
| Hierarchy | 8.2 | One filled action per screen (Play, Play Now, Create); the Current Entry is marked three ways. The podcast header is plain and the green Subscribed button out-shouts the title |
| Spacing & density | 8.1 | Steady 16 dp margins and 72–90 dp rows. Mini player plus bar take 152 dp, so at 200% a Playlist shows about one and a half Entries |
| Color & contrast | 8.7 | Every measured pair passes with room; dark is a true counterpart |
| Iconography | 7.7 | One family, even weight. Three list-shaped glyphs (Playlists destination, mini-player Playlist, row Add) sit close in meaning and shape; a green check stands for a state that arms Unsubscribe |
| Consistency & polish | 8.6 | Identical parts across screens; 0.00 dp drift. Small slips: the app-bar title appears while the page headline is still partly visible (`probes/05-scrolled`); the Episode overflow repeats Download |
| Clarity | 7.9 | Plain copy and useful empty states. Costs: no visible name for what is playing (owner decision), "Clear on Played", "Stream" and "Listening Timeline" need learning, mixed "Device" capitalisation |
| Platform fit | 8.9 | Looks 9.0 (L1–L3 Native), Behaves 8.8 (B1–B3 Native, predictive Back preview unseen): (9.0 + 2 × 8.8) / 3 |
| Interaction & feedback | 8.3 | Drafts survive rotation and process death; selection mode is complete; menus disable what cannot apply. Undo, errors and response time were not observed |
| **Overall** | **8.3** | Lowest category 7.7, so the ceiling is 9.7; no cap. Held below the Things anchor by icon ambiguity and the clarity cost of the nameless player |

### Tablet: Overall 8.1

| Category | Score | Evidence and principle |
|---|---|---|
| Typography | 8.3 | Same scale; show notes sit in a bounded 560 dp column; 200% holds, with the rail widening to 110 dp |
| Hierarchy | 8.0 | Selection in the directory is always visible. The empty detail pane is a single grey sentence in a 788 dp area, and Settings opens as the detail of whichever destination is showing, with that destination's list still beside it |
| Spacing & density | 7.6 | 196 dp of width is unused beside the detail pane (110 dp gap, 86 dp margin) and the mini player's controls float in a 1200 dp bar. With the keyboard up in landscape, the View editor's form has a 256 dp viewport: the name, one condition and 22 dp of the next (`tablet/editing/06-new-view.xml`) |
| Color & contrast | 8.7 | As phone |
| Iconography | 7.7 | As phone; there is room here for a labelled Subscribed control |
| Consistency & polish | 8.4 | Parts match the phone exactly. The Connect form's app bar sits mid-window; the stats chart labels its axis 1, 0, 0 (`tablet/editing/03-listening.xml`) |
| Clarity | 7.8 | As phone, plus the "queue" placeholder and the Settings placement |
| Platform fit | 8.6 | Looks 8.8 (L1–L4 Native), Behaves 8.5 (B1–B3, B5 Native; B4 Adapted; B6 N/O): (8.8 + 2 × 8.5) / 3 |
| Interaction & feedback | 8.2 | Hover, right-click menu and focus ring all work; resize keeps the task. Keyboard reach is thin for a device that docks |
| **Overall** | **8.1** | Lowest category 7.6, ceiling 9.6; no cap. A correct adaptive layout that does not yet earn its extra space |

### Foldable: Overall 8.0

| Category | Score | Evidence and principle |
|---|---|---|
| Typography | 8.0 | Flat inner portrait gives titles a 251 dp column, so three of five Episode titles and the progress line wrap (`fold/probes/01-f7-01-podcast.xml`). At 200% an Entry takes about half the pane |
| Hierarchy | 8.0 | As tablet; cover display matches the phone |
| Spacing & density | 7.2 | Flat: the list pane keeps 360 dp for text no wider than 206 dp while the detail pane is short by 9 dp. Tabletop: the Episode list viewport is 150 dp, about 1.7 rows, under an app bar and above a mini player and bar (`fold/probes/05a-tabletop`, `05b-tabletop-scrolled`); the two stacked panes start at different left edges |
| Color & contrast | 8.7 | As phone |
| Iconography | 7.7 | As phone |
| Consistency & polish | 8.2 | Cover and inner layouts are the same system. Tabletop swaps the search field for an icon, which is a sensible variant but one more to learn |
| Clarity | 7.8 | As tablet |
| Platform fit | 8.8 | Looks 8.7 (L1–L5 Native), Behaves 8.8 (B1–B3, B7, B8 Native; B4 Adapted; B5, B6 N/O): (8.7 + 2 × 8.8) / 3 |
| Interaction & feedback | 8.2 | Playback and drafts carry through every posture and onto the cover |
| **Overall** | **8.0** | Lowest category 7.2, ceiling 9.2; no cap. Fold behaviour is the strongest part of the app; the flat and tabletop layouts are the weakest |

**Each fold layout considered separately.** Cover (443 dp wide): equal to the phone, about 8.3. Inner flat portrait: 7.8, limited by the 387 dp detail pane. Book: 8.3, the best inner layout, because the fold gives the detail pane more width and the titles stop wrapping (`probes/01b-half-open`). Tabletop player: 8.5, a real use of the posture. Tabletop Library: 7.2, limited by the 150 dp list.

## Findings, ranked

All are minor or lower. "Defect" means measured and wrong; "preference" means a judgement; "risk" means seen in code, not in behaviour.

| # | Target | Kind | Screen and evidence | Measured problem | Check or principle | Likely cause | Smallest useful fix |
|---|---|---|---|---|---|---|---|
| 1 | Fold | Defect, minor | Tabletop podcast page: `fold/probes/05a-tabletop.png`, `05b-tabletop-scrolled.png`, `behaviour/07-1-tabletop.png` | List viewport is 150 dp of a 426 dp lower half; 1.7 rows before scroll, 2 after | Spacing & density; content before chrome | App bar (48 dp), mini player (about 68 dp) and bottom bar (80 dp) all stack in the lower half | In tabletop, dock the mini player at the bottom of the upper half, or use an icon-only 56 dp bar. Either returns about 70 dp, a third row |
| 2 | Fold | Defect, minor | Inner flat portrait: `fold/probes/01-f7-01-podcast.xml`, `fold/behaviour/06-podcast.png` | Title column 251 dp; "The quiet edge of the solar system" needs 260 dp. List pane has at least 80 dp spare | Spacing & density | Fixed 360 dp list pane | Prefer about 320 dp for the list pane below 900 dp of window width |
| 3 | Tablet | Defect, minor | View editor with keyboard: `tablet/editing/06-new-view.png` and `.xml` | Form viewport 256 dp; second condition cut to 22 dp by the pinned footer | Spacing & density; FLOW-04 still passes | Two-line pinned footer above a landscape keyboard | Put the match count on the same line as the buttons when height is short |
| 4 | All | Defect, minor | Onboarding: `sim/phone/setup/01-welcome.png`, `02-server.png`; `tablet/setup/02-server.xml` | "device" and "Device" for the same thing | COPY-04 | Strings written at different times | Pick one; also replace "queue" with "Entries" in the Playlist placeholder |
| 5 | Tablet (shared code) | Defect, minor | Listening stats chart: `tablet/editing/03-listening.xml` | Axis labels read 1, 0, 0 when the maximum is one minute | Clarity | Half-way tick rounded to an integer | Use whole-number ticks only, or drop the middle tick when the maximum is below 2 |
| 6 | All | Owner decision, cost recorded | Mini player and Now Playing: `sim/phone/light/20-mini.png`, `15-expanded.png` | With no artwork, what is playing is two initials. The accessible name is complete | Clarity | Decision of 9 Nov 2026 | Inside the decision: show podcast and Episode in the existing tooltip on long press and hover of the artwork |
| 7 | All | Preference | Podcast app bar and rows: `sim/phone/light/31-podcast.png` | Three similar list glyphs; a green check that leads to Unsubscribe | Iconography | Icon-only bar at every width | From 600 dp, give Subscribed a text label; keep the icon on compact |
| 8 | Tablet | Preference | Empty detail and gap: `sim/tablet/light/30-library.png`, `tablet/light/31-f2-02-podcast.xml` | 196 dp unused beside a 592 dp detail; placeholder is one sentence | Hierarchy; L4 still Native | Maximum width with no supporting content | See the tablet opportunity below |
| 9 | Tablet, fold | Preference | Connect to a server: `sim/tablet/setup/02-server.png` | Back sits at x = 364 dp, with the centred column | Consistency | App bar placed inside the bounded column | Let the bar span the window; keep the form bounded |
| 10 | All | Defect, polish | Scrolled podcast page: `phone/probes/05-scrolled.png`, `tablet/probes/05-scrolled.png` | Bar title shows while the headline is still partly visible | Consistency & polish | Title shown at first scroll pixel, as the design note says | Show it once the headline's baseline passes under the bar |
| 11 | All | Preference | Episode overflow: `sim/phone/light/33-menu.png` | Two-item menu, one of which repeats a visible button | CTRL-06 note | | Remove Download from the menu or add real extras |
| 12 | All | Risk | Source | No `collectAsStateWithLifecycle` anywhere; `collectAsState()` is called 55 times in 15 files, so flows keep collecting when the app is stopped | Responsiveness, battery | | Switch the collectors |
| 13 | Tablet, fold | Risk | `AdaptiveFrame.kt:125` | Pane Back uses `BackHandler`, so there is no predictive preview between detail and list | B1 | | Use the scaffold's predictive back handler |
| 14 | Tablet, fold | Preference | Source and `MainActivity.kt:94` | Three shortcuts in total; none for play or pause or search | B4 | | Add Space and Ctrl+F and list them in the system panel |

## Highest-impact opportunity for each target

- **Phone:** make the player identify itself without breaking the artwork-led rule. A side-by-side of today's Now Playing and one where a long press on the artwork (and the mini-player tile) raises the podcast and Episode names would show the same clean screen with the question "what is this?" answerable in one touch.
- **Tablet:** give the second pane a job before anything is selected. Compare today's Views screen, a list beside one grey sentence, with one where the detail pane opens on the first View's Episodes (or the Active Playlist) and the 196 dp of spare width narrows the gap. The comparison would show the same structure reading as a workspace, not a waiting room.
- **Foldable:** rebalance the flat and tabletop splits. Put today's flat podcast page (three wrapped titles) beside one with a 320 dp list pane, and today's tabletop Library (1.7 rows) beside one with the mini player moved above the fold. Both pairs would show more content at the same type size with no new components.

## Not observed

Physical hinge feel; live TalkBack; physical-device performance, scrolling smoothness and response times (RESP-01, RESP-02, FOOT-02); timed typing; release footprint; reduced motion and high-contrast preferences; any error, alert or destructive confirmation; Undo and snackbars at runtime; a drag in progress; download and refresh progress; the Sharesheet and notifications; the predictive Back gesture; language change; connected displays; freeform windows on the fold; arrow-key, paging-key and Shift-Tab movement; whether a hidden "Getting started" card can be reopened.
