# PodList Android, round 25: Fable 5.2

Reviewer: Claude Fable 5.2. Method: UI_Guidelines `05ce726`, full audit. Evidence: frozen `podlist-grading/android-25`. Paths below are relative to that folder, and source paths to `frozen/apps/android/app/src/main/kotlin/app/podlist/`.

| Target | Overall | Platform fit | Coverage | Checklist failures |
| --- | ---: | ---: | ---: | --- |
| Phone | **8.2** | 8.4 | 81.2% | FLOW-07 (minor) |
| Tablet | **7.9** | 8.1 | 83.1% | FLOW-07 (minor) |
| Foldable | **8.3** | 8.6 | 83.1% | FLOW-07 (minor) |

No blocker or major check failed. The most useful fix is shared by all three: Search wastes 72–152 dp above the keyboard.

## Calibration

Scored before opening PodList.

| Image | Type | Hierarchy | Spacing | Color | Icons | Consistency | Clarity |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Things `02-project-headings` | 9.0 | 9.1 | 9.0 | 8.6 | 8.6 | 8.7 | 8.7 |
| BBEdit `30-settings-menus-and-shortcuts` | 7.4 | 7.2 | 7.1 | 7.4 | 6.2 | 6.9 | 7.6 |

## Frame

- **Task:** find an Episode through a View or the Library, put it in a Playlist, and control playback.
- **Build:** debug 0.1.0, APK SHA-256 `d01aa922…e1ce7`, target API 37. Platform behaviour was judged on API 36 emulators and settled visuals on API 37 APKsim.
- **Layouts:** phone portrait and landscape; tablet landscape, portrait and a 388 × 690 dp freeform window; fold flat, book, tabletop and cover.
- **Owner decisions respected:** three destinations, "View", PodList blue, and players that show artwork without visible names. The name-free player costs sighted people some identification when artwork is generic. Its accessible name does carry the podcast and Episode.
- **Integrity:** all four manifest digests match the brief and every listed file verified.
- **Runtime choice:** phone light F4 uses the emulator fallback, because the Collapse control differs by 24 dp. Other anchors differ by 0.41 dp or less.

### Images inspected

I opened 207 actual PNGs, mostly as contact sheets, with crops where detail mattered. The remaining states were checked through XML only.

| Target | Count | Frames opened |
| --- | ---: | --- |
| Phone | 87 | `setup` 01–03; `sim/phone/light` 00, 10–12, 30–33, 36, 41, 42, 50; `sim/phone/dark` 11, 12, 15, 16, 18, 30–32, 36, 40, 41, 50; `player` 01–03, 05, 05a, 07; `light` 21, 37; `dark` 21, 21a, 21b; `large` 02, 03, 05, 10, 12, 13, 20–22, 26, 31, 33; `editing` 03, 06, 10–13, 22–24, 26; `feedback` 01–07 including 04b, 09, 11; `probes` 02, 03, 05, 08, 09, 20–22, 24; `behaviour` 02–04, 07–10; `lifecycle` 03 |
| Tablet | 72 | `sim/tablet/light` 00, 11, 12, 15, 16, 31, 32, 36, 41, 50; `sim/tablet/dark` 11, 15, 32, 41; `large` 02, 03, 05, 10, 12, 20–22, 26, 28, 31, 33; `editing` 02, 03, 06, 10–13, 21–26; `probes` 01–03, 05, 08, 09, 11, 12, 20–22, 24; `feedback` 01, 03, 04b, 05, 07, 10; `behaviour` 02–04, 07–11 (both 11s); `player` 02, 03, 05, 05a; `lifecycle` 02, 03 |
| Foldable | 48 | `sim/fold/light` 00, 11, 15, 31, 32, 36, 41, 50; `sim/fold/dark` 11, 15, 18, 31; `behaviour` 02, all four 03 and four 07 postures, 06 (flat), 11-right; `probes` 01b, 02, 03, 05a, 05b, 11, 12, 20; `editing` 06, 10, 11, 23, 24; `large` 02, 10, 12, 21, 22, 26, 31, 33; `feedback` 01, 03, 04b, 07 |

