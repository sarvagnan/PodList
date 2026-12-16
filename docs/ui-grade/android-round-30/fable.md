# PodList for Android, round 30: independent review (Fable)

Reviewed 2026-12-16 with UI_Guidelines `05ce726`. Each target is graded separately. Evidence paths are relative to `podlist-grading/android-30/`.

| Target | Overall | Platform fit | Coverage | Failed checks |
|---|---:|---:|---:|---|
| Phone | **7.6** | 8.2 | 87.5% (63 of 72) | 1 major, 1 minor |
| Tablet | **7.4** | 7.9 | 87.8% (65 of 74) | 1 major, 1 minor |
| Foldable | **7.5** | 8.2 | 87.8% (65 of 74) | 1 major, 1 minor |

The major failure is the same on all three. At 200% text, the Sleep sheet's custom-duration label wraps out of its field and over a preset button. It caps Typography at 6.9.

## 0. Calibration and disclosure

| Reference | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity | Mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Things, `02-project-headings` | 9.0 | 9.1 | 9.0 | 8.6 | 8.7 | 9.0 | 8.6 | 8.9 |
| BBEdit, `30-settings-menus-and-shortcuts` | 7.0 | 6.6 | 6.9 | 6.9 | 6.0 | 6.9 | 7.2 | 6.8 |

**Calibration drift.** I scored BBEdit about 1.5 points below the published Sol calibrations I later saw in the four Android example grades (8.4–9.1 for most categories). Things is close to theirs. I set these numbers first and haven't changed them, so my mid-range may be stricter than that set.

**Startup context.** An automatic `bd prime` preview, git status and recent commit titles were loaded. They mentioned earlier audits and named `UI-GRADE.md`. I saw no PodList scores or earlier findings. I didn't open other reviews, past PodList grades, issues, history or the saved hook output.

**Images.** I opened about 240 of the 741 app captures, mostly as contact sheets at reduced scale, with full-resolution crops for the main defects. Unopened frames are mostly returns, repeats and intermediate steps.

**Trees without images.** I used trees alone for three things: the accessibility-name sweep, target sizes, and step-to-step positions in frames I didn't open.

**Guidance read in part.** `anti-patterns.md`, `swiftui-construction.md` and `material-expressive-and-fluent.md` (headings), `worked-critique.md` (opening), `README.md` (first part), and the four Android example grades (score and evidence tables only). I didn't read `examples/contrasts.md`.

**Integrity.** Every `SHA256SUMS` entry under `phone`, `tablet`, `fold`, `supplement/*` and `fallback/*` verified. I didn't check the `sim` digests.

## 1. Frame

1. **Product and audience:** a podcast client for people who manage listening through Playlists and saved filters called Views.
2. **Primary task:** find an Episode, queue it, and play or resume it.
3. **Targets:** Android phone (1080×2400, 420 dpi), tablet (2560×1600, 320 dpi), foldable (2076×2152 inner and 1080×2424 cover, 390 dpi).
4. **Build:** 0.1.0 debug, APK SHA-256 `4e706741…0760`, base `f98800b0`, target SDK 37, Material 3 1.4.0.
5. **Evidence:** screenshots, accessibility trees, scripted flows, logs, frozen source and test results. Emulators ran Android 16; APKsim stills used API 37.
6. **Comparisons:** Niagara and BuzzKill (phone), Google Calendar (tablet and foldable), Solid Explorer (tablet). These are published images, so they support looks only.
7. **Owner decisions kept:** three destinations, View terminology, the blue, players without visible names, the Trash wording, deletion without confirmation, deliberate Rename. I score their effects and don't count them as defects.

### Flows

| Flow | Result |
|---|---|
| F1–F4: play, browse, open a View, use the player | Complete on all targets in light, dark and 200% text |
| F5: Search and return | Complete; the query survives opening a result |
| F6: Playlist draft across a window change | “Weekend” survived rotation (phone, tablet) and folding. This isn't a process-death test |
| F7–F8: selection, Playlist tabs | Complete. Ctrl+A gives “5 selected” on every target |
| F9: process death | Passed. PIDs changed 11817→12026, 13128→13358 and 14191→14400, and the draft “Outdoors” returned |
| F10: keyboard, Undo, contrast | Complete on all targets |

