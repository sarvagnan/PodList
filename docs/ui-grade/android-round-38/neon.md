# PodList for Android — Independent UI Audit (Round 38 · Neon)

**Disclosures:**
- **Prior score / memory exposure:** None. No prior PodList reviews, grades, issue trackers, git history, or automatic startup memory were consulted.
- **Methodology & sources:** Full audit per `~/Documents/UI_Guidelines` (`0c0e8dd`: `CRITIQUE.md`, `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md`, `guidelines/principles.md`, `guidelines/anti-patterns.md`, `guidelines/color.md`, `guidelines/exemplars.md`, `examples/gallery/android.md`, `examples/grades/README.md`, `examples/grades/platform-fit/android.md`, `research/android-platform.md`, `research/material-expressive-and-fluent.md`, `research/ui-implementation.md`, `research/cross-platform-ui-construction.md`, `research/swiftui-construction.md`). App source, test assertions, and design docs were read exclusively from `podlist-grading/android-38/frozen/`.
- **Image inspection & tree reliance:** **90 PNG screenshots** were opened and visually inspected directly (2 calibration screenshots + **88 PodList screenshots** spanning APKsim `visual` Light/Dark/Setup and Emulator `behaviour`, `dark`, `large`, `editing`, `probes`, `lifecycle`, `feedback`, `supplement`, `fallback`, `settings`, `audio`, `trim`, and `reveal` across Phone, Tablet, and Foldable). Programmatic audits scanned all **885** image/tree pairs (708 UI Automator XMLs and 177 APKsim Compose JSONs) for accessibility semantics, touch-target bounds, scroll clipping, layout deltas, and punctuation, plus direct PNG pixel sampling for WCAG 2 contrast. Any screen not opened directly relies on its XML/JSON tree and logs; unobserved behaviors are marked `N/O`.

---

## Calibration

Scored fresh on the seven visual categories **before** viewing any PodList evidence, comparing [02-project-headings.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png) and [30-settings-menus-and-shortcuts.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png):

| Category | Things 02 (calm personal) | BBEdit 30 (dense pro) |
|---|---:|---:|
| Typography | **9.1** | **8.0** |
| Hierarchy | **9.2** | **8.1** |
| Spacing & density | **9.0** | **8.0** |
| Color & contrast | **8.3** | **8.4** |
| Iconography | **8.6** | **6.6** |
| Consistency & polish | **8.9** | **7.8** |
| Clarity | **9.0** | **8.2** |
| *7-category mean* | *8.87* | *7.87* |

*(Calibration rationale: Things 02 earns Exemplary marks on type, hierarchy, spacing, and clarity for its quiet monochrome discipline, with minor deductions for the low-contrast trial pill, symbol-only footer controls, and bottom-clipped continuation line. BBEdit 30 earns Strong marks for dense, aligned expert configuration, held back by mixed skeuomorphic sidebar illustrations, two truncated menu column names, straight `...` ellipses, and a top-clipped sidebar row.)*

---

## 1. Frame, Evidence, Measurements & Cross-Screen Inventory

### Frame

- **Primary task:** Find podcast Episodes through Views or Library, organize listening in Playlists, and control playback locally on one device or synced with a private PodList server.
- **Targets (graded independently):**
  1. **Android phone** — Pixel 7 emulator (`1080 × 2400` @ 420 dpi, `411.4 × 914.3 dp`, Compact portrait / Expanded landscape; signals L1–L3, B1–B3).
  2. **Android tablet** — Pixel Tablet emulator (`2560 × 1600` @ 320 dpi, `1280 × 800 dp`, Large landscape / Medium portrait; signals L1–L4, B1–B6).
  3. **Android foldable** — Pixel 9 Pro Fold emulator (`2076 × 2152` @ 390 dpi, `851.7 × 882.9 dp` inner Expanded, plus book/tabletop half-open postures and `1080 × 2424` Compact cover; signals L1–L5, B1–B8).
- **Era:**
  - *Running releases:* Emulator platform captures on **Android 16 (API 36)** Google APIs x86_64 (SwiftShader, English); APKsim visual captures on **Android 17 (API 37)**.
  - *Build:* Identical debug APK v0.1.0 (`SHA-256: 1c9820b93ed1824e995ff7bd4efab41b2061843d71fd6013ad70d363b3c6cab5`), working tree based on `86a7c561`, `compileSdk 37.2`, `targetSdk 37`, `minSdk 34`, Compose BOM `2026.09.00`, Material 3 `1.4.0` (standard M3, not Expressive — optional on Android).
  - *Build kind:* **Current build** (edge-to-edge enforced; predictive Back enabled via `enableOnBackInvokedCallback="true"`).
  - *Settings in effect:* Light (100%), Dark (100%), Light 200% nonlinear system font scale (`large/`), and Light High Contrast (`contrast = 1.0` via `UiModeManager` in `feedback/07`).
- **Posture:** Sovereign personal listening app with transient Now Playing sheet, Add/Sleep/Settings sheets, and quick playback adjustments.
- **Audience:** Newcomer through perpetual intermediate (discoverable touch flows with power-user keyboard shortcuts, multi-select, Views, and Rewind).
- **Nearest exemplar:** **Things 3** for calm personal-tool density, restrained semantic color, and plain-spoken copy; **BBEdit** for keeping context beside work, comprehensive Undo/Redo, and data safety (applied strictly through Android conventions, never Mac idioms).
- **Character & owner-fixed choices:**
  1. Three equal top-level destinations (**Views · Playlists · Library**) in bottom bar (compact) or navigation rail (≥600 dp). *(Owner-fixed)*
  2. Domain terminology (**Views**, **Playlists**, **Entries**, **Episodes**, **Library**, **Download Rule**, **Listening Timeline**). *(Owner-fixed)*
  3. **PodList blue (`#2b50c8`)** seed palette over calm lavender-tinted neutral Material 3 light/dark surfaces. *(Owner-fixed)*
  4. **Artwork-led mini and expanded players without visible podcast or Episode names** (relying on artwork, `n/total` badge, Chapter name when present, on-demand tooltip, and `Episode · Date` link; full names retained for screen readers). *(Owner-fixed)*
  5. Crisp hairline-divided single-column Episode/Settings lists, centered to 592 dp max reading width on wide screens, with geometric corner-pattern initials tiles when publisher artwork is absent.

### Runtime Reconciliation & Parity (`comparison.tsv`)

All 93 anchor comparisons across Phone, Tablet, and Foldable in [comparison.tsv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/android-38/comparison.tsv) match within **0.00–0.41 dp** (well under the 2.0 dp threshold; zero missing anchors). Per `BRIEF.md`:
- Settled 100% Light and Dark app visuals were judged from APKsim `visual` rows (`sim/`).
- System bars, edge-to-edge clearance, IME insets, focus rings, pointer hover/right-click, 200% scaling, High Contrast, process death, rotation, and all foldable postures/cover flows were judged exclusively from Emulator frames and UI Automator XMLs.

### Specific PodList Images Visually Inspected (88 PNGs)

- **Phone (46 PNGs):**
  - *APKsim (`sim/phone/`):* `setup/01-welcome.png`, `setup/02-server.png`, `setup/03-first.png`, `light/11-queue.png`, `light/15-expanded.png`, `light/16-sleep.png`, `light/18-entries.png`, `light/30-library.png`, `light/31-podcast.png`, `light/32-episode.png`, `light/33-add-from-detail.png`, `light/50-settings.png`, `dark/12-actions.png`, `dark/15-expanded.png`, `dark/32-episode.png`, `dark/50-settings.png`.
  - *Emulator (`phone/` & passes):* `behaviour/03-rotated.png`, `dark/21-f2-02-podcast.png`, `dark/21a-search-tapped.png`, `large/02-f4-02-expanded.png`, `large/12-f1-03-actions.png`, `large/21-f2-02-podcast.png`, `large/33-settings.png`, `editing/03-listening.png`, `editing/06-new-view.png`, `editing/11-f5-02-query.png`, `editing/24-f6-03-rotated.png`, `probes/03-f7-03-ctrl-a.png`, `probes/08-f8-02-history.png`, `probes/09-f8-03-timeline.png`, `probes/20-local-start.png`, `probes/20a1-guide-add.png`, `probes/20b-hide.png`, `probes/20e-direct-add.png`, `lifecycle/03-f9-03-reopen.png`, `feedback/01-duplicate.png`, `feedback/04c-after-snackbar.png`, `feedback/07-contrast-requested.png`, `feedback/11a-light-next.png`, `feedback/12-dark-tab.png`, `feedback/17-shortcuts.png`, `fallback/phone/1-expanded.png`, `fallback/phone/2b-error.png`, `settings/phone/02a-volume-after.png`, `trim/phone/02-trim.png`, `reveal/phone/02-undo.png`.