Emulator dark frames for tablet and fold were checked by tree and by sampled pixels, not viewed whole. Comparison images opened: Google Calendar tablet `02` and fold `01`, Google Keep fold `01`, YouTube tabletop `04` and BuzzKill phone `01`.

## Flows

| Flow | Outcome on all three targets unless stated |
| --- | --- |
| F1 Playlist to playback | Works. The tapped Entry gains "Current Entry" and a progress line, so its Play button moves 16.3 dp on phone, 12.5 on tablet and 16.4 on fold. Lower rows move up to 33.6 dp on fold. The person caused this, and a repeated tap still lands. |
| F2 Podcast, Episode, menu, Add | Returning from the Episode menu, Back and dismissing Add moved no shared label beyond 2 dp. |
| F3 View, Add, Back | No shared label moved beyond 2 dp. |
| F4 Player, Sleep, Entries | Controls returned to the same positions in light, dark and 200% text. |
| F5 Search | Results and return work. The area above the keyboard is wasted (finding 1). |
| F6 Draft across a window change | "Weekend" survived rotation and fold closing. **The kill did not happen:** process IDs 4744, 4996 and 5025 were still alive, so this proves background and reopen only. |
| F9 Process death | Real. Process IDs went 11607 → none → 11837 (phone), 11916 → none → 12126 (tablet) and 13654 → none → 13870 (fold). "Outdoors" was restored. |
| F10 Validate, submit, Undo, Redo, contrast | Inline duplicate error, correction, Enter, Ctrl+Z and Ctrl+Shift+Z all worked. The contrast change is visible in the pixels. On tablet and fold, focus jumps to the rail after submit (finding 2). |
| Playback through transitions | Phone rotation 0:24 → 0:30 → 0:36. Tablet 0:24 → 0:30 → 0:37. Fold 0:25 → 0:37 → 1:02 → 1:13 → 1:32 through book, tabletop, closed and flat. |

Posture and window changes were confirmed rather than assumed. `fold/matrix.log` records `HALF_OPENED`, `CLOSED` and `OPENED`, and image sizes change to match. `tablet/probes.log` records `mode=freeform` at 388 × 690 dp.

## Measurements

| Measure | Phone | Tablet | Foldable |
| --- | --- | --- | --- |
| End of Search results | y 1118 px | y 720 px | y 1196 px |
| Top of keyboard | y ≈1517 px | y ≈864 px | y ≈1372 px |
| **Blank band between them** | **≈152 dp** | **≈72 dp** | **≈72 dp** |
| Share of the space below the results count that is lost | 46% | 34% | 23% |
| Clickable nodes under 48 dp | None real | None real | None real |

- **Targets:** every undersized node was a row or button clipped by a scroll edge, or the 32 × 48 dp sheet drag handle, which has other ways out.
- **Unnamed actions:** none confirmed. The six unnamed clickable nodes were rows clipped at a scroll edge, with their labels out of view.
- **Book fold:** the hinge is at x = 1038 px. The list pane ends and the detail begins there. The nearest player control starts at 1078.
- **Tabletop fold:** the split is at y = 1038 px. The detail app bar's buttons start at 1057.

| Contrast on rendered pixels | Light | Dark |
| --- | ---: | ---: |
| Titles | 16.27 | 14.35 |
| Secondary text | 8.86 | 10.89 |
| Secondary text on the selected row | 7.24 | 5.46 |
| Links and selected tab | 6.46 | 10.93 |
| Selection bar labels | 5.28 | not measured |
| Field error | 6.13 | not measured |
| Snackbar text / Undo | 11.60 / 7.71 | not measured |
| Progress track against the page | 4.25 | not measured |
| **Progress fill against its track** | **1.52** | **1.88** |

The last row is calculated from the role colours. The fill is separated by a gap and the text gives exact values, so it isn't an APPEAR-04 failure. It does weaken the graphic.

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples/help |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Playlists and New Playlist | Snackbar, "Created Playlist “Outdoors”" | Under the field | None | Snackbar, then top bar | "No Entries…" with Find Episodes | None | Trailing, **directly under the field** | None |
| New View | Snackbar (code) | Under the field (code) | None | Same | Match count | None | Trailing, **bottom bar** | "Your conditions are kept…" |
| Library and Podcast | Snackbar (code) | Inline (code) | Second tap confirms Unsubscribe (code) | Same | "No Subscriptions yet" with Add podcasts | None | Row Play and Add | None |
| Add to a Playlist | Snackbar (code) | N/O | Choice of Playlist | N/O | N/A | Sheet | Trailing, bottom | None |
| Views | N/O | N/O | None | Same | Getting started card | None | + in the top bar | Card can be hidden; Settings keeps it |
| Player | N/O | Retry state (code) | Sleep sheet | Top bar | N/A | Sheet | Centred Play | None |

