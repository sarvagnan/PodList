# PodList for Android, round 27: independent review (Fable)

15 December 2026. Evidence paths are relative to `podlist-grading/android-27/` unless noted.

## Calibration

Both images were scored before any PodList image was opened.

| Image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity | Mean |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Things, `things/02-project-headings.png` | 8.8 | 9.0 | 8.9 | 8.1 | 8.6 | 8.8 | 8.5 | 8.67 |
| BBEdit, `bbedit/30-settings-menus-and-shortcuts.png` | 6.8 | 6.9 | 6.7 | 7.0 | 6.0 | 6.8 | 7.3 | 6.79 |

## Result

| Target | Overall | Platform fit (Looks / Behaves) | Checklist coverage | Failures |
| --- | ---: | ---: | ---: | --- |
| Phone | **7.7** | **8.2** (8.0 / 8.3) | 88.6% (62 of 70) | None observed |
| Tablet | **7.3** | **7.7** (7.4 / 7.9) | 88.9% (64 of 72) | 1 minor |
| Foldable | **7.5** | **8.0** (7.7 / 8.2) | 88.9% (64 of 72) | 1 minor |

All three are Strong. No blocker or major failure was observed. The gap between targets comes from how the large windows use their space. The phone is the most finished layout. The tablet behaves well but leaves most of its window empty at every root. The foldable handles posture changes very well and has a few loose seams.

## Disclosure and method

- **Prior exposure:** startup hooks showed project notes on builds, deployment and review workflow. The git snapshot showed that rounds 23, 25 and 26, `UI-GRADE.md` and an earlier Android audit exist. I saw no PodList score or finding from them and did not open them. The frozen design document mentions owner decisions and says some were revised in review. It contains no scores.
- **Images:** I opened 322 distinct PodList images, listed in the appendix: 158 phone, 81 tablet, 83 foldable. Most were viewed as reduced contact sheets, about 460 to 610 px per frame. Four were also viewed at full size or as an enlarged crop: the phone podcast and expanded player, the tablet settled Redo frame, and the foldable tabletop seam.
- **Trees alone:** touch targets, names and unnamed actions were scanned across 543 emulator trees, so those results include screens I did not open as images. Focus arrival and control positions also come from trees.
- **Integrity:** all seven manifest digests match the brief, every listed file verified, and `frozen/` matches `source.sha256`.
- **Runtimes:** settled content comes from the API 37 simulator. Insets, keyboard, focus, large text, recovery, windowing and postures come from the API 36 emulator. The foldable light player uses the emulator fallback. Its status bar inset is 88 px in `fold/run-info.txt` and 136 px in `fold/extra.log`, so I do not treat the resulting offset as an app defect.
- **Code findings** are labelled as such. They explain a cause or an untested path and are not observations.

## Frame

**Task:** find Episodes through Views or the Library, build Playlists, control playback · **Target:** Android phone, tablet, book-style foldable · **Era:** current; Material 3 1.4.0, not Expressive, target API 37 · **Posture:** repeated short visits on the phone and cover, longer organizing sessions on the larger displays · **Audience:** regular podcast listeners who curate their own queues · **Nearest exemplars:** Google Calendar for adaptive panes, Solid Explorer and BuzzKill for dense Android lists, Things for calm hierarchy · **Character:** quiet, list-first, one blue accent, artwork as the only strong color · **Owner decisions:** three destinations, the term View, PodList blue, artwork-led players with no visible podcast or Episode name

**Comparison images opened:** Things 02, BBEdit 30, Google Calendar tablet 02 and foldable 01, Solid Explorer 02, BuzzKill 01, Niagara 02.

## Flows

Tasks F1 to F10 as captured, in light, dark, light at 200% text, and the window or posture changes each device supports. No frame timings exist.

