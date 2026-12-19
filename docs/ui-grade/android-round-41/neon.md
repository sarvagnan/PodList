# PodList for Android — Round 41 Independent UI Audit (Neon)

**Disclosure of prior score exposure:** None. No other round-41 reviews, prior PodList grades, issue trackers, git history, or automatic startup memory were consulted. All calibration scores below were recorded from the reference screenshots before opening any PodList file or image.

---

## 1. Calibration (14 visual scores)

Scored directly from [02-project-headings.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png) and [30-settings-menus-and-shortcuts.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png) prior to inspecting PodList. These calibrate visual craft only; Mac conventions are not carried into the Android audit.

| Category | Things 02 (`02-project-headings.png`) | BBEdit 30 (`30-settings-menus-and-shortcuts.png`) |
|---|---:|---:|
| Typography | **9.1** — Crisp proportional scale (bold title, medium blue headings, regular tasks, quiet sidebar); minor descender clip on the bottom visible task row. | **8.2** — Compact, scannable labels and aligned `⌘` shortcut glyphs; mid-column truncation (`FTP/SFTP Bro…`) and slight competition between intro heading and window title. |
| Hierarchy | **9.2** — Immediate project → heading → task order with zero card borders; bottom bar and trial badge recede cleanly. | **7.9** — Clear pane → menu → command flow, but large, detailed sidebar illustrations compete visually with the compact tables. |
| Spacing & density | **9.0** — Calm personal-tool whitespace, shared leading alignment, and clear section breaks; slight bottom-edge row clip. | **8.5** — Well-tuned dense pro-tool row rhythm and aligned columns; oversized sidebar icons consume vertical space. |
| Color & contrast | **8.4** — Restrained monochrome canvas with semantic sidebar hues and crisp primary text; tiny note/checkbox glyphs and trial badge are pale. | **8.4** — Strong dark text, clear blue selection, subtle row striping, and legible dimmed disabled states. |
| Iconography | **8.6** — Coherent destination symbols and fine bottom glyphs; bottom actions still require icon familiarity without labels. | **6.7** — Crisp checkboxes and shortcut glyphs, but sidebar illustrations vary widely in style, weight, and visual noise. |
| Consistency & polish | **8.8** — Hairline rules, aligned checkboxes, and quiet chrome; minor bottom-edge clipping keeps it just below Exemplary. | **7.8** — Consistent tables and disabled states, weakened by clipped top sidebar row (`AI Chat Worksheets`) and mixed sidebar art. |
| Clarity | **9.0** — Self-explanatory project headings and instructional task copy; unlabeled bottom icons need brief learning. | **8.3** — Explicit visibility checkboxes, shortcut column, and reset buttons; why some checkboxes are disabled is inferred. |
| **Visual mean** | **8.87** | **7.97** |

---

## 2. Frame, Evidence, Measurements & Inventory

### Frame (shared across targets, with target-specific dimensions)

- **Primary task:** Find Episodes through Views or Library, build and manage Playlists, and control podcast playback (standalone on-device or connected to a private PodList server).
- **Targets (graded independently):**
  1. **Android phone** — Pixel 7 emulator (`1080 × 2400` at 420 dpi → `411.4 × 914.3 dp` portrait; `914.3 × 411.4 dp` landscape). Android signals: `L1–L3`, `B1–B3`.
  2. **Android tablet** — Pixel Tablet emulator (`2560 × 1600` at 320 dpi → `1280.0 × 800.0 dp` landscape; `800.0 × 1280.0 dp` portrait; `388.0 × 690.0 dp` compact freeform window). Android signals: Phone + `L4`, `B4–B6`.
  3. **Android foldable** — Pixel 9 Pro Fold emulator (inner flat `2076 × 2152` at 390 dpi → `851.7 × 882.9 dp`; tabletop landscape `2152 × 2076` → `882.9 × 851.7 dp`; book half-open `2076 × 2152`; cover `1080 × 2424` at 390 dpi → `443.1 × 994.5 dp`). Android signals: Phone + Tablet + `L5`, `B7–B8`.
- **Era:**
  - **Running releases:** Emulator captures on Android 16 (API 36, Google APIs x86_64, SwiftShader, English); flat visual captures on Android 17 (API 37, APKsim).
  - **Build:** Identical debug APK v0.1.0 (`SHA-256: 1dc39867166973c7974f272b614f72b4a8d0802da9ea1c070ebcd1e248046a87`), compile SDK 37.2, target API 37, min SDK 34, Compose BOM 2026.09.00, Material 3 1.4.0.
  - **Build kind:** Current build (target 37, edge-to-edge enforced, predictive Back enabled via `enableOnBackInvokedCallback="true"`).
  - **Settings tested:** Light 100%, Dark 100%, Light 200% nonlinear system font scale, Light + System High Contrast (`contrast=1.0`), portrait/landscape, book/tabletop/cover fold postures, and compact freeform multi-window.