Connected tests passed 6 of 6 on each target. The tablet needed a second run because a System UI “isn't responding” dialog held focus (`tablet-startup.png`). That was the emulator, not PodList.

**APKsim.** All 93 rows in `comparison.tsv` are within 0.41 dp of the emulator. I used its stills for settled light and dark screens, and the emulator for text scale, input, system edges and posture. I didn't score both copies.

### Measurements

| Item | Result |
|---|---|
| Primary text | 16.3:1 light, 14.4:1 dark |
| Secondary text | 8.9:1 light, 10.9:1 dark; on selected rows 7.2 and 5.5 |
| Blue actions | 6.5:1 light, 10.9:1 dark; 5.3 on the light selection bar |
| Keyboard focus outline | 5.6:1 or more against its fill and surroundings, both themes |
| Player track | 4.1:1 light, 5.4:1 dark |
| Sleep preset outline | 1.55:1 light, 1.84:1 dark. The text label identifies the button, so this isn't a failure |
| Selected rail label, light | 6.2:1, against 8.9:1 for unselected labels |
| Touch targets | Entry and transport actions are 48 dp. Smaller bounds in the trees are rows cut off at a scroll edge, or a 32 dp wide sheet handle |
| Accessible names | 564 trees, no unnamed actionable control. All 21 blank nodes are rows cut off at a scroll edge |
| Unprompted movement | None above 2 dp across the sampled trees. Larger moves followed a tap, text-scale change, rotation or fold |

Most ratios come from the theme colors in `MainActivity.kt`. Focus and contrast-mode ratios come from `focus-measurements.log`.

### Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Views | — | — | — | Toolbar | “No Episodes match this View” + Edit | None | Open a View | Getting started card |
| Playlists | Snackbar | — | — | Snackbar, then toolbar | “No Entries…” + Find Episodes | None | Open or play | — |
| Library, podcast | Subscribed check | Inline, with retry (source) | Second tap to unsubscribe (source) | Toolbar | “No Subscriptions yet” + Add podcasts | None | Play | — |
| Editors | Snackbar, opens the new item | Inline under the field | Discard draft | After creation | — | None | Bottom, trailing | Live match count for Views |
| Search | Result count | — | — | — | “No Episodes match this Search” + Clear | None | Open a result | Field label |
| Player and sheets | Control state | Retry in place of Play (source) | — | Player header | — | None | Play, or bottom trailing | — |
| Settings | Value updates | Inline for imports (source) | — | Toolbar | — | Notification explanation (source) | — | Help, shortcuts |

**Mismatches**

- The Active Playlist preview shows `45:12`; the opened Playlist shows `45 min`. The preview also leaves out the Current Entry and its progress (tablet and foldable).
- `Created Playlist “Outdoors”` uses quotation marks and `Playlist Outdoors moved to Trash` doesn't. Undoing a creation reports a move to Trash. The wording is an owner decision.
- An empty Playlist says “0 Entries”, “No current Entry” and “No Entries in this Playlist” on one screen.
- The selected label is darker in the bottom bar and lighter in the rail.
- Durations change as playback moves on: one Episode reads `37:20` while loaded and `45:12` afterward (`fallback/phone/1-mini`, `2-mini`). The source does this on purpose because a feed can disagree with the media, and the fixture exaggerates it.

### Images behind the main conclusions

- **Phone:** `sim/phone/light/{11,12,15,18,20,31,41}`, `phone/large/{02,03,05,12,21,22}`, `phone/probes/{02,03}`, `phone/editing/24`, `phone/behaviour/{02,03,07}`, `fallback/phone/*`
- **Tablet:** `sim/tablet/light/{10,11,15,18,31,36,40}`, `tablet/large/{02,03,05}`, `tablet/probes/{02,11-window-request}`, `tablet/behaviour/{03,11-hover,11-right}`, `fallback/tablet/1-*`
- **Foldable:** `sim/fold/light/{11,15,16,18,31,36}`, `fold/behaviour/{03-0-book,03-1-tabletop,03-2-closed,03-3-flat,07-*}`, `fold/probes/{02,05a,05b,11,11a,11b,14,16}`, `fold/large/{02,03,05,12,21}`, `fold/editing/24`

## 2. Checklist

### Totals

| Target | Pass | Fail | Not observed | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 61 | 2 | 9 | 9 | 63/72 = 87.5% |
| Tablet | 63 | 2 | 9 | 7 | 65/74 = 87.8% |
| Foldable | 63 | 2 | 9 | 7 | 65/74 = 87.8% |