| Flow | Phone | Tablet | Foldable |
| --- | --- | --- | --- |
| F1, F4 playback and player | Pass. Transport returns to the same dp after Sleep and Entries | Pass. Transport and Collapse hold still when Entries opens | Pass. Transport returns, but Collapse shifts inward 89 dp on Entries |
| F2, F3 podcast, Episode, Add, View | Pass | Pass | Pass |
| F5 Search | Pass | Pass | Pass, also on the cover |
| F6 draft through a window change | "Weekend" kept | Kept in portrait and back | Kept on the cover and back |
| F7 selection | Pass, 5 selected with Ctrl+A | Pass | Pass |
| F8 Playlist tabs | Pass | Pass | Pass |
| F9 process death | Process 11523 gone, 11736 on reopen; "Outdoors" kept | 11892 gone, 12109 on reopen; kept | 14120 gone, 14328 on reopen; kept |
| F10 validation, Undo, Redo, focus | Pass | Stale bar tint after Redo from Settings | Stale bar tint after Redo from Settings |
| Playback through transitions | 0:23, 0:29, 0:35 through rotation | Continues through rotation | 0:23, 0:34 book, 0:58 tabletop, 1:09 cover, 1:25 flat |

F6 is **not** evidence of process death. On all three devices a process was still running after the kill request (`<target>/extra.log`). F9 is the valid proof.

## Measurements

| Measure | Result | Source |
| --- | --- | --- |
| Secondary text on the page | 8.86:1 light, 10.89:1 dark | Rendered pixels |
| Secondary text on a selected row | 7.24:1 light, 5.46:1 dark | Rendered pixels |
| Blue action text on the page | 6.46:1 light, 10.93:1 dark | Pixels (light), color roles (dark) |
| Blue action text in the player | 6.18:1 light, 10.10:1 dark | Rendered pixels |
| Field outline and slider track on the page | 4.25:1 light, 5.83:1 dark | Color roles |
| White check on subscribed green | 6.57:1 light | Color roles |
| Focus outline against surroundings | 6.46:1 light, 12.40:1 contrast setting, 10.93:1 dark | `focus-measurements.log` |
| Selected row fill against page | 1.22:1 light, 2.00:1 dark. A blue edge bar carries the state | Color roles |
| Undersized touch targets | None. Every target below 48 dp was a row clipped by scrolling or a bar | 543 trees |
| Unnamed actions | None. A few unnamed slivers were clipped rows | 543 trees |
| Empty detail at the roots | Tablet about 764 of 1280 dp (60%), foldable about 419 of 852 dp (49%) | Trees and images |
| Tablet detail column | 592 dp inside a pane of about 764 dp, so it floats | Trees |
| Collapse on foldable, Now Playing to Entries | x 795 to 706 dp, an 89 dp shift | `fold/player/02`, `05` |
| Tabletop directory cut | "4 Episodes" ends at 426 dp; the next pane's buttons start at 434 dp | `fold/behaviour/07-1-tabletop.xml` |
| One in-progress Episode at 200% on the phone | About 190 dp tall, because the actions take their own row | `phone/large/21-f2-02-podcast.xml` |
| Tablet freeform window | 388 × 690 dp, compact layout with bottom bar, Playlist kept | `tablet/probes.log`, `probes/11` |

## Cross-screen inventory

| Kind | Treatment | Consistent? |
| --- | --- | --- |
| Success confirmation | Snackbar, past tense, names the item, offers Undo | Yes |
| Error | Inline under the field in red with text, Create disabled | Yes for the one case observed |
| Waiting question | Bottom sheet with trailing commit | Yes |
| Undo | Snackbar, then toolbar, plus Ctrl+Z | Placement varies: directory bar at a root, detail bar elsewhere |
| Empty state | One sentence and one tonal action | Yes inside content. The large-screen root prompt has no action |
| Blocking notice | None observed. Permission explanation exists in code | N/O |
| Main action | Trailing, at the bottom of a form or sheet | Yes |
| Help | Getting started and Keyboard shortcuts in Settings | Yes |

**Mismatches**

1. The same Episode reads 37:20 in some frames and 45:12 in others (finding 4).
2. The selected destination label is near-black in the bottom bar but muted slate in the rail. `AdaptiveFrame.kt` overrides only the bar's label color.
3. The gear means app Settings on roots and Subscription settings on a podcast page. The design document records this choice.
4. Search Episodes arrives focused, without a keyboard, on the phone in dark only (`phone/dark/21-f2-02-podcast`). It is unfocused in the light, large and behaviour runs and on both larger devices.

