# PodList for Android, round 29: Fable review

16 December 2026. Independent grade of the phone, tablet and foldable from the frozen `podlist-grading/android-29` evidence and UI_Guidelines `05ce726`.

## Calibration

Scored before opening any PodList image.

| Category | Things `02-project-headings` | BBEdit `30-settings-menus-and-shortcuts` |
| --- | ---: | ---: |
| Typography | 9.1 | 7.0 |
| Hierarchy | 9.0 | 6.6 |
| Spacing & density | 9.0 | 6.5 |
| Color & contrast | 8.3 | 6.8 |
| Iconography | 8.6 | 5.6 |
| Consistency & polish | 8.8 | 6.4 |
| Clarity | 8.3 | 7.2 |

## Result

| Target | Overall | Platform fit | Looks / Behaves | Coverage | Fails |
| --- | ---: | ---: | --- | ---: | --- |
| Phone | **7.4** | 8.0 | 7.7 / 8.1 | 47/71 (66%) | 1 minor |
| Tablet | **7.0** | 7.4 | 7.0 / 7.6 | 49/73 (67%) | 3 minor |
| Foldable | **7.3** | 7.9 | 7.6 / 8.1 | 49/73 (67%) | 3 minor |

No blocker or major check failed on the evidence available, so no category cap applies. The grades are held down by design quality: unclear identity in the player, specialist vocabulary, and a tablet layout that doesn't use its second pane well.

## Disclosure and method

- **Exposure:** automatic startup context included truncated project memories, a `git status` listing that showed `UI-GRADE.md` as modified, and commit subjects that mention earlier Android audits. I saw no PodList score or past finding. I did not open other reviews, past grades, issues or history. I read the example grades of other apps, as the brief asks.
- **Integrity:** all seven manifest digests match the brief, and every listed file and all 192 frozen source entries verified.
- **Images:** I opened 261 of the 729 PNGs: 117 phone, 67 tablet, 77 fold. Most were viewed as labelled, downscaled montages. The gear pair and the strip under the selection bar were checked at or near full resolution.
- **Trees alone:** target sizes, names, focus and movement were measured from all 543 phone, tablet and fold emulator trees, or from the listed sequences. Frames I didn't open count only towards those measurements.
- **Runtime choice:** `comparison.tsv` has 93 anchors, none missing and none over 2dp. The index has no fallback rows, so simulator frames were used for settled 100% content and emulator frames for everything else.

## Frame

- **Task:** find Episodes through Views or Library, build Playlists, and control playback.
- **Targets:** Pixel 7 (411 × 914dp), Pixel Tablet (1280 × 800dp), and Pixel 9 Pro Fold (852 × 883dp inner, 443 × 994dp cover). The fold sizes are pixels divided by 390dpi.
- **Era:** current build, target API 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. Emulators ran Android 16 API 36 and the simulator ran Android 17 API 37. Debug APK 0.1.0, SHA-256 `259ea12a…51b6`.
- **Posture and audience:** frequent, short, one-handed phone sessions, plus longer organising sessions on large screens. Listeners who manage a queue on purpose.
- **Nearest exemplars:** Google Calendar and Solid Explorer for list-detail, BuzzKill for settings and plain Material density.
- **Character:** quiet, text-led Material 3 with one blue.
- **Owner decisions respected:** Views, Playlists and Library as the three destinations; View terminology; `#2B50C8`; players led by Artwork without visible podcast or Episode names. I score their effects and propose changes only within them.

## Flows

| Flow | Phone | Tablet | Fold |
| --- | --- | --- | --- |
| F1 play from a Playlist | Works. The tapped control moves 0dp as it becomes Pause | Same | Same. Later rows drop by 34dp |
| F2 podcast, Episode, menu, Add | Works. Search Episodes arrives focused in dark | Works. Context stays beside the detail | Works |
| F3 View and Add | Works | Works | Works |
| F4 Now Playing, Sleep, Entries | Works at 100% and 200% | Side by side | Side by side, or split at the fold |
| F5 Search | Query and result survive Back | Same | Query restored on the cover |
| F6 draft across a window change | "Weekend" kept, caret returned | Kept | Kept closed, reopened and after background |
| F7 selection, Ctrl+A | 5 selected, Select none offered | Same | Same |
| F8 Playlist tabs | Works | Works | Works |
| F9 process death | PID 12594 → 12836, "Outdoors" restored | 12673 → 12934, restored | 14619 → 14826, restored |
| F10 validation, Undo, Redo | Works by keyboard and toolbar | Works | Works |

