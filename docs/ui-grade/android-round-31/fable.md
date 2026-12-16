# PodList for Android, round 31 · Fable 5.2 review

16 December 2026. Full audit against `UI_Guidelines` at `05ce726`. Evidence paths are relative to `podlist-grading/android-31/`. Source paths are relative to `frozen/apps/android/app/src/main/kotlin/app/podlist/`.

## Calibration

Scored before opening any PodList image.

| Reference | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity | Mean |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Things, project headings | 9.0 | 9.1 | 9.0 | 8.7 | 8.8 | 8.9 | 8.6 | 8.87 |
| BBEdit, Menus & Shortcuts | 7.3 | 6.8 | 7.2 | 6.9 | 5.8 | 6.8 | 7.3 | 6.87 |

## Results

| Target | Overall | Platform fit | Looks | Behaves | Checklist coverage | Checklist failures |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Phone | **7.5** | 8.0 | 8.0 | 8.0 | 61/71, 85.9% | TYPE-03 minor |
| Tablet | **7.2** | 7.9 | 7.7 | 8.0 | 63/73, 86.3% | FLOW-01 major, TYPE-03 minor |
| Foldable | **7.6** | 8.3 | 8.2 | 8.3 | 63/73, 86.3% | TYPE-03 minor |

All three sit in the Strong band. The tablet is held back by one observed major failure: a connection notice disappears and moves the Playlist 48dp. No blocker failure was found. Coverage includes checks supported only by source, which are listed below.

## 1. Frame and evidence

**Build.** Debug APK 0.1.0, SHA-256 `50d6e87c…12662c7`, working tree based on `f98800b0`. Compile SDK 37.2, target 37, minimum 34. Compose BOM 2026.09.00, Material 3 1.4.0. It uses standard Material 3, not Expressive, which costs nothing.

**Devices.** Android 16 (API 36) emulators: Pixel 7, 411 × 914dp; Pixel Tablet, 1280 × 800dp; Pixel 9 Pro Fold, 851 × 883dp open, with its 1080 × 2424 cover. Settled 100% light and dark visuals come from APKsim on API 37, except as stated below.

**Integrity.** All ten manifest digests match the brief. Every file digest and `source.sha256` verified.

**Runtime choice.** Phone and fold anchors agree within 0.41dp. Four tablet anchors differ by 48dp: one in `setup` and three in the light Playlist flow. I scored both of those sequences entirely from the emulator `fallback` frames and ignored their `diagnostic` copies.

**Flows.**

| Flow | What it covered |
| --- | --- |
| F1, F4 | Start from a Playlist, open the player, Sleep, Entries and the Playlist switcher, return to the mini player |
| F2 | Podcast, Episode, menu, Add sheet |
| F3 | View, Add sheet, return |
| F5, F6 | Search, and a Playlist draft across rotation or folding |
| F7, F8 | Selection, Playlist tabs |
| F9, F10 | Process death, then validation, Undo, Redo, contrast and keyboard focus |

**Images inspected.** About 320 of 750: roughly 112 phone, 126 tablet and 85 fold. I viewed most as contact sheets, with full-resolution crops of the player controls, Add sheet, Entry menu, Episode detail, mini player at both type scales and the tablet notice pair. The sheets covered all three targets in light, dark and 200%. The main sequences inspected were:

- Phone: `setup`, `light`, `player`, `dark`, `large`, `editing`, `probes`, `lifecycle`, `feedback`, `behaviour`, `supplement/phone`, `fallback/phone`.
- Tablet: the same folders, with closest attention to `light/00` and `10`–`12`, `setup/03-first`, `behaviour/11-hover`, `behaviour/11-right` and `probes/11-window-request`.
- Fold: the same folders, with closest attention to `behaviour/03-*`, `behaviour/07-*`, `probes/05a`, `05b`, `11`, `11a`, `11b` and `13`–`16`.

**Reliance on trees.** Target sizes and position changes use the XML for every emulator frame. Images I did not open are covered only by their tree, or by the matching frame on the other runtime.

