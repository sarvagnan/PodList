# PodList on Android Fold · Astra · live display changes

**Strong · 8.5/10 combined, 8.6 folding and 8.4 unfolding.** All five reading trips kept their landmarks, including both positions near the end. Playback advanced and the draft retained focus and keyboard intent. The most conspicuous interruption within a visible task was the late rise of the editor actions when the inner keyboard returned.

## Frame and calibration

- **Task** — Continue reading, editing or playing across a live change of display, including an immediate return without touching the app. This grade covers that task alone.
- **Target** — Android book-style foldable. Inner → cover is folding. Cover → inner is unfolding.
- **Era** — Current debug build, Android 16 API 36 Pixel 9 Pro Fold emulator on Boat, SwiftShader, English, light, default text, 390 dpi. Material 3 with adaptive panes in source. Resolved library and build SDK versions unavailable. APK identity supplied in `apk.sha256` is `b262f9d77ca51ab572b19d3d356197c362dc0850f1d049b117d633012789120b`. I did not rebuild it.
- **Posture** — Full-screen personal tool with background playback.
- **Audience** — Returning listener, often resuming a partly finished task.
- **Reference** — Things for a calm list, BBEdit for compact, related columns. I used `UI_Guidelines` at `05ce726`, including the critique procedure, core checklist, rubric and Android platform rules.
- **Character** — Preserve the owner's Views / Playlists / Library order, “View” vocabulary, blue brand and artwork-led players.

Fresh review. Before examining PodList I read the assignment, saw filenames in the report directory, and calibrated on the two reference images. I had no prior PodList scores or findings and read no other PodList report. Evidence paths below start at `podlist-grading/android-35-handoff-space/evidence/`. I reviewed supplied runs, without driving the emulator.

| Single frame | Type | Hierarchy | Spacing | Color | Icons | Polish | Clarity | What sets the bar |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Things 02 · Project headings | 9.1 | 8.9 | 8.9 | 6.9 | 8.5 | 8.5 | 8.4 | A shared leading edge and 28 pt row pitch let section gaps do the grouping. The trial label is faint and the lower toolbar cuts through a row. |
| BBEdit 30 · Menus & Shortcuts | 7.1 | 7.0 | 7.2 | 6.4 | 5.9 | 6.8 | 7.0 | Aligned shortcut values and linked selections reward density. Large mixed illustrations, faint “click to set” and truncated categories weaken the task. |

These are visual judgments only. I used the images and consulted the reference grading notes for measurements. The nearest transferable techniques are keeping the reading edge steady and preserving a visible relationship between panes. A same-release Google-app comparison was unavailable.

## What moved

I compared each trip's numbered native PNG/XML/JSON endpoints with `events.json`, `system.log`, `screenrecord.log`, both decoded recordings and the timestamped sheets. `scripts/verify.py`, `tasks.py`, `rotate.py` and `handoff.py` distinguish setup, display requests and diagnostic Back presses. State 2 is the 2076 × 2152 inner display (852 × 883 dp). State 0 is the 1080 × 2424 cover (443 × 994 dp). This tests expanded and compact windows. I verified all 316 entries in `SHA256SUMS` and checked `index.csv`, `suite.log` and `verification.log` against the trips. The ten round trips supply ten changes each way, 932 Android frames and 2,856 emulator frames. All 30 trip endpoints and six diagnostic endpoints report PID 13161 and the same MainActivity window f7a1f9d. The scripts issue system lock dismissal, with a wake retry when needed, and no app launch or touch during a trip. The 2 dp tolerance is 4.875 native px. I treated an intentional resize and its changing system insets as expected, and checked separately for a second app-driven move.

### Nonzero search positions

Each trip below uses 15 Episodes and a focused empty Search the Library field with the keyboard dismissed. Each measurement is the title's XML top minus the scrollable list's XML top, in native px. The inner viewport spans y 615–1898 and the cover spans 631–1994. Measuring from screen zero would misclassify a 16 px inset change as a reading jump.