The core checklist has 81 IDs. “Source” below means I read the code but saw no capture of the behavior.

### Failures, all targets

| ID | Severity | Evidence |
|---|---|---|
| TYPE-05 | **Major** | `*/large/03-f4-03-sleep.png`: enlarged text leaves its field and covers another control |
| APPEAR-11 | Minor | `*/probes/02-f7-02-selected.png`: the hidden player sheet still draws its top edge |

**TYPE-05 is a judgment call.** Every word stays readable and the sheet still works. I fail it because the label no longer reads as part of its field and it covers part of a neighboring button. The checklist fixes the severity at major.

**APPEAR-11 is the closest check, not an exact one.** It covers partly rendered views during transitions, and this edge stays on a settled screen.

### Passes

| IDs | Evidence |
|---|---|
| FLOW-01, 02, 04, 06, 07 | Trees show no unprompted core movement. Errors, Undo and commit actions stay above the keyboard |
| FLOW-03 | Source: typed drafts own their fields. No late result was provoked |
| FLOW-05 | Tablet and foldable: pane titles align. **Phone: N/A**, one pane |
| KEY-01, 04 | Tab, Shift+Tab and Enter work through creation. Focus is visible and lands in the new Playlist. Other flows rely on focusable controls in tests and source |
| KEY-06, 08 | Ctrl+A, Ctrl+Z and Ctrl+Shift+Z only, listed in Settings > Help |
| DLG-01, 07, 09 | No routine alerts. Sheets close with Back or a swipe. Menus open from their button or the pointer |
| DLG-02, 03, 04, 05 | Source: a specific notification title, Continue / Not now, safe dismissal, error color for Unsubscribe |
| CTRL-03, 04, 05, 06, 07 | Persistent labels, inline validation, hover and focus states, scoped Search |
| LIST-02, 06 | Headed lists; selected and current rows use a fill plus a bar, check or label |
| LIST-03 | Source: View sort order is a choice in the editor |
| DATA-01, 04, 05 | F9 and F6 drafts; Undo, Redo and toolbar history |
| DATA-06 | F9 restored the destination, editor and text. Scroll position after process death wasn't checked |
| DRAG-01, 03, 05, 06 | Source only, apart from the visible handle and Move up / Move down: lifted row, insertion line, edge scrolling, highlight, recorded edit |
| PTR-03, 04 | Right-click menus and tooltips captured |
| APPEAR-03, 04 | Light and dark measured. High contrast confirmed on light pixels; dark high contrast is source only |
| APPEAR-09, 10 | One icon family; controls are distinct from content |
| TYPE-02, 03, 06, 07, 08 | System font, 12 sp minimum, reading column up to 592 dp, curly quotes. Real show notes weren't available |
| COPY-01, 02, 03, 04 | Specific verbs, inline recovery, useful empty states, consistent capitals for PodList's own terms |
| AX-01, 02, 04, 05 | Names and roles in trees; state isn't shown by color alone; buttons match swipes. Live TalkBack wasn't run |
| START-02, 03 | Getting started can be hidden and reopened |
| START-04, 05, 06 | Source: notifications are requested for downloads, with a reason. The app works without a server |
| EDIT-02, 05 | Native fields, Ctrl+A in lists, selectable show notes, shared links. The Delete key isn't bound in lists |
| WIN-03 | Rotation, compact desktop window, folding and the cover display all reflow |
| SIDE-04 | Tablet and foldable: the directory highlights the open item. **Phone: N/A** |
| SET-01 | One Settings place; Playlist and podcast options stay with their item |

### Not observed, all targets

KEY-07 (Page Up, Home, Space), CTRL-08 (long downloads), LIST-05 (expansion after relaunch), LIST-07 (arrow keys and type-select), APPEAR-05 (reduced motion), START-01 (launch time), RESP-01, RESP-02, FOOT-02 (timings).

### Not applicable

- **All targets:** CTRL-02, LIST-01, LIST-04, COPY-05, START-07, TOOL-06, SIDE-03.
- **Phone also:** FLOW-05, SIDE-04.