## Measurements

**Contrast, sampled from rendered pixels unless marked computed**

| Pair | Light | Dark |
| --- | ---: | ---: |
| Body text on surface | 16.27 | 14.35 |
| Secondary text on surface | 8.86 | 10.89 |
| Blue text and icons on surface | 6.46 | 10.93 |
| Label on the filled Play button | 6.81 | 7.70 |
| Secondary text on the selected row | 7.24 | 5.46 |
| Selection bar action on its tint | 5.28 | not captured |
| Validation error | 6.13 | not captured |
| Snackbar action | 7.71 | not captured |
| Field outline and unplayed track (computed, light also sampled) | 4.25 | 5.83 |
| Tab focus ring against fill | 5.55 | 8.98 |

The lowest text pair is 5.28:1 in light and 5.46:1 in dark. The lowest meaningful graphics are the player's slider track at 4.07 (computed) and the unplayed track on a selected row at 4.39, taken from its solid centre pixel. Disabled Create Playlist is 1.80 and exempt. The light tonal play button has only 1.05:1 between its circle and the mini player, but its icon is 13.24:1.

**System contrast:** on all three targets the focus ring changes from `#2B50C8` to `#002781` with high contrast on and returns when it's off. Only light was captured.

**Targets:** 9,209 clickable nodes across 543 trees. Every one below 48dp is cut by a scroll edge or the player, so there are **no real size misses**. The smallest unclipped target is 48 × 48dp.

**Names:** six clickable nodes had no name. Five are slivers clipped to 7–11dp tall. The sixth is an Episode row in `fold/editing/10-f5-01-search` whose content sits behind the keyboard. All six are clipped nodes, so there are **no unnamed actions**.

**Movement:** the row control tapped in F1 and the mini player's control both move 0dp on every target. Row text moves when Current Entry appears: later rows move 13dp on phone, 5dp on tablet and 34dp on fold. Select mode shifts titles 32dp sideways. Each of these follows directly from the person's action.

**Hinge:** the fold is at 1038px. In the four tabletop frames, no node crosses it. In book posture only the page title's empty width and the thin playback track cross it. In `behaviour/03-0-book` Artwork ends at 999px and the controls start at 1078px.

**Playback continuity:** Position kept advancing on phone (0:27 → 0:34 → 0:42) and on fold (0:29 → 0:43 → 1:10 → 1:23 → 1:45 through book, tabletop, closed and flat).

## Cross-screen inventory

| Moment | What appears |
| --- | --- |
| Success | Snackbar that names the object: "Created Playlist “Outdoors”" |
| Error | Red outline with text under the field. Create stays in place, disabled |
| Waiting question | Bottom sheet with one clear action, or a trailing pair in Add |
| Undo | Snackbar action, then a toolbar icon. Ctrl+Z and Ctrl+Shift+Z |
| Empty state | A sentence plus a tonal button on full pages |
| Blocking notice | None seen |
| Main action | Bottom trailing in editors and sheets |
| Examples and help | Getting started card, and Help in Settings |

**Mismatches**

1. Full-page empty states have a button. The large-screen previews of the same states don't.
2. The Playlist preview rows have Play. The Views and Library preview rows have no actions, duration or state.
3. The gear means app Settings in the directory and Subscription settings in the detail beside it.
4. The app bar, editor footer and selection bar tint a fixed column on tablet, but the full pane on fold and phone.
5. The same Episode is 37:20 long in some frames and 45:12 in others.

## Checklist

P = pass, F = fail (minor), N/O = not observed, N/A = not applicable. "C" marks a pass that rests on source or tests rather than an observed run.