**Mismatches**

1. The two creation forms put their main action in different regions.
2. New View disables the navigation rail. New Playlist leaves it active.
3. During tablet and fold selection, the rail is disabled but the directory pane, its Search, + and Settings stay active.
4. Search Episodes arrives focused in the phone's dark run but not in light.

## Checklist

The table accounts for all 81 core IDs. **P** = pass, **F** = fail, **N/O** = not observed, **N/A** = not applicable. Unless noted, tablet and fold match the phone.

| IDs | Phone | Tablet and fold difference | Basis |
| --- | --- | --- | --- |
| FLOW-01, 02, 04, 06 | P | Same; FLOW-02 has a weakness after submit (finding 2) | Paired settled frames in three appearances |
| FLOW-03 | P (code) | Same | Search cancels superseded queries; drafts clear only if unchanged |
| FLOW-05 | N/A | **P** | List and detail panes share a top edge |
| **FLOW-07** | **F, minor** | **F, minor** | New Playlist and New View differ |
| KEY-01, 07 | N/O | Same | Only Tab, Shift+Tab, Enter and Ctrl shortcuts were run |
| KEY-04, 06, 08 | P | Same | Visible ring; keycode shortcuts; Android's shortcut panel (code) |
| DLG-01, 02, 03, 07, 09 | P | Same | Snackbars for routine work; 01–03 from code; menus open at their source |
| DLG-04, 05 | N/A | Same | No destructive dialog found |
| CTRL-02 | N/A | Same | No checkbox hierarchy seen |
| CTRL-03, 04, 05, 06, 07, 08 | P | Same | 05 and 08 partly from code |
| LIST-01, 04, 05 | N/A | Same | No columns or outline |
| LIST-02, 03, 06 | P | Same | Headings, sort in the View editor, marked choices |
| LIST-07 | N/O | Same | Arrow keys not run |
| DATA-01, 04, 05 | P | Same | F9 and F10 |
| DATA-06 | N/O | Same | Route restored; scroll position after relaunch not shown |
| DRAG-01, 03, 06 | P (code) | Same | Move up and Move down seen; drag was not performed |
| DRAG-05 | N/O | Same | No drag frames |
| PTR-03 | N/O | **P** | Hover and secondary click |
| PTR-04 | P | Same | Tooltips on focus |
| APPEAR-03, 04, 09, 10 | P | Same | Pixels above; system contrast rendered |
| APPEAR-05, 11 | N/O | Same | No reduced-motion run or transition frames |
| TYPE-02, 03, 05, 07, 08 | P | Same | Includes 200% text |
| TYPE-06 | N/O | Same | Fixture has no real paragraphs |
| COPY-01, 02, 03, 04 | P | Same | Opened frames |
| COPY-05 | N/A | Same | No generated content |
| AX-01, 02, 04, 05 | P | Same | Trees and code; live TalkBack N/O |
| START-01 | N/O | Same | No launch timing |
| START-02, 03, 04, 05, 06 | P | Same | Local use needs no account; 04 and 05 from code |
| START-07 | N/A | Same | No account creation |
| EDIT-02, 05 | P | Same | Ctrl+A run; copying a feed address from code |
| WIN-03 | P | Same | Phone rotation, freeform window, four fold states |
| TOOL-06, SIDE-03 | N/A | Same | No bar or pane that people hide |
| SIDE-04 | N/A | **P** | Directory selection stays highlighted |
| SET-01 | P | Same | One Settings place |
| RESP-01, 02, FOOT-02 | N/O | Same | No timed runs |