## Platform signals

| Signal | Phone | Tablet | Foldable | Evidence |
| --- | --- | --- | --- | --- |
| L1 Navigation | Native | Native | Native | Three destinations in a bar or rail; no Up at roots |
| L2 Visual language | Native | Native | Native | Consistent Material 3 with its own palette |
| L3 Density, text, system frame | Native | Native | Native | 48 dp targets, text from 12 sp, 200% reflow, clear of bars and keyboard |
| L4 Uses the window | n/a | Adapted | Adapted | Rail, list-detail, capped sheets; roots leave the detail empty |
| L5 Fold-aware layout | n/a | n/a | Native | Panes and player split at the reported fold in book and tabletop |
| B1 System navigation | Native | Native | Native | Back returns through each flow. Predictive Back is code evidence only |
| B2 Preferences and access | Native | Native | Native | Names in trees, 200% text, System default theme, contrast setting. Live TalkBack N/O |
| B3 System surfaces, lifecycle | Native | Native | Native | Draft survives process death. Sharesheet, media session, launcher shortcuts and contextual permission are in code |
| B4 Input parity | n/a | Adapted | Adapted | Focus, hover, right-click, Undo, Redo and Select all work. No key for Play/Pause or Search |
| B5 Windowing and transfer | n/a | Native | Adapted | Tablet freeform and rotation observed. Foldable shown through display changes only. Dropping OPML files is code only. Split-screen N/O |
| B6 Connected displays | n/a | N/O | N/O | No capture |
| B7 Fold continuity | n/a | n/a | Native | Draft, Playlist, podcast and playback carry through all four states |
| B8 Cover and inner displays | n/a | n/a | Native | Cover uses a true compact layout, including dark, 200% and Search |

No signal is Foreign.

## Checklist

Every one of the 81 core IDs is accounted for. A (C) means the pass rests on code rather than an observed run.

| Group | Phone | Tablet and foldable differences |
| --- | --- | --- |
| Flow stability | Pass FLOW-01, 02, 03 (C), 04, 06, 07. N/A FLOW-05 | FLOW-05 passes: list and detail bars share a top edge |
| Keyboard | Pass KEY-01 (Tab, Enter and shortcuts observed, rest C), 04, 06 (C), 08. N/O KEY-07 | Same |
| Dialogs, sheets | Pass DLG-01 (C), 02 (C), 03 (C), 04 (C), 07, 09. N/A DLG-05 | Same |
| Controls | Pass CTRL-03, 04, 05 (C), 06, 07. N/A CTRL-02. N/O CTRL-08 | Same |
| Lists | Pass LIST-02, 06. N/A LIST-01, 03, 04, 05. N/O LIST-07 | Same |
| Data safety | Pass DATA-01, 04, 05, 06 | Same |
| Drag and drop | Pass DRAG-01, 03, 05, 06, all (C) | Same |
| Pointer | Pass PTR-04. N/O PTR-03 | Same. Cursor shape is not captured |
| Appearance | Pass APPEAR-03, 04, 09, 10, 11. N/O APPEAR-05 | **Fail APPEAR-11, minor**, on both |
| Typography | Pass TYPE-02, 03, 05, 06, 07, 08 | Same |
| Copy | Pass COPY-01, 02, 03, 04. N/A COPY-05 | Same |
| Accessibility | Pass AX-01 (trees), 02, 04 (C), 05 | Same |
| Launch, help, permissions | Pass START-01, 02, 03, 04 (C), 05 (C), 06. N/A START-07 | Same |
| Editing | Pass EDIT-02, 05 (C) | Same |
| Windows, toolbars, sidebars, settings | Pass WIN-03, TOOL-06, SET-01. N/A SIDE-03, 04 | SIDE-04 passes: the directory keeps its selected row |
| Responsiveness, footprint | N/O RESP-01, RESP-02, FOOT-02 | Same |

