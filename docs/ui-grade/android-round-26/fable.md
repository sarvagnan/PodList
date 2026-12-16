# PodList Android, round 26: independent review (Fable)

| Target | Overall | Platform fit | Core checklist | Coverage |
| --- | ---: | ---: | --- | ---: |
| Android phone | **8.4** | 8.7 | 61 pass, 1 fail (minor), 10 N/O, 9 N/A | 62/72 = 86.1% |
| Android tablet | **8.3** | 8.5 | 63 pass, 1 fail (minor), 9 N/O, 8 N/A | 64/73 = 87.7% |
| Android foldable | **8.6** | 8.9 | 63 pass, 1 fail (minor), 9 N/O, 8 N/A | 64/73 = 87.7% |

No blocker or major failure was found. The one checklist failure on every target is the keyboard focus cue on Playlist tabs, which measures 1.16:1.

**Prior score exposure.** Automatic startup memory showed a note saying earlier Android *phone* grading levelled off at 8.5 and 8.7 from two other graders, with a 9.0 target. `git status` showed the names of earlier round directories. I opened no other review, past PodList grade, issue or history. My phone score is close to those figures, so treat its independence with that in mind. The scores below rest on the evidence cited.

## 1. Calibration

Scored before PodList, from the two frames only.

| Category | Things `02-project-headings` | BBEdit `30-settings-menus-and-shortcuts` |
| --- | ---: | ---: |
| Typography | 9.2 | 7.0 |
| Hierarchy | 9.2 | 6.6 |
| Spacing & density | 9.1 | 7.2 |
| Color & contrast | 8.8 | 7.4 |
| Iconography | 9.0 | 5.8 |
| Consistency & polish | 9.1 | 6.9 |
| Clarity | 8.7 | 7.4 |

After calibrating I read the four linked Android grades (Niagara, BuzzKill, Solid Explorer, Google Calendar). Those graders scored the BBEdit frame about 1.5 points higher than I did. I left my numbers unchanged, so my scale is stricter on dense utility screens.

## 2. Frame and evidence

- **Task:** find Episodes, line them up in a Playlist and listen, with context kept across windows. **Posture:** sovereign browsing, transient playback control. **Audience:** perpetual intermediate.
- **Era:** debug APK 0.1.0, target SDK 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0. Emulators run Android 16 (API 36) with software rendering. APKsim runs the Android 17 framework.
- **Fixed by the owner, not disputed:** three destinations, the term View, PodList blue, and players led by artwork with no visible podcast or Episode name.
- **Integrity:** all four manifest digests match the brief, every listed file verified, and the frozen sources match `source.sha256`.
- **Runtime choice:** every named anchor in `comparison.tsv` is within 0.41dp and the inventory has no fallback rows. Settled 100% screens are therefore judged on APKsim, and everything else on the emulator.

### Images inspected

I opened **165 of 687** frames, in readable contact sheets made from the original PNGs. The rest were covered by tree measurements only.

| Target | APKsim | Emulator | Total |
| --- | ---: | ---: | ---: |
| Phone | 26 | 53 | 79 |
| Tablet | 16 | 25 | 41 |
| Fold | 12 | 33 | 45 |

| Target | Frames opened |
| --- | --- |
| Phone, sim | setup 01–03; light 10, 11, 12, 15, 16, 18, 30–33, 36, 41, 50; dark 11, 15, 18, 30–32, 35–37, 41 |
| Phone, emulator | light 00, 13, 21, 22, 34; player 05a; dark 21, 21a; large 02, 03, 05, 05a, 07, 12, 20–23, 26, 31; behaviour 02–04, 07, 09, 10; editing 03, 06, 11–13, 22–24; probes 02–05, 08, 09, 20–22; lifecycle 02, 03; feedback 01, 03, 04, 04b, 05, 07, 09, 11 |
| Tablet, sim | setup 01, 03; light 11, 12, 15, 16, 18, 31, 32, 36, 41, 50; dark 11, 15, 32, 41 |
| Tablet, emulator | behaviour 03, 07, 09, 10, 11-hover, 11-right; large 02, 05, 05a, 21, 22, 31; editing 03, 12, 23, 24; probes 03, 09, 11, 12, 22; feedback 01, 04, 04b, 09 |
| Fold, sim | light 11, 15, 16, 18, 31, 32, 36, 41, 50; dark 11, 18, 31 |
| Fold, emulator | behaviour 03-0 to 03-3, 07-0 to 07-3, 10, 11-right; large 02, 05, 21, 22, 31; editing 24, 25; probes 01b, 02, 05a, 05b, 08, 11, 11a, 11b, 12–16; lifecycle 03; feedback 04, 09 |