| `runs/` trip | Order | Landmark | Before | Across | Returned | Additional check |
|---|---|---|---:|---:|---:|---|
| `edge` | inner → cover → inner | Repairing a chair, twice | 44 | 44 | 44 | Lighthouses and public goods +1166 throughout |
| `end` | inner → cover → inner | Repairing a chair, twice | 77 | 77 | 77 | Lighthouses +1199 throughout |
| `workshop-1` | inner → cover → inner | The workshop as a notebook | 147 | 147 | 147 | Voyager +738, Repairing +975 |
| `middle` | inner → cover → inner | What the Voyager records were for | 311 | 311 | 311 | Inflation +84, Tools +1109 |
| `cover-scroll` | cover → inner → cover | Voyager | 311 | 311 | 311 | Same position, reversed start, including Inflation +84 |

**Folding** preserves both near-end positions as distinct. The last row ends at y 1940 and 1973 on the cover, leaving 54 and 21 px before the player, respectively. The extra 80 px of viewport height exposes more content without pulling earlier rows down. **Unfolding** restores the original visible slice. In `end/1-inner.png` and `3-inner.png` the last line of metadata is cut by the viewport at the player, while its title remains readable. It was already clipped before folding. In the Voyager pair, the cover exposes the start of The economics of queues while the inner shows only its row edge. These are scroll boundaries. No selected or focused field disappears behind the player.

The distinction is backed by `frozen/main/kotlin/app/podlist/BrowsingState.kt` (EpisodeResults, lines 29–85) and `PodListScreens.kt` (585–586). The last row can acquire up to 64 dp of trailing space, and a larger clamp can retain a return anchor until the user scrolls or keys change. These trips exercise the small extra space. They do not establish behavior after changing results, scrolling during a handoff or exceeding the limit.

### Frame evidence and limits

The clocks differ. Times in the next table are seconds within each movie, rounded to hundredths. D is the 896 × 896 stretched emulator buffer (`display.webm`). R is Android's 1080 × 1080 compositor capture (`raw.mp4`). I scanned decoded frames for visual changes and checked transitions against `sheets/runs-<trip>-{display,raw}.jpg`. The first visible live frame is distinct from a settled endpoint. These are sampled intervals, with gaps and repeated frames, unsuitable for response-time claims.

| Trip | Closing, D and R | Opening, D and R |
|---|---|---|
| edge | D black 3.55, lock, search 11.45. R 10.70 shows search against wallpaper. | D icon 21.57 → panes 23.73 → inset adjustment 24.55. R 22.82 → 22.83 goes directly from the narrow image to two panes. |
| end | D nearly white 10.68 → search 11.89. R 10.07–11.48 also shows a very pale transition, with faint content visible at its start. | D icon 20.36 → panes 22.11. R 20.85 contains only a cropped left pane, both by 22.09. |
| workshop-1 | D faded search 9.83 → clear 10.15. R 9.44 → 9.63 shows the same reveal. | D icon 19.15 → panes 21.11. R left crop 19.87 → both 20.67. |
| middle | D lock fade 10.25 → clear 10.67. R dim 9.65 → clear 10.17. | D icon 19.81 → panes 21.82. R crop 20.96 → both 21.67. |
| cover-scroll | D gray 21.72 → pale cover 21.89 → search 23.15. R ends black at 21.20, before the clear cover. | D icon 3.53 → panes 5.01. R 4.20 shows just the left slice. Native `2-inner` confirms the whole layout. |

Black, wallpaper, clock, unlock fades and the icon screen interrupt the visible experience. The pale stretches in `end` and `cover-scroll` are real in the recordings. Their exact cause is unresolved. The change of surface, keyguard sequence, divergence between streams and lack of a fresh app start preclude attributing them to a blank Compose screen. Nor can I certify continuity behind the lock. For example, `edge/events.json` has the close request at 2.653, NotificationShade and dismissal at 6.575, wake/retry at 9.588 and MainActivity back at 12.914. The Android capture also sometimes retains the original canvas when dimensions change. A slice of Views in that stream alone is insufficient evidence of missing detail.