| Totals | Pass | Fail | N/O | N/A | Coverage |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phone | 62 | 0 | 8 | 11 | 62 ÷ 70 = 88.6% |
| Tablet | 63 | 1 minor | 8 | 9 | 64 ÷ 72 = 88.9% |
| Foldable | 63 | 1 minor | 8 | 9 | 64 ÷ 72 = 88.9% |

**N/O on all three:** KEY-07, CTRL-08, LIST-07, PTR-03, APPEAR-05, RESP-01, RESP-02, FOOT-02.

**Judgment calls:** The foldable's Collapse shift follows directly from opening Entries, so it is a consistency cost and not a FLOW-01 failure. START-07 is N/A because the app connects to an existing private server and offers no account creation. AX-05 passes because position and time remaining are visible text and the Episode name is one tap away.

## Scores

A minor failure does not cap a category, so **no cap changed any score**. The ceiling on Overall (lowest category plus 2.0) is 9.3 for the phone, 8.9 for the tablet and 9.2 for the foldable. None of them binds.

### Phone

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 7.8 | Clear steps from 20 sp titles to 14 sp metadata; titles wrap; 200% keeps order. The scale is plain and carries little character | adaptability |
| Hierarchy | 7.7 | One filled action per screen; current Entry reads first. Expanded player centers on a name-free tile | content-first |
| Spacing & density | 7.5 | Strict 16 dp keyline and even rows. At 200% each Episode costs about 190 dp | craft |
| Color & contrast | 8.0 | All measured text passes in both appearances; one accent with one meaning | accessibility |
| Iconography | 7.4 | Coherent set with filled and outlined navigation pairs. Queue, Add and Entries glyphs are close cousins | conventions |
| Consistency & polish | 7.9 (stability 8.3 light, 8.0 dark) | Controls return to identical dp. Dark loses a little for the stray Search focus. Episode length changes between sessions | stability |
| Clarity | 7.3 | Specific confirmations and good empty states. Nothing visible tells two Episodes of one show apart while playing; one Settings line misleads | plain-language |
| Platform fit | 8.2 | Looks 8.0, Behaves 8.3: (8.0 + 16.6) ÷ 3 | conventions |
| Interaction & feedback | 8.0 | Undo, Redo, focus return, inline validation and recovery all work. Sleep needs typing for anything but 30 minutes | forgiveness |
| **Overall** | **7.7** | Finished and calm. Clarity limits it most, because the player withholds identity | |

### Tablet

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 7.6 | Same sound scale and a 592 dp measure. Small type in a very large field at the roots | adaptability |
| Hierarchy | 7.1 | Excellent once a row is open. Every root shows one gray sentence in the larger pane | content-first |
| Spacing & density | 6.9 | 60% of the width is blank on arrival; the detail column and player clusters float | craft |
| Color & contrast | 7.8 | Same passing ratios. The scrolled bar is a hard-edged slab that stops short of the pane | craft |
| Iconography | 7.3 | Same set. Rail pairs are clear; the mini player's five glyphs spread thin across the bar | conventions |
| Consistency & polish | 7.2 (stability 7.4 light, 7.6 dark) | Transport holds perfectly. Redo leaves the wrong bar state in light; that path was not captured in dark | stability |
| Clarity | 7.2 | List and detail explain each other. The root prompt offers no next step beyond reading the list | discoverable-commands |
| Platform fit | 7.7 | Looks 7.4, Behaves 7.9: (7.4 + 15.8) ÷ 3 | conventions |
| Interaction & feedback | 7.7 | Hover, right-click, focus and freeform resizing work. No keyboard Play/Pause or Search | keyboard-efficiency |
| **Overall** | **7.3** | Strong behavior held back by Spacing and Hierarchy at the roots, which are the first thing seen | |