**From trees alone:** most before and after positions, the target-size and naming scans, and the emulator dark frames for tablet and fold. Emulator dark on those two was not viewed, but its trees were compared.

### Flows

| Flow | Result on all three unless noted |
| --- | --- |
| F1, F4 play, expand, Sleep, Entries, return | Completed. No named element moved more than 2dp between paired steps in light, dark or 200% text. |
| F2 podcast, Episode, menu, Add, dismiss | Completed. One exception on the phone in dark (finding 2). |
| F3 Views | Completed with no movement. |
| F5 Search | Completed. Query and results survive opening an Episode. On the cover "quiet" was retained. "quietquiet" is the script's second typing and correctly shows no results. |
| F6 draft across a window change | "Weekend" kept through rotation and folding. The reopen step here was **not** a kill, because the process stayed alive. |
| F7 selection | Long press selects 1 and Ctrl+A selects 5. Back restores every position. |
| F8 Playlist tabs | Completed. |
| F9 process death | **Demonstrated.** The process was gone after the kill and a new ID followed (phone 11811 → 12036, tablet 12503 → 12740, fold 14265 → 14499). "Outdoors" returned in the same editor. |
| F10 errors, Undo, contrast, Tab | Duplicate name explained inline and Create disabled. Enter creates, Ctrl+Z undoes, Ctrl+Shift+Z restores. The contrast setting visibly changed pixels. |
| Window request, tablet | **Demonstrated.** The window became 388dp wide with a bottom bar, then returned to two panes on the same Playlist. |
| Fold postures | Book, tabletop, closed and flat all reached, confirmed by device state and window size. |

### Measurements

| Measure | Light | Dark | Target |
| --- | ---: | ---: | ---: |
| Secondary text on background | 8.86:1 | 10.89:1 | 4.5 |
| Secondary text on a selected row | 7.24:1 | 5.46:1 | 4.5 |
| Blue action text on background | 6.46:1 | 10.93:1 | 4.5 |
| Blue labels on the selection bar | 5.28:1 | n/a | 4.5 |
| Text on the filled primary button | 6.81:1 | 7.70:1 | 4.5 |
| Inactive track and field outline | 4.25:1 | 5.83:1 | 3 |
| Error text | 6.13:1 | n/a | 4.5 |
| Subscribed check | 6.57:1 | 7.82:1 | 3 |
| **Focused tab against its surroundings** | **1.16:1** | not captured | 3 |

Ratios use the source colours, and I confirmed the background, secondary text, blue and focus tint on rendered pixels. The ratios printed in `measurements.log` as selected row colours come from dominant-colour sampling and are not contrast results, so I did not use them.

- **Touch targets:** 510 trees hold 8,610 clickable nodes. Everything under 48dp was a row or button clipped by a scroll edge or the mini player, apart from the stock sheet drag handle at 32 × 48dp. No real action misses 48dp.
- **Names:** the only unnamed clickable nodes are slivers of clipped rows. No unnamed action was found. The player slider's name, "Position", sits on a child node, which is how Compose exposes it. Live TalkBack was not heard.
- **Hinge:** no control or text block crosses the fold line at 1038px in book or tabletop, apart from two full-width items: the mini player's progress line, and the box around the Now Playing title, whose visible text ends well before the fold. In tabletop the lower app bar starts at 1057px, clear of the fold.
- **Panes:** the tablet directory ends at 492dp and the detail runs 602–1194dp in a 1280dp window. The flat fold gives 328dp and 420dp. The book pose moves the split to the fold.

### Cross-screen inventory

