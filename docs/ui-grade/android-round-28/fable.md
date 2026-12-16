# PodList for Android, round 28: fable

Independent full audit of the phone, tablet and foldable targets. Evidence paths are relative to `podlist-grading/android-28/` unless noted. Source paths are relative to `frozen/apps/android/app/src/main/kotlin/app/podlist/`.

## Calibration

Scored before opening any PodList image, from the two PNGs at full size.

| Image | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Things `02-project-headings` | 9.1 | 9.2 | 9.1 | 7.9 | 8.6 | 9.0 | 8.8 |
| BBEdit `30-settings-menus-and-shortcuts` | 7.3 | 7.0 | 7.2 | 7.8 | 6.2 | 7.0 | 7.4 |

## Results

| Target | Overall | Platform fit | Coverage | Core failures | Limiting category |
| --- | ---: | ---: | ---: | --- | --- |
| Phone | **7.4** | 7.7† | 63/71 (88.7%) | KEY-04 major, APPEAR-10 minor | Interaction & feedback 6.9, capped from 7.7 |
| Tablet | **7.1** | 7.5† | 65/73 (89.0%) | KEY-04 major, APPEAR-10 minor | Spacing 6.8 |
| Foldable | **7.3** | 7.9† | 65/73 (89.0%) | KEY-04 major, APPEAR-10 minor | Interaction & feedback 6.9, capped from 7.6 |

† Some behaviour signals are partial: the audit has no live TalkBack, physical hardware or connected display evidence.

## Disclosures

- **Images opened: 321.** That is 319 PodList frames (106 phone, 115 tablet, 98 fold) and the two calibration images. 85 PodList frames came from APKsim and 234 from the emulators, including nine supplement frames. Most were viewed as labelled contact sheets reduced from the original PNG. Selected frames were opened at or near full size. Pixel measurements used the original PNGs.
- **Reliance on trees alone.** The text-contrast, target-size and name sweeps covered every emulator PNG and XML pair, including frames I didn't open as images. The fixed-position measurements also used the trees. Every visual judgement below cites a frame I opened.
- **Prior exposure.** Automatic startup context showed project memories about builds, deployment and the grading process, git file names, and commit subjects that mention earlier audits. I saw no PodList score. I opened no other review, past grade, issue or history. A listing showed that `astra.md` exists beside this report; I did not open it.
- **Not opened.** Optional guideline files `contrasts.md` and `worked-critique.md`, and the individual grades for Niagara, BuzzKill and Solid Explorer. Their scores come from the indexes.

## Frame

- **Task.** Find Episodes through Views or Library, build Playlists, control playback.
- **Build.** Version 0.1.0 debug, SHA-256 `bb6fb6bb…b6f03`, target API 37, Compose BOM 2026.09.00, Material 3 1.4.0.
- **Runtimes.** Emulated Pixel 7, Pixel Tablet and Pixel 9 Pro Fold on Android 16, plus a flat Android 17 simulated run.
- **Windows.** Phone 411 × 914 dp. Tablet 1280 × 800 dp. Fold inner about 852 × 883 dp, with the cover display captured separately.
- **Owner choices respected.** Three destinations, View terminology, PodList blue, and players without visible podcast or Episode names. Their costs are scored and every proposal stays inside them.
- **Integrity.** All seven image manifests and the frozen source manifest verified with no bad file. `inventory.tsv` has 726 rows.
- **Runtime choice.** All 93 anchors in `comparison.tsv` are within 2 dp, so simulated `visual` frames were valid for every target and flow. Emulator frames decided system edges, keyboard, focus, input, 200% type and folding.

## Flows and measurements

