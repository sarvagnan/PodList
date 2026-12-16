| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things 02 | 9.1 | 9.3 | 9.1 | 8.0 | 8.6 | 8.8 | 8.9 |
| BBEdit 30 | 7.6 | 7.7 | 8.3 | 6.9 | 6.4 | 7.4 | 7.6 |

I graded the two supplied calibration images before opening PodList. Things’ blue headings and aligned rows make its project outline easy to scan, though the trial text and small marks recede. BBEdit’s two dense assignment lists align well. “Click to set” and the disparate sidebar pictograms are harder to parse. No prior PodList score exposure. I disregarded startup memory and consulted only the specified round, frozen sources and independent references in UI_Guidelines at 05ce726.

## Frame

- **Task** — Find an Episode, decide where to put it, play it and return to the same listening context. Recover an edit and understand the local and server-backed ways of starting.
- **Target** — Android phone P, tablet T and book-style foldable F, including cover, flat, book and tabletop.
- **Era** — Current debug 0.1.0 based on f98800b0, same APK bc9378fc…1b22dfe, compile SDK 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. API 37 APKsim for settled default-size content. API 36 Android 16 Google APIs x86_64 SwiftShader emulators for platform behavior. English, light and dark at 100%, light at 200%, separate light contrast probe. No Expressive requirement.
- **Posture** — Focused personal listening, repeated compact list work and long spells of background playback. The queue warrants more density than the player.
- **Audience** — Listeners using touch, sometimes one-handed, and people returning with a keyboard, pointer or enlarged text. Private server use is optional.
- **Nearest exemplars** — Niagara Launcher phone list, BuzzKill action picker, Solid Explorer tablet selection, Google Calendar tablet supporting pane and unfolded event detail. These compare tasks and available space. None proves player behavior.
- **Character and owner decisions** — Keep Views, Playlists and Library with separate histories, the View vocabulary, PodList blue, artwork-led players without visible Episode or podcast names, and the queue’s explicit current Entry. The first four are fixed. Identical show artwork makes Episodes hard to distinguish by sight. Spoken names and a short route to Episode detail are particularly valuable here.

## Flows and measurements

### Evidence register

All paths below start at `podlist-grading/android-26/`. I checked the four manifest digests and listed files, and the 188 frozen source entries. Code citations refer only to `frozen/apps/android/app/src/main/kotlin/app/podlist/`, resources beside it, frozen tests and `frozen/docs/design/android.md`. I opened **687/687 PNGs** in sequence strips, with full-resolution checks on selected regions including queues, editors, player, sheets, enlarged rows, focus and feedback. I did not inspect every pixel of every frame at 1:1. No screen was graded from a tree alone. I used all paired trees for the control census, and trees for exact names, bounds, states and focus unavailable by eye.

This is the image register by **zero-based data row** in `inventory.tsv`, inclusive, omitting its header. Each range includes every suffix, retry retained in the index and return frame. A folder and step below identify the corresponding PNG and same-stem JSON or XML. P/T/F order applies to all triples.

| Images inspected | P · Pixel 7 | T · Pixel Tablet | F · Pixel 9 Pro Fold |
|---|---|---|---|
| sim/{target}/dark, light, setup | 0–27, 28–55, 56–58 | 223–250, 251–278, 279–281 | 448–475, 476–503, 504–506 |
| {target}/behaviour | 59–69 | 282–294 | 507–523 |
| dark | 70–98 | 295–321 | 524–550 |
| editing | 99–118 | 322–341 | 551–570 |
| feedback | 119–131 | 342–354 | 571–583 |
| large | 132–158 | 355–381 | 584–610 |
| lifecycle | 159–162 | 382–385 | 611–614 |
| light | 163–194 | 386–417 | 615–646 |
| player | 195–203 | 418–426 | 647–655 |
| probes | 204–219 | 427–444 | 656–683 |
| setup | 220–222 | 445–447 | 684–686 |

The 177 visual images include, in **each** light and dark folder, `00-start`, `10-playlists`, `11-queue`, `12-actions`, `13-return`, `14-paused`, `15-expanded`, `16-sleep`, `17-return`, `18-entries`, `19-player`, `20-mini`, `30-library`, `31-podcast`, `32-episode`, `33-menu`, `34-return`, `35-podcast`, `36-add`, `37-dismiss`, `38-directory`, `40-views`, `41-view`, `42-add`, `43-return`, `44-views`, `50-settings` and `51-return`, plus setup 01-welcome to 03-first. The other 510 are 295 platform, 36 reference and 179 control images.

I checked each reference against setup 03, light 11/15/16/32/41/50 and dark 12/15/36/41/50 per target. All 93 named rectangles in `comparison.tsv` were locatable in both trees. Maximum absolute edge delta per pair was zero on 31/31 T anchors and 11/31 each P and F. The remaining 20 each differed by one pixel, 0.381 dp P and 0.410 dp F. No fallback. Clocks, current item on entry, progress, appearance Undo and focus can differ. I compared steps **within** a runtime, used visual rows once for design and excluded simulated bars and hinges from platform conclusions.