There is a small, visible whole-layout adjustment on opening. In `edge` D 23.731 → 24.553, registering the heading/field and the results separately on a 448-square reduction yields the same upward movement of about three samples (roughly 6–7 dp). The player moves about four. `middle` D 21.816 → 23.016 and `cover-scroll` D 5.009 → 5.863 show the same relationship. These exceed 2 dp in screen coordinates. They appear to track the change in system-bar space, including the rail and status region, while the rows hold relative to the field. WindowManager also reports Taskbar inset updates around the switches. I count this as visible settling during resize. There is no evidence here of a second scroll caused by data arriving.

### Player and Library

**Playback** — `runs/player/{1-inner,2-cover,3-inner}.xml` identifies Market Hours · The long life of a shipping container, Entry 2 of 4. Playlists remains selected. Pause, 1.0× and two next entries persist. XML clocks advance 15:40 → 15:59 → 16:16, with the corresponding PNGs at 15:41 → 16:00 → 16:17. The script samples XML before PNG. On closing, artwork moves above controls and the lock screen shows media controls. D 12.55 and R 11.60 are pale, revealing the cover player by D 13.73 and R 12.73. On opening, the full side-by-side player is back at D 26.63 and R 24.41. An important clue about the recording is that **both** D 4.552 and 24.798 show 11:57 on the icon screen, while the live player shows 12:02. Treat that image as stale. The fixture is silent. This establishes advancing playback state and control visibility, leaving uninterrupted audio unverified.

**Library** — `runs/library/1-inner` and `3-inner` show the selected Deep Field stripe, five Episodes, the same first and last rows and the paused mini-player. Closing preserves the detail and unfocused Search Episodes field, with the Library tab selected (`2-cover`). D 10.75–11.88 and R 10.12–11.38 show the reveal. On opening, **both** feeds briefly show a narrow slice of the expanded layout, with black margins and a cut-off player (D 20.77–21.59, R 20.26–21.06), then both panes (D 21.79, R 21.40). This is the clearest transient visibility concern. The old narrow frame cuts through the wide player and excludes the right pane. I cannot separate the emulator display switch from actual presentation at that instant. The native window has the correct detail, and the raw recording has a gap of over four seconds elsewhere. I would verify this interval directly before blaming pane navigation.

### Draft, keyboard intent and Back

`runs/typing` shows **Travel** in the focused Name field at all three endpoints. The title, count (“15 Episodes match”), Discard draft and Create View remain visible. The Name box is [1093,331]–[2037,490] on both inner captures and [39,347]–[1041,506] on the cover. Each button is 117 px high (48 dp), at y 1235–1352 and 1468–1585 respectively. The bottom of the list cuts a sliver of the next condition on the cover. It leaves the current input and both actions clear.

On closing, D 9.71–11.08 and R 8.98–10.45 reveal the draft and normal cover keyboard together through the unlock fade. On opening, the task returns in two steps. D 21.985 and R 21.535 show a focused, populated editor without the split keyboard. It appears by D 24.639 and R 24.433. Across those samples the bottom of Create View moves from about y 431 to 277 on a 448-square reduction, roughly **300 dp** upwards on the inner display. The final inset adjustment is much smaller. The Name field stays at the top. This is a meaningful re-aiming risk if trying to act during the transition. The footer is anchored to the keyboard edge via `ViewEditor.kt` 295–320. Gboard requests RESET_NEW_CONFIGURATION in `typing/system.log` at 4673.513 and ImeTracker logs onShown at 4676.650. This matches a system keyboard returning after the pane. I saw no separate app action or asynchronous validation moving the footer.

`keyboard-hidden` keeps Travel focused **without** summoning a keyboard, including after a pale unlock frame (D 9.28, R 8.57). The cover is clear by D 10.44 and inner editor by D 20.47 / R 20.35. All three JSON IME flags are false, the Name bounds are unchanged, and the action bar stays below the longer list. No onRequestShow in this run's system log.