**Guideline reading gaps.** I did not open the individual app grades linked from the Android platform-fit page, and I used its summary table instead. I did not use the optional `contrasts.md` or `worked-critique.md`. I read the three implementation notes with their longest lines truncated.

**Prior exposure.** Startup hooks repeatedly printed truncated excerpts of project memories about builds, emulators and delegation. The git status and recent commit titles were also shown, including a modified `UI-GRADE.md`. A directory listing showed that another reviewer's file exists in this folder. I opened none of these. I saw no PodList score and no finding from another review.

### Measurements

| Measure | Phone | Tablet | Fold |
| --- | --- | --- | --- |
| Unprompted core movement over 2dp | None observed | **48.0dp** | None observed |
| Emulator trees checked for target size | 185 | 187 | 201 |
| Unclipped targets under 48dp | 0 | 0 | 0 |
| Mini player queue badge | About 11sp, unchanged at 200% | Same | Same |
| Process ID before and after kill (F9) | 12422 → 12635 | 12444 → 12657 | 14439 → 14671 |
| Draft “Outdoors” and focus restored | Yes | Yes | Yes |
| Local tests in the supplied report | 108 pass | Same | Same |
| Instrumented tests in the supplied report | 6 pass | 6 pass | 6 pass |

Smaller bounds in the trees belong to rows clipped at a scroll or player edge. They are not small targets. The only unnamed clickable nodes are the same kind of clipped row.

**Movement.** Every other change over 2dp followed a person's action, such as navigating, entering selection, typing in Search, rotating or folding. Typing in Search adds “Save as a View” above the results, but the field stays still.

| Contrast pair | Light | Dark | Needed |
| --- | ---: | ---: | ---: |
| Metadata on background | 8.86 | 10.89 | 4.5 |
| Link or action text | 6.46 | 10.93 | 4.5 |
| Metadata on a selected row | 7.24 | 5.46 | 4.5 |
| Text field outline | 4.25 | 5.83 | 3.0 |
| Error text | 6.13 | Not sampled | 4.5 |
| Sleep chip outline | 1.55 | 1.84 | No verdict |

Labels identify the Sleep chips, so the faint outline is a weakness and not a failed check. High contrast changed rendered pixels in light, with primary going from `#2C51C8` to `#012882`. Dark with high contrast was not captured.

**Fold geometry.** The hinge is at 425.8dp.

| Posture | Before the hinge | After the hinge |
| --- | --- | --- |
| Book, list and detail | List pane ends at 425.8 | Content starts at 466.1 |
| Book, player | Artwork ends at 409.8 | Controls start at 442.3 |
| Tabletop, player | Artwork ends at 409.8 | Controls start at 507.5 |

### Cross-screen inventory and mismatches

| Element | Consistent | Mismatch |
| --- | --- | --- |
| Navigation | The same three destinations as a bottom bar or rail | None |
| Episode rows | Same title, metadata and progress pattern | Artwork appears in the large-screen preview, but not in Playlist detail |
| Starting playback | Row Play sits at the trailing edge | Episode detail offers “Play now” and “Resume” together |
| Sheets | Same handle, title and action placement | Title and first option sit close together, while options are loose |
| Connection notice | Same wording everywhere | It appears once per pane and ignores the detail column's alignment |
| Episode actions | Same verbs in rows and menus | The overflow repeats the visible Download action |
| Queue badge | Same “1 / 4” on all Artwork | It does not follow the system font scale |

The change from 45 minutes to 37:20 after playback starts is a fixture artefact. Every fixture Episode uses the same MP3.

## 2. Checklist

### Phone, all 81 IDs

**Pass, 60**

- **FLOW-01, 02, 03, 04, 06, 07**
- **KEY-01, 04, 06, 08**
- **DLG-01, 02, 03, 04, 05, 07, 09**
- **CTRL-03, 04, 05, 06, 07, 08**
- **LIST-02, 03, 06**
- **DATA-01, 04, 05, 06**
- **DRAG-01, 03**
- **PTR-04**
- **APPEAR-03, 04, 09, 10**
- **TYPE-02, 05, 06, 07, 08**
- **COPY-01, 02, 03, 04**
- **AX-01, 02, 04, 05**
- **START-01, 02, 03, 04, 05, 06**
- **EDIT-02, 05**
- **WIN-03, SET-01**