I used `input/{capture,cap,tour,connect,matrix,extras,probes,lifecycle,feedback}.py`, each profile’s run-info, tests and action logs, and the indexed pairs. No new runs. All coordinates below are physical pixels unless labeled dp. Densities are 2.625, 2 and 2.4375 px/dp. Tolerance for spontaneous core movement is 2 dp. These are sampled steps of scripted flows, without timed repetitions, instrumented first responses, deliberate slow completions or continuous intermediate frames. No claim about the 500 ms boundary for ambiguous changes.

### Listening and navigation

| Steps and evidence | Result and measurements |
|---|---|
| setup 01–03, probes 20–24 | Welcome offers local start and server connection. Server address, example and per-address Library explanation lead to populated Views. Separate local runs show a dismissible three-step guide, empty Library with Add podcasts, name or feed field, Back dismissing the IME and Playlists with Default and Trash. The fixture already has content on the server route. |
| F1 · light 10 → 11 → 12 → 12b, dark/large 10,12–15 | Current Entry changes from Market Hours to Deep Field. Mini Play → Pause → Play stays at (477,1967)/(1312,1414)/(1077,1926). Views stays at (0,2127)/(0,56)/(0,146). First row Play shifts down 43/25/40 px when current status moves to that row, then stays fixed on pause. The status moved because a different Entry was requested. Dark and enlarged transport toggles keep the row anchors. The expanded still is paused. Entry actions include Remove and Move up/down. No reorder was executed. |
| F2 · light 30–38, dark/large 20–28, sim 31–37 | Deep Field → The quiet edge of the solar system → Download/Share Episode menu → detail → podcast → Add sheet → dismiss. Play now dominates. The sheet repeats the Episode and shows Default active, alternatives and Play next/last. Default’s checked row spans x 42–1038 / 672–1888 / 297–1779. No placement committed. In P dark 21 the Search Episodes field can have focus with no IME. 21a follows a deliberate tap, 21b dismisses the keyboard. The field stays [42,652,1038,823]. |
| F3 · sim and light 40–44, dark/large emulator 30–33 | Under 30 minutes explains six matches and shortest first. Add identifies Inflation, explained with sandwiches. Dismiss returns to the same list. In the emulator dark and large sequence the View opens and Back returns without an Add attempt there. Settings and Back preserve the destination in the light tour. |
| F4 · player, dark and large 01–07 including 05a/05b, sim 15–19 | Sleep shows 30 minutes and End of Episode. Back returns without setting a timer. All nine 05a menus actually show Commute, 3 Entries, and Workshop, 2 Entries. 05b dismisses each. No switch proved. In both T visual appearances, Entries replaces art while Position [1428,537,2492,625], Play [1848,713,2072,889] and Sleep [1960,945,2504,1066] stay fixed. P and flat F replace the player body with Entries, then restore it. The latter keeps more title width at the cost of a return step. |
| F7–8 · probes 01–10 | Long press checks one of five Episodes, Ctrl+A checks five and Back exits selection. History’s empty explanation offers Show Entries. Listening Timeline distinguishes listening intervals from edits and explains the Rewind preview. 10 returns to Entries. No Rewind commit. |
| behaviour 09–11 | Tab twice moves Back → Subscription settings P and Views → Playlists T/F. T/F hover changes the Play now background, secondary click on the Episode opens Play now, Add to a Playlist and Select Episode. No evidence of full pointer shapes, hover dwell or keyboard-only traversal of all menus. |

### Editing, feedback and recovery

- **F5** — `editing/10-f5-01-search` through `15-f5-06-back`. Fifteen Episodes narrow to one for “quiet”. The input’s top left stays (42,346)/(1236,208)/(1093,331) through typing. The result’s Play bottom is 1005/665/944 against IME tops 1517/864/1372 in `extra.log`. Back from detail restores the query and result, then Back returns to Views. New View 06 includes a live count and keeps the commit footer.
- **F6** — `editing/22–26`. “Weekend” survives rotation or closing, return and reopening. At 914 × 411 dp P the field [601,85,1179,326] and actions at y 143–269 fit side by side above the IME. At 800 × 1280 dp T, Create is y 1712–1808. On the cover it is 1468–1585. The post-kill logs still show PIDs 4941/5155/4989. Credit background return only.
- **F9** — `lifecycle/02-f9-02-draft` → `03-f9-03-reopen` plus `lifecycle.log`. Before Home and immediately before kill the PIDs agree. Then 11811 → none → 12036, 12503 → none → 12740 and 14265 → none → 14499. All return to New Playlist with “Outdoors” and the keyboard. This proves local draft recovery for this path.
- **F10** — `feedback/00-restored` → `01-duplicate` → `02-corrected`. Ctrl+A and “Default” produce a specific inline error and disabled Create Playlist. Replacing it with “Outdoors” clears the error and enables Create. The same focused field stays [42,346,1038,587] / [1236,208,2356,390] / [1093,331,2037,554]. Create stays [679,1370,1038,1496] / [2080,752,2356,848] / [1699,1235,2037,1352]. These share the bottom and trailing edges of Create View in editing 06. No core shift.
- **03-enter** creates Outdoors without fallback tap. Entries gets focus. A bottom snackbar offers Undo. **04-undo** via Ctrl+Z removes Outdoors, shows one Playlist in Trash and offers Redo. P focuses New Playlist. T/F visibly ring **Views** while Playlists remains selected and the detail requests a choice. **04b-undo-settled** still has Redo in all three XMLs. Only P still shows it in the PNG. The wide snackbar areas are empty. Sequential sampling near timeout can explain this. No stale Undo or contradictory action established. **05-redo** via Ctrl+Shift+Z restores Outdoors, focuses Entries and offers Undo. **06–08** show the named toolbar Undo after the snackbar expires. No comparable persistent Redo control is evident after 04b. The keyboard route worked.
- **09-tab → 10-next → 11-reverse** — History → Listening Timeline → History. History focus bounds return exactly to [278,644,514,770] / [1416,434,1596,530] / [1312,605,1531,722]. Entries stays selected. The focus contrast failure below concerns these exact steps.