- **Tablet (21 PNGs):**
  - *APKsim (`sim/tablet/`):* `setup/03-first.png`, `light/11-queue.png`, `light/15-expanded.png`, `light/18-entries.png`, `dark/32-episode.png`.
  - *Emulator (`tablet/` & passes):* `behaviour/03-rotated.png`, `behaviour/07-rotated.png`, `behaviour/11-hover.png`, `behaviour/11-right.png`, `large/02-f4-02-expanded.png`, `large/33-settings.png`, `editing/03-listening.png`, `editing/06-new-view.png`, `probes/20-local-start.png`, `probes/21-empty-library.png`, `feedback/04-undo.png`, `feedback/07-contrast-requested.png`, `supplement/tablet/18-toolbar.png`, `fallback/tablet/11-switch.png`, `settings/tablet/06-dark.png`, `reveal/tablet/04-redo.png`.
- **Foldable (21 PNGs):**
  - *APKsim (`sim/fold/`):* `setup/03-first.png`, `light/15-expanded.png`, `light/18-entries.png`, `dark/11-queue.png`.
  - *Emulator (`fold/` & passes):* `behaviour/03-0-book.png`, `behaviour/03-1-tabletop.png`, `behaviour/03-2-closed.png`, `behaviour/07-1-tabletop.png`, `behaviour/11-hover.png`, `behaviour/11-right.png`, `large/02-f4-02-expanded.png`, `large/33-settings.png`, `editing/03-listening.png`, `probes/05b-tabletop-scrolled.png`, `probes/11a-cover-dark.png`, `probes/11b-cover-large.png`, `probes/14-cover-search.png`, `probes/16-cover-results.png`, `probes/20-local-start.png`, `supplement/fold/19-redone.png`, `settings/fold/07-enlarged.png`.

*(Total PodList PNGs directly opened: 46 Phone + 21 Tablet + 21 Foldable = **88 PNGs**; plus 2 calibration PNGs = **90 total**.)*

### Flows & Automated Pass Outcomes

| Pass / Flow | Phone | Tablet | Foldable | Key Verified Facts & Discrepancies |
|---|---|---|---|---|
| **Setup / Light / Dark / Player (F1–F4)** | Pass | Pass | Pass | Paused restore on launch; F1 Play/Pause holds row controls at **0.00 dp** delta (`followup.log`); F2 Podcast/Episode/Add sheets + dark arrival without IME (`phone/dark/21` closed → `21a` open after tap → `21b` dismissed); F3 View/Add; F4 Now Playing/Sleep/Entries/Switch Playlist. |
| **Large (200% system font scale)** | Pass | Pass | Pass | All labels wrap cleanly; `Listening Timeline` adapts to `Timeline` (keeping spoken `"Listening Timeline"`); Episode row moves `Add`/`Play` below progress bar; Fold 200% toolbar wraps actions cleanly onto tier 2 (`fold/large/33-settings.png`). |
| **Behaviour (rotation, posture, hover, right-click)** | Pass | Pass | Pass | Live playback advances across rotation (`phone/03-rotated`, `tablet/03-rotated`) and all Fold postures (`03-0-book` 0:38 → `03-1-tabletop` 1:02 → `03-2-closed` 1:14 → `03-3-flat` 1:31). Tabletop Podcast splits cleanly across horizontal fold (`07-1-tabletop`, `probes/05b-tabletop-scrolled`). Tablet & Fold `11-hover` show row + circular Play hover fills (no tooltip yet at 550 ms); `11-right` opens bordered context menu (`Play now`, `Add to a Playlist`, `Select Episode`). |
| **Editing (Settings, Stats, F5 Search, F6 Draft)** | Pass | Pass | Pass | Populated `Listening stats` (`03-listening.png`) reached on all three targets! F5 Search keeps persistent floating label and results above IME. F6 keeps `"Weekend"` across rotation/cover-close (`24-f6-03`) and reopen (`26-f6-05`). **Important distinction:** `extra.log` confirms F6 `am kill` did **not** kill the process (PIDs remained `5031` / `5150` / `5199`), so F6 proves background/reopen only. |
| **Lifecycle (F9 process death)** | Pass | Pass | Pass | `lifecycle.log` proves **genuine OS process death** on all three devices: PID `12191 → none → 12407` (Phone), `12249 → none → 12469` (Tablet), `14488 → none → 14707` (Foldable), restoring `"Outdoors"` Playlist draft intact (`03-f9-03-reopen`). |
| **Feedback (F10) & Supplement (`18–20`)** | Pass | Pass | Pass | Inline duplicate error (`There’s already a Playlist called “Default”.`); `Ctrl+Z` / `Ctrl+Shift+Z` toggle `"Outdoors"` ↔ Trash; `04/04b` snackbar owns Redo while toolbar Redo stays hidden, `04c` reveals toolbar `Redo: Restore Playlist “Outdoors”` + focuses `+` with `"New Playlist"` tooltip below; `07-contrast-requested` measurably darkens rendered pixels (`#2b50c8 → #002781`, 12.40:1); `09..13` Tab/Shift+Tab traverse past tabs onto `Find Episodes` with high-contrast 2dp focus rings; `supplement/18..20` prove toolbar Redo restores `"Outdoors"` cleanly. |
| **Probes (multi-select, local guide, Fold cover)** | Pass | Pass | Pass | `Ctrl+A` selects all 5 Episodes with checkboxes + bottom action bar; local `20/20a/20b` verify Getting started, 200% wrap, Hide, and empty-Library `Add podcasts` (including Phone 200% `20a1`/`20e`); Fold cover `14..16` select-all replaces `"quiet"` cleanly without doubling. |
| **Fallback (no-cover server, HTTP 503, shortcuts)** | Pass | Pass | Pass | Geometric corner-pattern initials tiles (`DF`, `MH`); HTTP 503 (`no-cover-server.log`) triggers snackbar `"The server couldn’t sync. Showing local data. | Try again"` with **0.00 dp** queue/mini-player movement (`2a→2b→2c`); `Ctrl+P` toggles play/pause; `Ctrl+F` collapses player and focuses search (`r` filters 15→12, `Delete` restores 15); `Play next` increments queue 4→5; `Entries` & `Switch to Commute` keep IME closed (`ime shown False`); Phone 200% Add podcasts Back dismisses IME first (`15-1-back`) then returns to Views (`15-2-back`); Fold collapse/reopen/Entries keeps IME closed. |
| **Settings / Audio / Trim / Reveal (local audio)** | Pass* | Pass | Pass | Local profile enables Volume boost, Normalize volume, Mono audio, Trim silence, Enhance speech (vs protocol-11 `"Audio effects unavailable"` in `light/50-settings`); XML confirms checked-state flips (`false → true`); empty Listening stats reached; **nuance:** in `audio/phone/`, Settings returned already scrolled past Trim silence (script did not tap Trim silence — **not** an app defect); dedicated `trim/<target>/` and `reveal/<target>/` passes prove Trim silence sheet (`Off/Gentle/Balanced/Aggressive`), selecting `Gentle`, scrolling far away, and `Ctrl+Z`/`Ctrl+Shift+Z` scrolling `Trim silence` right back into view with updated values (`Off`/`Gentle`) on all three targets! |
| **Tests (`tests.txt` & `checks/`)** | 9/9 + 659/659 | 9/9 + 659/659 | 9/9 + 659/659 | Instrumented `UiStabilityTest` (8 tests: platform AX nodes at 1×/2×, clipped condition semantics, enlarged Add/Sleep sheets, first-progress row stability across 411/436/592dp) + `SheetFeedbackTest` (1 test: sheet snackbar never overlaps radio options and sits above `Done`) pass on all 3 emulators. JVM `checks/` (61 XML suites, 659/659 tests, 0 failures) include 86 `AdaptiveLayoutTest` assertions (simulated window/hinge states) and 7 `UiPerfReviewFixesTest` assertions (chart axis ticks, EntryMove undo symmetry, HTML show notes, artwork disk cache recovery, failed chapter cover reset). |