| ID | Phone | Tablet | Fold | Evidence or reason |
| --- | --- | --- | --- | --- |
| FLOW-01 | P | P | P | Movement section. Only person-caused shifts |
| FLOW-02 | P | P | P | Typing focus held in F5, F6 and F10 |
| FLOW-03 | P | P | P | C. Late Search queries are cancelled and only replace results, `SearchScreen.kt` |
| FLOW-04 | P | P | P | Errors, Undo and Redo visible above the keyboard and gesture bar |
| FLOW-05 | N/A | P | P | Pane titles share a top edge |
| FLOW-06 | P | P | P | No heading without content |
| FLOW-07 | P | P | P | Commit actions bottom trailing |
| KEY-01 | N/O | N/O | N/O | Tab, Enter and shortcuts ran. The whole task by keyboard didn't |
| KEY-04 | P | P | P | Focus order and ring, `feedback/09`–`13`. New editors focus Name |
| KEY-06 | P | P | P | C. Ctrl+A, Ctrl+Z, Ctrl+Shift+Z use plain letters |
| KEY-07 | N/O | N/O | N/O | Paging keys not tried |
| KEY-08 | P | P | P | Help → Keyboard shortcuts, `feedback/17` |
| DLG-01 | P | P | P | Routine changes use snackbars |
| DLG-02 | N/O | N/O | N/O | No alert captured |
| DLG-03 | N/O | N/O | N/O | No alert captured |
| DLG-04 | N/O | N/O | N/O | No alert captured |
| DLG-05 | N/O | N/O | N/O | No alert captured |
| DLG-07 | P | P | P | Sheets never combine Cancel, Done and Back |
| DLG-09 | P | P | P | Menus open from their button or the pointer |
| CTRL-02 | N/A | N/A | N/A | No checkbox hierarchy |
| CTRL-03 | P | P | P | Labels float and remain |
| CTRL-04 | P | P | P | Duplicate name caught inline |
| CTRL-05 | N/O | N/O | N/O | Pressed state not captured |
| CTRL-06 | P | P | P | Main actions are outside the menus |
| CTRL-07 | P | P | P | "Search the Library", "Search Episodes" |
| CTRL-08 | N/O | N/O | N/O | No long download or refresh captured |
| LIST-01 | N/A | N/A | N/A | Feed lists, not columns |
| LIST-02 | P | P | P | Lists have headings |
| LIST-03 | N/A | N/A | N/A | No column sorting |
| LIST-04 | N/A | N/A | N/A | No dense columns |
| LIST-05 | N/O | N/O | N/O | Show podcast details not expanded |
| LIST-06 | P | P | P | Destination, directory row, Current Entry and radio choice |
| LIST-07 | N/O | N/O | N/O | Arrow keys in lists not tried |
| DATA-01 | P | P | P | F6 and F9 |
| DATA-04 | P | P | P | F10 and `supplement` |
| DATA-05 | P | P | P | Undo returns to the directory. Redo opens the Playlist |
| DATA-06 | P | P | P | Editor and Destination restored after F9 |
| DRAG-01 | N/O | N/O | N/O | Handles and Move up / Move down seen. No drag run |
| DRAG-03 | N/O | N/O | N/O | No drag run |
| DRAG-05 | N/O | N/O | N/O | No drag run |
| DRAG-06 | N/O | N/O | N/O | No drag run |
| PTR-03 | N/O | N/O | N/O | Pointer shape not captured |
| PTR-04 | P | P | P | Tooltip on focus, `feedback/04` |
| APPEAR-03 | P | P | P | Light pixels changed and returned. Dark rests on source |
| APPEAR-04 | P | P | P | Contrast table |
| APPEAR-05 | N/O | N/O | N/O | Remove animations not tested |
| APPEAR-09 | P | **F** | **F** | Minor. Two identical gears on one screen with different meanings |
| APPEAR-10 | P | P | P | Controls distinct from content |
| APPEAR-11 | **F** | **F** | **F** | Minor. 37:20 and 45:12 for one Episode. Phone also keeps a stale app bar tint |
| TYPE-02 | P | P | P | Roboto, Regular to SemiBold |
| TYPE-03 | P | P | P | Smallest style is 12sp |
| TYPE-05 | P | P | P | 200% reflows without losing a control |
| TYPE-06 | N/O | N/O | N/O | Fixture notes are too short to measure |
| TYPE-07 | P | P | P | No all-caps text |
| TYPE-08 | P | P | P | Curly quotes, en dashes and true minus |
| COPY-01 | P | P | P | Specific verbs |
| COPY-02 | P | P | P | "There’s already a Playlist called “Default”." |
| COPY-03 | P | **F** | **F** | Minor. Preview empty states name a step without offering it |
| COPY-04 | P | P | P | Sentence case, with product nouns capitalised |
| COPY-05 | N/A | N/A | N/A | No generated content |
| AX-01 | P | P | P | Trees and the six device tests. No live TalkBack |
| AX-02 | P | P | P | Text, bar, checkbox and ring accompany color |
| AX-04 | P | P | P | Buttons or menu commands duplicate gestures |
| AX-05 | P | P | P | Nothing starts playing by itself |
| START-01 | N/O | N/O | N/O | Launch not timed |
| START-02 | P | P | P | Hide works. The guide is reachable from Settings |
| START-03 | P | P | P | Guide names the next real task |
| START-04 | P | P | P | No prompt at launch |
| START-05 | N/O | N/O | N/O | Notification rationale exists in source only |
| START-06 | P | P | P | "Start on this device" needs no account |
| START-07 | N/A | N/A | N/A | No account creation |
| EDIT-02 | N/O | N/O | N/O | Clipboard commands not tried |
| EDIT-05 | N/O | N/O | N/O | Copy not tried |
| WIN-03 | P | P | P | Rotation, freeform window, every posture and the cover |
| TOOL-06 | N/A | N/A | N/A | No toolbar people can hide |
| SIDE-03 | N/A | N/A | N/A | No pane people can hide |
| SIDE-04 | N/A | P | P | Selected row persists through Episode drill-in |
| SET-01 | P | P | P | App, Playlist and Subscription settings are separate |
| RESP-01 | N/O | N/O | N/O | Needs timed runs |
| RESP-02 | N/O | N/O | N/O | Needs timed runs |
| FOOT-02 | N/O | N/O | N/O | Needs timed runs |