| Element | Consistent treatment | Mismatch |
| --- | --- | --- |
| Destinations | Same order, outlined and filled icon pairs | None |
| Top bar | Title or heading, then trailing actions | None. Podcast and Episode headings move into the bar on scroll. |
| Episode row | Title, metadata, Add, Play | At 200% these move below the text, while Entry rows stack them at the side |
| Row commands | Play and Add inline | The ⋮ and right-click menus on an Entry offer different commands |
| Selection | Tint plus a check or edge mark | None |
| Focus | 2dp blue outline on navigation, icon buttons and rows | **Tabs use only a pale tint** |
| Sheets | Title, choices, trailing action | None |
| Editors | Action bar above the keyboard, Create trailing | Phone landscape places it beside Name, deliberately |
| Undo | Snackbar, then a top bar button | Redo has no button once the snackbar goes |

### Design preferences, not defects

- Library stacks "Subscriptions", "Grouped by Download Rule" and "Stream" before the first podcast.
- The near-zero progress mark is a tiny stub followed by a gap.
- Metadata wraps can leave a trailing "·".

### Evidence gaps

- Physical hinge feel, live TalkBack, physical performance, timed response, frame pacing and footprint.
- Split screen, the desktop caption bar, connected displays, stylus and predictive Back animation.
- Dragging an Entry, transfers in progress, offline errors and long real libraries. The fixture is small and its artwork is initials.
- The same Episode shows 37:20 in some runs and 45:12 in others. The fixture serves one audio file under different feed lengths, so I treat this as a likely fixture artefact.

## 3. Core checklist

All 81 IDs are accounted for. "(C)" means the verdict rests on the frozen source rather than an observed action.

### Phone

| Group | Pass | Fail | N/O | N/A |
| --- | --- | --- | --- | --- |
| Flow | 01, 02, 03 (C), 04, 05, 06, 07 | | | |
| Keyboard | KEY-01, 04, 06 (C), 08 (C) | | KEY-07 | |
| Dialogs | DLG-01, 02 (C), 03 (C), 04, 07, 09 | | | DLG-05 |
| Controls | CTRL-03, 04, 05, 06, 07, 08 (C) | | | CTRL-02 |
| Lists | LIST-02, 03 (C), 06 | | LIST-05, 07 | LIST-01, 04 |
| Data | DATA-01, 04, 05, 06 | | | |
| Drag (C) | DRAG-01, 03, 05, 06 | | | |
| Pointer | PTR-04 | | PTR-03 | |
| Appearance | APPEAR-03, 09, 10 | **APPEAR-04, minor** | APPEAR-05, 11 | |
| Type | TYPE-02, 03, 05, 06, 07, 08 | | | |
| Copy | COPY-01, 02, 03, 04 | | | COPY-05 |
| Access | AX-01, 02, 04, 05 | | | |
| Start | START-02, 03, 04 (C), 05 (C), 06 | | START-01 | START-07 |
| Edit | EDIT-02, 05 (C) | | | |
| Window, toolbar, sidebar, settings | WIN-03, SET-01 | | | TOOL-06, SIDE-03, 04 |
| Response | | | RESP-01, 02, FOOT-02 | |
| **Total** | **61** | **1** | **10** | **9** |

Verdicts that needed judgment:

- **APPEAR-04, fail, minor.** The focused tab differs from its surroundings by 1.16:1. I rate it minor because every other focused control I saw has a clear 2dp outline. I count the defect once, here, and not again under KEY-04, because a visible cue does exist.
- **FLOW-01 and FLOW-02, pass with a defect noted.** On the phone in dark, Search Episodes holds focus on arrival. The field keeps the same bounds and nobody was typing elsewhere, so neither rule is broken as written. It still lowers the dark stability score.
- **KEY-08, pass from code.** Shortcuts are supplied to Android's own shortcuts panel, which is the platform's place for them. The panel was not opened.
- **DATA-06, pass.** The open editor returned after a real kill. Scroll position after a kill was not tested.
- **AX-01, pass for names, roles and states in the trees only.**

### Tablet and foldable differences

| ID | Phone | Tablet | Foldable |
| --- | --- | --- | --- |
| PTR-03 | N/O | Pass: hover and secondary click observed | Pass, same |
| SIDE-04 | N/A | Pass: the chosen row stays marked beside its detail | Pass, inner display |
| WIN-03 | Pass: portrait and landscape | Pass: full, portrait and a 388dp window | Pass: cover, flat, book and tabletop |
| FLOW-05 | Pass: landscape player | Pass: pane bars share a top edge | Pass |
| DATA-01 | Pass | Pass | Pass, including closing with a draft |
| All other IDs | As listed | Same verdict | Same verdict |
| **Totals** | 61 / 1 / 10 / 9 | 63 / 1 / 9 / 8 | 63 / 1 / 9 / 8 |