### Reproducible Measurements

#### 1. Pixel Contrast Sweep (WCAG 2 sRGB on Decoded PNGs — Android targets: 4.5:1 text, 3:1 large text & non-text)

| Element & Role | Evidence PNG & Patch `(x,y,w,h)` | FG / BG Hex | Ratio | Verdict |
|---|---|---|---:|---|
| Light primary heading (`Views`) | `sim/phone/setup/03-first.png` `(42,180,200,90)` | `#1b1b21` / `#faf8ff` | **16.27:1** | Pass |
| Light secondary metadata | `sim/phone/setup/03-first.png` `(42,405,420,55)` | `#46464f` / `#faf8ff` | **8.86:1** | Pass |
| Light PodList blue label (`Sleep`) | `sim/phone/light/15-expanded.png` `(730,1840,120,50)` | `#2b50c8` / `#f4f3fc` | **6.18:1** | Pass |
| Light primary button (`Play`/`Resume`) | `sim/phone/light/15-expanded.png` `(450,1500,180,140)` | `#ffffff` / `#2b50c8` | **6.81:1** | Pass |
| Light tonal button (`Play next`) | `sim/phone/light/33-add-from-detail.png` `(440,2170,270,120)` | `#171b2c` / `#dfe1f9` | **13.24:1** | Pass |
| Light multi-select secondary text | `phone/probes/03-f7-03-ctrl-a.png` `(120,1030,550,70)` | `#46464f` / `#dfe1f9` | **7.24:1** | Pass |
| Light multi-select bottom bar label | `phone/probes/03-f7-03-ctrl-a.png` `(300,2260,220,50)` | `#2b50c8` / `#dfe1f9` | **5.28:1** | Pass *(lowest enabled text)* |
| Light error text (duplicate name) | `phone/feedback/01-duplicate.png` `(80,540,620,50)` | `#ba1a1a` / `#faf8ff` | **6.13:1** | Pass |
| Light snackbar text / `Try again` action | `fallback/phone/2b-error.png` `(60,1800,960,120)` | `#f2f0fa` & `#b8c4ff` / `#303038` | **11.60 / 7.71:1** | Pass |
| Light Switch OFF thumb/outline | `sim/phone/light/50-settings.png` `(890,1210,160,100)` | `#777680` / `#e3e1eb` | **3.46:1** | Pass *(lowest enabled non-text)* |
| Light Sleep pill outline / Seekbar track | `sim/phone/light/16-sleep.png` `(42,1590,180,130)` | `#777680` / `#f4f3fc` | **4.07:1** | Pass |
| Light progress track (plain / selected)* | `phone/tablet/fold` `probes/02-f7-02-selected.png` | `#777680`/`#666672` / `#faf8ff`/`#dfe1f9` | **4.25 / 4.39:1** | Pass |
| Dark primary time (`0:03`) & secondary | `sim/phone/dark/15-expanded.png`, `32-episode.png` | `#e4e1e9` & `#c7c5d0` / `#1a1b23` & `#121318` | **13.26 / 10.89:1** | Pass |
| Dark primary button (`Play`/`Resume`) | `sim/phone/dark/15-expanded.png` `(450,1500,180,140)` | `#002781` / `#b8c4ff` | **7.70:1** | Pass |
| Dark accent text (`Sleep`) | `sim/phone/dark/15-expanded.png` `(730,1840,120,50)` | `#b8c4ff` / `#1a1b23` | **10.10:1** | Pass |
| Dark tonal button (`Play next`) | `sim/phone/dark/33-add-from-detail.png` `(440,2170,270,120)` | `#dfe1f9` / `#434659` | **7.20:1** | Pass |
| Dark Switch OFF / Popup menu border | `sim/phone/dark/50-settings.png`, `12-actions.png` | `#918f9a` / `#33343d` & `#1e1f27` | **3.88 / 5.15:1** | Pass |
| Artwork badge `1/4` (Light / Dark) | `sim/phone/light/15-expanded.png`, `dark/15-expanded.png` | `#f2f0fa`/`#303038` & `#303038`/`#e4e1e9` | **11.60 / 10.12:1** | Pass |
| Fallback initials tiles (`DF` / `MH`) | `fallback/phone/1-expanded.png`, `2-expanded.png` | `#ffffff` / `#274baa` & `#874021` | **7.86 / 7.54:1** | Pass |
| High Contrast Light (`contrast=1.0`) | `phone/feedback/07-contrast-requested.png` | `#002781` & `#1b1b21` / `#faf8ff` | **12.40 / 16.27:1** | Pass |
| Focus rings (Light / Dark / High Contrast) | `feedback/09..12` + `focus-measurements.log` | `#2b50c8`, `#b8c4ff`, `#002781`, `#171b2c` | **5.55–12.40:1** | Pass |

*\*Note on `measurements.log` line 35:* `measure.py` reported `ratio 1.32` on Fold's selected row because `Counter.most_common(2)` at 390 dpi sampled a 1-pixel antialiased edge (`#c4c5d9`) alongside `#dfe1f9`. Direct vertical inspection of the full column on `fold/probes/02-f7-02-selected.png` (`y=1049..1059`) confirms the solid interior track pixel is `#666672` against `#dfe1f9` (**4.39:1**), identical to Phone and Tablet!

#### 2. Accessibility Tree & Touch-Target Audit (All 708 Emulator XMLs)

- **Genuine (unclipped) unnamed clickable/checkable controls:** **0** across Phone, Tablet, and Foldable.
- **Scroll-edge clipped slivers** (recorded separately per `BRIEF.md`): **54** total occurrences across 708 XMLs where a partially scrolled-off `LazyColumn` row's container edge remained 1–96 px inside the viewport after its child `TextView` scrolled out of view (e.g., `phone/editing/04-back.xml`, `settings/tablet/03-listening-row.xml`, `fold/editing/10-f5-01-search.xml`). None are genuinely unnamed actions.
- **Genuine (unclipped) touch targets `< 48 dp`:** **0** across Phone, Tablet, and Foldable. Every unclipped icon button, text button, row, tab, and switch meets `≥ 48 × 48 dp`.
- **Redundant `"button"` in accessibility labels:** **0**.
- **Straight punctuation (`" ' ... --`) in app copy:** **0** across all 708 XMLs and all 678 lines of `strings.xml`.

### Cross-Screen Inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples / help |
|---|---|---|---|---|---|---|---|---|
| **Welcome / Server setup** | None | Inline red `InlineError` below field (`ServerScreen.kt`) | None | Toolbar / snackbar on Discard draft | None | None | Filled trailing pill (`Start on this device` / `Check and connect`) | Helper sentence below field (`For example, https://podlist.example`) |
| **Views & Library (roots)** | Snackbar above mini player + nav | Sync error snackbar (`The server couldn’t sync… \| Try again`) | None | Snackbar Undo (takes priority), then reserved top-bar Undo/Redo slot | Plain sentence + tonal CTA (`Add podcasts`) | None | Top-bar `+` (New View / Add podcasts) & Episode row `Add` / `Play` | Skippable 3-step `Getting started` card (Views root); adjacent pane guidance (Tablet/Fold empty Library) |
| **Playlists & Queue** | Snackbar above mini player (`Created…`, `Moved…`, `Restored…`) | Inline field error on duplicate/empty name (`feedback/01`) | None | Snackbar Undo/Redo → reserved top-bar Undo/Redo slot | Plain sentence + tonal CTA (`Find Episodes` / `Show Entries`) | None | Top-bar `+`, inline `Play from here`, `⋮` `Entry actions` | `Listening Timeline` header explains Rewind preview & cancel |
| **Podcast & Episode detail** | Snackbar above mini player (`Subscribed to…`, `Added 1 Entry…`) | Inline row retry or header error (code) | None | Snackbar Undo → top-bar Undo slot | Plain sentence (no episodes) | None | Filled `Resume` / `Play now` (Episode); `Subscribe` or `✓` (Podcast) | `Show podcast details` toggle; `In your Playlists` status |
| **Now Playing & Sheets (Add, Sleep, Trim)** | Sheet-scoped feedback above commit row (`SheetFeedbackTest`) | Inline red `InlineError` under numeric/name field | None | Sheet-scoped Undo or global Undo after close | None | Modal bottom sheet scrim | Filled `Play`/`Pause`; trailing filled `Done`/`Start timer` or tonal `Play next`/`Play last` | Subtitle explanations under headings (`Shorten long pauses…`, `Already in this Playlist…`) |
| **Settings & Listening stats** | Snackbar above nav (`Set…`, `Restored Trim silence to…`) | Protocol-11 section notice (`Audio effects unavailable`) | None | Snackbar Undo/Redo + auto-scroll into view (`trim`/`reveal`) → top-bar Undo/Redo | Plain sentence + tonal CTA (`Find something to play`) | None | Live-apply switches & choice sheets (`Done` button) | One-line section/row descriptions; `(i)` info buttons on stats; `Help → Keyboard shortcuts` & `Getting started` |