| Target | Pass | Fail | N/O | N/A | Coverage |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phone | 46 | 1 | 24 | 10 | 47/71 (66%) |
| Tablet | 46 | 3 | 24 | 8 | 49/73 (67%) |
| Foldable | 46 | 3 | 24 | 8 | 49/73 (67%) |

## Android signals

| Signal | Phone | Tablet | Fold |
| --- | --- | --- | --- |
| L1 Navigation | Native. Bottom bar, or rail in landscape | Native. Rail | Native. Rail inside, bar on the cover |
| L2 Visual language | Native. Plain Material 3 | Adapted. Tinted boxes float in the detail pane | Native |
| L3 Density, text, system frame | Native. 48dp targets, 200% text, clear of system bars | Native | Native |
| L4 Uses the window | – | Adapted. Real list-detail, but a 592dp column and a reduced preview | Native. 328dp directory and a full detail pane |
| L5 Fold-aware layout | – | – | Native. Panes and player split at the hinge |
| B1 System Back | Native. History correct. Predictive animation unseen | Native, same limit | Native, same limit |
| B2 Preferences and access | Native. Names, scale, System theme, contrast. No live TalkBack | Native, same limit | Native, same limit |
| B3 Surfaces and lifecycle | Native. Process death observed. Sharesheet, shortcuts and permission timing are source only | Native, same limit | Native, same limit |
| B4 Input parity | – | Adapted. Focus, hover, right-click and tooltips work. Only three app shortcuts, none for playback | Adapted, same |
| B5 Windowing and transfer | – | Adapted. Freeform kept the Playlist. Split screen and dropping a file are unseen | Adapted. Resizing by posture observed |
| B6 Connected displays | – | N/O | N/O |
| B7 Fold continuity | – | – | Native. Draft, query, page and playback carried |
| B8 Cover and inner displays | – | – | Native. Cover works in light, dark and 200% |

