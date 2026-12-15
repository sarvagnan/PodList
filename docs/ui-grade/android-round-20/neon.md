# PodList for Android — Round 20 UI Audit (Phone, Tablet & Foldable)

Reviewed 14 December 2026 against `UI_Guidelines` (`05ce726`) using the full-audit method in `CRITIQUE.md`. Phone, Tablet, and Foldable are audited and scored independently from the frozen local evidence in `podlist-grading/android-20/` and the native Kotlin/Compose client in `apps/android/app/src/main` (working tree based on `4fd683e0`).

---

## Calibration

Scored fresh from the two shared reference PNGs before opening any PodList file or capture. These calibrate visual craft on the 0–10 rubric scale; Mac conventions and metrics are not carried into the Android audit.

| Category | Things 3 (`02-project-headings.png`) | BBEdit (`30-settings-menus-and-shortcuts.png`) |
|---|---:|---:|
| Typography | **8.9** | **7.6** |
| Hierarchy | **9.1** | **7.5** |
| Spacing & density | **9.0** | **7.4** |
| Color & contrast | **8.4** | **7.4** |
| Iconography | **8.7** | **5.8** |
| Consistency & polish | **8.8** | **7.1** |
| Clarity | **8.5** | **7.7** |
| *7-category mean* | *8.77* | *7.21* |

**Calibration notes:** Things `02-project-headings.png` sits near the Exemplary band for calm personal-tool hierarchy, whitespace rhythm, and semantic color restraint; `"Buy now!"` is an isolated low-contrast badge (minor under APPEAR-04) and bottom toolbar icons lack visible labels. BBEdit `30-settings-menus-and-shortcuts.png` is functional and dense for an expert tool, but legacy raster Aqua-era sidebar icons (5.8), middle-column truncation (`FTP/SFTP Bro...`, `Preview Wind...`), literal three-dot ellipses, faint `"click to set"` text, and `"Preferences..."` inside a `"Settings"` window hold it in the lower Strong band.

---

## 1. Frame

- **Primary task:** Find podcast Episodes through Views or Library, assemble and manage Playlists, and control audio playback on one device or synced to a private PodList server.
- **Targets (scored independently):**
  1. **Android phone** — Pixel 7 emulator (`1080 × 2400` at 420 dpi = `411.4 × 914.3 dp` portrait; `914.3 × 411.4 dp` landscape; signals L1–L3, B1–B3).
  2. **Android tablet** — Pixel Tablet emulator (`2560 × 1600` at 320 dpi = `1280 × 800 dp` landscape; `800 × 1280 dp` portrait; freeform probe `388 × 690 dp`; signals L1–L4, B1–B6).
  3. **Android foldable** — Pixel 9 Pro Fold emulator (`2076 × 2152` at 390 dpi = `851.7 × 882.9 dp` inner flat/book; `882.9 × 851.7 dp` tabletop; cover `1080 × 2424` at 390 dpi = `443.1 × 994.5 dp`; signals L1–L5, B1–B8).
- **Era:**
  - **Running release:** Android 16 (API 36), Google APIs x86_64, SwiftShader, English (`en_US`), one isolated Boat VM per profile.
  - **Build:** Debug APK `0.1.0` (SHA-256 `75ed0a4746e597b8d23418fa01fdd0eebd9ba608843a99aec540005ef5d30da0`), compile SDK 37.2, target API 37, min API 34, Jetpack Compose BOM `2026.09.00`, Compose Material 3 `1.4.0` (Material 3 Expressive is optional and not required).
  - **Build kind:** Current build.
  - **Settings in effect:** Light (100% font scale), Dark (100% font scale), Light Large (200% system font scale); default system contrast and animation scales (high-contrast and reduced-motion states unobserved).
- **Posture:** Sovereign personal listening workspace with a persistent bottom Mini Player / expandable Now Playing sheet and transient modal sheets (`Add to a Playlist`, `Sleep`, condition pickers).
- **Audience:** Newcomer through perpetual intermediate (standalone on-device setup through custom Views, Playlists, and optional self-hosted sync).
- **Nearest exemplar:** Things 3 for calm, focused personal lists, quiet chrome, and restrained semantic color; BBEdit for durable work preservation (drafts across rotation, folding, and process death) and progressive disclosure of power (View filters, Listening Timeline Rewind). Android grammar governs all platform expectations.
- **Character:** Material 3 surfaces derived from PodList blue (`#2b50c8`) with independently toned dark surfaces (`#121318`); three equal destinations (**Views · Playlists · Library**); artwork-led Mini Player and Now Playing without visible podcast or Episode titles; crisp 24 dp outlined/filled Material Symbols; plain, concise domain terminology (`Views`, `Episodes`, `Entries`, `Playlists`, `Subscriptions`).
- **Owner decisions (respected, not challenged, effects still scored):**
  1. Three top-level destinations (**Views · Playlists · Library**).
  2. Domain terminology (**Views**, **Episodes**, **Entries**, **Playlists**, **Subscriptions**, **Download Rule**).
  3. PodList blue (`#2b50c8`) brand seed.
  4. **Artwork-led Mini Player and Now Playing without visible podcast or Episode names** (screen-reader labels and system media notification retain them; sighted/cognitive recognition cost is scored under Clarity and noted under accessibility effects).
  5. No in-app keyboard shortcut sheet; shortcuts registered with Android's system Keyboard Shortcuts panel (`Meta+/`).

---

## 2. Evidence Inspected, Flows, Measurements & Limits

### Frozen evidence & manifests
- **Phone:** 133 PNG/XML pairs (`phone/SHA256SUMS`: `b46c83391cd8b0d701f79560a6d9df069372d11a6c415cd2aa260709caf50af7`), plus `ledger.csv` (1,512 rows), `controls.csv` (2,106 rows), `flows.csv` (2,108 rows), `matrix.log`, `extra.log`, `probes.log`, `repeat.log`, `lifecycle.log`, `run-info.txt`, `tests.txt`.
- **Tablet:** 135 PNG/XML pairs (`tablet/SHA256SUMS`: `04e60356a7a5d9357ff487e8832c744593177afbfb5371f7b6ab07ffc634b6b5`), plus `ledger.csv` (2,307 rows), `controls.csv` (2,713 rows), `flows.csv` (2,917 rows), logs, `run-info.txt`, `tests.txt`.
- **Foldable:** 141 PNG/XML pairs (`fold/SHA256SUMS`: `8c7904b8733955724a0b98841d13b6e77b6ba1781a3e55c30d663835d6e26ed7`), plus `ledger.csv` (2,405 rows), `controls.csv` (2,867 rows), `flows.csv` (2,857 rows), logs, `run-info.txt`, `tests.txt`.
- **Automated test results (`checks/` & `tests.txt`):** 10 local unit-test suites (65 passing tests, including `AdaptiveLayoutTest` 22/22) and 5 passing instrumented tests on each emulator (`UiStabilityTest` 4/4, `SheetFeedbackTest` 1/1).

### Specific screenshots visually opened and inspected (51 PNGs across all 3 targets)
- **Phone (30):** `setup/01-welcome.png`, `setup/02-server.png`, `light/00-start.png`, `light/11-f1-02-queue.png`, `light/30-f2-01-library.png`, `light/31-f2-02-podcast.png`, `light/32-f2-03-episode.png`, `light/36-f2-07-add.png`, `player/02-f4-02-expanded.png`, `player/03-f4-03-sleep.png`, `player/05-f4-05-up-next.png`, `dark/02-f4-02-expanded.png`, `dark/12-f1-03-actions.png`, `dark/22-f2-03-episode.png`, `dark/23-f2-04-more.png`, `dark/33-settings.png`, `large/02-f4-02-expanded.png`, `large/10-f1-01-playlists.png`, `large/20-f2-01-library.png`, `large/22-f2-03-episode.png`, `large/31-f3-02-view.png`, `large/33-settings.png`, `behaviour/03-rotated.png`, `behaviour/07-rotated.png`, `behaviour/09-tab.png`, `behaviour/10-second-tab.png`, `editing/02-settings.png`, `editing/03-listening.png`, `editing/06-new-view.png`, `editing/24-f6-03-rotated.png`, `probes/20-local-start.png`, `probes/21-empty-library.png`, `probes/22-add-podcasts.png`, `probes/23-back.png`, `repeat/03-f7-02-selected.png`, `repeat/04-f7-03-ctrl-a.png`, `repeat/09-f8-02-history.png`, `repeat/10-f8-03-timeline.png`. *(38 phone PNGs)*
- **Tablet (18):** `setup/01-welcome.png`, `light/00-start.png`, `light/11-f1-02-queue.png`, `light/31-f2-02-podcast.png`, `light/32-f2-03-episode.png`, `light/36-f2-07-add.png`, `player/02-f4-02-expanded.png`, `player/03-f4-03-sleep.png`, `dark/22-f2-03-episode.png`, `large/10-f1-01-playlists.png`, `behaviour/03-rotated.png`, `behaviour/07-rotated.png`, `behaviour/09-tab.png`, `behaviour/11-hover.png`, `behaviour/11-right.png`, `editing/06-new-view.png`, `probes/02-f7-02-selected.png`, `probes/11-window-request.png`.
- **Foldable (17):** `light/00-start.png`, `light/32-f2-03-episode.png`, `large/10-f1-01-playlists.png`, `behaviour/02-expanded.png`, `behaviour/03-0-book.png`, `behaviour/03-1-tabletop.png`, `behaviour/03-2-closed.png`, `behaviour/03-3-flat.png`, `behaviour/07-1-tabletop.png`, `behaviour/07-2-closed.png`, `behaviour/11-hover.png`, `behaviour/11-right.png`, `editing/10-f5-01-search.png`, `editing/24-f6-03-closed.png`, `lifecycle/03-f9-03-reopen.png`, `probes/01b-half-open.png`, `probes/02-f7-02-selected.png`.