| Flow | Result on all three targets unless stated | Evidence |
| --- | --- | --- |
| F1 play from a Playlist | The tapped row gains “Now Playing” and a progress track. Its title moves down 20.5 dp while its Play button holds. Lower rows move 12.6 dp on phone, 4.5 on tablet and 33.6 on fold. The person caused the change. Pausing moves nothing. | `light/11`, `12`, `12b` |
| F2 podcast, Episode, Add | Closing the Add sheet moves nothing. Back returns to the same place. | `light/31`–`37` |
| F3 View and Add | Same. | `light/40`–`44` |
| F4 player, Sleep, Entries | Closing Sleep and the Playlist menu moves nothing in light, dark or 200%. | `player`, `dark`, `large/01`–`07` |
| F5 Search | Results stay above the keyboard. “quiet” gives 1 Episode. | `editing/10`–`15` |
| F6 draft across a window change | “Weekend” survives rotation or folding and a background return. **This is not a kill**: `extra.log` still shows a process ID afterwards. | `editing/22`–`26` |
| F7 select, F8 tabs | Ctrl+A gives “5 selected”. Changing tabs moves no shared element. | `probes/02`, `03`, `07`–`10` |
| F9 draft across process death | A real kill. Process IDs: phone 12223 → none → 12442, tablet 13134 → none → 13372, fold 14596 → none → 14815. “Outdoors” returned each time. | `lifecycle.log`, `lifecycle/03` |
| F10 validate, submit, Undo, Redo | Duplicate name shows an inline error and disables Create. Enter submits. Ctrl+Z and Ctrl+Shift+Z work. History stays in the toolbar after the snackbar leaves, with no movement. | `feedback/01`–`05`, `supplement` |

**Other checks**

- **Text contrast.** I measured 8,745 text nodes. No uncovered, enabled text fell below 4.5:1. The values below that were disabled labels, text behind a sheet or scrim, or text clipped at an edge.
- **Progress track.** 4.25:1 on a plain row, 3.93:1 on the current row, 4.39:1 on a selected row, 3.66:1 on the mini player. All pass 3:1. The 1.32 fold reading in `measurements.log` is a sampling artefact; I measure 4.39.
- **Names.** 9,209 clickable nodes. Seven had no name, and all seven were rows clipped to a sliver by a scroll edge. **No unnamed action.**
- **Targets.** Every control below 48 dp in the trees was clipped by a scroll edge. **No undersized target.**
- **Focus.** Tabs and icon buttons have a 2 dp outline at 5.55:1 or better in light and 8.98:1 in dark. Standard buttons have no outline (finding 1).
- **System contrast.** Pixels changed, from `#2b50c8` to `#002781`. This is a verified change.
- **Window geometry.** The tablet probe is a real 388 × 690 dp freeform window. The fold reported HALF_OPENED in book and tabletop positions.
- **Tests.** Six instrumentation tests passed per device; the tablet result is the repeat run. Local reports show 104 unit tests with no failures. I read the layout and stability test names and the relevant source, and I credit them only as implementation evidence.

## Cross-screen inventory

| Element | What is consistent | Mismatch |
| --- | --- | --- |
| Navigation | Same three labelled items, outlined then filled | The rail dims during a draft but the list beside it stays live (finding 4) |
| Top bar | Back on inner screens, actions trailing, settings gear on roots | Podcast page alone shows a solid green check, the strongest shape in the bar |
| Episode rows | Title, metadata, Add then Play | Entries in a Playlist lose their artwork and gain a handle, though the tablet preview of the same list shows artwork |
| Play state | Mini and expanded player swap Play and Pause | The “Now Playing” row keeps a ▶ while audio plays (finding 3) |
| Main action | Trailing in the bottom footer for Create, Start timer and Add | None |
| Undo | Snackbar, then the same toolbar slot | None |
| Empty states | One message and an optional action | Opened Playlist offers Find Episodes; the preview of an empty Playlist does not |
| Making a Playlist active | Same operation in code | Two names: “Make active” and “Switch Playlist” |

## Core checklist

All 81 IDs are accounted for. (C) marks a pass that rests on source, not on a captured interaction.

### Phone: 61 pass, 2 fail, 8 N/O, 10 N/A

**Fail**

- **KEY-04, major.** Order and reverse order are correct and new input tasks focus their field. Standard buttons have no visible focus indicator. See finding 1.
- **APPEAR-10, minor.** The dark Playlist menu merges with the sheet behind it. See finding 5.

**Pass**

- **Flow:** FLOW-01, FLOW-02, FLOW-03 (C), FLOW-04, FLOW-06, FLOW-07
- **Keyboard:** KEY-01 (C, with Tab, Enter and Ctrl shortcuts observed), KEY-06, KEY-08
- **Dialogs:** DLG-01, DLG-02 (C), DLG-03 (C), DLG-04 (C), DLG-05 (C), DLG-07, DLG-09
- **Controls:** CTRL-03, CTRL-04, CTRL-05 (C), CTRL-06, CTRL-07
- **Lists:** LIST-02, LIST-03 (C, sort order is in the View editor), LIST-06
- **Data:** DATA-01, DATA-04, DATA-05, DATA-06 (route and draft observed after a kill; scroll C)
- **Drag:** DRAG-01, DRAG-03, DRAG-05, DRAG-06, all (C). Move up and Move down are visible menu commands.
- **Pointer:** PTR-04
- **Appearance:** APPEAR-03, APPEAR-04, APPEAR-09
- **Type:** TYPE-02, TYPE-03, TYPE-05, TYPE-06 (C for long notes), TYPE-07, TYPE-08
- **Copy:** COPY-01, COPY-02 (C), COPY-03, COPY-04
- **Accessibility:** AX-01, AX-02, AX-04 (C), AX-05
- **Starting:** START-01 (untimed), START-02, START-03, START-04 (C), START-05 (C), START-06
- **Other:** EDIT-02, EDIT-05 (C), WIN-03, TOOL-06, SET-01