### Android signals

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | Bottom bar or rail with the same three destinations |
| L2 Visual language | Native | Native | Native | Consistent Material 3 with its own blue |
| L3 Density, text, frame | **Adapted** | **Adapted** | **Adapted** | 48 dp targets and clear insets, but the Sleep label overlaps at 200% |
| B1 System navigation | Native | Native | Native | Back works in the flows. The predictive animation is source only |
| B2 Preferences and access | Native | Native | Native | System theme, text scale and contrast respected. Languages not observed |
| B3 System surfaces, lifecycle | Native | Native | Native | Process death passed. Share sheet, media session and launcher shortcuts are source only |
| L4 Uses the window | — | Native | Native | Rail, two panes, bounded sheets, side-by-side player |
| B4 Input parity | — | **Adapted** | **Adapted** | Focus, hover and right-click work. No shortcut for Search or playback |
| B5 Windowing, transfer | — | Native | Native | The tablet's compact window and the foldable's window changes keep the task. OPML drop is source only |
| B6 Connected displays | — | N/O | N/O | Not tested |
| L5 Fold-aware layout | — | — | Native | Book and tabletop content clears the fold. Sheets are a risk, below |
| B7 Fold continuity | — | — | Native | Playback, podcast, draft and Playlist survive |
| B8 Cover and inner displays | — | — | Native | The cover gets a real compact layout, also in dark and at 200% |

No signal is Foreign.

### Differences by device

- **Tablet:** opening Entries replaces the artwork and leaves transport exactly where it was. The player and lists leave the most unused space.
- **Foldable, flat:** opening Entries moves Play about 386 dp down and 161 dp left, because Entries takes over the player. A tap causes it, so FLOW-01 passes.
- **Foldable, book:** the display midpoint, where the fold sits, is x = 1038 px. Pause starts at 1421 and the mini player's Play at 1077, so both clear it.
- **Foldable, tabletop:** the midpoint is y = 1038 px. The detail toolbar starts just below it. The fifth directory row is cut at the fold but scrolls.
- **Cover:** Search, drafts and playback continue. The “0 Episodes” frame came from the script typing “quiet” twice.

## 3. Grades

Platform fit = (Looks + 2 × Behaves) / 3.

### Phone

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | **6.9** (7.6 before cap) | Clear title and metadata roles. Broken Sleep label at 200%; split durations such as `12:40 /` + `37:20`. *Adaptability* |
| Hierarchy | 7.7 | Titles lead and Play is easy to find. Row controls stay quiet. *Content first* |
| Spacing & density | 7.5 | Steady rows at 100%. At 200% a podcast page shows about one and a half Episodes. *Craft* |
| Color & contrast | 7.9 | Strong text in both themes; one blue for action. Preset outlines are faint. *Accessibility* |
| Iconography | 7.7 | Familiar, even set. Add to Playlist and Entries look alike. *Conventions* |
| Consistency & polish | 7.5 (stability 8.4) | Nothing shifts on its own. The stray sheet edge is visible. *Stability, craft* |
| Clarity | 7.2 | Good empty states and labels. The players don't name the Episode. *Feedback* |
| Platform fit | 8.2 | Looks 7.8, Behaves 8.4. Real lifecycle, insets and Back behavior. *Conventions* |
| Interaction & feedback | 8.0 | Undo, Redo, inline errors and draft recovery. Timing not measured. *Forgiveness* |
| **Overall** | **7.6** | Dependable and native. Player identity and large text hold it back |

### Tablet

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | **6.9** (7.5 before cap) | Comfortable reading column. Same Sleep failure. *Adaptability* |
| Hierarchy | 7.3 | Directory and detail read well. The first screen opens on an empty View, so the first Episode starts about 295 dp down. *Content first* |
| Spacing & density | 7.0 | Bounded widths work, but short lists and the player leave large blank areas. *Craft* |
| Color & contrast | 7.8 | As phone. The selected rail label is lighter than the others. *Accessibility* |
| Iconography | 7.7 | As phone. *Conventions* |
| Consistency & polish | 7.3 (stability 8.5) | Fixed transport is excellent. The preview and the opened Playlist disagree. *Stability, consistency* |
| Clarity | 7.2 | The directory keeps context, but the preview hides the Current Entry. *Feedback* |
| Platform fit | 7.9 | Looks 7.5, Behaves 8.1. Real panes and window changes; few shortcuts. *Conventions* |
| Interaction & feedback | 8.0 | Hover, right-click, focus rings and Undo all work. *Direct manipulation* |
| **Overall** | **7.4** | A true tablet layout that could use its space better |