| Target | Pass | Fail | N/O | N/A | Coverage |
| --- | ---: | ---: | ---: | ---: | --- |
| Phone | 55 | 1 | 13 | 12 | 56 ÷ 69 = 81.2% |
| Tablet | 58 | 1 | 12 | 10 | 59 ÷ 71 = 83.1% |
| Foldable | 58 | 1 | 12 | 10 | 59 ÷ 71 = 83.1% |

**Two close calls**

- **WIN-03 and the Search gap.** I passed it because results still scroll into view and nothing overlaps. Read more strictly, it would be a major failure and cap Platform fit at 6.9.
- **KEY-04 and focus after submit.** I passed it because Tab order and the focus ring work, and new input tasks focus their field. Read more strictly, tablet and fold Interaction would be capped at 6.9.

## Android signals

| Signal | Phone | Tablet | Foldable |
| --- | --- | --- | --- |
| L1 Navigation | Native: bottom bar, Up only on details | Native: rail | Native: rail open, bar on cover |
| L2 Visual language | Native, though close to stock Material | Same | Same |
| L3 Density, text, system frame | Adapted: good targets and 200% reflow; Search over-avoids the keyboard | Adapted, same reason | Adapted, same reason |
| L4 Window space | N/A | Adapted: useful two-pane layout with bounded sheets, but the player and Entries pages leave large voids | Native: the panes suit the width |
| L5 Fold-aware layout | N/A | N/A | Native: both splits land on the hinge |
| B1 System navigation | Native: Back retraces each flow; the predictive gesture was not filmed | Same | Same |
| B2 Preferences and access | Native: dark, 200% and contrast all render; TalkBack N/O | Same | Same |
| B3 Surfaces and lifecycle | Native: state restored after process death; share, shortcuts and contextual permission from code | Same | Same |
| B4 Input parity | N/A | Adapted: focus ring, hover, right-click and Ctrl shortcuts; focus resets after submit; stylus and pinch N/O | Adapted, same |
| B5 Windowing and transfer | N/A | Native for resize, with selection kept; OPML drop is code only | Adapted: fold changes keep the task; freeform N/O |
| B6 Connected display | N/A | N/O | N/O |
| B7 Fold continuity | N/A | N/A | Native: playback, selected podcast and draft continue |
| B8 Cover and inner surfaces | N/A | N/A | Native: the cover gets a real compact layout |

## Scores

Stability covers settled steps only. No minor failure caps a category.

### Phone

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 8.7 | Clear title and metadata steps; titles wrap rather than truncate; 200% reflows well. Long progress metadata can split as "22 / min". `hierarchy` |
| Hierarchy | 8.0 | Lists lead and chrome stays quiet. Heavy grey progress tracks pull more attention than the progress itself. `content-first` |
| Spacing & density | 8.0 | Steady rhythm and safe targets. Search loses 46% of its results area; landscape Podcast shows about one Episode. `adaptability` |
| Color & contrast | 8.7 | Measured text passes in both themes; blue marks action consistently. `accessibility` |
| Iconography | 8.5 | One coherent set, with filled selected destinations. `craft` |
| Consistency & polish | 8.2 | Stability: light 8.6, dark 8.5, 200% 8.4. Form actions differ, and player corners show under the selection bar. `craft` |
| Clarity | 8.7 | Named Undo, specific errors and useful empty states. `plain-language` |
| Platform fit | 8.4 | Looks 8.2, Behaves 8.5. `conventions` |
| Interaction & feedback | 8.2 | Strong recovery and Undo, weakened by the cramped Search. `forgiveness` |
| **Overall** | **8.2** | Limited by Hierarchy and Spacing at 8.0. The +2.0 ceiling is 10.0, so no cap applies. |

It recovers work better than its screenshots suggest. It has less visual character than BuzzKill's action list, but clearer system behaviour.