`editor-repeat` duplicates the visible-keyboard result and XML geometry after an explicit tap. The media card over the editor just before lock (D 5.009, R 4.575) is Android's. The correct cover keyboard is visible through the fade (D 13.59–14.52, R 13.04–13.93). On opening, D 25.007 → 27.329, R 24.949 → 27.005 repeat the two-stage return and large footer movement. Again Gboard resets, then onShown follows (`system.log` 4787.602 and 4790.358). Both visible-keyboard trips restore intent. The waits are appreciable on this emulator. These are samples of an existing draft, with no injected mid-transition keystrokes, selection range or composed-text test.

**Back** — Each diagnostic is separate from the trips and contains a single KEYCODE_BACK on the inner display, one emulator stream and paired native endpoints. In `diagnostics/after` D 2.613 → 3.242 and `again` D 2.628 → 2.803, the keyboard withdraws but the same focused Travel field remains. Both logs show an insets hide request. With it already hidden, `second` D 2.502 → 2.838 goes through “Loading local Library…” to the Views context, “New this week · No matches” above Latest Episodes. The editor is gone and the keyboard stays hidden. This proves the two Back levels. It does not prove the draft can be reopened after leaving. In `AdaptiveFrame.kt` 122–153 the navigator preserves the route history across pane counts, and 171–178 gives a visible IME priority for Back. The manifest handles size changes in place with adjustResize.

## Inventory and coverage

| Surface | Persistent cue and action across displays | Change in presentation |
|---|---|---|
| Library search | Outlined Search the Library field, 15 Episodes, trailing add/play actions | The inner source list yields to the cover detail. The rail becomes a bottom bar. |
| Deep Field | Title, Show podcast details, scoped search and five Episodes | Selected subscription on the inner display, same titled detail on the cover |
| Now Playing | MH artwork with 2/4, blue Pause between 15/30, Default queue | Side by side inside, stacked outside |
| New View | Name, inline draft guidance, count, trailing blue Create View beside Discard draft | Compact editor gives space to the current task. The action bar follows the IME. |

No app success, error, waiting question, Undo prompt, empty state or blocking notice during the switches. The system lock belongs to Android. No cross-screen wording or action-placement mismatch in this sample.

**Scoped checklist** — **71.4%** observed (20 pass, 0 fail, 8 N/O and 2 N/A, counting 20 of 28 applicable checks). These are the checks germane to switching displays. Cases outside that task and Mac/web-specific checks are excluded. A pass applies only to the observed portions of the flow.

| Verdict | IDs | Evidence or limit |
|---|---|---|
| Pass | FLOW-01, 02, 05, 06, 07 | Stable landmarks and focus, matched pane tops, populated sections, consistent action locations for like widths. The field and footer follow changing system insets as described above. |
| Pass | DATA-01, WIN-03 | Draft preserved while switching, effective windows reflow with usable controls. |
| Pass | CTRL-03, 07, LIST-02, 06, SIDE-04 | Floating labels, visible search scope and counts, selected destination and Deep Field detail restored. |
| Pass | TYPE-02, 03, 05, COPY-01, 04 | Default type in sp, Voyager wraps on both displays, explicit draft verbs and consistent View terminology. |
| Pass | APPEAR-09, 10, AX-02 | Recognizable transport controls, separate action surfaces, Pause shape, selected indicator and entry number. |
| N/O | APPEAR-04, 05, 11 | Sampled colors below. No full contrast or reduced-motion sweep. Transition attribution is incomplete, particularly the pale fades and narrow Library slice. |
| N/O | AX-01, KEY-04 | XML identifies Name, Back, Pause and Add to a Playlist. Compose groups caption and role under one target for Create View. Some clipped row remnants have no visible text child, e.g. `end/1-inner.xml` [1054,557]–[2076,646]. Actual TalkBack handling, range announcements and hardware focus traversal unverified. |
| N/O | RESP-01, RESP-02, FOOT-02 | No five timed hardware passes or hitch trace. Emulator video spacing and waits are unsuitable. |
| N/A | FLOW-03, FLOW-04 | No concurrent late completion while typing or question requiring an answer in these switches. No inference about submit, reload or process death. |