## Grade: phone

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 7.6 | Four clear levels that hold at 200%. Metadata breaks badly: "12:34 /⏎29:08", "22⏎min", and lines ending in "·" |
| Hierarchy | 7.4 | The Current Entry and Play now stand out. Library spends three stacked labels before its first podcast |
| Spacing & density | 7.3 | Even rhythm and good reach. In landscape the Podcast page shows one Episode row (`behaviour/07-rotated`) |
| Color & contrast | 8.2 | High measured contrast, restrained blue, and a dark theme toned on its own |
| Iconography | 7.4 | Consistent weight, with labels on main actions. The funnel for Views and the row icons need learning |
| Consistency & polish | 7.5 | Stability 8.0. Stale app bar tint, changing duration, and a rounded strip under the selection bar |
| Clarity | 6.9 | Good sentences and errors. The player doesn't say what is playing, and "Clear on Played", "Keeps Entries" and "Grouped by Download Rule" need learning |
| Platform fit | 8.0 | (7.7 + 2 × 8.1) ÷ 3 |
| Interaction & feedback | 7.9 | Precise Undo and Redo, draft recovery and inline validation. Playback controls disappear while selecting |
| **Overall** | **7.4** | |

**Stability:** light 8.1, dark 7.6, 200% 7.9. Dark loses points for Search Episodes taking focus on arrival.
**Limit:** Clarity at 6.9 allows up to 8.9, so it doesn't bind. The Overall reflects solid behaviour with ordinary visual distinction and weak identity during the main task.

## Grade: tablet

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 7.6 | Same scale, fewer wraps. 200% stays in two panes |
| Hierarchy | 6.9 | The selected row anchors the directory, but two equal toolbars compete and the preview looks like a page without being one |
| Spacing & density | 6.7 | The 592dp column leaves about 86dp empty on each side. There is no pane boundary, and 122dp separates the directory from the detail text |
| Color & contrast | 8.0 | Same strong values. Tints draw attention to the column edges |
| Iconography | 6.8 | Two gears and two ⋮ buttons in one row, with different scopes |
| Consistency & polish | 7.2 | Stability 8.0. The app bar, footer and selection bar become boxes inside the pane |
| Clarity | 6.7 | Preview empty states lack their action, and ambiguous gears add to the phone's vocabulary and identity costs |
| Platform fit | 7.4 | (7.0 + 2 × 7.6) ÷ 3 |
| Interaction & feedback | 7.7 | Hover, right-click at the pointer, focus and Undo all work. Larger panes offer fewer row actions |
| **Overall** | **7.0** | |

**Stability:** light 8.1, dark 8.0, 200% 8.0.
**Limit:** the lowest category, 6.7, allows up to 8.7. The Overall is lower because spacing, hierarchy and clarity are weak in the same place, the detail pane.

## Grade: foldable

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 7.4 | The narrower detail wraps more metadata, and 200% directories run to three lines a row |
| Hierarchy | 7.3 | Directory and detail are well balanced. The toolbars sit closer together than on tablet |
| Spacing & density | 7.3 | The detail fills its pane and tinted bars reach the edge. Tabletop shows about three rows on each half |
| Color & contrast | 8.1 | Same palette. The cover in dark is equally legible |
| Iconography | 6.8 | The same double gear and double ⋮, closer together |
| Consistency & polish | 7.4 | Stability 8.0. Posture changes keep the page, but the duration and the strip under the selection bar recur |
| Clarity | 6.8 | Same preview, vocabulary and identity costs |
| Platform fit | 7.9 | (7.6 + 2 × 8.1) ÷ 3 |
| Interaction & feedback | 8.0 | Draft, query, page and playback all cross book, tabletop, closed and flat |
| **Overall** | **7.3** | |