### Tablet

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 8.6 | Same scale, with fewer wraps. `hierarchy` |
| Hierarchy | 7.8 | List and detail work together. The expanded player and empty detail pane have little to lead the eye. `content-first` |
| Spacing & density | 7.6 | Detail text stays readable, but its column floats about 105 dp from the list and 86 dp from the edge. The player's Entries header sits far left of its centred list. `adaptability` |
| Color & contrast | 8.7 | Measured text passes; two selections (rail and row) remain clear in both themes. `accessibility` |
| Iconography | 8.5 | Same coherent set. `craft` |
| Consistency & polish | 8.0 | Stability: light 8.6, dark 8.5, 200% 8.4. Selection disables the rail but not the directory beside it. `craft` |
| Clarity | 8.6 | "Choose a View to see its Episodes" explains the empty pane. `plain-language` |
| Platform fit | 8.1 | Looks 7.8, Behaves 8.3. `conventions` |
| Interaction & feedback | 8.0 | Pointer and shortcuts work; keyboard focus loses its place after submit. `keyboard-efficiency` |
| **Overall** | **7.9** | Limited by Spacing at 7.6. The ceiling is 9.6, so no cap applies. |

Google Calendar fills a similar window with information at two useful scales. PodList keeps context but uses the extra room mostly as margin.

### Foldable

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 8.5 | Titles wrap cleanly in the narrower pane; 200% becomes tall but readable. `adaptability` |
| Hierarchy | 8.2 | The list sets up the detail, and neither looks stretched. `content-first` |
| Spacing & density | 8.2 | Panes fit the display and hinge. Tabletop shows about two and a half rows per half, and slices one subscription at the fold. `adaptability` |
| Color & contrast | 8.7 | Same measured palette, including dark selected metadata at 5.46:1. `accessibility` |
| Iconography | 8.5 | Same coherent set. `craft` |
| Consistency & polish | 8.2 | Stability: light 8.6, dark 8.5, 200% 8.4. Posture changes are orderly; selection and form mismatches remain. `craft` |
| Clarity | 8.6 | Labels and commands stay consistent from cover to inner display. `plain-language` |
| Platform fit | 8.6 | Looks 8.5, Behaves 8.6. `conventions` |
| Interaction & feedback | 8.2 | Playback, selection and drafts survive folding; the Search gap and focus jump remain. `stability` |
| **Overall** | **8.3** | Limited by four categories at 8.2. The ceiling is 10.2, so no cap applies. |

- **Flat:** the strongest of the three large layouts.
- **Book:** both panes and the player respect the hinge.
- **Tabletop:** artwork sits above the fold and controls below, the same useful split as YouTube's reference. Library works but is tight.
- **Cover:** a proper phone layout. Dark, 200% text and Search on the cover were not captured.

## Findings, ranked

Severity here is practical impact. Only finding 3 is a checklist failure.

### 1. Moderate: Search wastes space above the keyboard (all targets)

- **Evidence:** `phone/editing/10-f5-01-search`, `phone/dark/21a-search-tapped`, `tablet/editing/10-f5-01-search`, `fold/editing/10-f5-01-search`.
- **Problem:** 152, 72 and 72 dp sit empty. On the phone, the second result is cut through while nearly half the available space is blank.
- **Criterion:** L3, `adaptability`.
- **Cause:** `PlayerPresentation.kt:178` pads content for the collapsed player but does not mark that inset as consumed. `SearchScreen.kt:84` and `PodcastPageScreen.kt:563` then add the full keyboard inset. The sizes fit: 72 dp is the mini player, and 152 dp is the player plus the 80 dp navigation bar.
- **Fix:** consume the player and navigation padding before `imePadding`, or hide both bars whenever the keyboard is open. Test the results' bottom edge against the keyboard's top edge with a player present.
- **Inference:** the cover probably has the 152 dp gap too, since it uses the same compact layout.

### 2. Moderate: keyboard focus leaves the task after creating a Playlist (tablet, fold)

- **Evidence:** `tablet/feedback/03-enter`, `fold/feedback/03-enter`, and 04–06 in both.
- **Problem:** pressing Enter opens "Outdoors" in the detail pane, but focus goes to Views in the rail. It stays there through Undo and Redo. The phone focuses Back on the new page.
- **Criterion:** B4, KEY-04 close call, `keyboard-efficiency`.
- **Likely cause:** the focused field disappears and nothing requests focus in the new detail, so Compose uses the first focusable item.
- **Fix:** after creation, focus the new detail's first useful action or its selected directory row.

### 3. Minor: creation forms place the main action differently (all targets)