### Foldable

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 7.6 | Wider detail pane protects titles; cover and inner both reflow at 200% | adaptability |
| Hierarchy | 7.3 | Near-square panes balance well. Roots still leave 49% blank | content-first |
| Spacing & density | 7.2 | Book and flat layouts are tight and even. Tabletop stacks two lists with no seam | craft |
| Color & contrast | 7.8 | Passes everywhere, including the dark cover | accessibility |
| Iconography | 7.3 | Same set and the same strengths | conventions |
| Consistency & polish | 7.2 (stability 7.4 light, 7.7 dark) | Postures return to the same layout. Stale bar tint and the 89 dp Collapse shift cost it in light | stability |
| Clarity | 7.2 | The same context follows the person between displays. Player identity cost is unchanged | plain-language |
| Platform fit | 8.0 | Looks 7.7, Behaves 8.2: (7.7 + 16.4) ÷ 3 | conventions |
| Interaction & feedback | 7.9 | Playback, draft and place survive every posture. Same missing keys as the tablet | stability |
| **Overall** | **7.5** | Fold behavior is the best part of the Android app. Seams and empty roots keep it below the phone | |

**Cover and postures, considered separately.** The cover stands at phone quality in light, dark, enlarged text and Search. Book posture is as good as flat. The tabletop player is the best posture in the set, with artwork above the fold and every control below it. The tabletop list is the weakest, at roughly 6.8 for appearance.

**Against the comparators.** The published Calendar grades are 6.9 (tablet) and 6.8 (foldable), from a grader who scores about 0.8 above the other one. Calendar fills its window better than PodList does at launch. PodList is calmer and has fuller state recovery evidence.

## Findings

No finding is a blocker or major. Only finding 2 is a checklist failure. The rest are ordered by consequence.

1. **Large-screen roots are mostly empty.** Design weakness, highest impact.
   - *Target and evidence:* tablet and foldable. `sim/tablet/light/00-start`, `sim/fold/light/00-start`, `30-library`; `tablet/probes/21-empty-library`, `fold/probes/21-empty-library`.
   - *Problem:* 60% of the tablet and 49% of the foldable show only "Choose a View to see its Episodes". With an empty Library there is no prompt at all.
   - *Principle:* L4, content-first.
   - *Cause:* `DirectoryPrompt` renders whenever the route is null. A test, `liveResizeAtRootNeverInventsASelection`, locks that in.
   - *Fix:* when two panes are available, show the last opened item, or the first View or Active Playlist on first use. Keep the compact root as a plain list.

2. **The app bar keeps its scrolled tint on an unscrolled page.** APPEAR-11, minor. Observed defect.
   - *Target and evidence:* tablet and foldable. `supplement/tablet/19-redone`, `20-settled`; `supplement/fold/19-redone`, `20-settled`. The bar is `#EFEDF7` after Redo from scrolled Settings. `feedback/05-redo` shows the correct `#FAF8FF`.
   - *Cause:* the detail `ScreenFrame` in `PodListScreens.kt` is not keyed by route, so one `pinnedScrollBehavior` outlives the page that scrolled it.
   - *Fix:* key the scroll behavior by route and restore it with that route's list state. By inference, choosing another View or Playlist after scrolling can show the same fault; this was not captured.

3. **Artwork-only playback hides which Episode is playing.** Accepted owner decision; its cost is scored in Clarity.
   - *Target and evidence:* all. `sim/phone/light/15-expanded`, `20-mini`.
   - *Problem:* Episodes from one podcast look identical in both players when they share its artwork. Screen reader users hear the name; sighted users must open Episode or Entries.
   - *Fix within the decision:* label the Episode action with its published date, such as "Episode · Nov 5". That separates Episodes without showing a name.

4. **An Episode's length changes between sessions.** Observed inconsistency.
   - *Target and evidence:* all. `fold/behaviour/07-3-flat` reads 37:20; `fold/probes/01c-reset` reads 45:12 for the same position, 1:26. The phone and tablet do the same.
   - *Cause:* `LocalMediaDuration` overrides the feed length only while that audio is loaded, and nothing in the UI path keeps the measured value. The fixture creates this mismatch, but inserted ads can cause it in real feeds.
   - *Fix:* store the measured length on the Device and prefer it everywhere.