### Windows and posture

P rotates from 411 × 914 dp to a short one-pane landscape layout with rail. T changes from 1280 × 800 dp list/detail to 800 × 1280 dp one pane with rail. In `behaviour/02–04` elapsed time advances 0:24 → 0:30 → 0:36 P and 0:29 → 0:36 → 0:44 T. The expanded player and Pause survive. 06–08 retain the Deep Field podcast. T `probes/10-f8-04-return` → `11-window-request` → `12-full` is a real resize. The log gives Rect(892,102–1668,1482), 388 × 690 dp. The compact bar spans y 1322–1482, Back starts at y 118, below the caption. Default and mini transport persist and the directory returns on expansion.

F goes from 852 × 883 dp flat to book, tabletop, 443 × 994 dp cover and flat. In `behaviour/02-expanded` and `03-0-book` through `03-3-flat` the clock reads 0:27 → 0:39 → 1:05 → 1:18 → 1:37. The final verified book rotation is 0, tabletop 1 at 2152 × 2076 despite an interim rotation 3 warning in matrix.log. Book art ends at x 999 and seek begins x 1093 around x 1038. Tabletop art ends y 999 and seek begins y 1237 around y 1038. In 06 and 07-0…07-3 the same podcast survives. The rail ends at y 607. Tabletop places the directory above and detail below the fold, both at x 452–1895. Search Episodes becomes a button [1417,1057,1534,1174].

F `probes/05a-tabletop` → `05b-tabletop-scrolled` moves the first title from y 1304 to 1216. The third Play grows from 111 to 117 visible pixels. The fourth is only 82 px visible and the fifth was never reached. This proves a small independent scroll, leaving end reachability unobserved. In 11/11a/11b/12 Default persists in closed, dark cover, enlarged cover and reopened layouts. In 13–16 the retained “quiet” already gives one Episode. Typing again yields “quietquiet”, zero results and Clear search. Back hides the IME and keeps that string. This is correct empty-state behavior.

### Pixel and access checks

I sampled opaque glyph and control interiors against rendered neighbors using sRGB relative luminance, excluding antialias fringes, disabled actions and decoration. Thresholds are 4.5 for normal text and 3 for large text and essential non-text. Selected ratios cross-checked with the guidelines contrast tool.

| Sample | Light | Dark or changed state |
|---|---|---|
| P sim 11-queue title and metadata, Entries | #1B1B21 and #46464F on #FAF8FF, 16.27 and 8.86. Blue 6.46 | #B8C4FF on #121318, 10.93 |
| T/F sim 11-queue selected Default and leading stripe | #1B1B21 and #2B50C8 on #DFE1F9, 13.28 and 5.28 | #E4E1E9 and #B8C4FF on #434659, 7.19 and 5.48 |
| All sim 32-episode Play now, P Add icon | White on #2B50C8, 6.81. Add 6.46 | #002781 on #B8C4FF, 7.70. Add 10.93 |
| P sim 36-add Play next, unselected radio | 13.24 and 8.48 | 7.20 and 10.06 |
| All probes 02 selected progress core, feedback 01 and 04 | #666672 on #DFE1F9 4.39, elapsed 5.28. Duplicate red 6.13 | Redo #B8C4FF on #303038, 7.71 |
| All feedback 06 → 07 → 08 | Switch Playlist 6.46 → 12.40 → 6.46. History 8.86 → 16.27 → 8.86 | Entries text on focused fill 5.55 → 10.25 → 5.55. App pixels return to baseline outside system chrome |
| All feedback 09/10/11 focused tab vs adjacent surface | **#E5E7F9 on #FAF8FF, 1.16**. History label itself 7.48 | 07 focused Entries fill #E1E3F2 on #FAF8FF **1.21**. Strong underline signals selection only |

The contrast setting changed from unset to 1.0 and back in feedback.log. The rendered changes confirm the listener worked. All measured text cores pass. **Three of three displays fail on the same required focus cue**, including all nine normal traversal samples and three raised-contrast samples. No dark keyboard-focus probe. A selected stripe, check, current label or underline supplements low-contrast fills elsewhere. I found no other measured essential contrast miss in this sample.

I scanned enabled clickable nodes plus SeekBars with descendant labels. Emulator instances P/T/F 2241/2891/3141, blank candidates 1/0/8, **confirmed fully exposed unnamed actions 0/0/0**. APKsim enabled clickables 1141/1381/1369, none unnamed. Repeated frames count repeatedly. P editing 06 exposes a sliver y 1256–1285 above the footer. F has four Settings fragments at y 1864–1899, three enlarged fragments at y 1880–1899 and one editing 10 hit rectangle starting y 1361 with IME top 1372. The last has only 11 px visible. These are clipping observations, excluded from missing-name counts.