**N/O**

- KEY-07 and LIST-07: no Page, Home, End or arrow-key run
- PTR-03: pointer shape not captured
- APPEAR-05: no reduced-motion run. Compose normally follows the system animation scale, but nothing here shows it.
- APPEAR-11: no frames sampled during loading or transitions
- RESP-01, RESP-02, FOOT-02: no timings

**N/A**

- FLOW-05 and SIDE-04: no paired panes
- CTRL-02, CTRL-08, LIST-01, LIST-04, LIST-05, COPY-05, START-07, SIDE-03: no checkbox tree, generation, columns, outline, generated content, account creation or hideable navigation pane

### Tablet: 63 pass, 2 fail, 8 N/O, 8 N/A

Same verdicts as the phone, with these differences.

- **FLOW-05 becomes Pass.** List and detail bars share a top edge. Player halves are centred on each other.
- **SIDE-04 becomes Pass, with a concern.** An opened item stays highlighted, including on its inner Episode. At the root, the right pane previews “New this week” with no row highlighted. The preview names its source, so I treat it as a shortcut and not a hidden selection.
- **WIN-03** also covers portrait and the real 388 dp window.
- **PTR-03 stays N/O.** Hover fill and the secondary-click menu were observed, but not the pointer shape.

### Foldable: 63 pass, 2 fail, 8 N/O, 8 N/A

Same verdicts as the tablet, with these differences.

- **WIN-03** also covers book, tabletop, cover, dark cover and enlarged cover.
- **FLOW-01** passes, but with the largest movement. Wrapping at this width moves lower rows 33.6 dp when Play is tapped.

Coverage is (pass + fail) ÷ (pass + fail + N/O): phone 63/71, tablet 65/73, fold 65/73.

## Android signals

| Signal | Phone | Tablet | Fold | Evidence |
| --- | --- | --- | --- | --- |
| L1 Navigation | Native | Native | Native | Bottom bar or rail with three destinations; no Up at roots. `light/00`, `fold/behaviour/07-2-closed` |
| L2 Visual language | Native | Native | Native | Consistent Material 3 with an independently toned dark theme. `dark/*` |
| L3 Density and frame | Native | Native | Native | 48 dp targets, 12 sp minimum, 200% reflow, controls clear of keyboard and gesture area. `large/*`, `editing/23` |
| B1 System Back | Native (partial) | Native (partial) | Native (partial) | The capture scripts send the system Back key, and it closed sheets, menus and pages in order. Predictive Back is enabled in the manifest and handled in the player (C). No gesture progress captured. |
| B2 Preferences and access | Native (partial) | Native (partial) | Native (partial) | System, Light and Dark, 200% type, system contrast, full names and roles. Live TalkBack and language N/O. |
| B3 Surfaces and lifecycle | Native (partial) | Native (partial) | Native (partial) | Process death verified. Sharesheet, media session, notification channel, contextual permission and launcher shortcuts are (C). |
| L4 Uses the window | — | Native | Native | Rail, list-detail, 592 dp detail column, capped sheets. `tablet/light/31` |
| B4 Input parity | — | Adapted | Adapted | Hover, secondary click and Ctrl shortcuts work. Buttons lack visible focus. No playback shortcut is listed. `behaviour/11-*`, `feedback/12-dark-next` |
| B5 Windowing and transfer | — | Native (partial) | Native (partial) | Tablet freeform window keeps its Playlist and becomes a bottom-bar layout. OPML drop is (C). Fold freeform N/O. `tablet/probes/11-window-request` |
| B6 Connected displays | — | N/O | N/O | Not captured |
| L5 Fold-aware layout | — | — | Native | Book splits list and detail at the fold. Tabletop puts artwork or the list above it and controls or detail below. `fold/behaviour/03-*`, `07-*` |
| B7 Fold continuity | — | — | Native | Playback ran from 0:36 to 1:30 through four postures. Podcast and draft survived. `fold/behaviour/03-0`–`03-3`, `fold/editing/24` |
| B8 Cover and inner | — | — | Native | The cover gets a real phone layout, including dark and 200%. `fold/probes/11`–`16` |