- **Evidence:** `*/editing/06-new-view` and `*/editing/23-f6-02-draft`.
- **Problem:** Create View is in a bottom bar. Create Playlist sits directly under the field.
- **Criterion:** **FLOW-07**, `conventions`.
- **Cause:** two separate form layouts.
- **Fix:** use the same bottom action bar for both. This keeps the required Undo and draft behaviour.

### 4. Minor: new progress looks like full progress (all targets)

- **Evidence:** `sim/phone/dark/31-podcast`, `sim/tablet/light/32-episode`, `sim/fold/light/31-podcast`.
- **Problem:** at 0:04 of 37:20, a heavy grey track and blue dots at both ends fill the row. Fill against track is only 1.52:1 in light.
- **Criterion:** `hierarchy`, `feedback`.
- **Cause:** `PodListScreens.kt:730` and `PlayerPresentation.kt:231` use the `outline` role for the track.
- **Fix:** use a quieter track, remove the end dot, and keep the exact time text.

### 5. Minor: the tablet player and Entries pages spend space without using it

- **Evidence:** `tablet/player/02-f4-02-expanded`, `tablet/player/05-f4-05-up-next`.
- **Problem:** Entries sits in a centred 592 dp column while its header and Back stay far left. Switch Playlist floats beside the title rather than aligning to an edge.
- **Criterion:** L4, `adaptability`.
- **Cause:** `DetailColumn` bounds the content but not its header.
- **Fix:** align the header and Switch Playlist to the content column.

### 6. Minor: selection mode is only half modal (tablet, fold)

- **Evidence:** `tablet/probes/02-f7-02-selected`, `fold/probes/02-f7-02-selected`.
- **Problem:** the rail is disabled while the adjacent directory, Search and Settings look fully active.
- **Criterion:** `conventions`.
- **Cause:** `AdaptiveFrame.kt` disables rail items during contextual modes; the directory does not respond.
- **Fix:** keep the rail active and clear or preserve the selection predictably. If navigation must be blocked, block both areas.

### 7. Minor: craft details

- The collapsed player's rounded corners show under the selection bar (`*/probes/02-f7-02-selected`). Hide the sheet surface when its peek height is zero.
- A focused Back tooltip covers the Playlist summary (`phone/feedback/03-enter`, `tablet/feedback/07-contrast-requested`). Offset it or show it after a delay.
- "37 min · In progress · 0:04 / 37:20" repeats the duration and causes wrapping. Drop the first duration once progress exists.
- The context menu offers Play now, Add and Select, but not Mark Played, Star or Download (`tablet/behaviour/11-right`). Adding them would reward pointer use.

### Design preferences

- The design is tidy but close to stock Material. Generic initials make this clearer than real artwork would.
- Playlists has no Search in its top bar, unlike Views and Library. The design document intends this.

## Best design opportunity

| Target | Opportunity | What a better side-by-side should show |
| --- | --- | --- |
| Phone | Make Search a focused mode: no player or navigation behind the keyboard, and a lighter progress mark | The same query and keyboard with at least two complete results more clearly visible, and no blank band |
| Tablet | Put Entries beside the artwork and controls in the expanded player | The current player against one that shows what plays next without another tap. Transport stays still, and the empty area falls sharply. |
| Foldable | Use tabletop's lower half for the player and next Entries, with fuller list rows above | The same posture change with no row sliced at the hinge, controls unmoved and at least one upcoming Entry visible |

None of these needs new destinations, a new term, another blue, or visible names in the player.

## Evidence gaps

- **Not observed:** live TalkBack and Switch Access, full keyboard-only operation, reduced motion, response times, scrolling smoothness, transition frames, real drags, predictive Back, connected displays, stylus, and physical hinge feel.
- **Fold cover:** no dark, 200% or Search captures.
- **Fixture limits:** silent media, short notes and initials for artwork. Audio, reading comfort and real artwork can't be judged. The Episode duration also changes from 37:20 to 45:12 after relaunch; I can't tell whether that is the app or the fixture.
- **Early phone frames:** the status area differs from later frames (Collapse at 148 px against 210 px in the control run). The cause is unproven, so I did not score it.
- **Independence:** I did not open other reviews, past grades, issues or history. However, an automatic session hook displayed a project memory containing earlier phone Overall scores and a grading target before I set these scores. I did not use it, but this review was not fully blind for the phone.