There were 49/68/33 emulator candidates below 48 dp in one dimension including 15/22/17 SeekBar bounds of about 44 dp (116/88/107 px). The remainder meet viewport edges. Position is a labeled descendant of a SeekBar, with elapsed/remaining text and a time state description in PlayerPresentation.kt 426–448. The source requests a 48 dp minimum and the thumb can have larger bounds. Verify the effective touch perimeter before calling the track a miss. Typical independent Play/Add/menu bounds are 126/96/117 px square. At 200% Play and menu stack, e.g. cover y 1013–1130 and 1130–1247. The shorter “Timeline” still exposes “Listening Timeline”. This is a useful exception to the inline row design.

Mini artwork is a Button with the podcast and Episode name. Expanded art exposes both as content. Pause, seek, skips, speed and Sleep expose distinct names or values. Checked rows change 1 → 5, Volume boost is checkable, Default is checked in Add and disabled Create exposes disabled state. Some merged options appear as generic Views in XML. ChoiceRows declares RadioButton, and iconControlSemantics restores Button, click and focus. The per-profile tests report five UiStability tests and one SheetFeedback test passing. The assertions cover merged/unmerged named controls, separate targets, artwork activation, stable playback controls and sheet feedback clear of Done. The 48 AdaptiveLayoutTest cases include live resize with detail e2 retained, no invented root selection, book separation, tabletop scrolling to the last synthetic action, enlarged targets and stable tablet transport. These support the mechanism. They cannot demonstrate real TalkBack speech, last-row reach in this podcast, or hardware timing.

## Cross-screen inventory

Light baseline, common unless qualified. “None” means absent in the sampled state. Plain text uses dark ink and secondary gray, actions blue, tonal actions dark on lavender, snackbars pale on charcoal with light-blue actions. Dark mode reverses the text roles and keeps the same placement. An open user-requested sheet is recorded as a choice, not a warning.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | Views replaces form | none | none | none | none | none | centered filled Start on this device, trailing Check and connect below field | HTTPS example under address, gray Library explanation |
| Views / Library | counts in rows | none | none | toolbar when available | gray No Subscriptions yet + tonal Add podcasts, wide root asks for selection when populated | none | top trailing + and Search, blue Add in guide | numbered Getting started above Views, Hide top right |
| Search / Add podcasts | count over results | none | none | none | no match explanation + tonal Clear search | none | trailing Clear or Find icon in field, blue Save as View below query | name and feed examples below field |
| Podcast / View results | count, Played or progress inline | none | none | reserved in top bar | none | none | row-end Add then Play | View condition and ordering above rows |
| Episode | progress and Playlist membership below heading and notes | none | none | top slot when available | none | none | filled Play now above secondary actions | Show notes, Resume under Default |
| Add from both lists | none | none | bottom sheet with Episode, checked target and alternatives | none | none | none | Play next and Play last at foot | Active Playlist beside Default |
| Entries / History / Timeline | current stripe, status and elapsed line | none | none | named top action after timeout | gray No Entries + Find Episodes or No History + Show Entries | none | row-end Play and overflow, tabs above | Rewind instruction before events |
| Player / Sleep | elapsed, remaining and Play/Pause | none | Sleep sheet, duration and End of Episode | none | none | none | centered Play, trailing Start timer on sheet | named skips, current Playlist and next count |
| New View / New Playlist | match count in View footer, Created Playlist “Outdoors” in snackbar on destination | red duplicate by Name | none | snackbar Undo on arrival | none | none | trailing Create, Discard draft beside it | conditions persistence text, field feedback |
| Undo / Redo | bottom Undone or Restored plus named edit, Trash count or reopened detail | none | none | Redo then Undo in snackbar, later toolbar Undo | T/F choose a Playlist in detail | none | top New Playlist or Switch Playlist in restored detail | empty queue’s Find Episodes |
| Settings / listening stats | current values or totals inline | none | none | top slot when available | none | none | labeled rows, trailing values and switch | override scope above, About by metric |

**Mismatches.** After Undo the phone returns focus to New Playlist, whereas the two rails send it outside the current task. The strong outlined focus on rail items and toolbar icons becomes a pale fill on Playlist tabs. These differences lower polish and especially light keyboard continuity. The temporary Redo versus durable Undo makes recovery less discoverable for touch users. One more choice competes with the inline Download on the Episode via the overflow menu. I found no competing error colors, no inconsistent editor commit edges and no demonstrated unprompted shift of a core element. The change in row commands between a discovery list and a queue follows the task.

## Checklist

IDs use the group prefix and two-digit suffix in each cell. The table gives the full phone audit. The only T/F changes follow it. Pass means supported in the observed scope or directly implemented in source where the check allows code. N/O leaves the check open. Android has no extra checklist. Desktop-only clauses are out of scope.

