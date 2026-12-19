# PodList for Android — Round 37 Independent UI Audit (`neon`)

**Date:** 18 December 2026 · **Reviewer:** Gemini 4 Neon · **Guidelines:** `~/Documents/UI_Guidelines` (`3c214b3`)
**Prior exposure disclosure:** None. No other round-37 reviews, prior PodList grades, issue trackers, git history, or automatic startup memory were consulted. All 14 calibration numbers below were recorded before opening any PodList source, log, or screenshot.

---

## Calibration

Scored fresh before inspecting PodList, using [Things 02](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png) (calm personal tool) and [BBEdit 30](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png) (dense pro tool) on the seven visual categories of `rubric.md`. These calibrate craft only; Android conventions govern the PodList audit.

| Category | Things 02 | BBEdit 30 |
|---|---:|---:|
| Typography | **9.2** | **7.4** |
| Hierarchy | **9.0** | **7.8** |
| Spacing & density | **9.1** | **7.7** |
| Color & contrast | **8.6** | **6.8** |
| Iconography | **8.8** | **6.2** |
| Consistency & polish | **9.0** | **7.2** |
| Clarity | **8.7** | **7.8** |
| **7-category mean** | **8.91** | **7.27** |

*(Notes: Things 02 earns Exemplary typography, hierarchy, spacing, and polish; its isolated low-contrast trial badge is minor under APPEAR-04, while unlabeled bottom glyphs slightly restrain Clarity. BBEdit 30 has clear three-column task hierarchy and pro density, held back by low-contrast `click to set` prompts, literal `...` ellipses, truncated left-list menu names, and uneven legacy bitmap sidebar icons.)*

---

## 1. Frame, Evidence, Measurements & Cross-Screen Inventory

### Frame

- **Primary task:** Discover and filter podcast Episodes through Views or Library, assemble and manage Playlists, and control playback on one device or synced with a private server.
- **Targets (graded independently):**
  1. **Android phone** — Pixel 7 emulator (`1080 × 2400` @ `420 dpi`, `411 × 914 dp` portrait; `914 × 411 dp` landscape).
  2. **Android tablet** — Pixel Tablet emulator (`2560 × 1600` @ `320 dpi`, `1280 × 800 dp` landscape; `800 × 1280 dp` portrait; `388 × 690 dp` freeform compact probe).
  3. **Android foldable** — Pixel 9 Pro Fold emulator (`2076 × 2152` @ `390 dpi`, `852 × 883 dp` flat/book; `2152 × 2076` tabletop; `1080 × 2424` @ `390 dpi`, `443 × 994 dp` cover).
- **Era:** Working tree based on `86a7c561`, debug APK v0.1.0 (SHA-256 `d05444cf900c55639c33188c50150cbf65fed50e144948680ab8094aae2059c2`), **current build**: compile SDK `37.2`, target API `37`, min SDK `34`, Compose BOM `2026.09.00`, Material 3 `1.4.0` (standard M3; Expressive is optional). Platform captures ran on Android 16 (API 36, Google APIs x86_64, SwiftShader, English) in isolated Boat VMs; flat visual captures ran on Android 17 (API 37) APKsim. Settings tested: Light 100%, Dark 100%, Light 200% nonlinear system font scale, and Light system high-contrast (`UiModeManager` contrast `1.0`).
- **Posture:** Sovereign personal listening workspace with persistent playback controls (mini player + expandable Now Playing sheet) and transient contextual sheets/menus.
- **Audience:** Newcomer through perpetual intermediate (with optional private-server sync and keyboard/pointer accelerators for power users).
- **Nearest exemplar:** Things 3 for calm personal-tool restraint, generous scannability, and forgiveness; Android gallery references (Google Calendar tablet/foldable, Solid Explorer tablet, Niagara/BuzzKill phone) for Android multi-pane allocation, bounded sheets, and contrast discipline.
- **Character (owner-fixed marked \*):** (1) Three equal destinations — **Views · Playlists · Library**\*; (2) **View** terminology for saved Episode queries\*; (3) **PodList blue** (`#2b50c8` light / `#b8c4ff` dark) seed across tonal Material 3 surfaces\*; (4) **Artwork-led mini and expanded players without visible podcast or Episode names**\*; (5) Deterministic geometric-corner initials fallback artwork for podcasts without publisher covers.
- **Owner decisions respected:** All four starred elements above are preserved in recommendations; their clarity and accessibility effects are still scored candidly.

### Evidence & Runtime Reconciliation

- **Dataset:** 857 frozen image+tree pairs across APKsim (`sim/`, 177 pairs) and API 36 emulators (`phone/`, `tablet/`, `fold/`, `settings/`, `audio/`, `trim/`, `fallback/`, `supplement/`, 680 pairs).
- **Direct visual review vs. tree/pixel automation:** **67 PodList PNGs** (plus the 2 calibration PNGs, 69 total) were opened and visually inspected across every target, appearance (Light 100%, Dark 100%, Large 200%, High-contrast), and flow. Programmatic scripts verified all 680 emulator XML trees for accessibility names/roles/hit bounds/focus/checked state, verified `comparison.tsv` deltas, ran `magick` pixel diffs and WCAG 2 sRGB contrast measurements on rendered PNGs, checked all 591 string resources in `strings.xml`, and inspected frozen Compose sources and test assertions under `podlist-grading/android-37/frozen/`.
- **APKsim vs. emulator verification (`comparison.tsv`):** All 93 named anchor pairs across phone, tablet, and foldable differ by **0.00–0.41 dp** (well under the 2.0 dp threshold). Visual inspection of `sim/phone/setup/03-first.png` vs. `phone/setup/03-first.png` confirmed pixel-identical app layout (APKsim renders flat dark system-bar strips). Settled 100% Light/Dark visuals use APKsim `visual` rows; system insets, gesture clearance, IME, keyboard focus, large text, state recovery, resizing, and all fold transitions use emulator captures and XML exclusively.
- **Flow & log verification:**
  - **Setup & replay server (protocol 11):** `light/50-settings` and `extra.log` confirm protocol-11 server cleanly surfaces `Audio effects unavailable` with `Update your PodList server to change these settings.` and `Off · Server update required` per row. `editing` did **not** reach Listening stats (jumped `02-settings` → `05-return`).
  - **F6 vs. F9 process-death verification:** `extra.log` confirms F6 did **not** kill the process (`after kill 5108` phone, `5159` tablet, `5208` fold), so F6 proves background/reopen and rotation/fold draft continuity only. **F9 (`lifecycle.log`) proves genuine process death** on all three targets: phone PID `12310 → none → 12533`, tablet `12064 → none → 12295`, fold `14316 → none → 14527`, restoring the `"Outdoors"` New Playlist draft intact on every device.
  - **F10 feedback, contrast & toolbar supplement:** Duplicate-name validation (`There’s already a Playlist called “Default”.`) disables `Create Playlist` (`01-duplicate`), `Ctrl+A` replaces it (`02-corrected`), `Enter` creates `Outdoors` and focuses `Entries` (`03-enter`), `Ctrl+Z` moves it to Trash and focuses `New Playlist` (`04-undo`), snackbar owns `Redo` until dismissal (`04b`), then the reserved top-bar slot reveals `Redo creating Playlist “Outdoors”` (`04c`) with `0.00 dp` shift to `+` and `⚙`, and `Ctrl+Shift+Z` restores `Outdoors` and focuses `Entries` (`05-redo`). In `supplement/<target>/18..20`, tapping the toolbar Redo button (from Playlists directory on phone, and from Settings on tablet/fold) restores and opens `Outdoors` cleanly.
  - **Settings / Audio / Trim passes (empty standalone profile):** `settings/` XML trees confirm `Volume boost`, `Normalize volume`, and `Mono audio` toggle `checked=false → true` with Undo snackbar, and `04-stats` reaches the empty Listening stats screen (`No listening yet…` + `Find something to play`). In `audio/`, phone and tablet returned already scrolled past `Trim silence` (6 captures each), while fold opened `02-trim.png`. The fresh standalone `trim/` pass opened `Trim silence` on all three targets, showed aligned heading + description (`Shorten long pauses without changing speech speed.`) + `Off / Gentle / Balanced / Aggressive` + `Done`, and updated the row to `Gentle` with `Updated Playback settings | Undo`.
  - **Fallback pass (no-cover server on port 8766 + HTTP 503):** Deterministic geometric-corner fallback tiles render crisply (`DF` blue concentric corners, `MH` brown diagonal stripes) in both mini and expanded players (`1-mini`..`2-expanded`). Injected HTTP 503 (`no-cover-server.log` line 22) produces `The server couldn’t sync. Showing local data. | Try again` above the mini player (`2b-error`) with `0.00 dp` queue shift, and `Try again` recovers (`2c-recovered`). `Ctrl+P` toggles Play/Pause twice (`3-ctrl-p` → `4-ctrl-p`); `Ctrl+F` opens Search with field focused (`Ctrl+F before typing [('', True)]`), typing `r` filters to `12 Episodes` without tapping the field (`5a-key-r`), Delete clears back to `15 Episodes` (`6-search-list`), Play next inserts `Who sets the price of rice?` into `Default` (`7-insert`..`9-player`), opening Entries leaves IME closed (`Entries ime shown False`), switching to `Commute` starts playback (`11-switch`..`13-confirm`, `switch ime shown False`). On phone, standalone `15-direct-add` → `15-1-back` (closes IME, stays on Add podcasts) → `15-2-back` (returns to Views with `Add podcasts`). On fold, collapsing/reopening Now Playing and re-entering Entries (`14-collapse`..`16-entries`) keeps IME closed.
  - **Probes (selection, tabs, cover, tabletop, windowing):** Long press + `Ctrl+A` selects 1 → 5 Episodes (`probes/02`..`03`); Playlist tabs traverse `Entries` → `History` (empty state + `Show Entries`) → `Listening Timeline` (rewind instructions + en-dash range `0:06–0:16`). On phone local profile, `Getting started` renders at 100% and 200%, opens `Add podcasts`, hides cleanly, and retains `Add podcasts` on Views. On tablet, `11-window-request` resizes to `388 × 690 dp` (compact bottom-bar single pane) and restores to `1280 × 800 dp` (`12-full`). On fold, tabletop `05a-tabletop` → `05b-tabletop-scrolled` keeps the compact 56 dp `Deep Field / 5 Episodes` app bar stationary while adding scrolled tint; cover `14-cover-search` pre-selects `"quiet"`, so typing `"quiet"` replaces cleanly (`15-cover-query`) rather than concatenating.
  - **Automated tests inspected:** `tests.txt` passed **9/9** instrumented tests (`UiStabilityTest` 8 + `SheetFeedbackTest` 1) on phone, tablet, and fold; assertions genuinely check platform `AccessibilityNodeInfo` leaves, `48.dp` targets, `Role.Button`, `0 dp` Entry control stability at 411/436/592 dp, long-press tooltip, enlarged sheets, and non-overlapping in-sheet snackbars. Local `checks/` JUnit suite passed **650/650** tests (`AdaptiveLayoutTest` 82 tests simulate window sizes via `LocalWindowInfo` and hinges via `WindowLayoutInfoPublisherRule` on Robolectric—credited as implementation verification, never replacing emulator observation).