**Android fit** — S = native screenshots, R = supplied emulator runs, C = frozen source. L1 Native (bar/rail, Up), L2 Adapted (Material 3, custom transport), L3 Adapted for visible geometry, L4 Adapted (real supporting pane and stacked/split player). S/R/C. The slider's reported semantic height is 107 px, while `PlayerPresentation.kt` 507 requests at least 48 dp, so actual touch bounds remain unverified. L5 physical hinge N/O. B1 Native in the tested Back sequence only. B2/B3/B4/B5/B6 N/O as complete signals. B7 and B8 Adapted (R/C) for the observed task, draft, reading position, advancing media and actual display sizes. No demonstrated Foreign signal. Predictive gestures, external displays, other postures, accessibility settings and physical devices are outside this evidence.

## Scores

Values apply to these light-mode handoffs. 7.0–8.9 is Strong, 9.0–10.0 Exemplary. The combined column is a task judgment. Platform fit uses (Looks + 2 × Behaves) / 3. Stability is nested under polish.

| Category | Fold | Unfold | Combined | Basis and principle |
|---|---:|---:|---:|---|
| Typography | 8.6 | 8.6 | 8.6 | 17 sp titles and 14 sp metadata stay legible at both widths. Voyager can leave “for” alone on its second line. `hierarchy` |
| Hierarchy | 8.6 | 8.8 | 8.7 | The cover gives the current detail priority. The inner restores context without losing the field. The player has one dominant action, though MH dominates the episode identity. `content-first` |
| Spacing & density | 8.4 | 8.5 | 8.5 | A 187 px pitch for short results and a compact trailing action pair survive reflow. Edge slivers above fixed bars and unused vertical space around the split player keep this below reference quality. `craft` |
| Color & contrast | 8.6 | 8.6 | 8.6 | Restrained focus and action blue. In `edge` PNGs, #2b50c8, #46464f and #1b1b21 against #faf8ff measure 6.46, 8.86 and 16.27 to one. Playback backgrounds and other appearances limit generalization. `color-restraint` |
| Iconography | 8.5 | 8.5 | 8.5 | Matched replay/forward symbols, numbered direction, filled selected destination. Queue and add-to-playlist still take a closer look. `conventions` |
| Consistency & polish | 8.4 | 8.0 | 8.2 | **Stability 8.7 / 8.2 / 8.4**. Exact search offsets, draft and destination return. Visible system settling, especially the two-stage editor, limits the experience. No demonstrated in-app scroll correction. `stability` |
| Clarity | 8.3 | 8.5 | 8.4 | The scope, count, actions and draft guidance explain what survived. The player gives visual entry and queue context, but identifying the episode from initials alone is harder. `plain-language` |
| Platform fit | 8.9 | 8.7 | 8.8 | Looks 8.7 / 8.9 / 8.8, Behaves 9.0 / 8.6 / 8.8. The cover holds exact personal context, even the dismissal choice. Opening uses the new space well, but active typing readiness lags the layout. `adaptability` |
| Interaction & feedback | 8.6 | 8.3 | 8.4 | Deliberate preservation of keyboard intent and readable transport state. The primary action can move before typing resumes. No performance inference. `user-control` |
| **Overall** | **8.6** | **8.4** | **8.5** | Strong. All tested contexts survive. Unfolding asks the user to wait for the keyboard after seeing the draft, the main limit on polish. `stability`, `conventions` |

No confirmed major or blocker cap. Each polish score fits the stability band, and each Overall stays within two points of its lowest category.

## Next verification

Start with the **active draft on opening**. Record the first interactive inner frame, IME inset and Create View bounds on a physical Fold alongside a screen video. Check whether the action is already tappable at the lower position before the split keyboard moves it. The frozen code places the footer against the current IME inset, which explains the displacement when the IME comes later. If the risk reproduces, test keeping the last known inner keyboard space during an active return until the first trustworthy inset, always respecting explicit dismissal. Verify no empty reserved area on the hidden path and no obscured conditions. Keep the current reading anchors, blue action and navigation model.