| Group | Pass | Fail | N/O | N/A | Evidence or scope |
|---|---|---|---|---|---|
| FLOW | 01 02 04 06 07 | — | 03 | 05 | F1/F4 anchors, F5/F10 fields, visible errors and snackbars, aligned Create footer. No delayed race probe or phone peer panels. |
| KEY | 04 | 08 minor | 01 06 07 | — | Name receives focus, 09–11 move and reverse logically. Focus is visible but weak, scored under APPEAR-04. No complete keyboard run. |
| DLG | 01 02 03 07 09 | — | 04 05 | — | Routine create uses snackbar. IncomingContent.kt 31–48 asks “Show download progress?” with reason, Continue and deferral. Add and Sleep accept Back. Switch menu anchored to trigger. Destructive default and Esc paths untested. |
| CTRL | 03 04 06 07 | — | 05 08 | 02 | Persistent Name, address and duration labels, locale-aware Speed, duplicate validation, scoped Search, primary commands outside overflow. No mixed checkbox hierarchy. |
| LIST | 02 03 06 | — | 05 07 | 01 04 | Contextual titles, View Sort ChoiceRows and selected Add target. Flat content lists without data columns. Disclosure persistence and attached-keyboard arrow traversal unproved. |
| DATA | 01 04 05 06 | — | — | — | F5/F6/F9/F10 plus BrowsingState.kt keyed anchors and route stacks, HistoryActions.kt reversible stack and text-first shortcuts. One full reversal observed. Deep stacks and every scroll offset lack live proof. |
| DRAG | 01 03 | — | 05 06 | — | EntryDragging.kt 113–197 and PlaybackActions.kt 99–112 expose drag, Move and accessibility alternatives. AppModel.kt 245 onward records the inverse. Settings accepts a content URI for review. Actual drag feedback and autoscroll untested. |
| PTR | — | — | 03 04 | — | External pointer possible. No P run. |
| APPEAR | 09 10 | 04 major | 03 05 11 | — | Familiar aligned symbols, distinct control surfaces. Missing dark high-contrast combination, reduced motion and continuous frames. |
| TYPE | 02 03 05 06 07 08 | — | — | — | System regular to semibold, 12/18, 14/21 and 16/24 sp, enlarged rows, typographic quotes and range marks. Welcome and two server paragraphs give typical full lines 54/53/62 characters P, about 74/68/84 T/F. |
| COPY | 01 02 03 04 | — | — | 05 | Named edit, explicit collision and next actions, action verbs and consistent product nouns. No generated content. |
| AX | 01 02 | — | 04 | 05 | Tree census, semantics and test assertions above. Stripes, text, checks and disabled states supplement color. Assistive operation untested. No autonomous critical audio cue in this task. |
| START | 02 03 05 06 | — | 01 04 | 07 | Getting started can be hidden and reopened, relevant examples, specific notification reason, optional server. No account creation. Launch latency and first permission timing unproven. |
| EDIT | 02 05 | — | — | — | Native fields, Ctrl+A scoped to field or active selection, selectable notes, feed clipboard in PodcastPageScreen.kt 528, title and URL sharing. |
| WIN | 03 | — | — | — | Rotation, IME and compact editor geometry above. |
| TOOL | 06 | — | — | — | Visible collapse, mini artwork reopens player, Back exits selection. |
| SIDE | — | — | — | 03 04 | No manually hidden sidebar or persistent adjacent source pane on P. |
| SET | 01 | — | — | — | Playback defaults in Settings, overrides at Subscription and Playlist pencil at queue. |
| RESP | — | — | 01 02 | — | No timed five-run action, key or gesture samples. |
| FOOT | — | — | 02 | — | No representative scroll traces. |

**T and F differences.** FLOW-05 passes for paired directories and details, e.g. sim light 11-queue toolbar titles share y 84 T and 180 F. SIDE-04 passes for retained Default and Deep Field markers through detail, including book. SIDE-03 remains N/A because panes adapt automatically. PTR-03/04 remain N/O after partial hover and right-click evidence. The frames lack cursor-shape and full tooltip evidence. KEY-04 passes the observed field and traversal test. I treat focus fallback after removal of the whole detail as a separate usability problem. Undo intentionally changes the view and no typed input or focus within a surviving field was stolen.

| Target | Pass | Fail | N/O | N/A | Coverage of applicable core checks |
|---|---:|---:|---:|---:|---:|
| P | 47 | 2 | 23 | 9 | 49/72 = 68.1% |
| T | 49 | 2 | 23 | 7 | 51/74 = 68.9% |
| F | 49 | 2 | 23 | 7 | 51/74 = 68.9% |

No blocker. **APPEAR-04 major** applies to all three because the recurring focus state is needed to act. **KEY-08 minor** applies to all three under the explicit in-app reference criterion. Android’s system shortcut panel is a good native alternative and limits the practical cost. Findings and remedies below.

## Scores

### Android comparisons and platform signals

I compared the actual gallery images with sim light 11, 31, 32, 41, 50 and the corresponding dark appearances. Gallery references under `examples/screenshots/published/` are android-phone/niagara/02-home-plum and buzzkill/01-pick-action-top, android-tablet/solid-explorer/01-selection-context-menu and google-calendar/02-week-with-month-pane, android-foldable/google-calendar/01-month-with-event-detail.