### Specific PodList Screenshots Visually Inspected (67 PNGs)

- **Phone (36):** `sim/phone/setup/01-welcome.png`, `sim/phone/setup/03-first.png`, `phone/setup/03-first.png`, `sim/phone/light/11-queue.png`, `sim/phone/light/15-expanded.png`, `sim/phone/light/16-sleep.png`, `sim/phone/light/32-episode.png`, `sim/phone/light/50-settings.png`, `sim/phone/dark/00-start.png`, `sim/phone/dark/12-actions.png`, `sim/phone/dark/15-expanded.png`, `sim/phone/dark/36-add.png`, `phone/dark/21-f2-02-podcast.png`, `phone/dark/21a-search-tapped.png`, `phone/large/02-f4-02-expanded.png`, `phone/large/10-f1-01-playlists.png`, `phone/large/20-f2-01-library.png`, `phone/behaviour/03-rotated.png`, `phone/behaviour/07-rotated.png`, `phone/editing/06-new-view.png`, `phone/editing/24-f6-03-rotated.png`, `phone/probes/02-f7-02-selected.png`, `phone/probes/09-f8-03-timeline.png`, `phone/probes/20a-guide-large.png`, `phone/feedback/01-duplicate.png`, `phone/feedback/04c-after-snackbar.png`, `phone/feedback/06-normal.png`, `phone/feedback/07-contrast-requested.png`, `phone/feedback/17-shortcuts.png`, `fallback/phone/1-expanded.png`, `fallback/phone/2-expanded.png`, `fallback/phone/2b-error.png`, `fallback/phone/15-direct-add.png`, `settings/phone/04-stats.png`, `trim/phone/02-trim.png`, `supplement/phone/18-toolbar.png`.
- **Tablet (14):** `sim/tablet/setup/03-first.png`, `sim/tablet/light/11-queue.png`, `sim/tablet/light/15-expanded.png`, `sim/tablet/dark/36-add.png`, `tablet/behaviour/03-rotated.png`, `tablet/behaviour/11-hover.png`, `tablet/behaviour/11-right.png`, `tablet/probes/11-window-request.png`, `tablet/large/10-f1-01-playlists.png`, `tablet/feedback/04-undo.png`, `tablet/feedback/04c-after-snackbar.png`, `fallback/tablet/10-queue.png`, `settings/tablet/06-dark.png`, `trim/tablet/03-selected.png`.
- **Foldable (17):** `sim/fold/setup/03-first.png`, `sim/fold/dark/15-expanded.png`, `fold/behaviour/03-0-book.png`, `fold/behaviour/03-1-tabletop.png`, `fold/behaviour/03-2-closed.png`, `fold/behaviour/07-1-tabletop.png`, `fold/behaviour/11-hover.png`, `fold/behaviour/11-right.png`, `fold/probes/05a-tabletop.png`, `fold/probes/05b-tabletop-scrolled.png`, `fold/probes/11a-cover-dark.png`, `fold/probes/11b-cover-large.png`, `fold/probes/14-cover-search.png`, `fold/probes/15-cover-query.png`, `fold/large/10-f1-01-playlists.png`, `audio/fold/02-trim.png`, `settings/fold/07-enlarged.png`.
- **Total PodList PNGs opened and visually reviewed: 67** (36 phone + 14 tablet + 17 foldable), supplemented by automated XML/pixel analysis across all 857 frozen pairs.

### Reproducible Measurements

#### 1. Rendered Pixel Contrast (WCAG 2 sRGB via `magick -depth 8 rgb:-`)