Totals are pass / fail / N/O / N/A.

### Android signals

| Signal | Phone | Tablet | Foldable | Evidence |
| --- | --- | --- | --- | --- |
| L1 Navigation | Native | Native | Native | Three labelled destinations in a bar or rail, with Up on inner screens |
| L2 Visual language | Native | Native | Native | Coherent Material 3 with its own blue. Expressive is optional and earns or loses nothing. |
| L3 Density, text, frame | Native | Native | Native | 48dp actions, 12sp minimum text, no essential text lost at 200%, clear of bars and keyboard |
| B1 System navigation | Native | Native | Native | Back leaves selection, sheets, details and Search in order. Predictive Back is enabled in the manifest but not observed. |
| B2 Preferences and access | Native | Native | Native | Light, dark, 200% text and system contrast all take effect |
| B3 System surfaces, lifecycle | Native | Native | Native | Draft survives a real kill. Share sheet, shortcuts and an in-context notification request are in code. |
| L4 Uses the window | n/a | Native | Native | Rail, two panes, bounded sheets and fields |
| B4 Input parity | n/a | Adapted | Adapted | Outline focus, hover, right-click, Ctrl+A and Ctrl+Z work. Tabs lack an outline, Undo drops focus on the rail, and no playback keys exist. |
| B5 Windowing, transfer | n/a | Native, partial | Native, partial | Resize kept the Playlist. Split screen and the caption bar are N/O. |
| B6 Connected displays | n/a | N/O | N/O | Not tested |
| L5 Fold-aware layout | n/a | n/a | Native | Split sits on the fold. Tabletop puts artwork above and controls below. |
| B7 Fold continuity | n/a | n/a | Native | Playback ran 0:40 → 1:06 → 1:18 → 1:39 through four postures. The podcast and draft were kept. |
| B8 Cover and inner | n/a | n/a | Native | The cover gets a real phone layout, including dark, 200% and Search |

## 4. Grades

### Phone

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 8.5 | Few, well separated roles that hold at 200%. Metadata can split "12:34 /" from "29:08". | `hierarchy`, `craft` |
| Hierarchy | 8.5 | Play now leads the Episode and the Current Entry is marked three ways. Library spends three heading lines before content. | `hierarchy` |
| Spacing & density | 8.5 | One 16dp edge throughout. Landscape leaves room for a single Episode row, and the 200% switch menu runs its items together. | `craft` |
| Color & contrast | 8.5 | Restrained blue and a properly retoned dark theme, all text above 5:1. The tab focus tint fails. | `accessibility` |
| Iconography | 8.2 | Clear filled and outlined pairs. Large skip arrows are heavier than the rest of the set, and the mini player's 15 and 30 are tiny. | `craft` |
| Consistency & polish | 8.4 | Stability 8.6. Sheets, rows and editors match. Stray focus and the tab cue are the visible exceptions. | `stability` |
| Clarity | 8.1 | Plain errors and useful empty states. The player does not tell a sighted listener which Episode is playing. | `feedback` |
| Platform fit | 8.7 | Looks 8.8, Behaves 8.6: (8.8 + 2 × 8.6) / 3 = 8.67 | `conventions` |
| Interaction & feedback | 8.4 | Undo, Redo, selection and draft recovery all demonstrated. Focus on arrival is inconsistent and timing is unproven. | `forgiveness`, `user-control` |
| **Overall** | **8.4** | A calm, dependable listening app held below Exemplary by the player's missing identity and small finish defects | |

**Stability:** light 9.2, dark 8.6, 200% text 9.2. The lowest, 8.6, is in the Strong band, so Consistency cannot exceed 8.9. It does not bind.

**Caps:** none active. A minor failure does not cap. The lowest category is Clarity at 8.1, which would allow 10.0, so it does not bind either.