**Fail, 1**

- **TYPE-03, minor.** The queue badge carries caption-size text of about 11sp and ignores system text enlargement.

**Not observed, 10**

| ID | Missing evidence |
| --- | --- |
| KEY-07 | Page, Home, End and Space scrolling |
| LIST-07 | Arrow-key and type-to-select behaviour in lists |
| DRAG-05, DRAG-06 | A live drag, including cues and autoscroll |
| PTR-03 | Pointer shape. The source sets no custom pointer icons |
| APPEAR-05 | Reduced-motion behaviour |
| APPEAR-11 | Sampled transition frames |
| RESP-01, RESP-02 | Timed responses and timed typing |
| FOOT-02 | Frame timing during scrolling |

**Not applicable, 10**

| ID | Reason |
| --- | --- |
| CTRL-02 | No checkbox hierarchy |
| LIST-01, LIST-04, LIST-05 | No outline, dense columns or disclosure tree |
| COPY-05 | No generated content |
| START-07 | No account creation in the app |
| TOOL-06, SIDE-03 | No toolbar or pane that people can hide |
| FLOW-05, SIDE-04 | No paired panes at this width |

**Passes with partial support.** These count as covered, but were not fully exercised.

| ID | What supports it |
| --- | --- |
| KEY-01 | Tab, focus, submit and shortcuts worked in the sampled flows. Not every control was reached by keyboard |
| KEY-06 | Source uses Ctrl with letter keys only. No other keyboard layout was tested |
| FLOW-03 | Versioned draft writes in `FormDraftState.kt`. No late completion was forced |
| DATA-06 | Drafts, detail and playback returned. Scroll position after process death was not measured |
| LIST-03 | Sort choices in the View editor and View descriptions |
| DRAG-01, DRAG-03 | “Move up” and “Move down” alternatives and an Undo record in source. No drop was performed |
| DLG-02, 03, 05 | Source strings and the few dialogs reached |
| CTRL-08 | Download progress and stopping in `AndroidDownloads.kt` |
| START-04, START-05 | Notification permission is explained at the first download in `IncomingContent.kt:30-47` |
| EDIT-05 | Show notes and podcast details are selectable in source |
| AX-01, AX-04 | Names, roles, values and custom actions in the trees and source. Live TalkBack and Switch Access were not run |

### Tablet and fold differences

| ID | Tablet | Fold |
| --- | --- | --- |
| FLOW-01 | **Fail, major.** The notice leaves and the list moves 48dp | Pass in captured flows |
| FLOW-05 | Pass. Pane headers share a top edge | Pass |
| SIDE-04 | Pass. The open item stays highlighted in its list | Pass |
| WIN-03 | Pass, including rotation and one freeform window | Pass across flat, book, tabletop and cover |
| TYPE-03 | Fail, minor | Fail, minor |

SIDE-04 has one caveat. The large-screen Playlists root previews the active Playlist without marking its row. I treated that as a preview rather than a selection. All other verdicts match the phone.

| Total | Pass | Fail | N/O | N/A | Coverage |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phone | 60 | 1 | 10 | 10 | 85.9% |
| Tablet | 61 | 2 | 10 | 8 | 86.3% |
| Fold | 62 | 1 | 10 | 8 | 86.3% |

### Android signals