5. **The tabletop list has no seam.** Observed visual defect.
   - *Target and evidence:* foldable. `fold/probes/05a-tabletop`, `behaviour/07-1-tabletop`.
   - *Problem:* the third podcast's artwork is sliced off at the fold, and the detail bar begins on the same background 8 dp below its text. The two lists read as one broken list.
   - *Cause:* `ListDetailPanes` uses a spacer the height of the hinge, which is zero here.
   - *Fix:* give the lower pane a distinct surface tone or a full-width divider at the fold.

6. **The scrolled bar is a floating slab.** Observed visual defect.
   - *Target and evidence:* tablet, and foldable in tabletop. `tablet/feedback/16-help`, `supplement/tablet/18-toolbar`, `fold/probes/05b-tabletop-scrolled`.
   - *Problem:* the tint covers only the 592 dp column and has hard vertical edges inside the wider pane. Tab dividers stop short the same way.
   - *Cause:* `DetailColumn` caps the whole page, including its app bar.
   - *Fix:* let the bar's background and dividers fill the pane, and cap only their contents.

7. **No keyboard control for playback or Search.** Gap in input parity.
   - *Target and evidence:* tablet and foldable. `feedback/17-shortcuts` lists Select all, Undo and Redo only. `appShortcuts` in `MainActivity.kt` confirms it. Hardware media keys are handled in `PlaybackService.kt`.
   - *Fix:* add Ctrl+F for Search and Space for Play/Pause when no field or control is focused. List both in the existing shortcut sheet.

8. **Collapse moves when Entries opens on the foldable.** Consistency cost.
   - *Evidence:* `fold/player/02` and `05`. It shifts 89 dp, while the phone and tablet keep it fixed.
   - *Cause:* `PlayerContainer` caps the header at 592 dp whenever a page is open without split Entries.
   - *Fix:* keep Collapse at the player's edge and cap only Back and the title.

9. **Small wording and state issues.** Polish.
   - "Subscription overrides apply to these defaults." reads backwards. Try "Podcasts use these unless you change their own settings."
   - Rail labels should use the same selected color as the bar.
   - On the phone in dark, clear the arrival focus from Search Episodes, or make it deliberate everywhere.

**Design preferences, not defects:** larger type or artwork on the tablet, a denser tablet mini player, and expressive motion.

## Highest-impact opportunity per target

| Target | Change | What a better side-by-side would show |
| --- | --- | --- |
| Phone | Make Sleep one tap: 15, 30, 45 and 60 minutes and End of Episode, with a custom value last | Both sheets at the same height. The new one sets a timer without a keyboard, which suits bedtime use |
| Tablet | Fill the root detail with the last or first item | Launch beside launch. The new one has a highlighted row and a playable list, and reaches Play in one tap rather than two |
| Foldable | Fill the root, then give the tabletop list a real seam | Tabletop beside tabletop. The upper list ends cleanly at the fold and the lower pane reads as its own surface |

## Next step

**Target:** tablet, then foldable · **Anti-pattern:** context hidden despite ample room · **Root cause:** a null route always shows a prompt · **Change:** finding 1, then finding 2 in the same area of code · **Principle:** content-first · **Expected effect:** Hierarchy and Spacing on the tablet rise to about the phone's level, because the first screen then looks like the second

## Evidence gaps

- **Hardware:** hinge feel, hinge visibility, physical performance, frame pacing, timed typing and release footprint.
- **Assistive technology:** live TalkBack, Switch Access and Voice Access. Names, roles and states were read from trees only.
- **Motion:** animation quality, reduced motion and predictive Back. Stills cannot show them.
- **Input:** actual dragging and autoscroll, swipe actions, arrow keys, Page Up and Page Down, stylus and cursor shape.
- **Windowing:** split-screen, connected displays, foldable freeform windows, and the tabletop list in dark or at 200%.
- **Content:** artwork is three flat initials tiles, so the artwork-led player was not seen with real covers. Chapters, long show notes, large libraries, right-to-left text and translations were not seen.
- **Failure states:** playback errors, offline sync, failed downloads, the permission prompt and the media notification are code evidence only.
- **Stability in dark:** F10's Undo and Redo steps ran in light, so the dark stability scores are extrapolated for that flow.