### Flows run & verified results
- **Scripts:** `podlist-grading/android-20/input/{connect,tour,matrix,extras,probes,lifecycle,repeat,cap}.py` (no frame timings recorded; XML and PNG captured sequentially).
- **F1 (Playlist playback & Entry actions), F2 (Library → Podcast → Episode → overflow & Add sheet), F3 (Views → View → Add sheet & Settings), F4 (Paused Now Playing → Sleep → Entries → Mini Player):** Run across Light 100%, Dark 100%, and Light 200% on all three targets.
- **F5 (Search the Library → query → detail → Back):** Clean filter/return on all three targets.
- **F6 (New Playlist draft `"Weekend"` across rotation/fold and background/reopen):** Draft preserved across rotation (Phone/Tablet) and fold-to-cover (Foldable). Note: `extra.log` shows `am kill` did **not** terminate the process in F6 (`after kill 5098` Phone, `6220` Tablet, `6371` Fold); process-death survival is proven separately by **F9**.
- **F7 (Long-press selection → `Ctrl+A` → Back):** On Phone, evaluated from `repeat/` (excluding `probes/00-library` & `06-playlists` where restored editor/IME obscured taps per brief). **Failed `Ctrl+A` (`EDIT-02`) on all three targets** (selection remained `1 selected` after `input keycombination 113 29`). **Failed `FLOW-01` on Tablet and Foldable** (entering selection hides the 80 dp `NavigationRail`, shifting both panes `dx = -80.0 dp`).
- **F8 (Playlist tabs: Entries → History → Listening Timeline → Entries):** Clean tab switching and empty-state/timeline rendering on all three targets.
- **F9 (Process-death recovery, `lifecycle`):** Fresh local profile → `"Outdoors"` in `New Playlist` → Home → confirmed `am kill` (`after am kill none`) → reopened with new PID (`10950 → 11164` Phone, `12196 → 12446` Tablet, `13534 → 13744` Fold) → `"Outdoors"` restored intact on all three targets (**`DATA-01` pass**).
- **Behavioural probes:**
  - **Rotation / Fold postures:** Continuous playback across Phone/Tablet rotation and Foldable flat → book → tabletop → closed → flat (`2:20` → `3:16`). Tablet freeform `probes/11-window-request` confirmed real `388 × 690 dp` (`mBounds=Rect(892, 102 - 1668, 1482)`, `mWindowingMode=freeform`) switching to compact bottom bar while preserving `Default`.
  - **Keyboard Tab twice (`09-tab`, `10-second-tab`):** Focus enters and advances logically with visible focus halo + tooltip on Phone (`Back` → `Subscription settings`) and visible tonal focus pill on Tablet/Fold rail (`Views` → `Playlists`).
  - **Pointer hover (`11-hover` on Tablet/Fold):** Clear circular hover tint on `Play Now` and row hover fill (1.3 s hover did not trigger Material's 1.5 s hover tooltip delay).
  - **Secondary click (`11-right` on Tablet/Fold):** **Failed `B4`** — right-clicking `'The quiet edge of the solar system'` navigated to Episode detail instead of opening a context menu.

### Key measurements (verified against XML, source tokens & rendered PNG pixels)
- **Text contrast (`ledger.csv` + WCAG 2.2 sRGB token verification):** 100% of enabled, visible text passes ≥ 4.5:1 in Light and Dark:
  - Light: `onSurface` `#1B1B21/#FAF8FF` = **16.27:1**; `onSurfaceVariant` `#46464F/#FAF8FF` = **8.86:1**; `primary` `#2B50C8/#FAF8FF` = **6.46:1**; `onSurfaceVariant` on `secondaryContainer` `#46464F/#DFE1F9` = **7.24:1**; Subscribed `#FFFFFF/#176B39` = **6.57:1**; `error` `#BA1A1A/#FAF8FF` = **6.13:1**.
  - Dark: `primary` `#B8C4FF/#121318` = **10.93:1**; `onPrimary` `#002781/#B8C4FF` = **7.70:1**; `onSurfaceVariant` `#C7C5D0/#121318` = **10.89:1**; `onSurfaceVariant` on `secondaryContainer` `#C7C5D0/#434659` = **5.46:1**; Subscribed `#00391A/#80DB9A` = **7.82:1**.
  - All `< 4.5:1` rows in `ledger.csv` were verified to be disabled buttons (`Create Playlist` / `Check and connect` 1.86:1; `Move up` 2.32:1 light / 3.02:1 dark — WCAG exempt), IME-occluded bottom nav items, or 2–5 dp scroll-clipped edge slivers.
- **Non-text contrast (direct PNG pixel sampling on `phone/player/02-f4-02-expanded.png`, `phone/dark/02-f4-02-expanded.png`, `phone/repeat/03-f7-02-selected.png`):**
  - Now Playing interactive `SeekBar` inactive track: **1.17:1** Light (`#DFE1F9` on `#F4F3FC`) and **1.84:1** Dark (`#434659` on `#1A1B23`) — fails 3:1 (`APPEAR-04`).
  - Selected Episode row `LinearProgressIndicator` track (`PodListScreens.kt:652, 671`): **1.00:1** (`#DFE1F9` on `#DFE1F9` Light; `#434659` on `#434659` Dark) — track completely disappears against selection fill (`APPEAR-04`).
  - Now Playing top drag handle (`PlayerPresentation.kt:131`, `outlineVariant` `HorizontalDivider`): **1.55:1** Light (`#C7C5D0` on `#F4F3FC`) and **1.84:1** Dark (`#46464F` on `#1A1B23`).
- **Touch targets & geometry (`controls.csv` + XML):**
  - Standard action icons, list rows, and primary buttons meet ≥ 48 × 48 dp (`UiStabilityTest` verified). Most `< 48 dp` rows in `controls.csv` are viewport-clipped bottom list rows (`48.0 × 42.7 dp`, `48.0 × 35.4 dp`, `48.0 × 2.5 dp`) or scroll-clipped controls, not undersized targets.
  - **Two genuine `< 48 dp` controls on all three targets:** Now Playing `SeekBar` (`Position`) height is **43.9–44.2 dp** (Material 3 default `Slider` height without `.heightIn(min = 48.dp)`), and `ModalBottomSheet` `Drag handle` width is **32.0 × 48.0–48.4 dp**.
  - **Stretched inputs & button:** On Tablet, `Sleep` `Duration (minutes)` = **608.0 dp**, `Search Episodes` / `New Playlist` `Name` / Episode `Play Now` button = **732.0 dp**, `New View` `Name` = **812.0 dp**. On Foldable, `Sleep` `Duration (minutes)` = **608.0 dp** (while `Search Episodes`/`New Playlist` = 355.3 dp and `New View` `Name` = 435.3 dp are well-proportioned).
  - **Rail-mode Mini Player bottom inset collision:** On Tablet (`1600 px` height), `Play` spans `y = 1478..1574` and `Playback Position` spans `y = 1576..1600`; on Foldable (`2152 px` height), `Play` spans `y = 2004..2121` and `Playback Position` spans `y = 2124..2152` — flush with the screen bottom and overlapped by the system gesture pill.
  - **200% NavigationRail overflow:** At 200% font scale, `"Playlists"` measures `98.0 dp` wide (`tablet/large/10-f1-01-playlists.xml`: `[0,219][196,374]` at 2 px/dp) and `97.6 dp` (`fold/large/10-f1-01-playlists.xml`: `[0,345][238,534]` at 2.4375 px/dp), overflowing the 80 dp rail directly onto the `"Default"` card; on Tablet, `"Views"` starts at `y = 28 dp` (`56 px`), crowding the status bar.

### Defects vs. design preferences vs. evidence gaps
- **Verified defects:** Rail-mode Mini Player gesture-bar collision (Tablet/Fold); Phone landscape 2-pane `"Librar\ny"` collapse & IME form occlusion; `FLOW-01` 80 dp rail-hiding shift on selection/`New View` (Tablet/Fold); `SIDE-04` dropped directory highlight on Episode detail (Tablet/Fold); `B4` secondary click navigating instead of opening context menu (Tablet/Fold); `EDIT-02` `Ctrl+A` failing in selection mode (all 3); `TYPE-05` 200% NavigationRail label overflow (Tablet/Fold); `APPEAR-04` SeekBar (`1.17–1.84:1`), selected-row progress track (`1.00:1`), and Now Playing drag handle (`1.55–1.84:1`) contrast (all 3); `CTRL-04` overstretched 608–812 dp fields (Tablet/Fold); `L5`/`WIN-03` tabletop Podcast 2-pane straddling horizontal fold (Fold); `COPY-01` stray OPML import paragraph on `Add podcasts`, duplicate `"Sleep"` label, and `Device`/`device` casing (all 3); `44 dp` SeekBar height (all 3); Listening stats `0/1/3` uneven Y-axis ticks (all 3).
- **Design preferences / owner choices (not defects, effects noted):** Artwork-led Mini Player & Now Playing without visible podcast/Episode names (owner-fixed; imposes a visual recognition cost on sighted/cognitive users when artwork is absent and falls back to 2-letter initials like `DF`); `1.0×` Speed label using neutral `onSurfaceVariant` while its 3 peer actions use `primary` blue; `Download` duplicated inside Episode overflow menu; 1200 dp wide Mini Player button spacing on Tablet.
- **Evidence gaps (marked N/O, never inferred as pass or fail):** Frame timings / keystroke latency / scroll hitches (`RESP-01`, `RESP-02`, `FOOT-02`, `APPEAR-11`); live TalkBack audio & Switch Access; system Increase Contrast (`APPEAR-03`) and Remove Animations (`APPEAR-05`); physical hinge feel and crease optics; live Undo/Redo & error/snackbar flows (`FLOW-02`, `FLOW-03`, `FLOW-04`, `DATA-04`, `DATA-05`, `COPY-02`); drag-to-reorder execution (`DRAG-01/03/05/06`); end-to-end keyboard-only traversal, `Shift+Tab`, `Esc`, scroll keys, and international layouts (`KEY-01/04/06/07`, `LIST-07`); runtime Sharesheet, notification permission rationale, desktop caption-bar insets, connected displays (`B6`), and production audio/sync/footprint.

---

## 3. Cross-Screen Inventory & Mismatches

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Welcome & Server** (`setup/01–02`) | None shown | Inline under field (code; N/O) | None | None | None | None | `Start on this device` (filled full-width); `Check and connect` (filled trailing in `CommitActions`) | 1-line subtitle + 1-line `For example, https://podlist.example` |
| **Views & View detail** (`light/00, 41`, `probes/20`) | Snackbar (code; N/O) | Sync banner (code; N/O) | None | Top bar / snackbar (code; N/O) | Plain copy + tonal `Add podcasts` / `Edit conditions` (code) | None | Top-bar `+` (`New View`), Search, Settings; Episode row `+` / `Play` | Skippable 3-point `Getting started` card on Views root (`Hide` + tonal `Add podcasts`) |
| **Playlists & Playlist detail** (`light/11`, `repeat/09–10`, `probes/24`) | Snackbar (code; N/O) | None shown | None | Top bar / snackbar (code; N/O) | Plain copy + tonal `Show Entries` (`repeat/09-f8-02-history`) | None | Top-bar `+` / pencil; Entry `Play from here` + `⋮` | 2-line Rewind prompt on Listening Timeline (`repeat/10-f8-03-timeline`) |
| **Library & Podcast page** (`light/30–31`, `probes/21`) | Snackbar (code; N/O) | Inline on row / header (code; N/O) | None | Top bar / snackbar (code; N/O) | Plain copy + tonal `Add podcasts` (`probes/21-empty-library`) | None | Top-bar Search, `+`, Settings, `⋮`; Podcast gear, green check, `⋮`; Episode `+` / `Play` | Quiet `Grouped by Download Rule` subtitle; `Show podcast details` text button |
| **Episode detail** (`light/32`, `dark/22–23`) | Snackbar (code; N/O) | Inline (code; N/O) | None | Top bar / snackbar (code; N/O) | Plain text `Not in any Playlist` (code) | None | Filled `Play Now` (full pane width); 4-action grid (`Add`, `Mark Played`, `Star`, `Download`) | Show notes section |
| **Mini Player & Now Playing** (`player/02–05`) | None shown | Snackbar + transport retry (code; N/O) | None | Top bar in sheet (code; N/O) | `No chapters` (code) | None | Center Play/Pause (`FilledTonal` mini / `FilledIconButton` expanded); `Start timer` (trailing filled in `Sleep`) | Redundant `"Sleep"` text under `"Sleep"` heading (`player/03-f4-03-sleep`) |
| **Selection mode** (`repeat/03`, `probes/02`) | Snackbar (code; N/O) | None shown | None | Top bar / snackbar (code; N/O) | None | None | Top bar `X` + `N selected` + `Select all`; bottom bar `Add`, `Mark Played`, `Star`, `Download` | None |
| **Editors & Add podcasts** (`editing/06, 22`, `probes/22`) | Snackbar (code; N/O) | Inline under field (code; N/O) | None | Discard-draft Undo (code; N/O) | None | None | Trailing filled `Create View` / `Create Playlist`; trailing search icon inside `Add podcasts` field | **Stray 4-sentence OPML file-import notice on `Add podcasts`** (`probes/22-add-podcasts`); `Your conditions are kept...` on `New View` |
| **Settings & Listening stats** (`editing/02–03`) | Sheet snackbar (tested in `SheetFeedbackTest`) | Inline OPML errors (code; N/O) | None | Sheet Undo (`SheetFeedbackTest`) | `No listening yet` (code) | None | Row taps opening choice sheets; `Show table` outlined button | Section subtitle + 48 dp `i` definition toggles on Listening stats |

### Inventory mismatches
1. **Misplaced help copy (`Add podcasts` vs. `Settings`):** `Add podcasts` (`probes/22-add-podcasts.png`) displays four sentences of OPML file-import lifecycle instructions despite having no file picker (OPML lives in `Settings`).
2. **Duplicate heading/status copy (`Sleep` sheet vs. `Add to a Playlist` sheet):** `Sleep` (`player/03-f4-03-sleep.png`) repeats `"Sleep"` as body text directly under its `"Sleep"` heading when no timer is active; `Add to a Playlist` (`light/36-f2-07-add.png`) has no duplicate label.
3. **Action-grid label color (`Now Playing` vs. `Episode detail` / `Selection bar`):** In Now Playing's 2×2 action grid (`player/02-f4-02-expanded.png`), Speed (`1.0×`) uses neutral `onSurfaceVariant` text under a `primary` blue icon while `Sleep`, `Episode`, and `Entries · 3 next` use `primary` blue for both icon and label; Episode detail and Selection bar use `primary` consistently across all 4 actions.
4. **Navigation chrome persistence on large screens (`New View` & `Selection` vs. `New Playlist` & `Search`):** On Tablet and Foldable, `New View` (`tablet/editing/06-new-view.png`) and Episode selection (`probes/02-f7-02-selected.png`) hide the 80 dp NavigationRail and shift both panes left by 80 dp, whereas `New Playlist` (`fold/lifecycle/03-f9-03-reopen.png`) and `Search the Library` (`fold/editing/10-f5-01-search.png`) keep the rail stationary.
5. **Terminology casing (`Welcome` vs. `Server` / `Library` / `Settings`):** `"Start on this device"` / `"all on this device"` uses lowercase `device` directly above `"your other Devices"` (`setup/01-welcome.png`) and beside `"on this Device"` (`setup/02-server.png`, `Settings`).
6. **Top-bar tonal mismatch in Phone landscape (`editing/24-f6-03-rotated.png`):** Left `Playlists` pane header renders white while adjacent right `New Playlist` pane header renders tinted (`surfaceContainer`).

---

## 4. Core Checklist & Android Platform Signals

All **81 core checklist IDs** are accounted for below. Mac-only and Web-only checklists are **N/A → Android target** and excluded from coverage. Coverage = `(pass + fail) / (pass + fail + N/O)`.

- **Phone totals:** **60.0% coverage** (`42/70` applicable: **pass 38 · fail 4 · N/O 28 · N/A 11**). Failures: **3 major** (`APPEAR-04`, `EDIT-02`, `WIN-03`), **1 minor** (`COPY-01`).
- **Tablet totals:** **60.0% coverage** (`42/70` applicable: **pass 34 · fail 8 · N/O 28 · N/A 11**). Failures: **7 major** (`FLOW-01`, `CTRL-04`, `APPEAR-04`, `TYPE-05`, `EDIT-02`, `WIN-03`, `SIDE-04`), **1 minor** (`COPY-01`).
- **Foldable totals:** **60.0% coverage** (`42/70` applicable: **pass 34 · fail 8 · N/O 28 · N/A 11**). Failures: **7 major** (`FLOW-01`, `CTRL-04`, `APPEAR-04`, `TYPE-05`, `EDIT-02`, `WIN-03`, `SIDE-04`), **1 minor** (`COPY-01`).

### Core checklist table (all 81 IDs)

| ID(s) | Phone | Tablet | Foldable | Evidence & differences |
|---|---|---|---|---|
| **FLOW-01** | pass | **fail · major** | **fail · major** | Phone portrait holds core elements within 2 dp and reserves 4 dp Podcast loading seam. Tablet & Fold hide the 80 dp `NavigationRail` on selection (`probes/02-f7-02-selected`) and `New View` (`editing/06-new-view`), shifting both panes `dx = −80.0 dp` (`PodListScreens.kt:123`, `Selection.kt:44`). |
| **FLOW-02, FLOW-03, FLOW-04** | N/O | N/O | N/O | No live async late-arrival focus/scroll/typing runs or live error/Undo snackbar captures at narrow widths (`SheetFeedbackTest` partially verifies light 100% sheet snackbar placement only). |
| **FLOW-05, FLOW-06, FLOW-07** | pass | pass | pass | Side-by-side panes share top edges (`07-rotated`, `00-start`, `01b-half-open`); no empty shells or vanishing tips (`probes/20–21`, `repeat/09`); `CommitActions` places primary commits consistently trailing. |
| **KEY-01, KEY-04, KEY-06, KEY-07** | N/O | N/O | N/O | Forward Tab + visible focus + input autofocus verified (`09-tab`, `10-second-tab`), but end-to-end keyboard-only task completion, `Shift+Tab`, scroll keys, and international layouts were not tested. |
| **KEY-08** | pass | pass | pass | Code (`MainActivity.kt:86–92`) registers `Ctrl+Z` / `Ctrl+Shift+Z` in Android's system Keyboard Shortcuts panel (`Meta+/`); no bare-key traps (runtime panel uncaptured). |
| **DLG-01, DLG-04, DLG-05, DLG-07, DLG-09** | pass | pass | pass | No routine delete/unsubscribe alerts; sheets/menus dismiss cleanly on Back without mutation (Esc key N/O); destructive actions styled `error`, never default; no Cancel+Done+Back collision; menus anchor to their trigger (`dark/12`, `23`). |
| **DLG-02, DLG-03** | N/A | N/A | N/A | No blocking alerts exist in PodList. |
| **CTRL-02** | N/A | N/A | N/A | No hierarchical checkbox tree (flat selection only). |
| **CTRL-03, CTRL-06, CTRL-07** | pass | pass | pass | `OutlinedTextField` labels persist after typing; menus group related actions while primary actions stay visible; Search explicitly names scope (`Search the Library` vs `Search Episodes`). |
| **CTRL-04** | pass | **fail · major** | **fail · major** | Phone fits compact width (`379.4 dp`) with locale-aware formatting (`EditorComponents.kt:193–202`). Tablet stretches 2-digit Sleep `Duration (minutes)` to **608.0 dp**, `Search Episodes`/`New Playlist` to **732.0 dp**, and `New View` `Name` to **812.0 dp**; Fold stretches `Duration (minutes)` to **608.0 dp** (`player/03-f4-03-sleep`, `editing/06-new-view`). |
| **CTRL-05, CTRL-08** | N/O | N/O | N/O | Active pressed state and live long-running operations uncaptured (code implements determinate OPML progress + Stop/Resume). |
| **LIST-01, LIST-03, LIST-04** | N/A | N/A | N/A | Android LIST-01 applies to columnar tables; no clickable column sort headers or dense multi-column tables captured. |
| **LIST-02, LIST-06** | pass | pass | pass | Single-column lists have contextual headings; radio lists (`light/36`), tabs (`light/11`), and nav items mark active selection. (Directory pane selection drop is counted once under `SIDE-04`.) |
| **LIST-05, LIST-07** | N/O | N/O | N/O | `Show podcast details` persistence and attached-keyboard arrow movement in lists untested. |
| **DATA-01** | pass | pass | pass | Verified across confirmed process death (`lifecycle` F9: `"Outdoors"` restored after `am kill` PID gone → new PID on all 3 targets) and rotation/fold (`editing` F6 `"Weekend"`). |
| **DATA-04, DATA-05, DATA-06** | N/O | N/O | N/O | Live edit → Undo/Redo, Undo scroll-into-view, and populated relaunch scroll restoration not run in captures (code implements `Ctrl+Z`, snackbar Undo, and SQLite `BrowsingContext`). |
| **DRAG-01, DRAG-03, DRAG-05, DRAG-06** | N/O | N/O | N/O | Entry drag handle (`=`) and `Move up`/`Move down` exist, but drag reordering was not executed. |
| **PTR-03** | N/O | N/O | N/O | Pointer cursor shapes / drag gestures uncaptured (hover tint seen in `11-hover`). |
| **PTR-04** | pass | pass | pass | Action-specific tooltips verified on keyboard focus (`phone/behaviour/09-tab`, `10-second-tab`) and long-press (`UiStabilityTest` on all 3 targets; hover tooltip >1.3 s N/O). |
| **APPEAR-03, APPEAR-05, APPEAR-11** | N/O | N/O | N/O | System contrast preference (`ContrastChangeListener` exists in `MainActivity.kt:202–217`), Remove Animations, and frame-by-frame transition captures unobserved. |
| **APPEAR-04** | **fail · major** | **fail · major** | **fail · major** | Enabled text passes ≥ 4.5:1 everywhere (`5.46–16.27:1`), but recurring non-text controls/state fail 3:1: `SeekBar` inactive track **1.17:1** Light / **1.84:1** Dark (`player/02`, `dark/02`), selected-row progress track **1.00:1** (`repeat/03`, `probes/02`), Now Playing drag handle **1.55:1** Light / **1.84:1** Dark. |
| **APPEAR-09, APPEAR-10** | pass | pass | pass | Coherent 24 dp Material Symbols vector set; clear tonal/border separation between chrome and content (motion N/O). |
| **TYPE-02, TYPE-03, TYPE-07, TYPE-08** | pass | pass | pass | Roboto Regular/Medium/SemiBold only; ≥ 12 sp (`12–16 sp`) scaling via `sp`; no long all-caps, bold-italic, or non-link underlines; curly quotes/apostrophes, real minus (`−`), en-dash (`–`), `×` verified across `strings.xml` and PNGs. |
| **TYPE-05** | pass | **fail · major** | **fail · major** | Phone portrait 200% font scale passes cleanly (`large/02, 10, 20, 22, 31, 33`; landscape wrap counted once under `WIN-03`). Tablet & Fold at 200% overflow `"Playlists"` (`98 dp`) out of the 80 dp rail flush onto the `"Default"` card (`large/10-f1-01-playlists.png`), and Tablet `"Views"` crowds the status bar. |
| **TYPE-06** | N/A | N/A | N/A | Fixture Show notes are 1–2 sentences (no multi-paragraph reading passages; leading is 150%). |
| **COPY-01** | **fail · minor** | **fail · minor** | **fail · minor** | Stray 4-sentence OPML file-import notice on `Add podcasts` (`probes/22-add-podcasts.png`, `AddPodcastsScreen.kt:85`), redundant duplicate `"Sleep"` text (`player/03-f4-03-sleep.png`, `PlayerPresentation.kt:443`), and mixed `Device`/`device` casing (`setup/01-welcome.png`). |
| **COPY-02** | N/O | N/O | N/O | No live error state triggered in captures. |
| **COPY-03, COPY-04** | pass | pass | pass | Clear empty states with tonal recovery buttons (`probes/21`, `repeat/09`); consistent sentence case across buttons, headings, and tooltips (`Device`/`device` counted once in `COPY-01`). |
| **COPY-05** | N/A | N/A | N/A | No generative AI or agent features. |
| **AX-01, AX-02, AX-04, AX-05** | pass | pass | pass | All interactive controls across 409 captures + `UiStabilityTest` (1× & 2×) have names, roles, and states (3 empty `controls.csv` nodes verified as clipped slivers; live TalkBack speech N/O); color always paired with text/icons/checkboxes; non-gesture alternatives exist for all gestures; no autoplay on launch. |
| **START-01, START-02, START-03, START-04, START-06** | pass | pass | pass | Prompt launch into usable UI; `Getting started` skippable (`Hide`) and reopenable in Settings; brief contextual tips; no launch permission ambush; local standalone mode needs no account/server. |
| **START-05** | N/O | N/O | N/O | Notification permission prompt not triggered in captures. |
| **START-07** | N/A | N/A | N/A | No account creation offered. |
| **EDIT-02** | **fail · major** | **fail · major** | **fail · major** | `Ctrl+A` in Episode selection mode (`F7`: `repeat/04`, `probes/03`) leaves selection at `1 selected` on all 3 targets (`Selection.kt:68` `onKeyEvent` on unfocusable `LazyColumn`). |
| **EDIT-05** | N/O | N/O | N/O | Runtime clipboard copy not exercised (`SelectionContainer` and `Copy feed address` exist in code). |
| **WIN-03** | **fail · major** | **fail · major** | **fail · major** | **Phone:** landscape 914 × 411 dp splits 2 panes, breaking `"Librar\ny"`, clipping `Search Episodes` to 10.7 dp, hiding Episodes (`behaviour/07-rotated`), and hiding `New Playlist` behind IME (`editing/24-f6-03-rotated`). **Tablet:** Mini Player collides with bottom gesture handle in rail mode (`light/00-start`, `behaviour/07-rotated`). **Fold:** Mini Player collides with bottom gesture handle in rail mode (`light/00-start`, `probes/01b-half-open`), and tabletop Podcast keeps 2 panes across the horizontal hinge (`behaviour/07-1-tabletop`). |
| **TOOL-06, SIDE-03** | N/A | N/A | N/A | No user-hideable toolbars or sidebars. |
| **SIDE-04** | pass | **fail · major** | **fail · major** | Phone landscape 2-pane highlights `Deep Field` (`behaviour/07-rotated`). Tablet & Fold drop `Deep Field`'s visual highlight and accessibility `checked="true"` state when opening an Episode (`light/32-f2-03-episode`, `dark/22-f2-03-episode`, `PodListScreens.kt:443`). |
| **SET-01** | pass | pass | pass | App-wide options unified in Settings; subscription and playlist overrides scoped to their objects. |
| **RESP-01, RESP-02, FOOT-02** | N/O | N/O | N/O | No timed runs, keystroke latency, or frame/hitch telemetry. |

### Android Look & Behaviour Signals

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| **L1 · Navigation** | **Native (S,R)** | **Native (S,R)** | **Native (S,R)** | Bottom bar on compact/tabletop; NavigationRail on medium/expanded; 3 equal destinations (`Views · Playlists · Library`); Up only on inner screens. |
| **L2 · Visual language** | **Native (S,C)** | **Native (S,C)** | **Native (S,C)** | Coherent M3 (1.4.0) tonal palette from `#2b50c8`, crisp 24 dp Material Symbols, independent dark surfaces; no foreign iOS grammar. |
| **L3 · Density, text, system frame** | **Adapted (S,R)** | **Foreign (S,R)** | **Foreign (S,R)** | `dp`/`sp`, ≥ 12 sp, portrait 48 dp targets (except `44 dp` SeekBar & `32 dp` sheet handle). **Phone** portrait 200% & insets pass, landscape crushes chrome. **Tablet & Fold** fail L3 via Mini Player Play/Pause sitting under the bottom system gesture handle in rail mode (`light/00-start`, `probes/01b-half-open`) and 200% `"Playlists"` rail overflow (`large/10-f1-01-playlists`). |
| **L4 · Uses the window** | — | **Adapted (S,R)** | **Adapted (S,R)** | Rail + 2-pane `ListDetailPanes` at ≥ 840 dp, single-pane at 800 dp Tablet portrait, 2-column Now Playing, 640 dp bounded sheets. Weakened by stretched 732–812 dp inputs/`Play Now` on Tablet, 608 dp Sleep input on Tablet/Fold, 1200 dp Mini Player gap on Tablet, and dropped `SIDE-04` highlight. |
| **L5 · Fold-aware layout** | — | — | **Adapted (S,R,C)** | Book Now Playing (`03-0-book`) and book Podcast (`01b-half-open`) split cleanly across the vertical hinge; tabletop Now Playing (`03-1-tabletop`) puts artwork above and scrollable controls below the horizontal fold. Weakened by tabletop Podcast (`07-1-tabletop`, 883 × 852 dp) keeping 2 panes straddling the horizontal hinge (`AdaptiveLayoutTest` only tested 701 dp). Physical hinge feel N/O. |
| **B1 · System navigation** | **Native (R,C)** | **Native (R,C)** | **Native (R,C)** | System Back traverses every screen, sheet, menu, and nested player page reliably; `enableOnBackInvokedCallback="true"` & `PredictiveBackHandler`. |
| **B2 · Preferences & access** | **Native (R,C)** | **Adapted (R,C)** | **Adapted (R,C)** | Accessible names/roles/states pass (`UiStabilityTest` 1× & 2×), Light/Dark/System default supported, `ContrastChangeListener` wired (high-contrast & live TalkBack N/O); Tablet/Fold weakened by 200% rail overflow. |
| **B3 · System surfaces & lifecycle** | **Adapted (R,C)** | **Adapted (R,C)** | **Adapted (R,C)** | Process-death draft restoration (`lifecycle` F9) verified on all 3 targets; native Sharesheet (`Sharing.kt`), shortcuts (`shortcuts.xml`), Media3, deferred `POST_NOTIFICATIONS` in code (runtime Sharesheet/notifications N/O). |
| **B4 · Input parity** | — | **Foreign (R,C)** | **Foreign (R,C)** | Hover (`11-hover`) and forward Tab (`09-tab`, `10-second-tab`) work, **but** secondary mouse click (`11-right`) navigates to Episode detail instead of opening a context menu, `Ctrl+A` fails (`probes/03`), and `Space`/`Esc` shortcuts are absent. |
| **B5 · Windowing & transfer** | — | **Adapted (R)** | **N/O** | Tablet verified live freeform resize to `388 × 690 dp` (`probes/11-window-request`) collapsing cleanly to bottom bar while retaining `Default`; caption-bar insets and inter-app drag/drop N/O. Freeform/split-screen unprobed on Fold. |
| **B6 · Connected displays** | — | **N/O** | **N/O** | No external-display test in frozen set. |
| **B7 · Fold continuity** | — | — | **Native (R)** | Playback (`2:20 → 3:16`), Podcast detail, Playlist, and live `"Weekend"` draft + caret survive flat → book → tabletop → cover → flat transitions intact. |
| **B8 · Cover & inner displays** | — | — | **Native (S,R)** | Cover (`443 × 994 dp`) renders clean compact bottom-bar phone layout; inner (`852 × 883 dp`) renders rail + 2-pane layout. |

---

## 5. Independent Ten-Category Grades

### A. Android Phone (Pixel 7)

**Caps active:** `APPEAR-04` (major) caps **Color & contrast** at 6.9; `EDIT-02` & `WIN-03` (major) cap **Platform fit** at 6.9. Lowest scored category = **6.9** → Overall ceiling = `8.9`.

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | **8.3** | Crisp Roboto scale (`12–30 sp`), clean `TYPE-08` punctuation, and strong portrait 200% scaling (`large/02, 10, 20, 22, 31`); minor hit for `"Librar\ny"` mid-word wrap in landscape (`behaviour/07-rotated`) and uneven `0/1/3` chart ticks (`editing/03-listening`). | `hierarchy`, `craft`, `accessibility` |
| Hierarchy | **7.8** | Calm content-first lists, clear single filled `Play Now` primary action (`light/32`), quiet chrome in portrait; deductions for landscape 2-pane + bottom chrome crushing content (`behaviour/07-rotated`) and `1.0×` Speed neutral ink mismatch (`player/02`). | `content-first`, `hierarchy` |
| Spacing & density | **7.6** | Consistent portrait rhythm and 48 dp targets across rows and bars; deductions for `44.2 dp` SeekBar height, `32 dp` sheet drag handle, and 152 dp of stacked bottom chrome consuming 37% of 411 dp landscape height (`behaviour/07-rotated`). | `craft`, `conventions` |
| Color & contrast | **6.9** *(uncapped 8.1; cap `APPEAR-04`)* | Restrained PodList blue palette, independent Dark toning, 100% enabled text passes ≥ 4.5:1 (`5.46–16.27:1`); capped by `1.17:1`/`1.84:1` SeekBar inactive track, `1.00:1` vanished selected-row progress track (`repeat/03`), and `1.55:1` Now Playing handle. | `color-restraint`, `accessibility` |
| Iconography | **8.4** | Cohesive 24 dp Material Symbols pairs with clear filled/outlined nav states and skip numerals; minor redundancy of `Download` in Episode overflow (`dark/23`). | `conventions`, `craft` |
| Consistency & polish | **7.5** *(stability 7.4: Light 7.5 · Dark 7.5 · Large 7.2)* | Portrait flows hold core elements within 2 dp with permanent loading seams and uniform empty/commit patterns; deductions for `1.00:1` selected progress track, landscape tonal header mismatch (`editing/24`), `Collapse Now Playing` 13.7 dp shift at 200% (`large/f4/05`), and duplicate `"Sleep"`. | `craft`, `stability` |
| Clarity | **7.2** | Plain domain language, self-evident empty states and Timeline Rewind prompt; deductions for stray OPML import paragraph on `Add podcasts` (`probes/22`), duplicate `"Sleep"` (`player/03`), `Device`/`device` casing (`setup/01`), `0/1/3` chart ticks, and sighted/cognitive recognition cost of artwork-only players without titles (fallback `DF`/`MH` initials cannot distinguish episodes of one show). | `plain-language`, `feedback` |
| Platform fit | **6.9** *(Looks 8.1 · Behaves 7.8 → uncapped 7.9; cap `EDIT-02`, `WIN-03`)* | Native M3 portrait navigation, verified Back, process-death restoration (`lifecycle`), and 200% portrait scaling; capped by broken `Ctrl+A` (`repeat/04`) and landscape 2-pane/IME collapse (`behaviour/07`, `editing/24`). | `conventions`, `adaptability`, `stability` |
| Interaction & feedback | **7.4** *(partial: no timed runs / live TalkBack)* | Verified process-death draft survival (`DATA-01`), visible focus halos + tooltips (`09-tab`, `10-second-tab`), verified accessible tree (`UiStabilityTest`), non-gesture alternatives (`AX-04`), and non-overlapping sheet feedback (`SheetFeedbackTest`); held down by broken `Ctrl+A` and unobserved timing/Undo/drag. | `forgiveness`, `feedback`, `accessibility` |
| **Overall** | **7.4** *(Strong)* | An admirably calm, native-feeling portrait phone app across Light, Dark, and 200% text, held back by compact-height landscape collapse (`WIN-03`), low-contrast SeekBar/selected progress tracks (`APPEAR-04`), broken `Ctrl+A`, and stray OPML copy on `Add podcasts`. | holistic |

---

### B. Android Tablet (Pixel Tablet)

**Caps active:** `TYPE-05` (major) caps **Typography** at 6.9; `APPEAR-04` (major) caps **Color & contrast** at 6.9; `FLOW-01` & `CTRL-04` (major) cap **Consistency & polish** at 6.9 (stability sub-score ≤ 6.9); `EDIT-02`, `WIN-03`, `SIDE-04` (major) cap **Platform fit** at 6.9. Lowest scored category = **6.5** → Overall ceiling = `8.5`.

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | **6.9** *(uncapped 7.9; cap `TYPE-05`)* | Clean Roboto scale and punctuation at 100%, capped because `"Playlists"` (`98 dp`) overflows the 80 dp rail flush onto the `"Default"` card at 200% (`tablet/large/10-f1-01-playlists.png`) and `"Views"` (`y = 28 dp`) crowds the status bar. | `adaptability`, `accessibility` |
| Hierarchy | **7.1** | Effective NavigationRail → Directory → Detail reading flow and two-column Now Playing (`player/02`); weakened by 732 dp full-width `Play Now` button (`light/32`), 732–812 dp stretched fields, dropped `Deep Field` highlight on Episode detail (`SIDE-04`), and `1.0×` Speed label color mismatch. | `content-first`, `hierarchy` |
| Spacing & density | **6.8** | Clean 640 dp bounded bottom sheets (`light/36`, `player/03`) and balanced 2-pane split; pulled into Competent by Mini Player colliding with the bottom gesture handle and stretching 5 icons across 1200 dp (~280 dp gaps), 608–812 dp overstretched inputs, `44.0 dp` SeekBar, and 200% rail crowding. | `craft`, `adaptability` |
| Color & contrast | **6.9** *(uncapped 8.1; cap `APPEAR-04`)* | Passing text contrast across Light and Dark (`5.46–16.27:1`), capped by `1.17:1`/`1.84:1` SeekBar track, `1.00:1` vanished selected-row progress track (`probes/02`), and `1.55:1` drag handle. | `color-restraint`, `accessibility` |
| Iconography | **8.4** | Cohesive 24 dp Material Symbols across rail, directory, and detail panes; minor `Download` duplication in Episode overflow. | `conventions`, `craft` |
| Consistency & polish | **6.5** *(stability 6.2: Light 6.3 · Dark 6.3 · Large 5.9; cap `FLOW-01`, `CTRL-04`)* | Hiding the 80 dp rail in selection (`probes/02`) and `New View` (`editing/06`) jumps both panes `dx = −80.0 dp`; Mini Player hits the gesture bar on every rail screen; `Deep Field` selection drops on Episode detail (`light/32`); `1.00:1` selected progress track. | `stability`, `craft` |
| Clarity | **7.0** | Clear pane prompts (`Choose a View...`) and domain copy, reduced by stray OPML paragraph on `Add podcasts`, duplicate `"Sleep"`, `Device`/`device`, `0/1/3` chart ticks, dropped left-pane context on Episode detail (`SIDE-04`), and artwork-only player title omission. | `plain-language`, `feedback` |
| Platform fit | **6.5** *(Looks 6.8 · Behaves 6.4 → uncapped 6.5; also capped at 6.9 by `EDIT-02`, `WIN-03`, `SIDE-04`)* | Genuine 2-pane/rail adaptation and verified live `388 × 690 dp` freeform resize (`probes/11-window-request`), held in Competent by rail-mode gesture-bar collision (`L3`), ignored secondary click (`11-right`, `B4`), broken `Ctrl+A`, 80 dp rail-hiding jump, stretched 732–812 dp inputs/button (`L4`), and 200% rail overflow. | `conventions`, `adaptability`, `stability` |
| Interaction & feedback | **6.8** *(partial: no timed runs / live TalkBack)* | Verified process-death survival (`lifecycle`), freeform resizing, hover tint (`11-hover`), forward Tab (`09-tab`, `10-second-tab`), and accessible tree; pulled into Competent by right-click navigating instead of opening a context menu (`11-right`), broken `Ctrl+A`, and sparse keyboard shortcuts. | `keyboard-efficiency`, `direct-manipulation`, `forgiveness` |
| **Overall** | **6.7** *(Competent)* | Good adaptive two-pane architecture and freeform resize foundation, but tablet-specific rough edges — Mini Player under the gesture bar, ignored right-click, broken `Ctrl+A`, 80 dp rail-hiding jumps, 732–812 dp stretched controls, and 200% rail overflow — keep it in Competent. | holistic |

---

### C. Android Foldable (Pixel 9 Pro Fold)

**Caps active:** `TYPE-05` (major) caps **Typography** at 6.9; `APPEAR-04` (major) caps **Color & contrast** at 6.9; `FLOW-01` & `CTRL-04` (major) cap **Consistency & polish** at 6.9 (stability sub-score ≤ 6.9); `EDIT-02`, `WIN-03`, `SIDE-04` (major) cap **Platform fit** at 6.9. Lowest scored category = **6.7** → Overall ceiling = `8.7`.

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | **6.9** *(uncapped 8.0; cap `TYPE-05`)* | Clean across cover (`443 dp`) and inner (`852 dp`) at 100%, capped by `"Playlists"` (`97.6 dp`) overflowing the 80 dp rail flush onto `"Default"` at 200% (`fold/large/10-f1-01-playlists.png`). | `adaptability`, `accessibility` |
| Hierarchy | **7.4** | Better-proportioned detail pane (`355–435 dp`) than Tablet, plus genuine hinge-split book and tabletop Now Playing (`03-0-book`, `03-1-tabletop`); deductions for dropped `Deep Field` highlight on Episode detail (`light/32`), tabletop Podcast 2-pane crossing the horizontal fold (`07-1-tabletop`), and `1.0×` Speed color split. | `content-first`, `hierarchy`, `adaptability` |
| Spacing & density | **7.1** | Balanced inner two-pane columns and crisp cover phone layout (`03-2-closed`, `07-2-closed`, `editing/24-f6-03-closed`); deductions for rail-mode Mini Player colliding with the bottom gesture handle (`light/00-start`, `probes/01b-half-open`), 608 dp Sleep input, `43.9 dp` SeekBar, and 200% rail crowding. | `craft`, `adaptability` |
| Color & contrast | **6.9** *(uncapped 8.1; cap `APPEAR-04`)* | Passing text contrast across cover/inner Light and Dark (`5.46–16.27:1`), capped by `1.17:1`/`1.84:1` SeekBar track, `1.00:1` vanished selected-row progress track (`probes/02`), and `1.55:1` drag handle. | `color-restraint`, `accessibility` |
| Iconography | **8.4** | Cohesive 24 dp Material Symbols across cover and inner displays; minor `Download` duplication in Episode overflow. | `conventions`, `craft` |
| Consistency & polish | **6.7** *(stability 6.4: Light 6.5 · Dark 6.5 · Large 6.1; cap `FLOW-01`, `CTRL-04`)* | Seamless fold/unfold/posture state stability beats Tablet, still capped by the 80 dp rail-hiding jump on selection/`New View` (`probes/02`, `editing/06`), rail-mode gesture-bar collision, dropped Episode highlight (`light/32`), and `1.00:1` selected progress track. | `stability`, `craft` |
| Clarity | **7.1** | Clear posture-aware layouts and cover readability; same stray OPML paragraph on `Add podcasts`, duplicate `"Sleep"`, `Device`/`device`, `0/1/3` chart ticks, dropped Episode highlight, and artwork-only player title omission. | `plain-language`, `feedback` |
| Platform fit | **6.9** *(Looks 7.0 · Behaves 7.1 → uncapped 7.1; cap `EDIT-02`, `WIN-03`, `SIDE-04`)* | Standout fold/unfold/cover continuity (`B7`, `B8`) and real hinge-aware Now Playing & book Podcast split (`L5`), capped by rail-mode gesture-bar collision (`L3`), tabletop Podcast 2-pane fold straddling (`07-1-tabletop`), ignored secondary click (`11-right`, `B4`), broken `Ctrl+A`, and dropped Episode highlight (`SIDE-04`). | `conventions`, `adaptability`, `stability` |
| Interaction & feedback | **7.2** *(partial: no timed runs / live TalkBack / physical hinge)* | Continuous playback (`2:20 → 3:16`), browsing, and live drafts (`"Weekend"`) across all posture/cover changes plus process-death survival (`lifecycle`), hover, and forward Tab; pulled down by ignored right-click (`11-right`), broken `Ctrl+A`, and sparse keyboard shortcuts. | `forgiveness`, `direct-manipulation`, `feedback` |
| **Overall** | **7.0** *(Strong)* | Genuine fold-aware craft in Now Playing, book mode, and cover/posture continuity earns Strong, while sharing Tablet's rail-mode gesture-bar collision, 80 dp rail-hiding jump, ignored right-click, broken `Ctrl+A`, 200% rail overflow, and tabletop Podcast fold straddling. | holistic |

---

## 6. Ranked Findings by Severity

### Major Findings

1. **Mini Player collides with the system bottom gesture handle in NavigationRail mode**
   - **Targets:** Tablet, Foldable (inner flat & book).
   - **Screens & evidence:** `tablet/light/00-start.png`, `tablet/light/31-f2-02-podcast.png`, `tablet/behaviour/07-rotated.png`, `fold/light/00-start.png`, `fold/probes/01b-half-open.png`, `fold/large/10-f1-01-playlists.png`. Play/Pause spans `y = 1478..1574` / progress `1576..1600` (Tablet) and `2004..2121` / `2124..2152` (Fold), directly behind the bottom gesture pill.
   - **Check / principle:** `WIN-03` (major), Android `L3` (Foreign) · `conventions`, `adaptability`.
   - **Likely cause:** `PlayerPresentation.kt:59, 123, 179` fixes `sheetPeekHeight = 72.dp` and `MiniPlayer` height to `72.dp` without bottom `navigationBars` inset padding. In bottom-bar mode `NavigationBar` absorbs that inset; in rail mode nothing does.
   - **Smallest useful fix:** In `PlayerContainer` / `MiniPlayer`, measure remaining bottom `WindowInsets.navigationBars` (zero when consumed by `NavigationBar`, non-zero in rail mode), add it to `sheetPeekHeight`, and apply `.navigationBarsPadding()` to the `MiniPlayer` container (extending its background edge-to-edge behind the gesture strip).

2. **Phone landscape (compact height) splits into 2 panes, breaks `"Library"` mid-word, hides Episodes, and obscures `New Playlist` behind the IME**
   - **Target:** Phone.
   - **Screens & evidence:** `phone/behaviour/07-rotated.png` (`914 × 411 dp`: `"Librar\ny"` title break, `Search Episodes` clipped to `10.7 dp`, zero Episodes visible) and `phone/editing/24-f6-03-rotated.png` (`Name`, `"Weekend"`, and `Create Playlist` completely hidden behind IME; mini-player `DF` tile peeking past cutout inset).
   - **Check / principle:** `WIN-03` (major), Android `L3` · `adaptability`, `content-first`.
   - **Likely cause:** `AdaptiveFrame.kt:74–88` lets `NavigableListDetailPaneScaffold` open 2 panes at `914 dp` width even when window height is Compact (`< 480 dp`), while `NavigationSuiteScaffold` puts an 80 dp bottom bar + 72 dp mini player at the bottom; `NewPlaylistScreen` doesn't scroll/adjust above the landscape IME.
   - **Smallest useful fix:** Constrain `ListDetailPanes` to single-pane (`maxHorizontalPartitions = 1`) whenever height class is Compact (`< 480 dp`), and wrap `NewPlaylistScreen` in a `verticalScroll` + `imePadding()` container (and hide the mini player while the IME is visible in compact height).

3. **Entering Episode selection or `New View` hides the 80 dp NavigationRail, shifting both panes horizontally by 80 dp**
   - **Targets:** Tablet, Foldable (inner display).
   - **Screens & evidence:** `tablet/probes/01-f7-01-podcast.png` → `02-f7-02-selected.png`, `tablet/editing/06-new-view.png`, `fold/probes/01c-reset.png` → `02-f7-02-selected.png` (`flows.csv`: `dx = −80.0 dp` on all directory/detail headings and rows, reversing `+80.0 dp` on Back).
   - **Check / principle:** `FLOW-01` (major) · `stability`.
   - **Likely cause:** `PodListScreens.kt:123` calls `navigation.hide()` whenever `ContextualMode(true)` (`Selection.kt:44`), which hides the bottom bar on phones **and** the leading 80 dp `NavigationRail` on large screens.
   - **Smallest useful fix:** Only hide `NavigationSuiteScaffoldState` when the active layout type is `NavigationBar` (compact); keep `NavigationRail` visible on medium/expanded windows while still collapsing the Mini Player (`PlayerContainer`).

4. **Secondary (right) mouse click on an Episode row opens Episode detail instead of a context menu**
   - **Targets:** Tablet, Foldable.
   - **Screens & evidence:** `tablet/behaviour/11-right.png`, `fold/behaviour/11-right.png` (`matrix.log`: right-click on `'The quiet edge of the solar system'` navigated to Episode detail).
   - **Check / principle:** Android `B4` (Foreign) · `conventions`, `direct-manipulation`.
   - **Likely cause:** `PodListScreens.kt:656` uses `combinedClickable` with no secondary-button pointer handler (`PointerEventType.Press` + `buttons.isSecondaryPressed`) anywhere in the client.
   - **Smallest useful fix:** Add a secondary-click pointer handler on `EpisodeRow` (and directory `NameRow`) that anchors a `DropdownMenu` with the row's actions (`Play Now`, `Add to a Playlist`, `Mark Played`/`Unplayed`, `Star`/`Unstar`, `Download`, `Select`) without triggering primary navigation.

5. **Non-text contrast fails 3:1 on Now Playing `SeekBar` track, selected-row progress track, and Now Playing drag handle**
   - **Targets:** Phone, Tablet, Foldable.
   - **Screens & evidence:** `phone/player/02-f4-02-expanded.png` (`SeekBar` inactive track **1.17:1** `#DFE1F9/#F4F3FC`; drag handle **1.55:1** `#C7C5D0/#F4F3FC`), `phone/dark/02-f4-02-expanded.png` (`SeekBar` **1.84:1**; drag handle **1.84:1**), `phone/repeat/03-f7-02-selected.png` & `tablet/fold/probes/02-f7-02-selected.png` (selected-row `LinearProgressIndicator` track **1.00:1** `#DFE1F9/#DFE1F9` light, `#434659/#434659` dark — completely invisible).
   - **Check / principle:** `APPEAR-04` (major) · `accessibility`, `craft`.
   - **Likely cause:** `Slider` (`PlayerPresentation.kt:358`) and `LinearProgressIndicator` (`PodListScreens.kt:671`) inherit Material's default `secondaryContainer` track color (identical to the selected-row fill), and `PlayerPresentation.kt:131` draws the sheet drag handle with `outlineVariant`.
   - **Smallest useful fix:** Set `inactiveTrackColor` / `trackColor` to a ≥ 3:1 token (e.g., `outline` or `onSurfaceVariant.copy(alpha = 0.45f)` verified ≥ 3:1 against both `surface`/`surfaceContainerLow` and `secondaryContainer`), and color the Now Playing drag handle with `onSurfaceVariant` (matching Material's `BottomSheetDefaults.DragHandle`).

6. **`Ctrl+A` fails to select all items in Episode selection mode**
   - **Targets:** Phone, Tablet, Foldable.
   - **Screens & evidence:** `phone/repeat/03-f7-02-selected.png` → `04-f7-03-ctrl-a.png`, `tablet/probes/02` → `03-f7-03-ctrl-a.png`, `fold/probes/02` → `03-f7-03-ctrl-a.png` (remains `1 selected`).
   - **Check / principle:** `EDIT-02` (major), Android `B4` · `keyboard-efficiency`, `conventions`.
   - **Likely cause:** `Selection.kt:68` attaches `onKeyEvent` for `Ctrl+A` to the unfocusable `LazyColumn`; after a touch long-press, no child inside the list holds keyboard focus, so key events never reach `listSelectionKeys`.
   - **Smallest useful fix:** Route `Ctrl+A` through `MainActivity.onKeyDown` (or an active selection callback registered on `AppModel`, matching `Ctrl+Z`) whenever no text field has input focus and an Episode/Subscription list is active.

7. **Directory selection highlight and accessibility state vanish when viewing an Episode in 2-pane mode**
   - **Targets:** Tablet, Foldable.
   - **Screens & evidence:** `tablet/light/31-f2-02-podcast.png` (`Deep Field` highlighted & `checked="true"`) → `tablet/light/32-f2-03-episode.png` & `dark/22-f2-03-episode.png` (highlight & `checked="true"` gone); identical on `fold/light/32-f2-03-episode.png`.
   - **Check / principle:** `SIDE-04` (major) · `feedback`, `conventions`.
   - **Likely cause:** `PodListScreens.kt:407, 415, 443` compute `selected = route == "subscription:$subId"` (exact top-route match), ignoring descendant routes (`episode:*`, `subscription-settings:*`, `playlist-settings:*`, `view-edit:*`).
   - **Smallest useful fix:** Track the active directory route from the most recent root-level detail entry in `navigator`'s destination history (e.g. `lastOrNull { it.startsWith("subscription:") || it.startsWith("view:") || it.startsWith("playlist:") }`) so the parent directory item stays highlighted while inspecting an Episode or its settings.

8. **At 200% font scale, `"Playlists"` overflows the 80 dp NavigationRail onto the `"Default"` card (and Tablet `"Views"` crowds the status bar)**
   - **Targets:** Tablet, Foldable.
   - **Screens & evidence:** `tablet/large/10-f1-01-playlists.png` (`Playlists` `98.0 dp` wide inside 80 dp rail, touching `"Default"`; `Views` top at `28 dp`), `fold/large/10-f1-01-playlists.png` (`Playlists` `97.6 dp` touching `"Default"`).
   - **Check / principle:** `TYPE-05` (major), Android `L3` · `adaptability`, `accessibility`.
   - **Likely cause:** `PodListNavigationSuite` (`AdaptiveFrame.kt:45–60`) uses default `NavigationSuiteScaffold` rail metrics with `PodListTypography.labelMedium` set to `14 sp` (`MainActivity.kt:195`, larger than M3's 12 sp rail label), so at 200% (`28 sp`) `"Playlists"` exceeds the fixed 80 dp rail width.
   - **Smallest useful fix:** Keep `labelMedium` at 12 sp (or use `WideNavigationRail` / adaptive rail width with `statusBarsPadding()` and `maxLines = 2` / `TextOverflow.Ellipsis` only if needed) so rail labels fit comfortably inside the rail with clear breathing room at 200%.

9. **Text fields and Episode `Play Now` button stretch full-width (608–812 dp) on large screens**
   - **Targets:** Tablet (`Search Episodes` 732 dp, `New Playlist` 732 dp, `New View` 812 dp, `Play Now` 732 dp, `Sleep` 608 dp), Foldable (`Sleep` `Duration (minutes)` 608 dp).
   - **Screens & evidence:** `tablet/light/31-f2-02-podcast.png`, `tablet/light/32-f2-03-episode.png`, `tablet/editing/06-new-view.png`, `tablet/player/03-f4-03-sleep.png`, `fold/player/03-f4-03-sleep.png`.
   - **Check / principle:** `CTRL-04` (major), Android `L4` · `craft`, `adaptability`.
   - **Likely cause:** `SetupPane` caps forms at `560.dp`, but `PodcastPageScreen.kt:538`, `PodListScreens.kt:734`, `ViewEditor.kt:115`, `NewPlaylistScreen`, and `PlayerPresentation.kt:447` apply raw `Modifier.fillMaxWidth()`.
   - **Smallest useful fix:** Apply `.widthIn(max = 560.dp)` to text fields and `Play Now` (aligned start), and cap numeric inputs like `Sleep` `Duration (minutes)` at `220.dp`.

10. **Foldable tabletop Podcast view keeps two panes straddling the horizontal fold**
    - **Target:** Foldable.
    - **Screens & evidence:** `fold/behaviour/07-1-tabletop.png` (`2152 × 2076 px` = `883 × 852 dp`: bottom nav bar activates correctly, but Library and Deep Field remain side-by-side with Episode rows crossing the horizontal hinge).
    - **Check / principle:** `WIN-03` (major), Android `L5` · `adaptability`.
    - **Likely cause:** `ListDetailPanes` (`AdaptiveFrame.kt:74–88`) uses default `ListDetailPaneScaffold` width directives without collapsing to 1 pane (or splitting top/bottom) when a separating horizontal hinge is present at `≥ 840 dp` width; `AdaptiveLayoutTest.tabletopPostureShowsOnePane` only tested `701 × 841 dp` (which is already single-pane).
    - **Smallest useful fix:** Override `PaneScaffoldDirective` in `ListDetailPanes` to use `maxHorizontalPartitions = 1` (or fold-separated vertical layout) whenever `windowPosture.isTabletop` is true regardless of width, and add an `883 × 852 dp` test case to `AdaptiveLayoutTest`.

### Minor Findings & Polish

11. **Stray 4-sentence OPML file-import notice displayed on `Add podcasts`**
    - **Targets:** Phone, Tablet, Foldable.
    - **Evidence:** `phone/probes/22-add-podcasts.png`, `tablet/probes.log`, `fold/probes.log`; `AddPodcastsScreen.kt:85` (`Hint(stringResource(R.string.opml_lifecycle))`).
    - **Check / principle:** `COPY-01` (minor) · `plain-language`, `simplicity-not-minimalism`.
    - **Smallest useful fix:** Delete line 85 from `AddPodcastsScreen.kt` (the notice already lives next to Import OPML in `SettingsScreen.kt:69`).

12. **Duplicate `"Sleep"` label in `SleepDialog` when timer is off**
    - **Targets:** Phone, Tablet, Foldable.
    - **Evidence:** `phone/player/03-f4-03-sleep.png`, `tablet/player/03-f4-03-sleep.png`, `fold/matrix.log`; `PlayerPresentation.kt:410, 442–443`.
    - **Check / principle:** `COPY-01` (minor) · `plain-language`, `craft`.
    - **Smallest useful fix:** Render `Text(sleepLabel(now, model))` only when `now.sleep != null` (or show `"Off"`).

13. **Now Playing `SeekBar` height is 44 dp (`< 48 dp`) and `ModalBottomSheet` drag handle width is 32 dp**
    - **Targets:** Phone, Tablet, Foldable.
    - **Evidence:** `controls.csv` (`SeekBar` `Position` `43.9–44.2 dp` height across all 3 targets; `Drag handle` `32.0 × 48.0 dp`); `PlayerPresentation.kt:358`.
    - **Check / principle:** Android `L3` · `accessibility`.
    - **Smallest useful fix:** Add `.heightIn(min = 48.dp)` to `Slider` in `ChapterSeek` and ensure the sheet drag handle touch box is at least `48 × 48 dp`.

14. **Listening stats chart Y-axis prints uneven ticks (`0`, `1`, `3`) when max is 3 minutes**
    - **Targets:** Phone, Tablet, Foldable.
    - **Evidence:** `phone/editing/03-listening.png`; `ListeningStatsScreen.kt:94–96` (`(max / 120).toLong()` integer-truncates `1.5` to `1`, and `Time listened` shows `2 minutes` while the bar reaches `3`).
    - **Check / principle:** `Clarity` · `plain-language`, `craft`.
    - **Smallest useful fix:** Round `chartMaximum` up to an even minute count (`2`, `4`, `6`, ...) so the midpoint tick is always exact (`0, 2, 4`) and matches the visual bar height.

15. **Mixed `Device` / `device` capitalization, `1.0×` Speed label color split, redundant Episode overflow `Download`, and missing `Space`/`Esc` hardware shortcuts**
    - **Targets:** Phone, Tablet, Foldable (`Space`/`Esc` most consequential on Tablet/Fold).
    - **Evidence:** `setup/01-welcome.png` (`Start on this device` vs `your other Devices`), `player/02-f4-02-expanded.png` (`PlayerPresentation.kt:252`: `labelColor = onSurfaceVariant` only on Speed), `dark/23-f2-04-more.png` (`Download` duplicated in overflow), `MainActivity.kt:78–92` (no `Space` play/pause or `Esc` dismiss).
    - **Check / principle:** `COPY-01` (minor), `B4` · `craft`, `keyboard-efficiency`.
    - **Smallest useful fix:** Standardize `Device`/`device` casing in `strings.xml`, remove the `onSurfaceVariant` override on Speed in `PlayerPresentation.kt:252`, drop duplicate `Download` from `EpisodeOverflow` (or keep it only when primary grid is absent), and add `Space` (play/pause outside text fields) and `Esc` (clear selection / collapse sheet) in `MainActivity`.

---

## 7. Highest-Impact Design Opportunity per Target

*(All proposals respect the owner's three destinations, View terminology, PodList blue `#2b50c8`, and artwork-led players without visible podcast or Episode names.)*

1. **Android Phone — Make compact-height landscape truly usable without losing the portrait calm**
   - **Opportunity:** Today, rotating the Pixel 7 turns an 8.3-grade portrait app into a crushed 2-pane layout (`"Librar\ny"`, hidden Episodes, hidden `New Playlist` form behind IME, and Now Playing secondary actions scrolled out of sight). Keeping `ListDetailPanes` single-pane whenever height is Compact (`< 480 dp`), moving the navigation bar to a compact side rail or hiding the mini player while the IME is open, and tightening landscape Now Playing vertical spacing would make landscape feel as deliberate as portrait.
   - **What a better side-by-side result demonstrates:** Rotating `Deep Field` or `New Playlist` keeps the full `"Library"` title on one line, shows 2–3 full Episode rows immediately, keeps the `Name` field + `Create Playlist` button cleanly visible above the keyboard, and keeps `1.0×` / `Sleep` / `Episode` / `Entries` visible in landscape Now Playing.

2. **Android Tablet — Finish the large-screen rail frame, bounded proportions, and pointer/keyboard parity**
   - **Opportunity:** Tablet already has the right 2-pane bones and working freeform resizing, so four targeted fixes jump it straight from Competent (6.7) to strong Strong (~8.0+): (a) give the Mini Player proper bottom `navigationBars` inset clearance and group its 5 controls into a centered `560 dp` cluster instead of stretching 1200 dp edge-to-edge; (b) keep the `NavigationRail` anchored during selection/`New View` and widen/scale rail labels cleanly at 200%; (c) bound fields/buttons (`560 dp` max, `220 dp` for numeric Sleep duration) and preserve `SIDE-04` parent highlight on Episode detail; (d) add secondary-click Episode context menus + working `Ctrl+A` / `Space` / `Esc`.
   - **What a better side-by-side result demonstrates:** Every rail screen shows a compact, centered Mini Player floating cleanly above the gesture pill; right-clicking any Episode opens an anchored action menu; long-pressing an Episode never jerks the screen 80 dp left; opening an Episode keeps `Deep Field` highlighted in the left column; and 200% text stays cleanly inside the rail.

3. **Android Foldable — Complete hinge-aware layout on tabletop browsing and eliminate rail-mode regressions**
   - **Opportunity:** Foldable already shines in `B7`/`B8` continuity and hinge-aware Now Playing. Closing its shared rail defects (Mini Player gesture-bar inset, stationary rail in selection/`New View`, 200% rail label fit, `SIDE-04` Episode highlight, right-click + `Ctrl+A`) **plus** making `ListDetailPanes` collapse cleanly on separating horizontal hinges (`tabletop`) at `≥ 840 dp` width would turn Foldable into PodList's showcase adaptive surface.
   - **What a better side-by-side result demonstrates:** Half-folding Pixel 9 Pro Fold horizontally into tabletop while browsing `Deep Field` keeps content off the horizontal hinge instead of straddling Episode rows across it; opening/closing across cover, flat, book, and tabletop never collides with the gesture handle or jumps the rail; and artwork-led playback remains visually unmistakable even with fallback artwork (e.g., adding subtle distinct geometric motifs or per-show color-blind-safe patterns inside generated initials tiles while keeping zero visible text names per owner choice).