| Signal | Phone | Tablet | Fold | Evidence |
| --- | --- | --- | --- | --- |
| L1 Navigation | Pass | Pass | Pass | Three destinations in a bottom bar or rail. Up appears only on inner screens |
| L2 Visual language | Pass | Pass | Pass | Consistent Material 3 with PodList blue. The heavy skip icons are a weakness |
| L3 Density and system frame | Pass | Pass | Pass | 48dp targets, clear system edges and essential content kept at 200%. The badge is a narrow exception |
| B1 System navigation | Pass | Pass | Pass | Back follows the task. Predictive Back exists in source, but its animation is N/O |
| B2 Preferences and access | Pass | Pass | Pass | Light, dark, contrast, 200% type and labelled trees. Live TalkBack is N/O |
| B3 System surfaces and lifecycle | Pass | Pass | Pass | F9 recovery observed. Sharesheet, notification channel and three launcher shortcuts are in source. No widget |
| L4 Uses the window | – | Pass | Pass | Rail, list and detail, and a 592dp content limit. Tablet space is used unevenly |
| B4 Input parity | – | Pass | Pass | Hover tooltip, right-click menu, visible focus and shortcuts. Pointer zoom and stylus are N/O |
| B5 Windowing and transfer | – | Pass | Pass | Tablet freeform window and rotation; fold rotation. Split screen and live file drop are N/O |
| B6 Connected displays | – | N/O | N/O | Not captured |
| L5 Fold-aware layout | – | – | Pass | Panes and controls clear the hinge in book and tabletop |
| B7 Fold continuity | – | – | Pass | Playback, detail, the “Weekend” draft and the Search query survive |
| B8 Cover and inner displays | – | – | Pass | The cover uses a real compact layout in light, dark and 200% |

Fold results apply to the named emulator profile. Physical hinge feel is N/O.

## 3. Grades

A major failure caps its category at 6.9. Overall can't exceed the lowest category by more than 2.0.

### Phone

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 7.7 | Clear title, body and metadata roles that reflow at 200%. The fixed badge fails TYPE-03 |
| Hierarchy | 7.2 | The current Entry is marked by text, bar and tint. Views and Playlists roots leave over half the screen empty |
| Spacing | 7.2 | A steady 16dp edge and good row rhythm. Sheet titles are cramped against loose options |
| Color & contrast | 7.9 | Restrained blue and a strong dark theme, with all sampled text above 4.5:1. Sleep chip outlines are faint |
| Iconography | 7.0 | Familiar symbols with tooltips. The custom skip icons look heavier than the rest |
| Consistency & polish | 7.7 | **Stability 8.0: light 8.0, dark 8.0, 200% 7.9.** No unprompted movement, but the notice has the same risk in code |
| Clarity | 7.1 | Good empty states and errors. “Play now” beside “Resume” is hard to tell apart |
| Interaction & feedback | 7.8 | Undo, Redo, inline correction and draft recovery work. Drag, timing and TalkBack are unproven |
| Platform fit | 8.0 | Looks 8.0, Behaves 8.0. (8.0 + 2 × 8.0) ÷ 3 = 8.0 |
| **Overall** | **7.5** | A calm, dependable app with a plain home and a player that identifies Episodes weakly |

**Limit.** Iconography at 7.0 allows an Overall of up to 9.0, so it does not bind. No category cap applies. The holistic result reflects the sparse roots and ambiguous player.

### Tablet

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 7.6 | The same clear roles and a comfortable reading width. The fixed badge looks smaller still on this display |
| Hierarchy | 7.1 | List and detail keep context. The expanded player has large areas with no title or useful content |
| Spacing | 6.8 | The 592dp detail column leaves about 140dp blank on the right. Mini player controls form a small cluster on a 1200dp bar |
| Color & contrast | 7.9 | Same strong palette and measurements as the phone |
| Iconography | 7.0 | Same symbols and weight mismatch |
| Consistency & polish | 6.7 | **Stability 6.5: light 5.8, dark 7.8, 200% 7.8.** FLOW-01 fails in light. The notice is also doubled and misaligned |
| Clarity | 7.0 | Useful context beside lists. The Playlists preview repeats content and needs an extra “Open Playlist” step |
| Interaction & feedback | 7.8 | Hover, right-click, keyboard and recovery work. Entries open in the player without moving the transport |
| Platform fit | 7.9 | Looks 7.7, Behaves 8.0. (7.7 + 2 × 8.0) ÷ 3 = 7.9 |
| **Overall** | **7.2** | A capable large-screen app, weakened by unstable notices and uneven use of space |