### Foldable

| Category | Score | Evidence and principle |
|---|---:|---|
| Typography | **6.9** (7.4 before cap) | Two-line titles are common in the narrow detail pane. Same Sleep failure. *Adaptability* |
| Hierarchy | 7.4 | Balanced panes; the open item stays marked. *Content first* |
| Spacing & density | 7.3 | Good use of the square display. The flat player has large empty bands. *Craft* |
| Color & contrast | 7.8 | As tablet. *Accessibility* |
| Iconography | 7.7 | As phone. *Conventions* |
| Consistency & polish | 7.4 (stability 8.3) | Postures change cleanly. The preview mismatch and stray edge remain. *Stability* |
| Clarity | 7.2 | Same player and preview limits. *Feedback* |
| Platform fit | 8.2 | Looks 7.8, Behaves 8.4. Both postures and the cover get their own layout. *Conventions* |
| Interaction & feedback | 8.0 | Playback and drafts carry through folding. *Forgiveness* |
| **Overall** | **7.5** | Strong continuity. The same shared limits apply |

### Stability by appearance

| Target | Light | Dark | 200% text |
|---|---:|---:|---:|
| Phone | 8.4 | 8.4 | 8.2 |
| Tablet | 8.5 | 8.5 | 8.3 |
| Foldable | 8.3 | 8.3 | 8.1 |

No FLOW check failed, so stability doesn't cap Consistency & polish. The scores stop in the low 8s because these are frames between steps, not video.

### Against the published examples

| Example | Overall | Platform fit (looks only) | What PodList can take from it |
|---|---:|---:|---|
| Niagara, phone | 7.2 | 8.1 | Identify each item in words, not only by picture |
| BuzzKill, phone | 7.0 | 7.3 | Say what an action does beside it, which would help “End of Episode” |
| Google Calendar, tablet / foldable | 6.9 / 6.8 | 8.1 / 8.0 | Fill the wide pane with content that matters now |
| Solid Explorer, tablet | 7.2 | 7.5 | Keep the open item and its options visible together |

PodList scores higher partly because its behavior could be checked. These numbers aren't a ranking.

### How caps affect Overall

- **TYPE-05** caps Typography at 6.9 on every target. That is also the lowest category, so Overall could be at most 8.9. The limit isn't reached.
- **APPEAR-11** is minor and doesn't cap anything.
- If TYPE-05 were judged a pass, Typography would be 7.4–7.6. Overall would rise by at most 0.1.
- **What limits Overall most** is Clarity on the phone and foldable, and Spacing & density on the tablet.

## 4. Findings

### Defects

**1. The Sleep label covers a preset button at 200% text. Major. All targets.**
- **Evidence:** `phone/large/03-f4-03-sleep.png`, `tablet/large/03-f4-03-sleep.png`, `fold/large/03-f4-03-sleep.png`.
- **Measured:** “Custom duration (minutes)” wraps to two lines and rises above the field. Its bounds overlap the preset text by 8 dp on the phone. On the tablet and foldable, the “30 min” button exposes 35 dp of its 48 dp height.
- **Check:** TYPE-05; Android L3.
- **Likely cause:** `PlayerPresentation.kt:576–579` limits the field to 280 dp and uses a long floating label. `SleepPresets` has a large-text test, but I found none for this field.
- **Smallest fix:** shorten the floating label to “Minutes” and put “Custom duration” above the field as a small heading.
- **Expected effect:** the cap goes away on all three targets.

**2. The hidden player sheet still shows its edge. Minor. All targets.**
- **Evidence:** `phone/probes/02-f7-02-selected.png`, `tablet/probes/02-f7-02-selected.png`, `fold/probes/02-f7-02-selected.png`, `phone/editing/24-f6-03-rotated.png`.
- **Measured:** a rounded, shadowed outline appears below the selection bar, inside the system navigation area.
- **Check:** APPEAR-11; craft.
- **Likely cause:** `PlayerPresentation.kt:141–146` sets the peek height to 0 and the sheet color to transparent, but leaves the default shape and shadow.
- **Smallest fix:** set the sheet's shadow elevation to 0 while the contextual bar is showing.