**Foreign tells checked first.** The double-line reorder handle resembles an equals sign, and the wide source stripe could resemble a desktop selection list. Both sit in touch-sized Material rows with Android menus. The compact split editor still uses Android fields and actions. I found no imported navigation, window chrome, shortcut notation or replacement system surface. The weak tab cue is a craft problem within Material.

| Dimension | Phone | Tablet | Foldable |
|---|---|---|---|
| Type | Niagara’s single name line scans faster. PodList adds a legible smaller metadata line. | Solid Explorer’s name/detail distinction carries over, with less toolbar crowding. | Calendar has compact date labels. PodList uses more wrapping to preserve titles. |
| Hierarchy | BuzzKill explains actions, PodList gives Play now more primacy and relies on recognizable Add. | Calendar keeps about 69% for the week. PodList prioritizes detail while marking the exact parent. | Calendar’s near-even month/event split keeps context but lacks an equally clear originating event mark. PodList’s checked source is easier to retrace. |
| Density | A steady leading edge like Niagara, more trailing controls. Less tall-card overhead than BuzzKill. | More empty space below short directories than Solid Explorer, useful two-column transport. | Flat 328 dp source preference gives detail room. Cover loses visible rows at 200%. |
| Color | Opaque metadata backgrounds are more predictable than wallpaper. Focus is much weaker than selection. | Stripe and wash separate source from detail as in Solid Explorer. | The stripe keeps the source distinguishable even with subdued fills. |
| Icons | More interpretation than Niagara’s app identities. Transport and overflow are familiar. | Fewer competing symbols than the file selection toolbar. | Like Calendar, sparse chrome. Removing the field in tabletop makes Search more dependent on the glyph. |
| Polish | Strong repeat alignment. The duplicate Download action adds noise. | Calendar’s supporting pane and PodList’s stationary transport both preserve context. Undo focus breaks the pattern. | The same Episode follows the posture. The tightly cropped lower pane costs more scanning than the flat reference. |
| Clarity | BuzzKill’s consequences under actions are a useful model for Clear on Played. | Solid Explorer’s redundant selection cues are matched by stripe, row and title. | Source-to-detail mapping is clearer than Calendar’s. Episode identity in the player depends on artwork. |
| Fit | Three destinations, native Back, sheet and menu idioms. | Rail and real desktop reflow go beyond the static comparison. | True separating-fold boundaries and cover continuity have direct emulator evidence. Gallery images alone establish neither. |

N = Native, A = Adapted. S = screenshot, B = paired accessibility or Compose tree, R = recorded emulator input or transition, C = frozen code. A dash denotes a signal outside that target.

| Signal | P | T | F | Evidence and limits |
|---|---|---|---|---|
| L1 Navigation | N | N | N | S/B light 10–11 and behaviour 06–08. Three equal roots, Up on details, bar to rail by window. |
| L2 Visual language | A | A | A | S/C sim 11, 15, 32, 36. Tonal controls, blue roles and bespoke transport within Material. |
| L3 Density and frame | A | A | A | S/B/R large 10–15 and editing 24. 48 dp commands, edge clearance and reflow. Seek perimeter remains uncertain. |
| L4 Window use | — | N | A | S/R T probes 11–12, F 11–12. Constrained sheet content, preserved source, single-pane fallback. |
| L5 Fold awareness | — | — | A | S/B/R behaviour 03 and 07, probes 05a/b. Physical partition positions drive art, controls and panes. |
| B1 Back | N | N | N | R/C F2, F4, F5, F7. Back dismisses layers then navigates. AdaptiveFrame.kt and PlayerPresentation.kt include predictive handling. Gesture animation N/O. |
| B2 Preferences and access | A | A | A | R/B/C large, dark, feedback 06–11. System theme, language resources, adjustable type and real contrast response. Weak keyboard cue. English only tested, live speech N/O. |
| B3 Surfaces and lifecycle | N | N | N | R/C F9 and Sharing.kt chooser, AndroidDownloads.kt channel, IncomingContent.kt explanation. Share targets and delivery unexercised. |
| B4 Input parity | — | A | A | R/B behaviour 09–11, F7/F10. Right-click and shortcuts work. Undo fallback and faint focus limit confidence. Keyboard attachment, Space and pointer zoom N/O. |
| B5 Window and transfer | — | A | A | R/C T desktop probes, F changing window geometry and Settings URI drop path. F desktop and live transfer N/O. Simulated live resize corroborates the layout only. |
| B6 Connected displays | — | N/O | N/O | No external-display move. |
| B7 Continuity | — | — | A | R/B F6 and behaviour 02–07. Playing clock, podcast and text survive. Exact deep scroll anchor across folds N/O. |
| B8 Inner and cover | — | — | N | R/B F probes 11–16. Compact bar, full-size controls, retained query and appropriate empty state. |

Platform fit rounds (Looks + twice Behaves) / 3 to one decimal. Behavior is partial throughout. An essential focus contrast failure caps **Color & contrast at 6.9** on all targets. I count it once. The shortcut-reference minor has no cap. No other direct checklist caps. All sampled stability scores are Strong, limiting Consistency & polish to 8.9. Untimed arrival behavior and unsampled appearances remain N/O. Overall is holistic, bounded by the lowest category plus 2.0.

