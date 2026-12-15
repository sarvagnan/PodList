# PodList Android UI Grade — Round 21 (Neon)

## 0. Blind Calibration

Scored before opening any PodList file, screenshot, source file, or metadata, against [`UI_Guidelines/guidelines/rubric.md`](file:///Users/sarvagnan/Documents/UI_Guidelines/guidelines/rubric.md):

| Calibration image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity | Mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [`things/02-project-headings.png`](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png) | 9.1 | 9.3 | 9.1 | 8.4 | 8.7 | 9.0 | 9.2 | 8.97 |
| [`bbedit/30-settings-menus-and-shortcuts.png`](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png) | 8.0 | 7.6 | 8.3 | 7.9 | 6.5 | 7.6 | 8.2 | 7.73 |

---

## 1. Executive Summary

| Target | Overall | Platform fit (capped / uncapped) | Looks / Behaves | Consistency & polish (stability) | Core checklist coverage | Primary cap / limiter |
|---|---:|---|---|---|---|---|
| **Android phone** | **7.9** | **6.9** / 7.8 | 8.2 / 7.6 | **8.0** (stability 8.4) | **64 / 74 (86.5%)** | `WIN-03` (Major): landscape IME editing hides top bar and clips `New Playlist` `"Name"` label to `9.1dp` under status bar edge |
| **Android tablet** | **8.1** | **8.1** / 8.1 | 8.2 / 8.1 | **8.2** (stability 8.5) | **64 / 76 (84.2%)** | No category cap; held below Exemplary by two-pane `"More actions"` ambiguity, missing keyboard shortcut reference (`KEY-08`), and unverified timed responsiveness / high contrast |
| **Android foldable** | **7.4** | **6.9** / 7.3 | 7.4 / 7.3 | **7.6** (stability 8.3) | **64 / 76 (84.2%)** | `WIN-03` (Major): wide tabletop `ListDetailPanes` stacks Library above fold and crushes Podcast detail behind mini player + bottom bar (`0` Episodes visible even after scrolling) |

---

## 2. Frame, Scope, Owner Choices & Evidence Audit

### Frame & Posture
- **Product:** PodList for Android (`0.1.0` debug APK, SHA-256 `7de9d2b5736a6767a12ec0db77415253b2113d996d79beb43df47125c0ece8b0`; `compileSdk 37.2`, `targetSdk 37`, `minSdk 34`, Compose BOM `2026.09.00`, Material 3 `1.4.0`).
- **Primary task:** Find Episodes through Views or Library, organize listening queues in Playlists, and control playback across local standalone and optional self-hosted server sync.
- **Posture:** Calm, content-first personal utility (closer to Things' clarity and quiet chrome than a dense pro IDE), built with Material 3 tonal surfaces and a single restrained accent.
- **Targets graded separately:** **Android phone** (`1080×2400`, 2.625×, `411×914dp`), **Android tablet** (`2560×1600`, 2.0×, `1280×800dp`), and **Android foldable** (`2152×2076` inner at 2.4375×, `883×852dp`; cover closed `1080×2092`).
- **Owner-fixed choices respected** (scored on their execution and accessibility cost, not questioned as choices):
  1. Three top-level destinations: `Views · Playlists · Library`.
  2. `View` terminology (capitalized domain nouns: `View`, `Playlist`, `Episode`, `Entry`, `Subscription`, `Device`).
  3. PodList blue `#2b50c8` (dark mode `#b8c4ff`) as the brand accent.
  4. Artwork-led mini player and expanded Now Playing without visible podcast or Episode names (accessibility semantics must carry full identity for screen readers).

### Evidence Inspected & Channel Disclosure
- **Visual inspection:** **107 PodList PNGs** (+ 2 calibration PNGs = 109 PNGs total) opened directly across APKsim (`sim/`) and emulator (`phone/`, `tablet/`, `fold/`):
  - **Phone (51 PNGs):** `sim/phone/setup/{01-welcome,02-server,03-first}.png` (3); `sim/phone/light/{10-playlists,11-queue,12-actions,15-expanded,16-sleep,18-entries,30-library,31-podcast,32-episode,33-menu,36-add,41-view,50-settings}.png` (13); `sim/phone/dark/{00-start,15-expanded,31-podcast,32-episode,36-add,50-settings}.png` (6); `phone/setup/03-first.png` (1); `phone/dark/02-f4-02-expanded.png` (1); `phone/large/{02-f4-02-expanded,03-f4-03-sleep,05-f4-05-up-next,10-f1-01-playlists,20-f2-01-library,21-f2-02-podcast,22-f2-03-episode,26-f2-07-add,31-f3-02-view,33-settings}.png` (10); `phone/behaviour/{03-rotated,07-rotated,09-tab,10-second-tab}.png` (4); `phone/editing/{03-listening,06-new-view,11-f5-02-query,24-f6-03-rotated,26-f6-05-reopen}.png` (5); `phone/repeat/{03-f7-02-selected,04-f7-03-ctrl-a,09-f8-02-history,10-f8-03-timeline}.png` (4); `phone/probes/{20-local-start,21-empty-library,22-add-podcasts}.png` (3); `phone/lifecycle/03-f9-03-reopen.png` (1).
  - **Tablet (29 PNGs):** `sim/tablet/setup/{01-welcome,03-first}.png` (2); `sim/tablet/light/{11-queue,15-expanded,16-sleep,31-podcast,32-episode,50-settings}.png` (6); `sim/tablet/dark/{15-expanded,31-podcast}.png` (2); `tablet/light/33-f2-04-overflow.png` (1); `tablet/dark/23-f2-04-more.png` (1); `tablet/large/{02-f4-02-expanded,10-f1-01-playlists,22-f2-03-episode,33-settings}.png` (4); `tablet/behaviour/{03-rotated,07-rotated,11-hover,11-right}.png` (4); `tablet/editing/{03-listening,06-new-view,23-f6-02-draft,24-f6-03-rotated}.png` (4); `tablet/probes/{02-f7-02-selected,11-window-request,12-full,20-local-start,21-empty-library}.png` (5).
  - **Foldable (27 PNGs):** `sim/fold/setup/03-first.png` (1); `sim/fold/light/{11-queue,15-expanded,31-podcast}.png` (3); `sim/fold/dark/15-expanded.png` (1); `fold/light/33-f2-04-overflow.png` (1); `fold/large/{02-f4-02-expanded,10-f1-01-playlists,20-f2-01-library}.png` (3); `fold/behaviour/{03-0-book,03-1-tabletop,03-2-closed,03-3-flat,07-0-book,07-1-tabletop,07-2-closed,07-3-flat,09-tab,11-hover,11-right}.png` (11); `fold/probes/{01b-half-open,05a-tabletop,05b-tabletop-scrolled,11-closed}.png` (4); `fold/editing/{10-f5-01-search,24-f6-03-closed}.png` (2); `fold/lifecycle/03-f9-03-reopen.png` (1).
- **APKsim vs. emulator anchor parity:** Checked [`comparison.tsv`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/comparison.tsv) across all 93 anchor pairs (`phone`, `tablet`, `fold`). Maximum measured drift is `0.41dp` (well within the `2.0dp` tolerance), confirming APKsim (`API 37`) captures are valid visual references for settled 100% light/dark content alongside emulator (`API 36` SwiftShader) captures.
- **Tree & automated verification:** Programmatically audited all **412 emulator XML trees** (`134` phone, `135` tablet, `143` fold) for touch-target dp dimensions, unnamed clickables, duplicate `"More actions"` labels, and anchor coordinate stability across flows; reviewed [`AdaptiveLayoutTest`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/checks/TEST-app.podlist.AdaptiveLayoutTest.xml) (28/28 pass), [`UiPerfReviewFixesTest`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/checks/TEST-app.podlist.UiPerfReviewFixesTest.xml) (4/4 pass), emulator `tests.txt` (`UiStabilityTest` 4/4 + `SheetFeedbackTest` 1/1 pass on all three emulators), and [`apps/android/app/src/main`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main).
- **Tree/log-only disclosures:** Remaining 482 pairs not visually opened were relied on only for aggregate XML geometry/label counts and flow-anchor stability; every defect cited in Findings was verified in an opened PNG, its matching XML, and the Kotlin source.
- **Harness quirks noted (not scored as app defects):**
  - In [`fold/matrix.log`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/matrix.log), `07-0-book` actually settled at display rotation `1` (horizontal fold / tabletop); true vertical-hinge book Library+Podcast evidence is [`fold/probes/01b-half-open.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/probes/01b-half-open.png).
  - In `editing` F6 (`extra.log`), `am kill` did not terminate the process (PIDs remained `4787`/`4909`/`5021`). True process death + draft restoration is verified separately by `lifecycle` F9 ([`phone/lifecycle.log`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/lifecycle.log) `10648→none→10858`, [`tablet/lifecycle.log`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/lifecycle.log) `11662→none→11931`, [`fold/lifecycle.log`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/lifecycle.log) `12911→none→13145`).

### Evidence Gaps (Unobserved / N/O)
1. **Responsiveness & smooth scrolling (`RESP-01`, `RESP-02`, `FOOT-02`):** No timed interaction latency runs, keystroke-to-display frame counts, or scroll hitch telemetry on physical hardware; emulators run SwiftShader software rendering.
2. **High-contrast runtime rendering (`APPEAR-03`):** [`MainActivity.kt:208-232`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L208-L232) implements dynamic `UiModeManager.contrast` lerping, but no high-contrast screenshot exists in the frozen set.
3. **Reduced motion (`APPEAR-05`):** No capture with `ANIMATOR_DURATION_SCALE = 0`, and no explicit reduced-motion branch exists in Kotlin source.
4. **Live assistive technology:** No live TalkBack speech walk, Voice Access, or Switch Access run (verified via XML accessibility trees and Compose semantics only).
5. **Full keyboard & drag runtime probes (`KEY-01`, `KEY-07`, `LIST-05`, `LIST-07` on Tablet/Fold, `DRAG-05`, `DRAG-06`, `PTR-03`):** Partial keyboard (`Tab`, `Ctrl+A`) and pointer (`hover`, `right-click`) probes ran, but end-to-end keyboard-only navigation, arrow-key list traversal, `PgUp`/`PgDn`/`Home`/`End`/`Space` scrolling, live mid-drag frames, and pointer cursor-shape changes were not captured.
6. **Hardware/OS surface limits:** Physical hinge ergonomics, release-build APK footprint, lockscreen/notification-shade `MediaSessionService` controls, desktop window caption bars (`B5`), and external connected displays are unobserved.

---

## 3. Measurements & Cross-Screen Inventory

### Rendered WCAG 2.2 Contrast (37 pairs measured via ImageMagick on rendered PNGs)
All text and required interactive control boundaries clear Android's `4.5:1` (text) and `3.0:1` (non-text interactive) baselines across both Light and Dark themes (`APPEAR-04` **Pass**):

| Surface / Element | Light measured hex | Light ratio | Dark measured hex | Dark ratio | Threshold |
|---|---|---:|---|---:|---|
| Primary text on surface | `#1b1b21` / `#faf8ff` | **16.27:1** | `#e4e1e9` / `#121318` | **14.35:1** | ≥ 4.5:1 |
| Secondary metadata on surface | `#46464f` / `#faf8ff` | **8.86:1** | `#c7c5d0` / `#121318` | **10.89:1** | ≥ 4.5:1 |
| Secondary text on selected row | `#46464f` / `#efeffc` | **8.19:1** | `#c7c5d0` / `#434659` | **5.46:1** | ≥ 4.5:1 |
| Batch-selected secondary text | `#46464f` / `#dfe1f9` | **7.24:1** | — | — | ≥ 4.5:1 |
| PodList blue text on surface | `#2b50c8` / `#faf8ff` | **6.46:1** | `#b8c4ff` / `#121318` | **10.93:1** | ≥ 4.5:1 |
| Primary filled button text/bg | `#ffffff` / `#2b50c8` | **6.81:1** | `#002781` / `#b8c4ff` | **7.70:1** | ≥ 4.5:1 |
| Tonal button text/bg | `#171b2c` / `#dfe1f9` | **13.24:1** | `#dfe1f9` / `#434659` | **7.20:1** | ≥ 4.5:1 |
| Subscribed green check/circle | `#ffffff` / `#176b39` | **6.57:1** | `#00391a` / `#80db9a` | **7.82:1** | ≥ 3.0:1 |
| Initials artwork tiles (`DF`/`MH`/`SB`) | `6.81` / `5.94` / `6.16:1` | **≥ 5.94:1** | — | — | ≥ 4.5:1 |
| Outlined field border / Switch off border | `#777680` / `#faf8ff` | **4.25:1** | `#918f9a` / `#121318` | **5.83:1** | ≥ 3.0:1 |
| Radio ring / Checkbox border | `8.48:1` / `8.86:1` | **≥ 8.48:1** | `10.06:1` | **10.06:1** | ≥ 3.0:1 |
| Seek slider inactive track & drag handle | `4.07:1` | **4.07:1** | `5.39:1` | **5.39:1** | ≥ 3.0:1 |
| Mini-player progress fill / track | `5.57:1` / `3.66:1` | **≥ 3.66:1** | — | — | ≥ 3.0:1 |
| Keyboard focus ring | `#2b50c8` / `#faf8ff` | **6.46:1** | — | — | ≥ 3.0:1 |
| Tooltip text / background | `#f2f0fa` / `#303038` | **11.60:1** | — | — | ≥ 4.5:1 |
| Inset list dividers *(decorative, exempt)* | `1.29:1` | 1.29:1 | `1.38:1` | 1.38:1 | Exempt |
| Listening stats chart baseline *(decorative)* | `1.62:1` | 1.62:1 | — | — | Exempt |

### Touch Targets & Flow Anchor Stability (412 Emulator XMLs)
- **Touch targets:** Every unclipped interactive control across all 412 emulator XMLs measures **≥ 48.0 × 48.0dp**. All `< 47.5dp` hits in raw bounds scans were verified to be rows/buttons partially scrolled under the bottom edge of the mini player or soft keyboard.
- **Anchor stability (`FLOW-01`):** Across all 17 light, 21 dark, and 21 large (200%) frames per target, `Views`, `Playlists`, `Library`, and the mini player hold **0.0dp** jitter (`1` unique bounding box per run):
  - Phone: bottom bar tabs fixed at `y = 810.3..890.3dp`, mini player at `y = 749.3..797.3dp`.
  - Tablet: rail tabs fixed at `x = 0..80dp` (`100%`) / `0..110dp` (`200%`), mini player at `y = 707.0..755.0dp`.
  - Foldable: rail tabs fixed at `x = 0..80dp` (`100%`) / `0..109.9dp` (`200%`), mini player at `y = 790.2..838.2dp`.
- **Typography punctuation (`TYPE-08`):** Programmatic audit of all 619 lines of [`strings.xml`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/res/values/strings.xml) found **0** straight apostrophes, **0** straight quotes, **0** triple-dots (`...`), and **0** spaced hyphens; curly `’`, `“...”`, `…`, `–`, `−`, `·`, and `×` are used consistently throughout.

### Cross-Screen Inventory & Mismatches
1. **Settings heading casing mismatch (`COPY-04`):** [`SettingsScreen.kt:93`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/SettingsScreen.kt#L93) / [`strings.xml:151`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/res/values/strings.xml#L151) uses Title Case `"Playback Settings"` alongside Sentence-case peer headings `"Your listening"` and `"Your podcasts"` (and `"Subscription settings"` / `"Playlist settings"` elsewhere).
2. **Duplicate `"More actions"` on two-pane wide screens:** Library ([`PodListScreens.kt:349`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L349)), Episode ([`PodListScreens.kt:742`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L742)), and Podcast ([`PodcastPageScreen.kt:476`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodcastPageScreen.kt#L476)) all share `contentDescription = "More actions"`. On Tablet (24 XMLs) and Foldable (30 XMLs), two identical `"More actions"` buttons and two gear icons (`Settings` and `Subscription settings`) sit on the same top row simultaneously.
3. **Now Playing 2×2 action grid label color inconsistency:** In [`PlayerPresentation.kt:255`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L255), Speed (`1.0×`) overrides `labelColor = onSurfaceVariant` (gray) while keeping a `primary` blue icon, whereas sibling tiles `Sleep`, `Episode`, and `Entries · 3 next` use `primary` blue for both icon and label.
4. **Redundant `Download` action in Episode overflow:** [`sim/phone/light/33-menu.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/light/33-menu.png) and [`tablet/dark/23-f2-04-more.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/dark/23-f2-04-more.png) repeat `Download` inside a 2-item `⋮` menu (`Download`, `Share Episode`) even though `Download` is already a primary visible action button immediately below `Play Now`.
5. **Action tooltip clamping over top-bar icons (`PTR-04`):** [`EditorComponents.kt:298`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/EditorComponents.kt#L298) anchors `ActionTooltip` with `TooltipAnchorPosition.Above`, causing keyboard-focused top-bar tooltips (`Back`, `Subscription settings`) to clamp downward over the button and adjacent Subscribed badge ([`phone/behaviour/09-tab.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/behaviour/09-tab.png), [`10-second-tab.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/behaviour/10-second-tab.png)).
6. **Entries subpage heading/button repetition:** [`sim/phone/light/18-entries.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/light/18-entries.png) uses `"Switch Playlist"` identically as both the section header and every inactive row's trailing button.
7. **Listening stats Y-axis midpoint truncation:** [`phone/editing/03-listening.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/editing/03-listening.png) and [`tablet/editing/03-listening.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/editing/03-listening.png) render ticks `3, 1, 0` (integer truncation of `1.5`), making the vertical scale look non-uniform.

---

## 4. Core Checklist Audit (All 81 IDs) & Android Platform Signals

Verdict legend: **Pass**, **Fail (Major)**, **Fail (Minor)**, **N/O** (not observable), **N/A** (not applicable).

| Group | ID | Sev | Phone | Tablet | Foldable | Grounded evidence / note |
|---|---|---|---|---|---|---|
| **Flow stability** | `FLOW-01` | major | Pass | Pass | Pass | 0.0dp anchor jitter across 59 light/dark/200% XMLs per target + `UiStabilityTest` |
| | `FLOW-02` | major | Pass | Pass | Pass | Typing focus holds in F5/F6; `LiveRegionMode.Polite` avoids stealing focus |
| | `FLOW-03` | blocker | Pass | Pass | Pass | `drafts.clearIfUnchanged` guard ([`PlaylistSettingsScreen.kt:89`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PlaylistSettingsScreen.kt#L89)) + F5/F6 runs (no delayed network race injected) |
| | `FLOW-04` | major | Pass | Pass | Pass | Undo snackbars & form commit buttons stay above mini player & IME (`SheetFeedbackTest`) |
| | `FLOW-05` | minor | Pass | Pass | Pass | Paired panes align top edges in Phone landscape (`07-rotated`), Tablet, and Fold flat/book |
| | `FLOW-06` | minor | Pass | Pass | Pass | Empty states use actionable cards (`21-empty-library.png`); no vanishing tips shifting inputs |
| | `FLOW-07` | minor | Pass | Pass | Pass | `CommitActions` keeps trailing primary CTA bottom-right consistently |
| **Keyboard** | `KEY-01` | blocker | N/O | N/O | N/O | Partial `Tab` + `Ctrl+A` probed; full keyboard-only walk of all screens/menus not run |
| | `KEY-04` | major | Pass | Pass | Pass | `6.46:1` `#2b50c8` focus ring (`09-tab`, `10-second-tab`); Search & New Playlist auto-focus |
| | `KEY-06` | major | Pass | Pass | Pass | Only layout-safe standard `Ctrl+Z` / `Ctrl+A` registered |
| | `KEY-07` | major | N/O | N/O | N/O | `PgUp`/`PgDn`/`Home`/`End`/`Space` list scrolling not tested in frozen runs |
| | `KEY-08` | minor | N/A | **Fail (Minor)** | **Fail (Minor)** | No in-app shortcut reference or Android `onProvideKeyboardShortcuts` on wide keyboard targets |
| **Alerts & sheets** | `DLG-01` | major | Pass | Pass | Pass | Routine actions use Undo snackbars; dialogs reserved for permission rationale, Rewind, Delete |
| | `DLG-02` | minor | Pass | Pass | Pass | Specific titles and informative body copy (`IncomingContent.kt`, `strings.xml`) |
| | `DLG-03` | major | Pass | Pass | Pass | Concise verbs (`Continue`/`Not now`, `Rewind`/`Cancel`, `Delete Playlist`/`Cancel`), no vague `OK` |
| | `DLG-04` | major | Pass | Pass | Pass | Safe `Cancel` / dismiss path on all destructive/modal dialogs |
| | `DLG-05` | major | Pass | Pass | Pass | Two-step Unsubscribe arming; Delete Playlist uses 30-day Trash warning |
| | `DLG-07` | major | Pass | Pass | Pass | Modal sheets (`Sleep`, `Speed`, `Add to a Playlist`, `Appearance`) never mix Cancel+Done+Back |
| | `DLG-09` | major | Pass | Pass | Pass | Menus anchor to trigger (`33-menu.png`, `11-right.png`); minor pane-seam bleed on Fold `33-f2-04-overflow.png` |
| **Controls** | `CTRL-02` | minor | N/A | N/A | N/A | No hierarchical parent/child checkbox trees; flat selection uses checkboxes, toggles use Switches |
| | `CTRL-03` | major | Pass | Pass | Pass | `OutlinedTextField` floating labels kept intact in portrait/default; optional fields labeled; landscape clip owned by `WIN-03` |
| | `CTRL-04` | major | Pass | Pass | Pass | Inline validation (`playlistProblem`, `ServerScreen`, `ViewEditor`, `Sleep`) |
| | `CTRL-05` | minor | Pass | Pass | Pass | Standard M3 pressed states; prominence via filled/tonal/text styles |
| | `CTRL-06` | major | Pass | Pass | Pass | Primary Episode actions visible outside overflow (minor `Download` duplication inside `⋮`) |
| | `CTRL-07` | major | Pass | Pass | Pass | Scoped `Search the Library` vs `Search Episodes`, live counts, Clear action |
| | `CTRL-08` | major | Pass | Pass | Pass | Determinate/indeterminate progress + Cancel/Stop verified in code (`OPML`, downloads, refresh) |
| **Lists & tables** | `LIST-01` | major | Pass | Pass | Pass | Feeds as lists (Android clause); tabular daily listening via `Show table` |
| | `LIST-02` | minor | Pass | Pass | Pass | Clean noun headings without trailing punctuation (`Day`, `Time listened`, `Views`, `Playlists`, `Library`) |
| | `LIST-03` | major | Pass | Pass | Pass | Explicit Sort panel in View editor (`Newest`, `Oldest`, `Shortest`, `Longest`) |
| | `LIST-04` | minor | N/A | N/A | N/A | No dense multi-column data tables or narrow file-path lists |
| | `LIST-05` | major | N/O | N/O | N/O | Cross-session persistence of Podcast details / stats definition disclosures not probed |
| | `LIST-06` | major | Pass | Pass | Pass | Selected rows persistently tinted (`#efeffc` / `#434659`); radios/checks mark active options |
| | `LIST-07` | major | Pass | N/O | N/O | Touch selection verified (Phone Pass); keyboard arrow-key list traversal unprobed on Tablet/Fold |
| **Data safety** | `DATA-01` | blocker | Pass | Pass | Pass | Directly proven: F9 `am kill` process death restored `"Outdoors"` draft on all 3 targets (`lifecycle.log`) |
| | `DATA-04` | major | Pass | Pass | Pass | Multi-step Undo/Redo + `Ctrl+Z` (`MainActivity.kt:87`, `HistoryActions.kt`, `repeat` flows) |
| | `DATA-05` | minor | Pass | Pass | Pass | `Reveal` / `SettingReveal` scrolls restored items into view (`SettingsScreen.kt:55`) |
| | `DATA-06` | major | Pass | Pass | Pass | Relaunch restores route, active playlist/position, and draft context (`lifecycle/03-f9-03-reopen.png`) |
| **Drag & drop** | `DRAG-01` | major | Pass | Pass | Pass | `EntryDragging.kt` drag handles paired with accessible `Move up` / `Move down` commands |
| | `DRAG-03` | blocker | Pass | Pass | Pass | Entry reorder emits reversible `Undo` snackbar |
| | `DRAG-05` | minor | N/O | N/O | N/O | Active drag visuals exist in code (`EntryDragging.kt`), not captured mid-drag |
| | `DRAG-06` | major | N/O | N/O | N/O | Drag autoscroll and post-drop selection not exercised in frozen runs |
| **Pointer** | `PTR-03` | major | N/A | N/O | N/O | Hover/right-click verified on Tablet/Fold (`11-hover`, `11-right`), cursor shapes not visible in screencaps |
| | `PTR-04` | minor | **Fail (Minor)** | **Fail (Minor)** | **Fail (Minor)** | `TooltipAnchorPosition.Above` overlaps top-bar buttons (`09-tab`, `10-second-tab`); hover tooltip absent on `Play Now` (`11-hover.png`) |
| **Appearance** | `APPEAR-03` | major | N/O | N/O | N/O | Dynamic `UiModeManager.contrast` in [`MainActivity.kt:208-232`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L208-L232), no high-contrast capture |
| | `APPEAR-04` | major | Pass | Pass | Pass | All 37 measured Light/Dark text (`≥5.46:1`) and control (`≥3.66:1`) pairs pass |
| | `APPEAR-05` | major | N/O | N/O | N/O | No reduced-motion (`ANIMATOR_DURATION_SCALE = 0`) capture or explicit Kotlin check |
| | `APPEAR-09` | minor | Pass | Pass | Pass | Cohesive 24dp Material Symbols with optical alignment |
| | `APPEAR-10` | minor | Pass | Pass | Pass | Clear control/content separation (minor `1.0×` Speed gray label mismatch noted) |
| | `APPEAR-11` | minor | Pass | Pass | Pass | No launch flash (`LaunchAppearance.kt`, `dark/00-start.png`), zero torn frames across 107 PNGs |
| **Typography** | `TYPE-02` | minor | Pass | Pass | Pass | System Roboto, disciplined Regular–Bold scale |
| | `TYPE-03` | minor | Pass | Pass | Pass | Legible metadata sizes; adapts cleanly to system font scale |
| | `TYPE-05` | major | Pass | Pass | Pass | 200% scaling preserves hierarchy & all content without text clipping (minor nav chrome tightness noted) |
| | `TYPE-06` | minor | Pass | Pass | Pass | `ReadingColumn` caps reading measure at `640dp` (~45–72 ch); ~140% leading |
| | `TYPE-07` | minor | Pass | Pass | Pass | No ALL-CAPS prose, no bold+italic combos, no non-link underlines |
| | `TYPE-08` | minor | Pass | Pass | Pass | 0 straight quotes/apostrophes/`...`/` - ` across all 619 lines of `strings.xml` |
| **Writing** | `COPY-01` | minor | Pass | Pass | Pass | Specific verbs (`Play Now`, `Create Playlist`, `Discard draft`), target-appropriate `Tap` |
| | `COPY-02` | major | Pass | Pass | Pass | Blame-free, actionable errors near cause |
| | `COPY-03` | minor | Pass | Pass | Pass | Helpful empty states with concrete next actions (`21-empty-library.png`) |
| | `COPY-04` | minor | **Fail (Minor)** | **Fail (Minor)** | **Fail (Minor)** | `"Playback Settings"` (Title Case) clashes with `"Your listening"` / `"Your podcasts"` (Sentence case) |
| | `COPY-05` | minor | N/A | N/A | N/A | No AI-generated content |
| **Accessibility** | `AX-01` | blocker | Pass | Pass | Pass | 0 unnamed controls across 412 XMLs; full semantics for artwork-led player. *(Non-blocker note: duplicate `"More actions"` on Tablet/Fold two-pane bars degrades disambiguation — tracked in Findings)* |
| | `AX-02` | major | Pass | Pass | Pass | Shape/icon/text redundancy on nav, Subscribed, progress, batch select, errors |
| | `AX-04` | major | Pass | Pass | Pass | Non-gesture equivalents for swipe, drag, pull-to-refresh, and player gestures |
| | `AX-05` | major | Pass | Pass | Pass | No unsolicited autoplay; chapters, Show notes, timecodes, and start/stop controls present |
| **Launch & help** | `START-01` | major | Pass | Pass | Pass | Fast, usable first screens (`01-welcome`, `03-first`, `20-local-start`) |
| | `START-02` | major | Pass | Pass | Pass | Skippable setup (`Start on this device`), dismissible `Getting started` kept in Settings |
| | `START-03` | minor | Pass | Pass | Pass | Contextual subtitles, stats definition toggles, timeline rewind hint |
| | `START-04` | major | Pass | Pass | Pass | Zero launch-time permissions; `POST_NOTIFICATIONS` requested only when downloading |
| | `START-05` | major | Pass | Pass | Pass | Pre-alert `"Show download progress?"` explains reason before system prompt ([`IncomingContent.kt:39-45`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/IncomingContent.kt#L39-L45)) |
| | `START-06` | major | Pass | Pass | Pass | Full local standalone mode without any account or server |
| | `START-07` | major | N/A | N/A | N/A | No in-app account creation |
| **Edit cmds** | `EDIT-02` | major | Pass | Pass | Pass | Native text editing + verified `Ctrl+A` batch selection on all 3 targets |
| | `EDIT-05` | major | Pass | Pass | Pass | `Copy feed address` + `Share podcast` / `Share Episode` via Android share sheet ([`Sharing.kt`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/Sharing.kt)) |
| **Windows** | `WIN-03` | major | **Fail (Major)** | Pass | **Fail (Major)** | **Phone:** landscape IME clips `New Playlist` `"Name"` to `9.1dp` (`24-f6-03-rotated.png`). **Tablet:** passes portrait, landscape, 200%, and live freeform resize (`11-window-request.png`). **Fold:** tabletop `ListDetailPanes` crushes Podcast detail (`0` Episodes visible in `05b-tabletop-scrolled.png`) |
| **Toolbars** | `TOOL-06` | major | Pass | Pass | Pass | Transient landscape top-bar hiding restores on IME dismiss; mini player expands/collapses reliably |
| **Sidebars** | `SIDE-03` | major | N/A | N/A | N/A | Adaptive non-collapsible rail/panes |
| | `SIDE-04` | major | Pass | Pass | Pass | Selected master row persistently highlighted next to detail (`07-rotated`, Tablet, Fold) |
| **Settings** | `SET-01` | major | Pass | Pass | Pass | Global in Settings; Podcast/Playlist overrides on their own objects; Speed/Sleep in Now Playing |
| **Responsiveness** | `RESP-01` | major | N/O | N/O | N/O | No timed runs on target hardware |
| | `RESP-02` | major | N/O | N/O | N/O | No keystroke/drag frame timing recordings |
| | `FOOT-02` | major | N/O | N/O | N/O | No live scroll hitch telemetry (`UiPerfReviewFixesTest` checks structural invariants only) |

**Coverage totals (81 core IDs):**
- **Android phone:** Pass `61`, Fail `3` (`WIN-03` Major; `PTR-04`, `COPY-04` Minor), N/O `10`, N/A `7` → Applicable `74` → **Coverage `64 / 74 (86.5%)`**.
- **Android tablet:** Pass `61`, Fail `3` (`KEY-08`, `PTR-04`, `COPY-04` Minor), N/O `12`, N/A `5` → Applicable `76` → **Coverage `64 / 76 (84.2%)`**.
- **Android foldable:** Pass `60`, Fail `4` (`WIN-03` Major; `KEY-08`, `PTR-04`, `COPY-04` Minor), N/O `12`, N/A `5` → Applicable `76` → **Coverage `64 / 76 (84.2%)`**.

### Android Platform-Fit Signals (`L1–L5`, `B1–B8`)

| Signal | Phone | Tablet | Foldable | Notes |
|---|---|---|---|---|
| **L1** Material 3 / Expressive chrome & era | Native | Native | Native | Compose M3 1.4.0, edge-to-edge, cohesive light/dark tonal hierarchy, `#2b50c8` accent |
| **L2** Type, spacing, icons, ≥ 48dp targets | Native | Native | Native | All unclipped controls ≥ 48×48dp; clean Material Symbols & Roboto scale |
| **L3** 200% scaling, rotation, IME, insets | **Adapted** | Native | Native | Phone fails landscape IME `New Playlist` (`24-f6-03-rotated.png`); 200% nav chrome snug on all 3 |
| **L4** Large-screen rail, 2-pane, reading measure | N/A | Native | Native | Persistent rail, `ListDetailPanes`, `640dp` `ReadingColumn`, side-by-side Now Playing |
| **L5** Hinge-aware cover / book / tabletop layouts | N/A | N/A | **Adapted (flawed in tabletop)** | Cover, book (`01b-half-open.png`), and tabletop Now Playing (`03-1-tabletop.png`) are Native; tabletop list–detail (`05a/05b-tabletop.png`) is Broken |
| **B1** System back & predictive back | Native | Native | Native | `enableOnBackInvokedCallback="true"`, predictive back transform on player (`PlayerPresentation.kt:129`) |
| **B2** Media3, Share sheet, Intents, Permissions | Native | Native | Native | `MediaSessionService`, `ACTION_SEND`/`ACTION_VIEW`, contextual `POST_NOTIFICATIONS` pre-alert (lockscreen shade N/O) |
| **B3** Config change & process-death restoration | Native | Native | Native | Directly proven by F9 `am kill` restoring `"Outdoors"` draft across all 3 devices |
| **B4** Drag-and-drop & batch selection | N/A | Adapted | Adapted | Reorder drag handles + `Move up`/`down` + `Ctrl+A` verified; live mid-drag & cross-app drag N/O |
| **B5** Multi-window & freeform resize | N/A | Adapted | Adapted | Tablet live freeform `388×690dp` ↔ fullscreen verified (`11-window-request.png`); desktop caption bar N/O |
| **B6** Keyboard, hover, secondary-click menus | N/A | Adapted | Adapted | Tab rings, hover states, right-click menus, `Ctrl+A`/`Z` verified; missing `KEY-08` shortcut helper & `Play Now` hover tooltip |
| **B7** Fold/unfold & cover↔inner continuity | N/A | N/A | Native | Cover ↔ flat preserves playlist, `2:58/45:12` position, and `"Weekend"` draft cleanly |
| **B8** Posture-responsive interaction | N/A | N/A | **Adapted (flawed in tabletop)** | Book & tabletop Now Playing work; tabletop list–detail leaves 0 Episodes reachable even when scrolled |

---

## 5. Target Grades

### Target A: Android Phone

| # | Category | Score | Band | Cap / Sub-score | Evidence & Principles |
|---|---|---:|---|---|---|
| 1 | **Typography** | **8.4** | Strong | — | `hierarchy`, `craft`, `accessibility`. Roboto M3 scale, tabular figures (`tnum`) on timestamps/stats, zero punctuation errors in `strings.xml` (`TYPE-08`), clean 200% content reflow across all 10 `phone/large/` captures. Held below Exemplary by 200% bottom-nav pill crowding (`phone/large/10-f1-01-playlists.png`). |
| 2 | **Hierarchy** | **8.3** | Strong | — | `content-first`, `hierarchy`, `simplicity-not-minimalism`. Quiet tonal surfaces let Episodes, Show notes, and artwork-led Now Playing lead immediately (`sim/phone/light/{11-queue,15-expanded,32-episode}.png`). Single blue CTA per view. Held slightly back by redundant `Download` in Episode overflow (`33-menu.png`). |
| 3 | **Spacing & density** | **7.9** | Strong | — | `hierarchy`, `craft`, `conventions`. Calm, balanced portrait list rhythm and 48dp touch targets throughout; pulled down by landscape `New Playlist` IME vertical squeeze clipping `"Name"` (`phone/editing/24-f6-03-rotated.png`) and tight 80dp bottom bar at 200%. |
| 4 | **Color & contrast** | **8.5** | Strong | — | `color-restraint`, `accessibility`, `conventions`. All 37 Light/Dark pairs pass WCAG (`5.46:1–16.27:1` text, `3.66:1–13.24:1` controls), restrained `#2b50c8`/`#b8c4ff` accent, crisp `#176b39`/`#80db9a` Subscribed badge. Docked for gray `1.0×` Speed label mismatch (`PlayerPresentation.kt:255`), low-contrast stats baseline (`1.62:1`), and unobserved high-contrast mode (`APPEAR-03` N/O). |
| 5 | **Iconography** | **8.2** | Strong | — | `conventions`, `craft`, `plain-language`. Cohesive 24dp Material Symbols, clean optical centering, filled/outlined active nav distinction. Docked slightly for top-bar tooltip clamping over focused icons (`phone/behaviour/09-tab.png`). |
| 6 | **Consistency & polish** | **8.0** | Strong | stability **8.4** *(light/dark/200%)* | `craft`, `conventions`, `stability`. 0.0dp anchor drift across all 59 XML frames, clean dark launch without flash (`sim/phone/dark/00-start.png`), consistent snackbars & sheets. Held down by landscape `New Playlist` top-bar hide/label clip, `1.0×` Speed label color, `3, 1, 0` stats Y-ticks, and `PTR-04` tooltip overlap. |
| 7 | **Clarity** | **8.1** | Strong | — | `plain-language`, `feedback`, `discoverable-commands`. Unusually crisp, blame-free copy and clear empty states (`phone/probes/21-empty-library.png`). Docked for `"Playback Settings"` vs `"Your listening"` casing (`COPY-04`), `"Switch Playlist"` heading/button repetition (`18-entries.png`), and sighted-glanceability cost of the owner-fixed title-free player. |
| 8 | **Platform fit** | **6.9** | Competent *(capped)* | **Capped by `WIN-03` (Major)**; uncapped **7.8** (`L 8.2`, `B 7.6`) | `conventions`, `discoverable-commands`, `stability`. Genuine Material 3 + edge-to-edge + predictive back + Media3 + proven F9 process-death recovery (`phone/lifecycle/03-f9-03-reopen.png`), capped at `6.9` because rotating `New Playlist` with IME open hides the top bar and clips `"Name"` to `9.1dp` under the status bar edge while covering `Library` rail behind the IME. |
| 9 | **Interaction & feedback** | **8.1** | Strong *(partial: no timed runs)* | — | `forgiveness`, `feedback`, `user-control`, `direct-manipulation`. Proven process-death draft recovery, multi-step Undo + Trash + Rewind preview, accessible alternatives for every gesture, rich TalkBack semantics for the artwork-led player. Docked for `PTR-04` top-edge tooltip overlap and unobserved timed latency (`RESP-01/02`, `FOOT-02` N/O). |
| 10 | **Overall** | **7.9** | Strong | ceiling `8.9` (`6.9 + 2.0`) | Serves podcast discovery, queue curation, and playback with calm Material 3 restraint on portrait phones; fixing the landscape IME editing clip (`WIN-03`) lifts Platform fit into the Strong band immediately. |

---

### Target B: Android Tablet

| # | Category | Score | Band | Cap / Sub-score | Evidence & Principles |
|---|---|---:|---|---|---|
| 1 | **Typography** | **8.5** | Strong | — | `hierarchy`, `craft`, `accessibility`. Same strong Roboto ramp, `tnum`, `TYPE-08` zero-defect punctuation, and `640dp` `ReadingColumn` measure (`sim/tablet/light/32-episode.png`, `50-settings.png`), with zero landscape clipping even with IME open (`tablet/editing/24-f6-03-rotated.png`). Minor dock for `Playlists` rail label at `0dp` margin at 200% (`tablet/large/10-f1-01-playlists.png`, `33-settings.png`). |
| 2 | **Hierarchy** | **8.1** | Strong | — | `content-first`, `hierarchy`, `simplicity-not-minimalism`. Two-pane list–detail and side-by-side Now Playing (`sim/tablet/light/15-expanded.png`) use `1280×800dp` purposefully without inflating phone cards. Docked vs. Phone because twin `⋮` overflow and twin gear icons appear on the same top row across simultaneous Library + Podcast/Episode panes (`sim/tablet/light/31-podcast.png`, `tablet/light/33-f2-04-overflow.png`). |
| 3 | **Spacing & density** | **8.3** | Strong | — | `hierarchy`, `craft`, `conventions`. Strongest spatial execution of all three targets: clean rail + master + detail proportions, aligned pane headers, comfortable `640dp` reading column, and clean reflow across portrait (`03-rotated`, `07-rotated`), 200% (`tablet/large/*`), and live freeform resize (`tablet/probes/11-window-request.png`). Minor dock for `0dp` rail label margin at 200%. |
| 4 | **Color & contrast** | **8.5** | Strong | — | `color-restraint`, `accessibility`, `conventions`. Matches Phone's measured Light/Dark WCAG pass (`≥5.46:1` text, `≥3.66:1` controls) plus crisp two-pane selected-row tint (`8.19:1` light / `5.46:1` dark); same minor Speed gray label, stats baseline, and `APPEAR-03` N/O limits. |
| 5 | **Iconography** | **7.9** | Strong | — | `conventions`, `craft`, `plain-language`. Same crisp Material Symbols set, docked `0.3` below Phone because two identical `⋮` icons and two identical gear icons sit side by side across simultaneous two-pane headers without distinct visual or accessible differentiation. |
| 6 | **Consistency & polish** | **8.2** | Strong | stability **8.5** *(light/dark/200%)* | `craft`, `conventions`, `stability`. Highest polish of the three targets: 0.0dp anchor drift, zero rotation/IME/freeform clipping, clean dark/light/200% parity. Held below Exemplary by `1.0×` Speed gray label, redundant `Download` in overflow, `3, 1, 0` stats Y-ticks, `"Playback Settings"` casing, and missing hover tooltip on `Play Now` (`tablet/behaviour/11-hover.png`). |
| 7 | **Clarity** | **7.8** | Strong | — | `plain-language`, `feedback`, `discoverable-commands`. Clear domain language and copy, docked `0.3` below Phone because two simultaneous `"More actions"` controls create real label ambiguity (even the capture harness tapped Library's `"More actions"` instead of Episode's in `tablet/light/33-f2-04-overflow.png`), alongside `COPY-04` and `"Switch Playlist"` repetition. |
| 8 | **Platform fit** | **8.1** | Strong | **Uncapped** (`L 8.2`, `B 8.1`) | `conventions`, `discoverable-commands`, `stability`. Passes `WIN-03` across portrait, landscape, 200%, and live freeform resize (`388×690dp` ↔ fullscreen keeping `Default` Playlist and `2:58/45:12`); working hover highlight, right-click context menu (`11-right.png`), `Ctrl+A` (`03-f7-03-ctrl-a.png`), and F9 process-death recovery. Held below Exemplary by missing `KEY-08` keyboard shortcut helper, missing `Play Now` hover tooltip, and unobserved desktop caption bar / arrow-key list traversal. |
| 9 | **Interaction & feedback** | **8.0** | Strong *(partial: no timed runs)* | — | `keyboard-efficiency`, `forgiveness`, `feedback`, `direct-manipulation`. Pointer hover, secondary-click menus, `Ctrl+A`/`Ctrl+Z`, multi-step Undo, and proven process-death recovery make it genuinely capable on a tablet; docked for missing `KEY-08` shortcut discovery, `PTR-04` tooltip gaps, and unobserved keyboard list arrows (`LIST-07`) / timed latency (`RESP-01/02`, `FOOT-02`). |
| 10 | **Overall** | **8.1** | Strong | ceiling `9.8` (`7.8 + 2.0`) | The most cohesive and reliable of the three targets—genuinely tablet-native rather than a stretched phone UI—held back mainly by two-pane `"More actions"` disambiguation and desktop keyboard/tooltip polish. |

---

### Target C: Android Foldable

| # | Category | Score | Band | Cap / Sub-score | Evidence & Principles |
|---|---|---:|---|---|---|
| 1 | **Typography** | **8.4** | Strong | — | `hierarchy`, `craft`, `accessibility`. Same crisp Roboto scale, `tnum`, zero `TYPE-08` defects, clean 200% content scaling (`fold/large/*`), and clean cover-screen editing (`fold/editing/24-f6-03-closed.png`). Minor dock for `Playlists` `0dp` rail margin at 200% (`fold/large/10-f1-01-playlists.png`). |
| 2 | **Hierarchy** | **7.7** | Strong | — | `content-first`, `hierarchy`, `simplicity-not-minimalism`. Flat unfolded (`sim/fold/light/31-podcast.png`), cover (`fold/probes/11-closed.png`), book (`fold/probes/01b-half-open.png`), and tabletop Now Playing (`fold/behaviour/03-1-tabletop.png`) show strong hierarchy; pulled down noticeably by tabletop list–detail (`fold/probes/05a-tabletop.png`, `05b-tabletop-scrolled.png`), where chrome (Library list + mini player + bottom bar) crowds out 100% of Podcast Episodes, plus two-pane twin `⋮`/gear ambiguity. |
| 3 | **Spacing & density** | **7.4** | Strong | — | `hierarchy`, `craft`, `conventions`. Clean flat, book, and cover proportions plus split-keyboard search (`fold/editing/10-f5-01-search.png`), dragged down by tabletop list–detail leaving only `~213–250dp` for the Podcast detail pane below the horizontal fold (`Search Episodes` clipped to `22.6dp`/`46.4dp` behind the mini player), Library's popup menu crossing the pane boundary over detail artwork (`fold/light/33-f2-04-overflow.png`), and 200% rail margin tightness. |
| 4 | **Color & contrast** | **8.5** | Strong | — | `color-restraint`, `accessibility`, `conventions`. Matches Phone/Tablet WCAG pass across Light and Dark themes; same minor Speed gray label, stats baseline, and `APPEAR-03` N/O notes. |
| 5 | **Iconography** | **7.9** | Strong | — | `conventions`, `craft`, `plain-language`. Cohesive Material Symbols; docked identically to Tablet for simultaneous twin `⋮` and twin gear icons across two-pane headers. |
| 6 | **Consistency & polish** | **7.6** | Strong | stability **8.3** *(light/dark/200%)* | `craft`, `conventions`, `stability`. Strong `0.0dp` flat-posture stability and seamless cover↔flat continuity (`03-2/3`, `07-2/3`, `24-f6-03-closed`). Pulled down by tabletop list–detail failure (`05a/05b-tabletop.png`), Library popup crossing the pane seam onto detail artwork (`33-f2-04-overflow.png`), plus shared Speed label / `Download` overflow / `COPY-04` / `PTR-04` blemishes. |
| 7 | **Clarity** | **7.7** | Strong | — | `plain-language`, `feedback`, `discoverable-commands`. Same clear copy, docked for duplicate `"More actions"` across 30 two-pane XMLs (`fold/light/33-f2-04-overflow.png`), tabletop detail hiding all Episodes, `COPY-04`, and `"Switch Playlist"` repetition. |
| 8 | **Platform fit** | **6.9** | Competent *(capped)* | **Capped by `WIN-03` (Major)**; uncapped **7.3** (`L 7.4`, `B 7.3`) | `conventions`, `discoverable-commands`, `stability`. Impressive cover↔flat continuity (`B7`), F9 process-death recovery (`fold/lifecycle/03-f9-03-reopen.png`), book layout (`01b-half-open.png`), and tabletop Now Playing (`03-1-tabletop.png`), **capped at `6.9`** because tabletop `ListDetailPanes` (`AdaptiveFrame.kt:118-133`) splits master/detail across the horizontal hinge while keeping mini player + bottom bar underneath, making Podcast detail browsing unusable (`0` Episodes visible even after scrolling). |
| 9 | **Interaction & feedback** | **7.8** | Strong *(partial: no timed runs)* | — | `keyboard-efficiency`, `forgiveness`, `feedback`, `direct-manipulation`. Pointer hover/right-click (`11-hover`, `11-right`), `Ctrl+A`/`Ctrl+Z`, split keyboard (`10-f5-01-search.png`), and proven process-death recovery; docked for unusable tabletop detail scroll (`05b-tabletop-scrolled.png`), missing `KEY-08` shortcut helper, `PTR-04` tooltips, and unobserved timed latency. |
| 10 | **Overall** | **7.4** | Strong | ceiling `8.9` (`6.9 + 2.0`) | Strong in flat, cover, book, and tabletop Now Playing, but tabletop list–detail breaks a primary foldable posture and drags the whole foldable experience below Tablet and Phone until fixed. |

---

## 6. Severity-Ranked Findings

### Major Findings (Category-Capping)

1. **[Major — Foldable] Wide tabletop `ListDetailPanes` crushes Podcast detail behind mini player & bottom bar (`WIN-03`, `L5`, `B8`)**
   - **Evidence:** [`fold/probes/05a-tabletop.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/probes/05a-tabletop.png), [`05b-tabletop-scrolled.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/probes/05b-tabletop-scrolled.png), [`fold/behaviour/07-1-tabletop.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/behaviour/07-1-tabletop.png) (plus matching `.xml` trees).
   - **Measured problem:** At `883×852dp` with a horizontal separating fold at `y ≈ 426dp`, the lower pane shares the bottom half with the `72dp` mini player, `80dp` bottom navigation bar, and `~24dp` gesture inset—leaving only `~213–250dp` for the Podcast detail pane. `Search Episodes` is clipped to `22.6dp` (`05a-tabletop.xml`) / `46.4dp` (`07-1-tabletop.xml`) behind the mini player, and **0 Episodes are visible even after scrolling** (`05b-tabletop-scrolled.png`).
   - **Likely cause:** [`AdaptiveFrame.kt:118-133`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/AdaptiveFrame.kt#L118-L133) stacks `list` above the horizontal hinge and `DetailColumn(detail)` below it while keeping `PodListNavigationSuite` bottom bar + `PlayerContainer` mini player docked at the bottom edge.
   - **Smallest useful fix:** In horizontal tabletop posture for non-player screens, either keep side-by-side two-pane `ListDetailPanes` in the upper half above the fold (with navigation rail on the left and mini player / playback controls below the fold), or show single-pane focused detail above the fold and navigation/player controls below the fold—matching the successful split already used by tabletop Now Playing (`03-1-tabletop.png`).

2. **[Major — Phone] Landscape IME editing hides top bar and clips `New Playlist` `"Name"` label under status bar (`WIN-03`, `L3`)**
   - **Evidence:** [`phone/editing/24-f6-03-rotated.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/editing/24-f6-03-rotated.png) and [`24-f6-03-rotated.xml`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/editing/24-f6-03-rotated.xml).
   - **Measured problem:** In landscape (`914×411dp`) with the soft keyboard open, `EditText` (`Weekend`) rises to `y = 50px` (`19.0dp`) while the scroll viewport clips at the `74px` (`28.2dp`) status-bar bottom, slicing the top half off the floating `"Name"` label (`bounds=[680,74][762,98]`, height `9.1dp`). Simultaneously, the `Library` destination in the NavigationRail is covered by the IME and no visible `Back` button remains in the hidden top bar.
   - **Likely cause:** [`PodListScreens.kt:287-291`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L287-L291) replaces the top bar with `Spacer(Modifier.statusBarsPadding())` when `editingInLandscape` is true, and [`PlaylistSettingsScreen.kt:94`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PlaylistSettingsScreen.kt#L94) applies `.verticalScroll(...).padding(16.dp)`; when `FocusedInputModifier` scrolls to keep the field and buttons above the IME, the floating label (`-8dp` above the field outline) scrolls past the `y = 74px` viewport clip edge.
   - **Smallest useful fix:** Keep a compact top inset buffer (`contentPadding` / minimum `12dp` top clearance above the `OutlinedTextField` inside the scroll region that `bringIntoView` includes, e.g., wrapping the field + label in a top-padded `bringIntoViewRequester` container or restoring a compact `48dp` landscape header with Back) and apply `imePadding()` / compact spacing to the NavigationRail so `Library` isn't buried under the IME.

### Minor Findings (Non-Capping Craft, Clarity & Polish)

3. **[Minor — Tablet, Foldable] Ambiguous duplicate `"More actions"` labels & twin gear icons on simultaneous two-pane headers (`Clarity`, `AX-01` disambiguation, `Iconography`)**
   - **Evidence:** [`tablet/light/33-f2-04-overflow.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/light/33-f2-04-overflow.png) vs [`tablet/dark/23-f2-04-more.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/dark/23-f2-04-more.png), [`fold/light/33-f2-04-overflow.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/light/33-f2-04-overflow.png); verified across 24 Tablet XMLs and 30 Foldable XMLs.
   - **Measured problem:** Both the left Library top bar and right Podcast/Episode top bar expose identical `content-desc="More actions"`, causing label collisions (the automated capture itself hit Library's `Refresh all feeds` menu instead of Episode's overflow in light mode on both Tablet and Fold), and on Fold the Library popup extends past the pane seam onto the detail pane's `DF` artwork. Two gear icons (`Settings` and `Subscription settings`) also sit on the same top row.
   - **Likely cause:** [`PodListScreens.kt:349`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L349), [`PodListScreens.kt:742`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L742), and [`PodcastPageScreen.kt:476`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PodcastPageScreen.kt#L476) all reuse `R.string.more_actions`.
   - **Smallest useful fix:** Give each pane's overflow button a scoped accessible name (`"Library actions"`, `"Podcast actions"`, `"Episode actions"`) and align Library's `DropdownMenu` within the left pane's trailing inset so it doesn't cross onto detail artwork.

4. **[Minor — Phone, Tablet, Foldable] `ActionTooltip` clamps over focused top-bar icons & hover tooltip absent on `Play Now` (`PTR-04`)**
   - **Evidence:** [`phone/behaviour/09-tab.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/behaviour/09-tab.png), [`10-second-tab.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/behaviour/10-second-tab.png), [`tablet/behaviour/11-hover.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/behaviour/11-hover.png).
   - **Measured problem:** Focusing `Back` or `Subscription settings` via Tab renders the `PlainTooltip` directly over the upper edge of the focused icon button and adjacent green Subscribed badge; hovering `Play Now` shows a hover tint with no tooltip.
   - **Likely cause:** [`EditorComponents.kt:298`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/EditorComponents.kt#L298) hardcodes `TooltipAnchorPosition.Above` even for top-app-bar controls near `y = 0`, where the popup provider clamps downward onto the anchor.
   - **Smallest useful fix:** Use `TooltipAnchorPosition.Below` for top-app-bar `ActionIcon` controls so tooltips open cleanly into open content space below the bar.

5. **[Minor — Tablet, Foldable] No keyboard shortcut discovery / Android Keyboard Shortcuts Helper (`KEY-08`, `B6`)**
   - **Evidence:** [`MainActivity.kt:87`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L87), [`Selection.kt:77`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/Selection.kt#L77), [`sim/tablet/light/50-settings.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/tablet/light/50-settings.png).
   - **Measured problem:** PodList supports `Ctrl+Z` (Undo) and `Ctrl+A` (Select all), but exposes neither `Activity.onProvideKeyboardShortcuts()` (Android's `Meta+/` shortcut overlay) nor an in-app shortcuts listing under `Settings > Help`.
   - **Smallest useful fix:** Override `onProvideKeyboardShortcuts()` in `MainActivity` to advertise `Ctrl+Z`, `Ctrl+A`, and playback/search shortcuts when hardware keyboard users press `Meta+/`.

6. **[Minor — Phone, Tablet, Foldable] 200% font-scale navigation chrome breathing room (`Typography`, `Spacing & density`)**
   - **Evidence:** [`phone/large/10-f1-01-playlists.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/large/10-f1-01-playlists.png), [`tablet/large/10-f1-01-playlists.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/large/10-f1-01-playlists.png), [`tablet/large/33-settings.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/large/33-settings.png), [`fold/large/10-f1-01-playlists.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/fold/large/10-f1-01-playlists.png).
   - **Measured problem:** At 200% font scale, content reflows cleanly with zero clipped text, but on Tablet/Fold `"Playlists"` spans the entire `110dp` NavigationRail width (`0dp` left/right padding against the display edge and list pane), and on Phone the selected-tab pill touches the top edge of the `80dp` bottom bar.
   - **Smallest useful fix:** Add `8dp` horizontal padding (`126dp` rail width at `fontScale ≥ 1.5f`) for Tablet/Fold rails and allow `NavigationBar` height to grow slightly (`88–96dp`) at large font scales.

7. **[Minor — Phone, Tablet, Foldable] Now Playing Speed (`1.0×`) label color mismatch (`Color & contrast`, `Consistency & polish`)**
   - **Evidence:** [`sim/phone/light/15-expanded.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/light/15-expanded.png), [`sim/tablet/light/15-expanded.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/tablet/light/15-expanded.png), [`sim/phone/dark/15-expanded.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/dark/15-expanded.png).
   - **Measured problem:** The Speed tile uses a `primary` blue icon with a gray `onSurfaceVariant` `"1.0×"` label, whereas peer tiles (`Sleep`, `Episode`, `Entries · 3 next`) use `primary` blue for both icon and label.
   - **Likely cause:** [`PlayerPresentation.kt:255`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L255) overrides `labelColor = MaterialTheme.colorScheme.onSurfaceVariant` on the Speed tile only.
   - **Smallest useful fix:** Remove the override (or match all four tiles' resting vs. active-override color rule consistently).

8. **[Minor — Phone, Tablet, Foldable] Settings section capitalization mismatch (`COPY-04`)**
   - **Evidence:** [`sim/phone/light/50-settings.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/light/50-settings.png), [`tablet/large/33-settings.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/tablet/large/33-settings.png).
   - **Measured problem:** `"Playback Settings"` uses Title Case while peer Settings headers `"Your listening"` and `"Your podcasts"` (and `"Subscription settings"` / `"Playlist settings"`) use Sentence case.
   - **Likely cause:** [`strings.xml:151`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/res/values/strings.xml#L151) & [`strings.xml:219`](file:///Users/sarvagnan/Documents/PodcastClient/apps/android/app/src/main/res/values/strings.xml#L219).
   - **Smallest useful fix:** Change `"Playback Settings"` to `"Playback settings"` (unless `Playback Settings` is an intentional capitalized domain proper noun like `Download Rule`, in which case `"Subscription settings"` and `"Playlist settings"` should align).

9. **[Minor — Phone, Tablet, Foldable] Redundant `Download` in Episode overflow, repeated `"Switch Playlist"` copy, and truncated `3, 1, 0` stats ticks (`Hierarchy`, `Clarity`, `Consistency & polish`)**
   - **Evidence:** [`sim/phone/light/33-menu.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/light/33-menu.png), [`sim/phone/light/18-entries.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/sim/phone/light/18-entries.png), [`phone/editing/03-listening.png`](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-21-review/phone/editing/03-listening.png).
   - **Smallest useful fixes:** Replace the 2-item Episode `⋮` menu with a direct `Share Episode` icon button when `Download` is already visible on screen (or omit `Download` from `⋮`); change inactive row buttons on `Entries` from `"Switch Playlist"` to `"Switch"` under the `"Switch Playlist"` heading; round the Listening stats chart ceiling to an even integer (e.g., `4, 2, 0`) so Y-axis ticks are evenly spaced.

---

## 7. Highest-Impact Design Opportunities (One per Target)

1. **Android phone — Fix landscape IME editing clearance (`PodListScreens.kt:287-291`, `PlaylistSettingsScreen.kt:94`):** Keep the `"Name"` field label cleanly unclipped below the status bar (with a reachable Back route and unobstructed rail) when typing in landscape. *Side-by-side proof:* `phone/editing/24-f6-03-rotated.png` shows the full floating `"Name"` label (`≥ 16dp` tall) with clear margin below the status bar, lifting Phone **Platform fit** from `6.9` to `~8.0` and **Overall** past `8.1`.
2. **Android tablet — Disambiguate two-pane top bars & add keyboard shortcut discovery (`PodListScreens.kt`, `PodcastPageScreen.kt`, `MainActivity.kt`):** Give Library, Podcast, and Episode menus distinct scoped labels (and direct `Share Episode` instead of a redundant `Download` overflow), plus wire `onProvideKeyboardShortcuts()`. *Side-by-side proof:* `tablet/light/33-f2-04-overflow.png` unambiguously opens the Episode action without colliding with Library's bar, and `Meta+/` exposes every keyboard shortcut cleanly.
3. **Android foldable — Redesign wide tabletop layout for non-player screens (`AdaptiveFrame.kt:118-133`):** Stop sandwiching `ListDetailPanes` below the horizontal hinge between Library above and the mini player + bottom bar below. Keep content panes above the fold and playback/navigation chrome below the fold (mirroring tabletop Now Playing `03-1-tabletop.png`). *Side-by-side proof:* `fold/probes/05a-tabletop.png` and `05b-tabletop-scrolled.png` show readable, scrollable Episodes immediately without clipping `Search Episodes`, lifting Foldable **Platform fit** from `6.9` to `~8.0` and closing the gap with Tablet.
