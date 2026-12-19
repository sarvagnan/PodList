# PodList Android UI Grade — Round 35 (Independent Review)

## 1. Calibration & Disclosure

- **Prior score exposure:** None. No other round-35 reviews, past PodList grades, issue records, git history, or `experiment/` / `variant-probe.log` artifacts were read. Startup memory was ignored.
- **Calibration scores** (formed after inspecting the two reference screenshots before opening any PodList files or images, against `/Users/sarvagnan/Documents/UI_Guidelines` commit `05ce726`):

| Visual Category | Things 02 (`02-project-headings.png`) | BBEdit 30 (`30-settings-menus-and-shortcuts.png`) |
|---|---:|---:|
| 1. Typography | **9.0** | **8.2** |
| 2. Hierarchy | **9.2** | **8.1** |
| 3. Spacing & density | **9.0** | **8.5** |
| 4. Color & contrast | **8.1** | **8.3** |
| 5. Iconography | **8.5** | **6.9** |
| 6. Consistency & polish | **8.8** | **8.0** |
| 7. Clarity | **8.9** | **8.4** |
| *7-category mean (reference)* | *8.79* | *8.06* |

Calibration files inspected:
- [`02-project-headings.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png)
- [`30-settings-menus-and-shortcuts.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png)

---

## 2. Frame, Posture, Era & Evidence Scope

### Frame (all 7 lines)
1. **Product & targets:** PodList Android (`app.podlist`, debug APK `0.1.0`, SHA-256 `017ff40aa135f4832d078a6f76f78361e308b5a11ef414a86c03772cf639e911`) graded independently across **three targets**:
   - **Android phone** — Pixel 7 emulator (`1080×2400 @ 420 dpi`, `411×914 dp`, status bar `51.8 dp`).
   - **Android tablet** — Pixel Tablet emulator (`2560×1600 @ 320 dpi`, `1280×800 dp` landscape / `800×1280 dp` portrait / `388×690 dp` freeform, status bar `24.0 dp`).
   - **Android foldable** — Pixel 9 Pro Fold emulator (inner `2076×2152 @ 390 dpi` = `852×883 dp`, status bar `55.8 dp`; cover `1080×2424 @ 390 dpi` = `443×994 dp`; flat, book, tabletop, and closed postures).