## Appendix: images opened

| Folder | Images opened |
| --- | --- |
| `fold/behaviour` (13) | 02-expanded, 03-0-book, 03-1-tabletop, 03-2-closed, 03-3-flat, 07-0-book, 07-1-tabletop, 07-2-closed, 07-3-flat, 09-tab, 10-second-tab, 11-hover, 11-right |
| `fold/dark` (2) | 21-f2-02-podcast, 26-f2-07-add |
| `fold/editing` (7) | 10-f5-01-search, 11-f5-02-query, 13-f5-04-detail, 23-f6-02-draft, 24-f6-03-closed, 25-f6-04-restored, 26-f6-05-reopen |
| `fold/feedback` (10) | 01-duplicate, 04b-undo-settled, 04c-after-snackbar, 05-redo, 07-contrast-requested, 10-next, 12-dark-next, 13-large-next, 16-help, 17-shortcuts |
| `fold/large` (6) | 02-f4-02-expanded, 05-f4-05-up-next, 12-f1-03-actions, 21-f2-02-podcast, 22-f2-03-episode, 26-f2-07-add |
| `fold/lifecycle` (1) | 03-f9-03-reopen |
| `fold/light` (1) | 21-history |
| `fold/player` (5) | 02-f4-02-expanded, 03-f4-03-sleep, 05-f4-05-up-next, 05a-switch-choices, 07-f4-07-mini |
| `fold/probes` (17) | 01b-half-open, 01c-reset, 02-f7-02-selected, 05-scrolled, 05a-tabletop, 05b-tabletop-scrolled, 07-f8-01-entries, 09-f8-03-timeline, 11-closed, 11a-cover-dark, 11b-cover-large, 13-cover-views, 14-cover-search, 15-cover-query, 16-cover-results, 21-empty-library, 22-add-podcasts |
| `phone/behaviour` (11) | 00-start, 01-playing, 02-expanded, 03-rotated, 04-restored, 05-library, 06-podcast, 07-rotated, 08-restored, 09-tab, 10-second-tab |
| `phone/dark` (3) | 21-f2-02-podcast, 21a-search-tapped, 21b-search-dismissed |
| `phone/editing` (20) | 00-views, 02-settings, 03-listening, 04-back, 05-return, 06-new-view, 07-return, 10-f5-01-search, 11-f5-02-query, 12-f5-03-results, 13-f5-04-detail, 14-f5-05-return, 15-f5-06-back, 20-playlists, 21-directory, 22-f6-01-new, 23-f6-02-draft, 24-f6-03-rotated, 25-f6-04-restored, 26-f6-05-reopen |
| `phone/feedback` (21) | 00-restored, 01-duplicate, 02-corrected, 03-enter, 04-undo, 04b-undo-settled, 04c-after-snackbar, 05-redo, 06-normal, 07-contrast-requested, 08-normal-restored, 09-tab, 10-next, 11-reverse, 12-dark-next, 12-dark-tab, 13-large-next, 13-large-tab, 14-undo-again, 16-help, 17-shortcuts |
| `phone/large` (27) | 01-f4-01-base, 02-f4-02-expanded, 03-f4-03-sleep, 04-f4-04-return, 05-f4-05-up-next, 05a-switch-choices, 05b-switch-dismissed, 06-f4-06-player, 07-f4-07-mini, 10-f1-01-playlists, 12-f1-03-actions, 13-f1-04-return, 14-f1-05-transport, 15-f1-06-paused, 20-f2-01-library, 21-f2-02-podcast, 22-f2-03-episode, 23-f2-04-more, 24-f2-05-return, 25-f2-06-podcast, 26-f2-07-add, 27-f2-08-dismiss, 28-f2-09-directory, 30-f3-01-views, 31-f3-02-view, 32-f3-03-return, 33-settings |
| `phone/lifecycle` (4) | 00-local, 01-f9-01-create, 02-f9-02-draft, 03-f9-03-reopen |
| `phone/light` (9) | 10-f1-01-playlists, 11-f1-02-queue, 12-f1-03-playing, 13-f1-04-expanded, 15-f1-06-sleep, 17-f1-08-up-next, 20-actions, 21-history, 22-timeline |
| `phone/player` (4) | 03-f4-03-sleep, 05-f4-05-up-next, 05a-switch-choices, 07-f4-07-mini |
| `phone/probes` (16) | 00-library, 01-f7-01-podcast, 02-f7-02-selected, 03-f7-03-ctrl-a, 04-f7-04-back, 05-scrolled, 06-playlists, 07-f8-01-entries, 08-f8-02-history, 09-f8-03-timeline, 10-f8-04-return, 20-local-start, 21-empty-library, 22-add-podcasts, 23-back, 24-local-playlists |
| `sim/fold/dark` (8) | 11-queue, 15-expanded, 16-sleep, 18-entries, 30-library, 31-podcast, 32-episode, 41-view |
| `sim/fold/light` (9) | 00-start, 11-queue, 12-actions, 30-library, 31-podcast, 32-episode, 36-add, 41-view, 50-settings |
| `sim/fold/setup` (1) | 01-welcome |
| `sim/phone/dark` (17) | 00-start, 10-playlists, 11-queue, 12-actions, 14-paused, 15-expanded, 16-sleep, 18-entries, 20-mini, 30-library, 31-podcast, 32-episode, 33-menu, 36-add, 41-view, 42-add, 50-settings |
| `sim/phone/light` (20) | 00-start, 10-playlists, 11-queue, 12-actions, 14-paused, 15-expanded, 16-sleep, 18-entries, 20-mini, 30-library, 31-podcast, 32-episode, 33-menu, 36-add, 38-directory, 41-view, 42-add, 44-views, 50-settings, 51-return |
| `sim/phone/setup` (3) | 01-welcome, 02-server, 03-first |
| `sim/tablet/dark` (8) | 11-queue, 15-expanded, 18-entries, 31-podcast, 32-episode, 36-add, 41-view, 50-settings |
| `sim/tablet/light` (15) | 00-start, 10-playlists, 11-queue, 12-actions, 14-paused, 15-expanded, 16-sleep, 18-entries, 30-library, 31-podcast, 32-episode, 33-menu, 36-add, 41-view, 50-settings |
| `sim/tablet/setup` (1) | 02-server |
| `supplement/fold` (3) | 18-toolbar, 19-redone, 20-settled |
| `supplement/phone` (3) | 18-toolbar, 19-redone, 20-settled |
| `supplement/tablet` (3) | 18-toolbar, 19-redone, 20-settled |
| `tablet/behaviour` (10) | 01-playing, 02-expanded, 03-rotated, 04-restored, 06-podcast, 07-rotated, 09-tab, 10-second-tab, 11-hover, 11-right |
| `tablet/editing` (9) | 03-listening, 06-new-view, 11-f5-02-query, 13-f5-04-detail, 22-f6-01-new, 23-f6-02-draft, 24-f6-03-rotated, 25-f6-04-restored, 26-f6-05-reopen |
| `tablet/feedback` (13) | 01-duplicate, 03-enter, 04-undo, 04b-undo-settled, 04c-after-snackbar, 05-redo, 06-normal, 07-contrast-requested, 12-dark-tab, 13-large-next, 14-undo-again, 16-help, 17-shortcuts |
| `tablet/large` (12) | 01-f4-01-base, 02-f4-02-expanded, 03-f4-03-sleep, 05-f4-05-up-next, 05a-switch-choices, 10-f1-01-playlists, 12-f1-03-actions, 21-f2-02-podcast, 22-f2-03-episode, 26-f2-07-add, 31-f3-02-view, 33-settings |
| `tablet/lifecycle` (2) | 02-f9-02-draft, 03-f9-03-reopen |
| `tablet/probes` (8) | 02-f7-02-selected, 03-f7-03-ctrl-a, 09-f8-03-timeline, 11-window-request, 20-local-start, 21-empty-library, 22-add-podcasts, 24-local-playlists |