**Inventory mismatches & classification:**
1. **Minor mismatch (Consistency):** In `SettingsScreen.kt:163-170`, tapping a choice in the `Swipe right` / `Swipe left` `EditorSheet` immediately dismisses the sheet (`swipeDirection = null`), whereas sibling `EditorSheet` pickers (`Appearance`, `Check feeds`, `Keep deleted Playlists`, `Trim silence`) apply live and stay open until the user taps `Done` or Back. *(Minor polish defect — code-verified, unobserved live for swipe sheets.)*
2. **Minor mismatch (Copy/punctuation):** In `strings.xml`, `view_name_duplicate` (`There’s already a View called %1$s.`) omits curly quotes around the name, whereas `m4_playlist_duplicate` (`There’s already a Playlist called “%1$s”.`) quotes it; similarly, `this device` (lowercase in Welcome/Server) vs `This Device` (capitalized in Settings/Downloads). *(Minor polish defect.)*
3. **Doc-vs-implementation note (Design preference, not a defect):** `docs/design/android.md:79` specifies a tonal icon button for Episode-row `Play/Pause`, whereas `PodListScreens.kt:652` renders a plain `IconButton` via `ActionIcon`. Visually, the plain icon button keeps Episode rows calmer and leaves Episode detail's filled `Resume`/`Play now` and player Play/Pause as the sole prominent accents.
4. **Evidence gaps (not defects):** No real-hardware frame timings (`RESP-01`, `RESP-02`, `FOOT-02`), no live TalkBack or Switch Access session, no Remove Animations (`APPEAR-05`) or Dark + High Contrast runtime capture, no split-screen/desktop-windowing or connected-display run on Tablet/Fold, no live drag-and-drop or OPML drop execution, no live Sharesheet/notification-permission/download run, and no concurrent late-arrival typing stress test (`FLOW-03`).

---

## 2. Core Checklist & Android Platform Signals

### Core Checklist (All 81 IDs)

Mac-only (`mac-checklist.md`) and web-only (`web-checklist.md`) checks are **N/A → Android target** and excluded from coverage. Coverage = `(pass + fail) / (pass + fail + N/O)`.

| Target | Pass | Fail | N/O | N/A | Applicable | Coverage |
|---|---:|---:|---:|---:|---:|---:|
| **Android Phone** | 49 | 0 | 22 | 10 | 71 | **69.0%** (49/71) |
| **Android Tablet** | 51 | 0 | 22 | 8 | 73 | **69.9%** (51/73) |
| **Android Foldable** | 51 | 0 | 22 | 8 | 73 | **69.9%** (51/73) |

**Failures:** **None (0 blocker · 0 major · 0 minor)** among verified items on any target.

#### Complete Core ID Accounting (Phone baseline + explicit Tablet & Foldable differences)

