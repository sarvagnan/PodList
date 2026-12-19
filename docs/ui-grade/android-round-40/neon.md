# PodList Android UI Grade — Round 40 (Independent Audit)

**Reviewer:** Independent review (`neon.md`)
**Scope:** Android Phone, Android Tablet, and Android Foldable (each graded independently)
**Methodology:** [BRIEF.md](file:///Users/sarvagnan/Documents/PodcastClient/docs/ui-grade/android-round-40/BRIEF.md) and [UI_Guidelines/CRITIQUE.md](file:///Users/sarvagnan/Documents/UI_Guidelines/CRITIQUE.md) (guidelines commit `0c0e8dd`)
**Evidence Root:** [podlist-grading/android-40/](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/) (frozen APK `v0.1.0`, SHA-256 `34de48c05f1108f3d2380539c1130e19ff6f5c79e33d87d36795dc9635174d35`, and frozen app/design sources under [frozen/](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/))

## Disclosure & Mandatory Calibration

- **Prior score exposure:** **None.** Zero prior PodList reviews, grades, beads/issues, or git history were read; no startup memory was used. All observations, measurements, and scores below come exclusively from the frozen Round 40 evidence bundle and `~/Documents/UI_Guidelines`.
- **Mandatory pre-audit calibration** (scored after reading the rubric and opening the two reference screenshots, *before* opening any PodList screenshot or source file):

| Calibration Screenshot | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity | Mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [things/02-project-headings.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png) | 9.2 | 9.3 | 9.1 | 8.0 | 8.7 | 9.0 | 9.0 | 8.90 |
| [bbedit/30-settings-menus-and-shortcuts.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png) | 8.1 | 8.0 | 8.4 | 7.8 | 6.5 | 7.8 | 8.3 | 7.84 |

---

## Executive Summary

| Target | Overall | Platform Fit | Core Checklist Coverage | Pass / Fail / N/O / N/A (of 81) | Highest-Priority Takeaway |
|---|---:|---:|---:|---|---|
| **Android Phone** | **7.9** | **6.9** *(capped from 8.2 by `WIN-03` major)* | **68.9%** (51 / 74) | 49 / 2 / 23 / 7 | Fix expanded Now Playing top inset (`PlayerPresentation.kt:159`) to include `displayCutout` so the drag handle clears the Pixel 7 cutout band (`23.6 dp` shift in light player frames). |
| **Android Tablet** | **8.3** | **8.4** | **68.9%** (51 / 74) | 50 / 1 / 23 / 7 | Strong 2-pane list-detail, 592 dp reading cap, freeform resize, hover + right-click, and process-death recovery; unify Settings radio-sheet `Done` dismissal and `COPY-01` label. |
| **Android Foldable** | **8.4** | **8.5** | **68.9%** (51 / 74) | 50 / 1 / 23 / 7 | Standout book, tabletop (pre/post scroll), and cover-display (light/dark/200%) continuity; share the radio-sheet, copy, and `AppModel` retry-delay fixes. |

---

## 1. Frame, Evidence, Measurements & Cross-Screen Inventory

### Frame & Platform Era
1. **Product:** PodList Android (`app.podlist`, v0.1.0), a standalone and optionally server-synced podcast client organized around **Views** (dynamic episode filters), **Playlists** (curated queues with Entries/History/Timeline), and **Library** (Subscriptions, Search, Add podcasts).
2. **Primary users & tasks:** Podcast listeners who browse filtered Views, curate and reorder Playlists, listen via persistent mini/expanded players with speed/sleep/audio effects, search their Library, and manage subscriptions/OPML.
3. **Targets audited (separately):**
   - **Android Phone:** Pixel 7 (`411 × 914 dp`, `420 dpi`, `2.625 px/dp`), portrait & landscape (`914 × 411 dp`).
   - **Android Tablet:** Large tablet (`1280 × 800 dp`, `160 dpi`, `1.0 px/dp`), landscape, portrait (`800 × 1280 dp`), and compact freeform window.
   - **Android Foldable:** Inner display (`841 × 701 dp`, `420 dpi`, `2.625 px/dp`) in flat, book, and tabletop postures, plus closed cover display (`412 × 915 dp`, `2.625 px/dp`).
4. **Posture:** Calm, content-first utility with disciplined keyboard and accessibility support (closer to Things' quiet scannability than dense tool chrome, while supporting power workflows like Views, multi-step Undo/Redo, and audio processing).
5. **Platform & toolkit era:** Android 16 (API 36) on real emulators; Android 17 (API 37) on APKsim; `compileSdk 37` (`37.2`), `targetSdk 37`, `minSdk 34`; Jetpack Compose BOM `2026.09.00`, Material 3 `1.4.0`, `material3-adaptive-navigation-suite`, `androidx.window` `Foldable` support, Media3 `MediaSessionService`.
6. **Owner-fixed choices (respected; effects and accessibility trade-offs still scored):**
   - Three top-level destinations: **Views**, **Playlists**, **Library**.
   - **View** terminology (plus PodList nouns **Playlist**, **Entry**, **Episode**, **Subscription**).
   - PodList brand blue **`#2b50c8`** in light mode (tonal counterpart `#b8c4ff` in dark mode).
   - Artwork-led Mini Player and expanded Now Playing without visible podcast or Episode title text (retaining full identity in TalkBack/accessibility names).
7. **Evidence split & runtime rule (`comparison.tsv`):**
   - [comparison.tsv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/comparison.tsv) confirms APKsim (`sim/`) matches real emulator geometry within `≤ 0.41 dp` across all anchors **except phone light player** (`sim/phone/light/15-expanded` vs `phone/player/02-f4-02-expanded`), where `Collapse Now Playing` differs by **`24.0 dp`** and `Position`/`Play`/`Sleep, Off` differ by **`6.476 dp`**.
   - Per [BRIEF.md](file:///Users/sarvagnan/Documents/PodcastClient/docs/ui-grade/android-round-40/BRIEF.md), phone light player is scored exclusively from emulator fallback frames (`phone/player/01..07`, `phone/light/13..19`), ignoring `sim/phone/light/15..20` (`diagnostic`). Root-cause verification of that `24.0 dp` difference revealed a real `displayCutout` inset defect in [PlayerPresentation.kt:159](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L159) (detailed below).

### Evidence Inspected
- **Visual inspection:** **88 PNGs** opened and inspected directly — 2 calibration screenshots plus **86 PodList screenshots** across all 3 targets, appearances, postures, and passes:
  - **Phone (49 PNGs):** `sim/phone/setup/{01-welcome,03-first}.png`, `sim/phone/light/{11-queue,30-library,31-podcast,32-episode,36-add,50-settings}.png`, `sim/phone/dark/{00-start,12-actions,15-expanded}.png`, `phone/light/13-f1-04-expanded.png`, `phone/player/{01-f4-01-base,02-f4-02-expanded}.png`, `phone/behaviour/{02-expanded,03-rotated}.png`, `phone/dark/{02-f4-02-expanded,21-f2-02-podcast,21a-search-tapped}.png`, `phone/large/{02-f4-02-expanded,21-f2-02-podcast,33-settings}.png`, `phone/editing/{03-listening,06-new-view,24-f6-03-rotated}.png`, `phone/probes/{03-f7-03-ctrl-a,20-local-start,20a-guide-large,20a1-guide-add,20b-hide,20c-hide-large,20e-direct-add}.png`, `phone/feedback/{01-duplicate,04-undo,04c-after-snackbar,06-normal,07-contrast-requested,12-dark-tab,13-large-tab,17-shortcuts}.png`, `fallback/phone/{1-mini,1-expanded,2-expanded,2b-error,15-1-back}.png`, `settings/phone/04-stats.png`, `trim/phone/{02-trim,05-undo}.png`, `reveal/phone/13-swipe-right.png`.
  - **Tablet (18 PNGs):** `sim/tablet/setup/03-first.png`, `sim/tablet/light/{11-queue,15-expanded,31-podcast,36-add}.png`, `sim/tablet/dark/{18-entries,50-settings}.png`, `tablet/behaviour/{07-rotated,11-hover,11-right}.png`, `tablet/large/{02-f4-02-expanded,10-f1-01-playlists,33-settings}.png`, `tablet/editing/03-listening.png`, `tablet/probes/{11-window-request,20a-guide-large}.png`, `audio/tablet/01-return-settings.png`, `supplement/tablet/19-redone.png`.
  - **Foldable (19 PNGs):** `sim/fold/setup/03-first.png`, `sim/fold/light/16-sleep.png`, `sim/fold/dark/{15-expanded,31-podcast}.png`, `fold/behaviour/{03-0-book,03-1-tabletop,03-2-closed,11-hover,11-right}.png`, `fold/large/{02-f4-02-expanded,10-f1-01-playlists,21-f2-02-podcast}.png`, `fold/editing/03-listening.png`, `fold/probes/{05a-tabletop,05b-tabletop-scrolled,11a-cover-dark,11b-cover-large,16-cover-results}.png`, `fallback/fold/16-entries.png`.
- **Automated tree, log, and source audits:** All 180 APKsim Compose semantics JSONs and all 755 emulator UIAutomator XML trees scanned for `AX-01` unnamed interactive controls and `< 48 dp` non-clipped touch targets; full pass logs (`light.log`, `matrix.log`, `extra.log`, `probes.log`, `lifecycle.log`, `feedback.log`, `settings.log`, `audio.log`, `trim.log`, `reveal.log`, `fallback.log`, `no-cover-server.log`, `toolbar.log`, `tests.txt`); frozen sources (`AndroidManifest.xml`, `MainActivity.kt`, `AppModel.kt`, `AdaptiveFrame.kt`, `PlayerPresentation.kt`, `ButtonControls.kt`, `EditorComponents.kt`, `SettingsScreen.kt`, `AudioSettingsEditor.kt`, `PlaybackActions.kt`, `strings.xml`, `UiStabilityTest.kt`, `SheetFeedbackTest.kt`, `AdaptiveLayoutTest.kt`, `UiPerfReviewFixesTest.kt`).

### Flow Run Verification Summary (All Special Passes)
- **Protocol 11 replay server Settings (`sim/*/light/50-settings`, `sim/tablet/dark/50-settings`):** Displays `Audio effects unavailable` section with `Server update required` per row while maintaining full contrast (`8.86:1` light, `10.89:1` dark).
- **Tablet & Foldable pointer hover & secondary click (`tablet/behaviour/11-{hover,right}`, `fold/behaviour/11-{hover,right}`):** Hover visibly highlights both the Episode row and circular Play button; secondary click opens a 1 dp-outlined contextual menu (`Play now`, `Add to a Playlist`, `Select Episode`) at the pointer. No hover tooltip appeared within 550 ms (`PTR-04` kept `N/O`).
- **`editing` Listening stats (`{phone,tablet,fold}/editing/03-listening.png`):** Reached on all three targets showing 3-period summary cards, streak, 30-day chart, and info controls.
- **`settings/` standalone pass:** On all 3 targets, `Volume boost`, `Normalize volume`, and `Mono audio` toggled `false → true → false` with Undo snackbars, navigated to empty Listening stats (`No listening yet…`), and verified dark mode and 200% text.
- **`audio/` pass:** Phone opened `Trim silence` and Listening stats; on tablet and fold, Settings returned already scrolled past `Trim silence` (`audio/tablet/01-return-settings.png` starts at `Normalize volume` / `Enhance speech`), so the `audio` script did not reach `Trim silence` on tablet/fold (script scroll-position limitation, not an app bug).
- **`trim/` standalone pass:** On all 3 targets, opened `Trim silence` sheet (heading, description, 2-second silence example, Off/Gentle/Balanced/Aggressive, Done), selected `Gentle`, scrolled away, and verified `Ctrl+Z` / `Ctrl+Shift+Z` scrolled `Trim silence` back into view showing `Off` / `Gentle` with matching snackbars.
- **`reveal/` 20-step pass:** On all 3 targets, verified (a) offscreen `Trim silence` scroll-into-view on `Ctrl+Z` / `Ctrl+Shift+Z` (`DATA-05` pass), (b) two consecutive toggles (`Normalize volume` + `Mono audio`) undone and redone independently in LIFO order with zero scroll jump, (c) `Resume with context` toggle/undo/redo, and (d) `Swipe right` (`Star` ↔ `Play`) and `Swipe left` (`Play` ↔ `Star`) undo/redo.
- **`fallback/` pass (no-cover server, port 8766):**
  - Missing artwork renders consistent geometric initials tiles (`DF` blue corners, `MH` brown stripes) in both mini and expanded players across Entries 1–2 (`fallback/phone/{1-mini,1-expanded,2-expanded}.png`).
  - HTTP 503 during sync (`GET /api/sync/pull?since=26 HTTP/1.1 503`) displays `"The server couldn’t sync. Showing local data."` + `Try again` snackbar (`2b-error.png`) without shifting player/queue controls, then recovers cleanly (`2c-recovered`).
  - `Ctrl+P` toggles Play/Pause on all 3 targets; `Ctrl+F` collapses Now Playing and focuses Library Search so typing `r` and pressing Delete edits the query directly; `Play next` inserts into the queue (`4 → 5`); opening Entries and switching to `Commute` keeps IME closed (`ime shown False`); phone standalone 200% Add podcasts hides keyboard on first Back (`15-1-back`) and returns to Views on second Back (`15-2-back`); fold collapse/reopen/Entries keeps IME closed (`16-entries`).
- **`supplement/` pass (`toolbar.py`):** On all 3 targets, toolbar `Redo: Restore Playlist “Outdoors”` restored `Outdoors` (`supplement/tablet/19-redone.png`) and transitioned cleanly to `Undo: Move Playlist “Outdoors” to Trash` after snackbar dismissal.
- **F6 (`editing` / `extra.log`) vs F9 (`lifecycle` / `lifecycle.log`):** F6 `am kill` did **not** kill the process on any target (`after kill` PIDs unchanged: `5014` phone, `5188` tablet, `5212` fold), so F6 verifies rotation/folding/background draft retention (`Weekend`), not process death. F9 **did** achieve real OS process death on all 3 targets (phone `12235 → none → 12457`, tablet `12285 → none → 12507`, fold `14542 → none → 14757`) and restored `"Outdoors"` cleanly (`DATA-01` pass).
- **F10 (`feedback`):** Duplicate Playlist validation (`There’s already a Playlist called “Default”.`, Create disabled), Enter submits & focuses `Entries`, `Ctrl+Z` moves `Outdoors` to Trash & focuses `New Playlist` while keeping toolbar history icon hidden until snackbar yields (`04c-after-snackbar.png` reveals it in its fixed-width slot without shifting `+` or Settings), `Ctrl+Shift+Z` restores `Outdoors` & refocuses `Entries`, and `Tab` / `Shift+Tab` draws a visible 2 dp focus ring across `Entries → History → Timeline → History → Find Episodes` in light, dark, and 200% text while the selected tab keeps its underline.
- **Fold cover search (`fold/probes/14–16`) & Phone dark F2 (`phone/dark/21, 21a, 21b`):** Typing `"quiet"` on the fold cover display replaced the pre-selected query cleanly (`16-cover-results.png`: `1 Episode`); phone dark Podcast arrival (`21-f2-02-podcast.png`) kept keyboard closed until `Search Episodes` was deliberately tapped (`21a-search-tapped.png`).
- **Automated test verification (`checks/`):** `9/9` emulator tests pass on all 3 targets (`UiStabilityTest` 8 + `SheetFeedbackTest` 1), verifying real platform `AccessibilityNodeInfo` and Compose merged/unmerged trees, 48 dp targets, snackbar non-overlap, and 0 dp action stability on first playback tick. `AdaptiveLayoutTest.kt` uses Robolectric simulated window/fold bounds (`1 px = 1 dp`), which verifies adaptive logic rather than physical hinge behavior.

### Reproducible Measurements

#### 1. Contrast Measurements (ImageMagick `magick` pixel sampling + WCAG 2.1 luminance)

| Element & State | Foreground | Background | Ratio | Threshold | Verdict |
|---|---|---|---:|---:|---|
| Light primary text (`sim/phone/light/31-podcast.png`) | `#1b1b21` | `#faf8ff` | **16.27:1** | 4.5:1 | Pass |
| Light secondary text (`sim/phone/light/31-podcast.png`) | `#46464f` | `#faf8ff` | **8.86:1** | 4.5:1 | Pass |
| Light PodList blue on surface / sheet / current-entry tint | `#2b50c8` | `#faf8ff` / `#f4f3fc` / `#efeffc` | **6.46 / 6.18 / 5.97:1** | 4.5:1 | Pass |
| Light primary button text on `#2b50c8` | `#ffffff` | `#2b50c8` | **6.81:1** | 4.5:1 | Pass |
| Light error text (`phone/feedback/01-duplicate.png`) | `#ba1a1a` | `#faf8ff` | **6.13:1** | 4.5:1 | Pass |
| Light Subscribed badge (`sim/phone/light/31-podcast.png`) | `#ffffff` | `#176b39` | **6.57:1** | 4.5:1 | Pass |
| Light outlined button border & progress track | `#777680` | `#faf8ff` | **4.25:1** | 3.0:1 | Pass |
| Light snackbar text / action (`phone/feedback/04-undo.png`) | `#f2f0fa` / `#b8c4ff` | `#303038` | **11.60 / 7.71:1** | 4.5:1 | Pass |
| Light unavailable Settings label (`sim/phone/light/50-settings.png`) | `#46464f` | `#faf8ff` | **8.86:1** | 4.5:1 | Pass |
| Dark primary / secondary text (`sim/phone/dark/00-start.png`) | `#e4e1e9` / `#c7c5d0` | `#121318` | **14.35 / 10.89:1** | 4.5:1 | Pass |
| Dark primary accent on surface / sheet (`sim/phone/dark/15-expanded.png`) | `#b8c4ff` | `#121318` / `#1a1b23` | **10.93 / 10.10:1** | 4.5:1 | Pass |
| Dark `onPrimary` button label (`sim/phone/dark/15-expanded.png`) | `#002781` | `#b8c4ff` | **7.70:1** | 4.5:1 | Pass |
| Dark error / Subscribed badge | `#ffb4ab` / `#121318` | `#121318` / `#80db9a` | **10.93 / 11.06:1** | 4.5:1 | Pass |
| Dark popup border (`sim/phone/dark/12-actions.png`) | `#e4e1e9` | `#1e1f27` | **13.69:1** | 3.0:1 | Pass |
| Player `1/4` badge (light / dark) | `#ffffff` / `#e4e1e9` | `#303038` / `#282931` | **11.60 / 10.12:1** | 4.5:1 | Pass |
| All 8 fallback artwork swatches (`ArtworkImage.kt:448-449`, e.g. `DF` `#274baa`, `MH` `#874021`) | `#ffffff` | `#274baa` .. `#874021` | **7.15–7.86:1** | 4.5:1 | Pass |

#### 2. System High-Contrast Verification (`06-normal.png` → `07-contrast-requested.png` → `08-normal-restored.png`)
- Pixel diff below status bar (`magick compare -metric AE`): Phone **3,662.26 px**, Tablet **3,914.13 px**, Foldable **5,032.15 px** changed between `06` and `07`; **0 px** diff between `06` and `08` on all 3 targets (clean revert).
- Measured contrast shift (`phone/feedback/06-normal.png` → `07-contrast-requested.png`):
  - Secondary text (`Keeps Entries`): **8.86:1 → 16.27:1**
  - Primary link/button (`Make active`): **6.46:1 → 12.40:1**
  - Tab divider rule: **1.62:1 → 8.86:1**
- Minor code gap ([MainActivity.kt:245-252](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L245-L252)): `error` (`6.13:1`) and `subscribed` (`6.57:1`) are not boosted toward 7:1 under `contrast = 1.0` (both still pass 4.5:1 AA).

#### 3. Pixel 7 Display-Cutout Inset Shift (Root Cause of `comparison.tsv` Phone Player Divergence)
- Pixel 7 emulator (`420 dpi`, `2.625 px/dp`) has a `136 px` (`51.8 dp`) top display cutout.
- Normal `TopAppBar` screens ([PodListScreens.kt:371](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L371), [PodcastPageScreen.kt:580](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PodcastPageScreen.kt#L580)) use `WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)`, keeping top-bar buttons anchored at `y = 157..283 px` (`136 + (168 − 126)/2 = 157`) across *every* run—even when SystemUI transiently reported `statusBars = 74 px` in early `light`/`player` captures.
- Expanded `NowPlaying` ([PlayerPresentation.kt:159](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L159)) instead uses `Modifier.statusBarsPadding()` without `displayCutout`:
  - In `phone/light/13-f1-04-expanded.png` and `phone/player/02-f4-02-expanded.png` (`statusBars = 74 px < displayCutout 136 px`): drag handle sits at **`y = 116..126 px`** (inside the `0..136 px` cutout band) and `Collapse Now Playing` sits at **`y = 148..274 px`**.
  - In `phone/behaviour/02-expanded.png`, `phone/dark/02-f4-02-expanded.png`, and `fallback/phone/1-expanded.png` (`statusBars = 136 px`): drag handle sits at **`y = 178..188 px`** and `Collapse Now Playing` at **`y = 210..336 px`** — a **`62 px` (`23.6 dp`)** vertical jump (`24.0 dp` in `comparison.tsv`).
- [PodListScreens.kt:341](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L341) similarly uses `Modifier.statusBarsPadding()` when the compact landscape editor bar hides.

#### 4. Exhaustive Accessibility & Touch-Target Geometry Scan
- **Unnamed interactive controls (`AX-01`):** **0** across all 180 APKsim Compose JSON trees and **0** across all 755 emulator XML trees (the 14 phone / 6 tablet / 14 fold raw XML matches were confirmed viewport-clipped edge slivers of scrolled list rows).
- **Touch targets `< 48 dp` (`L3`):** **0** non-clipped controls across all 755 emulator XML trees (all raw `< 47 dp` hits were partially scrolled list rows at viewport edges).

### Cross-Screen Inventory & Mismatches

| Surface / Pattern | Phone | Tablet | Foldable | Mismatches / Notes |
|---|---|---|---|---|
| **Primary Navigation** | Bottom bar (portrait), 80 dp rail (landscape) | 80 dp rail (landscape & portrait), bottom bar (compact freeform) | 80 dp rail (inner flat/book/tabletop), bottom bar (cover) | Consistent active-pill highlight across all sizes. |
| **Action Terminology** | `"Add to a Playlist"` on Episode rows, detail, menus | Same | Same | **Mismatch (`COPY-01` minor):** Settings → Swipe right/left uses `"Add to Playlist"` ([reveal/phone/13-swipe-right.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/reveal/phone/13-swipe-right.png), `episode_swipe_add_to_playlist` in `strings.xml`). |
| **Settings Radio `EditorSheet`** | Filled primary `Done` button at bottom | Same | Same | **Mismatch (behavioral):** `Speed`, `Skip intro`, `Skip outro`, `Check feeds`, `Keep deleted Playlists`, and `Appearance` apply immediately and **stay open** until `Done` is tapped ([PlaybackActions.kt:192-198](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PlaybackActions.kt#L192-L198), [SettingsScreen.kt:172-188](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/SettingsScreen.kt#L172-L188)); `Trim silence`, `Enhance speech`, `Swipe right`, and `Swipe left` **dismiss immediately** on tap ([AudioSettingsEditor.kt:32-35](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AudioSettingsEditor.kt#L32-L35), `SettingsScreen.kt:187-195`) despite showing the identical `Done` button. |
| **Expanded Player Top Inset** | `statusBarsPadding()` (`23.6 dp` shift in Pixel 7 light frames) | No cutout; consistent | No cutout overlap observed | **Mismatch (`WIN-03` major on Phone):** All Scaffolds use `safeDrawing`; `NowPlaying` uses `statusBarsPadding()`. |
| **Reading Measure** | Full width (`411 dp` minus margins) | Centered `widthIn(max = 592.dp)` | Centered `592 dp` inner / full width cover | Clean `TYPE-06` compliance everywhere. |

### Classification: Defects vs. Design Preferences vs. Evidence Gaps
- **Observed Defects:** (1) Phone expanded Now Playing missing `displayCutout` inset (`WIN-03` major on Phone), (2) Settings radio-sheet inconsistent immediate-dismiss vs stay-open with filled `Done` button, (3) `"Add to Playlist"` vs `"Add to a Playlist"` (`COPY-01` minor).
- **Source-Only Implementation Risks (NOT observed failures):** (1) [AppModel.kt:762-764](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L762-L764) unconditional `delay(2_000)` inside the sync worker delays user-triggered `retrySync()` (`Try again`) by 2 seconds before showing loading or hitting the network (`RESP-01` risk); (2) [AppModel.kt:737-765](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L737-L765) polls every 60 s in `viewModelScope` without pausing in background (`onStop`) or exponential backoff on errors; (3) [MainActivity.kt:245-252](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L245-L252) omits `error`/`subscribed` from high-contrast interpolation; (4) bare `/` keyboard shortcut requires Shift on some European layouts (`KEY-06` risk).
- **Owner-Fixed Design Choices (scored on UX effect, not penalized as violations):** Artwork-led players without visible podcast/Episode titles create a real sighted-clarity cost—especially on initials-only fallback covers (`DF`/`MH`) or multi-episode feeds—requiring a tap on `Episode` to identify the playing item, even though TalkBack labels remain exemplary.
- **Evidence Gaps (`N/O`):** Timed latency & hitch runs (`RESP-01`, `RESP-02`, `FOOT-02`), live TalkBack/Switch Access/Voice Access audio & focus sweeps, live media notification shade/lockscreen controls, modal AlertDialogs (`DLG-02..05`), drag-and-drop execution (`DRAG-01/03/05/06`), hover tooltips & cursor shapes (`PTR-03/04`), clipboard Cut/Copy/Paste & URL copy (`EDIT-02/05`), international keyboards (`KEY-06`), PageUp/Down/Home/End (`KEY-07`), reduced-motion captures (`APPEAR-05`), connected external displays (`B6`), and physical foldable hinge feel/timing (`B8`).

---

## 2. Core Checklist & Android Platform-Fit Signals

### Core Checklist (All 81 IDs in `guidelines/core-checklist.md`)

Coverage formula: `(pass + fail) ÷ (pass + fail + N/O)` (excluding `N/A`).
- **Phone:** **49 pass, 2 fail (`WIN-03` major, `COPY-01` minor), 23 N/O, 7 N/A → Coverage 51 / 74 = 68.9%**
- **Tablet:** **50 pass, 1 fail (`COPY-01` minor), 23 N/O, 7 N/A → Coverage 51 / 74 = 68.9%**
- **Foldable:** **50 pass, 1 fail (`COPY-01` minor), 23 N/O, 7 N/A → Coverage 51 / 74 = 68.9%**

| ID | Phone | Tablet | Fold | Sev | Evidence / Notes |
|---|---|---|---|---|---|
| `FLOW-01` | pass | pass | pass | major | Core headers, tabs, toolbar slots (`feedback/04c`), and player controls hold ≤ 2 dp across flows (`UiStabilityTest` 0 dp on playback tick). |
| `FLOW-02` | pass | pass | pass | major | Focus stays with user; late HTTP 503 snackbar (`fallback/2b-error`) never steals focus; `phone/dark/21` keeps IME closed on arrival. |
| `FLOW-03` | pass | pass | pass | blocker | Draft buffers (`AppModel.kt`) isolated from sync/refresh; HTTP 503 recovery leaves user context intact. |
| `FLOW-04` | pass | pass | pass | major | Snackbars & Undo sit cleanly above mini player and IME (`feedback/04-undo`, `trim/05-undo`, `SheetFeedbackTest`, 200% text). |
| `FLOW-05` | pass | pass | pass | minor | Paired panes align top edges in Tablet/Fold split views (`sim/tablet/light/11-queue`, `fold/behaviour/03-0-book`) and Phone landscape player (`phone/behaviour/03-rotated`). |
| `FLOW-06` | pass | pass | pass | minor | No empty section headers; empty states explain next step; Getting started hides only on explicit `Hide`. |
| `FLOW-07` | pass | pass | pass | minor | Primary actions occupy one consistent slot per screen kind at each width class. |
| `KEY-01` | pass | pass | pass | blocker | Core workflows (`Ctrl+P`, `Ctrl+F`, `Ctrl+Z`, `Ctrl+Shift+Z`, `Tab`/`Shift+Tab`, `Enter`, `Esc`) operated via keyboard with no trap. |
| `KEY-04` | pass | pass | pass | major | 2 dp focus outlines traverse `Entries → History → Timeline → History → Find Episodes` in light/dark/200% (`feedback/11..13`); `Ctrl+F` focuses Search directly (`fallback/5-ctrl-f`). |
| `KEY-06` | N/O | N/O | N/O | major | International layouts untested (code risk: bare `/` needs Shift on several European layouts). |
| `KEY-07` | N/O | N/O | N/O | major | Page Up/Page Down/Home/End scrolling not exercised in flows. |
| `KEY-08` | pass | pass | pass | minor | `Keyboard shortcuts` sheet in Settings (`phone/feedback/17-shortcuts.png`); bare keys don't intercept typing (`fallback/5a-key-r`, `fold/probes/16`). |
| `DLG-01` | pass | pass | pass | major | Routine undoable actions (Trash Playlist, audio toggles) use Undo snackbars rather than modal alerts. |
| `DLG-02` | N/O | N/O | N/O | minor | No modal AlertDialog triggered in captured flows. |
| `DLG-03` | N/O | N/O | N/O | major | No modal AlertDialog triggered in captured flows. |
| `DLG-04` | N/O | N/O | N/O | major | No destructive AlertDialog triggered in flows (Esc closes sheets/search cleanly). |
| `DLG-05` | N/O | N/O | N/O | major | No destructive AlertDialog triggered in captured flows. |
| `DLG-07` | pass | pass | pass | major | Sheets never combine Cancel, Done, and Back together (inconsistent radio-sheet dismissal scored under Consistency & Clarity). |
| `DLG-09` | pass | pass | pass | major | Contextual menus (`sim/phone/dark/12-actions`, `{tablet,fold}/behaviour/11-right`) open cleanly from source/pointer in one layer. |
| `CTRL-02` | N/A | N/A | N/A | minor | No hierarchical parent/child checkboxes with mixed states. |
| `CTRL-03` | pass | pass | pass | major | `OutlinedTextField` retains persistent floating labels (`Playlist name`, `Search the Library`, `Podcast name or feed address`) after input. |
| `CTRL-04` | pass | pass | pass | major | Bounded widths, locale-formatted numbers/dates, immediate inline duplicate error (`feedback/01-duplicate.png`). |
| `CTRL-05` | pass | pass | pass | minor | Material 3 filled/tonal/outlined/text hierarchy and ripples; prominence via style, not bloated sizing. |
| `CTRL-06` | pass | pass | pass | major | Overflow/context menus group related secondary commands; primary row/header actions remain visible. |
| `CTRL-07` | pass | pass | pass | major | Distinct scope labels (`Search the Library` vs `Search Episodes`) with `Clear search`; no search history list. |
| `CTRL-08` | N/O | N/O | N/O | major | Determinate/indeterminate OPML progress + Stop/Resume exist in `SettingsScreen.kt:107-121`, not exercised live. |
| `LIST-01` | N/A | N/A | N/A | major | Android clause: content feeds/lists, no multi-column tabular data. |
| `LIST-02` | pass | pass | pass | minor | Single-column lists carry contextual headings and item counts (`5 Episodes`, `4 Entries`, `Subscriptions`). |
| `LIST-03` | pass | pass | pass | major | Android clause: View editor provides explicit sort selection (`Shortest first`, `Newest first`). |
| `LIST-04` | N/A | N/A | N/A | minor | No dense multi-column tables. |
| `LIST-05` | N/O | N/O | N/O | major | `Show podcast details` disclosure exists; cross-session persistence not tested. |
| `LIST-06` | pass | pass | pass | major | Active destinations, selected split-pane rows, active tabs, and chosen radio options clearly marked. |
| `LIST-07` | N/O | N/O | N/O | major | Touch selection and Tab focus verified; arrow-key list navigation not captured in flows (`listSelectionKeys` present in code). |
| `DATA-01` | pass | pass | pass | blocker | F9 real OS process death (`lifecycle.log`) restored `"Outdoors"` on all 3 targets; F6 preserved `"Weekend"` across rotation/folding/background. |
| `DATA-04` | pass | pass | pass | major | Multi-step LIFO Undo/Redo via `Ctrl+Z`, `Ctrl+Shift+Z`, snackbar, and toolbar verified in `feedback`, `supplement`, `trim`, `reveal`. |
| `DATA-05` | pass | pass | pass | minor | `trim/` and `reveal/` prove `Ctrl+Z` / `Ctrl+Shift+Z` automatically scroll offscreen `Trim silence` back into view on all 3 targets. |
| `DATA-06` | pass | pass | pass | major | Active Playlist, selection, and browsing context survive F9 process death (`rememberSaveable` state). |
| `DRAG-01` | N/O | N/O | N/O | major | OPML drop target + file picker equivalent exist in `SettingsScreen.kt:158-161`; no live drag run captured. |
| `DRAG-03` | N/O | N/O | N/O | blocker | No drag-and-drop flow captured. |
| `DRAG-05` | N/O | N/O | N/O | minor | 2 dp primary hover border exists in `SettingsScreen.kt:161`; not observed live. |
| `DRAG-06` | N/O | N/O | N/O | major | No drag autoscroll or slow-drop flow captured. |
| `PTR-03` | N/O | N/O | N/O | major | Pointer hover fill & right-click verified on tablet/fold, but pointer cursor shapes not captured. |
| `PTR-04` | N/O | N/O | N/O | minor | Keyboard-focus tooltip (`phone/feedback/04-undo.png`) and long-press tooltip (`UiStabilityTest`) pass, but hover tooltips did not appear in 550 ms hover captures and truncated-input tooltips were untested. |
| `APPEAR-03` | pass | pass | pass | major | Light, dark, and system high-contrast (`contrast = 1.0`, verified by pixel diff & 0 px revert) all work cleanly. |
| `APPEAR-04` | pass | pass | pass | major | All measured text, control, border, snackbar, error, unavailable-setting, and fallback-tile pairs pass 4.5:1 / 3:1 across appearances. |
| `APPEAR-05` | N/O | N/O | N/O | major | Reduced-motion preference transitions not tested in captures. |
| `APPEAR-09` | pass | pass | pass | minor | Consistent 24 dp Material vector icons with crisp optical alignment. |
| `APPEAR-10` | pass | pass | pass | minor | Controls stay distinct from content via tonal fills, outlines, and elevated player chrome. |
| `APPEAR-11` | pass | pass | pass | minor | Sampled frames across transitions, ticks, and error/recovery stay coherent with zero flashes or contradictory labels. |
| `TYPE-02` | pass | pass | pass | minor | Roboto system font with Regular/Medium/SemiBold weights; zero thin weights. |
| `TYPE-03` | pass | pass | pass | minor | Legible body/caption scale; adapts cleanly to 200% font enlargement on all 3 targets (including fold cover). |
| `TYPE-05` | pass | pass | pass | major | Comfortable leading on multiline passages; 200% text scaling preserves hierarchy and essential controls without clipping. |
| `TYPE-06` | pass | pass | pass | minor | Reading text stays within 45–90 chars/line (`widthIn(max = 592.dp)` `paneContent()`), ≥ 135% leading, spaced paragraphs. |
| `TYPE-07` | pass | pass | pass | minor | No long all-caps prose, no bold+italic combinations, no non-link underlines. |
| `TYPE-08` | pass | pass | pass | minor | Full `strings.xml` scan: zero straight quotes/apostrophes/double hyphens/three-dot ellipses; real `“ ” ’ … − ×`. |
| `COPY-01` | **fail** | **fail** | **fail** | **minor** | `episode_swipe_add_to_playlist` says `"Add to Playlist"` (`reveal/phone/13-swipe-right.png`) vs `"Add to a Playlist"` everywhere else. |
| `COPY-02` | pass | pass | pass | major | Inline field error near cause (`feedback/01-duplicate.png`); blame-free offline sync message + `Try again` (`fallback/2b-error.png`). |
| `COPY-03` | pass | pass | pass | minor | Empty states give clear next steps (`Add podcasts`, `No listening yet`, Getting started). |
| `COPY-04` | pass | pass | pass | minor | Consistent sentence case by element type (with PodList domain nouns capitalized consistently). |
| `COPY-05` | N/A | N/A | N/A | minor | No model-generated / AI content. |
| `AX-01` | pass | pass | pass | blocker | 0 unnamed interactive controls across 180 APKsim JSONs + 755 emulator XMLs; full TalkBack identity on artwork-led players (`UiStabilityTest` checks real `AccessibilityNodeInfo`). |
| `AX-02` | pass | pass | pass | major | Status, selection, and errors use text, icons, checkmarks, underlines, and progress bars alongside color. |
| `AX-04` | N/O | N/O | N/O | major | Non-gesture button/menu equivalents exist for every swipe/gesture, but live Switch Access / Voice Access was not run. |
| `AX-05` | pass | pass | pass | major | No unprompted autoplaying media; user-started playback exposes full visual scrubber, timestamps, and Play/Pause. |
| `START-01` | pass | pass | pass | major | Launches directly into usable Views/Library with no blocking splash screen. |
| `START-02` | pass | pass | pass | major | Getting started card skips via `Hide` (`phone/probes/20b-hide.png`), stays hidden, and remains reachable from Settings → Help. |
| `START-03` | pass | pass | pass | minor | Contextual onboarding card, Settings hints, 2-second Trim silence example, and Keyboard shortcuts sheet; all easy to dismiss. |
| `START-04` | pass | pass | pass | major | Zero launch-time permission prompts; only minimal manifest permissions declared. |
| `START-05` | N/O | N/O | N/O | major | `POST_NOTIFICATIONS` declared in `AndroidManifest.xml`, but no runtime permission prompt was triggered in flows. |
| `START-06` | pass | pass | pass | major | Full local/offline use without an account (`phone/probes/20-local-start.png`, `settings/`, `trim/`, `reveal/`); optional server sync in Settings. |
| `START-07` | N/A | N/A | N/A | major | No account creation offered. |
| `EDIT-02` | N/O | N/O | N/O | major | `Ctrl+A` Select All (`phone/probes/03-f7-03-ctrl-a.png`) and Delete verified; Cut/Copy/Paste clipboard behavior not exercised. |
| `EDIT-05` | N/O | N/O | N/O | major | Copying podcast/episode URLs or formatted selections not exercised. |
| `WIN-03` | **fail** | pass | pass | **major** | **Phone fail:** `PlayerPresentation.kt:159` uses `statusBarsPadding()` without `displayCutout`, placing expanded player drag handle at `y = 116..126 px` inside Pixel 7's `136 px` cutout band (`24.0 dp` shift in `comparison.tsv` on `phone/player/02-f4-02-expanded.png`). **Tablet & Fold pass:** all tested orientations, freeform window, postures, and cover screens adapt with zero clipping/overlap. |
| `TOOL-06` | N/A | N/A | N/A | major | No user-hideable toolbar or panel. |
| `SIDE-03` | N/A | N/A | N/A | major | Persistent navigation bar/rail; no collapsible sidebar toggle. |
| `SIDE-04` | pass | pass | pass | major | Active nav destination and selected Tablet/Foldable split-pane item stay persistently highlighted. |
| `SET-01` | pass | pass | pass | major | App-wide options in Settings, podcast overrides on Podcast page, Playlist options in Playlist settings, Speed/Sleep in Now Playing. |
| `RESP-01` | N/O | N/O | N/O | major | No 5-run timed latency pass (source risk: `AppModel.kt:762-764` delays manual `retrySync()` by 2,000 ms). |
| `RESP-02` | N/O | N/O | N/O | major | No frame-level keystroke/drag/hitch timing pass. |
| `FOOT-02` | N/O | N/O | N/O | major | No long-list scroll frame-time/hitch profiling (Compose keys/contentType/progress-state split are clean in code). |

### Android Platform-Fit Signal Breakdown

Formula: `Platform fit = (Looks + 2 × Behaves) ÷ 3`, then mechanical checklist caps apply (`WIN-03` major caps Phone at `6.9`).

#### Android Phone (`L1–L3`, `B1–B3`)
| Signal | Rating | Channel | Evidence |
|---|---|---|---|
| **L1** Material 3 grammar & color roles | Strong | `(S)(C)` | Crisp M3 tonal hierarchy, `#2b50c8` / `#b8c4ff` brand roles, high-contrast adaptation, adaptive bottom bar (portrait) / rail (landscape). |
| **L2** Edge-to-edge & display cutouts | Partial | `(S)(R)(C)` | Scaffolds use `safeDrawing`, but `PlayerPresentation.kt:159` omits `displayCutout` (`23.6 dp` shift into Pixel 7 cutout band in `phone/player/02-f4-02-expanded.png`). |
| **L3** 48 dp targets, typography & TalkBack labels | Strong | `(S)(R)(C)` | 0 non-clipped targets < 48 dp, 0 unnamed controls, clean 200% scaling (`phone/large/33-settings.png`), platform `AccessibilityNodeInfo` verified. |
| **B1** Back, gesture nav & keyboard | Strong | `(R)(C)` | Two-step Back (IME → view in `fallback/phone/15-1-back`), predictive back `translationY`, full `Ctrl` shortcuts and 2 dp focus rings. |
| **B2** Media, audio effects & file/intent flows | Strong | `(R)(C)` | Media3 session, audio effects with Protocol 11 capability gating, OPML import/export (live media notification shade N/O). |
| **B3** Process death, rotation & background | Strong | `(R)(C)` | F9 real process death (`12235 → none → 12457`) restores `"Outdoors"`; landscape adapts to rail + split player (`phone/behaviour/03-rotated.png`). Minor code risks: 60 s background polling & 2 s `retrySync` delay. |

- **Phone Platform fit:** `Looks = 7.9`, `Behaves = 8.4` → uncapped `(7.9 + 2 × 8.4) ÷ 3 = 8.2` → **Capped at 6.9** (`WIN-03` major).

#### Android Tablet (`L1–L4`, `B1–B6`)
| Signal | Rating | Channel | Evidence |
|---|---|---|---|
| **L1** Material 3 large-screen grammar | Strong | `(S)(C)` | 80 dp rail, clean tonal panes, consistent light/dark/high-contrast/200% scaling (`tablet/large/10-f1-01-playlists.png`). |
| **L2** Edge-to-edge & system bars | Strong | `(S)(R)(C)` | Clean edge-to-edge across landscape, portrait (`07-rotated`), and compact freeform (`11-window-request`). |
| **L3** 48 dp targets, typography & TalkBack labels | Strong | `(S)(R)(C)` | 0 sub-48 dp targets, 0 unnamed controls, 592 dp reading cap (`paneContent()`). |
| **L4** Canonical large-screen layouts | Strong | `(S)(R)(C)` | Genuine 2-pane list-detail (`sim/tablet/light/11-queue.png`, `31-podcast.png`), side-by-side Now Playing (`15-expanded.png`), no stretched phone layout. |
| **B1** Back & keyboard | Strong | `(R)(C)` | Full keyboard shortcuts, Tab/Shift+Tab focus rings, Esc, shortcuts sheet. |
| **B2** Media, audio effects & OPML | Strong | `(R)(C)` | Audio effects + server gating, OPML picker & drop target (live media shade N/O). |
| **B3** Process death & rotation | Strong | `(R)(C)` | F9 real process death (`12285 → none → 12507`) restores `"Outdoors"`; portrait/landscape transitions clean. |
| **B4** Multi-window / freeform resize | Strong | `(S)(R)(C)` | `tablet/probes/11-window-request.png` reflows smoothly into compact bottom-bar layout with zero clipping. |
| **B5** Pointer hover, secondary click & drag | Partial | `(S)(R)(C)` | Crisp hover fill (`11-hover.png`) and pointer-anchored context menu (`11-right.png`); hover tooltips & drag-drop N/O. |
| **B6** Connected external displays | N/O | — | Not captured. |

- **Tablet Platform fit:** `Looks = 8.5`, `Behaves = 8.3` → `(8.5 + 2 × 8.3) ÷ 3 =` **8.4** (uncapped).

#### Android Foldable (`L1–L5`, `B1–B8`)
| Signal | Rating | Channel | Evidence |
|---|---|---|---|
| **L1–L4** M3, edge-to-edge, targets & 2-pane | Strong | `(S)(R)(C)` | Clean 2-pane inner list-detail (`sim/fold/dark/31-podcast.png`), 0 sub-48 dp targets, 0 unnamed controls, 0 cutout overlap observed. |
| **L5** Hinge avoidance, book, tabletop & cover | Strong | `(S)(R)(C)` | Book (`03-0-book.png`) splits artwork/controls cleanly across vertical fold; tabletop (`03-1-tabletop.png`, `05a/05b`) separates top display from bottom controls/scroll below hinge; cover (`03-2-closed`, `11a-cover-dark`, `11b-cover-large`, `16-cover-results`) stays uncluttered even at 200% text. |
| **B1–B3, B5** Keyboard, media, death & pointer | Strong / Partial (B5) | `(S)(R)(C)` | F9 real process death (`14542 → none → 14757`), hover + right-click (`11-hover`, `11-right`), keyboard & Undo/Redo reveal all pass; hover tooltips/drag-drop/media shade N/O. |
| **B4, B6** Multi-window & external displays | N/O | — | Separate freeform window / external display not captured on fold. |
| **B7** Fold/unfold/cover continuity | Strong | `(S)(R)(C)` | Playback, draft `"Weekend"`, cover search `"quiet"`, and collapse/reopen (`fallback/fold/14..16`) persist cleanly across all postures. |
| **B8** Physical hinge smoothness/timing | N/O | — | Emulator `DeviceState` simulation only; physical hinge feel unobserved. |

- **Foldable Platform fit:** `Looks = 8.6`, `Behaves = 8.4` → `(8.6 + 2 × 8.4) ÷ 3 =` **8.5** (uncapped).

### Reference Comparison Against Android Benchmarks
- **vs. Google Calendar (Overall 7.6, Platform fit 8.4):** PodList Tablet (8.4) and Foldable (8.5) match/edge Google Calendar on Platform fit through real 2-pane layouts, freeform resize, hover+right-click, and tabletop/book/cover postures, while outperforming Calendar on high-contrast craft, multi-step Undo/Redo, and calm hierarchy.
- **vs. Niagara Launcher (Overall 8.3, Platform fit 7.7):** PodList Tablet (8.3) and Foldable (8.4) match Niagara's calm, focused execution with stronger standard Android large-screen/foldable platform fit; Phone (7.9) trails Niagara until `PlayerPresentation.kt:159` clears the display cutout.
- **vs. BuzzKill (Overall 7.8, Platform fit 8.2) & Solid Explorer (Overall 7.2, Platform fit 7.4):** PodList surpasses both on typographic discipline (`TYPE-08`), contrast rigor, keyboard focus visibility, and process-death safety across all three form factors.

---

## 3. Independent Ten-Category Grades

### A. Android Phone

| Category | Score | Anchor / Cap | Evidence & Principle |
|---|---:|---|---|
| **1. Typography** | **8.4** | Strong | Roboto scale, tabular/locale numbers, zero `TYPE-08` punctuation bugs, clean 200% scaling (`phone/large/33-settings.png`, `21-f2-02-podcast.png`). Below Exemplary because landscape player metadata (`Episode · Nov 5 · 37:20` in `phone/behaviour/03-rotated.png`) wraps tightly onto 2 lines (`hierarchy`, `craft`). |
| **2. Hierarchy** | **8.1** | Strong | Calm content-first lists, clear tonal separation between current Entry, mini player, and bottom bar (`sim/phone/light/11-queue.png`, `31-podcast.png`). Held back by artwork-led player omitting visible titles and the 23.6 dp upward header shift in `phone/player/02-f4-02-expanded.png` (`hierarchy`, `content-first`). |
| **3. Spacing & density** | **8.3** | Strong | 0 sub-48 dp targets, generous list breathing room, clean 200% reflow (`phone/probes/20a-guide-large.png`, `20c-hide-large.png`). Slight tightness on landscape player right-column button wrapping and light player top inset (`adaptability`, `craft`). |
| **4. Color & contrast** | **8.7** | Strong | Every measured pair passes WCAG AA/Android 4.5:1 & 3:1 across light, dark, high-contrast (`6.46→12.40:1`, `8.86→16.27:1`, 0 px revert), snackbars, errors, and all 8 fallback artwork tiles (`7.15–7.86:1`). Just below 9.0 because `error` (`6.13:1`) and `subscribed` (`6.57:1`) aren't boosted in high-contrast (`accessibility`). |
| **5. Iconography** | **8.1** | Strong | Consistent 24 dp Material vectors, clear skip-15/30 badges, tasteful geometric fallback art (`DF`, `MH`). Standard M3 icon craft rather than bespoke refinement like Things (`craft`). |
| **6. Consistency & polish** | **7.9** | Strong *(stability: 8.6 light / 8.8 dark / 8.6 large)* | All 7 Flow checks pass, fixed-width toolbar Undo/Redo slot never shifts neighbors (`feedback/04c`). Held below 8.5 by: (1) radio-sheet auto-dismiss vs stay-open mismatch despite identical filled `Done` button (`trim/phone/02-trim.png`, `reveal/phone/13-swipe-right.png`), (2) `COPY-01` (`Add to Playlist`), and (3) inconsistent expanded-player top inset across Pixel 7 runs (`stability`, `conventions`). |
| **7. Clarity** | **7.8** | Strong | Plain copy, helpful Trim silence 2-second example, honest Protocol 11 gating, blame-free 503 fallback. Held down by owner-fixed artwork-led player hiding Episode/Podcast names from sighted users (keenly felt on initials tiles `fallback/phone/1-mini.png`, `2-expanded.png`), misleading `Done` button on auto-closing sheets, and `COPY-01` (`plain-language`, `feedback`). |
| **8. Platform fit** | **6.9** | **Capped** *(from 8.2 by `WIN-03` major)* | Uncapped `(7.9 + 2 × 8.4) ÷ 3 = 8.2` (strong M3, F9 process death, predictive back, keyboard, landscape rail), strictly capped at `6.9` by `WIN-03` major on Pixel 7 expanded player (`PlayerPresentation.kt:159` omits `displayCutout`). |
| **9. Interaction & feedback** | **8.4** | Strong | Multi-step LIFO Undo/Redo with offscreen scroll-reveal (`trim/`, `reveal/`), F9 process death, 2 dp keyboard focus rings across light/dark/200%, 0 unnamed controls, clean 503 recovery. Held below Exemplary by N/O latency/hitch/live TalkBack and `AppModel.kt:762-764` 2 s `retrySync` delay risk (`forgiveness`, `accessibility`). |
| **10. Overall** | **7.9** | Strong *(≤ 6.9 + 2.0)* | A notably thoughtful, accessible, data-safe Android phone client whose real engineering craft is held out of the mid-8s by one concrete display-cutout inset bug in expanded Now Playing plus the Settings radio-sheet and sighted player-orientation friction. |

### B. Android Tablet

| Category | Score | Anchor / Cap | Evidence & Principle |
|---|---:|---|---|
| **1. Typography** | **8.5** | Strong | Clean Roboto hierarchy paired with `widthIn(max = 592.dp)` reading measure (`TYPE-06`), zero `TYPE-08` issues, crisp 200% scaling (`tablet/large/10-f1-01-playlists.png`, `33-settings.png`) (`hierarchy`, `accessibility`). |
| **2. Hierarchy** | **8.5** | Strong | True 2-pane list-detail (`sim/tablet/light/11-queue.png`, `31-podcast.png`), persistent selected-row highlighting, side-by-side Now Playing (`15-expanded.png`), and clean portrait reflow (`tablet/behaviour/07-rotated.png`). Owner-fixed artwork-only player still trims sighted identification (`hierarchy`, `content-first`). |
| **3. Spacing & density** | **8.4** | Strong | Balanced two-pane density without stretched lines, 0 sub-48 dp targets, smooth compact freeform resize (`tablet/probes/11-window-request.png`), clean 200% layout (`adaptability`, `craft`). |
| **4. Color & contrast** | **8.7** | Strong | Identical all-pass WCAG AA/Android contrast across light, dark, system high-contrast (`3,914 px` diff, `0 px` revert), fallback tiles, and Protocol 11 unavailable Settings (`sim/tablet/dark/50-settings.png`); same minor `error`/`subscribed` high-contrast note (`accessibility`). |
| **5. Iconography** | **8.1** | Strong | Consistent Material 3 vector rail, action, and player icons with clean optical alignment (`craft`). |
| **6. Consistency & polish** | **8.2** | Strong *(stability: 8.8 light / 8.8 dark / 8.6 large)* | Zero inset mismatch on tablet; all 7 Flow checks pass, toolbar Redo handoff verified (`supplement/tablet/19-redone.png`). Same Settings radio-sheet `Done` closure inconsistency and `COPY-01` label mismatch keep it below Exemplary (`stability`, `conventions`). |
| **7. Clarity** | **7.9** | Strong | Clear pane scoping and inline Settings guidance; same sighted player-title omission cost (slightly cushioned on tablet when Library/Queue list sits beside mini player, still felt in expanded `sim/tablet/light/15-expanded.png`), radio-sheet `Done` ambiguity, and `COPY-01` (`plain-language`, `feedback`). |
| **8. Platform fit** | **8.4** | Strong *(uncapped)* | `(8.5 + 2 × 8.3) ÷ 3 = 8.4`: canonical 2-pane list-detail, 80 dp rail, compact freeform resize (`11-window-request.png`), pointer hover & secondary click (`11-hover.png`, `11-right.png`), F9 process death. Held below 9.0 by unobserved hover tooltips/drag-drop/external display and `AppModel` background/retry risks. |
| **9. Interaction & feedback** | **8.5** | Strong | Pointer hover + right-click context menu add real tablet ergonomics on top of multi-step Undo/Redo + offscreen reveal (`reveal/`, `trim/`), full keyboard focus, and F9 process-death recovery; same N/O latency/hitch/tooltip gaps and `retrySync` delay risk (`direct-manipulation`, `forgiveness`). |
| **10. Overall** | **8.3** | Strong *(≤ 7.9 + 2.0)* | A genuinely tablet-native Android app—never a stretched phone layout—that pairs canonical 2-pane ergonomics, multi-window resizing, pointer support, and rock-solid contrast/Undo engineering; only small polish and clarity refinements separate it from Exemplary. |

### C. Android Foldable

| Category | Score | Anchor / Cap | Evidence & Principle |
|---|---:|---|---|
| **1. Typography** | **8.5** | Strong | Scales seamlessly from 841 dp inner panes (`592 dp` measure cap) down to the 412 dp cover display at 200% text (`fold/probes/11b-cover-large.png`) with zero clipping and clean `TYPE-08` punctuation (`hierarchy`, `accessibility`). |
| **2. Hierarchy** | **8.6** | Strong | Inner 2-pane list-detail (`sim/fold/dark/31-podcast.png`), book posture split (`fold/behaviour/03-0-book.png`), tabletop top-art / bottom-controls split (`03-1-tabletop.png`, `05a/05b`), and crisp cover hierarchy (`11a-cover-dark.png`, `16-cover-results.png`) make every posture immediately legible (`hierarchy`, `adaptability`). |
| **3. Spacing & density** | **8.5** | Strong | Hinge-aware margins prevent cramping in book and tabletop postures; cover screen remains balanced even at 200% enlargement (`11b-cover-large.png`); 0 sub-48 dp targets (`adaptability`, `craft`). |
| **4. Color & contrast** | **8.7** | Strong | All-pass contrast across inner and cover displays in light, dark, and system high-contrast (`5,032 px` diff, `0 px` revert), plus fallback artwork tiles (`accessibility`). |
| **5. Iconography** | **8.1** | Strong | Consistent 24 dp Material iconography across rail, cover bottom bar, and transport controls (`craft`). |
| **6. Consistency & polish** | **8.3** | Strong *(stability: 8.8 light / 8.8 dark / 8.6 large)* | Seamless visual & state continuity across flat, book, tabletop (pre/post scroll), and cover screens (`fallback/fold/16-entries.png`, `fold/probes/16-cover-results.png`). Same radio-sheet `Done` dismissal mismatch and `COPY-01` label keep it out of Exemplary (`stability`, `conventions`). |
| **7. Clarity** | **7.9** | Strong | Clear posture-specific controls and cover search feedback (`16-cover-results.png`); shares the sighted artwork-led player identification trade-off, auto-closing `Done` sheet ambiguity, and `COPY-01` (`plain-language`, `feedback`). |
| **8. Platform fit** | **8.5** | Strong *(uncapped)* | `(8.6 + 2 × 8.4) ÷ 3 = 8.5`: genuine hinge-aware book & tabletop layouts (`03-0-book`, `03-1-tabletop`, `05a/05b`), polished cover screen across light/dark/200%, hover + right-click (`11-hover`, `11-right`), and F9 process death. Held below 9.0 by N/O physical hinge timing (`B8`), hover tooltips/drag-drop, and `AppModel` risks. |
| **9. Interaction & feedback** | **8.5** | Strong | Folding/unfolding keeps playback, drafts, search, and scroll intact; tabletop scrolling stays strictly below the hinge (`05a→05b`); full Undo/Redo reveal and hover+right-click pass; same N/O latency/hitch/hinge-timing gaps and `retrySync` delay risk (`direct-manipulation`, `forgiveness`). |
| **10. Overall** | **8.4** | Strong *(≤ 7.9 + 2.0)* | The strongest of the three targets: PodList treats foldables as a first-class hardware form factor across flat, book, tabletop, and cover screens while maintaining exemplary contrast, accessibility semantics, and state continuity. |

---

## 4. Ranked Findings & Highest-Impact Design Opportunities

### Ranked Findings

1. **[Major Defect — Phone `WIN-03`, caps Phone Platform fit at 6.9] Expanded Now Playing omits `displayCutout` top inset**
   - **Target & Evidence:** Android Phone — [phone/player/02-f4-02-expanded.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/phone/player/02-f4-02-expanded.png), [phone/light/13-f1-04-expanded.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/phone/light/13-f1-04-expanded.png) vs [phone/behaviour/02-expanded.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/phone/behaviour/02-expanded.png), [comparison.tsv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/comparison.tsv).
   - **Measured problem:** When Pixel 7's `statusBars` inset (`74 px`) was smaller than its `displayCutout` (`136 px`), the expanded player drag handle sat at `y = 116..126 px` (inside the `0..136 px` cutout zone) and `Collapse Now Playing` shifted upward by `62 px` (`23.6 dp`; `24.0 dp` in `comparison.tsv`), whereas `TopAppBar` stayed anchored at `y = 157..283 px`.
   - **Cause:** [PlayerPresentation.kt:159](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L159) uses `Modifier.statusBarsPadding()` instead of `safeDrawing` (same pattern in [PodListScreens.kt:341](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L341)).
   - **Smallest useful fix:** Replace `Modifier.statusBarsPadding()` at `PlayerPresentation.kt:159` and `PodListScreens.kt:341` with `Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))`. (Also prevents cutout encroachment on cutout-bearing foldable cover displays.)

2. **[Moderate Polish/Clarity Defect — All 3 Targets] Inconsistent Settings radio-sheet dismissal with a filled `Done` button**
   - **Target & Evidence:** Phone, Tablet, Foldable — [trim/phone/02-trim.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/trim/phone/02-trim.png), [reveal/phone/13-swipe-right.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/reveal/phone/13-swipe-right.png), [AudioSettingsEditor.kt:32-51](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AudioSettingsEditor.kt#L32-L51), [SettingsScreen.kt:172-195](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/SettingsScreen.kt#L172-L195), [PlaybackActions.kt:192-198](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/PlaybackActions.kt#L192-L198).
   - **Problem:** `Trim silence`, `Enhance speech`, `Swipe right`, and `Swipe left` render `EditorSheet` with a prominent filled primary `Done` button, yet selecting any radio option immediately dismisses the sheet (`sheet = null` / `swipeDirection = null`). Meanwhile, `Speed`, `Skip intro`, `Skip outro`, `Appearance`, `Check feeds`, and `Keep deleted Playlists` render the exact same `EditorSheet` and stay open until `Done` is tapped.
   - **Principle:** `conventions`, `feedback` (`Consistency & polish`, `Clarity`).
   - **Smallest useful fix:** Pick one consistent behavior across all single-choice Settings sheets: either auto-dismiss on selection and demote/replace the filled `Done` button with a subtle `Close` (or omit it), or keep all radio sheets open on live-apply so the filled `Done` button genuinely closes every sheet uniformly.

3. **[Minor Defect — All 3 Targets `COPY-01`] Action label mismatch: `"Add to Playlist"` vs `"Add to a Playlist"`**
   - **Target & Evidence:** Phone, Tablet, Foldable — [reveal/phone/13-swipe-right.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/reveal/phone/13-swipe-right.png), `strings.xml` (`episode_swipe_add_to_playlist` vs `add_to_playlist`).
   - **Problem:** Settings → Swipe right/left labels the action `"Add to Playlist"`, while Episode rows, detail sheets, and context menus everywhere else say `"Add to a Playlist"`.
   - **Smallest useful fix:** Update `episode_swipe_add_to_playlist` in `strings.xml` to `"Add to a Playlist"`.

4. **[Source-Verified Implementation Risk — All 3 Targets, `RESP-01` N/O] Manual `retrySync()` waits 2 seconds behind worker debounce**
   - **Target & Evidence:** All 3 targets (code only; not timed in flows) — [AppModel.kt:590-596](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L590-L596), [AppModel.kt:762-764](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L762-L764).
   - **Risk:** `triggers.receive()` is followed by an unconditional `delay(2_000)` before calling `syncNow()`, so tapping `Try again` after a sync error (`fallback/*/2b-error.png`) or `Sync now` in Settings appears unresponsive for 2 seconds—violating the 200 ms first-response and 1 s busy-indicator thresholds if timed.
   - **Smallest useful fix:** Distinguish debounced automatic triggers from immediate user-requested retries (bypass `delay(2_000)` and enter `SyncStatus.Loading` immediately when triggered by `retrySync()`).

5. **[Source-Verified Implementation Risk — All 3 Targets, `B3` stewardship] Continuous 60 s sync polling without background pause or error backoff**
   - **Target & Evidence:** All 3 targets (code only) — [AppModel.kt:737-765](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L737-L765).
   - **Risk:** `worker` polls `withTimeoutOrNull(60_000)` in `viewModelScope` continuously even while backgrounded or when a server repeatedly returns HTTP 503.
   - **Smallest useful fix:** Pause periodic polling when the app is stopped (using lifecycle-aware foreground state) and add capped exponential backoff with jitter on consecutive `SyncStatus.Error` responses.

6. **[Minor Code Polish — All 3 Targets] High-contrast interpolation omits `error` and `subscribed` tokens; `/` shortcut layout sensitivity**
   - **Evidence:** [MainActivity.kt:245-252](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-40/frozen/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L245-L252) (`error` stays `6.13:1`, `subscribed` stays `6.57:1` under `contrast = 1.0`); bare `/` search shortcut in `appShortcuts` requires Shift on German/French/Nordic layouts (`KEY-06` risk).
   - **Smallest useful fix:** Include `error` and `subscribed` in the high-contrast color interpolation toward ≥ 7:1; keep `Ctrl+F` as the primary advertised search shortcut alongside `/`.

### Highest-Impact Design Opportunities (Within Owner-Fixed Choices)

1. **Android Phone — Tight, Cutout-Safe Player Chrome & Faster Sighted Orientation Without Adding Title Text**
   - **Opportunity:** Fix the `safeDrawing` top inset in `PlayerPresentation.kt:159`, tighten the landscape right-column `Episode` pill so `Episode · Nov 5 · 37:20` stays on a single clean line (e.g., `Episode · 37:20` or wider pill weight), and elevate the `Episode` / `Entries` secondary cues slightly in contrast/visual grouping—especially on missing-cover initials tiles (`DF`/`MH`) where sighted users have no cover artwork to distinguish episodes.
   - **What a better side-by-side would show:** Zero vertical jump (`0 dp` vs `24.0 dp`) between Pixel 7 light and dark expanded players, zero drag-handle entry into the top cutout zone, and cleaner single-line landscape controls while keeping the artwork-led aesthetic intact.

2. **Android Tablet — Richer Pointer Discoverability & Unhurried Multi-Pane Audio Settings**
   - **Opportunity:** Pair the already-crisp hover highlights and right-click context menus (`tablet/behaviour/11-{hover,right}.png`) with immediate/reliable pointer hover tooltips on icon-only controls (`PTR-04`) and unify Settings radio-sheet dismissal so pointer/keyboard users don't get surprised by `Trim silence` auto-closing when `Speed` stays open.
   - **What a better side-by-side would show:** Hovering any toolbar or Episode icon button reliably surfaces its action tooltip (`Play now`, `Add to a Playlist`, `Settings`, `Undo`) within standard pointer dwell time, and every Settings choice sheet follows one predictable commit/close rhythm.

3. **Android Foldable — Carry Posture Excellence Into Real-Hardware Verification & Zero-Jump Cover Cutout Safety**
   - **Opportunity:** Apply the same `safeDrawing` top-inset fix (`PlayerPresentation.kt:159`) proactively for cover displays with tall camera cutouts, unify the radio-sheet closure pattern, and add a compact inline posture-aware cue in tabletop/book Now Playing (e.g., ensuring the `1/4` badge and `Episode · Nov 5 · 37:20` pill never force extra vertical scrolling when the bottom half is short in tabletop mode).
   - **What a better side-by-side would show:** Identical rock-solid top insets on cutout-bearing cover screens, zero wasted vertical space below the hinge in tabletop mode, and verified frame/timing continuity on physical foldable hardware.