Physical hinge feel is N/O.

## Grades

Platform fit is (Looks + 2 × Behaves) ÷ 3, so Behaves carries most of the score. No platform cap applies on any target.

### Phone

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | **7.9** | Roboto with clear 20/17/14 sp roles. 200% reflows without clipped controls (`phone/large/05`, `22`). Metadata leaves a trailing “·” when it wraps. `adaptability` |
| Hierarchy | **7.4** | Play leads in the player and on Episode pages. The Podcast header puts the first Episode at about 370 dp of 914 (`phone/light/31`). `content-first` |
| Spacing & layout | **7.6** | One 16 dp content edge, steady rows, good landscape player. Landscape podcast shows one row. `craft` |
| Color & contrast | **7.6** | Light 7.7, dark 7.5. Every text check passes and blue stays an accent. The dark menu has almost no edge. `accessibility` |
| Iconography | **7.3** | Consistent weight and labelled main actions. Three similar list glyphs carry Add, Playlist and Entries. The green check is icon-only. `conventions` |
| Consistency & polish | **7.6** (stability **7.9**) | Stability: light 7.9, dark 8.1, 200% 8.1. Light is lower because Play shifts rows below it. The Strong band allows up to 8.9, so it doesn't limit this score. `stability` |
| Clarity | **7.1** | Specific labels, strong empty states and Undo messages. The player can't say which Episode is playing, and its row shows ▶ while it plays. `feedback` |
| Interaction & feedback | **6.9** | 7.7 before the KEY-04 cap. Durable drafts, Undo and Redo, inline validation. `keyboard-efficiency` |
| Platform fit | **7.7†** | Looks 7.9, Behaves 7.6. `conventions` |
| **Overall** | **7.4** | Ceiling 8.9 (lowest category 6.9 + 2.0). It serves the task well and feels at home. Clarity of the playing Episode holds it down most. It sits just above Niagara (7.2) for depth and recovery, without Niagara's visual distinction. |

### Tablet

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | **7.7** | Same roles; titles mostly fit on one line. The scale doesn't grow with the larger canvas. `craft` |
| Hierarchy | **7.0** | Clear list, detail and transport. The root opens on “No Episodes match this View” and the preview repeats the list without its controls. `content-first` |
| Spacing & layout | **6.8** | Reading widths are capped well. 142 dp of empty space separates list text from detail text, and tinted bars end mid-pane. Playlist pages leave the lower half empty. `craft` |
| Color & contrast | **7.4** | Light 7.5, dark 7.3. Contrast passes. Tinted blocks expose hard edges in light. `accessibility` |
| Iconography | **7.3** | As on the phone; rail labels remove doubt. `conventions` |
| Consistency & polish | **7.1** (stability **8.0**) | Stability: light 8.0, dark 8.1, 200% 8.1. The Strong band does not limit it. A dimmed rail beside a live list and floating bars cost polish. `stability` |
| Clarity | **7.1** | Selection stays highlighted through inner pages. The same missing playing identity, despite ample room. `feedback` |
| Interaction & feedback | **6.9** | 7.5 before the KEY-04 cap. Hover, secondary click, Ctrl+A and Undo work. Focus matters more here. `keyboard-efficiency` |
| Platform fit | **7.5†** | Looks 7.6, Behaves 7.5. Rail, panes and the resized window are right. `adaptability` |
| **Overall** | **7.1** | Ceiling 8.8 (lowest category 6.8 + 2.0). A sound adaptation that still reads as a phone column beside a list. It is close to Solid Explorer (7.2) and above Google Calendar (6.9), with less payoff from the width than Solid Explorer. Spacing holds it down most. |

### Foldable