| Element & appearance | Capture | Foreground / Background | Ratio | Threshold & verdict |
|---|---|---|---:|---|
| Light primary title (`New this week`) | `phone/setup/03-first.png` | `#1b1b21` / `#faf8ff` | **16.27:1** | ≥4.5:1 Pass |
| Light secondary metadata (`Last 7 days…`) | `phone/setup/03-first.png` | `#46464f` / `#faf8ff` | **8.86:1** | ≥4.5:1 Pass |
| Light nav inactive / active label | `phone/setup/03-first.png` | `#46464f` / `#efedf7` · `#1b1b21` / `#efedf7` | **8.06:1 / 14.79:1** | ≥4.5:1 Pass |
| Light Play icon on PodList blue | `phone/setup/03-first.png` | `#ffffff` / `#2b50c8` | **6.81:1** | ≥3:1 Pass |
| Light `Current Entry` blue / secondary on tinted row | `sim/phone/light/11-queue.png` | `#2b50c8` / `#efeffc` · `#46464f` / `#efeffc` | **5.97:1 / 8.19:1** | ≥4.5:1 Pass |
| Light expanded `1/4` badge / `Sleep` label | `sim/phone/light/15-expanded.png` | `#f2f0fa` / `#303038` · `#2b50c8` / `#f4f3fc` | **11.60:1 / 6.18:1** | ≥4.5:1 Pass |
| Light inline duplicate error | `phone/feedback/01-duplicate.png` | `#ba1a1a` / `#faf8ff` | **6.13:1** | ≥4.5:1 Pass |
| Light snackbar body / `Try again` action | `fallback/phone/2b-error.png` | `#f2f0fa` / `#303038` · `#b8c4ff` / `#303038` | **11.60:1 / 7.71:1** | ≥4.5:1 Pass |
| Dark primary / secondary text | `sim/phone/dark/00-start.png` | `#e4e1e9` / `#121318` · `#c7c5d0` / `#121318` | **14.35:1 / 10.89:1** | ≥4.5:1 Pass |
| Dark Play icon / expanded `1/4` / `Sleep` | `sim/phone/dark/15-expanded.png` | `#282a32`/`#b8c4ff` · `#303038`/`#e4e1e9` · `#b8c4ff`/`#1a1b23` | **8.43:1 / 10.12:1 / 10.10:1** | ≥4.5:1 Pass |
| Dark `Current Entry` on tinted row (fold cover) | `fold/probes/11a-cover-dark.png` | `#b8c4ff` / `#1a1c24` | **10.02:1** | ≥4.5:1 Pass |
| Dark `Subscribed` green check | `phone/dark/21-f2-02-podcast.png` | `#121318` / `#80db9a` | **11.06:1** | ≥3:1 Pass |
| **Normal vs. High-Contrast** (`Make active`) | `phone/feedback/06` → `07` | `#2b50c8` → `#002781` on `#faf8ff` | **6.46:1 → 12.40:1** | Verified pixel change |
| **Normal vs. High-Contrast** (`Keeps Entries`) | `phone/feedback/06` → `07` | `#46464f` → `#1b1b21` on `#faf8ff` | **8.86:1 → 16.27:1** | Verified pixel change |
| Non-text field outlines (Light / Dark) | `01-f7-01` / `21-f2-02` | `#777680` / `#faf8ff` · `#918f9a` / `#121318` | **4.25:1 / 5.83:1** | ≥3:1 Pass |
| Non-text Switch / Sleep pill / Radio / Checkbox | `50-settings` / `06-dark` / `16-sleep` / `02-trim` | `#777680`–`#c7c5d0` on surfaces | **3.46:1 – 10.06:1** | ≥3:1 Pass |
| Non-text Seekbar inactive track (Light / Dark) | `15-expanded.png` | `#777680` / `#f4f3fc` · `#918f9a` / `#1a1b23` | **4.07:1 / 5.39:1** | ≥3:1 Pass |
| Fallback artwork initials (`DF` / `MH` / `SB`) | `fallback/1`, `2`, `03-first` | `#ffffff` on `#274baa` / `#874021` / `#1c6b45` | **7.86:1 / 7.54:1 / 6.48:1** | ≥4.5:1 Pass |
| Decorative inset list divider (Light) | `phone/setup/03-first.png` | `#dedce5` / `#faf8ff` | **1.29:1** | Decorative (exempt) |

*High-contrast pixel delta (`magick compare -metric AE` below status bar `y ≥ 150`): 3,908 px changed on phone, 3,822 px on tablet, 5,238 px on fold—confirming genuine runtime rendering response to `UiModeManager` contrast `1.0`.*

#### 2. Geometry, Flow Stability & Tree Measurements

- **FLOW-01 anchor stability:** **0.00 dp** horizontal and vertical shift across all measured transitions: F10 Undo snackbar → dismissed (`04-undo` → `04c-after-snackbar`, all 3 targets), HTTP 503 error snackbar → recovered (`2a-before` → `2b-error` → `2c-recovered`, all 3 targets), Fold tabletop scroll (`05a-tabletop` → `05b-tabletop-scrolled`), Settings audio switch toggle (`02a-volume-before` → `after`), and Trim silence commit (`01-settings` → `03-selected`).
- **200% font-scale NavigationRail crowding (Tablet & Foldable):** In `tablet/large/10-f1-01-playlists.xml` (`320 dpi`) and `fold/large/10-f1-01-playlists.xml` / `settings/fold/07-enlarged.xml` (`390 dpi`), the `Playlists` rail label spans `x = 0.0–122.0 dp` (`0..244 px` tablet, `0..296 px` fold = `0.0–121.4 dp`), giving **0 dp leading margin** and sitting **0–2 dp flush** against the directory pane's selected-row accent bar (`Default` text begins at `138.0 dp` / `137.4 dp`). No glyphs clip in English, but horizontal clearance is exhausted.
- **Accessibility tree sweep (clipped vs. unnamed):** Across all 680 emulator XML trees, **0 unclipped unnamed interactive controls** were found. All 34 unnamed clickable `android.view.View` nodes detected in automated sweeping were **viewport-clipped scroll slivers** (`0.5–9.8 dp` tall rows partially scrolled off the bottom/top of a `LazyColumn` or behind the IME, e.g., `fold/probes/05b-tabletop-scrolled.xml` `(452,1815,1895,1823)` `3.3 dp`, `fallback/tablet/6-search-list.xml` `0.5 dp`). All unclipped actionable targets measure **≥ 48.0 × 48.0 dp** (including Fold cover at verified `390 dpi`: `117 px = 48.0 dp`).

### Cross-Screen Inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Welcome / Setup** (`setup/01`) | None | Inline below server field (`ServerScreen`) | Choice: local vs. server | None | N/A | None | Filled `Start on this device` + outlined `Connect to a server` | 1-sentence subtitle under buttons |
| **Views root** (`setup/03`, `probes/20`) | Bottom snackbar above player/nav | None shown | None | Snackbar `Undo` → reserved top-bar slot | Short message + tonal `Add podcasts` (`20b-hide`) | None | Trailing top-bar `Search`, `+`, `⚙`; row `Add`/`Play` | Skippable 3-step `Getting started` card (local empty) |
| **Playlists / Queue** (`light/11`, `feedback/04`, `fallback/2b`) | Bottom snackbar (`Created/Restored Playlist “Outdoors”`) | Bottom snackbar (`The server couldn’t sync… \| Try again`) | None | Snackbar `Undo`/`Redo` → reserved top-bar slot | `This Playlist has no Entries yet.` + tonal `Find Episodes` | None | Trailing top-bar `✏`/`+`/`⚙`; row `Play`/`⋮`; `Make active` text button | Timeline inline Rewind instruction (`probes/09`) |
| **Library / Podcast / Episode** (`light/32`, `dark/21`, `probes/02`) | Bottom snackbar (`Added 1 Entry to “Default”`) | Inline per-row/header (`PodcastPageScreen.kt`) | None | Snackbar `Undo` → reserved top-bar slot | `No Subscriptions yet…` + `Add podcasts` | None | Episode filled `Resume`; Podcast `Subscribe` / green check + `⚙` + `⋮`; selection bottom bar | `Grouped by Download Rule` subtitle; `Show podcast details` |
| **Now Playing & Sheets** (`light/15`, `16`, `dark/36`, `fallback/10`) | Bottom snackbar (`Added…`) | Snackbar + transport `Try again` (code) | Radio/preset sheets (`Add`, `Sleep`, `Switch Playlist`) | Reserved top-bar `Undo` inside Now Playing (`fallback/9`) | None | None | Hero filled `Play/Pause`; sheet trailing `Play next`/`Play last`, `Start timer` | `Already in this Playlist. Moving the Entry keeps your progress.` |
| **Editors (New View / New Playlist / Add podcasts)** (`editing/06`, `feedback/01`, `fallback/15`) | Bottom snackbar after commit | Red field outline + inline message directly below field | None | `Discard draft` + Undo (code); `Ctrl+Z` | `0 Episodes` / `No podcasts found` (code) | None | Trailing pinned `Create View` / `Create Playlist` above IME; inline field search icon | `Your conditions are kept until you create the View.`; example podcast/URL |
| **Settings & Listening stats** (`light/50`, `settings/04`, `trim/02..03`) | Bottom snackbar (`Updated Playback settings`) | Protocol-11 inline `Audio effects unavailable` + per-row suffix | Choice sheets (`Trim silence`, `Appearance`, etc.) | Snackbar `Undo` → top-bar slot | `No listening yet…` + tonal `Find something to play` | None | Immediate switches; sheet trailing `Done` | Section-level help; per-row subtitles; `Keyboard shortcuts` sheet |