**3. The Active Playlist preview hides what is current. Minor. Tablet and foldable.**
- **Evidence:** `sim/tablet/light/10-playlists.png` beside `11-queue.png`; `DirectoryPreview.kt:121–133`.
- **Measured:** the opened Playlist shows “Current Entry”, `12:34 / 29:08` and a progress bar. The preview shows only `29:08`.
- **Principle:** consistency and feedback. No checklist ID fails.
- **Likely cause:** the preview builds its own row and formats duration separately.
- **Smallest fix:** reuse the Entry row's current marker, progress and duration text, without its menu or drag handle.

**4. The selected rail label is the lightest one. Minor. Tablet, foldable and phone landscape, light theme.**
- **Evidence:** `sim/tablet/light/11-queue.png`, `sim/fold/light/11-queue.png`; `AdaptiveFrame.kt:84–86`.
- **Measured:** 6.2:1 selected against 8.9:1 unselected. The design document asks for the stronger `onSurface` color.
- **Principle:** feedback. It is readable, and the filled icon and pill still show selection.
- **Likely cause:** the color override covers bottom-bar items but not rail items.
- **Smallest fix:** add the same text color to the rail item colors.

**5. Times and separators split across lines. Minor. All targets, worst at 200%.**
- **Evidence:** `fallback/phone/2-mini.png`, `fold/probes/11b-cover-large.png`.
- **Measured:** lines end with “·”, and `12:40 / 37:20` breaks after the slash.
- **Principle:** craft.
- **Likely cause:** only some parts of the metadata use nonbreaking spaces.
- **Smallest fix:** keep position and duration together, and drop a separator at a line break.

### Implementation risks, not observed

- **Sheets and a separating fold.** The shared `EditorSheet` has no hinge handling, so a centered Sleep or Add sheet could cross the fold in book posture. No capture shows a sheet in a half-open posture.
- **Search in short panes.** In tabletop, podcast Search opens as a dialog (`PodcastPageScreen.kt:466–473`). It may feel abrupt; no capture shows it.

### Design preferences and opportunities

- **Player identity (all targets).** With initials as artwork, two Deep Field Episodes look identical in the players. The date button, spoken name and `1 / 4` fallback help a little. The nameless player is an owner decision; this is its cost to Clarity.
- **“End of Episode”** starts a timer at once but sits outside “Start immediately”. Moving it into that group would explain it.
- **Shortcuts.** Space for play/pause and Ctrl+F for Search would help most on the tablet.
- **Empty Playlist header.** One statement and one action would replace three versions of “empty”.

### Highest-impact opportunity per target

| Target | Opportunity | What a side-by-side should show |
|---|---|---|
| Phone | Make the current Episode identifiable in the player without breaking the artwork-led decision, for example by using the `1 / 4` position with initials artwork too | Two Episodes of the same podcast, current against proposed. A viewer should tell them apart without opening anything |
| Tablet | Start the Views screen with useful Episodes. Reduce the empty first View to one line | The first Episode row moving up from about 295 dp to near the top, with the View's status still clear. Compare with Google Calendar, which keeps content beside context |
| Foldable | Let the flat display use the tablet's split player for Entries, if rows stay readable | Player → Entries → Player with Play in one place, instead of moving about 386 dp. Include 200% text, where the single column should stay |

### Next step

| Field | Value |
|---|---|
| Target | Sleep sheet at 200% text, all targets |
| Anti-pattern | A fixed-width field with a long floating label |
| Root cause | 280 dp limit plus “Custom duration (minutes)” as the label |
| Change | Heading “Custom duration”, field label “Minutes” |
| Principle | Adaptability |
| Expected effect | TYPE-05 passes and Typography returns to about 7.4–7.6 |

## 5. Evidence gaps

- **Timing and smoothness:** no response, typing, scrolling or launch timings. Software rendering wouldn't support a claim anyway.
- **Accessibility in use:** no live TalkBack or Switch Access run.
- **Motion:** no predictive Back animation, reduced-motion run or video between frames.
- **Dragging and swipes:** source and unit tests only.
- **Foldable hardware:** no physical hinge, and no sheet in book or tabletop posture.
- **Displays and languages:** no connected display, right-to-left layout or translated text.
- **Real content:** fixture artwork and one-line show notes hide problems with long titles, real covers and long notes.
- **Services:** audio quality, publisher feeds, downloads and sync weren't assessed.

No builds, captures, device work, delegation, commits or syncs were run. This report is the only project file I changed.