### Tablet

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 8.6 | Titles and metadata stay on one line at 100%, and the detail measure is comfortable | `hierarchy`, `craft` |
| Hierarchy | 8.3 | Rail, directory and detail read in order. With few rows, the panes carry equal weight and leave a large quiet area. | `hierarchy` |
| Spacing & density | 8.0 | Bounded columns avoid stretching, but 110dp separates the panes and 86dp is unused at the right, while the fifth Episode is cut off by the player | `content-first` |
| Color & contrast | 8.5 | Same tokens. Selection is clear through tint plus an edge bar. | `accessibility` |
| Iconography | 8.2 | Same set. The smaller mini player glyphs look modest in a 1200dp bar. | `craft` |
| Consistency & polish | 8.5 | Stability 9.2. Transport does not move when Entries replaces artwork. Tab focus is the exception. | `stability` |
| Clarity | 8.2 | The directory and detail explain where you are. Now Playing still omits names despite ample room. | `feedback` |
| Platform fit | 8.5 | Looks 8.6, Behaves 8.5: (8.6 + 2 × 8.5) / 3 = 8.53 | `conventions` |
| Interaction & feedback | 8.2 | Hover, right-click, resize and shortcuts work. The right-click menu is short and Undo loses keyboard position. | `keyboard-efficiency` |
| **Overall** | **8.3** | A real tablet layout rather than a stretched phone, with room still to use and keyboard work to finish | |

**Stability:** light, dark and 200% text all 9.2. No band limit binds.

**Caps:** none active. The lowest category is Spacing at 8.0, which would allow 10.0.

**By layout:** landscape two-pane 8.3, portrait single pane 8.2, the 388dp window 8.4.

### Foldable

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 8.4 | Holds in every posture. The 420dp detail wraps more titles and metadata, especially at 200%. | `hierarchy`, `craft` |
| Hierarchy | 8.6 | Tabletop gives artwork and controls separate halves, and the directory stays useful beside the detail | `hierarchy` |
| Spacing & density | 8.5 | The directory narrows when flat to help titles, then follows the fold in book pose. Tabletop Library shows two and a half podcasts. | `adaptability` |
| Color & contrast | 8.5 | Same tokens, also checked in dark on the cover | `accessibility` |
| Iconography | 8.2 | Same set and the same weight differences | `craft` |
| Consistency & polish | 8.6 | Stability 9.2. Layout changes look planned in all four postures. | `stability` |
| Clarity | 8.2 | Context survives folding. Names remain absent from the player. | `feedback` |
| Platform fit | 8.9 | Looks 8.8, Behaves 8.9: (8.8 + 2 × 8.9) / 3 = 8.87 | `adaptability` |
| Interaction & feedback | 8.5 | Playback, draft, query and detail carry across displays. Same keyboard gaps as tablet. | `forgiveness` |
| **Overall** | **8.6** | The strongest target, because the fold decides the layout and nothing is lost in a transition | |

**Stability:** light, dark and 200% text all 9.2. No band limit binds. Physical hinge motion is N/O.

**Caps:** none active. The lowest score, 8.2, would allow 10.0.

**By layout:** cover 8.4, flat 8.5, book 8.6, tabletop player 8.9, tabletop browsing 8.3.

## 5. Ranked findings

Every finding is minor. Paths are under `podlist-grading/android-26/`.