| Group | IDs | Phone | Tablet | Foldable | Evidence Summary |
|---|---|---|---|---|---|
| **Flow stability** | `FLOW-01`, `FLOW-02`, `FLOW-04`, `FLOW-06`, `FLOW-07` | **pass** | **pass** | **pass** | 0.00 dp movement on F1 Play/Pause & HTTP 503 sync error (`fallback/2a..2c`); focus/IME stability (`fallback/10,13,16`, `phone/dark/21..21b`); follow-ups above IME/player (`feedback/01,04`, `SheetFeedbackTest`); no empty shells (`probes/20b,21`); consistent action positions. |
| | `FLOW-03` | **N/O** | **N/O** | **N/O** | Code guards drafts (`clearIfUnchanged`, `cancelSearch`), but no emulator run injected a delayed async reply mid-typing. |
| | `FLOW-05` | **N/A** | **pass** | **pass** | **Diff:** Phone has no side-by-side peer panels; Tablet & Fold align directory/detail top baselines (`sim/tablet/setup/03-first`, `fold/large/33-settings`) and Fold tabletop centers stacked columns (`07-1-tabletop`). |
| **Keyboard** | `KEY-04`, `KEY-06`, `KEY-08` | **pass** | **pass** | **pass** | Logical Tab/Shift+Tab with 5.55–12.40:1 focus rings (`feedback/09..13`); international-safe `Ctrl+F/P/A/Z/Shift+Z`; in-app Help sheet (`feedback/17-shortcuts`) matching `Meta+/` panel; no bare-key typing traps (`fallback/5a-key-r`). |
| | `KEY-01`, `KEY-07` | **N/O** | **N/O** | **N/O** | Partial keyboard coverage strong, but full end-to-end keyboard-only audit of all sheets/menus and PageUp/Home/End scrolling were not run. |
| **Dialogs & sheets** | `DLG-01`, `DLG-04`, `DLG-07`, `DLG-09` | **pass** | **pass** | **pass** | Undoable snackbars instead of alerts; system Back dismisses sheets/menus/IME cleanly (`fallback/15-1-back`); sheets never mix Cancel+Done+Back (`trim/02-trim`, `light/16-sleep`, `light/33-add`); single-layer bordered popups at source (`dark/12-actions`, `fallback/tablet/11-switch`, `behaviour/11-right`). |
| | `DLG-02`, `DLG-03`, `DLG-05` | **N/O** | **N/O** | **N/O** | No `AlertDialog` or destructive confirmation screen captured live (code shows concise permission alert & error-colored destructive actions). |
| **Controls** | `CTRL-03`, `CTRL-04`, `CTRL-05`, `CTRL-06`, `CTRL-07` | **pass** | **pass** | **pass** | Persistent floating `OutlinedTextField` labels on all inputs; bounded widths + timely inline validation (`feedback/01`, `UiStabilityTest` Sleep validation); standard M3 button states/hierarchy (`behaviour/11-hover`); clean menu grouping; explicit search scope + clear button (`editing/11`, `fold/probes/14`). |
| | `CTRL-02` | **N/A** | **N/A** | **N/A** | No hierarchical parent/child checkboxes. |
| | `CTRL-08` | **N/O** | **N/O** | **N/O** | No long OPML import/download progress captured live (determinate progress verified in code only). |
| **Lists** | `LIST-02`, `LIST-06` | **pass** | **pass** | **pass** | Contextual headings on every list; persistent nav/directory/queue selection highlights and radio-button option marks. |
| | `LIST-01`, `LIST-04`, `LIST-05` | **N/A** | **N/A** | **N/A** | Single-column feeds/lists (Android clause); no multi-column tables or persistent tree disclosures. |
| | `LIST-03`, `LIST-07` | **N/O** | **N/O** | **N/O** | View sorting not exercised live; hardware arrow-key list traversal not exercised (touch tap & `Ctrl+A` verified). |
| **Data safety** | `DATA-01`, `DATA-04`, `DATA-05` | **pass** | **pass** | **pass** | F6 rotation/background + F9 genuine OS process death (`lifecycle.log` PID changes) preserve drafts; Undo/Redo works via shortcuts, snackbar, and toolbar (`feedback`, `supplement`, `trim`); `trim`/`reveal` scroll restored offscreen `Trim silence` back into view on all three devices. |
| | `DATA-06` | **N/O** | **N/O** | **N/O** | Code saves `BrowsingContext` to SQLite, but cold relaunch preserving populated scroll/selection was not run. |
| **Drag & drop** | `DRAG-01`, `DRAG-03`, `DRAG-05`, `DRAG-06` | **N/O** | **N/O** | **N/O** | Drag handles, `Move up`/`Move down` equivalents, `EntryDragging.kt` autoscroll/drop lines, and OPML `dragAndDropTarget` exist in code/UI, but no live drag gesture was executed. |
| **Pointer** | `PTR-04` | **pass** | **pass** | **pass** | Live action-specific tooltip rendered on focus (`feedback/04c` `"New Playlist"`), and every icon button + player artwork wraps `ActionTooltip` (`EditorComponents.kt:336-377`). *(Note: 550 ms hover probe predates M3's default hover tooltip delay.)* |
| | `PTR-03` | **N/O** | **N/O** | **N/O** | Cursor shape changes and scroll-wheel/drag pointer gestures not observed. |
| **Appearance** | `APPEAR-03`, `APPEAR-04`, `APPEAR-09`, `APPEAR-10`, `APPEAR-11` | **pass** | **pass** | **pass** | Light, Dark, and verified High-Contrast pixels (`feedback/07`, 12.40:1); 0 contrast failures across 40+ measured pairs (≥5.28:1 enabled text, ≥3.46:1 enabled non-text); coherent Material Symbols–style icon family; clear surface separation; coherent captured states. *(Dark + High Contrast code-verified only.)* |
| | `APPEAR-05` | **N/O** | **N/O** | **N/O** | No emulator capture with Remove Animations (`ANIMATOR_DURATION_SCALE=0`). |
| **Typography** | `TYPE-02`, `TYPE-03`, `TYPE-05`, `TYPE-06`, `TYPE-07`, `TYPE-08` | **pass** | **pass** | **pass** | Roboto Regular/Medium/SemiBold only; `sp` sizing ≥12sp scaling cleanly to 200% across all screens; 150% leading; 592dp readable measure; sentence case; 0 straight punctuation violations across all trees and `strings.xml`. |
| **Writing & copy** | `COPY-01`, `COPY-02`, `COPY-03`, `COPY-04` | **pass** | **pass** | **pass** | Specific verb labels, blame-free actionable errors (`feedback/01`, `fallback/2b`), clear empty-state CTAs, consistent sentence case with domain nouns. |
| | `COPY-05` | **N/A** | **N/A** | **N/A** | No generative AI or agent features. |
| **Accessibility** | `AX-01`, `AX-02`, `AX-04`, `AX-05` | **pass** | **pass** | **pass** | 0 unclipped unnamed controls across 708 XMLs + `UiStabilityTest` platform node assertions; multi-cue states beyond color; non-gesture alternatives for drag/swipe/refresh/sheet dismiss; paused launch + visual playback state. *(Live TalkBack & Switch Access remain N/O.)* |
| **Launch & help** | `START-01`, `START-02`, `START-03`, `START-04`, `START-06` | **pass** | **pass** | **pass** | Prompt usable start; skippable/reopenable `Getting started`; inline help & `(i)` stats definitions; no launch permission wall; local-only mode without account/server. |
| | `START-05` | **N/O** | **N/O** | **N/O** | Download notification permission rationale verified in `IncomingContent.kt`, not triggered live. |
| | `START-07` | **N/A** | **N/A** | **N/A** | No in-app account creation. |
| **Edit commands** | `EDIT-02`, `EDIT-05` | **N/O** | **N/O** | **N/O** | `Ctrl+A` (list selection) & `Delete` verified; Cut/Copy/Paste & clipboard URL copy (`SelectionContainer` / `ClipboardManager` in code) not run live. |
| **Windows** | `WIN-03` | **pass** | **pass** | **pass** | Clean adaptation across Phone portrait/landscape, Tablet landscape/portrait, Fold flat/book/tabletop/cover, and 86 `AdaptiveLayoutTest` cases. *(Freeform/split-screen desktop resizing untested live — tracked under B5.)* |
| **Toolbars & Sidebars** | `TOOL-06`, `SIDE-03` | **N/A** | **N/A** | **N/A** | No user-hideable toolbar or collapsible sidebar. |
| | `SIDE-04` | **N/A** | **pass** | **pass** | **Diff:** Phone is single-pane; Tablet & Fold directories persistently highlight the active parent row (`sim/tablet/dark/32-episode`, `fold/behaviour/07-1-tabletop`). |
| **Settings** | `SET-01` | **pass** | **pass** | **pass** | App-wide preferences unified in `Settings`; podcast/playlist/episode overrides live on their respective objects. |
| **Responsiveness** | `RESP-01`, `RESP-02`, `FOOT-02` | **N/O** | **N/O** | **N/O** | Automated emulator runs without real-hardware frame timings. |

### Android Platform-Fit Signals (`platform-fit.md § Android`)

Side-by-side check against current Google apps (Gmail, Keep, Calendar, Settings): PodList looks and behaves naturally at home on Android 16/17 with zero Foreign tells.

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| **L1 · Navigation** | **Native (S/R)** | **Native (S/R)** | **Native (S/R)** | 3-item bottom bar on compact windows (Phone portrait, Fold cover); Navigation Rail on ≥600 dp (Phone landscape, Tablet, Fold inner/tabletop); Up on inner screens only. |
| **L2 · Visual language** | **Native (S/R)** | **Native (S/R)** | **Native (S/R)** | Coherent M3 1.4.0 with PodList blue seed, independent dark tones, Roboto, consistent 24dp Material Symbols–style vectors. |
| **L3 · Density, text, frame** | **Native (S/R)** | **Native (S/R)** | **Native (S/R)** | `dp`/`sp` sizing, 0 unclipped targets <48dp, ≥12sp body text, clean 200% scaling, edge-to-edge clearance of status bar, gesture handle, and IME. |
| **B1 · System navigation** | **Native (R/C)** | **Native (R/C)** | **Native (R/C)** | System Back works across every screen, sheet, menu, and IME (`fallback/15-1-back → 15-2-back`); `enableOnBackInvokedCallback="true"` + `NavigableListDetailPaneScaffold` predictive back. |
| **B2 · Preferences & access** | **Native (R/C)** | **Native (R/C)** | **Native (R/C)** | Full accessibility tree semantics (0 unnamed controls), 200% font scale, Light/Dark/System default, live `UiModeManager` High Contrast (`feedback/07`). *(Live TalkBack & per-app language N/O.)* |
| **B3 · Surfaces & lifecycle** | **Native (R/C)** | **Native (R/C)** | **Native (R/C)** | Genuine process death draft recovery proven (`lifecycle.log`); code verifies Android Sharesheet (`Sharing.kt`), `downloads` notification channel, contextual `POST_NOTIFICATIONS`, `MediaLibraryService`, launcher shortcuts. *(Sharesheet/notifications not triggered live.)* |
| **L4 · Uses the window** | — | **Native (S/R)** | **Native (S/R)** | Nav rail + two-pane List-Detail; 3-column Now Playing on ≥1200dp Tablet (`Entries \| Artwork \| Transport`), 2-column on Fold; 592dp max reading columns; bounded sheets aligned to detail/transport. |
| **B4 · Input parity** | — | **Adapted (R/C)** | **Adapted (R/C)** | Visible 2dp keyboard focus rings, 5 shortcuts (`Ctrl+F/P/A/Z/Shift+Z`) in Help & `Meta+/`, hover highlights (`11-hover`), right-click context menus (`11-right`). *(Arrow-key list nav, Esc, and fast hover tooltip unobserved.)* |
| **B5 · Windowing & transfer** | — | **N/O (partial R/C)** | **N/O (partial R/C)** | Orientation & fold resizing preserve playback/detail/draft cleanly; OPML `dragAndDropTarget` in code; split-screen, desktop windowing caption insets, multi-instance, and live drag transfer untested. |
| **B6 · Connected displays** | — | **N/O** | **N/O** | No external-display test or configuration in evidence. |
| **L5 · Fold-aware layout** | — | — | **Native (R/C)** | Book posture splits Artwork & Transport on vertical hinge (`03-0-book`); Tabletop splits Artwork/Directory above horizontal fold and Transport/Podcast detail below (`03-1-tabletop`, `07-1-tabletop`, `05b-tabletop-scrolled`) with full-width fold divider and compact 56dp lower bar. *(Physical hinge feel N/O.)* |
| **B7 · Fold continuity** | — | — | **Native (R)** | Live playback (`0:38 → 1:02 → 1:14 → 1:31`), Podcast detail, and `"Weekend"` draft survive `flat → book → tabletop → closed → flat` without reset. |
| **B8 · Cover & inner displays** | — | — | **Native (R)** | `1080 × 2424` cover adapts cleanly to compact bottom bar, stacked player, Dark (`11a`), 200% font scale (`11b`), and Search select-all (`14..16`). |

---

## 3. Ten-Category Grades (Independent per Target)

**Checklist caps active:** **None** on Phone, Tablet, or Foldable (0 verified checklist failures; Stability sub-score sits in the **Strong** band `8.7`, setting a band ceiling of `8.9` on Consistency & polish).

### A. Android Phone (Pixel 7)

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **1. Typography** | **8.8** | Crisp Roboto scale (`12/18`–`30/38sp`), 150% leading, 0 straight punctuation (`TYPE-08`), graceful 200% scaling (`large/12-f1-03-actions` `Timeline`, `large/21-f2-02-podcast` action reflow, `probes/20a1-guide-add`). Held below 9.0 by minor `strings.xml` quote/casing drift (`view_name_duplicate`, `this device`/`This Device`). | `hierarchy`, `craft`, `accessibility` |
| **2. Hierarchy** | **8.6** | Clear single filled primary action per view (`Play`/`Resume`/`Create`), quiet bottom bar & mini player, clean group separation (`sim/phone/light/30-library`, `32-episode`). Held below 9.0 by faint Listening stats card contrast (`editing/03-listening`) and tall whitespace around initials-only artwork in expanded Now Playing (`light/15-expanded`). | `content-first`, `hierarchy` |
| **3. Spacing & density** | **8.7** | Even 4/8dp rhythm, 0 unclipped targets <48dp, generous personal-tool calm, smart compact-landscape side-by-side editor (`editing/24-f6-03-rotated`). Minor nit: `Listening stats` chart bottom (`0`) kisses mini player edge before scrolling (`editing/03-listening`). | `hierarchy`, `craft` |
| **4. Color & contrast** | **9.0** | **Exemplary:** 0 contrast failures across Light, Dark, High Contrast (`feedback/07` 12.40:1), Multi-Select (≥5.28:1 text, 4.39:1 progress track), and Fallback tiles (`7.54–7.86:1`). Restrained semantic palette (`#2b50c8`, `#176b39`, `#ba1a1a`). Dark+High-Contrast runtime capture would cement 9.3+. | `color-restraint`, `accessibility` |
| **5. Iconography** | **8.6** | Single cohesive 24dp Material Symbols–style set with outlined/filled nav pairs, distinct sliders vs gear for Subscription vs app Settings, `ActionTooltip` on every icon button. `Add to a Playlist` and `Entries` glyphs share close horizontal-bar silhouettes. | `conventions`, `craft` |
| **6. Consistency & polish** | **8.6** *(stability **8.7**: Light 8.7 · Dark 8.7 · Large 8.6)* | Strong stability across F1–F10/fallback/trim/reveal (0.00 dp core shift, consistent snackbar/inline-error placement, dark popup borders). Held below 8.9 by Settings swipe-sheet auto-dismiss mismatch (`SettingsScreen.kt:167`), unobserved `FLOW-03`, and minor `strings.xml`/doc drift. | `craft`, `stability` |
| **7. Clarity** | **8.2** | Plain-spoken, blame-free errors and empty states, `(i)` metric definitions, clear Getting started, explicit `Switch and play`. **Owner-fixed choice effect:** artwork-led players without visible podcast/Episode names force sighted listeners (especially with missing-cover initials `DF`/`MH` or multi-episode shows) to long-press for a tooltip or navigate to `Episode · Date` to identify what is playing. | `plain-language`, `feedback` |
| **8. Platform fit** | **8.6** *(Looks 8.9 · Behaves 8.5)* | `(8.9 + 2 × 8.5) / 3 = 8.6`. Native L1–L3 and B1–B3 (edge-to-edge, 48dp targets, 200% scaling, Back hierarchy, genuine F9 process death recovery, high-contrast listener). Held below 9.0 by unobserved live TalkBack, Sharesheet/notification runtime flows, and predictive-back animation. | `conventions`, `stability` |
| **9. Interaction & feedback** | **8.4** | Comprehensive Undo/Redo (shortcuts, snackbar, toolbar, offscreen `trim`/`reveal` scroll), high-contrast focus outlines (`feedback/11a,12`), `Ctrl+F`/`Ctrl+P`/`Ctrl+A`, instant inline validation, Back dismissing IME before route (`fallback/15-1-back`). Held below 9.0 by unobserved real-hardware timings (`RESP-01/02`, `FOOT-02`), live drag-and-drop, and minor Compose risks (`EntryDragging` fixed 16ms delay, `SettingsScreen` scroll-semantics write). | `forgiveness`, `feedback`, `keyboard-efficiency` |
| **10. Overall** | **8.6** | **Strong (upper band).** Polished, reliable, deeply Android-native phone podcast client with zero verified checklist failures. Lowest category is Clarity (8.2; cap ceiling 10.0), which—alongside unverified live hardware responsiveness & TalkBack—keeps it just short of Exemplary. | Holistic |

### B. Android Tablet (Pixel Tablet)

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **1. Typography** | **8.9** | Same clean Roboto scale and 0 straight punctuation, plus comfortable ~70-char reading measure via 592dp `DetailColumn` (`sim/tablet/dark/32-episode`, `tablet/probes/20-local-start`) and unclipped 200% scaling (`tablet/large/02`, `33-settings`). | `hierarchy`, `craft`, `accessibility` |
| **2. Hierarchy** | **8.7** | Standout 3-column Now Playing (`Entries \| Artwork \| Fixed Transport` in `sim/tablet/light/18-entries`) and two-pane List-Detail with aligned headers (`sim/tablet/setup/03-first`) and persistent directory highlight (`SIDE-04`). Minor drags: detail-pane `←` arrow beside a visible directory looks slightly stack-like; portrait Now Playing (`behaviour/03-rotated`) leaves generous empty canvas around initials artwork. | `content-first`, `hierarchy` |
| **3. Spacing & density** | **8.5** | Clean 48dp targets, 592dp readable columns, bounded sheets aligned to detail/transport (`SheetFeedback.kt`). Held slightly below Phone/Foldable because centering a 592dp column inside the wide 1280dp landscape detail pane leaves broad unused side margins (`sim/tablet/light/11-queue`, `probes/21-empty-library`) and the collapsed rail doesn't expand on Large width. | `hierarchy`, `craft` |
| **4. Color & contrast** | **9.0** | **Exemplary:** Identical zero-failure contrast discipline across Light, Dark (`settings/tablet/06-dark`), High Contrast (`tablet/feedback/07-contrast-requested`), Multi-Select (4.39:1 track), and Fallback tiles (`fallback/tablet/11-switch`). | `color-restraint`, `accessibility` |
| **5. Iconography** | **8.6** | Consistent 24dp Material Symbols–style family across rail, toolbars, 3-column player, and context menus; same minor `Add`/`Entries` glyph similarity. | `conventions`, `craft` |
| **6. Consistency & polish** | **8.6** *(stability **8.7**: Light 8.7 · Dark 8.7 · Large 8.6)* | Aligned paired panes (`FLOW-05`), 0.00 dp sync-error stability (`fallback/tablet/2a..2c`), clean hover & right-click context menu (`behaviour/11-hover`, `11-right`), toolbar Redo (`supplement/tablet/18..20`), and offscreen reveal (`reveal/tablet/04-redo`). Same minor Settings swipe-sheet & `strings.xml` nits. | `craft`, `stability` |
| **7. Clarity** | **8.3** | Same plain-spoken copy + helpful two-pane empty-Library guidance (`probes/21-empty-library` directing to `Add podcasts` and `Settings` for OPML) and simultaneous queue visibility in 3-column Now Playing. Still bears the artwork-only player's sighted identification cost when Entries is closed (`sim/tablet/light/15-expanded`), and hover tooltip did not appear within 550 ms (`behaviour/11-hover`). | `plain-language`, `feedback` |
| **8. Platform fit** | **8.5** *(Looks 8.8 · Behaves 8.3)* | `(8.8 + 2 × 8.3) / 3 = 8.5`. Native L1–L4 and B1–B3, Adapted B4 (keyboard focus, shortcuts, hover fills, right-click menu). Held slightly below Phone/Foldable because B5 split-screen/desktop windowing/caption-bar/OPML-drop and B6 connected displays remain N/O, and B4 arrow-key list nav/fast hover tooltips are incomplete. | `conventions`, `adaptability` |
| **9. Interaction & feedback** | **8.3** | Strong keyboard/pointer parity (`behaviour/11-hover`, `11-right`, `feedback/09..13`), rotation continuity (`03-rotated`, `07-rotated`, `editing/24`), F9 process death recovery, and offscreen Undo/Redo reveal (`reveal/tablet/04-redo`). Held back by unobserved desktop windowing, live drag-and-drop, arrow-key row traversal, hover tooltip latency (>550 ms), and real-hardware timings. | `keyboard-efficiency`, `forgiveness`, `feedback` |
| **10. Overall** | **8.5** | **Strong.** Genuinely adaptive tablet app—not a stretched phone UI—highlighted by its 3-column Now Playing and clean two-pane List-Detail. Lowest categories (Clarity 8.3, Interaction & feedback 8.3) and unverified desktop-windowing/drag/timing coverage hold it just behind Phone and Foldable. | Holistic |

### C. Android Foldable (Pixel 9 Pro Fold)

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **1. Typography** | **8.8** | Crisp Roboto scale across inner flat (`851.7 dp`), book, tabletop, and cover (`1080 × 2424`), 0 straight punctuation, clean 200% adaptation on both inner (`fold/large/33-settings`, two-tier Views bar keeping top titles aligned) and cover (`probes/11b-cover-large`, `Timeline` tab). | `hierarchy`, `craft`, `accessibility` |
| **2. Hierarchy** | **8.8** | Best overall spatial balance of the three targets: tuned 328/288dp inner directory width (`AdaptiveFrame.kt:216`), vertical book split (`behaviour/03-0-book`), horizontal tabletop split with crisp full-width fold divider & compact 56dp Podcast bar (`07-1-tabletop`, `probes/05b-tabletop-scrolled`), and focused cover phone hierarchy (`03-2-closed`). | `content-first`, `hierarchy` |
| **3. Spacing & density** | **8.8** | Fits the near-square inner display without wasted tablet margins; tabletop keeps 3 full Episode rows visible below the fold above the mini player (`07-1-tabletop`); 200% inner Now Playing switches cleanly to stacked (`fold/large/02-f4-02-expanded`); 0 unclipped targets <48dp. | `hierarchy`, `craft` |
| **4. Color & contrast** | **9.0** | **Exemplary:** 0 contrast failures across inner Light, inner Dark (`sim/fold/dark/11-queue`), cover Dark (`probes/11a-cover-dark`), High Contrast (`audit.log` `#002781`, 12.40:1), and selected-row progress track (verified **4.39:1** solid interior `#666672`/`#dfe1f9`). | `color-restraint`, `accessibility` |
| **5. Iconography** | **8.6** | Same coherent 24dp Material Symbols–style family across inner, tabletop, and cover; same minor `Add`/`Entries` silhouette similarity. | `conventions`, `craft` |
| **6. Consistency & polish** | **8.7** *(stability **8.7**: Light 8.7 · Dark 8.7 · Large 8.6)* | Seamless visual and state continuity across 4 postures + cover, scrolled tabletop app-bar tint (`probes/05b-tabletop-scrolled`), 0.00 dp sync-error stability, toolbar Redo (`supplement/fold/19-redone`), and clean cover search replacement (`probes/14..16`). Same minor Settings swipe-sheet & `strings.xml` nits. | `craft`, `stability` |
| **7. Clarity** | **8.3** | Same plain-spoken copy, tabletop fold divider cleanly separating Library from Podcast, and cover search select-all replacement preventing accidental `"quietquiet"` queries. Shares the artwork-only player's sighted identification cost on inner/book/tabletop/cover. | `plain-language`, `feedback` |
| **8. Platform fit** | **8.7** *(Looks 9.0 · Behaves 8.6)* | `(9.0 + 2 × 8.6) / 3 = 8.7`. Standout **Native** L5 (book & tabletop hinge-aware layout), B7 (continuous live playback + draft across all fold transitions), and B8 (tailored cover layout in Light/Dark/200%/Search), alongside Native L1–L4 & B1–B3 and Adapted B4. Held from 9.0+ by N/O B5/B6, physical hinge feel, and B4 arrow/hover-tooltip gaps. | `conventions`, `adaptability`, `stability` |
| **9. Interaction & feedback** | **8.5** | Exceptional posture/cover transition continuity (`behaviour/03-0..03-3`, `07-0..07-3`, `editing/24-f6-03-closed`), hover + right-click (`behaviour/11-hover`, `11-right`), F9 process-death recovery, offscreen `trim`/`reveal` scroll, and IME-closed Entries reopen (`fallback/14..16`). Held below 9.0 by unobserved real-hardware timings, live drag-and-drop, arrow-key list nav, and minor Compose risks. | `forgiveness`, `feedback`, `adaptability` |
| **10. Overall** | **8.7** | **Strong (highest of the three targets).** Rare exemplary-grade fold-awareness across flat, book, tabletop, and cover poses with zero verified checklist failures. Lowest category is Clarity (8.3; cap ceiling 10.0); resolving minor polish/input gaps and closing real-hardware/TalkBack/windowing verification would push this into the Exemplary band. | Holistic |

---

## 4. Findings Ranked by Severity, Implementation Risks & Design Opportunities

### Findings (Ranked by Severity)

*(No Blocker or Major checklist failures were verified. Items below cover observed design/accessibility tradeoffs within owner choices, minor polish defects, and code-verified implementation risks.)*

1. **[Moderate clarity / sighted-access tradeoff — Owner-fixed constraint] Artwork-led players omit visible Episode/podcast identity for sighted listeners**
   - *Targets & evidence:* Phone, Tablet, Foldable — `sim/phone/light/15-expanded.png`, `fallback/phone/1-expanded.png`, `fallback/phone/2b-error.png`, `sim/tablet/light/15-expanded.png`, `fold/behaviour/03-0-book.png`.
   - *Measured problem:* Sighted users (especially low-vision users, users with cognitive load, or feeds without publisher cover art showing only `"DF"`/`"MH"` geometric tiles) cannot tell which Episode is playing at a glance without long-pressing the artwork for `ActionTooltip(identity)` or tapping `Episode · Nov 5`. Screen readers pass `AX-01` via full `contentDescription`.
   - *Principle:* `plain-language`, `feedback`, `accessibility` (Clarity).
   - *Likely cause:* Intentional owner rule (no visible podcast or Episode names on mini/expanded players).
   - *Smallest useful fix (within owner rule):* Keep names off the player, but (a) shorten hover tooltip latency on player artwork on pointer devices, (b) add subtle chapter/artwork visual affordance (e.g., an accessible focus/hover ring on artwork indicating it can be inspected/opened), and (c) ensure `Episode · Date` on expanded player stays maximally legible and visually distinct from `Entries`.

2. **[Minor — Consistency & Polish] Settings swipe-direction choice sheet auto-dismisses while sibling `EditorSheet` pickers stay open for `Done`**
   - *Targets & evidence:* Phone, Tablet, Foldable — `frozen/apps/android/app/src/main/kotlin/app/podlist/SettingsScreen.kt:160-176` vs `trim/phone/02-trim.png`.
   - *Measured problem:* Selecting a choice in `Swipe right` / `Swipe left` calls `swipeDirection = null` immediately (`SettingsScreen.kt:167`), whereas `Appearance`, `Check feeds`, `Keep deleted Playlists`, and `Trim silence` apply live and stay open until `Done` (also letting `SheetFeedback` Undo stay visible inside the sheet).
   - *Checklist / Principle:* Cross-screen inventory mismatch · `conventions`, `stability`.
   - *Likely cause:* Extra `swipeDirection = null` in the `ChoiceRows` callback of `SettingsScreen.kt:167`.
   - *Smallest useful fix:* Remove `swipeDirection = null` so all Settings `EditorSheet` choice sheets behave identically (apply live, allow Undo inside the sheet, close with `Done` or Back).

3. **[Minor — Input Parity / Pointer Discoverability] Hover probe on large screens shows button hover fill without tooltip within 550 ms**
   - *Targets & evidence:* Tablet & Foldable — `tablet/behaviour/11-hover.png`, `fold/behaviour/11-hover.png`, `frozen/.../EditorComponents.kt:370-377`.
   - *Measured problem:* Hovering `Play now` shows the circular hover fill at 550 ms, but `PlainTooltip` has not appeared because Material 3 `TooltipBox` uses a long default hover delay (~1500 ms). (Keyboard focus tooltips render immediately, as verified in `feedback/04c-after-snackbar.png`.)
   - *Checklist / Principle:* Android B4 (`Input parity`), `PTR-04` · `discoverable-commands`, `feedback`.
   - *Likely cause:* Relying on Compose Material 3's default long hover delay in `TooltipBox`.
   - *Smallest useful fix:* Verify/tune pointer hover dwell (~500–700 ms) for icon-only controls on large screens, and extend pointer-hover probes to confirm tooltip display and `Esc` dismissal.

4. **[Minor — Copy & Typography Consistency] Micro-inconsistencies in `strings.xml` quoting and `"this device"` casing**
   - *Targets & evidence:* Phone, Tablet, Foldable — `frozen/apps/android/app/src/main/res/values/strings.xml:16,40,177-181,198,230,233`.
   - *Measured problem:* `view_name_duplicate` (`There’s already a View called %1$s.`) omits curly quotes around the name, whereas `m4_playlist_duplicate` (`There’s already a Playlist called “%1$s”.`) quotes it; `this device` is lowercase in Welcome/Server copy and `This Device` in Settings/Downloads copy.
   - *Checklist / Principle:* `COPY-01`, `COPY-04` · `craft`, `plain-language`.
   - *Likely cause:* Independent string additions across milestones.
   - *Smallest useful fix:* Add curly quotes to `view_name_duplicate` (`There’s already a View called “%1$s”.`) and standardize `this device` vs `This Device` across `strings.xml`.

5. **[Minor — Visual Hierarchy / Polish] Listening stats period cards nearly blend into background; chart bottom kisses mini player on Phone**
   - *Targets & evidence:* Phone, Tablet, Foldable — `phone/editing/03-listening.png`, `tablet/editing/03-listening.png`, `fold/editing/03-listening.png`.
   - *Measured problem:* The `This week` / `This month` / `All time` cards use `surfaceContainerLow` (`#f4f3fc`) over `surface` (`#faf8ff`, ~1.04:1 boundary), reading as barely visible rectangles; on Phone, the chart's `0` baseline and date labels touch the top edge of the mini player before scrolling.
   - *Principle:* `hierarchy`, `craft`.
   - *Likely cause:* Low tonal step between `surface` and `surfaceContainerLow`, plus tight initial chart vertical budget above the mini player.
   - *Smallest useful fix:* Step stat cards up to `surfaceContainer` (`#efedf7`, or add a subtle `outlineVariant` hairline in Light/High Contrast) and add a small bottom scroll margin / slightly tighter vertical spacing above the chart so date labels clear the mini player at rest.

6. **[Minor — Documentation / Spec Drift] Episode-row `Play/Pause` uses plain `IconButton` rather than tonal icon button described in `android.md`**
   - *Targets & evidence:* Phone, Tablet, Foldable — `frozen/docs/design/android.md:79` vs `frozen/.../PodListScreens.kt:652` and `sim/phone/setup/03-first.png`.
   - *Measured problem:* Visually clean and calm (not a UX defect), but contradicts the written design spec.
   - *Smallest useful fix:* Update `docs/design/android.md` to reflect the cleaner plain `IconButton` on Episode rows, keeping filled/tonal emphasis reserved for Episode detail and the player.

### Compose Implementation Risks (Code-Traced, Distinguished from Observed Behavior)

Per `research/ui-implementation.md` and `research/cross-platform-ui-construction.md`, the frozen Compose architecture is unusually disciplined (`updatePlaybackTick` isolates high-frequency `playbackProgress` from structural `playback`, all DB queries run under `Dispatchers.IO`, `collectAsStateWithLifecycle()` is used consistently, and almost all `LazyColumn` lists supply stable `key` + `contentType`). Four small implementation risks warrant tracking:

1. **Fixed 16 ms drag-autoscroll step (`EntryDragging.kt:87-99`):** The autoscroll loop calls `delay(16)` with a fixed pixel step rather than frame-delta timing via `withFrameNanos`/`withFrameMillis`. On 90 Hz / 120 Hz devices, edge-scroll velocity and smoothness will not track display refresh rate cleanly. *(Implementation risk; live drag not observed.)*
2. **Scroll-offset read inside `.semantics` (`SettingsScreen.kt:148-150`):** Writing `this[SettingsScrollPosition] = listState.firstVisibleItemIndex to listState.firstVisibleItemScrollOffset` inside `.semantics { ... }` avoids composition-phase recomposition, but when TalkBack or another accessibility service is active, per-pixel scroll-offset mutations can cause continuous semantics-tree invalidations during fast flings. *(Implementation risk; live TalkBack scroll not observed.)*
3. **Missing `contentType` in `DirectoryPreview.kt:221`:** `items(result.episodes, key = { it["id"] as String })` supplies stable keys but omits `contentType = { "episode" }` (unlike every other Episode list), slightly reducing composition reuse in heterogeneous preview lists. *(Low-impact implementation risk.)*
4. **Index-based keys for OPML result rows (`SettingsScreen.kt:109,117` via `SettingsRows.kt:23`):** `items("result", ...)` uses `"$group:$it"` index keys. Safe for append-only lists, but if failed rows are retried/removed in place, stable feed-URL keys would better preserve row identity and focus. *(Low-impact implementation risk.)*

### Evidence Gaps to Close Next

- **Real-hardware responsiveness (`RESP-01`, `RESP-02`, `FOOT-02`):** Timed 5-run journeys and Macrobenchmark `FrameTimingMetric` on physical 60/120 Hz Android hardware (SwiftShader emulators cannot establish frame timings).
- **Live assistive & accessibility settings:** Real TalkBack spoken traversal (including `SettingsScreen` fling with TalkBack on), Switch Access, Remove Animations (`APPEAR-05`), and Dark + High Contrast (`contrast = 1.0` in Dark).
- **Large-screen windowing & transfer (`B5`, `B6`, `DRAG-01..06`):** Split-screen, Android desktop windowing with caption-bar insets, live Entry drag-and-drop reorder, live inter-app OPML drop, and external connected-display migration.
- **Unexercised behavioral edge cases:** Concurrent late-arrival async completion while typing (`FLOW-03`), cold relaunch scroll/selection restoration on populated data (`DATA-06`), hardware arrow-key list navigation (`LIST-07`) and `Esc` modal dismissal, and live Sharesheet / download-notification permission prompt (`START-05`).

### Highest-Impact Design Opportunities (Within Owner Choices)

1. **Android Phone — Make the artwork-led player effortlessly inspectable without adding text titles:** Add a subtle, non-intrusive visual affordance on the mini/expanded artwork (e.g., crisp focus/press feedback and faster pointer/long-press tooltip reveal) and give `Listening stats` cards clearer tonal separation (`surfaceContainer`) so the entire 30-day chart with date labels sits cleanly above the mini player at rest. *A better side-by-side capture would show `Listening stats` with distinct card hierarchy and unclipped chart date labels above the mini player, plus immediate artwork identity reveal on demand.*
2. **Android Tablet — Reclaim Large-width (≥1200 dp) balance and complete pointer/desktop parity:** Introduce an optional expanded navigation rail (or slightly wider balanced detail/supporting-pane rhythm on ≥1200 dp windows instead of wide empty margins flanking a single 592 dp column), lower icon hover-tooltip delay for desktop pointer users, and verify split-screen/desktop-windowing caption insets. *A better side-by-side capture would show a Tablet landscape workspace with intentional horizontal balance, visible hover tooltips on icon buttons, and verified desktop-window caption clearance.*
3. **Android Foldable — Polish 200% inner-screen toolbar parity and verify live drag/hinge ergonomics:** Keep the two-tier Views toolbar at 200% (`fold/large/33-settings.png`) visually harmonized with the adjacent detail pane's scrolled header height, unify Settings sheet dismissal, and validate physical hinge ergonomics plus live drag-to-reorder across flat/book/tabletop poses. *A better side-by-side capture would show matched header baselines and scrolled surfaces at 200% across both inner panes alongside verified frame-paced drag-and-drop and desktop/multi-window continuity.*