**Limit.** FLOW-01 caps the stability score and Consistency & polish at 6.9. The result is 6.7 because the same notice is also duplicated and misaligned. That permits an Overall of up to 8.7, so the Overall ceiling does not bind. The failure still lowers my holistic score, since it happens in the main task.

### Foldable

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | 7.6 | Scales well on both displays. Narrow detail text can wrap to four lines at 100%, and the badge stays fixed |
| Hierarchy | 7.3 | Book and tabletop give content and controls clear regions. Tabletop shows only about three Episodes |
| Spacing | 7.5 | Content clears the hinge well. At 200% the “Playlists” rail label nearly touches the next pane |
| Color & contrast | 7.9 | The palette holds on the inner and cover displays |
| Iconography | 7.0 | Same symbols and weight mismatch |
| Consistency & polish | 7.8 | **Stability 8.1: light 8.1, dark 8.1, 200% 8.0.** Posture changes keep the task, with no unprompted movement |
| Clarity | 7.1 | The cover has a clear empty Search result. Play and Resume remain ambiguous |
| Interaction & feedback | 8.0 | Playback, drafts and Search continue across postures. Physical hinge use is unproven |
| Platform fit | 8.3 | Looks 8.2, Behaves 8.3. (8.2 + 2 × 8.3) ÷ 3 = 8.3 |
| **Overall** | **7.6** | The best-adapted target, with real posture layouts and reliable continuity |

**Limit.** Iconography at 7.0 allows up to 9.0, so it does not bind. No category cap applies.

**By display and posture**

| State | Judgement |
| --- | --- |
| Flat | Good list and detail, though the detail column is narrow |
| Book | Strongest layout. The hinge becomes a natural pane boundary |
| Tabletop | Player is excellent. Browsing works, but shows few rows |
| Cover | A proper phone layout, including dark and 200%, with state preserved |

### Comparison with Android references

These compare Looks only, because that is what the reference scores measure.

| Target | PodList | References |
| --- | ---: | --- |
| Phone | 8.0 | Niagara 8.1, BuzzKill 7.3 |
| Tablet | 7.7 | Google Calendar 8.1, Solid Explorer 7.5 |
| Fold | 8.2 | Google Calendar 8.0 |

The fold edges past Calendar because its captured book and tabletop layouts respond to the hinge.

## 4. Ranked findings

### Defects

**1. Major · Tablet · The connection notice moves the Playlist**

- **Evidence:** `tablet/light/11-f1-02-queue` → `12-f1-03-playing`.
- **Measured:** The person taps Play and the “Server unreachable” notice leaves. 35 of 46 shared nodes move up 48.0dp. The first Entry's button goes from y 232.5 to 184.5.
- **Effect:** A second tap at the same place mostly misses. The lowest 10dp of the old button now belongs to the next Entry's Play button.
- **Check:** FLOW-01.
- **Cause:** `PodListScreens.kt:341-344` inserts the notice in the shared top bar with no reserved space.
- **Fix:** Show one notice per window in a place that does not push content, such as a bottom message or a reserved slot.
- **Scope:** Phone and fold share this code. Neither showed the notice, so there it is an implementation risk and not an observed failure. The evidence does not explain the connection failure itself.

**2. Minor · Tablet · The same notice is doubled and misaligned**

- **Evidence:** `tablet/light/11-f1-02-queue`.
- **Measured:** The notice appears in both panes. In the detail pane its text starts 30dp left of the content, and “Try again” ends 142dp past the content's right edge.
- **Principle:** Alignment and one message per condition. This is not a separate checklist failure.
- **Cause:** Each pane draws its own full-width notice outside the 592dp content limit in `AdaptiveFrame.kt:199`.
- **Fix:** The single window-level notice from finding 1 removes both problems.

**3. Minor · All targets · The queue badge ignores text size**