| Category | Score | Evidence and principle |
| --- | ---: | --- |
| Typography | **7.6** | Roles hold on cover and inner displays. Entry titles and metadata wrap to four lines in the narrow detail pane (`sim/fold/light/14`). `adaptability` |
| Hierarchy | **7.2** | Tabletop and book layouts give each half one job. Flat Entries drops the transport and leaves the lower half blank. `content-first` |
| Spacing & layout | **7.1** | Panes fill the inner display with little waste. The flat player floats in tall empty space. The tabletop bar tint ends mid-pane. `craft` |
| Color & contrast | **7.5** | Light 7.6, dark 7.4. Cover dark checked. Same dark menu edge problem. `accessibility` |
| Iconography | **7.3** | Same set; Search moves cleanly into the short tabletop bar. `conventions` |
| Consistency & polish | **7.4** (stability **7.6**) | Stability: light 7.6, dark 8.0, 200% 8.0. Light is lowest because of the 33.6 dp row movement. The Strong band does not limit it. `stability` |
| Clarity | **7.1** | The task stays recognisable in every posture. The same playing-state gaps. `feedback` |
| Interaction & feedback | **6.9** | 7.6 before the KEY-04 cap. Playback, drafts and place survive folding. `forgiveness` |
| Platform fit | **7.9†** | Looks 7.9, Behaves 7.9. The strongest of the three. `adaptability` |
| **Overall** | **7.3** | Ceiling 8.9 (lowest category 6.9 + 2.0). Posture work is better than Google Calendar's graded foldable (6.8). The flat inner player doesn't yet match it, which holds the result down most. |

**By layout on the foldable.** Book and tabletop are the best layouts at about 7.6. The cover matches the phone at about 7.4. The flat inner display is weakest at about 7.0 because of wrapped rows, the empty player space and the missing transport. These are guides to the Overall, not separate grades.

## Findings

### Defects

**1. Focused buttons have no visible focus indicator. Major, KEY-04. All targets.**
- **Evidence:** `*/feedback/12-dark-next.png`. The tree reports focus on Find Episodes and nothing on screen is outlined.
- **Measured:** the fill changes from `#434659` to `#535669`, only **1.29:1**. Tabs beside it get an 8.98:1 outline. The 10% state layer predicts 1.22:1 for light tonal buttons and 1.25:1 for light filled ones. Light was calculated, not captured.
- **Cause:** `keyboardOutline()` in `EditorComponents.kt` is applied to tabs, rows, icon buttons and navigation. `Button`, `FilledTonalButton`, `OutlinedButton` and `TextButton` rely on the default tint. That includes Play now, Create Playlist, Play next and Start timer.
- **Fix:** add the same 2 dp outline, with a small offset and the button's shape, to shared button wrappers. Test one filled, one tonal and one text button in both themes.

**2. The dark Switch Playlist menu disappears into its sheet. Minor, APPEAR-10. All targets.**
- **Evidence:** `*/dark/05a-switch-choices.png`.
- **Measured:** **1.03–1.06:1** between the menu and its surroundings, with no visible shadow or border. The dark Entry menu is 1.13–1.14:1 on the page background.
- **Cause:** the menu's `surfaceContainer` is nearly the same tone as the sheet and current row.
- **Fix:** use `surfaceContainerHighest` for menus in dark, or add a 1 dp `outlineVariant` border.

### Design problems with a task cost, outside the checklist

**3. The playing row says Play, and the Entries page has no Pause on phone or flat fold. Medium.**
- **Evidence:** `*/light/12-f1-03-playing.png` shows “Now Playing” beside ▶ while the mini player shows Pause. `phone` and `fold/player/05-f4-05-up-next` contain no Pause or skip control. The tablet keeps them.
- **Cost:** a listener reordering the queue must go Back or collapse the player to pause.
- **Cause:** `EpisodeRow` always draws `ic_play`. `PlayerPresentation.kt` replaces the whole player below 1000 dp of player width.
- **Fix:** show Pause on the row that is playing. Keep a compact −15, Play/Pause, +30 row at the foot of Entries.

**4. Drafting locks the rail but not the list beside it. Medium. Tablet and fold.**
- **Evidence:** `tablet/editing/23` and `fold/editing/23`. The rail is disabled. The trees show New Playlist and Settings as enabled, and the list rows look unchanged.
- **Cost:** the lock looks like a mode but doesn't explain itself or cover the nearest exits. In code those rows still navigate; I didn't see one tapped.
- **Cause:** `ContextualMode` in `Selection.kt` sets `lockRail` while editing, and only the rail in `AdaptiveFrame.kt` reads it.
- **Fix:** drafts already survive leaving, so unlock the rail. If the lock must stay, apply it to the list too and say why.