### Android phone

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.4 | Strong. 17/24 titles and smaller status remain distinct. At 200% the policy wraps ahead of the first title. | accessibility |
| Hierarchy | 8.5 | Strong. Play now leads Episode, and transport dominates art controls. The queue header competes at large type. | content-first |
| Spacing & density | 8.1 | Strong. Four ordinary queue rows fit easily. Only two full Play commands fit at 200%. The short editor makes good use of width. | adaptability |
| Color & contrast | 6.9 | Competent, capped. Excellent dark and light labels, essential focus fill only 1.16. | accessibility |
| Iconography | 7.9 | Strong. Familiar skips and distinct overflow, ambiguous equals-like handle and adjacent row triangles. | conventions |
| Consistency & polish | 8.1 | Stability light 8.4, dark 8.5, large 8.0. F1, F4 and editing 06 versus feedback 02 hold. Compact switch popup is tight. | stability |
| Clarity | 7.8 | Strong. Search scope, Add target and error are explicit. Clear on Played and artwork-only identity cost interpretation. | plain-language |
| Platform fit | 8.4 | Looks 8.7, Behaves 8.3. Native Back and real draft recovery, with less keyboard and gesture evidence. | conventions |
| Interaction & feedback | 8.0 | Strong, partial. Enter, reversal, visible corrected state and short-height IME handling work. Touch Redo is fleeting. | forgiveness |
| **Overall** | **8.1** | Strong. It serves a one-handed listening loop and feels at home on Android. Dense enlarged chrome slows the next choice. Color 6.9 sets a nonbinding 8.9 ceiling. | user-control |

### Android tablet

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.6 | Strong. Long labels and secondary values have room. The large display still uses small, fairly uniform supporting text. | accessibility |
| Hierarchy | 8.8 | Strong. Selected source, Episode and queue-to-transport relationship are unusually clear. Empty detail has little weight. | content-first |
| Spacing & density | 8.6 | Strong. Bounded 560 dp editor field and 608 dp Add interior. Spacious short directories leave unused width. | adaptability |
| Color & contrast | 6.9 | Competent, capped. Default stripe 5.28 and dark 5.48. History focus 1.16 even with ample space. | accessibility |
| Iconography | 8.1 | Strong. Rail destinations and row actions stay distinct. Download duplication reduces economy. | craft |
| Consistency & polish | 8.3 | Stability light 8.1, dark 8.8, large 8.3. Fixed transport across Entries and exact desktop return outweigh the distracting wide Undo focus fallback. | stability |
| Clarity | 8.2 | Strong. Directory selection beside detail and visible destination counts help. Switch Playlist means different things in two contexts. | plain-language |
| Platform fit | 8.7 | Looks 9.1, Behaves 8.5. Exemplary use of width, actual 388 dp window and secondary click. Keyboard recovery falls short. | conventions |
| Interaction & feedback | 7.9 | Strong, partial. Kept transport and working Ctrl+Shift+Z. After Undo the next keyboard target is outside Playlists. | keyboard-efficiency |
| **Overall** | **8.4** | Strong. The queue can be managed with transport in place, making this the most effective working layout. Color 6.9 sets a nonbinding 8.9 ceiling. | adaptability |

### Android foldable

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.2 | Strong. Body and title remain legible on both displays. The large source summary takes several lines on the inner display. | accessibility |
| Hierarchy | 8.5 | Strong. Marked parent and distinct artwork/control halves. The tabletop search action loses its visible label. | content-first |
| Spacing & density | 7.9 | Strong. Book clears the fold and cover actions remain 48 dp. Tabletop initially fits only two complete Play targets below its header. | adaptability |
| Color & contrast | 6.9 | Competent, capped. Good selected stripe and dark Play, 1.16 focus cue inner. No cover keyboard contrast inference. | accessibility |
| Iconography | 8.0 | Strong. Stacking preserves readable actions. The icon-only search and grip need more recognition effort. | discoverable-commands |
| Consistency & polish | 8.1 | Stability light 8.0, dark 8.5, large 7.9. F6 and behaviour 03/07 retain the task. Rail fallback and tight enlarged cover reduce ease. | stability |
| Clarity | 8.0 | Strong. Named Menu targets and retained query explain the result. Art alone cannot distinguish Episodes from the same show. | plain-language |
| Platform fit | 8.7 | Looks 9.0, Behaves 8.6. Actual separating geometry, independent panes, live cover transition and preserved media. Connected-display transfer unknown. | conventions |
| Interaction & feedback | 8.0 | Strong, partial. Elapsed playback and draft survive closing. Limited tabletop reach evidence and misplaced Undo focus constrain the grade. | user-control |
| **Overall** | **8.2** | Strong. It carries the listening task across genuinely different windows. The lower pane needs more usable list space. Color 6.9 sets a nonbinding 8.9 ceiling. | adaptability |

## Next step

### Ranked findings