**Stability:** light 8.1, dark 8.0, 200% 7.9, posture changes 8.1.
**Cover:** a true phone layout, comparable to the phone grade.
**Book:** panes move to the hinge and the directory widens with them.
**Tabletop:** the player is the best layout in the set, with Artwork above and controls below. Browsing is usable but tight.
**Limit:** the lowest category, 6.8, allows up to 8.8. The Overall sits above tablet because the detail pane fits its content and the fold is handled well.

## Findings

All are minor by checklist severity. They are ranked by effect on the main task.

1. **The players don't show which Episode is playing when Artwork is a placeholder.** Design cost, all targets.
   - **Evidence:** `sim/*/light/15-expanded`, and the mini player in `sim/phone/light/11-queue`.
   - **Problem:** the tile shows the podcast's initials. Default holds two Deep Field Episodes, and both give the same blue "DF". Screen readers hear the names, but sighted people don't see them.
   - **Principle:** clarity. This is an effect of the owner's choice, not a checklist failure.
   - **Cause:** `ArtworkImage` receives only the podcast name as its placeholder title.
   - **Fix within the decision:** vary the placeholder by Episode, for example with the date or the Entry's place, "1 of 4". Now Playing already shows the date in "Episode · Nov 5".
2. **Tablet and fold previews offer less than a phone row.** Tablet and fold.
   - **Evidence:** `sim/tablet/light/30-library`, `sim/fold/setup/03-first`, `fold/feedback/04-undo`, `fold/probes/20b-hide`, `tablet/probes/21-empty-library`.
   - **Problem:** Views and Library previews omit duration, state, Add and Play. Empty previews say "Find Episodes and add them here" or "Subscribe to podcasts" with no button. The empty Library leaves the pane blank.
   - **Checklist:** COPY-03.
   - **Cause:** `DirectoryPreview.kt` uses `NameRow` and an `EmptyState` without an action.
   - **Smallest fix:** pass the existing action to `EmptyState`. Then use the normal Episode row.
3. **Two identical gears open different settings on the same screen.** Tablet and fold.
   - **Evidence:** `sim/tablet/light/31-podcast`, `sim/fold/light/31-podcast`.
   - **Problem:** the Library gear opens Settings and the podcast's gear opens Subscription settings. Two ⋮ buttons repeat the pattern.
   - **Checklist:** APPEAR-09.
   - **Cause:** each phone toolbar is placed unchanged in its own pane.
   - **Smallest fix:** in two panes, move Subscription settings into the podcast's ⋮ menu or use a different icon.
4. **Tinted surfaces float inside the tablet's detail pane.** Tablet.
   - **Evidence:** `tablet/probes/05-scrolled`, `tablet/editing/23-f6-02-draft`, `tablet/probes/03-f7-03-ctrl-a`.
   - **Problem:** hard-edged bars 592dp wide sit in a pane of about 764dp.
   - **Principle:** spacing and polish. Signal L2 and L4.
   - **Cause:** `DetailColumn` limits the whole `Scaffold`, not only its content.
   - **Smallest fix:** let the bars fill the pane and limit the content inside them.
5. **An Episode's duration changes.** All targets.
   - **Evidence:** 37:20 in `fold/behaviour/09-tab` and 45:12 in `fold/probes/01b-half-open`. Phone and tablet show the same change.
   - **Checklist:** APPEAR-11.
   - **Cause:** confirmed in source. `LocalMediaDuration` overrides the feed value only for the Episode loaded in the player, so the feed value returns after a relaunch. The shared fixture MP3 exaggerates the gap, but real feeds can also be wrong.
   - **Smallest fix:** save the measured duration with the Episode on this device.
6. **The landscape phone Podcast page shows one Episode.** Phone.
   - **Evidence:** `phone/behaviour/07-rotated`. The first row starts 254dp down a 411dp window, and the player starts at 315dp.
   - **Principle:** density. Nothing is clipped, so WIN-03 passes.
   - **Cause:** the author, details link and full search field stay expanded.
   - **Smallest fix:** reuse the compact tabletop header, which moves Search into the toolbar.