- **Posture:** Sovereign personal listening workspace with transient playback/sheet controls (mini player, Now Playing, Add sheet, Sleep, Settings pickers).
- **Audience:** Perpetual intermediate (podcast listeners who want custom Views and multiple Playlists, with approachable starter Views and `Getting started` for newcomers).
- **Nearest exemplar:** **Things 3** for calm personal-tool restraint, generous whitespace, and type-led hierarchy without card borders; **BBEdit** for non-destructive forgiveness (multi-step Undo/Redo, Trash, durable drafts) and keyboard discipline. Android conventions from [platform-fit.md](file:///Users/sarvagnan/Documents/UI_Guidelines/guidelines/platform-fit.md) and [android-platform.md](file:///Users/sarvagnan/Documents/UI_Guidelines/research/android-platform.md) govern throughout; Material 3 Expressive remains optional.
- **Character (signature elements):**
  1. Three equal top-level destinations (**Views · Playlists · Library**) with matched outlined/filled Material Symbols-style vectors *(owner-fixed)*.
  2. **View** terminology for saved Episode filters alongside **Playlists** and **Library** *(owner-fixed)*.
  3. **PodList blue** (`#2b50c8` light / `#b8c4ff` dark) as the single primary accent across an otherwise calm, borderless Material 3 canvas *(owner-fixed)*.
  4. **Artwork-led mini player and Now Playing** without visible podcast or Episode titles, anchored by a prominent rounded-rectangle Play/Pause control and entry counter (`1/4`) *(owner-fixed)*.
  5. Plain-spoken domain copy, inline non-modal feedback with multi-step Undo/Redo, and geometric-pattern + initials fallback artwork when covers are absent.

### Runtime Reconciliation (`comparison.tsv`) & Image Inspection Disclosure

- **APKsim vs. emulator verification:** Every row in [comparison.tsv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/comparison.tsv) (93 anchors across phone, tablet, and fold in light and dark) reports `max_dp ≤ 0.41 dp` (0.0 dp on tablet, ≤ 0.381 dp on phone, ≤ 0.41 dp on fold), well below the 2.0 dp discrepancy threshold, with zero missing anchors. Accordingly, settled 100% Light and Dark visual craft is judged from APKsim `visual` frames (avoiding double scoring), while system edges, gesture clearance, keyboard/IME, focus rings, pointer hover/right-click, 200% font scale, high contrast, state recovery, freeform resizing, and all fold/posture transitions are judged strictly from emulator frames and XML.
- **Visual inspection disclosure:** **74 PNG images** were opened and visually inspected directly (2 calibration PNGs + **72 PodList PNGs** across all three targets, runtimes, appearances, and flows). Tree-only automated scans covered all **755 emulator UI Automator XML trees**, all **687 strings** in [strings.xml](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/res/values/strings.xml), all **674 unit-test XML reports** under `checks/`, and all emulator action logs.
- **PodList PNGs directly opened (72 total):**
  - **Phone (40):** `sim/phone/setup/01-welcome.png`, `02-server.png`, `03-first.png`; `sim/phone/light/11-queue.png`, `15-expanded.png`, `16-sleep.png`, `32-episode.png`, `50-settings.png`; `sim/phone/dark/00-start.png`, `15-expanded.png`, `36-add.png`; `phone/dark/21a-search-tapped.png`; `phone/large/02-f4-02-expanded.png`, `10-f1-01-playlists.png`, `21-f2-02-podcast.png`, `33-settings.png`; `phone/behaviour/03-rotated.png`, `07-rotated.png`; `phone/editing/03-listening.png`, `06-new-view.png`, `24-f6-03-rotated.png`; `phone/probes/02-f7-02-selected.png`, `09-f8-03-timeline.png`, `20-local-start.png`, `20b-hide.png`; `phone/lifecycle/03-f9-03-reopen.png`; `phone/feedback/01-duplicate.png`, `06-normal.png`, `07-contrast-requested.png`, `12-dark-tab.png`, `13-large-next.png`, `17-shortcuts.png`; `supplement/phone/18-toolbar.png`; `fallback/phone/1-expanded.png`, `2-expanded.png`, `2b-error.png`; `settings/phone/04-stats.png`, `06-dark.png`; `trim/phone/02-trim.png`; `reveal/phone/02-undo.png`.
  - **Tablet (16):** `sim/tablet/light/00-start.png`, `11-queue.png`, `15-expanded.png`; `sim/tablet/dark/12-actions.png`, `15-expanded.png`; `tablet/large/02-f4-02-expanded.png`, `33-settings.png`; `tablet/behaviour/03-rotated.png`, `11-hover.png`, `11-right.png`; `tablet/editing/03-listening.png`; `tablet/probes/11-window-request.png`, `20-local-start.png`; `fallback/tablet/10-queue.png`, `11-switch.png`; `reveal/tablet/06-undo-mono.png`.
  - **Foldable (16):** `sim/fold/light/00-start.png`; `sim/fold/dark/15-expanded.png`; `fold/large/21-f2-02-podcast.png`; `fold/behaviour/03-0-book.png`, `03-1-tabletop.png`, `03-2-closed.png`, `11-hover.png`, `11-right.png`; `fold/editing/03-listening.png`; `fold/probes/05a-tabletop.png`, `05b-tabletop-scrolled.png`, `11a-cover-dark.png`, `11b-cover-large.png`, `15-cover-query.png`; `fallback/fold/10-queue.png`; `reveal/fold/14-selected.png`.

### Flows & Test Verification Summary

| Flow / Pass | Phone | Tablet | Foldable | Key Verified Outcomes |
|---|---|---|---|---|
| **Setup / Light / Player / Dark / Large (F1–F4)** | Verified | Verified | Verified | Clean Light/Dark/200% rendering; paused mini player at launch; Sleep/Entries/Switch/Add/Settings all reachable; phone dark F2 arrival kept IME closed until explicit `Search Episodes` tap (`21a-search-tapped.png`). |
| **Behaviour (rotation, postures, Tab, hover, right-click)** | Verified (portrait↔land, Tab) | Verified (land↔port, Tab, hover, right-click) | Verified (flat→book→tabletop→closed→flat, Tab, hover, right-click) | Playback continued uninterrupted across every rotation & fold posture (`0:36→1:00→1:12`, `Pause` retained); Tab showed crisp 2dp focus outlines; right-click opened anchored menu on Tablet/Fold (`11-right.png`); hover showed button/row tint at 550ms (`11-hover.png`), no tooltip visible within 550ms. |
| **Editing (F5 Search, F6 Draft, Listening stats)** | Verified (`03-listening` reached) | Verified (`03-listening` reached) | Verified (`03-listening` reached) | Search preserved query across detail/return; compact landscape keyboard editor moved actions beside `Name` (`24-f6-03-rotated.png`). **Note:** `extra.log` kept the same PID after kill attempt (`5195`/`5394`/`5175`), so F6 proves background/reopen only, not process death. |
| **Probes (Selection, Ctrl+A, Tabs, Freeform, Cover, Guide)** | Verified | Verified (`mode=freeform` `388×690dp`) | Verified (book, tabletop pre/post scroll, cover light/dark/200%/search) | Long-press + `Ctrl+A` selected all 5 Episodes (`1 selected` → `5 selected`); Tablet freeform switched cleanly to 1-pane + bottom bar; Fold cover search replaced pre-selected `"quiet"` in place; `Getting started` hid cleanly while preserving `Add podcasts`. |
| **Lifecycle (F9 True Process Death)** | **PID 12257 → none → 12476** | **PID 12569 → none → 12831** | **PID 14419 → none → 14631** | Draft `"Outdoors"` in `New Playlist` survived verified `am kill` process death on all three emulators (`lifecycle.log`, `lifecycle/03-f9-03-reopen.png`). |
| **Feedback (F10 Validation, Undo/Redo, High Contrast, Focus, Shortcuts) + Supplement (`toolbar.py`)** | Verified | Verified | Verified | Duplicate `"Default"` showed inline error without moving `Create Playlist`; `Ctrl+Z`/`Ctrl+Shift+Z` and toolbar Redo (`supplement/18–20`) restored/trashed `"Outdoors"` with focus return; system contrast `1.0` measurably increased rendered contrast (`06→07`); `Keyboard shortcuts` matched `Meta+/`. |
| **Fallback (No-cover, HTTP 503, Ctrl+P/F, Switch, IME)** | Verified (+ 200% Back×2) | Verified | Verified (+ collapse/reopen) | Initials + geometric corner patterns rendered cleanly (`DF`, `MH`); HTTP 503 (`no-cover-server.log`) showed non-blocking snackbar + working `Try again`; `Ctrl+P` toggled playback; `Ctrl+F` collapsed Now Playing and focused Search; Entries/Switch kept IME closed (`False`); phone 200% Back×1 hid IME, Back×2 returned to Views. |
| **Settings / Audio / Trim / Reveal passes** | Verified (audio skipped scrolled Trim; trim/reveal covered) | Verified (all steps) | Verified (audio skipped scrolled Trim; trim/reveal covered) | Protocol 11 server correctly marked effects `Off · Server update required`; local standalone enabled `Volume boost`, `Normalize volume`, `Mono audio`, `Trim silence`, `Resume with context`, `Swipe right/left`; `trim/*` and `reveal/*` proved offscreen `Trim silence` scrolled back into view on `Ctrl+Z`/`Ctrl+Shift+Z` and stacked Undo/Redo restored exact switch states. |
| **Instrumented & Unit Tests (`tests.txt`, `checks/`)** | `9/9 OK` (71.4s) | `9/9 OK` (86.6s) | `9/9 OK` (83.4s) | `UiStabilityTest` (8 tests) + `SheetFeedbackTest` (1 test) verified platform `AccessibilityNodeInfo` leaves/roles/labels, 48dp targets, 0dp first-progress control stability, long-press tooltip, and non-overlapping sheet snackbars. Local JVM suite: **674/674 tests passed** (92 in `AdaptiveLayoutTest`). |

### Reproducible Measurements

#### A. Rendered-Pixel Contrast (ImageMagick 8-bit sRGB, WCAG 2.2)

Android thresholds: **≥ 4.5:1** ordinary text, **≥ 3.0:1** large text & functional non-text controls/tracks. Every measured text and functional control pair passes with substantial margin.

| Role & Evidence Image | Patch (`w×h+x+y`) | Foreground / Background | Ratio | Verdict |
|---|---|---|---:|---|
| Light primary text (`sim/phone/setup/03-first.png`) | `220×60+40+190` | `#1b1b21` / `#faf8ff` | **16.27:1** | Pass |
| Light secondary text (`sim/phone/setup/03-first.png`) | `380×45+42+410` | `#46464f` / `#faf8ff` | **8.86:1** | Pass |
| Light primary button text (`sim/phone/setup/01-welcome.png`) | `350×50+360+1230` | `#ffffff` / `#2b50c8` | **6.81:1** | Pass |
| Light `Current Entry` blue on tint (`sim/phone/light/11-queue.png`) | `230×45+185+848` | `#2b50c8` / `#efeffc` | **5.97:1** | Pass |
| Light row progress elapsed (`sim/phone/light/11-queue.png`) | `150×12+190+1080` | `#2b50c8` / `#efeffc` | **5.97:1** | Pass (≥3:1) |
| Light row progress remaining 1dp track (`sim/phone/light/11-queue.png`) | `100×12+550+1080` | `#777680` / `#efeffc` | **3.93:1** | Pass (≥3:1) |
| Light Now Playing slider inactive track (`sim/phone/light/15-expanded.png`) | `200×20+400+1265` | `#777680` / `#f4f3fc` | **4.07:1** | Pass (≥3:1) |
| Light Now Playing `1/4` badge (`sim/phone/light/15-expanded.png`) | `80×40+500+1100` | `#f2f0fa` / `#303038` | **11.60:1** | Pass |
| Light Now Playing action label (`sim/phone/light/15-expanded.png`) | `130×50+735+1840` | `#2b50c8` / `#f4f3fc` | **6.18:1** | Pass |
| Light inline error text (`phone/feedback/01-duplicate.png`) | `520×45+80+535` | `#ba1a1a` / `#faf8ff` | **6.13:1** | Pass |
| Light snackbar text / `Try again` (`fallback/phone/2b-error.png`) | `600×60+80+1815` / `180×50+850+1820` | `#f2f0fa` & `#b8c4ff` / `#303038` | **11.60:1 / 7.71:1** | Pass |
| Dark primary / secondary text (`sim/phone/dark/00-start.png`) | `220×60+40+190` / `380×45+42+410` | `#e4e1e9` & `#c7c5d0` / `#121318` | **14.35:1 / 10.89:1** | Pass |
| Dark Now Playing `1/4` badge (`sim/phone/dark/15-expanded.png`) | `80×40+500+1100` | `#303038` / `#e4e1e9` | **10.12:1** | Pass |
| Dark Now Playing slider inactive track (`sim/phone/dark/15-expanded.png`) | `200×20+400+1265` | `#918f9a` / `#1a1b23` | **5.39:1** | Pass (≥3:1) |
| Dark Now Playing action label (`sim/phone/dark/15-expanded.png`) | `130×50+735+1840` | `#b8c4ff` / `#1a1b23` | **10.10:1** | Pass |
| Dark Add sheet `Play last` / `Play next` (`sim/phone/dark/36-add.png`) | `180×60+820+2200` / `180×60+480+2200` | `#002781`/`#b8c4ff` & `#dfe1f9`/`#434659` | **7.70:1 / 7.20:1** | Pass |
| **System High Contrast Light** `Keeps Entries` (`06-normal` → `07-contrast-requested`) | `260×45+40+335` | `#46464f` → `#1b1b21` / `#faf8ff` | **8.86:1 → 16.27:1** | **Live HC verified** |
| **System High Contrast Light** `Make active` (`06-normal` → `07-contrast-requested`) | `240×45+40+455` | `#2b50c8` → `#002781` / `#faf8ff` | **6.46:1 → 12.40:1** | **Live HC verified** |
| Fallback initials `DF` / `MH` (`fallback/phone/1-expanded`, `2-expanded`) | `200×200+400+650` | `#ffffff` / `#274baa` & `#874021` | **7.86:1 / 7.54:1** | Pass |
| Decorative list divider (`outlineVariant`, token check) | — | `#c7c5d0`/`#faf8ff` (L), `#46464f`/`#121318` (D) | **1.62:1 / 1.99:1** | Exempt (decorative) |

#### B. Automated XML Tree Audit (All 755 Emulator XMLs + `strings.xml`)

- **Accessible names (`AX-01`):** **0 unclipped unnamed interactive nodes.** Eleven initially flagged clickable `android.view.View` nodes (`1.0dp–48.0dp` height at `LazyColumn` viewport boundaries, e.g., `reveal/fold/02-undo.xml [1054,2072][2076,2152]` inside scrollable `[1054,292][2076,2074]`) were confirmed to be partially scrolled-out, viewport-clipped list rows — recorded separately from unnamed actions.
- **Touch targets (`L3` ≥ 48 dp):** **0 unclipped interactive controls below 47.5 dp** across Phone (420 dpi), Tablet (320 dpi), and Fold (390 dpi). All 30 initially flagged `<47.5dp` bounds (e.g., `phone/behaviour/06-podcast.xml` bottom row `Add`/`Play now` clipped from 126px to 123px by the mini-player boundary) were confirmed viewport-edge clips of full `48.0 × 48.0 dp` controls.
- **Navigation Rail at 200% font scale:** Widens dynamically to accommodate `Playlists` without clipping (`[0,243][244,398]` = `122.0 dp` on Tablet; `[0,374][296,563]` = `121.4 dp` on Fold).
- **Typographic punctuation (`TYPE-08`):** **0 straight quotes, 0 `...`, 0 `--`** across all 755 XML trees and all 687 lines of `strings.xml`.
- **Flow stability (`FLOW-01`):** Core-element shifts measured across 6 transition pairs on all 3 targets (`503 error 2a→2b`, `503 recovery 2b→2c`, `duplicate validation 01→02`, `Undo snackbar→toolbar 04→04c`, `Settings toggle 02a`, `toolbar Redo settled 19→20`) were **≤ 0.5 dp** everywhere (within the 2.0 dp tolerance).

### Cross-Screen Inventory & Mismatches

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Welcome / Server** (`setup/01–02`) | None | Inline `bodySmall` `#ba1a1a` under field | None | `Discard draft` → snackbar Undo | None | None | Filled `Start on this device` / `Check and connect` | Inline helper under field (`For example, https://podlist.example`) |
| **Views / Playlists / Library roots** (`light/00`, `probes/20–21`) | Snackbar above player & nav (`inverseSurface`) | Sync 503 snackbar + `Try again` | None | Snackbar first, then fixed top-bar slot (`Undo:` / `Redo:`) | Sentence + single tonal pill CTA (`Add podcasts`, `Find Episodes`) | None | Top-trailing `+` and `Settings`; filled `Play` in mini player | `Getting started` numbered card with `Hide` |
| **Playlist detail & Timeline** (`light/11`, `probes/08–09`) | Snackbar (`Created/Restored/Moved Playlist…`) | Same snackbar region | None | Snackbar → top-bar slot (`Ctrl+Z`/`Ctrl+Shift+Z`) | Sentence + tonal CTA (`Find Episodes`, `Show Entries`) | None | Row `Play from here` + `⋮` `Entry actions`; pencil top-right | Inline Timeline guidance (`Tap a listening moment…`) |
| **Podcast & Episode detail** (`light/32`, `probes/02`) | Snackbar (`Subscribed/Added…`) | Inline per-row `Try again` (code) | None | Snackbar → top-bar slot | Inline empty state | None | Filled `Resume` / `Play now`; contextual selection bottom bar | `Show podcast details` disclosure; `Search Episodes` |
| **New Playlist / New View** (`editing/06`, `feedback/01`) | Snackbar on create | Inline red under `Name` (`There’s already…`) | None | `Discard draft` → snackbar Undo | N/A | None | Footer trailing `Discard draft` + filled `Create …` (beside `Name` in short landscape) | `Show Episodes where` inline helper |
| **Now Playing & Sheets** (`light/15–16`, `dark/36`, `fallback/10–11`) | Snackbar on Add (`Added 1 Entry to “Default”`) | Snackbar + transport `Try again` | None | Top-bar Undo slot in Now Playing header | Empty Playlist switchable without promising play | None | Large filled Play/Pause; `Play last` filled / `Play next` tonal; `Start timer` filled | Artwork tooltip; `Switch and play` menu header; `Minutes` label |
| **Settings & Listening stats** (`settings/*`, `trim/02`, `reveal/*`, `editing/03`) | Snackbar naming new value (`Changed … to …`) | Server-update inline status (`Off · Server update required`) | Pre-permission dialog for downloads (code only) | Snackbar → top-bar slot (left directory header in 2-pane); auto-scrolls offscreen row | `No listening yet…` + tonal `Find something to play` | None | Live switches & immediate-apply pickers with `Cancel` | `Trim silence` 2-second example; per-stat `i` info buttons; `Keyboard shortcuts` sheet |

- **Functional mismatches:** **None (0).** Success, error, empty-state, Undo, main-action, and help patterns share consistent placement, wording templates, and semantic colors across all screens.
- **Spatial ergonomic note (two-pane Tablet & Foldable only):** On wide two-pane screens, the toolbar Undo/Redo button stays pinned in the **left directory header** (`reveal/tablet/06-undo-mono.png`) even while editing right-pane Settings, and the Undo/Redo snackbar centers across the **whole window** (straddling the pane seam, `reveal/fold/14-selected.png`). This follows `docs/design/android.md`, so it is a design-level refinement opportunity rather than an inconsistency failure.

### Defects vs. Owner-Constraint Tradeoffs vs. Implementation Risks vs. Evidence Gaps

- **Observed visual defects (minor):**
  1. **Dangling middot wrap on Now Playing `Episode` button** in phone landscape (`phone/behaviour/03-rotated.png`) and foldable tabletop (`fold/behaviour/03-1-tabletop.png`): renders `"Episode · Nov 5 ·"` / `"37:20"` at 1.0× font scale because `PlayerPresentation.kt:417` only switches to two-line `Episode\nNov 5 · 37:20` at `fontScale >= 1.5f`.
  2. **Two-pane spatial distance for Settings Undo & centered snackbar** on Tablet and Foldable (`reveal/tablet/06-undo-mono.png`, `reveal/fold/14-selected.png`).
  3. **Tall stacked Podcast row actions at 200% font scale** (`phone/large/21-f2-02-podcast.png`, `fold/large/21-f2-02-podcast.png`): avoids overlap cleanly, but drops `+` and `▶` to an extra trailing tier leaving ~1.5 rows visible on phone.
- **Owner-fixed choice effects (respected, scored honestly):**
  - **Artwork-led players without visible podcast or Episode names** (`sim/*/light/15-expanded.png`, `fallback/*/1-expanded.png`): when multiple Episodes share one show's artwork or initials tile (`DF` + `1/4`), sighted listeners cannot identify *which* Episode is playing at a glance without opening `Episode`/`Entries` or triggering the artwork tooltip. TalkBack receives full spoken identity (`Deep Field · The quiet edge of the solar system · Entry 1 of 4`), so there is no screen-reader failure (`AX-01` passes), but there is a real sighted **Clarity** cost.
- **Code-traced implementation risks (distinguished from observed behavior):**
  1. **Unbounded fixed-interval sync polling without backoff/jitter** ([AppModel.kt:744-770](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L744-L770)): `while (isActive)` retries failed server syncs every fixed `60_000L` ms indefinitely without exponential backoff, jitter, or lifecycle pausing while backgrounded (`research/ui-implementation.md § 4`).
  2. **Dark High Contrast `inversePrimary` not boosted** ([MainActivity.kt:245-251](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L245-L251)): Light/Dark HC boosts `primary`, `error`, `onSurfaceVariant`, `outline`, and `outlineVariant`, but leaves Dark `inversePrimary` (`#2b50c8` on `#e4e1e9`) at `5.27:1` — passes AA 4.5:1, falls below the 7:1 HC target in `color.md`.
  3. **Single-instance / process-wide `AppModel` coupling** ([MainActivity.kt:91](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L91), [AppModel.kt:141](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L141), `launchMode="singleTop"`): clean for single-window operation, prevents multi-instance desktop windowing (`B5` Tier 1 optional).
  4. **Docs-vs-code minor discrepancy:** `docs/design/android.md` line 121 says Swipe pickers stay open until `Done`, whereas line 123 and [SettingsScreen.kt:172-185](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/SettingsScreen.kt#L172-L185) consistently apply-and-close all single-choice pickers with `Cancel`.
  - **Code strengths verified:** Every `LazyColumn` `items()` uses stable `key` + `contentType`; zero `runBlocking`, zero main-thread DB I/O, zero non-lifecycle `collectAsState`; `playbackProgress` is split from `playback` so 500ms ticks do not recompose the shell; `EpisodeSwipeSurface` yields `WindowInsets.systemGestures` edge zones to Android edge Back.
- **Evidence gaps (marked N/O, never penalized as failures):**
  - Physical hardware responsiveness & frame hitches (`RESP-01`, `RESP-02`, `FOOT-02`, `APPEAR-11`, release footprint).
  - Live TalkBack traversal, Switch Access / Voice Access, system Reduce Motion (`APPEAR-05`), Dark + High Contrast pixel capture.
  - Pointer-hover tooltip appearance (550ms probe in `11-hover.png` showed hover tint without tooltip; long-press tooltip passed in `UiStabilityTest`), arrow-key list navigation (`LIST-07`), PageUp/PageDown (`KEY-07`), full keyboard-only traversal (`KEY-01`).
  - Live drag-and-drop (`DRAG-01..06`), live OPML import/export (`CTRL-08`), live Android Sharesheet & notification channel delivery (`B3`), desktop caption-bar overlay (`B5`), connected displays (`B6`), physical hinge feel (`L5`), late async arrival mid-typing (`FLOW-03`), full multi-screen process-death scroll restoration (`DATA-06`), and real audio/server sync reliability.

---

## 3. Core Checklist (All 81 IDs) & Android Platform-Fit Signals

Mac-only and Web-only checklists are **N/A → Android target** and excluded from coverage.

### Core Checklist Summary Totals

| Target | Total IDs | Pass | Fail | N/O | N/A | Applicable | Coverage | Caps Imposed |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| **Android Phone** | 81 | **47** | **0** | 23 | 11 | 70 | **67.1%** (47/70) | None |
| **Android Tablet** | 81 | **49** | **0** | 23 | 9 | 72 | **68.1%** (49/72) | None |
| **Android Foldable** | 81 | **49** | **0** | 23 | 9 | 72 | **68.1%** (49/72) | None |

### Full Phone Checklist + Explicit Tablet & Foldable Differences

| Group & IDs | Phone | Tablet / Foldable Difference | Evidence |
|---|---|---|---|
| **Flow stability:** `FLOW-01`, `FLOW-02`, `FLOW-04`, `FLOW-06`, `FLOW-07` | **pass** | Same (**pass**) | Core-element shift ≤ 0.5 dp across 6 transition pairs + `UiStabilityTest`; focus stays on field / follows Tab & Undo; follow-ups stay above IME & player (`SheetFeedbackTest`); empty states populated; main actions consistent. |
| `FLOW-03` | **N/O** | Same (**N/O**) | No delayed async completion while actively typing into the same field was captured (code guards `serverDraftVersion` & session identity). |
| `FLOW-05` | **N/A** | **pass** (Tablet & Foldable) | Phone is single-pane; Tablet & Foldable `ListDetailPaneScaffold` aligns peer directory/detail tops cleanly, and tabletop splits at the horizontal fold divider. |
| **Keyboard:** `KEY-04`, `KEY-06`, `KEY-08` | **pass** | Same (**pass**) | Logical Tab/Shift+Tab + 2dp focus outlines in light/dark/200% (`feedback/09–13`); international-safe Latin Ctrl shortcuts; in-app `Keyboard shortcuts` (`feedback/17`) matches `Meta+/`. |
| `KEY-01`, `KEY-07` | **N/O** | Same (**N/O**) | Partial keyboard paths work, but full keyboard-only traversal of every sheet/slider and PageUp/PageDown list scrolling were not tested. |
| **Dialogs/Sheets/Popovers:** `DLG-01`, `DLG-04`, `DLG-07`, `DLG-09` | **pass** | Same (**pass**) | Routine deletions/edits use Undo snackbars instead of alerts; Back/Cancel safely dismiss sheets; sheets never mix Cancel+Done+Back; anchored menus (`11-right.png`, `12-actions.png`, `11-switch.png`) open at source without arrow (Android clause). |
| `DLG-02`, `DLG-03`, `DLG-05` | **N/O** | Same (**N/O**) | No modal alert or irreversible destructive confirmation was triggered in captures (`DownloadNotificationPermission` only verified in code). |
| **Controls:** `CTRL-03`, `CTRL-04`, `CTRL-06`, `CTRL-07` | **pass** | Same (**pass**) | Persistent `OutlinedTextField` labels; timely inline duplicate validation (`feedback/01`) & Sleep `1441` rejection (`UiStabilityTest`); menus group secondary commands while Play/Add stay visible; Search shows scope (`Search the Library` / `Search Episodes`) + count + clear. |
| `CTRL-02` | **N/A** | Same (**N/A**) | Flat batch selection checkboxes only; no parent/child checkbox tree. |
| `CTRL-05`, `CTRL-08` | **N/O** | Same (**N/O**) | Mid-press visuals and live long-running OPML/download progress + cancellation (`SettingsScreen.kt:107–121`) were not captured. |
| **Lists:** `LIST-02`, `LIST-06` | **pass** | Same (**pass**) | Contextual headings on every list; selected rows, Current Entry, and radio-button option sheets clearly marked. |
| `LIST-01`, `LIST-04`, `LIST-05` | **N/A** | Same (**N/A**) | Content feeds and flat/grouped lists, not multi-column tables or collapsible outlines (Android `LIST-01` clause applies). |
| `LIST-03`, `LIST-07` | **N/O** | Same (**N/O**) | Sort interaction and attached-keyboard arrow-key list navigation (`DPAD_DOWN`/`UP`) were not exercised in captures. |
| **Data safety:** `DATA-01`, `DATA-04`, `DATA-05` | **pass** | Same (**pass**) | True `am kill` process-death draft recovery (`lifecycle.log`); multi-step Undo/Redo across edits/settings (`feedback/*`, `trim/*`, `reveal/*`); offscreen `Trim silence` scrolled back into view on `Ctrl+Z`/`Ctrl+Shift+Z`. |
| `DATA-06` | **N/O** | Same (**N/O**) | Draft survived process death and rotation/fold kept state, but full post-kill multi-screen scroll/selection restoration was not captured (implemented via `BrowsingContext`). |
| **Drag & drop:** `DRAG-01`, `DRAG-03`, `DRAG-05`, `DRAG-06` | **N/O** | Same (**N/O**) | Drag handles (`=`) + accessible `Move up`/`Move down` and OPML `dragAndDropTarget` exist in code/unit tests, but no live drag sequence was captured. |
| **Pointer:** `PTR-03`, `PTR-04` | **N/O** | Same (**N/O**) | Cursor shapes/scroll-wheel unobserved; long-press tooltips passed `UiStabilityTest`, but 550ms pointer hover (`11-hover.png` on Tablet/Fold) showed hover tint without a visible tooltip, and truncated-input tooltips were untested. |
| **Appearance:** `APPEAR-03`, `APPEAR-04`, `APPEAR-09`, `APPEAR-10` | **pass** | Same (**pass**) | Light, Dark, and live Light High Contrast (`06→07`) verified (Dark HC verified in `MainActivity.kt:245–253`); all measured text ≥ 5.27:1 and functional non-text ≥ 3.87:1; coherent 24dp vector set; clear visual control/content separation. |
| `APPEAR-05`, `APPEAR-11` | **N/O** | Same (**N/O**) | System Reduce Motion (`animator_duration_scale=0`) and continuous mid-transition frame coherence were not sampled. |
| **Typography:** `TYPE-02`, `TYPE-03`, `TYPE-05`, `TYPE-06`, `TYPE-07`, `TYPE-08` | **pass** | Same (**pass**) | Roboto Regular/Medium/SemiBold; `sp` ≥ 12sp scaling cleanly to 200%; 1.4–1.5× leading; 592dp reading measure; no all-caps prose/bold-italic/non-link underlines; 0 punctuation defects in 755 XMLs + `strings.xml`. |
| **Writing & copy:** `COPY-01`, `COPY-02`, `COPY-03`, `COPY-04` | **pass** | Same (**pass**) | Specific verbs, Android wording (`Tap…`), direct blame-free errors (`The server couldn’t sync…`), actionable empty states, consistent sentence case with intentional domain nouns. |
| `COPY-05` | **N/A** | Same (**N/A**) | No AI/model-generated content. |
| **Accessibility:** `AX-01`, `AX-02`, `AX-04` | **pass** | Same (**pass**) | 0 unclipped unnamed interactive controls across 755 XMLs + `UiStabilityTest` platform node assertions; non-color cues everywhere (bars, checks, initials + corner patterns); non-gesture equivalents for every drag/swipe. |
| `AX-05` | **N/A** | Same (**N/A**) | User-initiated podcast playback only (starts paused); no autoplaying media or audio-only UI alerts. |
| **Launch/Onboarding:** `START-01`..`START-06` | **pass** | Same (**pass**) | Prompt usable start; skippable/re-openable `Getting started`; contextual help; no launch permission wall; contextual `POST_NOTIFICATIONS` rationale in `IncomingContent.kt` + `strings.xml` (`C`); standalone works with zero account. |
| `START-07` | **N/A** | Same (**N/A**) | No account creation flow. |
| **Edit commands:** `EDIT-02` | **pass** | Same (**pass**) | `Ctrl+A` (text fields & list selection) and Delete verified (`feedback/01–02`, `probes/03`, `fallback/5a→6`); native `OutlinedTextField` supplies Cut/Copy/Paste. |
| `EDIT-05` | **N/O** | Same (**N/O**) | Share Episode uses `Intent.createChooser` (`Sharing.kt`), but clipboard copy representations were not tested live. |
| **Windows / Toolbars / Sidebars / Settings:** `WIN-03`, `SET-01` | **pass** | Same (**pass**) | Clean adaptation across portrait/landscape, Tablet freeform `388×690dp`, and Fold flat/book/tabletop/cover; well-organized app/podcast/playlist settings hierarchy. |
| `TOOL-06`, `SIDE-03` | **N/A** | Same (**N/A**) | No user-hideable toolbar or user-collapsible sidebar pane. |
| `SIDE-04` | **N/A** | **pass** (Tablet & Foldable) | Phone is single-pane; Tablet & Foldable directory panes persistently highlight the selected parent item (`secondaryContainer` + 4dp blue bar + `selected=true`) across detail, Episode, and Settings screens. |
| **Responsiveness:** `RESP-01`, `RESP-02`, `FOOT-02` | **N/O** | Same (**N/O**) | No timed physical-hardware runs, keystroke frame latencies, or scrolling hitch measurements (emulator timings do not produce verdicts per `platform-fit.md`). |

### Android Platform-Fit Signals (All Targets)

| Signal | Phone | Tablet | Foldable | Evidence Summary |
|---|---|---|---|---|
| **L1 · Navigation** | **Native (S, R)** | **Native (S, R)** | **Native (S, R)** | Bottom bar for 3 destinations on compact windows; rail on wide/landscape windows; top app bar with Up on inner screens only. |
| **L2 · Visual language** | **Native (S, R)** | **Native (S, R)** | **Native (S, R)** | Coherent M3 system from PodList blue `#2b50c8`, independently toned dark palette, Roboto, 24dp vector set, single primary CTA. |
| **L3 · Density, text, system frame** | **Native (S, R, C)** | **Native (S, R, C)** | **Native (S, R, C)** | `dp`/`sp` ≥ 12sp; 0 unclipped `<48dp` targets; clean 200% scaling; edge-to-edge `safeDrawing` clearing bars, cutout, gesture handle, IME. |
| **B1 · System navigation** | **Native (R, C)** | **Native (R, C)** | **Native (R, C)** | System Back works everywhere, dismisses IME first (`fallback/phone/15-1-back`), predictive Back enabled (`PredictiveBackHandler`), swipes yield `systemGestures` edges. |
| **B2 · Preferences & access** | **Native (R, C)** | **Native (R, C)** | **Native (R, C)** | Verified AX tree (`0` unnamed unclipped + `UiStabilityTest`), 200% font scale, Light/Dark/System themes, **live Light HC pixel adaptation** (`06→07`). *(Live TalkBack/Reduce Motion/per-app language N/O.)* |
| **B3 · System surfaces & lifecycle** | **Adapted (R, C)** | **Adapted (R, C)** | **Adapted (R, C)** | True process-death draft survival proven (`lifecycle.log` new PIDs); Sharesheet, Download `NotificationChannel`, contextual `POST_NOTIFICATIONS`, static shortcuts, Media3 service present in code, unobserved live. |
| **L4 · Uses the window** | — | **Native (S, R)** | **Native (S, R)** | Navigation Rail, `ListDetailPaneScaffold` with persistent selection, 592dp reading cap, 560dp controls/sheets, 3-column wide Entries+Artwork+Transport on Tablet (`fallback/tablet/10-queue.png`), 328/288dp narrow inner directory on Fold. |
| **B4 · Input parity** | — | **Adapted (R, C)** | **Adapted (R, C)** | Visible 2dp focus outlines, `Ctrl+A/F/P/Z/Shift+Z`, `Meta+/`, right-click context menus (`11-right.png`), hover tints (`11-hover.png`). *(No hover tooltip at 550ms; arrow-key list nav & PageUp/Down N/O.)* |
| **B5 · Windowing & transfer** | — | **Adapted (R, C)** | **Adapted (R, C)** | Tablet proved live `388×690dp` freeform resize (`probes/11-window-request.png`) + rotation continuity; Fold proved cover/posture/orientation continuity; `safeDrawing` covers `captionBar` & OPML `dragAndDropTarget` in code. *(No rendered caption bar, live drag-drop, or multi-instance.)* |
| **B6 · Connected displays** | — | **N/O** | **N/O** | External display migration not tested. |
| **L5 · Fold-aware layout** | — | — | **Native (S, R, C)** | Live book posture (`03-0-book.png`, `01b-half-open.png`) splits cleanly at vertical hinge; tabletop (`03-1-tabletop.png`, `05a/05b-tabletop.png`) keeps rail/artwork/directory above horizontal fold divider and controls/detail below. *(Physical hinge feel N/O.)* |
| **B7 · Fold continuity** | — | — | **Native (R)** | Live playback (`0:36→1:00→1:12`), Podcast detail, and `"Weekend"` draft (`editing/23–25`) survived flat↔book↔tabletop↔closed transitions without reset. |
| **B8 · Cover & inner displays** | — | — | **Native (R)** | `443dp` cover renders native compact single-pane layout across Light, Dark (`11a`), 200% (`11b`), Views (`13`), and Search (`14–16`); inner display renders full two-pane adaptive layout. |

**Platform fit formula — `(Looks + 2 × Behaves) ÷ 3`:**
- **Phone:** `(8.7 + 2 × 8.4) ÷ 3` = **8.5** (Strong; no cap)
- **Tablet:** `(8.8 + 2 × 8.2) ÷ 3` = **8.4** (Strong; no cap)
- **Foldable:** `(8.9 + 2 × 8.5) ÷ 3` = **8.6** (Strong; no cap)

---

## 4. Ten-Category Scores by Target

No checklist caps apply (0 verified blocker or major failures on any target). Stability sub-scores sit in the **Strong** band (`8.3–8.4`) identically across Light, Dark, and 200%, so Consistency & polish is bounded at `≤ 8.9` (non-binding). Responsiveness timings (`RESP-01`, `RESP-02`, `FOOT-02`) are N/O and noted on Interaction & feedback.

### A. Android Phone (`Pixel 7 · 411 × 914 dp` portrait / `914 × 411 dp` landscape)

| Category | Score | Evidence, Anchor & Limiting Factor | Principle |
|---|---:|---|---|
| **Typography** | **8.4** | Strong: crisp Roboto scale (`12–30sp`), 0 punctuation errors, smooth 200% scaling across every flow (`phone/large/*`). Held below Exemplary by dangling middot wrap (`Episode · Nov 5 ·` / `37:20`) in landscape Now Playing (`behaviour/03-rotated.png`). | `hierarchy`, `craft`, `accessibility` |
| **Hierarchy** | **8.3** | Strong: clear content-first squint test, single filled primary action per screen, subtle `Current Entry` tint + bar, clean contextual selection bar (`probes/02-f7-02-selected.png`). Tall dropped-action tier on 200% Podcast rows (`large/21`) and starter Views vs. `Latest Episodes` density keep it below Exemplary. | `content-first`, `hierarchy` |
| **Spacing & density** | **8.3** | Strong: even 8/16dp rhythm, 0 unclipped `<48dp` targets, thoughtful compact-landscape side-by-side keyboard editor (`editing/24-f6-03-rotated.png`). 200% Podcast rows leave only ~1.5 Episodes visible; 4-pill Sleep preset row sits slightly snug (`light/16-sleep.png`). | `craft`, `adaptability` |
| **Color & contrast** | **8.8** | High Strong: PodList blue `#2b50c8` / `#b8c4ff` used with restraint; all measured text 5.27–16.27:1 and functional non-text 3.87–11.06:1; **live Light HC verified on pixels** (`feedback/06→07`); color-blind redundant fallback artwork (`DF`/`MH`). Dark HC verified in code only (`inversePrimary` 5.27:1). | `color-restraint`, `accessibility` |
| **Iconography** | **8.5** | Strong: unified 24dp vector set with outline/filled nav pairs and distinct semantics (`ic_subscription_settings` vs `ic_settings`, `ic_played` vs `ic_unplayed`). Icon-only toolbar/row controls still rely on recognition or long-press tooltips. | `conventions`, `craft` |
| **Consistency & polish** | **8.5** *(stability 8.4; Light/Dark/200% equal)* | Strong: 0 cross-screen inventory mismatches, ≤ 0.5dp core shifts across 6 measured transitions, crisp 1dp dark popup borders and 2dp focus outlines, 9/9 stability tests OK. Landscape `Episode` wrap, unverified `FLOW-03`/`APPEAR-11`, and uncaptured pressed/reduced-motion states keep it below Exemplary. | `craft`, `stability` |
| **Clarity** | **7.8** | Strong (limiting category): plain copy, concrete helpers (`Trim silence` 2s example, `Switch and play`, `Server update required`), strong empty states, full TalkBack player identity. Held down most by the owner-fixed **artwork-only players**, where sighted listeners cannot distinguish Episodes sharing one podcast's art/initials (`DF` + `1/4`) at a glance. | `plain-language`, `feedback` |
| **Platform fit** | **8.5** *(Looks 8.7 · Behaves 8.4)* | Strong: Native L1–L3, B1–B2; Adapted B3 (true process-death recovery proven; Sharesheet/channels/shortcuts verified in code only). Landscape adapts bottom bar → rail smoothly. | `conventions`, `adaptability` |
| **Interaction & feedback** | **8.3** *(timings N/O)* | Strong: process-death draft recovery, multi-step Undo/Redo with offscreen reveal (`trim/*`, `reveal/*`), non-blocking 503 recovery, IME-first Back, gesture-yielding row swipes, keyboard shortcuts & focus rings. Physical timings, live drag-drop, arrow-key list nav, and live TalkBack remain N/O. | `forgiveness`, `feedback`, `keyboard-efficiency` |
| **Overall** | **8.4** | **Strong.** Calm, resilient, accessibility-disciplined Android phone client with zero verified checklist failures. Limiting category Clarity (`7.8` → ceiling `9.8`, non-binding) and unobserved physical timings/live assistive runs hold it just below Exemplary. | `content-first`, `forgiveness`, `character` |

### B. Android Tablet (`Pixel Tablet · 1280 × 800 dp` landscape / `800 × 1280 dp` portrait / `388 × 690 dp` freeform)

| Category | Score | Evidence, Anchor & Limiting Factor | Principle |
|---|---:|---|---|
| **Typography** | **8.6** | Strong: crisp Roboto scale, 0 punctuation defects, 592dp reading column cap (`TYPE-06`), clean 200% scaling without clipping (rail expands to 122dp for `Playlists`), no dangling middot wrap at tablet widths (`sim/tablet/light/15-expanded.png`). | `hierarchy`, `craft`, `accessibility` |
| **Hierarchy** | **8.5** | Strong: clear rail → directory → detail progression (`sim/tablet/light/00-start`, `11-queue`), standout 3-column wide Entries+Artwork+Transport (`fallback/tablet/10-queue.png`), persistent selection bar. Sparse empty left pane (`probes/20-local-start.png`) and distant left-header Undo during right-pane Settings edits (`reveal/tablet/06-undo-mono.png`) limit it. | `content-first`, `hierarchy` |
| **Spacing & density** | **8.4** | Strong: 592dp detail column, 560dp centered mini player/controls, bounded sheets, and seamless compaction to `388 × 690 dp` freeform (`probes/11-window-request.png`). Sparse 3-item directories leave broad empty columns; 200% rail `"Playlists"` label sits tight to rail edges (`large/02`). | `adaptability`, `craft` |
| **Color & contrast** | **8.8** | High Strong: identical verified Light/Dark/Fallback contrast discipline + live Light HC pixel verification (`tablet/feedback/06→07`). Same Dark HC code-only caveat. | `color-restraint`, `accessibility` |
| **Iconography** | **8.5** | Strong: consistent 24dp set across rail, toolbars, rows, and Now Playing; visible hover tint on icon controls (`11-hover.png`), though hover tooltip was not observed within 550ms. | `conventions`, `craft` |
| **Consistency & polish** | **8.4** *(stability 8.3; Light/Dark/200% equal)* | Strong: 0 inventory mismatches, ≤ 0.5dp core shifts across 6 transitions, clean freeform & portrait adaptation, 9/9 stability tests OK. Two-pane snackbars straddle the pane seam (`reveal/tablet/06`), directory Undo sits far from right-pane Settings, and hover tooltip at 550ms + `FLOW-03`/`APPEAR-11` remain unverified. | `craft`, `stability` |
| **Clarity** | **8.0** | Strong (limiting category): persistent two-pane context (`Latest Episodes`, `Preview of “Default”`, 3-column wide Entries beside Artwork) softens the artwork-only Now Playing ambiguity compared to Phone. Collapsed mini player and default 2-column Now Playing still require a click/tooltip to confirm which Episode of a show is playing. | `plain-language`, `feedback` |
| **Platform fit** | **8.4** *(Looks 8.8 · Behaves 8.2)* | Strong: Native L1–L4, B1–B2; Adapted B3–B5 (proven freeform compact resize, right-click context menus, hover tints, shortcuts); B6 N/O. Expanded tablet B4/B5 bar surfaces unverified hover tooltips, arrow-key list nav, rendered caption bar, and live inter-app drag-and-drop. | `conventions`, `adaptability` |
| **Interaction & feedback** | **8.2** *(timings N/O)* | Strong: all Phone forgiveness/feedback strengths plus anchored right-click menus (`11-right.png`), pointer hover tint (`11-hover.png`), and live freeform resize continuity (`11-window-request.png`). Held slightly below Phone on tablet/desktop expectations by unobserved hover tooltip at 550ms, untested arrow-key/PageUp-Down list navigation, and untested live drag-drop. | `keyboard-efficiency`, `forgiveness`, `feedback` |
| **Overall** | **8.4** | **Strong.** Genuinely adaptive tablet app — not a stretched phone — highlighted by its 3-column wide player and verified compact freeform resize. Limiting category Clarity (`8.0` → ceiling `10.0`, non-binding), two-pane Undo/snackbar proximity, and unverified pointer/keyboard/caption-bar details keep it short of Exemplary. | `adaptability`, `content-first`, `character` |

### C. Android Foldable (`Pixel 9 Pro Fold · 852 × 883 dp` inner / book / tabletop / `443 × 995 dp` cover)

| Category | Score | Evidence, Anchor & Limiting Factor | Principle |
|---|---:|---|---|
| **Typography** | **8.4** | Strong: crisp Roboto scale, 0 punctuation defects, 592dp reading cap, clean 200% scaling on both inner (`large/21`) and cover (`probes/11b-cover-large.png`). Held to 8.4 by the dangling middot wrap (`Episode · Nov 5 ·` / `37:20`) in 4-column tabletop Now Playing (`behaviour/03-1-tabletop.png`). | `hierarchy`, `craft`, `accessibility` |
| **Hierarchy** | **8.6** | Strong: `328dp`/`288dp` flat inner directory prioritizes Episode titles (`sim/fold/light/00-start`, `large/21`); book splits artwork & controls across vertical fold; tabletop places rail + directory/artwork cleanly above the fold divider and compact 56dp detail/controls below (`probes/05a-tabletop.png`); cover stays focused single-pane. Distant directory Undo in two-pane Settings limits it. | `content-first`, `hierarchy`, `adaptability` |
| **Spacing & density** | **8.5** | Strong: purpose-tuned geometry for all four window classes (852dp flat inner, vertical book, horizontal tabletop with 56dp compact lower header, 443dp cover across Dark & 200%). Same 200% Podcast action-row height and snug 200% rail label keep it below Exemplary. | `adaptability`, `craft` |
| **Color & contrast** | **8.8** | High Strong: identical verified contrast across inner and cover displays in Light, Dark, Fallback, and live Light HC (`fold/feedback/06→07`); crisp `outline` horizontal fold divider (`probes/05a-tabletop.png`). | `color-restraint`, `accessibility` |
| **Iconography** | **8.5** | Strong: consistent 24dp vectors across all postures and cover display; hover tint verified on inner display (`11-hover.png`), hover tooltip unobserved at 550ms. | `conventions`, `craft` |
| **Consistency & polish** | **8.5** *(stability 8.4; Light/Dark/200% equal)* | Strong: 0 inventory mismatches, ≤ 0.5dp core shifts across 6 transitions, seamless playback/detail/draft continuity across all four postures (`behaviour/03-*`, `editing/23–25`), 9/9 stability tests OK. Tabletop `Episode` middot wrap, two-pane seam-straddling snackbar (`reveal/fold/14-selected.png`), and unobserved mid-fold frame smoothness (`APPEAR-11`) hold it below Exemplary. | `craft`, `stability` |
| **Clarity** | **7.9** | Strong (limiting category): strong inner two-pane context and explicit tabletop fold divider; because 852dp inner width replaces Artwork with Entries (`fallback/fold/10-queue.png`) rather than showing 3 columns, sighted Episode-identity clarity sits between Phone and Tablet. | `plain-language`, `feedback` |
| **Platform fit** | **8.6** *(Looks 8.9 · Behaves 8.5)* | High Strong: Native L1–L5, B1–B2, B7–B8; Adapted B3–B5; B6 N/O. Rare, genuinely fold-aware book, tabletop, and cover adaptation proven live on emulator. Held below 9.0 by tabletop `Episode` wrap, unobserved physical hinge feel, hover tooltip at 550ms, untested arrow-key list nav, and untested freeform windowing on Fold. | `conventions`, `adaptability` |
| **Interaction & feedback** | **8.4** *(timings N/O)* | Strong: proven playback, detail, draft, and IME continuity across flat/book/tabletop/cover transitions + collapse/reopen (`fallback/fold/14–16`), plus process-death recovery, right-click menus (`11-right.png`), multi-step offscreen Undo reveal, and shortcuts. Unobserved timings, hover tooltip at 550ms, arrow-key list nav, and live drag-drop keep it below Exemplary. | `forgiveness`, `feedback`, `adaptability` |
| **Overall** | **8.5** | **Strong.** Standout Android foldable execution — every posture (flat, book, tabletop, cover) feels intentionally composed with live playback and draft continuity. Limiting category Clarity (`7.9` → ceiling `9.9`, non-binding), the tabletop `Episode` middot wrap, two-pane Undo/snackbar ergonomics, and unobserved physical/pointer details keep it just shy of Exemplary. | `adaptability`, `content-first`, `character` |

---

## 5. Ranked Findings & Highest-Impact Design Opportunities

*(No blocker or major checklist failures were found on any target. Findings are ranked by user impact.)*

| Rank | Severity / Type | Target(s) | Screen & Evidence Path | Measured Problem | ID / Principle | Likely Cause | Smallest Useful Fix |
|---:|---|---|---|---|---|---|---|
| 1 | **Minor · Owner-choice Clarity cost** | Phone, Tablet, Foldable | Mini player & Now Playing (`sim/*/light/15-expanded.png`, `fallback/*/1-expanded.png`) | When multiple Episodes share one podcast's cover or fallback initials (`DF` + `1/4`), sighted listeners cannot tell *which* Episode is playing at a glance without tapping `Episode`/`Entries` or triggering the artwork tooltip (TalkBack gets full identity). | `Clarity`, `feedback` (within owner-fixed artwork-led constraint) | Owner deliberately omits visible podcast/Episode titles; artwork tooltip requires long-press or sustained hover. | Keep titles hidden as required; ensure Chapter titles/artwork display prominently whenever available, reduce pointer hover-tooltip delay on Artwork, and consider showing a subtle hover/focus identity affordance on pointer devices. |
| 2 | **Minor · Visual polish defect** | Phone (landscape), Foldable (tabletop) | Now Playing `Episode` button (`phone/behaviour/03-rotated.png`, `fold/behaviour/03-1-tabletop.png`) | `"Episode · Nov 5 · 37:20"` wraps at 1.0× scale into `"Episode · Nov 5 ·"` / `"37:20"`, leaving an orphan middot at the end of line 1. | `Typography`, `craft` | [PlayerPresentation.kt:417-421](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/PlayerPresentation.kt#L417-L421) only stacks `Episode\nNov 5 · 37:20` when `fontScale >= 1.5f`, not in compact 2-column inline / 4-column tabletop cells. | Stack `Episode\nNov 5 · 37:20` whenever `compact` (landscape/tabletop) or narrow cell width applies, eliminating the orphan middot with zero vertical growth. |
| 3 | **Minor · Two-pane ergonomics** | Tablet, Foldable | Two-pane Settings + Undo/Snackbar (`reveal/tablet/06-undo-mono.png`, `reveal/fold/14-selected.png`) | While editing right-pane Settings, toolbar Undo sits in the far top-left `Views` directory header, and the confirmation snackbar centers across the full window straddling the pane divider. | `Hierarchy`, `feedback`, `craft` | Shell places `SnackbarHost` full-width and pins toolbar Undo to the directory top bar across two-pane mode. | Anchor two-pane snackbars within the active detail pane's width (centered under the 592dp detail column) and evaluate placing detail-scoped Undo in the detail top bar (or matching active pane) when a detail pane owns the edit. |
| 4 | **Minor · Input parity / Gap** | Tablet, Foldable | Podcast Episode row hover (`tablet/behaviour/11-hover.png`, `fold/behaviour/11-hover.png`) | Pointer hover shows circular button + row tint, confirming hover delivery, but no tooltip appeared within 550ms on `Play now` (long-press tooltip on `Back 15 seconds` passed `UiStabilityTest`). | `PTR-04` (N/O), `B4`, `discoverable-commands` | Compose M3 1.4 `TooltipBox` hover delay exceeds 550ms or `Mouse.java` hover event does not sustain Compose's hover timer. | Verify live pointer-hover tooltip latency on desktop/tablet hardware and ensure `ActionTooltip` responds predictably within standard ~500ms pointer hover timing. |
| 5 | **Implementation risk (code)** | Phone, Tablet, Foldable | Background sync worker ([AppModel.kt:744-770](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/AppModel.kt#L744-L770)) | Persistent server errors (e.g., 503 or offline) retry every fixed `60_000L` ms indefinitely without exponential backoff, jitter, or pausing when backgrounded. | `research/ui-implementation.md § 4`, `respect` | `while (isActive)` loop uses fixed `triggers.awaitNext(60_000L)` regardless of consecutive failure count. | Add bounded exponential backoff with jitter (e.g., 60s → 2m → 5m → 15m cap) on consecutive sync errors, reset immediately on `retrySync()`, network restore, or `onStart()`. |
| 6 | **Implementation risk (code)** | Phone, Tablet, Foldable | Dark High Contrast snackbar action ([MainActivity.kt:245-251](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L245-L251)) | Dark `inversePrimary` stays `#2b50c8` on `#e4e1e9` (`5.27:1`) when system contrast = `1.0`, below `color.md`'s 7:1 HC target (still passes AA 4.5:1); Dark HC was not pixel-captured. | `APPEAR-03`, `color.md`, `accessibility` | `PodListTheme` lerps `primary`, `error`, `onSurfaceVariant`, `outline`, `outlineVariant`, omitting `inversePrimary`. | Lerp Dark `inversePrimary` toward `#002781` (11.1:1 on `#e4e1e9`) by `amount`, and add a Dark High Contrast emulator capture. |
| 7 | **Minor · Spec/code drift** | Phone, Tablet, Foldable | Settings Swipe pickers ([SettingsScreen.kt:178-185](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-41/frozen/apps/android/app/src/main/kotlin/app/podlist/SettingsScreen.kt#L178-L185) vs. `docs/design/android.md:121`) | Code closes Swipe right/left pickers immediately on tap with `Cancel` (consistent with `Appearance` and `android.md:123`), contradicting `android.md:121` ("keep the picker open until Done"). | `conventions`, `craft` | Stale line in design doc after standardizing single-choice sheets. | Update `docs/design/android.md:121` to match the cleaner, consistent immediate-close single-choice behavior. |

### Highest-Impact Design Opportunity per Target

1. **Android Phone — Clean two-line metadata rhythm in compact Now Playing & leaner 200% Podcast rows:**
   - Fix `EpisodePlayerAction` to stack `Episode\nNov 5 · 37:20` cleanly in compact landscape (removing the orphan middot), and tighten 200% Podcast row action-tier vertical padding so at least 2 full Episodes remain scannable without losing 48dp targets.
   - *What a better side-by-side result demonstrates:* On `phone/behaviour/03-rotated.png`, `Episode` and `Nov 5 · 37:20` read as two balanced lines with no trailing `·`; on `phone/large/21-f2-02-podcast.png`, two complete Episodes sit comfortably above the mini player while preserving every 48dp target and zero clipping.
2. **Android Tablet — Detail-anchored feedback & verified desktop input parity:**
   - Center two-pane snackbars under the 592dp detail pane, bring detail-scoped Undo closer to the edited pane, and verify pointer-hover tooltips (~500ms), arrow-key list navigation (`LIST-07`), PageUp/PageDown (`KEY-07`), live OPML drag-and-drop, and desktop caption-bar clearance on a windowed build.
   - *What a better side-by-side result demonstrates:* On `reveal/tablet/06-undo-mono.png`, the confirmation snackbar sits directly below the Settings column instead of straddling the pane seam, and `tablet/behaviour/11-hover.png` shows an anchored `"Play now"` tooltip beside the hovered control without obscuring the row title.
3. **Android Foldable — Tabletop Now Playing label precision & physical-hardware verification:**
   - Apply the same structured two-line `Episode\nNov 5 · 37:20` fix to the 4-column tabletop Now Playing bar (`fold/behaviour/03-1-tabletop.png`), align two-pane snackbars with the detail pane (`reveal/fold/14-selected.png`), and capture Dark High Contrast + live arrow-key/hover-tooltip/physical-hinge timings on a hardware foldable.
   - *What a better side-by-side result demonstrates:* In tabletop Now Playing, all four action tiles share balanced visual symmetry with no orphan middot, while preserving the already-excellent hinge separation, cover-display adaptation, and live playback/draft continuity.