1. **Major · all targets · APPEAR-04 · Playlist tabs.** In `{phone,tablet,fold}/feedback/{09-tab,10-next,11-reverse}.png` only a 1.16:1 fill follows the keyboard between inactive tabs. The persistent blue underline points elsewhere. Even the focused selected tab in 07 has a fill boundary of 1.21:1. PlaybackActions.kt 34–49 assigns a focus requester and uses Material Tab’s state layer. The rail and icon controls already use EditorComponents.kt 244’s 2 dp primary outline. Apply the same non-layout-changing outline to each keyboard-focused tab, keeping the selected underline independent. Blue against the sampled focus fill gives 5.55:1. Check all three tabs with Tab and Shift+Tab in light, dark and raised contrast at both sizes.
2. **Moderate usability cost · T/F · keyboard-efficiency and user-control.** In `{tablet,fold}/feedback/03-enter.png` → `04-undo.png` → `04b-undo-settled.png`, focus leaves Entries and lands on Views at x 0, y 56/146. Playlists remains selected. A person pressing Enter could change destinations. No such activation was captured. PlaylistTabs requests arrival focus for a new empty detail. Removing the detail appears to leave the first rail item as fallback. When keyboard Undo removes the focused detail, return focus to the Playlists directory’s New Playlist command or nearest surviving row. Preserve the existing touch selection and avoid stealing focus on ordinary background updates.
3. **Minor · all targets · KEY-08.** In `{target}/feedback/04-undo.png` through `05-redo.png` the shortcut works, but the app gives no in-app key reference. MainActivity.kt 94–101 registers three commands only with the Android Meta+/ panel. Offer a small Keyboard shortcuts entry in Settings help exposing those same three commands and their scope. Reuse the system list data. Keep the platform panel.
4. **Minor discoverability cost · all targets, especially wide · forgiveness.** In the same 04/04b pair the visible Redo opportunity has already ended in two of three later PNGs. Ctrl+Shift+Z still succeeds. In 06 Undo has a durable toolbar route. HistoryActions.kt keeps both directions, while SubscriptionRefreshStatus.kt 68–78 reserves a slot only for Undo. When Undo is unavailable and Redo remains, offer the named Redo in that slot after the snackbar exits. Check that only one visible control owns the command, including with a sheet open. The evidence establishes temporary visibility, not a failed reversal.
5. **Minor clarity cost · all targets · plain-language.** Compare `{target}/player/05a-switch-choices.png` and `{target}/feedback/06-normal.png`. The same Switch Playlist label opens a menu of two alternatives in PlayerPlaylistHeader but directly selects the displayed inactive Playlist in PlaylistPage (PlaybackActions.kt). Keep the chooser wording and label the direct action “Make active” with the Playlist name in its accessible description. This follows the code paths. An actual switch was not exercised.

### Highest-impact comparison for each layout

- **P** — Fix tab focus first. Then compare `phone/large/10-f1-01-playlists.png` with a version that moves the secondary Clear on Played explanation into Playlist settings while retaining active state and count. The two-line summary currently precedes a tab row and only two complete Play targets. A better pair reveals more of the next Entry without shrinking targets, obscuring the active Playlist, moving the footer or dropping the spoken Timeline name. This is a density preference.
- **T** — Make the whole keyboard recovery path visible. Compare feedback 03–11 side by side. After Undo the outline should stay in Playlists, a named Redo should remain reachable, and after Redo the focus outline should traverse independently of selection. Require the same fixed player coordinates in sim 15 → 18 and the same retained detail at 388 dp. The strength to protect is editing the queue with transport continuously available.
- **F** — After the shared focus fix, prioritize tabletop list space. Compare fold/probes 05a/b with a compact header that places the five-Episode count with the title when width allows. Free at least the missing 6 px plus breathing room for the third Play target at rest. Demonstrate three complete 117 px targets and a further scroll to the fifth with the upper selection, mini player and hinge clearance unchanged. Keep cover text scaling and the book split. This is an opportunity, with no proven scroll trap.

### Implementation risks and evidence gaps

- SearchScreen.kt 42–70 keys evaluation to query, revision and submit, delays changed nonblank queries 150 ms, then evaluates on IO. The text updates separately. Prior rows and their actions can remain visible until replacement. Tag rows with their evaluated query and mark stale results pending if a slow-query test reproduces a misleading interval. No captured stale tap or measured typing delay. NewPlaylistScreen freezes input during submit, FormDraftState.kt compares the submitted snapshot before clearing and Search flushes current text on disposal. A delayed save racing new edits remains N/O.
- PlayerEntries reads ScreenData on IO and returns while data is absent. Long show notes are parsed inside a remembered composition path in ShowNotes.kt, cached by content and style. Stable keys and derived playback state help isolate updates. The tiny fixture cannot establish first-load gaps, parsing stalls, smooth scrolling or release footprint. Test cold long notes, large libraries and a slow queue load with frame traces before changing rendering.
- AndroidDownloads.kt 85 and 116–119 route automatic fetches through the same notification request as manual downloads. AppModel.kt 129–135 guards permission and prior prompts. IncomingContent supplies a clear explanation. A first automatic fetch could surface it outside a deliberate download. Verify timing with a new local rule before scoring START-04.
- Additional N/O includes live TalkBack and switch access, physical touch and hinge feel, predictive gesture progress, external displays, physical keyboard attachment, end-to-end drag/drop, cross-app share completion, non-English and RTL layouts, mixed accessibility settings, timed typing and sustained gestures. The replay uses one silent MP3 with differing metadata. Elapsed time proves UI progress only. Audio quality, real publisher feeds and production sync remain outside this evidence.

This is a baseline review. No candidate was implemented or rescored. All owner decisions remain intact.