2. **Primary user & audience:** Regular podcast listeners managing multiple shows, custom filtered **Views**, and explicit ordered **Playlists** (local-only or synced with a self-hosted PodList server).
3. **Primary tasks:** Curate and reorder Entries in Playlists, play/scrub/sleep/switch audio from mini and expanded Now Playing, browse Subscriptions and Views to add or play Episodes, search Episodes/Library, and create/edit Playlists and Views without losing drafts or playback continuity.
4. **Posture:** Calm, content-first personal listening and library organizer (closer to Things' clarity than a dense IDE, while supporting desktop-class keyboard shortcuts, Undo/Redo, and pointer menus on large screens).
5. **Era & stack:** Android 16 (API 36 emulators) / Android 17 (API 37 APKsim), compile SDK `37.2`, target SDK `37`, min SDK `34`, Jetpack Compose BOM `2026.09.00`, Material 3 `1.4.0`, Media3 `ExoPlayer` / `MediaLibraryService`, `WindowInfoTracker` posture adaptation.
6. **Owner-fixed product decisions (respected, not penalized as wrong choices; effects and accessibility costs still scored):**
   - Three top-level destinations: **Views · Playlists · Library**.
   - **View** terminology for saved filters (`Views`, `Entries`, `Episodes`, `Playlists`, `Subscriptions`).
   - Fixed PodList blue (`#2b50c8` light / `#b8c4ff` dark) rather than Android Dynamic Color wallpaper tinting.
   - Artwork-led mini and expanded players without visible podcast or Episode names on the player surface itself.
7. **Artifact scope & constraints:** Frozen source snapshot under [`frozen/`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen) and original-build evidence under [`android-35/`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35) (no live device runs, no builds, no `experiment/` or `variant-probe.log`).

### Evidence Integrity, Inspection Count & Tree-Only Disclosure
- **APKsim validation (`comparison.tsv`):** All 93 layout anchors across Phone, Tablet, and Foldable match between emulator reference and APKsim within **`<= 0.41 dp`** (`0.0 dp`, `0.381 dp`, `0.41 dp` — far below the `2.0 dp` threshold). APKsim `visual` frames (`177` pairs = `59 × 3`) are therefore valid evidence for settled 100% light/dark layout and copy, while all behavioral, focus, 200% large-text, high-contrast, posture, lifecycle, and fallback judgments rely strictly on emulator captures (`622` pairs), logs, and frozen source.
- **Direct visual inspection:** **81 unique PodList PNG screenshots** (plus **2 calibration PNGs** = **83 images total**) were opened and visually inspected across every target, appearance, posture, fallback state, and diagnostic.
- **Programmatic & tree-only reliance disclosed:**
  - All `622` emulator accessibility XML trees were programmatically audited for `AX-01` (unnamed clickable controls), `48×48 dp` minimum touch targets, `TYPE-08` typographic punctuation, and `FLOW-01` core-element anchor stability (`175` settled captures across `light`, `player`, `dark`, `large`).
  - Pure-Python PNG pixel sampling verified exact WCAG contrast ratios across Light, Dark, Light High Contrast, Fallback artwork tiles, Error/Snackbar surfaces, and non-text UI controls (`OutlinedTextField` borders, unchecked `Switch`, expanded `Slider` track, `PodListOutlinedButton` Sleep preset borders, `PlaybackProgressLine`, Nav Bar icons/labels, Listening Stats chart).
  - Flows not backed by direct PNG inspection of every single intermediate frame (e.g., mid-scroll, intermediate `dark`/`large` steps matching `matrix.log`) rely on verified XML trees + logs alongside directly inspected start/key/end frames.
- **Distinction maintained throughout:**
  - **Defects** — measured failures against `core-checklist.md` or `platform-fit.md` (e.g., Sleep preset button borders at `1.55:1` / `1.84:1`; non-clickable blue labels in action slots; 200% Navigation Rail edge-flush crowding and 4 dp tablet clock proximity).
  - **Implementation risks (code-level)** — patterns observed in frozen Kotlin source that did not fail in captured runs but carry real runtime risk (e.g., `TextFieldValue` mutation during composition in `ServerScreen.kt:39–41` and `FormDraftState.kt:111–125`; `configChanges="uiMode"` without `keyboard|keyboardHidden|navigation` in `AndroidManifest.xml:25`).
  - **Design preferences / owner tradeoffs** — e.g., artwork-led player omitting visible titles (owner-fixed; its sighted-identification cost is scored under Clarity), `640 dp` left-aligned detail cap on 1280 dp tablet leaving right-side whitespace.
  - **Evidence gaps (N/O)** — unobserved behaviors marked `N/O` rather than guessed (live TalkBack audio/gestures, physical performance/hitch timing `RESP-01`/`RESP-02`/`FOOT-02`, Reduce Motion `APPEAR-05`, Dark High Contrast, live drag frames `DRAG-05`/`DRAG-06`, live long-running downloads `CTRL-08`, connected displays `B6`, physical hinge feel, cursor shapes `PTR-03`, `KEY-07` PageUp/Down scrolling, `EDIT-02`/`EDIT-05` clipboard ops, `LIST-05` relaunch disclosure persistence, live lock-screen/Android Auto rendering).

<details>
<summary>Exact list of 81 unique PodList PNGs visually inspected (plus 2 calibration PNGs)</summary>

- **Phone APKsim visual (13):** `sim/phone/setup/01-welcome.png`, `02-server.png`, `03-first.png`; `sim/phone/light/11-queue.png`, `15-expanded.png`, `16-sleep.png`, `31-podcast.png`, `32-episode.png`, `36-add.png`, `41-view.png`, `50-settings.png`; `sim/phone/dark/11-queue.png`, `15-expanded.png`.
- **Phone emulator (29):** `phone/large/02-f4-02-expanded.png`, `22-f2-03-episode.png`, `33-settings.png`; `phone/dark/21-f2-02-podcast.png`, `21a-search-tapped.png`; `phone/behaviour/03-rotated.png`, `07-rotated.png`; `phone/editing/03-listening.png`, `06-new-view.png`, `11-f5-02-query.png`, `24-f6-03-rotated.png`; `phone/probes/02-f7-02-selected.png`, `09-f8-03-timeline.png`, `20a-guide-large.png`, `20b-hide.png`; `phone/feedback/01-duplicate.png`, `03-enter.png`, `04-undo.png`, `04c-after-snackbar.png`, `06-normal.png`, `07-contrast-requested.png`, `12-dark-next.png`, `17-shortcuts.png`; `supplement/phone/18-toolbar.png`; `fallback/phone/1-expanded.png`, `2-expanded.png`, `2b-error.png`, `10-queue.png`, `11-switch.png`.
- **Tablet APKsim visual (6):** `sim/tablet/setup/03-first.png`; `sim/tablet/light/11-queue.png`, `15-expanded.png`, `31-podcast.png`, `32-episode.png`; `sim/tablet/dark/11-queue.png`.
- **Tablet emulator (12):** `tablet/light/00-start.png`; `tablet/dark/33-settings.png`; `tablet/large/02-f4-02-expanded.png`, `21-f2-02-podcast.png`; `tablet/behaviour/11-hover.png`, `11-right.png`; `tablet/feedback/04c-after-snackbar.png`; `tablet/probes/11-window-request.png`, `20-local-start.png`; `supplement/tablet/19-redone.png`; `fallback/tablet/2b-error.png`, `10-queue.png`.
- **Foldable APKsim visual (3):** `sim/fold/setup/03-first.png`; `sim/fold/light/11-queue.png`, `15-expanded.png`.
- **Foldable emulator & diagnostics (18):** `diagnostics/fold-block.png`, `diagnostics/out/setup/02-server.png`; `fold/dark/10-f1-01-playlists.png`; `fold/large/02-f4-02-expanded.png`, `21-f2-02-podcast.png`; `fold/behaviour/03-0-book.png`, `03-1-tabletop.png`, `03-2-closed.png`, `07-0-book.png`, `07-2-closed.png`, `11-right.png`; `fold/probes/05a-tabletop.png`, `05b-tabletop-scrolled.png`, `11a-cover-dark.png`, `11b-cover-large.png`, `14-cover-search.png`, `15-cover-query.png`; `fallback/fold/16-entries.png`.
- **Total verified unique PodList PNGs:** `13 + 29 + 6 + 12 + 3 + 18 = 81`.

</details>

---

## 3. Flows, Measurements & Cross-Screen Inventory

### Key Flows Exercised & Verified
- **F1–F4 (Playlists, Library/Podcast/Episode, Views, Mini & Expanded Player):** Verified in Light, Dark, and 200% Large across all three targets (`light.log`, `matrix.log`), plus `fallback` (no-cover server tiles + HTTP 503 sync error recovery in `fallback/*/fallback.log`). Note: the test fixture serves one silent `37:20` MP3 (`input/fixture.py`), so playing an episode updates feed duration (`25:34` → `37:20`) per [`android.md`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/docs/design/android.md); this is intentional duration reconciliation + fixture artifact, not a bug.
- **F5–F8 (Search, Draft/Rotation/Fold Continuity, Multi-select, Listening Timeline/Rewind & Stats):** Verified in `editing/`, `probes/`, and `extra.log`. On `Add podcasts` at 200% (`phone/probes/20e..20g`), first `Back` dismisses the visible IME and second `Back` returns to Views (standard Android IME dismissal).
- **F9 Process Death vs. F6 Background Continuity (`lifecycle.log` vs. `extra.log`):**
  - `lifecycle.log` proves **genuine process death** and draft restoration (`"Outdoors"`) on all three targets: Phone PID `12025 → none → 12250`, Tablet `12318 → none → 12530`, Fold `16843 → none → 17076`.
  - `extra.log` (F6) keeps the same process alive (`after kill <pid>`), so F6 validates background/reopen and rotation/posture continuity, not process kill.
- **F10 Feedback, Undo/Redo, High Contrast & Shortcuts (`feedback.log`, `supplement/`):** Duplicate Playlist inline validation (`01-duplicate.png`), `Created Playlist “Outdoors”` + `Undo` (`03-enter.png`), `Moved Playlist “Outdoors” to Trash` + `Redo` (`04-undo.png`), toolbar `Redo` appearance after snackbar expiry (`04c-after-snackbar.png`), toolbar Redo execution (`supplement/tablet/19-redone.png`), Light High Contrast (`07-contrast-requested.png`), and Keyboard shortcuts reference (`17-shortcuts.png`).
- **Diagnostics (`diagnostics/fold-block.xml` vs. `original-probe.log` / `fold-original-probe.log`):** The initial Fold setup capture recorded `htttp://10.0.2` from single-command `adb input text` under SwiftShader load; subsequent 10/10 rapid-key and 10/10 paste probes on the same APK succeeded with zero corruption (`diagnostics/out/setup/02-server.png` renders cleanly). This separates harness injection from observed typing behavior, while the underlying `TextFieldValue` composition-phase sync in [`ServerScreen.kt:39-41`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/ServerScreen.kt#L39-L41) and [`FormDraftState.kt:111-125`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/FormDraftState.kt#L111-L125) remains a concrete implementation risk.
- **Instrumented & JVM Test Verification:** `UiStabilityTest` (5 tests) + `SheetFeedbackTest` (1 test) passed `6/6` on Phone (`tests.txt`), Tablet (`tablet/tests.txt`), and Fold (`fold/tests.txt`); [`AdaptiveLayoutTest.kt`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/test/kotlin/app/podlist/AdaptiveLayoutTest.kt) and `UiPerfReviewFixesTest` pass with substantive geometry/focus/posture assertions.

### Quantitative Measurements

#### A. Pixel-Sampled Contrast Ratios (WCAG 2.1 AA: text >= 4.5:1, non-text UI >= 3.0:1)

| Element / Surface | Light Mode (px hex → ratio) | Dark Mode (px hex → ratio) | Verdict |
|---|---|---|---|
| Primary body/title text on surface | `#1b1b21` / `#faf8ff` → **16.27:1** | `#e4e1e9` / `#121318` → **14.35:1** | Pass |
| Secondary metadata (`onSurfaceVariant`) | `#46464f` / `#faf8ff` → **8.86:1** | `#c7c5d0` / `#121318` → **10.89:1** | Pass |
| PodList blue text (`primary`) on surface / selected row | `#2b50c8` / `#faf8ff` → **6.46:1** (`#efeffc` → **5.97:1**) | `#b8c4ff` / `#121318` → **10.93:1** (`#2a2d3a` → **10.02:1**) | Pass |
| Primary filled button (`Resume` / `Play`) | `#ffffff` / `#2b50c8` → **6.81:1** | `#002781` / `#b8c4ff` → **7.70:1** | Pass |
| Error text (`isError` inline validation) | `#ba1a1a` / `#faf8ff` → **6.13:1** | — (token `#ffb4ab` on `#121318` > 10:1) | Pass |
| High Contrast mode (`07-contrast-requested.png`) | Primary `#002781` (**12.40:1**), secondary `#1b1b21` (**16.27:1**), focus **10.25–12.40:1** | Code `#e0e5ff` (unobserved live) | Pass (Light) / N/O (Dark) |
| Fallback no-cover artwork tiles (`fallback/phone/1-expanded.png`) | `DF` `#ffffff`/`#274baa` **7.86:1**; `MH` `#ffffff`/`#7a4a00` **7.54:1** | Same tile fills (**7.54–7.86:1**) | Pass |
| Unfocused `OutlinedTextField` border (`31-f2-02-podcast` / `21-f2-02-podcast`) | `#777680` / `#faf8ff` → **4.25:1** | `#918f9a` / `#121318` → **5.83:1** | Pass |
| Unchecked `Volume boost` Switch outline/thumb (`50-settings` / `33-settings`) | `#777680` / `#faf8ff` → **4.25:1** | `#918f9a` / `#121318` → **5.83:1** | Pass |
| Expanded `Position` Slider inactive track (`02-f4-02-expanded`) | `#777680` / `#f4f3fc` → **4.07:1** | `#918f9a` / `#1a1b23` → **5.39:1** | Pass |
| Nav Bar unselected label & icon (`11-f1-02-queue` / `10-f1-01-playlists`) | Label `#46464f` (**8.06:1**), icon `#1b1b21` (**14.79:1**) on `#efedf7` | Label `#c7c5d0` (**9.63:1**), icon `#e4e1e9` (**12.69:1**) on `#1e1f27` | Pass |
| Keyboard focus outlines (`focus-measurements.log` + pixel check) | **5.55–10.87:1** (2 dp ring) | **10.02–10.87:1** (2 dp ring) | Pass |
| Listening Stats chart bars (`phone/editing/03-listening.png`) | Selected `#2b50c8` (**6.46:1**); unselected `0.72f` alpha → `#657fd7` (**~3.68:1**) | Code `primary` / `0.72f` alpha (>3:1) | Pass |
| `PlaybackProgressLine` remaining track (1 dp solid interior) | `#777680` / `#faf8ff` **4.25:1**; selected `#666672` / `#efeffc` **4.02–4.39:1** *(1 dp AA edge drops to ~1.32–3.14:1; explains `measure.py`'s `1.32` artifact)* | `#918f9a` / `#121318` **5.83:1** | Pass (solid; thin-AA polish note) |
| **Sleep sheet preset button borders (`15 min`…`End of Episode`)** (`03-f4-03-sleep.png`) | **`#c7c5d0` / `#f4f3fc` → 1.55:1** (`outlineVariant`) | **`#46464f` / `#1a1b23` → 1.84:1** (`outlineVariant`) | **Fail (minor — isolated)** |

#### B. Layout, Stability & Tree Audits
- **Accessibility & touch targets (all 622 emulator XMLs):** `0` unclipped unnamed clickable controls; `0` unclipped controls below `48×48 dp` (all raw `<48 dp` hits were partially scrolled rows clipped at viewport/IME boundaries).
- **Typographic punctuation (all 622 emulator XMLs):** `0` straight quotes/apostrophes, triple periods, or hyphen-ranges in app UI strings.
- **`FLOW-01` core-element stability (`175` settled emulator captures across `light`, `player`, `dark`, `large` on all 3 targets):** `0` nav bar/rail or mini-player anchor drifts `> 2.0 dp` (every settled anchor held within `0.0 dp`).
- **Navigation Rail geometry on Tablet & Foldable (100% vs. 200% font scale):**
  - Tablet 100% (`tablet/light/11-f1-02-queue.xml`, `2.0 px/dp`): `Views` `dp=(0.0, 28.0, 80.0, 88.0)` — sits only **`4.0 dp`** below the `24.0 dp` status bar clock (`12:24`/`12:30`), visually grazing it (`tablet/light/00-start.png`, `tablet/dark/33-settings.png`).
  - Tablet 200% (`tablet/large/02-f4-02-expanded.xml`): `Playlists` `dp=(0.0, 109.5, 110.0, 187.0)` — `0.0 dp` left margin from screen edge and right edge flush against content pane; `Views` still at `y = 28.0 dp` (`4.0 dp` below clock).
  - Fold 100% (`fold/light/11-f1-02-queue.xml`, `2.4375 px/dp`): `Views` `dp=(0.0, 59.9, 80.0, 120.2)` — `55.8 dp` status bar gives clean clearance.
  - Fold 200% (`fold/large/02-f4-02-expanded.xml`): `Playlists` `dp=(0.0, 141.5, 109.9, 219.1)` — same `0.0 dp` horizontal edge-flush crowding against screen edge and content pane.

### Cross-Screen Inventory & Mismatches

| Pattern | Observed Implementation Across Screens | Consistency / Mismatches |
|---|---|---|
| **Success & Undo snackbars** | Floating bottom snackbar above mini player / bottom bar (`Created Playlist “Outdoors”` + `Undo`; `Moved Playlist “Outdoors” to Trash` + `Redo`), followed by toolbar Undo/Redo icon on expiry (`03-enter`, `04-undo`, `04c-after-snackbar`, `19-redone`). Inside modal sheets, `FeedbackSheet` keeps snackbars inside sheet bounds (`SheetFeedbackTest`). | Consistent across all 3 targets; zero layout shift. |
| **Sync / network errors** | Floating bottom snackbar (`The server couldn’t sync. Showing local data.` + `Try again` in `fallback/phone/2b-error.png`, `fallback/tablet/2b-error.png`). | Consistent, calm, non-shifting. |
| **Inline validation errors** | Red `OutlinedTextField` border + `InlineError` supporting text directly beneath field (`There’s already a Playlist called “Default”.` in `phone/feedback/01-duplicate.png`); `PlaylistNameFeedback` reserves 1 line height. | Consistent across New Playlist, Rename, View Editor, Add Sheet. |
| **Empty states** | Plain sentence + tonal CTA (`New this week · No matches` + `Edit this View`; `This Playlist has no Entries yet.` + `Find Episodes`; `No History yet…` + `Show Entries`; `No Subscriptions yet…` + `Add podcasts`; `No Episodes match this Search…` + `Clear search`). | Consistent pattern; one micro-mismatch: `"clear Search."` directly above `"Clear search"` (`strings.xml:397,414`, `fold/probes/15-cover-query.png`). |
| **Bordered secondary buttons** | `ContentActionButton` (`EditorComponents.kt:96`) explicitly uses `outline` (`4.25:1` / `5.83:1`) on Add Podcasts, Bring Over, Listening Stats, Delete View/Playlist, Rename, Mark All Played. | **Mismatch:** Sleep sheet preset buttons (`PlayerPresentation.kt:596`) call `PodListOutlinedButton` directly (`ButtonControls.kt:60`), inheriting M3 default `outlineVariant` (`1.55:1` light / `1.84:1` dark). |
| **Interactive PodList blue (`primary`)** | Used for clickable text buttons (`Edit this View`, `Show podcast details`, `Switch Playlist`, `Make active`, `Save as a View`, `Discard draft`, `Play`/`Resume` in playlist rows). | **Mismatch:** Non-clickable informational labels `"Active Playlist"` in Episode Detail's trailing action slot (`PodListScreens.kt:891`, `sim/*/light/32-episode.png`) and `"Switch and play"` dropdown heading (`PlayerPresentation.kt:679-680`, `fallback/phone/11-switch.png`) use the exact same `primary` blue, creating false clickable affordances. |
| **Text field state architecture** | `PodcastPageScreen.kt:254` uses modern Compose `TextFieldState`. | **Mismatch (code risk):** `ServerScreen.kt:39-41` and `FormDraftState.kt:111-125` (`rememberDraftFieldValue` used in ViewEditor, NewPlaylist, Rename, AddSheet, NumberField) use legacy `TextFieldValue` with composition-phase overwrite. |

---

## 4. Core Checklist Audit & Android Platform-Fit Signals

> **Note on checklist count:** `BRIEF.md` references 79 core checklist IDs; the local [`UI_Guidelines/guidelines/core-checklist.md`](/Users/sarvagnan/Documents/UI_Guidelines/guidelines/core-checklist.md) (`05ce726`) contains **81 IDs** (the 79 plus `RESP-02` [added 2026-11-15, **N/O**] and `COPY-05` [added 2026-11-17, **N/A**]). All 81 IDs are accounted for below, and coverage is reported on both the full 81-ID set and the 79-ID subset.

### Coverage Summary

| Target | Pass | Fail (Severity) | N/O | N/A | Coverage (81-ID set) | Coverage (79-ID subset) | Active Rubric Caps |
|---|---:|---|---:|---:|---:|---:|---|
| **Android Phone** | 61 | **2** (`APPEAR-04` minor, `APPEAR-10` minor) | 12 | 6 | **63 / 75 (84.0%)** | 63 / 74 (85.1%) | None (no blocker/major fails; stability caps Cons. & polish at Strong ≤ 8.9) |
| **Android Tablet** | 62 | **2** (`APPEAR-04` minor, `APPEAR-10` minor) | 12 | 5 | **64 / 76 (84.2%)** | 64 / 75 (85.3%) | None (no blocker/major fails; stability caps Cons. & polish at Strong ≤ 8.9) |
| **Android Foldable** | 62 | **2** (`APPEAR-04` minor, `APPEAR-10` minor) | 12 | 5 | **64 / 76 (84.2%)** | 64 / 75 (85.3%) | None (no blocker/major fails; stability caps Cons. & polish at Strong ≤ 8.9) |

### Full 81-ID Core Checklist Verdicts (Phone baseline + explicit Tablet/Foldable diffs)

| Group | IDs & Verdicts (Phone) | Tablet / Foldable Diffs & Evidence Notes |
|---|---|---|
| **Flow stability (7)** | **Pass (7):** `FLOW-01`, `FLOW-02`, `FLOW-03`, `FLOW-04`, `FLOW-05`, `FLOW-06`, `FLOW-07` | **Same on Tablet & Foldable.** `FLOW-01`: 0 shifts > 2 dp across 175 settled captures + `UiStabilityTest` 6/6. `FLOW-03`: 10/10 rapid-key & paste probes pass (`original-probe.log`, `fold-original-probe.log`), code-level `TextFieldValue` composition risk flagged separately. |
| **Keyboard (5)** | **Pass (4):** `KEY-01`, `KEY-04`, `KEY-06`, `KEY-08` · **N/O (1):** `KEY-07` | **Same on Tablet & Foldable.** Visible 2 dp focus rings (`5.55–10.87:1`), working shortcuts (`Ctrl+F/P/A/Z/Shift+Z`) & Help reference (`17-shortcuts.png`). `KEY-07` (PageUp/PageDown/Home/End/Space scrolling) was not exercised. |
| **Alerts, sheets, panels & popovers (7)** | **Pass (7):** `DLG-01`, `DLG-02`, `DLG-03`, `DLG-04`, `DLG-05`, `DLG-07`, `DLG-09` | **Same on Tablet & Foldable.** Undo snackbars replace routine confirmations; `Esc`/`Back` cancel cleanly; destructive actions styled in `error` never default; popups anchor to trigger/pointer (`11-right.png`, `11-switch.png`). |
| **Controls (7)** | **Pass (5):** `CTRL-03`, `CTRL-04`, `CTRL-05`, `CTRL-06`, `CTRL-07` · **N/O (1):** `CTRL-08` · **N/A (1):** `CTRL-02` | **Same on Tablet & Foldable.** Persistent floating labels, locale-aware durations/dates, inline errors, scoped search (`Search Episodes` vs `Search the Library`). `CTRL-02`: no nested checkbox hierarchies. `CTRL-08`: no live >1 s/>10 s download progress & cancel captured. |
| **Lists, tables & outlines (7)** | **Pass (5):** `LIST-01`, `LIST-02`, `LIST-03`, `LIST-06`, `LIST-07` · **N/O (1):** `LIST-05` · **N/A (1):** `LIST-04` | **Same on Tablet & Foldable.** Android single-column lists + flat 2-col stats table; sort via View Editor sheet; active rows/options clearly marked. `LIST-04`: no dense multi-column data tables. `LIST-05`: disclosure persistence across relaunch not verified. |
| **Documents & data safety (4)** | **Pass (4):** `DATA-01`, `DATA-04`, `DATA-05`, `DATA-06` | **Same on Tablet & Foldable.** `DATA-01` verified via genuine F9 process death (`lifecycle.log` PIDs killed & `"Outdoors"` restored); `DATA-04`/`05` via snackbar + toolbar + keyboard Undo/Redo (`04-undo`, `04c`, `19-redone`). |
| **Drag & drop (4)** | **Pass (2):** `DRAG-01`, `DRAG-03` · **N/O (2):** `DRAG-05`, `DRAG-06` | **Same on Tablet & Foldable.** Drag handles + `Move up`/`Move down` command equivalents + undoable reorder (`EntryDragging.kt`). Live mid-drag visuals (`DRAG-05`) and long-list drag autoscroll (`DRAG-06`) not captured. |
| **Pointer & context menus (2)** | **Pass (1):** `PTR-04` · **N/O (1):** `PTR-03` | **Same on Tablet & Foldable.** Tooltips verified on focus (`04-undo`, `04c-after-snackbar`); Tablet/Fold hover & right-click verified (`11-hover`, `11-right`), but pointer cursor shape changes (`PTR-03`) are not captured in screencaps. |
| **Appearance (6)** | **Pass (3):** `APPEAR-03`, `APPEAR-09`, `APPEAR-11` · **Fail (2 minor):** `APPEAR-04` *(minor)*, `APPEAR-10` *(minor)* · **N/O (1):** `APPEAR-05` | **Same on Tablet & Foldable.** `APPEAR-03`: Light, Dark, and Light High Contrast verified (Dark High Contrast N/O). `APPEAR-04` *(minor)*: isolated Sleep sheet `PodListOutlinedButton` border `1.55:1` light / `1.84:1` dark (all text & recurring non-text controls pass). `APPEAR-10` *(minor)*: non-clickable `"Active Playlist"` & `"Switch and play"` styled in interactive `primary` blue. `APPEAR-05`: Reduce Motion not tested. |
| **Typography & sizing (6)** | **Pass (6):** `TYPE-02`, `TYPE-03`, `TYPE-05`, `TYPE-06`, `TYPE-07`, `TYPE-08` | **Same on Tablet & Foldable** (200% Navigation Rail `"Playlists"` has `0 dp` horizontal edge margin on Tablet/Fold, but all glyphs render unclipped without overlapping adjacent panes, so `TYPE-05` passes and the tightness is penalized under Spacing & density / Platform fit). |
| **Writing & copy (5)** | **Pass (4):** `COPY-01`, `COPY-02`, `COPY-03`, `COPY-04` · **N/A (1):** `COPY-05` | **Same on Tablet & Foldable.** One minor isolated slip (`"clear Search."` above `"Clear search"` at `strings.xml:397,414`) noted without failing `COPY-04`. `COPY-05`: no generative AI features. |
| **Accessibility (4)** | **Pass (4):** `AX-01`, `AX-02`, `AX-04`, `AX-05` | **Same on Tablet & Foldable.** `AX-01`: 0 unclipped unnamed controls across 622 XMLs (live TalkBack audio/gestures remain an evidence gap). `AX-02`/`04`/`05`: multi-signal status, non-gesture equivalents, ≥ 48 dp targets, explicit transport controls. |
| **Launch, onboarding, help, permissions & accounts (7)** | **Pass (6):** `START-01`, `START-02`, `START-03`, `START-04`, `START-05`, `START-06` · **N/A (1):** `START-07` | **Same on Tablet & Foldable.** No launch permission prompt; `IncomingContent.kt:30-47` & `strings.xml:520,561` show brief complete pre-prompt for `POST_NOTIFICATIONS` on first download (code-verified, unexercised live); local-only start requires no account (`START-07` N/A). |
| **Edit commands (2)** | **N/O (2):** `EDIT-02`, `EDIT-05` | **Same on Tablet & Foldable.** Paste (`original-probe.log`) and list `Ctrl+A` (`probes.log`) worked, and `SelectionContainer` + Share exist, but Cut/Copy/Delete clipboard preservation & pasteboard representations were not exercised. |
| **Windows (1)** | **Pass (1):** `WIN-03` | **Same on Tablet & Foldable.** Verified across portrait/landscape phone, portrait/landscape/freeform `388×690 dp` tablet, and flat/book/tabletop/cover foldable + 200% font scale. |
| **Toolbars (1)** | **Pass (1):** `TOOL-06` | **Same on Tablet & Foldable.** Contextual selection bar and IME-hidden compact bottom bar always return reliably. |
| **Sidebars & split views (2)** | **N/A (2):** `SIDE-03`, `SIDE-04` *(Phone single-pane)* | **Tablet & Foldable diff:** `SIDE-03` **N/A** (no user-collapsible sidebar toggle); `SIDE-04` **Pass** (persistent two-pane active selection tint + 4 dp `primary` bar in `11-hover.png`, `19-redone.png`, `10-f1-01-playlists.png`). |
| **Settings (1)** | **Pass (1):** `SET-01` | **Same on Tablet & Foldable.** Clean split between app-wide Settings, per-podcast settings, per-playlist settings, and live player controls. |
| **Responsiveness (3)** | **N/O (3):** `RESP-01`, `RESP-02`, `FOOT-02` | **Same on Tablet & Foldable.** No 5-run timed latency or frame-hitch profiling on physical target hardware (emulators ran SwiftShader). |

### Android Platform-Fit Signals (`platform-fit.md § Android`)

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| **L1** Material 3 surfaces, type, icons, edge-to-edge, Dynamic Color | **Adapted** | **Adapted** | **Adapted** | Authentic M3 `1.4.0` surfaces, Roboto, tonal layers, edge-to-edge; fixed PodList blue `#2b50c8` (owner-fixed) instead of Dynamic Color. |
| **L2** Navigation grammar (3-item bar → rail) | **Native** | **Native** | **Native** | Portrait `NavigationBar` → landscape `NavigationRail` on Phone; rail → compact bar in `388×690 dp` freeform on Tablet; rail on flat/book → upper-pane tabletop rail → cover bottom bar on Foldable (`AdaptiveFrame.kt:65-110`). |
| **L3** Sizing, 48 dp targets, 200% font, High Contrast, Dark | **Native** | **Adapted** | **Adapted** | Phone reflows cleanly at 200% (`phone/large/*`) with 0 `<48 dp` controls & verified Light High Contrast. Tablet & Foldable docked to **Adapted** for `0 dp` horizontal edge margin on 200% Navigation Rail `"Playlists"` (plus `4 dp` status-bar clock proximity on Tablet). |
| **L4** Large-screen canonical layout | *N/A* | **Adapted** | **Native** | Two-pane `ListDetailPaneScaffold`, floating centered mini player, side-by-side Entries + Controls. **Native** on Foldable's balanced `852×883 dp` canvas; **Adapted** on Tablet (`1280×800 dp`) due to `640 dp` left-aligned detail cap leaving ~30% blank right expanse + tight `4 dp` rail top offset. |
| **L5** Fold-aware layout (book, tabletop, cover) | *N/A* | *N/A* | **Native** | Verified visually across Book (`03-0-book`, `07-0-book`), Tabletop (`03-1-tabletop`, `05a-tabletop`, `05b-tabletop-scrolled`), and Cover (`03-2-closed`, `07-2-closed`, `11a-cover-dark`, `11b-cover-large`, `14/15-cover-search`). |
| **B1** System Back & Predictive Back | **Native** | **Native** | **Native** | `enableOnBackInvokedCallback="true"`; Back dismisses IME, closes sheets/menus, collapses player, pops routes cleanly (live predictive-back gesture animation N/O). |
| **B2** Android system integration (Media3, Auto, intents, shortcuts) | **Native** | **Native** | **Native** | Code-verified `PlaybackService` (`MediaLibraryService`, 15s/30s `CommandButton`s), `CarBrowse`/`CarArtworkProvider`, `SEND`/`VIEW` OPML & RSS intents, `shortcuts.xml`, `onProvideKeyboardShortcuts` (live notification shade/Auto UI N/O). |
| **B3** State survival, Undo/Redo, error resilience | **Native** | **Native** | **Native** | Genuine F9 process-death restoration (`lifecycle.log`), F6 rotation/background survival, snackbar + toolbar + keyboard Undo/Redo, HTTP 503 fallback snackbar + retry. |
| **B4** Keyboard, pointer hover, right-click | *N/A* | **Native** | **Native** | Verified visually: row & button hover + 2 dp keyboard focus (`tablet/behaviour/11-hover.png`), pointer-anchored context menus (`tablet/behaviour/11-right.png`, `fold/behaviour/11-right.png`), tooltips, shortcuts (cursor shapes N/O). |
| **B5** Multi-window / freeform resize | *N/A* | **Native** | **Native** | Verified `388×690 dp` freeform compact adaptation keeping active Playlist & playback position (`tablet/probes/11-window-request.png`); Foldable adapts seamlessly across `443 dp` cover & `852 dp` inner widths (desktop caption bar N/O). |
| **B6** Connected external display / stylus | *N/A* | **N/O** | **N/O** | Not exercised in frozen evidence. |
| **B7** Posture continuity (flat ↔ book ↔ tabletop ↔ closed) | *N/A* | *N/A* | **Native** | Verified uninterrupted audio progression (`0:29 → 0:43 → 1:12 → 1:27 → 1:47`) and route retention across all 4 postures (`fold/matrix.log:73-103`). |
| **B8** Hinge-aware interaction (nothing straddles fold) | *N/A* | *N/A* | **Native** | Verified in `03-1-tabletop.png`, `05a-tabletop.png`, `05b-tabletop-scrolled.png`, and `AdaptiveLayoutTest.kt:150-181` (physical hinge feel N/O). |

---

## 5. Independent 10-Category Grades

### Summary Comparison

| Category | Android Phone | Android Tablet | Android Foldable |
|---|---:|---:|---:|
| 1. Typography | **8.5** | **8.4** | **8.4** |
| 2. Hierarchy | **8.3** | **8.0** | **8.3** |
| 3. Spacing & density | **8.4** | **7.7** | **8.1** |
| 4. Color & contrast | **8.1** | **8.1** | **8.1** |
| 5. Iconography | **8.4** | **8.4** | **8.4** |
| 6. Consistency & polish | **8.2** *(stab. 8.6 / 8.6 / 8.5)* | **8.0** *(stab. 8.5 / 8.5 / 8.3)* | **8.1** *(stab. 8.6 / 8.6 / 8.3 / 8.6)* |
| 7. Clarity | **8.0** | **8.0** | **8.0** |
| 8. Platform fit *(Looks / Behaves)* | **8.6** *(8.4 / 8.7)* | **8.4** *(7.9 / 8.6)* | **8.7** *(8.4 / 8.8)* |
| 9. Interaction & feedback | **8.3** | **8.4** | **8.4** |
| **10. Overall** *(≤ lowest + 2.0)* | **8.3** | **8.1** | **8.4** |

---

### Target A: Android Phone (Pixel 7 — `411×914 dp`)

1. **Typography — 8.5 (Strong)** · *Principles: `hierarchy`, `craft`, `accessibility`*
   - Clean Roboto scale with 3–4 clear semantic roles per screen (`sim/phone/light/11-queue.png`, `31-podcast.png`, `32-episode.png`), zero typographic punctuation defects across 622 XMLs (`TYPE-08`), comfortable measure (`TYPE-06`), and graceful 200% scaling (`phone/large/02-f4-02-expanded.png`, `22-f2-03-episode.png`, `33-settings.png`). Kept below Exemplary by dense middot metadata strings that wrap heavily at 200% and the isolated `"clear Search."` / `"Clear search"` casing slip.
2. **Hierarchy — 8.3 (Strong)** · *Principles: `content-first`, `hierarchy`, `simplicity-not-minimalism`*
   - Content leads cleanly across Views, Playlists, Library, Podcast, and Episode Detail; chrome recedes quietly; floating mini player anchors playback without competing with lists. Kept below Exemplary by the owner-fixed artwork-led player's lack of visible episode/podcast title text on the Now Playing focal surface (`sim/phone/light/15-expanded.png`) and the slightly busy `New this week · No matches` + `Latest Episodes` preview transition on Views (`sim/phone/setup/03-first.png`).
3. **Spacing & density — 8.4 (Strong)** · *Principles: `hierarchy`, `craft`, `conventions`*
   - Calm, focused density matching PodList's listening posture: consistent 16 dp horizontal margins, crisp hairline dividers, `0` unclipped `<48 dp` controls, generous expanded player spacing, and clean landscape splits (`phone/behaviour/03-rotated.png`, `editing/24-f6-03-rotated.png`). Minor nit: stacked 48 dp `EntryActions` column at 200% increases row height notably.
4. **Color & contrast — 8.1 (Strong)** · *Principles: `color-restraint`, `accessibility`, `conventions`*
   - Restrained tonal surfaces with owner-fixed PodList blue (`#2b50c8`) and wide passing contrast for all text (Light `6.0–16.3:1`, Dark `7.7–14.4:1`, verified Light High Contrast `12.4–16.3:1`), fallback cover tiles (`7.54–7.86:1`), and recurring non-text controls (`4.07–5.83:1`). Held back from mid-8s by isolated Sleep sheet `PodListOutlinedButton` borders (`1.55:1` light / `1.84:1` dark, `APPEAR-04` minor), non-clickable blue labels (`APPEAR-10` minor), unobserved Dark High Contrast, and thin 1 dp `PlaybackProgressLine` AA softness.
5. **Iconography — 8.4 (Strong)** · *Principles: `conventions`, `craft`, `plain-language`*
   - Coherent Material icon family, optical alignment with labels, crisp custom `SkipButton` scaling (`15`/`30` numerals locked to icon size across font scales), and clear green subscribed badge (`phone/dark/21-f2-02-podcast.png`). Minor: `Add to a Playlist` and `Entries` queue glyphs are visually close siblings.
6. **Consistency & polish — 8.2** *(stability: Light **8.6**, Dark **8.6**, 200% Large **8.5**; Strong band cap ≤ 8.9)* · *Principles: `craft`, `conventions`, `stability`*
   - Zero core-element drift across settled flows (`FLOW-01`), non-shifting snackbars and sheet feedback (`03-enter`, `04-undo`, `fallback/phone/2b-error.png`), polished empty/error/selection/focus/fallback states. Docked for `PodListOutlinedButton` vs. `ContentActionButton` border inconsistency, primary-blue non-clickable labels (`32-episode.png`, `fallback/phone/11-switch.png`), `rememberDraftFieldValue`/`ServerScreen` composition-phase overwrite risk, and `"clear Search."`/`"Clear search"`.
7. **Clarity — 8.0 (Strong)** · *Principles: `plain-language`, `feedback`, `discoverable-commands`*
   - Direct, blame-free errors (`01-duplicate.png`, `2b-error.png`), clear search scoping, actionable empty states, and helpful Listening Stats / Keyboard shortcuts screens (`03-listening.png`, `17-shortcuts.png`). Held to **8.0** (lowest Phone category) by two concrete clarity costs: (a) artwork-only mini & expanded players force sighted listeners to infer show/episode identity from artwork or tap `Episode · Nov 5` (especially costly when artwork is missing or visually similar, though partly mitigated by distinct geometric corner patterns + initials in `ArtworkImage.kt` and full TalkBack descriptions), and (b) blue non-clickable `"Active Playlist"` and `"Switch and play"` labels look interactive.
8. **Platform fit — 8.6 (Strong)** · *Formula: `(Looks 8.4 + 2 × Behaves 8.7) / 3 = 8.6`* · *Principles: `conventions`, `discoverable-commands`, `stability`*
   - Authentic Material 3 phone grammar (bar → landscape rail, edge-to-edge, IME-aware bar hiding, system Back, Media3 service + Android Auto + intents, genuine F9 process-death survival, multi-step Undo/Redo, Light High Contrast). Adapted L1 for fixed brand blue; live predictive-back gesture animation & lock-screen media UI N/O.
9. **Interaction & feedback — 8.3 (Strong)** · *Principles: `keyboard-efficiency`, `forgiveness`, `feedback`, `user-control`, `direct-manipulation`*
   - Multi-step Undo/Redo across snackbar, toolbar, and `Ctrl+Z`/`Ctrl+Shift+Z`; genuine F9 process-death draft survival; non-gesture equivalents for every drag and swipe; 2 dp focus rings and shortcut reference. Held to 8.3 by unobserved physical response timing (`RESP-01`/`02`/`FOOT-02`), Reduce Motion (`APPEAR-05`), live TalkBack audio/gestures, live drag visuals/autoscroll (`DRAG-05`/`06`), and `TextFieldValue` composition-phase sync risk.
10. **Overall — 8.3 (Strong)** *(lowest category: Clarity 8.0; `8.3 <= 10.0` ✔)*
    - Serves its podcast-curation and listening task with rare discipline and feels genuinely native on Android phones. Held back most by **Clarity (8.0)** (artwork-only player sighted identification + false-affordance blue labels) and minor Sleep-border / input-state polish.

---

### Target B: Android Tablet (Pixel Tablet — `1280×800 dp` landscape, `800×1280 dp` portrait, `388×690 dp` freeform)

1. **Typography — 8.4 (Strong)** · *Principles: `hierarchy`, `craft`, `accessibility`*
   - Same disciplined Roboto scale, zero `TYPE-08` defects, and comfortable `640 dp` reading measure as Phone; docked 0.1 because at 200% font scale `"Playlists"` in the Navigation Rail sits flush against the left screen edge and pane border (`tablet/large/02-f4-02-expanded.png`, `21-f2-02-podcast.png`).
2. **Hierarchy — 8.0 (Strong)** · *Principles: `content-first`, `hierarchy`, `simplicity-not-minimalism`*
   - Two-pane `ListDetailPaneScaffold` clearly separates directory from detail (`tablet/behaviour/11-hover.png`, `fallback/tablet/2b-error.png`), and expanded Now Playing pairs Entries beside controls. Docked below Phone (8.3 → 8.0) because `paneContent()` caps detail width at `640 dp` left-aligned on the `1280 dp` landscape canvas, leaving ~30% blank right-side expanse on `Views` and `Settings` (`tablet/light/00-start.png`, `tablet/dark/33-settings.png`), alongside the artwork-only player identity tradeoff.
3. **Spacing & density — 7.7 (Strong)** · *Principles: `hierarchy`, `craft`, `conventions`*
   - Strong 48 dp touch targets, clean list rhythm, and centered floating mini player, **held to 7.7 (lowest Tablet score)** by three measured tablet-specific layout defects:
     1. Top Navigation Rail item `Views` sits at `y = 28.0 dp` (`56 px`), only **`4.0 dp`** below Pixel Tablet's `24.0 dp` (`48 px`) status bar clock (`12:24`/`12:30`), visually grazing it at both 100% and 200% (`tablet/light/00-start.png`, `tablet/dark/33-settings.png`, `tablet/large/02-f4-02-expanded.png`).
     2. At 200% font scale, the widened `110 dp` rail leaves **`0.0 dp`** horizontal margin around `"Playlists"` (`x = 0..220 px`).
     3. Left-aligned `640 dp` detail panes leave a ~350–400 dp unused right gutter on 1280 dp landscape screens.
4. **Color & contrast — 8.1 (Strong)** · *Principles: `color-restraint`, `accessibility`, `conventions`*
   - Identical passing Light/Dark/Light High Contrast ratios, fallback tiles, and recurring non-text controls, with the same isolated Sleep border (`1.55:1` / `1.84:1`, `APPEAR-04` minor) and blue non-clickable labels (`APPEAR-10` minor).
5. **Iconography — 8.4 (Strong)** · *Principles: `conventions`, `craft`, `plain-language`*
   - Same coherent Material icon set plus crisp circular pointer hover states (`tablet/behaviour/11-hover.png`) and action tooltips (`tablet/feedback/04c-after-snackbar.png`).
6. **Consistency & polish — 8.0** *(stability: Light **8.5**, Dark **8.5**, 200% Large **8.3**; Strong band cap ≤ 8.9)* · *Principles: `craft`, `conventions`, `stability`*
   - Zero settled anchor drift (`FLOW-01`), persistent two-pane selection (`SIDE-04`), clean hover/focus/right-click/freeform transitions (`tablet/probes/11-window-request.png`). Docked below Phone (8.2 → 8.0) for tablet rail clock proximity, 200% edge-flush rail crowding, and 1280 dp right-gutter imbalance alongside the shared Sleep border & blue-label defects.
7. **Clarity — 8.0 (Strong)** · *Principles: `plain-language`, `feedback`, `discoverable-commands`*
   - Clear copy, persistent two-pane context, and helpful empty/error states, offset by the same artwork-only player sighted-identification cost and blue non-clickable `"Active Playlist"` / `"Switch and play"` labels (`sim/tablet/light/32-episode.png`).
8. **Platform fit — 8.4 (Strong)** · *Formula: `(Looks 7.9 + 2 × Behaves 8.6) / 3 = 8.37 → 8.4`* · *Principles: `conventions`, `discoverable-commands`, `stability`*
   - Strong large-screen Android behavior (`Behaves 8.6`: persistent rail, two-pane list–detail, mouse hover, pointer-anchored right-click menus, keyboard shortcuts & focus rings, `388×690 dp` freeform compact resize, F9 process-death survival), held back on `Looks 7.9` by Adapted L1 (fixed brand blue), Adapted L3 (200% rail edge-flush + 4 dp clock proximity), and Adapted L4 (1280 dp right-gutter imbalance); B6 external display & desktop caption bar N/O.
9. **Interaction & feedback — 8.4 (Strong)** · *Principles: `keyboard-efficiency`, `forgiveness`, `feedback`, `user-control`, `direct-manipulation`*
   - Verified hover highlight + keyboard focus (`11-hover.png`), pointer-anchored right-click menus (`11-right.png`), toolbar Redo recovery (`supplement/tablet/19-redone.png`), freeform continuity, and F9 process-death survival; same physical-timing / Reduce Motion / TalkBack / cursor-shape N/O bounds.
10. **Overall — 8.1 (Strong)** *(lowest category: Spacing & density 7.7; `8.1 <= 9.7` ✔)*
    - Behaves like a genuine large-screen Android tablet app (pointer, keyboard, right-click, freeform, two-pane), but its visual proportion and rail margins (**Spacing & density 7.7**) are noticeably less settled on `1280×800 dp` than on Phone or Foldable.

---

### Target C: Android Foldable (Pixel 9 Pro Fold — inner `852×883 dp`, cover `443×994 dp`, book & tabletop postures)

1. **Typography — 8.4 (Strong)** · *Principles: `hierarchy`, `craft`, `accessibility`*
   - Same clean Roboto scale and zero `TYPE-08` defects, verified at 200% on both cover (`fold/probes/11b-cover-large.png`) and inner (`fold/large/*`) displays; docked 0.1 for the inner 200% Navigation Rail `"Playlists"` `0.0 dp` horizontal edge margin (`x = 0..268 px`).
2. **Hierarchy — 8.3 (Strong)** · *Principles: `content-first`, `hierarchy`, `simplicity-not-minimalism`*
   - The `852×883 dp` near-square inner display fits two-pane list–detail and side-by-side expanded Now Playing (`fold/dark/10-f1-01-playlists.png`, `fallback/fold/16-entries.png`) without the Tablet's ~30% blank right gutter. Book (`03-0-book.png`, `07-0-book.png`) and Tabletop (`03-1-tabletop.png`, `05a-tabletop.png`) postures separate media/directory from controls/detail along the hinge naturally, and the `443×994 dp` cover display retains crisp phone hierarchy (`11a-cover-dark.png`, `14-cover-search.png`). Same artwork-only player identity tradeoff.
3. **Spacing & density — 8.1 (Strong)** · *Principles: `hierarchy`, `craft`, `conventions`*
   - Balanced density across inner flat, book, tabletop, and cover; Pixel 9 Pro Fold's `55.8 dp` inner status bar avoids Tablet's 4 dp clock-grazing issue (`Views` sits comfortably at `y = 59.9 dp`). Held to 8.1 by the inner 200% Navigation Rail `0.0 dp` horizontal edge margin around `"Playlists"` (`fold/large/02-f4-02-expanded.png`, `21-f2-02-podcast.png`).
4. **Color & contrast — 8.1 (Strong)** · *Principles: `color-restraint`, `accessibility`, `conventions`*
   - Same strong Light/Dark/Light High Contrast ratios across both inner and cover displays (`11a-cover-dark.png`), docked for the same isolated Sleep border (`1.55:1` / `1.84:1`, `APPEAR-04` minor) and blue non-clickable labels (`APPEAR-10` minor).
5. **Iconography — 8.4 (Strong)** · *Principles: `conventions`, `craft`, `plain-language`*
   - Consistent Material icon set and optical scaling across both inner and cover DPIs.
6. **Consistency & polish — 8.1** *(stability: Flat Light **8.6**, Dark **8.6**, 200% Large **8.3**, Cover & Postures **8.6**; Strong band cap ≤ 8.9)* · *Principles: `craft`, `conventions`, `stability`*
   - Seamless visual and behavioral continuity across flat, book, tabletop, and closed cover states (`03-0`..`03-2`, `07-0`..`07-2`, `11a`/`11b`/`14`/`15`), zero settled anchor drift, right-click menu on inner display (`fold/behaviour/11-right.png`). Docked for inner 200% edge-flush rail crowding, shared Sleep border & blue-label defects, and `rememberDraftFieldValue` / `ServerScreen` composition-phase sync risk (separating the initial `diagnostics/fold-block.xml` harness injection from verified 10/10 probes in `fold-original-probe.log`).
7. **Clarity — 8.0 (Strong)** · *Principles: `plain-language`, `feedback`, `discoverable-commands`*
   - Clear copy, cover search empty state (`15-cover-query.png`), and clear hinge separation, offset by the same artwork-only player identification cost and blue non-clickable labels.
8. **Platform fit — 8.7 (Strong)** · *Formula: `(Looks 8.4 + 2 × Behaves 8.8) / 3 = 8.67 → 8.7`* · *Principles: `conventions`, `discoverable-commands`, `stability`*
   - Standout foldable craftsmanship: true `WindowInfoTracker` posture handling (book vertical split, tabletop horizontal split moving rail above the fold at 100% and switching to bottom bar at 200% so no control straddles the hinge, full-featured cover display in Light/Dark/200% Large/Search), uninterrupted playback (`0:29 → 0:43 → 1:12 → 1:27 → 1:47`) and route retention across every fold/unfold transition, right-click + keyboard + F9 process-death survival. Held just below 9.0 by Adapted L1 (fixed brand blue), Adapted L3 (inner 200% rail edge-flush), and unobserved physical hinge feel / B6 external display.
9. **Interaction & feedback — 8.4 (Strong)** · *Principles: `keyboard-efficiency`, `forgiveness`, `feedback`, `user-control`, `direct-manipulation`*
   - Hinge-safe lower-half controls in tabletop (`05a-tabletop.png`, `05b-tabletop-scrolled.png`), uninterrupted posture transitions, right-click context menu, full cover search & editing parity, multi-step Undo/Redo, and F9 process-death survival; same physical-timing / hinge-feel / Reduce Motion / TalkBack N/O bounds.
10. **Overall — 8.4 (Strong)** *(lowest category: Clarity 8.0; `8.4 <= 10.0` ✔)*
    - The strongest overall target of the three: its near-square inner display fits the two-pane layout without Tablet's right-side emptiness, and its book, tabletop, and cover adaptations feel purpose-built for a foldable rather than stretched from a phone.

---

## 6. Ranked Findings & Highest-Impact Design Opportunities

### Ranked Findings (by severity & user impact)

1. **[Minor Defect — Non-text Contrast] Sleep sheet preset button borders fail 3:1 in Light & Dark**
   - **Targets:** Phone, Tablet, Foldable.
   - **Evidence:** [`phone/player/03-f4-03-sleep.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/phone/player/03-f4-03-sleep.png) (`#c7c5d0` on `#f4f3fc` = **1.55:1**), [`phone/dark/03-f4-03-sleep.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/phone/dark/03-f4-03-sleep.png) (`#46464f` on `#1a1b23` = **1.84:1**); [`ButtonControls.kt:60`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/ButtonControls.kt#L60), [`PlayerPresentation.kt:596`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L596).
   - **Checklist / Principle:** `APPEAR-04` *(minor, isolated)* · `accessibility`, `conventions`.
   - **Likely cause:** `ContentActionButton` (`EditorComponents.kt:96`) overrides the border to `MaterialTheme.colorScheme.outline` (`4.25:1` / `5.83:1`), but `PodListOutlinedButton`'s default remains `ButtonDefaults.outlinedButtonBorder(enabled)` (`outlineVariant`), and `PlayerPresentation.kt:596` is its sole direct caller.
   - **Smallest useful fix:** Default `PodListOutlinedButton`'s `border` parameter in `ButtonControls.kt:60` to `BorderStroke(1.dp, if (enabled) MaterialTheme.colorScheme.outline else MaterialTheme.colorScheme.outlineVariant)` (matching `ContentActionButton`).

2. **[Minor Defect — Visual Signifier / False Affordance] Non-clickable informational labels reuse interactive PodList blue**
   - **Targets:** Phone, Tablet, Foldable.
   - **Evidence:** `"Active Playlist"` in Episode Detail's trailing action slot ([`sim/phone/light/32-episode.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/sim/phone/light/32-episode.png), [`sim/tablet/light/32-episode.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/sim/tablet/light/32-episode.png), [`PodListScreens.kt:891`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/PodListScreens.kt#L891)) and `"Switch and play"` dropdown heading ([`fallback/phone/11-switch.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/fallback/phone/11-switch.png), [`PlayerPresentation.kt:679-680`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L679-L680)).
   - **Checklist / Principle:** `APPEAR-10` *(minor)* · `color-restraint`, `plain-language`, `conventions`.
   - **Likely cause:** `MaterialTheme.colorScheme.primary` was used to highlight status/section emphasis in the same slot where clickable `ContentTextButton`s use `primary`.
   - **Smallest useful fix:** Style `"Active Playlist"` as `onSurfaceVariant` (or a muted neutral pill/tag) and `"Switch and play"` as `onSurfaceVariant` `labelMedium`/`titleSmall` with a hairline divider below it, reserving `primary` blue strictly for tappable text actions.

3. **[Minor Defect — Large-Screen Rail Spacing] Navigation Rail crowds screen edge at 200% font scale (Tablet & Foldable) and grazes status-bar clock on Tablet**
   - **Targets:** Tablet (both issues), Foldable (200% edge-flush).
   - **Evidence:** [`tablet/light/00-start.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/tablet/light/00-start.png), [`tablet/dark/33-settings.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/tablet/dark/33-settings.png), [`tablet/large/02-f4-02-expanded.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/tablet/large/02-f4-02-expanded.png), [`fold/large/02-f4-02-expanded.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/fold/large/02-f4-02-expanded.png); [`AdaptiveFrame.kt:94-103`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/AdaptiveFrame.kt#L94-L103). Measured: Tablet `Views` starts at `y = 28.0 dp` (`4.0 dp` below `24.0 dp` status bar); 200% `Playlists` spans `x = 0.0..110.0 dp` (`0.0 dp` outer gutter).
   - **Checklist / Principle:** Platform fit `L3`/`L4` · `craft`, `adaptability`.
   - **Likely cause:** `NavigationSuiteScaffold` rail uses default M3 vertical top inset (`4 dp` after `statusBars`) and hugs `"Playlists"` when scaled to 200% with only `6 dp` inner text padding.
   - **Smallest useful fix:** Add top rail spacing (e.g., `12–16 dp` below `statusBars`, aligning `Views` visually with the pane heading baseline) and increase rail horizontal padding (`>= 8 dp` outer margin or `120–128 dp` min width when `fontScale >= 1.5f`).

4. **[Code-Level Implementation Risk — Input Hygiene] Legacy `TextFieldValue` mutated during composition**
   - **Targets:** Phone, Tablet, Foldable.
   - **Evidence:** [`ServerScreen.kt:39-41`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/ServerScreen.kt#L39-L41) and [`FormDraftState.kt:111-125`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/FormDraftState.kt#L111-L125) (`rememberDraftFieldValue` used by `ViewEditor`, `NewPlaylistScreen`, `NameEditor`, `PlaylistAddSheet`, `NumberField`). Passed 10/10 rapid-key & paste probes on this APK (`original-probe.log`, `fold-original-probe.log`), so not an observed `FLOW-03` failure, but contrasts with [`PodcastPageScreen.kt:254`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/kotlin/app/podlist/PodcastPageScreen.kt#L254) which already uses `TextFieldState`.
   - **Checklist / Principle:** `FLOW-03` (risk), `RESP-02` (risk) · `forgiveness`, `stability`.
   - **Smallest useful fix:** Migrate `ServerScreen` and `rememberDraftFieldValue` callers to Compose `TextFieldState` (with `LaunchedEffect` syncing external Undo/restore updates cleanly outside composition).

5. **[Design Proportion — Tablet] `640 dp` left-aligned detail cap leaves ~30% blank right expanse on `1280×800 dp` landscape**
   - **Targets:** Tablet.
   - **Evidence:** [`tablet/light/00-start.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/tablet/light/00-start.png), [`tablet/dark/33-settings.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/tablet/dark/33-settings.png), [`tablet/feedback/04c-after-snackbar.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/tablet/feedback/04c-after-snackbar.png).
   - **Checklist / Principle:** Platform fit `L4` · `hierarchy`, `craft`.
   - **Smallest useful fix:** Keep prose (`Show notes`, help text) capped at `640 dp` for `TYPE-06` readability, while centering the detail column inside the detail pane or allowing list/settings rows and action trailing edges to expand cleanly up to `720–800 dp` so the 1280 dp canvas feels balanced.

6. **[Micro-Polish & Secondary Code Notes]**
   - **Adjacent Search capitalization (`COPY-04` micro-slip):** [`strings.xml:397,414`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/res/values/strings.xml#L397-L414) (`"No Episodes match this Search. Try another word or clear Search."` directly above `"Clear search"` in [`fold/probes/15-cover-query.png`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/fold/probes/15-cover-query.png)). Fix: use `"Clear Search"` (or lowercase `"search"` consistently in body prose).
   - **`PlaybackProgressLine` 1 dp antialiasing:** Solid interior passes (`4.02–4.39:1`), but raising the remaining-track stroke from `1 dp` to `1.5–2 dp` (matching the `4 dp` active bar rhythm) prevents soft antialiased edges on high-DPI screens (`PlayerPresentation.kt:310-325`).
   - **Hardware keyboard attach recreation risk:** [`AndroidManifest.xml:25`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-35/frozen/apps/android/app/src/main/AndroidManifest.xml#L25) declares `android:configChanges="uiMode"` without `keyboard|keyboardHidden|navigation` (state survives via `AppModel`/saved state, but attaching a physical keyboard on Android 16 forces an Activity recreation).

---

### Highest-Impact Design Opportunity per Target (within owner-fixed choices)

1. **Android Phone — Improve visual disambiguation on the artwork-led player without adding title text:**
   - *Opportunity:* Keep the owner-fixed artwork-led mini and expanded players text-free of show/episode titles, while making the `Episode · Nov 5` affordance and artwork tile carry stronger visual orientation (e.g., subtle chapter/episode position cue, crisp `outline` borders on Sleep preset chips, and removing false-affordance blue on `"Active Playlist"` / `"Switch and play"`).
   - *What a better side-by-side would demonstrate:* Every PodList blue element on Episode Detail and Now Playing is unmistakably tappable, Sleep presets read with crisp ≥ 4:1 outlines in Light and Dark, and sighted users immediately spot how to inspect the playing Episode without hunting.
2. **Android Tablet — Rebalance the `1280×800 dp` two-pane canvas and Navigation Rail margins:**
   - *Opportunity:* Give the Navigation Rail comfortable top breathing room below Pixel Tablet's `24 dp` status bar, add horizontal rail padding at 200% font scale so `"Playlists"` never touches the bezel, and balance the detail pane width/centering so `Views`, `Podcast`, and `Settings` don't strand ~30% empty whitespace on the right.
   - *What a better side-by-side would demonstrate:* A `1280×800 dp` tablet screenshot where the rail aligns calmly with the pane headers, `"Playlists"` breathes cleanly at 200%, and the detail pane feels intentionally composed for a 10–11" screen rather than left-pinned at phone+ width.
3. **Android Foldable — Polish inner 200% rail margins and extend posture verification to physical/accessibility bounds:**
   - *Opportunity:* Fix the inner 200% Navigation Rail horizontal padding (`0 dp` → `>= 8 dp` outer margin around `"Playlists"`), apply the shared `PodListOutlinedButton` outline and non-clickable blue-label fixes, and migrate `ServerScreen` / `rememberDraftFieldValue` to `TextFieldState`.
   - *What a better side-by-side would demonstrate:* An inner 200% foldable screenshot (`fold/large/*`) with the same unhurried margin discipline already achieved at 100% and on the cover display, lifting Foldable Platform Fit to the edge of Exemplary.

---

## 7. Key Evidence Gaps (What Remains Unobserved)

- **Physical responsiveness & scrolling (`RESP-01`, `RESP-02`, `FOOT-02`):** No 5-run 75th-percentile latency, keystroke-to-frame, or long-list hitch measurements on physical Android hardware (emulators ran SwiftShader).
- **Assistive & preference coverage:** Live TalkBack traversal/audio announcements, system Reduce Motion (`APPEAR-05`), and Dark High Contrast mode were not captured live.
- **Interactive edge states:** Mid-drag visuals (`DRAG-05`), long-list drag autoscroll (`DRAG-06`), live > 1 s/> 10 s download progress & cancellation (`CTRL-08`), pointer cursor shapes (`PTR-03`), keyboard PageUp/PageDown/Space scrolling (`KEY-07`), Cut/Copy/Delete clipboard behavior (`EDIT-02`/`EDIT-05`), and disclosure persistence across relaunch (`LIST-05`).
- **Platform hardware/system surfaces:** Connected external displays (`B6`), desktop windowing caption bar, live predictive-back gesture animation frames, live Media3 notification shade / Android Auto projection, and physical foldable hinge feel.