| # | Target and evidence | Problem | Rule | Likely cause | Smallest fix |
| ---: | --- | --- | --- | --- | --- |
| 1 | All. `{phone,tablet,fold}/feedback/09-tab.png` | A focused Playlist tab is marked only by a tint at 1.16:1. Every other focused control I saw has an outline. The tint stays in the high contrast frame, `phone/feedback/07-contrast-requested.png`. | APPEAR-04 | `PlaylistTabs` in `PlaybackActions.kt` uses the stock Tab without `keyboardOutline()` | Add `keyboardOutline()` to each Tab, inset so the row does not clip it, and check text buttons and menu items for the same gap |
| 2 | Phone, dark. `phone/dark/21-f2-02-podcast.png` against `25-f2-06-podcast.png`. Also `sim/phone/dark/31` against `35`. | Opening the podcast puts focus in Search Episodes although nobody asked for it. The field looks active, its label sits 25dp higher, and no keyboard appears. On return it is unfocused. Light and 200% do not do this. | `user-control`, beside FLOW-02 | The pane hands focus to its first editor on a warm return. `PodcastSearchField` stops only the keyboard, as its own comment says. | Keep arrival focus off the field until a tap or Tab reaches it |
| 3 | Tablet and fold. `{tablet,fold}/feedback/04-undo.png` and `.xml` | After Ctrl+Z closes the new Playlist, focus lands on the Views rail item. The next Enter would leave Playlists. | `keyboard-efficiency` | The focused detail is removed and focus falls to the first control in the window | Return focus to the Playlists directory, as the create path already does for its tabs |
| 4 | All. `{phone,tablet,fold}/light` player frames, `sim/*/light/15-expanded.png` | The player shows artwork, time and Playlist, but not what is playing. With initials or shared show artwork, two Episodes look identical. The accessibility tree does carry the full name. | `feedback` | Owner decision, scored for effect only | Keep names off the player. Make the Episode and Entries actions easier to spot, since both already lead to the name. |
| 5 | All at 200%. `{phone,tablet,fold}/large/05a-switch-choices.png` | Playlist choices run together. "3 Entries" ends at the pixel where "Workshop" begins, so the pairs are hard to parse. Targets stay about 64dp high. | `craft`, beside TYPE-05 | Two-line content in a menu item with no vertical padding of its own | Add 8dp above and below each item's text |
| 6 | Tablet and fold. `{tablet,fold}/behaviour/11-right.png` | Right-click on an Episode offers three commands and leaves out Star, Mark Played and Download. In code, an Entry's right-click menu also lacks the Remove and Move commands in its ⋮ menu. | `discoverable-commands` | Two separate menus, in `EpisodeRow` and `EntryActions` | Build both from one command list |
| 7 | Tablet. `sim/tablet/light/31-podcast.png` | 196dp of width goes to the pane gap and right margin. Only four full Episodes fit above the player. | `content-first` | The 592dp detail limit inside equal panes | Use a narrower directory or put Entries or notes in the spare width |
| 8 | Phone. `sim/phone/light/11-queue.png`, `phone/large/31-f3-02-view.png`. Cover at 200% too. | Wrapping splits "12:34 /" from "29:08", and "22" from "min" | `craft` | `EpisodeRow` protects dates and "In progress" with fixed spaces, but not times or lengths | Use fixed spaces inside each time and length |
| 9 | All. `phone/feedback/08-normal-restored.xml`, `SubscriptionRefreshStatus.kt` | Redo can be tapped only while the snackbar is showing. Undo has a lasting button. | `forgiveness` | The model exposes `latestRedo` but no screen uses it | Offer Redo in an overflow menu when available |
| 10 | Phone landscape. `phone/behaviour/07-rotated.png` | One Episode row is visible between the header and the mini player | `content-first` | The full podcast header stays in a short window | Use the compact header already built for tabletop |
| 11 | All. `phone/large/23-f2-04-more.png` | The Episode menu repeats Download, which is already a labelled button on the page | `craft` | Shared menu | Drop Download from the menu on that page |
| 12 | All. `{phone,fold}/probes/02-f7-02-selected.png` | Rounded corners of the hidden player show below the selection bar | `craft` | The bar stops above the gesture area | Extend the bar's colour to the window edge |

**Implementation risk, not observed.** `SearchScreen` keeps the old rows and count on screen until the new query finishes, after a 150ms pause. A slow library could briefly show old results under new text. The fixture was too small to show it.

## 6. Highest-impact opportunity

| Target | Opportunity | What a better side-by-side would show |
| --- | --- | --- |
| Phone | Make it certain what is playing without adding names. Let Entries open on the clearly marked Current Entry, and settle focus on arrival. | Two Episodes from one show, both playing. A viewer can tell which is on with one obvious tap, and dark and light arrive in the same state. |
| Tablet | Use the spare width for the task, such as the active Playlist beside an Episode, with one complete command menu and full keyboard focus. | The same podcast page with more useful content in view, then Undo, right-click and Tab done without losing the working pane. |
| Foldable | Bring the tabletop player's clarity to tabletop browsing, where the top half holds a cut-off directory. | The current and proposed half-open Library, with more whole choices above the fold and Episode actions below. |

A 9.0 also needs evidence this set cannot give: a live TalkBack pass, timed response on hardware and a long real library with real artwork.