7. **Playback controls disappear while selecting.** All targets.
   - **Evidence:** `*/probes/02-f7-02-selected`.
   - **Problem:** Pause isn't visible in the app during selection, and the empty player sheet still shows as a rounded strip about 24dp high on phone.
   - **Cause:** `PlayerContainer` hides the mini player for contextual modes but keeps its sheet surface.
   - **Smallest fix:** hide the sheet surface. On tablet and fold, keep the mini player beside the selection bar.
8. **Search Episodes takes focus on arrival in dark.** Phone.
   - **Evidence:** `sim/phone/dark/31-podcast` and `phone/dark/21-f2-02-podcast`. The simulator tree reports touch mode with the field focused. Light, 200%, tablet and fold arrivals aren't focused.
   - **Problem:** a heavy blue outline draws the eye, and a screen reader could land there. The keyboard stays closed.
   - **Cause:** likely default focus during the pane change. A test comment says a warm pane can do this, and the test covers only the keyboard. I can't explain why it appears only in dark.
   - **Smallest fix:** allow the field to take focus only after a tap or keyboard navigation.
9. **The app bar keeps its scrolled tint after rotating back.** Phone.
   - **Evidence:** `#FAF8FF` in `phone/editing/23-f6-02-draft`, then `#EFEDF7` in `25-f6-04-restored` and `26-f6-05-reopen`, with nothing scrolled.
   - **Cause:** likely a saved scroll offset from landscape.
   - **Smallest fix:** reset the offset when the content is at the top.
10. **Metadata breaks in the wrong places.** All targets, worst on fold and at 200%.
    - **Evidence:** `fold/probes/11b-cover-large`, `sim/fold/light/41-view`, `fold/large/31-f3-02-view`.
    - **Principle:** typography.
    - **Cause:** only "In progress" uses a non-breaking space in `EpisodeRow`.
    - **Smallest fix:** keep "12:34 / 29:08" and "22 min" together, and attach each "·" to the part after it.

**Preferences, not defects:** the Add sheet opens at the bottom centre of a tablet, far from its row. "Search the Library" is both title and label. Download appears on the Episode page and again in its menu.

**Set aside:** the highlighted Settings row in simulator dark doesn't appear on the phone emulator, so I treat it as a simulator artefact. Repeated text in the fold cover's Search comes from the script appending to a restored query.

## Implementation notes

These are risks read from the source, not observed slowness.

- **Good:** playback ticks use a separate flow from the main playback state, lists have stable keys, Search waits 150ms and cancels old queries, and database reads run off the main thread.
- **Risk:** each library revision reloads the open page's `ScreenData`. A 15-Episode fixture can't show how this scales.
- **Tests:** 106 local tests passed. The hinge, resize and list-detail assertions check real bounds. Six device tests passed on each target. On phone, the first attempt had four failures of six, which the brief attributes to a system dialog.

## Highest-impact opportunity

- **Phone: make the player recognisable without names.** Give each Episode its own placeholder and show its place in the Playlist. *A better side-by-side* would show two Deep Field Episodes in the mini player, and a person could tell them apart at a glance.
- **Tablet: make the second pane the real page.** Replace the preview and its Open button with the actual Playlist, View or latest list, with full rows and bars that fill the pane. *A better side-by-side* beside Google Calendar would show the same context and actions in both panes, with no floating boxes.
- **Foldable: use one toolbar per scope.** Keep app-level actions on the directory and fold detail-level settings into one menu. In tabletop, spend the saved height on rows. *A better side-by-side* would show only one gear and at least one more full Episode below the hinge.

## Evidence gaps

- No timed evidence: RESP-01, RESP-02, FOOT-02 and launch speed.
- No physical device: hinge feel, real performance and release size.
- No live TalkBack or Switch Access, and no test of Remove animations.
- No drag, pressed state, alert, long download, clipboard or full keyboard-only run.
- High contrast was captured only in light.
- Split screen, connected displays, the Sharesheet, notification prompt and predictive Back animation were not seen.
- The fixture has placeholder Artwork, short notes, no chapters seen and few rows. Real Artwork would soften finding 1.

## Next step

Fix finding 2 first. It improves two targets, reuses existing rows and actions, and leads directly to the tablet opportunity.