- **Evidence:** Mini player in `player` and `large` on each target; `fallback/<target>/1-mini`.
- **Measured:** “1 / 4” is about 11sp with a cover and 10sp without one. It is the same pixel size at 100% and 200%.
- **Check:** TYPE-03.
- **Cause:** `ArtworkImage.kt:496-523` fixes the font scale at 1.
- **Fix:** Move the position beside the Artwork as normal scaled text. This keeps podcast and Episode names hidden, as the owner chose.

### Design weaknesses

These are judgements, not failed checks.

| # | Target and evidence | Problem | Smallest useful fix |
| ---: | --- | --- | --- |
| 4 | All, Episode detail, `light/32-f2-03-episode` | “Play now” and “Resume” appear for one in-progress Episode. One adds it to the active Playlist and the other plays an existing Entry | Make Resume the one main action. Put “Play in “Default”” in the menu |
| 5 | All, `player/02-f4-02-expanded` | Sighted listeners get only Artwork, position and date. TalkBack gets the full name | Keep names off the main face, but show them when the Artwork or Episode control is opened |
| 6 | Phone, `light/10-f1-01-playlists`, `light/40-f3-01-views` | More than half of each root is empty and no Episodes are shown | Preview a few Episodes from the first View and the active Playlist |
| 7 | Tablet, Playlist detail and mini player | The detail column sits left with about 140dp blank, and mini controls are lost in a wide bar | Centre the column, or use the space for a supporting pane. Align the controls to the content |
| 8 | Tablet and fold, Playlists root | The preview repeats the Playlist, adds an “Open Playlist” step and marks no row | Open the active Playlist directly and highlight it |
| 9 | Phone at 200%, `large` | The mini player and navigation bar take about the bottom fifth of the screen | Let the mini player shrink while scrolling |
| 10 | Fold, flat at 100% and 200% | Detail titles wrap to four lines, and a rail label nearly touches its pane | Give detail more width and add space beside the rail |
| 11 | All, Sleep sheet | Chip outlines are 1.55:1 in light and 1.84:1 in dark | Use the existing text-field outline colour |
| 12 | All, player and sheets | Skip icons look heavy, sheet titles are cramped, and the overflow repeats Download | Match icon weight, even out the gaps and remove the duplicate |

### Owner choices and their cost

- **Three destinations:** They work well as both a bar and a rail. The cost is the empty phone roots, which previews could solve.
- **View terminology:** It is used consistently and explained by the rule under each name. New listeners still need to learn it.
- **PodList blue:** It is distinctive, restrained and accessible in every sampled text pair.
- **Artwork-led player:** It is calm, but a cover can't distinguish two Episodes of one podcast. The spoken name prevents a TalkBack failure. People who rely on sight still lose that information, especially with generated covers or low vision.

## 5. Best opportunity for each target

| Target | Opportunity | What a better side-by-side result would show |
| --- | --- | --- |
| Phone | Make Views and Playlists useful at a glance by previewing Episodes | A listener can start the right Episode from the first screen, with no more visual noise |
| Tablet | Use the spare width for steady context, and take the notice out of the content flow | The Playlist stays at the same position when the connection changes, and the player area carries useful information |
| Fold | Give each posture its best reading width and more useful rows | Flat detail titles take two lines, and tabletop browsing shows more than three Episodes without crossing the hinge |

## 6. Evidence gaps

- **Interaction:** Live TalkBack, Switch Access, dragging, file drops, pointer shape, stylus and pointer zoom.
- **Motion and speed:** Predictive Back animation, reduced motion, transition frames, response time, typing delay and scroll smoothness.
- **Windows:** Split screen and connected displays. Only one freeform window was captured.
- **Appearance:** Dark with high contrast.
- **Hardware and service:** Physical hinge feel, real audio, publisher behaviour, production sync and release-build footprint.
- **Connection notice:** It was never shown on the phone or fold. Those FLOW-01 passes cover only the captured flows.

No app code was changed. No build, device, capture, delegation, commit or sync was run.