**Observed cross-screen mismatches:**
1. **Toolbar Undo vs. Redo accessible wording (minor):** Settled toolbar Undo reads `Undo: Created Playlist “Outdoors”` (colon + past tense, `supplement/20-settled`), whereas toolbar Redo reads `Redo creating Playlist “Outdoors”` (no colon + gerund, `supplement/18-toolbar`, `feedback/04c`).
2. **Snackbar confirmation specificity (minor):** Structural edits name the exact object (`Created Playlist “Outdoors”`, `Added 1 Entry to “Default”`), while playback/audio setting edits emit generic `Updated Playback settings` (`trim/03-selected`, `settings/02b-normalize-after`) without naming the changed setting or value.
3. **Tablet/Foldable root preview top-bar asymmetry (minor/preference):** On two-pane root screens (`sim/tablet/setup/03-first.png`, `sim/fold/setup/03-first.png`), the right preview pane starts directly with a `Latest Episodes` heading (`y = 207 px` tablet) rather than a top-bar baseline aligned with the directory title (`Views`, `y = 64 px`), whereas opened detail panes align their top bar flush at `y = 64 px` (`sim/tablet/light/11-queue.png`).

### Defects vs. Design Preferences vs. Implementation Risks vs. Evidence Gaps

- **Observed defects (all minor):** (1) 200% font-scale NavigationRail `Playlists` crowding at `0–2 dp` on Tablet & Foldable; (2) toolbar Undo/Redo accessible-label phrasing mismatch; (3) generic `Updated Playback settings` snackbar wording; (4) `11-hover` pointer probe (1.3 s) showed hover fill on `Play now` without displaying its tooltip (likely below M3's 1.5 s hover threshold).
- **Owner-fixed design trade-off (not a defect to undo, but scored):** Artwork-led mini and expanded players omit visible podcast and Episode names; with no-cover podcasts (`DF`, `MH`), sighted users only see initials, queue fraction, and date (`Episode · Nov 5`), adding an extra step to confirm which Episode is playing.
- **Implementation risks (code-traced, not observed failing in captures):** (1) `SettingsScreen.kt:53-65` and `SettingsFeedback.kt:3` omit `Trim silence`, `Normalize volume`, `Enhance speech`, and `Mono audio` from `SettingKey`, so offscreen Undo on those four rows won't auto-scroll them into view (`DATA-05` risk); (2) `SettingsScreen.kt:132-139` renders OPML import per-feed results via `results.forEach` inside a single `LazyColumn` `item` (unvirtualized group construction risk for large OPML files per `cross-platform-ui-construction.md`); (3) `ReadModel.kt:35-36, 73-85` defensively copies every `Row` map (`episodes.map { it.toMap() }`) and performs deep structural equality on reload (`O(N)` work on large libraries, though 2 Hz playback ticks are properly isolated onto `playbackProgress`); (4) `MainActivity.kt:245-250` high-contrast lerp leaves `error` (`6.13:1`) and `SubscribedColors` (`6.48:1`) unchanged rather than stepping toward WCAG AAA 7:1; (5) no explicit `ANIMATOR_DURATION_SCALE` / reduced-motion guard exists for `EntryDragging.kt:85` (`delay(1800)`) or `SettingsScreen.kt:63, 86` (`animateScrollToItem`).
- **Evidence gaps (all N/O):** Populated Listening stats chart/table (skipped in `editing`; empty in `settings`/`audio`), timed responsiveness (`RESP-01`, `RESP-02`, `FOOT-02`, physical hardware performance), live TalkBack / Switch Access / Voice Access, live drag-and-drop & OPML drop, live Sharesheet / notifications / permissions dialog, `FLOW-03` mid-typing async arrival, `APPEAR-05` Remove Animations, dark + high-contrast together, desktop caption-bar insets & multi-instance windowing, connected external displays (`B6`), physical hinge feel/occlusion, real audio playback quality, and production server sync.

---

## 2. Core Checklist & Android Platform-Fit Verdicts

All **81 core checklist IDs** (at `3c214b3`, including `RESP-02` and `COPY-05`) are accounted for below. Mac-only and Web-only checklists are **N/A → Android target** and excluded from coverage. Coverage = `(pass + fail) / (pass + fail + N/O)`.

| Target | Pass | Fail | N/O | N/A | Applicable | Coverage | Caps triggered |
|---|---:|---:|---:|---:|---:|---:|---|
| **Android phone** | 51 | 0 | 21 | 9 | 72 | **70.8%** (51/72) | None |
| **Android tablet** | 53 | 0 | 21 | 7 | 74 | **71.6%** (53/74) | None |
| **Android foldable** | 53 | 0 | 21 | 7 | 74 | **71.6%** (53/74) | None |

*(Tablet and Foldable differ from Phone on two applicable two-pane IDs: `FLOW-05` and `SIDE-04` are `N/A` on single-pane Phone and `pass` on Tablet and Foldable.)*

### Core Checklist Summary (All 81 IDs)

| Group | IDs | Phone | Tablet | Foldable | Evidence / Scope |
|---|---|---|---|---|---|
| **Flow stability** | `FLOW-01`, `FLOW-02`, `FLOW-04`, `FLOW-06`, `FLOW-07` | pass | pass | pass | `0.00 dp` core shift across undo/503/settings/trim/tabletop; focus stays in Name/Search; follow-ups above IME/mini player (`SheetFeedbackTest` pass); no empty shells or vanishing blocks; consistent trailing commit placement. |
| | `FLOW-05` | N/A | pass | pass | Tablet/Foldable two-pane app bars align (`y=64px`/`155px`); tabletop panes share 592 dp centered column. |
| | `FLOW-03` | N/O | N/O | N/O | No live async arrival mid-typing exercised (code guards in `SearchScreen.kt` / `AddPodcastsScreen.kt`). |
| **Keyboard** | `KEY-04`, `KEY-08` | pass | pass | pass | Tab / Shift+Tab order & 2 dp focus rings verified in light, dark, 200% (`behaviour/09..10`, `feedback/09..13`); Shortcuts sheet (`feedback/17-shortcuts.png`) + `Meta+/` registration (`MainActivity.kt:120`). |
| | `KEY-01`, `KEY-06`, `KEY-07` | N/O | N/O | N/O | End-to-end keyboard-only traversal of every sheet/menu, international layouts, and PageUp/Down/Space scrolling unexercised. |
| **Alerts, sheets, popovers** | `DLG-01`, `DLG-04`, `DLG-07`, `DLG-09` | pass | pass | pass | Undo snackbars instead of routine confirms; Back dismisses sheets safely (Esc unexercised); sheets never mix Cancel+Done+Back; anchored menus (`12-actions`, `11-right`, `11-switch`) open at trigger/pointer with 1 dp border. |
| | `DLG-02`, `DLG-03`, `DLG-05` | N/O | N/O | N/O | No alert dialog captured in emulator runs. |
| **Controls** | `CTRL-03`, `CTRL-04`, `CTRL-05`, `CTRL-06`, `CTRL-07` | pass | pass | pass | Persistent `OutlinedTextField` labels; bounded field widths & immediate inline validation (`feedback/01-duplicate`, `UiStabilityTest`); M3 button hierarchy; overflow keeps primary actions visible; explicit search scope + `Clear search`. |
| | `CTRL-02` | N/A | N/A | N/A | No hierarchical checkbox tree. |
| | `CTRL-08` | N/O | N/O | N/O | No long cancellable operation captured (OPML/download determinate+stop verified in code only). |
| **Lists & tables** | `LIST-01`, `LIST-02`, `LIST-06`, `LIST-07` | pass | pass | pass | Android list/grouped-feed structure; clear contextual headings; persistent highlight & radio/tab markers; touch tap + keyboard Tab verified (arrow list movement unexercised). |
| | `LIST-03`, `LIST-04` | N/A | N/A | N/A | No multi-column sortable data tables. |
| | `LIST-05` | N/O | N/O | N/O | `Show podcast details` expansion persistence unexercised. |
| **Data safety** | `DATA-01`, `DATA-04`, `DATA-05`, `DATA-06` | pass | pass | pass | F9 real process-death draft recovery (`lifecycle.log`); `Ctrl+Z`/`Ctrl+Shift+Z` + toolbar Redo (`feedback`, `supplement`); Undo/Redo visually navigates to restored Playlist (`DATA-05` code caveat for 4 audio rows); destination/selection/playback/draft survive rotation, fold, freeform resize. |
| **Drag & drop** | `DRAG-01`, `DRAG-03`, `DRAG-05`, `DRAG-06` | N/O | N/O | N/O | Live drag unexercised (code in `EntryDragging.kt` + `SettingsScreen.kt` supplies drag handles, autoscroll, insertion line, Undo, OPML drop, and visible `Move up/down` + `Import OPML` equivalents). |
| **Pointer** | `PTR-03`, `PTR-04` | N/O | N/O | N/O | Cursor shapes unrendered in `screencap`; focus/long-press tooltips verified (`04c`, `UiStabilityTest`), but 1.3 s hover (`11-hover`) showed no tooltip and truncated-input tooltips were unexercised. |
| **Appearance** | `APPEAR-03`, `APPEAR-04`, `APPEAR-09`, `APPEAR-10`, `APPEAR-11` | pass | pass | pass | Light, Dark, System default, and rendered Light high-contrast (`07-contrast-requested.png`) verified (dark+high-contrast N/O); all measured text ≥5.97:1 and non-text ≥3.46:1; coherent 24 dp icons; clear tonal separation; coherent sampled frames. |
| | `APPEAR-05` | N/O | N/O | N/O | No Remove Animations run; no explicit reduced-motion code guards. |
| **Typography** | `TYPE-02`, `TYPE-03`, `TYPE-05`, `TYPE-06`, `TYPE-07`, `TYPE-08` | pass | pass | pass | Clean Roboto weights; ≥12 sp text; 200% scaling without clipping (minor Tablet/Foldable rail crowding noted); 592 dp reading measure; no all-caps/bold-italic misuse; 0 punctuation flags across 591 `strings.xml` entries. |
| **Writing & copy** | `COPY-01`, `COPY-02`, `COPY-03`, `COPY-04` | pass | pass | pass | Specific verbs, Android input wording, actionable blame-free errors, clear empty-state next steps, consistent sentence/domain case. |
| | `COPY-05` | N/A | N/A | N/A | No AI/model-generated content. |
| **Accessibility** | `AX-01`, `AX-02`, `AX-04`, `AX-05` | pass | pass | pass | 0 unclipped unnamed actions across 680 XML trees + `UiStabilityTest` at 1×/2×; non-color cues everywhere; non-gesture alternatives for drag/swipe/sheets; no autoplay on launch. Live TalkBack/Switch/Voice Access N/O. |
| **Launch & onboarding** | `START-01`, `START-02`, `START-03`, `START-04`, `START-06` | pass | pass | pass | Immediate usable launch; skippable & reopenable `Getting started`; concise in-context help; no launch permission ambush (`POST_NOTIFICATIONS` gated on first download in code); standalone works without account. |
| | `START-05` | N/O | N/O | N/O | Permission pre-alert dialog (`IncomingContent.kt:40-46`) not triggered at runtime. |
| | `START-07` | N/A | N/A | N/A | No in-app account creation. |
| **Edit commands** | `EDIT-02` | pass | pass | pass | `Ctrl+A` in fields (`feedback/01..02`) and Episode selection (`probes/03`), Delete in Search (`fallback/6`); Cut/Copy/Paste native (unscripted). |
| | `EDIT-05` | N/O | N/O | N/O | Clipboard URL/rich-copy unexercised. |
| **Windows / Chrome / Settings** | `WIN-03`, `SET-01` | pass | pass | pass | Clean adaptation across portrait, landscape, freeform compact, book, tabletop, cover; clear global/podcast/playlist/player option placement. |
| | `TOOL-06`, `SIDE-03` | N/A | N/A | N/A | No user-hideable toolbar or collapsible sidebar. |
| | `SIDE-04` | N/A | pass | pass | Persistent directory selection highlight (`Default`, `Deep Field`) in two-pane layouts. |
| **Responsiveness** | `RESP-01`, `RESP-02`, `FOOT-02` | N/O | N/O | N/O | Automated emulator runs lack frame timings, timed typing, and physical hardware benchmarks. |

### Android Platform-Fit Signals

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| **L1 · Navigation** | **Native (R/S)** | **Native (R/S)** | **Native (R/S)** | Bottom bar on compact (`setup/03`), rail on expanded/medium (`tablet/setup/03`, `phone/behaviour/03-rotated`), Up only on inner screens, trailing top-bar actions. |
| **L2 · Visual language** | **Native (S)** | **Native (S)** | **Native (S)** | Coherent M3 1.4.0 with PodList blue seed, matched 24 dp outlined/filled icons, crisp 1 dp menu borders, deterministic geometric no-cover tiles. |
| **L3 · Density, text, frame** | **Native (R/S)** | **Native (R/S)** | **Native (R/S)** | `dp`/`sp` sizing, all unclipped targets ≥48 dp at 1×/2×, ≥12 sp text, edge-to-edge clear of status bar/gesture bar/IME, 200% font scale without clipping. |
| **B1 · System navigation** | **Native (R/C)** | **Native (R/C)** | **Native (R/C)** | System Back traverses stacks, dismisses IME before drafts (`fallback/15-1-back`), dismisses sheets/player layers, `enableOnBackInvokedCallback="true"`. |
| **B2 · Preferences & access** | **Native (R/S)** | **Native (R/S)** | **Native (R/S)** | Verified accessibility trees + `UiStabilityTest` at 1×/2×, 200% scaling, Light/Dark/System themes, rendered system high-contrast (`07-contrast-requested.png`). Live TalkBack/language N/O. |
| **B3 · Surfaces & lifecycle** | **Adapted (R/C)** | **Adapted (R/C)** | **Adapted (R/C)** | Verified real `am kill` process-death recovery (`lifecycle.log`); code implements Sharesheet (`Sharing.kt`), contextual `POST_NOTIFICATIONS`, Media3/Auto, launcher shortcuts, SAF OPML (runtime Sharesheet/notifications/widgets N/O). |
| **L4 · Uses the window** | — | **Native (R/S)** | **Native (R/S)** | Rail + `ListDetailPaneScaffold` (narrowed 328/288 dp directory on flat fold), 592 dp reading cap, bounded detail-aligned sheets (`sim/tablet/dark/36-add.png`), side-by-side player & Entries-for-Artwork (`fallback/tablet/10-queue.png`). Minor 200% rail crowding. |
| **B4 · Input parity** | — | **Adapted (R/C)** | **Adapted (R/C)** | Visible 2 dp focus rings, `Tab`/`Shift+Tab`, `Ctrl+F/P/A/Z/Shift+Z`, `Meta+/` panel, hover highlight (`11-hover.png`), right-click context menu (`11-right.png`). Hover tooltip unobserved at 1.3 s; arrow list nav & Esc N/O. |
| **B5 · Windowing & transfer** | — | **Adapted (R/C)** | **Adapted (R/C)** | Tablet freeform `388 × 690 dp` collapse/restore (`probes/11..12`), rotation/fold continuity, OPML drag-and-drop target in code; desktop caption bar, live drag transfer, multi-instance N/O. |
| **B6 · Connected displays** | — | **N/O** | **N/O** | No external display evidence. |
| **L5 · Fold-aware layout** | — | — | **Native (R/S)** | Live `FoldingFeature` bounds (`AdaptiveFrame.kt`): book vertical split (`03-0-book`), tabletop horizontal split with divider (`03-1-tabletop`, `07-1-tabletop`, `05a`/`05b`), rail kept above fold. Physical hinge N/O. |
| **B7 · Fold continuity** | — | — | **Native (R)** | Seamless playback (`0:37 → 1:01 → 1:12 → 1:29`), Podcast detail, and `"Weekend"` draft survival across flat → book → tabletop → closed → flat. |
| **B8 · Cover & inner displays** | — | — | **Native (R/S)** | Distinct cover (`443 × 994 dp`, bottom bar, single pane) vs. inner (`852 × 883 dp`, rail + 2-pane) layouts verified in Light, Dark, 200%, and Search (`probes/11..16`). |

---

## 3. Ten-Category Scores by Target

No checklist failures occurred among verified items, so **no checklist caps** apply to any target. Consistency & polish stays within its stability sub-score's Strong band (`≤ 8.9`). Overall obeys the `min_category + 2.0` rule on all three targets.

### A. Android Phone (Pixel 7)

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **1. Typography** | **8.7** | Crisp Roboto hierarchy (`12–30 sp`), 138–150% leading, 592 dp landscape measure, zero `TYPE-08` issues across 591 strings, clean 200% reflow (`Timeline` tab shortening, wrapped Episode titles in `phone/large/10`, `20`). | `hierarchy`, `craft`, `accessibility` |
| **2. Hierarchy** | **8.4** | Calm, content-first lists without card clutter; single filled primary action per surface (`Resume`, `Play`, `Start on this device`); quiet mini player and bottom bar. Slight competition between `Show podcast details` link and `5 Episodes` count on Podcast headers. | `content-first`, `hierarchy` |
| **3. Spacing & density** | **8.6** | Consistent 8/16 dp rhythm, verified ≥48 dp targets at 1× and 2×, calm personal density, smart compact-landscape editor (`editing/24-f6-03-rotated.png`) placing field beside actions above IME. | `craft`, `conventions` |
| **4. Color & contrast** | **8.8** | Restrained PodList blue seed, independently toned dark surfaces, all measured text 5.97–16.27:1 and controls 3.46–15.10:1, verified pixel-level high-contrast shift (`07-contrast-requested.png`: 6.46→12.40:1). Held below Exemplary because `error` (6.13:1) and `SubscribedColors` (6.48:1) do not step up under high contrast, and dark+high-contrast is N/O. | `color-restraint`, `accessibility` |
| **5. Iconography** | **8.5** | Coherent 24 dp vector set, paired outlined/filled nav glyphs, distinct semantic actions (`Add`, `Mark Played` double-check, green `Subscribed` check, sliders vs. gear). Trailing row glyphs rely on familiarity/tooltips. | `conventions`, `craft` |
| **6. Consistency & polish** | **8.5** *(stability 8.4: Light 8.4 · Dark 8.4 · 200% 8.4)* | `0.00 dp` core shift across all measured snackbar/error/undo/settings flows; clean empty/selection/dark/200% states; crisp 1 dp dark menu borders (`sim/phone/dark/12-actions.png`). Held below Exemplary by minor Undo/Redo label phrasing mismatch (`Undo: Created…` vs `Redo creating…`), generic `Updated Playback settings` copy, and `FLOW-03` N/O. | `craft`, `stability` |
| **7. Clarity** | **7.9** | Plain, specific, blame-free copy and strong empty states (`settings/04-stats`, `feedback/01-duplicate`, `fallback/2b-error`). **Limiting category:** owner-fixed artwork-led players omit podcast and Episode titles—on no-cover podcasts (`fallback/1-expanded`, `2-expanded`), sighted listeners see only `DF`/`MH`, `1/4`, and `Episode · Nov 5`, adding recognition friction. | `plain-language`, `feedback` |
| **8. Platform fit** | **8.6** *(Looks 8.9 · Behaves 8.4)* | L1–L3 and B1–B2 Native, B3 Adapted; `(8.9 + 2 × 8.4) / 3 = 8.6`. Zero Foreign tells; real process-death survival (`lifecycle.log`), IME-first Back, edge-to-edge, live contrast listener. Unobserved live TalkBack, Sharesheet, notifications, and reduced motion restrain Behaves. | `conventions`, `stability` |
| **9. Interaction & feedback** | **8.2** | Responsive inline validation, Undo/Redo via snackbar + toolbar + `Ctrl+Z`/`Ctrl+Shift+Z`, process-death draft recovery, focus outlines, `Getting started` dismiss/reopen. Held back by `RESP-01`/`RESP-02`/`FOOT-02`, live drag-and-drop, and `APPEAR-05` all being N/O, plus `DATA-05` audio-row reveal gap in code. | `forgiveness`, `feedback`, `keyboard-efficiency` |
| **10. Overall** | **8.4** | Strong, calm, unmistakably Android podcast client that serves its core listening loop well across Light, Dark, 200%, and landscape. Held below Exemplary by **Clarity (7.9)** on artwork-only player identification and unverified runtime responsiveness/TalkBack coverage (`cap = 7.9 + 2.0 = 9.9`, non-binding). | Holistic |

### B. Android Tablet (Pixel Tablet)

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **1. Typography** | **8.6** | Same disciplined Roboto scale, 592 dp reading cap preventing wide-line sprawl (`sim/tablet/light/11-queue.png`, `settings/tablet/06-dark.png`), zero `TYPE-08` issues. Loses 0.1 vs. phone for tight `Playlists` rail typography at 200% (`0.0–122.0 dp`). | `hierarchy`, `craft`, `accessibility` |
| **2. Hierarchy** | **8.5** | Strong two-pane list–detail with persistent selection bar (`Default`, `Deep Field`), bounded detail-aligned sheets (`sim/tablet/dark/36-add.png`), side-by-side player (`light/15-expanded.png`), and Entries-replacing-Artwork (`fallback/tablet/10-queue.png`). Root preview pane (`setup/03-first.png`) sits slightly below the directory app bar without a matching header. | `content-first`, `hierarchy` |
| **3. Spacing & density** | **8.2** | Good 592 dp prose restraint and clean portrait (`behaviour/03-rotated.png`) / freeform (`probes/11-window-request.png`) adaptation. Held down by **200% NavigationRail `Playlists` crowding** (`0 dp` leading edge, `0–2 dp` from `Default`'s blue selection bar in `tablet/large/10-f1-01-playlists.png`) and generous empty lateral gutters around 592 dp single-column lists at 1280 dp width. | `craft`, `adaptability` |
| **4. Color & contrast** | **8.8** | Identical verified contrast strength across Light, Dark (`settings/tablet/06-dark.png`), and High-Contrast (`3,822` changed pixels), with the same high-contrast `error`/`SubscribedColors` code caveat. | `color-restraint`, `accessibility` |
| **5. Iconography** | **8.5** | Same coherent 24 dp symbol vocabulary; `Hide Entries` (`×`) cleanly swaps for `Entries · 3 next` in side-by-side player (`fallback/tablet/10-queue.png`). | `conventions`, `craft` |
| **6. Consistency & polish** | **8.3** *(stability 8.4: Light 8.4 · Dark 8.4 · 200% 8.1)* | `0.00 dp` core shift across undo/503/settings/trim; clean freeform resize and portrait transition; slightly lower than Phone due to 200% rail label crowding (`tablet/large/10`), root preview top-alignment asymmetry, and the same Undo/Redo label + generic settings snackbar mismatches. | `craft`, `stability` |
| **7. Clarity** | **8.1** | Same clear copy and empty states; artwork-only player recognition cost is partly eased on tablet when `Entries` sits directly beside transport (`fallback/tablet/10-queue.png`) or when directory context stays visible beside the mini player, though default expanded Now Playing (`light/15-expanded`) still shows no Episode name. | `plain-language`, `feedback` |
| **8. Platform fit** | **8.4** *(Looks 8.6 · Behaves 8.3)* | L1–L4 and B1–B2 Native, B3–B5 Adapted, B6 N/O; `(8.6 + 2 × 8.3) / 3 = 8.4`. Bounded sheets, freeform compact resize (`388 × 690 dp`), hover fill, and right-click context menu shine; held back by 200% rail crowding, unobserved desktop caption bar/multi-instance/drag-and-drop/B6, and 1.3 s hover showing no tooltip. | `conventions`, `adaptability` |
| **9. Interaction & feedback** | **8.3** | Adds verified pointer hover (`11-hover.png`) and right-click context menu (`11-right.png`) alongside keyboard focus/shortcuts and process-death recovery; still held back by unobserved `RESP-01`/`02`/`FOOT-02`, live drag-and-drop, hover tooltip at 1.3 s, arrow list nav, and `APPEAR-05`. | `keyboard-efficiency`, `direct-manipulation`, `forgiveness` |
| **10. Overall** | **8.3** | Thoughtful, genuinely adaptive Android tablet app—far from a stretched phone UI—with bounded sheets, side-by-side player/queue, and clean freeform resize. Held down by **Clarity (8.1)**, **200% rail crowding (Spacing 8.2)**, and unverified desktop-windowing/responsiveness evidence (`cap = 8.1 + 2.0 = 10.1`, non-binding). | Holistic |

### C. Android Foldable (Pixel 9 Pro Fold)

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **1. Typography** | **8.6** | Crisp Roboto scale across both inner (`852 dp`) and cover (`443 dp`) displays, clean 200% cover reflow (`probes/11b-cover-large.png`: `Timeline` tab, stacked row controls), zero `TYPE-08` issues. Same 200% rail label tightness on inner display (`fold/large/10`, `settings/fold/07-enlarged`). | `hierarchy`, `craft`, `accessibility` |
| **2. Hierarchy** | **8.6** | Strongest posture-aware hierarchy of the three targets: flat inner narrows directory to 328/288 dp so Episode titles breathe; **book** cleanly divides Artwork vs. controls across the vertical hinge (`03-0-book`); **tabletop** stacks directory above the full-width horizontal divider and Podcast/transport below (`03-1-tabletop`, `07-1-tabletop`); **cover** collapses cleanly to a calm single column (`03-2-closed`). | `content-first`, `hierarchy`, `adaptability` |
| **3. Spacing & density** | **8.3** | Smart narrow-directory adjustment (`328 dp` / `288 dp` at ≥150% type), aligned 592 dp tabletop columns, and crisp `48.0 dp` (`117 px @ 390 dpi`) cover targets. Held down by **200% inner NavigationRail `Playlists` crowding** (`0.0–121.4 dp`, `0–2 dp` from `Default` accent bar in `fold/large/10-f1-01-playlists.png` and `settings/fold/07-enlarged.png`) and tight scroll cut on `Select Subscriptions` right above the tabletop hinge divider (`05a-tabletop`). | `craft`, `adaptability` |
| **4. Color & contrast** | **8.8** | Verified across inner Light/Dark (`sim/fold/dark/15-expanded`), cover Dark (`probes/11a-cover-dark.png`: `10.02:1` on `Current Entry`), and High-Contrast (`5,238` changed pixels), with the same high-contrast `error`/`SubscribedColors` code note. | `color-restraint`, `accessibility` |
| **5. Iconography** | **8.5** | Same coherent 24 dp set across inner, cover, and tabletop compact bars (`05a-tabletop`). | `conventions`, `craft` |
| **6. Consistency & polish** | **8.4** *(stability 8.4: Light 8.4 · Dark 8.4 · 200% 8.1)* | `0.00 dp` core shift across undo/503/tabletop scroll (`05a` → `05b` keeps 56 dp bar anchored with scrolled tint); cover Search pre-selects `"quiet"` cleanly (`14-cover-search` → `15-cover-query`). Minor blemishes: 200% inner rail crowding, Undo/Redo label mismatch, generic settings snackbar, and `FLOW-03` N/O. | `craft`, `stability` |
| **7. Clarity** | **8.1** | Clear copy and posture transitions; same artwork-only player recognition cost on cover and flat/book/tabletop Now Playing (`03-0`..`03-2`), partially mitigated when Entries replaces Artwork (`fallback/fold/10-queue`, `16-entries`). | `plain-language`, `feedback` |
| **8. Platform fit** | **8.6** *(Looks 8.7 · Behaves 8.5)* | **All five Looks signals (L1–L5) and B1, B2, B7, B8 Native**; B3–B5 Adapted; B6 N/O; `(8.7 + 2 × 8.5) / 3 = 8.6`. Live `FoldingFeature` book/tabletop layouts, seamless multi-posture playback/browsing/draft continuity, and genuine cover vs. inner layouts earn the highest behavioral platform fit of all three targets. Physical hinge feel, live TalkBack, live drag-and-drop, and B6 remain N/O. | `conventions`, `adaptability`, `stability` |
| **9. Interaction & feedback** | **8.4** | All Phone+Tablet interaction strengths (hover, right-click, keyboard focus/shortcuts, Undo/Redo, process-death survival) **plus** verified zero-drop continuity across flat/book/tabletop/cover transitions during live playback, browsing, and editing. Still held below Exemplary by N/O responsiveness timings, drag-and-drop, reduced motion, 1.3 s hover tooltip, and `DATA-05` audio-row code gap. | `user-control`, `forgiveness`, `feedback` |
| **10. Overall** | **8.5** | Standout foldable execution: treats inner flat, book, tabletop, and cover as four first-class geometries rather than one stretched layout, with zero verified checklist failures. Held below Exemplary by **Clarity (8.1)** on artwork-only Now Playing, **200% inner rail crowding (8.3)**, and unverified responsiveness/TalkBack/physical-hinge evidence (`cap = 8.1 + 2.0 = 10.1`, non-binding). | Holistic |

---

## 4. Ranked Findings & Highest-Impact Design Opportunities

*(No blocker or major checklist failures were observed. Findings are ranked by practical user impact, separating observed minor defects, owner-fixed trade-offs, and code-traced implementation risks.)*

### Ranked Findings

1. **[Minor · Observed Defect] NavigationRail `Playlists` label crowds screen edge and adjacent directory pane at 200% font scale**
   - **Targets:** Tablet, Foldable (inner) · **Evidence:** `tablet/large/10-f1-01-playlists.png`/`.xml`, `fold/large/10-f1-01-playlists.png`/`.xml`, `settings/fold/07-enlarged.png`/`.xml`
   - **Measured problem:** `Playlists` spans `x = 0.0–122.0 dp` (`0..244 px` tablet, `0..296 px` fold = `0.0–121.4 dp`), leaving `0 dp` leading margin and `0–2 dp` clearance before the directory pane's blue selection accent bar (`Default` text at `138.0 dp` / `137.4 dp`). Longer localized labels would clip or collide.
   - **Principle / ID:** `craft`, `adaptability` (`TYPE-05` risk, Spacing & density)
   - **Likely cause:** `AdaptiveFrame.kt:115` applies `Modifier.padding(horizontal = 12.dp)` to enlarged rail labels inside standard `NavigationRail`, which expands item width without adding a rail trailing divider/gutter or switching to a wider/horizontally-arranged item.
   - **Smallest useful fix:** At `fontScale >= 1.5f`, cap rail item label `maxLines = 2` with `softWrap = true` or widen the rail's container horizontal padding by `8 dp` with a subtle `outlineVariant` trailing separator so `Playlists` keeps ≥`8 dp` breathing room on both sides.

2. **[Owner-Fixed Trade-off · Clarity Cost] Artwork-led players omit Episode identity on no-cover or same-show Episodes**
   - **Targets:** Phone (most acute), Tablet, Foldable · **Evidence:** `fallback/phone/1-expanded.png`, `fallback/phone/2-expanded.png`, `sim/phone/light/15-expanded.png`, `fold/behaviour/03-2-closed.png`
   - **Measured problem:** When a podcast lacks publisher artwork (or when multiple Episodes share one show cover), Now Playing displays only `DF`/`MH`, `1/4`, and `Episode · Nov 5`. Sighted listeners must tap `Episode` or `Entries` (or long-press the artwork) to confirm which Episode is playing.
   - **Principle / ID:** `plain-language`, `feedback` (Clarity)
   - **Likely cause:** Intentional owner design choice (`android.md` lines 78, 97).
   - **Smallest useful fix (within owner's choice):** Keep names out of the resting player layout, but make pointer hover on artwork immediately surface the existing `ActionTooltip(identity)` (`PlayerPresentation.kt:350`) with a shorter hover delay (e.g. `400 ms`), and allow tapping the `1/4` badge (or adding subtle visual affordance on the `Episode · Nov 5` tile) so one glance or lightweight peek reveals Episode identity without adding permanent title text.

3. **[Minor · Observed Defect] Pointer hover on `Play now` (1.3 s) showed hover fill without tooltip**
   - **Targets:** Tablet, Foldable · **Evidence:** `tablet/behaviour/11-hover.png`, `fold/behaviour/11-hover.png`, `input/matrix.py:148`, `EditorComponents.kt:374`
   - **Measured problem:** Hovering `Play now` for `1.3 s` visibly highlighted the row and circular icon button, but no `PlainTooltip` rendered (whereas keyboard focus `04c-after-snackbar.png` and long-press `UiStabilityTest` displayed tooltips).
   - **Principle / ID:** `discoverable-commands` (`PTR-04`, Android `B4`)
   - **Likely cause:** Default Material 3 `TooltipBox` hover delay (`1500 ms`) exceeds the 1.3 s dwell and feels sluggish for desktop/tablet mouse users.
   - **Smallest useful fix:** Verify pointer-hover triggering in `ActionTooltip` (`EditorComponents.kt:370-377`) so desktop/tablet mouse hover reliably shows `PlainTooltip` within ~500 ms and dismisses on `Esc` or pointer exit.

4. **[Minor · Observed Mismatch] Toolbar Undo vs. Redo accessible phrasing and generic Playback-settings snackbar**
   - **Targets:** Phone, Tablet, Foldable · **Evidence:** `supplement/phone/18-toolbar.png` (`Redo creating Playlist “Outdoors”`) vs. `20-settled.png` (`Undo: Created Playlist “Outdoors”`); `trim/tablet/03-selected.png` (`Updated Playback settings`)
   - **Measured problem:** Toolbar Undo uses a colon + past tense while toolbar Redo drops the colon and uses a gerund; audio-effect changes emit generic `Updated Playback settings` instead of naming the changed setting (e.g., `Trim silence set to Gentle`).
   - **Principle / ID:** `plain-language`, `stability` (Consistency & polish, Clarity)
   - **Likely cause:** Separate string templates for Undo vs. Redo toolbar descriptions and shared generic message for audio effects (`SettingsFeedback.kt`).
   - **Smallest useful fix:** Unify toolbar Undo/Redo phrasing (`Undo: …` / `Redo: …`, or `Undo creating…` / `Redo creating…`) and name the specific setting in audio-effect confirmation snackbars.

5. **[Implementation Risk · Code-Traced] Audio-effect settings omitted from `SettingKey` reveal-on-Undo (`DATA-05` risk)**
   - **Targets:** Phone, Tablet, Foldable · **Evidence:** `frozen/.../SettingsFeedback.kt:3`, `SettingsScreen.kt:53-65`
   - **Measured problem:** `SettingKey` includes `Speed`, `SkipIntro`, `SkipOutro`, and `VolumeBoost`, but omits `Trim silence`, `Normalize volume`, `Enhance speech`, and `Mono audio`; `SettingsScreen.kt:57-62` also maps keys via brittle hardcoded list indices (`+2`, `9`, `13 + ...`).
   - **Principle / ID:** `feedback`, `stability` (`DATA-05`)
   - **Likely cause:** Newer audio settings were grouped under a single `item(key = "audio")` block without adding `SettingKey` entries.
   - **Smallest useful fix:** Give each audio setting its own `SettingKey` and `LazyColumn` item key, and resolve scroll-to-reveal by key lookup rather than manual index arithmetic.

6. **[Implementation Risk · Code-Traced] Unvirtualized OPML results in one `LazyColumn` item & `O(N)` `ScreenData` map copies**
   - **Targets:** Phone, Tablet, Foldable · **Evidence:** `frozen/.../SettingsScreen.kt:132-139`, `ReadModel.kt:35-36, 73-85`
   - **Measured problem:** `opml.progress?.results?.let { item { Column { results.forEach { ... } } } }` constructs every feed result row eagerly in one lazy item; `ScreenData` defensively copies every `Row` map and runs full structural `equals` on each reload.
   - **Principle / ID:** `feedback` (`FOOT-02`, `research/cross-platform-ui-construction.md`)
   - **Likely cause:** Convenience grouping of OPML results and mutable-map safety guards in `ReadModel.kt`.
   - **Smallest useful fix:** Emit OPML progress results with `items(results, key = { "opml-result:${it.feedUrl}" }, contentType = { "opml-result" })`, and adopt immutable row data classes (or versioned list references) in `ScreenData` to avoid full-library copies on sync.

7. **[Implementation Risk · Code-Traced] High-contrast overlay skips `error` / `SubscribedColors`, and no explicit reduced-motion checks**
   - **Targets:** Phone, Tablet, Foldable · **Evidence:** `frozen/.../MainActivity.kt:169-170, 245-250`; `EntryDragging.kt:85`; `SettingsScreen.kt:63, 86`
   - **Measured problem:** At system `contrast = 1.0`, `error` stays at `6.13:1` and `SubscribedColors` light stays at `6.48:1` (both pass 4.5:1/3:1, below WCAG AAA 7:1); no `ANIMATOR_DURATION_SCALE` check governs `animateScrollToItem` or the 1.8 s highlight timer.
   - **Principle / ID:** `accessibility`, `purposeful-motion` (`APPEAR-03`, `APPEAR-05`)
   - **Likely cause:** High-contrast lerp targeted only 4 scheme roles, and Compose relied on default framework animation scaling.
   - **Smallest useful fix:** Add `error` (`#8c0009` light / `#ffd2cc` dark) and `SubscribedColors` (`#005226` light) to the `PodListTheme` contrast lerp, and snap `scrollToItem` instead of `animateScrollToItem` when `ANIMATOR_DURATION_SCALE == 0f`.

### Highest-Impact Design Opportunity per Target

- **Android phone:** Make the artwork-led player's on-demand identification feel effortless *without* adding permanent titles—e.g. a crisp, single-tap or quick-peek identity popover anchored to the `1/4` badge (showing podcast + Episode title + dismiss-on-tap) and consistent `Undo:`/`Redo:` phrasing. *Side-by-side gain:* A listener checking a no-cover podcast in `fallback/1-expanded.png` confirms the Episode in one lightweight peek without leaving Now Playing, lifting Clarity into the high-8s without breaking the owner's artwork-led character.
- **Android tablet:** Fix the 200% NavigationRail spacing (`0–2 dp` clearance on `Playlists`), align the root preview pane's top header baseline with the directory app bar (`setup/03-first.png`), and add responsive desktop-pointer hover tooltips (~500 ms) plus verified desktop caption-bar / drag-and-drop coverage. *Side-by-side gain:* `tablet/large/10-f1-01-playlists.png` gains clean breathing room between rail and selection bar, `setup/03-first.png` aligns both pane tops evenly like `light/11-queue.png`, and `11-hover.png` surfaces an instant action tooltip.
- **Android foldable:** Fix the same 200% inner NavigationRail crowding (`fold/large/10-f1-01-playlists.png`, `settings/fold/07-enlarged.png`), add subtle bottom scroll-fade/padding above the tabletop horizontal hinge divider so `Select Subscriptions` never kisses the fold line (`05a-tabletop.png`), and expose quick-peek Episode identity on the compact cover player (`03-2-closed.png`). *Side-by-side gain:* Inner 200% and tabletop views match the crisp edge precision already achieved in flat 100% and book posture.

### Key Evidence Gaps to Close Next

1. **Populated Listening stats** (30-day interactive chart, table view, and 48 dp info definitions) across all three targets and Light/Dark/200%.
2. **Timed responsiveness on physical hardware** (`RESP-01`, `RESP-02`, `FOOT-02`: tap-to-paint, keystroke latency, scroll hitch rate).
3. **Live accessibility & motion passes:** real TalkBack, Switch Access, `ANIMATOR_DURATION_SCALE = 0` (`APPEAR-05`), and Dark + High-Contrast combined (`APPEAR-03`).
4. **Live system-integration & desktop passes:** live drag-and-drop reorder & OPML drop (`DRAG-01`..`06`), Sharesheet, `POST_NOTIFICATIONS` pre-alert (`START-05`), `FLOW-03` mid-typing async completion, desktop caption bar & multi-instance windowing (`B5`), connected external displays (`B6`), and physical hinge feel.