**5. Now Playing gives sighted listeners less than TalkBack. Medium, an effect of an owner choice. All targets.**
- **Evidence:** `*/light/13-f1-04-expanded.png` shows artwork, the Playlist name and “Episode · Nov 5”. The accessible name is “Deep Field · The quiet edge of the solar system”.
- **Cost:** two Episodes of one show look the same except for the date, and failed artwork falls back to initials. Someone with low vision who doesn't use a screen reader has no visible name.
- **Fix within the choice:** keep names out of the player, and make the queue the place that answers “which one?”. On tablet, show Entries beside the player by default. On phone, reveal the top of the queue below the controls.

**6. Tinted bars end in the middle of the tablet pane. Minor. Tablet, and tabletop on fold.**
- **Evidence:** `tablet/probes/05-scrolled`, `tablet/feedback/16-help`, `tablet/editing/23`, `fold/probes/05b`. The tint covers x 602–1194 dp of a 1280 dp window, leaving 86 dp untinted to its right, and runs up behind the status bar.
- **Cause:** `DetailColumn` constrains the whole `Scaffold`, not just its content.
- **Fix:** let bar backgrounds fill the pane and keep their contents in the 592 dp column.

**7. The tablet root spends its best space on a weaker copy. Minor. Tablet and fold.**
- **Evidence:** `tablet/editing/21` and `tablet/light/12`. The “Default” preview lists the same Entries as the opened Playlist, without Play, progress or reordering. With the fixture, Views opens on an empty result first.
- **Fix:** put Play on preview rows, and lead with Episodes when the first View is empty.

**8. The podcast page delays its Episodes and has no artwork. Minor. Phone and fold.**
- **Evidence:** `phone/light/31`. The first Episode starts at about 370 dp. `behaviour/07` landscape shows one row.
- **Fix:** set 56 dp artwork beside the name and author. Move Search into the bar when height is short, as tabletop already does.

**9. Metadata wraps badly. Polish. Phone and fold.**
- **Evidence:** `sim/fold/light/14` ends a line with “In progress ·”.
- **Fix:** break before the separator and keep “12:34 / 29:08” together with non-breaking spaces.

**10. Small leftovers. Polish.**
- Selection mode leaves an empty rounded strip of the player under the action bar (`tablet/probes/02`).
- Download is repeated in the Episode overflow directly above the visible Download action.
- Search Episodes looks focused on arrival in dark on phone, with no keyboard (`phone/dark/21`).

### Implementation risks, not observed problems

- `DirectoryPreview` restarts its query when either `revision` or `data` changes. One edit can run it twice.
- `SearchScreen` evaluates every matching Episode on each revision, with no limit. An empty query loads the whole Library. Fifteen Episodes can't show the cost.
- Each edit reloads a full `ScreenData` snapshot for the visible route.

Good practice is also visible in code. Playback ticks have their own flow, so a tick doesn't rebuild whole lists. Lists have stable keys and content types. Directory search rejects stale results by version.

### Preferences, not defects

- The look is calm and correct but has little identity beyond blue and artwork.
- The Sleep sheet offers presets, a prefilled field and a text link. Each works, but the presets alone would cover most use.
- Space or K for Play/Pause would suit tablets with keyboards.

### Evidence gaps

- **No physical evidence:** hinge feel, touch, 120 Hz scrolling, audio output.
- **No live assistive technology:** names and roles come from trees.
- **No timings:** typing delay, scroll smoothness, launch speed.
- **Not captured:** a drag in progress, reduced motion, predictive Back progress, the open Sharesheet, notifications, offline and failed states, a light focused button, Chapters, real artwork, and long show notes.
- **Thin content:** 15 Episodes, 3 podcasts and initials for artwork. The artwork-led design can't be judged at its best.

## Highest-impact opportunity for each target

- **Phone: make the player answer “which one, and what's next?”** Show the first two Entries under the controls, with Pause on the playing one. A better side-by-side would let someone name the playing Episode and the next one in a single glance, without adding names to the player itself.
- **Tablet: turn the width into a listening desk.** Keep Entries and transport together by default in Now Playing, give the preview real controls, and run bar backgrounds to the pane edges. A better side-by-side would show the same Playlist with fewer taps to reorder and play, and no floating rectangles or repeated lists.
- **Foldable: bring tabletop quality to the flat display.** Use the empty lower part of the flat player for Entries while transport stays put. A better side-by-side would show flat, book and tabletop with the same queue and controls always reachable, and no drop in usefulness when the device opens fully.
