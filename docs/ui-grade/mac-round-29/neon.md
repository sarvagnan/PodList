# PodList for Mac — Round 29 Independent UI Audit (Neon)

**Independence disclosure:** Zero advance exposure to prior PodList grades, issue records, git history, other reviewers’ reports, or the live checkout’s app code. This audit uses exclusively the frozen evidence in `podlist-grading/mac-round-29/evidence/` and the local read-only guide `~/Documents/UI_Guidelines` (commit `0c0e8dd`). No app edits, builds, launches, network calls, or delegations were performed.

---

## Pre-Audit Calibration (Scored Before Opening Any PodList Image)

Scored independently on the seven visual categories in `guidelines/rubric.md` prior to consulting `examples/grades/` or opening any PodList capture:

| Category | Things (`02-project-headings.png`) | BBEdit (`30-settings-menus-and-shortcuts.png`) |
|---|---:|---:|
| 1. Typography | 9.3 | 7.6 |
| 2. Hierarchy | 9.4 | 7.4 |
| 3. Spacing & density | 9.2 | 7.2 |
| 4. Color & contrast | 8.5 | 7.6 |
| 5. Iconography | 8.6 | 6.8 |
| 6. Consistency & polish | 8.9 | 7.1 |
| 7. Clarity | 8.8 | 8.2 |
| **7-category mean** | **8.96** | **7.41** |

**Comparison with the guide’s calibration (`examples/grades/README.md`):**
- **Things (`02-project-headings.png`):** Guide averages are **Sol 8.64 / Opus 8.64** (grader range 8.13–9.00). My 8.96 sits +0.32 above the model mean (within the 0.5 inter-grader noise band and inside Opus’s range), mainly because I did not cap Color at 6.9 for the isolated `Buy now!` trial pill under the clarified `APPEAR-04` rule.
- **BBEdit (`30-settings-menus-and-shortcuts.png`):** Guide averages are **Sol 7.81 / Opus 6.73** (combined mean 7.27). My 7.41 sits squarely between Sol and Opus (+0.14 from the combined mean).
- **Calibration takeaway:** My dense-UI baseline is tightly centered; on calm, polished surfaces I should guard against a slight +0.2–0.3 warm bias and apply checklist caps strictly from measured evidence.

**Real reference images inspected for side-by-side macOS 27 comparison:**
- `examples/screenshots/things/02-project-headings.png`, `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`
- `examples/screenshots/apple-reference/07-mail.png` (three-pane macOS 27 Mail shell)
- `examples/screenshots/apple-reference/12-font-book-show-borders.png` (macOS 27 Show Borders chrome baseline)
- `examples/screenshots/apple-reference/23-podcasts-show-playing-scrolled.png` and `30-podcasts-show-playing-scrolled-dark.png` (macOS 27 Podcasts Light/Dark edge-to-edge sidebar and floating bottom playback bar)
- `examples/screenshots/apple-reference/34-podcasts-settings-dark.png` (macOS 27 Dark Settings selected pane accent baseline)

---

## 1. Frame

- **Primary task:** Listeners use Subscriptions, saved Views, and Search to find Episodes, manage ordered Playlists, and control playback while browsing.
- **Target platform:** Mac app (native SwiftUI + AppKit `NSTableView`/`NSOutlineView` hybrid).
- **Era:**
  - **Running release:** macOS 27.2 (Build `26B123`) in a clean Tart `VirtualMac2,1` guest (4 CPUs, 8 GiB RAM).
  - **Build:** SwiftPM optimized release build compiled with Xcode 27.2 (27.2 SDK) with the UI tour flag (`PODLIST_UI_TOUR`), using the shared Rust/SQLite Library engine and local demo server; no `UIDesignRequiresCompatibility` opt-out.
  - **Build kind:** **Current build** (27.2 SDK on macOS 27.2).
  - **Appearance & settings in effect:** App-level `Theme` set to `Light` (`light/`, `borders-light/`) and `Dark` (`dark/`, `borders-dark/`); macOS Accent Color = `Multicolor` (app’s `AccentColor.colorset` active); `-AppleKeyboardUIMode 3` (Full Keyboard Access on); Show Borders off in `light/`/`dark/` and verified on via `accessibilityDisplayShouldShowBorders` in `borders-light/`/`borders-dark/`. Increase Contrast, Reduce Transparency, and Reduce Motion were not captured at runtime (unobserved in PNGs; verified in frozen source only).
- **Posture:** Sovereign personal listening library (sustained browsing and curation) with a persistent bottom playback control surface and transient expandable Now Playing overlay.
- **Audience:** Perpetual intermediate podcast listeners (ordinary Mac users who grow into saved Views, multiple Playlists, and keyboard accelerators).
- **Nearest exemplar:** **Things 3** for posture, visual calm, generous list clarity, and opinionated domain concepts, paired with **BBEdit**’s discipline for putting every command into a complete, stateful menu tree.
- **Measured window dimensions (in points, from `screens.csv` at 2×):**
  - Opening / default width: **1180.0 × 760.0 pt** (`2360 × 1520 px`) — `01` through `46b`, `borders-*` main captures
  - Middle / half-screen tiled width: **960.0 × 1080.0 pt** (`1920 × 2160 px`) — `t01` through `t17`
  - Narrowest / minimum width: **760.0 × 552.0 pt** (`1520 × 1104 px`) — `m01` through `m17` (minimum frame in `MacWindow.swift:59` is `760 × 500 pt`)
  - Settings window: **640.0 pt** wide, dynamically height-sized per pane: Playback `664.0 pt`, Playlists and Podcasts `480.0 pt`, Appearance `379.0 pt`, Help `262.0 pt`, Server `344.0 pt`, Automation `573.0 pt`.
- **Evidence inspected:**
  - **64 original 2× PodList PNGs** visually inspected across `light/` (32), `dark/` (16), `borders-light/` (4), `borders-dark/` (4), plus narrow `m*` (5) and tiled `t*` (3) captures (covering every view, all 6 Settings panes in Light and Dark, sort, filter, empty states, Playlist tabs, Podcast page and description expansion, Now Playing + hover steppers + Playlist chooser, delayed-entry undo, narrow pane-swapping, and Show Borders).
  - **All 188 XCUI accessibility trees** programmatically audited via `measurements.csv` (all 25,035 nodes), `anchors.csv` (3,036 anchor rows), `screens.csv` (188 rows), raw `.txt` snapshots (`light/01-subscriptions.txt`, `03-episode-inspector.txt`, `25b-playlist-chooser.txt`, plus all 85 Light `.txt` files scanned for typographic punctuation), complete `menus.txt`, `timings.csv`, `light/timings.txt`, `dark/timings.txt`, `xcuitest-results.txt`, and frozen Swift source in `evidence/apps/apple/` and `evidence/drivers/PodListUITour.swift`.
  - **50 rendered WCAG 2 pixel contrast pairs** (25 Light, 25 Dark) measured directly on the 2× PNGs.
- **Character (five signature elements; ★ = owner-fixed):**
  1. ★ **Calm three-pane macOS 27 browsing frame:** Edge-to-edge leading sidebar, crisp scannable `NSTableView` list with a quiet 32 pt top status/undo strip, and a contextual trailing Episode Inspector that swaps panes below 950 pt.
  2. ★ **Floating bottom player card with expandable Now Playing:** Centered artwork, circular Play/Skip transport, pinned seek track, and three quiet right-aligned pills (`Sleep`, `Speed`, `Up Next`) in a rounded floating card.
  3. ★ **Deep cobalt brand accent under Multicolor:** `#2B50C8` (Light) / `#3652D0` (Dark fill) / `#9DB1FF` (Dark accent text) paired with high-contrast opaque secondary grays (`#606060` Light / `#A0A0A0` Dark) on monochrome reading surfaces.
  4. ★ **Native non-customizable toolbar with grouped Playlist controls:** Leading sidebar toggle + view title/subtitle, grouped Play/Add/More/Edit capsule (and inline Playlist section switcher at 1180 pt), scoped toolbar search pill, and trailing Inspector toggle.
  5. ★ **Domain-specific listening vocabulary:** `Subscriptions`, `Views`, `Episodes`, `Playlists`, `Entries`, `Position`, `Cursor`/`Current Entry`, `Listening Timeline`, and `Rewind to Here`.
- **Owner decisions recorded (scored against the guide, never targeted for reversal):**
  - Native non-customizable toolbar with grouped Playlist controls; leading sidebar; trailing Inspector; top status row with screen-scoped Undo; bottom player; current domain vocabulary.
  - Narrow windows (< 950 pt) swap sidebar and Inspector panes.
  - Explicit row clicks, reselection of a restored row, and arrow-key selection open the Inspector; returning to a list respects an Inspector the listener hid.
  - Undo preserves subsequent navigation and filter changes (offering `Show Restored Entries` rather than clobbering the active query).
  - Brand accent kept under Multicolor **including the Dark Settings accent** (creates a documented `APPEAR-04` conflict below the 2.5:1 Dark floor; kept in score/cap, excluded from Next Step).
  - System/Light/Dark appearance choices (System default) and glass treatments.
  - Two-click armed Unsubscribe; in-place Playlist deletion with Restore and Close; selected-row Rewind to Here; no Mark All Played in Subscription Settings; release-only Spotlight and Siri/Shortcuts donations; MCP Server off by default.

---

## 2. Flows, Response Timings, and Cross-Screen Inventory

### Recorded Flows

Executed by `drivers/PodListUITour.swift` (`testLight`, `testDark`, `testBordersLight`, `testBordersDark` — all 4 passed in `xcuitest-results.txt`, 188 paired frames total):
1. **Core browsing, sorting & Inspector lifecycle (`01`–`09`, `46`, `46b`; repeated at 960 pt `t01`–`t08` and 760 pt `m01`–`m08`):** Subscriptions → New this week → sort Length ascending/descending and restore Published (`02a`–`02c`) → click Episode opens Inspector (`03`) → hide Inspector (`04`) → navigate away to Subscriptions (`05`) → return preserves hidden Inspector and selection (`06`) → click same row reopens Inspector (`07`) → `⌥⌘I` hides (`08`) → Down Arrow selects row 2 and reopens Inspector (`09`).
2. **List filtering, Library Search & Views (`10`–`15`; `m02b`–`m02c`, `m09`–`m10`, `t09`–`t10`):** Focus search → type `rice` (`10`) → `ricezzz` empty state (`11`) → Esc clears (`12`) → `⌘F` Library Search `rice` (`13`) → Starred (`14`) → All Views (`15`).
3. **Playlists, tabs & New Playlist sheet (`16`–`22`; `m11`–`m15`, `t11`–`t15`):** Default Entries (`16`) → select Entry (`17`) → History empty state (`18`) → Listening Timeline (`19`) → Commute (`20`) → `⇧⌘N` New Playlist sheet (`21`) → type `Weekend` (`22`) → Cancel.
4. **Podcast page & expanded Now Playing (`23`–`26b`; `m16`–`m17`, `t16`–`t17`):** Open Market Hours (`23`) → Show Description (`24`) → open Now Playing (`25`) → hover Speed (`25a-speed`) and Sleep Timer (`25a-timer`) steppers → Playlist › Switch Playlist… (`25b-playlist-chooser`) → Details tab (`26`) → Episode › Open Podcast in Subscriptions (`26b`).
5. **Settings & Menus (`27`–`32`, `38`–`39`):** All 6 Settings panes via toolbar tabs; full 11-menu traversal in Light (`menus.txt`) verifying Commute Entry survives menu walk (`38` → `39`).
6. **Delayed-entry Undo concurrency probe (`40`–`45b`, Light & Dark):** Select Entry 3 in Commute (`40`) → Delete removes Entry and shows `Undo Remove from Playlist` (`41`) → select Entry 2, click Undo (held in flight via `PODLIST_UI_DELAY_ENTRY_UNDO`), focus search and type `Inflation` while `Undoing…` displays (`42`) → release completion (`44`: `"Inflation"` preserved, focus kept, `Undone: Remove from Playlist` + `Show Restored Entries` + `Redo Remove from Playlist` shown) → invoke `Show Restored Entries` (`45` → `45b`: clears filter, reveals and selects restored Entry 3).
7. **Show Borders (`borders-light/`, `borders-dark/`):** 9 frames per appearance (`02`, `03`, `13-new-playlist`, and all 6 Settings panes) with `accessibilityDisplayShouldShowBorders = true`.

### Response-Time Measurements (`timings.csv`, `light/timings.txt`, `dark/timings.txt`)

- **Device & conditions:** `VirtualMac2,1` guest VM (4 CPUs, 8 GiB RAM), macOS 27.2 (Build `26B123`), 1180 × 760 pt window, local demo Library, 5/5 samples per action per appearance, p75 by nearest rank.
- **Method:** In-app `TourResponseTiming` (`NSEvent` input timestamp → `CADisplayLink.targetTimestamp` of first presented frame containing the result; Inspector title’s first frame, excluding deferred details).
- **Limitations:** (1) Measured inside a 4-CPU VM under widely varying host load, not on a physical Mac like the audience’s; (2) Measures final result frame (`targetTimestamp`, erring late by up to 1 frame), not an earlier button highlight or row press; (3) No 120 fps per-keystroke latency (`RESP-02`) or scroll-hitch `ms/s` / 250 ms hang profile (`FOOT-02`) was captured.

| Timed Action (`RESP-01` target: p75 ≤ 200 ms) | Samples | Light p75 (ms) | Light max (ms) | Dark p75 (ms) | Dark max (ms) | Verdict |
|---|---:|---:|---:|---:|---:|---|
| Sidebar → New this week Episode list | 5/5 | 874.1 | 1657.3 | 971.7 | 1442.0 | **Fail** |
| Select Episode → Episode Inspector (pane opens) | 5/5 | 500.2 | 731.0 | 800.5 | 813.2 | **Fail** |
| ↳ *Phase: Input → selection handled* | 5/5 | *173.8* | *374.5* | *149.4* | *426.0* | — |
| ↳ *Phase: Selection handled → Inspector shell body* | 5/5 | *18.7* | *25.7* | *30.6* | *58.9* | — |
| ↳ *Phase: Inspector shell body → first frame* | 5/5 | *300.7* | *337.8* | *344.7* | *613.4* | — |
| Select Episode → Episode Inspector (pane stays open) | 5/5 | 449.9 | 777.0 | 368.8 | 632.6 | **Fail** |
| ↳ *Phase: Input → selection handled* | 5/5 | *194.0* | *273.2* | *293.0* | *316.4* | — |
| ↳ *Phase: Selection handled → Inspector shell body* | 5/5 | *54.4* | *64.1* | *53.3* | *75.3* | — |
| ↳ *Phase: Inspector shell body → first frame* | 5/5 | *112.7* | *528.7* | *197.2* | *241.0* | — |
| `⇧⌘N` → New Playlist sheet | 5/5 | 1344.8 | 2113.4 | 863.5 | 927.1 | **Fail** |
| `⇧⌘N` → editable Name field owns keyboard focus | 5/5 | 522.5 | 619.9 | 278.0 | 335.3 | **Fail** |
| `⌘,` → Settings window | 5/5 | 446.4 | 686.6 | 539.5 | 555.6 | **Fail** |
| Final `e` in `rice` → filtered Episode list | 5/5 | 572.9 | 711.5 | 556.0 | 800.2 | **Fail** |

### Stability Findings (Citing `anchors.csv` and Paired Captures)

- **Delayed-entry Undo holds every core anchor rock-steady (`FLOW-01`, `FLOW-02`, `FLOW-03`, `FLOW-04` PASS):** Across `40-selected` → `41-removed` → `42-pending-query` → `44-delayed-entry-undo` → `45-revealed` → `45b-settled` in both Light and Dark (`anchors.csv`), the Episode `table` stays at `(594.0, 273.0)` (`dx=0.0, dy=0.0`), `library.player` stays at `(384.0, 852.0)` (`dx=0.0, dy=0.0`), and toolbar controls `library.sidebar`, `toolbar.play`, `toolbar.add`, `toolbar.more` hold at `dx=0.0, dy=0.0`. When the delayed Undo completes (`42` → `44`), `library.search` holds `dx=0.0, dy=0.0`, keeps `"Inflation"` intact, preserves keyboard focus (verified before `44` in `PodListUITour.swift:1589` and `focus_search=true` on `45`/`45b`), and exposes `Show Restored Entries` in the reserved 32 pt status strip. Light and Dark anchor geometry match identically across all 85 steps except a 1.0 pt width jitter on `library.status` (`609.0` vs `610.0`) during `44`/`45`.
- **Playlist tabs hold toolbar controls steady (`16-playlist` → `18-history` → `19-timeline`):** `toolbar.play`, `toolbar.add`, `toolbar.more`, and `playlist.section` stay fixed (`dx=0.0, dy=0.0`) because `MacWindow.swift:448` reserves an invisible spacer when the search field is hidden on History and Listening Timeline.
- **Width-dependent status-row shift (observed mismatch, not a `FLOW-01` violation because user navigated):** At 960 pt (`t06-return` → `t11-playlist`) and 760 pt (`m06-return` → `m11-playlist`), `library.status` shifts down by **`dy=+32.0 pt`** (`y=90.5` → `y=122.5` in `anchors.csv`) because `Entries | History | Listening Timeline` drops out of the toolbar into the content area above `Up to date` (`light/t11-playlist.png`, `light/m11-playlist.png`).
- **Narrow-width filter-clear Inspector inconsistency (`m09-filter` vs `10-filter` / `t09-filter`):** Filtering out the selected row hides the Inspector at 1180 pt (`light/10-filter.png`: `Show Inspector`) and 960 pt (`t09-filter`: `Show Inspector`), but leaves the Inspector **open as an empty state** (`Select an Episode`) at 760 pt (`light/m09-filter.png`: `Hide Inspector`, `WindowRestoration.swift:183`), consuming ~260 pt beside a single cramped row.

### Cross-Screen Inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Subscriptions** (`01`, `05`) | Top status strip (`library.status`): `Up to date` / edit notice, secondary gray | Top status strip (`FailureFeedback` red `#B91C1C`/`#FF9FA1`) + Retry | none | Top status strip (`Undo …` trailing button, screen-scoped) | Icon + title + sentence + `Add Podcasts…` (`PodListEmptyState`) | none | Click row chevron / `Edit Download Rules…` top-trailing | `Add Podcasts…` in sidebar / Getting Started |
| **Saved View / Starred** (`02`–`12`, `14`) | Top status strip (`library.status`): `Up to date` / edit notice | Top status strip (`FailureFeedback` red) + Retry | none | Top status strip (`Undo …` / `Redo …` trailing) | `No Matching Episodes` icon + sentence + `Edit View…` & `Clear Search` (`11-empty`) | none | Toolbar `Play Now` + row trailing Play/Add | View condition summary line under status |
| **Library Search** (`13`) | Top status strip (`library.status`) | Top status strip (`FailureFeedback` red) | none | Top status strip (screen-scoped) | `No Matching Episodes` icon + sentence + `Clear Search` | none | Toolbar `Play Now` + `Create View…` top-trailing | Scope chip `Library` in search field |
| **All Views** (`15`) | Top status strip (`library.status`) | Top status strip | none | Top status strip | `No Matching Views` / `New View…` | none | Row click opens View | Sidebar `+ New View…` |
| **Playlist (Entries / History / Timeline)** (`16`–`20`, `40`–`45b`) | Top status strip (`Undone: Remove from Playlist` + `Show Restored Entries`, `44`) | Top status strip (`FailureFeedback` red) + Retry | none | Top status strip (`Undo Remove from Playlist` / `Redo Remove from Playlist`, `41`, `44`) | `No History` icon + explanation + `Play This Playlist` (`18-history`); `No Entries` + `Find Episodes` | none | Toolbar `Play This Playlist` + row Play; `Rewind` on selected Timeline row | History explains manual Played marks; `Entries/History/Timeline` tabs |
| **Podcast Page** (`23`–`24`) | Top status strip (`library.status`) | Top status strip (`FailureFeedback` red) | Two-click armed `Unsubscribe` button in place (`Subscribed` → `Unsubscribe`) | Top status strip | Episode list or empty state | none | Header `Subscribed`, `Share Podcast`, `Copy Feed Address`, row Play/Add | `Show Description` toggle; `Downloads on This Mac` pop-up |
| **Expanded Now Playing** (`25`–`26`) | none | Inline `FailureFeedback` inside player bar + `Retry Playback` | Playlist chooser toggles `Switch Playlist` → `Done` inline (`25b`) | none | `No Chapters` icon + `Choose Details for show notes.` (`25-player`) | Covers browsing panes (disabled hit-testing) | Transport `Play`, `Switch Playlist`, `Open Active Playlist` bottom-leading | `Choose Details for show notes.` |
| **New Playlist Sheet** (`21`–`22`) | Sheet closes & navigates | Inline red caption below Name field (`FormValidationVisibility`) | none | Standard field ⌘Z | Empty `Playlist Name` placeholder (`Create Playlist` disabled) | Sheet modal on parent window | Trailing prominent `Create Playlist` (`Cancel` beside it) | Inline validation after edit/submit |
| **Settings (6 panes)** (`27`–`32`) | Live immediate apply (no banner) | Inline red text (`Color.podListError`) inside relevant Section | none | Field ⌘Z where applicable | `NoLibrarySettings` text when no Library open | none (non-modal window) | Live pickers/switches/buttons per pane | Concise secondary captions under controls (`MacReadableSecondaryStyle`) |

**Inventory mismatches identified:**
1. **Status-row vertical placement (`Subscriptions`/`Views` vs `Playlists` at 960 & 760 pt):** `library.status` sits at `y=90.5` on Views/Subscriptions but shifts `+32.0 pt` down to `y=122.5` on Playlists (`t06-return` vs `t11-playlist`, `m06-return` vs `m11-playlist`) when the Playlist section control wraps below the toolbar.
2. **Empty-Inspector behavior on filter clear (`1180`/`960 pt` vs `760 pt`):** Clearing selection via search hides the Inspector on 1180 pt (`10-filter`) and 960 pt (`t09-filter`), but leaves an empty `Select an Episode` Inspector open on 760 pt (`m09-filter`).
3. **Search field scope wording (`Subscriptions`/`Views`/`Playlists` vs `compact` vs `AX`):** Visual placeholder uses title case `Search This List` (`01`, `02`, `16`), AX label uses sentence case `Search this list` (`screens.csv`), active scope chip shows `This list` (`10-filter`), and compact 760 pt filter shortens it to `List` (`m02b-compact-filter.png`).
4. **Settings vs Podcast Settings icon (`Playlists` vs `Podcasts`):** Toolbar `Playlist Settings…` uses `slider.horizontal.3` (same glyph as `Edit View…`), whereas Podcast `Subscription Settings…` uses `gearshape` (`light/16-playlist.png` vs `light/23-podcast.png`).

---

## 3. Checklist Audit (All 169 Core + Mac IDs)

- **Coverage:** **71.0%** (`110` verified of `155` applicable items: **106 pass · 4 fail · 45 N/O · 14 N/A**; total = **169 IDs**, every ID in `checklist-ids.txt` covered exactly once).
- **Evidence depth:** **64 real 2× PNGs** visually inspected + **188 XCUI accessibility trees** (25,035 nodes in `measurements.csv`, 3,036 rows in `anchors.csv`) + full `menus.txt` + `timings.csv` + frozen Swift source under `evidence/apps/apple/`.

### Failures by Severity
- **Blockers (0):** None.
- **Majors (4):**
  1. **`RESP-01`** (*Interaction & feedback* → caps at 6.9): All 7 timed actions in both Light and Dark exceed p75 ≤ 200 ms (`278.0–1344.8 ms` in VM; `timings.csv`, `light/timings.txt`, `dark/timings.txt`).
  2. **`WIN-03`** (*Platform fit* → caps at 6.9): `Close Now Playing` (`nowPlaying.close`, 28×28 pt) overlaps `Up Next` (`2 next`, 80×27 pt) by **4.0 × 4.5 pt** across all three widths (1180, 960, 760 pt) and both appearances (`measurements.csv`, `PlayerViews.swift:100-127`, `light/25-player.png`, `light/m16-player.png`); expanded `NowPlayingSurface` (`topMargin = 8`) also slices the underlying sidebar `Views` heading in half below the toolbar (`light/25-player.png`, `dark/25-player.png`, `light/t16-player.png`).
  3. **`APPEAR-03`** (*Color & contrast* → caps at 6.9): Under macOS 27 Show Borders (`borders-light/02`, `03`; `borders-dark/02`, `03`), custom `.buttonStyle(.plain)` controls `PodcastNameLinkButton` (`Market Hours` in Inspector, `EpisodeInspector.swift:83-107`) and `player.title` (`PlayerViews.swift:147-162`) display **no visible edge**, and `MacReadableAccentButtonStyle` (`MacAppearance.swift:175-183`) omits `MacButtonShape`.
  4. **`APPEAR-04`** (*Color & contrast* → caps at 6.9; **owner-retained conflict**): Dark Settings selected pane label (`Playback`) measures **`#435FDE` on `#484747` = 1.73:1** (`dark/27-settings-playback.png`), below the **2.5:1** macOS 27.2 Dark floor (owner retains Dark Settings accent under Multicolor). Light system `.navigationSubtitle` also measures 3.95:1 (`light/03-episode-inspector.png`).
- **Minors (0):** None.

### Complete 169-ID Verdict Table

| ID | Verdict | Severity (if fail) | Evidence / Dependency Reason |
|---|---|---|---|
| APP-01 | pass | — | `menus.txt`: `About PodList` (short name ≤16 chars, no version) in its own top group in `PodList` menu. |
| APP-02 | pass | — | `menus.txt`, `light/27-settings-playback.png`, `PodListUITour.swift`: `Settings…` in App menu opens movable 6-pane Settings window at `⌘,`. |
| APP-03 | N/O | — | `menus.txt` omits system `Services` submenu (24 pt gap `y=154..178`); consuming Services in text/context menus untested at runtime. |
| APP-04 | pass | — | `menus.txt`: `Hide PodList`, `Hide Others`, `Show All`, `Quit PodList` in standard order with standard AppKit selectors (`hide:`, `hideOtherApplications:`, `unhideAllApplications:`, `terminate:`). |
| APPEAR-01 | pass | — | `light/` & `dark/` paired sets both legible; `AppearanceSettingsScreen` (`LibrarySettingsScreens.swift:167-178`) offers `System` (default), `Light`, `Dark`; live `MacAppearanceController` sets `NSApp.appearance = nil` for `System`. |
| APPEAR-02 | pass | — | `MacAssets.xcassets/AccentColor.colorset` applies brand blue under Multicolor (`light/02`, `16`; `dark/03`, `16`); `MacAppearance.swift:150-171` checks `AppleAccentColor` default and respects user accent choice (runtime fixed-accent switch unobserved in PNGs, verified in code). |
| APPEAR-03 | **fail** | **major** | `borders-light/02`, `03` and `borders-dark/02`, `03`: custom `.plain` buttons `PodcastNameLinkButton` (`Market Hours` in Inspector) and `player.title` show no border with Show Borders on (`EpisodeInspector.swift:83`, `PlayerViews.swift:147`, `MacAppearance.swift:175`). Increase Contrast & Reduce Transparency runtime renders unobserved (variants exist in `MacGlass.swift`/`MacAppearance.swift`). |
| APPEAR-04 | **fail** | **major** | `dark/27-settings-playback.png`: Dark Settings selected pane label (`Playback`) measures `#435FDE` on `#484747` = **1.73:1** (< 2.5:1 Dark floor; **owner-retained decision**). Light `.navigationSubtitle` measures 3.95:1 (`light/03`). All app-styled secondary text passes 4.5:1 (`4.53:1–15.83:1`). |
| APPEAR-05 | N/O | — | `NowPlayingSheet.swift:307, 333` checks `accessibilityReduceMotion` to disable expand animation; no runtime Reduce Motion capture recorded. |
| APPEAR-06 | pass | — | `light/01..46b`, `dark/01..46b`, `MacGlass.swift`: Liquid Glass is restricted to toolbar controls; Episode rows, Inspector, and show notes use standard/opaque content surfaces. |
| APPEAR-07 | pass | — | `MacGlass.swift:36`: custom glass uses `.regular` without glass-on-glass stacking; `PlayerBar` uses opaque `podListPlaybackBarSurface`. |
| APPEAR-08 | pass | — | Current 27.2 SDK build on macOS 27.2: edge-to-edge sidebar and native toolbar glass capsules match Apple reference captures (`07-mail`, `23-podcasts`); no custom background painted over system bars or clipped controls (`light/02`, `24`, `dark/03`). |
| APPEAR-09 | pass | — | Consistent SF Symbols across sidebar, toolbar, Inspector, player, and Settings (`light/03`, `27`); weights match adjacent text and standard glyphs keep standard meanings. |
| APPEAR-10 | pass | — | Clear tonal/border separation between controls, sidebar, list, Inspector, and floating player card (`light/03`, `dark/03`). |
| APPEAR-11 | N/O | — | Settled captures (`README.md`) cannot establish every intermediate loading/transition frame. |
| AX-01 | pass | — | All 168 unique interactive controls across all 188 frames in `measurements.csv` have explicit, action-specific accessible names (including Settings pop-ups/switches/secure pairing field, row buttons, player controls, and icon-only toolbar/Inspector controls). |
| AX-02 | pass | — | Selection uses checkmarks/fill + weight (`25b`), Active Playlist has speaker symbol + subtitle (`16`), `Current Entry` has play symbol + text (`16`), unplayed/in-progress uses text `State` column or half-circle icon (`02`, `m02`). |
| AX-03 | pass | — | `MacTextSize.swift:6-85` + `light/29-appearance.png` + `menus.txt`: `Text Size` scales 100%–200% via Settings and `View › Bigger`/`Smaller`/`Actual Size`, reflowing rows via `StoredReadingList` (enlarged-text runtime PNG not in round 29 set; code verified). |
| AX-04 | N/O | — | Voice Control / Switch Control not exercised at runtime (non-gesture alternatives exist for all swipes/drags in menus & Inspector). |
| AX-05 | pass | — | Playback never autoplays on launch (`01` paused), offers explicit Play/Pause/Stop controls, and displays visual state/position/timestamps (`01`, `16`, `25`). |
| COPY-01 | pass | — | Action labels use specific verbs (`Create Playlist`, `Undo Remove from Playlist`, `Show Restored Entries`, `Edit Download Rules…`); Mac input verbs (`Click`, `window`) used in `PodListHelp`. |
| COPY-02 | pass | — | `FailureFeedback`, `FormValidationVisibility`, `ServerSettingsScreen`, and `LibrarySettingsScreens` show errors inline near cause with direct, blame-free recovery (`Retry`, specific rules). |
| COPY-03 | pass | — | Empty states (`light/11-empty.png`: `Edit View…`/`Clear Search`; `light/18-history.png`: `Play This Playlist`; `light/25-player.png`: `Choose Details for show notes.`) give clear next steps. |
| COPY-04 | pass | — | Consistent capitalization by element type; concise sentence-case tooltips in code (e.g., `"Open Now Playing"`, `"Resume in this playlist"`, `"Open Market Hours in Subscriptions"`, all ≤75 chars). |
| COPY-05 | N/A | — | App generates no AI/model content (`MCP Server` is an external automation bridge, off by default). |
| CTRL-01 | pass | — | Native Mac pop-ups, switches in grouped Settings forms, segmented controls (`Entries/History/Timeline`, `Chapters/Details`), push buttons, and native `NSTableView` (`light/16`, `25`, `27`–`32`). |
| CTRL-02 | N/A | — | No hierarchical checkbox tree with mixed parent state exists in the app. |
| CTRL-03 | pass | — | All text fields keep persistent labels (`Name` in `21-new-playlist`, `Skip intro`/`Skip outro` in `27`, `Pairing code or link` secure field in `31`, optional fields explicitly marked `(optional)` in `ViewEditorScreen`). |
| CTRL-04 | pass | — | Numeric fields sized appropriately (`Skip intro`/`Skip outro` 90 pt, `27`), `PlaylistNames.problem` and `FormValidationVisibility` give timely field-specific validation (`PlaylistSettingsViews.swift:12-30`). |
| CTRL-05 | pass | — | Custom controls use native SwiftUI/AppKit `Button` / `NSButton` press states (`MacDefaultButtonStyle`, `MacGlassButtonStyle`, `NativePodcastLinkButton`); prominence comes from style (`.borderedProminent`), not enlarged dimensions. |
| CTRL-06 | pass | — | `toolbar.more` pull-down groups related Episode actions while primary actions (`Play Now`, `Add to a Playlist`, `Edit View…`/`Playlist Settings…`) remain directly visible in the toolbar (`02`, `03`, `16`). |
| CTRL-07 | pass | — | Search explicitly displays scope (`Search This List` / `This list` in `10-filter`, `Library` in `13-library-search`, `Search Episodes` in `23-podcast`); no search history list is displayed. |
| CTRL-08 | pass | — | `OPMLImportProgress`, `EpisodeDropProgress`, and `Undoing…` (`42-pending-query.png`) show determinate/indeterminate progress and `Cancel Import` / `Cancel Feed Refresh` in `menus.txt`. |
| DATA-01 | pass | — | Library edits persist via SQLite/Rust engine (`MacApplicationDelegate.applicationShouldTerminate` flushes playback; sheets keep drafts in `editing.drafts` until saved/cancelled; `42`–`44` preserves filter/edits). |
| DATA-02 | N/A | — | Library-backed database app with live autosave, not a file-based explicit-save document editor. |
| DATA-03 | N/A | — | No document file Revert To / Versions model (Library app). |
| DATA-04 | pass | — | Multi-step Library Undo/Redo via `⌘Z`/`⇧⌘Z` and `Edit` menu (`MacTextUndo.swift`, `EpisodeEditingViews.swift:624-634`, verified in `41`–`45b` and `PodListUITour`). |
| DATA-05 | pass | — | `light/44-delayed-entry-undo.png` → `45-revealed.png` → `45b-settled.png`: Undo restores Entry without clobbering active search and offers `Show Restored Entries` to reveal and select it. |
| DATA-06 | N/O | — | `WindowRestoration.swift` persists destination, search, selection, scroll anchor, pane widths, and collapsed sidebar sections via `@SceneStorage`, but the tour launches with `-ApplePersistenceIgnoreState YES` so relaunch restoration was unobserved at runtime. |
| DATA-07 | N/O | — | `LibraryFileActions.importOPML`/`exportOPML` use standard `NSOpenPanel`/`NSSavePanel` (`PodList.opml`), but file dialogs were not opened in the round 29 capture set. |
| DATA-08 | N/A | — | Library app, not a file-based document app (`OPML` is import/export only). |
| DLG-01 | pass | — | Alerts reserved for unopenable PodList links (`PodListMac.swift:104`, `MacWindow.swift:69`) and irreversible permanent deletion (`Delete Permanently…`); routine removals use Undo (`41`) and Unsubscribe uses in-place two-click arming. |
| DLG-02 | pass | — | Alert titles concise (`Cannot Open PodList Link`) and informative text explains what to do without repeating buttons. |
| DLG-03 | pass | — | Alerts/sheets use 1–2 concise result-oriented verb buttons (`Cancel` / `Create Playlist` in `21`–`22`; `OK` only on informational link-error alert). |
| DLG-04 | pass | — | `light/21-new-playlist.png`, `22-playlist-name.png`, `PlaybackKeyboardGuard.swift:124-160`: `Cancel` is safe exit, default button (`Create Playlist`) trailing, Esc and `⌘.` cancel sheets. |
| DLG-05 | pass | — | Destructive commands use `.destructive` role (`Delete Playlist`, `Delete View`, `Delete Permanently…`) and are never the default button (`PlaylistSettingsViews.swift:166`, `LibraryCommands.swift:188`). |
| DLG-06 | pass | — | Single sheet at a time at content-sized default width (`420 pt` in `21-new-playlist.png`, `ContentSizedPanel.swift`), blocking only its parent Library window. |
| DLG-07 | pass | — | Sheets pair `Cancel` + action (`Create Playlist`/`Save`/`Import`) or single `Close` (deleted Playlist Settings); never `Cancel`, `Done`, and `Back` together (`PodListSheet.swift`, `PlaylistSettingsViews.swift`). |
| DLG-08 | N/O | — | `Add Podcasts` is declared as a `UtilityWindow` (`PodListMac.swift:156`), but was not captured during the round 29 `grade()` run. |
| DLG-09 | N/A | — | No custom popovers are used in the Mac UI (uses native menus, sheets, and `UtilityWindow`). |
| DRAG-01 | N/O | — | `EpisodeTransfer.swift`, `NativeEpisodeTable.swift`, and `LibraryDrops` implement drag-and-drop with menu equivalents (`Move Up`/`Move Down`/`Add to a Playlist…`), but `testDragsLight` was not run in the round 29 log. |
| DRAG-02 | N/O | — | `PlaylistDragSession.operation` (`EpisodeTransfer.swift:83-85`) implements same-container move, different-container copy, and Option-copy, but runtime drag was not executed in round 29. |
| DRAG-03 | N/O | — | `EpisodeDrop.prepare` (`EpisodeTransfer.swift:150`) commits dropped batches as one undoable step, but runtime drop undo was not executed in round 29. |
| DRAG-04 | N/O | — | `EpisodeTransfer.pasteboardItem()` exports `.podListEpisode`, `.URL`, and `.string` in fidelity order and supports multi-row drags, but runtime drag was not executed in round 29. |
| DRAG-05 | N/O | — | Drag image, source state, insertion cues, and failed-drop feedback were not captured in round 29. |
| DRAG-06 | N/O | — | Autoscroll during drag and dropped-item selection persistence (`EpisodeTransfer.swift:154`) were not captured in round 29. |
| DRAG-07 | N/O | — | Single-motion select-and-drag and inactive-window drag were not captured in round 29. |
| EDIT-01 | pass | — | `menus.txt` heads `Edit` with `Undo` / `Redo`; `MacTextUndo.swift` & `EpisodeEditingViews.swift:624-634` label operations (`Undo Remove from Playlist`, `Undo Typing`, `Redo Settings for Commute`). |
| EDIT-02 | N/O | — | `menus.txt` has `Cut`, `Copy`, `Paste`, `Delete`, `Select All` with standard selectors (`cut:`, `copy:`, `paste:`, `delete:`, `selectAll:`); Delete removes Entry in `41`, while Cut/Copy/Paste clipboard preservation wasn't directly tested in round 29. |
| EDIT-03 | pass | — | `menus.txt` preserves standard `Edit › Find` submenu (`Find…`, `Find and Replace…`, `Find Next`, `Find Previous`, `Use Selection for Find`, `Jump to Selection`); `LibrarySearchShortcut` (`MacWindow.swift:993`) defers `⌘F` to native `NSTextView` Find when editing non-field-editor text. |
| EDIT-04 | pass | — | `menus.txt`: `Edit` exposes `Spelling and Grammar`, `Substitutions`, `Transformations`, `Speech`, `AutoFill`, `Start Dictation…`, and `Emoji & Symbols`. |
| EDIT-05 | N/O | — | `SelectionCopyContent.pasteboardItem()` (`SelectionCommands.swift:209`) provides `.string` + `.URL`, and `Copy Link`/`Copy PodList Link`/`Copy Feed Address` exist in `menus.txt`, but pasteboard inspection wasn't run in round 29. |
| EXTRA-01 | N/A | — | App has no menu bar extra by design. |
| EXTRA-02 | N/A | — | N/A → no menu bar extra. |
| EXTRA-03 | N/A | — | N/A → no menu bar extra. |
| EXTRA-04 | N/A | — | N/A → sovereign Library app, not a quick-access menu-bar utility. |
| FILE-01 | pass | — | `menus.txt` & `LibraryCommands.swift:135-145`: `File` exposes `New Window`, `New View…` (`⌘N`), `New Playlist…` (`⇧⌘N`), `Open in New Window`, `Add Podcasts…` (`⇧⌘A`), `Import OPML…` (`⌘O`), `Export OPML…`, `Close` (`⌘W`), `Close All` (`⌥⌘W`). |
| FILE-02 | N/A | — | Library app (does not open recent document files; OPML is one-shot import). |
| FILE-03 | pass | — | `menus.txt`: `Close` (`performClose:`) and `Close All` (`closeAll:`) present; `⌘W` verified closing Settings in `PodListUITour.swift:269`. |
| FILE-04 | N/O | — | `Export OPML…` (`LibrarySettingsScreens.swift:622`) leaves Library open while writing OPML, but was not executed at runtime in round 29. |
| FILE-05 | N/A | — | Podcast audio library app with no printable document output. |
| FLOW-01 | pass | — | `anchors.csv`: table, player, sidebar toggle, and toolbar action buttons hold `dx=0.0, dy=0.0` across delayed-entry undo (`40`–`45b`) and Playlist tab switches (`16`–`19`) in Light and Dark. |
| FLOW-02 | pass | — | `screens.csv` (`focus_search=true` across `10`–`13`, `42`, `45`, `45b`, `m02b`–`m02c`, `m09`–`m10`, `t09`–`t10`) and `PodListUITour.swift:1589` confirm focus stays in search during late Undo completion. |
| FLOW-03 | pass | — | `light/42-pending-query.png` → `44-delayed-entry-undo.png` (and Dark counterpart): typed query `"Inflation"` and matching selection survive late-arriving Undo completion untouched. |
| FLOW-04 | pass | — | `light/41-removed.png`, `44-delayed-entry-undo.png`, `dark/44-delayed-entry-undo.png`: `Undo Remove from Playlist`, `Show Restored Entries`, and `Redo Remove from Playlist` sit in the top status row, fully visible above the table and clear of the bottom player. |
| FLOW-05 | pass | — | `light/25-player.png`, `dark/25-player.png`, `t16-player`, `m16-player`: paired Now Playing panes (Chapters/Details and Up Next) align on the same top edge and height. |
| FLOW-06 | pass | — | No bare section heading without content or vanishing help/example block observed across any captured flow (`01`–`46b`, `t01`–`t17`, `m01`–`m17`). |
| FLOW-07 | pass | — | Main actions keep consistent placement across screens of the same kind at each width (toolbar Play/Add/More + row trailing actions on lists; trailing primary button on sheets). |
| FMT-01 | pass | — | App has no formatted-text editing; `Format` menu is appropriately omitted (`menus.txt`). |
| FMT-02 | N/A | — | N/A → `FMT-01` (no formatted-text editing). |
| FOOT-01 | N/O | — | Bundle size, launch time, idle CPU/memory, and WindowServer impact were not measured in the round 29 evidence. |
| FOOT-02 | N/O | — | No long-list scroll hitch rate (`ms/s`) or 250 ms main-thread hang trace was captured (`TourMainThreadWatchdog` only samples stalls ≥ 5 s). |
| HELP-01 | pass | — | `menus.txt` & `ConnectionViews.swift:128-167`: `Help` is the trailing menu; `PodList Help` opens substantive task documentation and shortcut reference (not a framework stub). |
| HELP-02 | pass | — | `menus.txt`: `Help` preserves `_SC_SEARCH_FIELD` / `_SC_RESULTS_TABLE` above `PodList Help`, separated from `Getting Started`. |
| KEY-01 | pass | — | Tour runs with Full Keyboard Access (`-AppleKeyboardUIMode 3`), exercises keyboard navigation (`⌥⌘I`, `↓`, `Esc`, `⌘F`, `⇧⌘N`, `⌘,`, `⌘W`, `Delete`), and `PlaybackKeyboardGuard`/`NowPlayingEscapeHost` prevent traps. |
| KEY-02 | pass | — | `KeyboardShortcuts.swift`, `LibraryCommands.swift`, `PlaybackCommands.swift`: standard shortcuts (`⌘,`, `⌘N`, `⌘O`, `⌘W`, `⌘Z`, `⇧⌘Z`, `⌘F`, `⌘.`, `Esc`, `⌘+`/`⌘-`/`⌘0`) retain standard meanings (`⌘.` stops playback only outside sheets). |
| KEY-03 | pass | — | Frequent commands have `⌘`/`⇧⌘`/`⌥⌘` shortcuts (`KeyboardShortcuts.swift`); zero custom Control bindings (`⌃⌘S` in `LibrarySidebarCommands` is the system Show/Hide Sidebar binding allowed by KEY-03). |
| KEY-04 | pass | — | Visible focus rings on focused controls (`light/21-new-playlist.png`, `26-details.png`, `27-settings-playback.png`, `dark/27-settings-playback.png`); `New Playlist` focuses `Name` field on open (`timings.txt` verifies field editor ownership). |
| KEY-05 | pass | — | `PodListShortcut.notation` and `PodListHelp` use `⌥⇧⌘` modifier order and uppercase/symbolic keys (`⌘+`, `⌘−`, `⌘0`, `↩`, `←`, `→`). |
| KEY-06 | pass | — | Custom shortcuts use standard letters/arrows/comma/brackets with `⌘`/`⇧⌘`/`⌥⌘` (no layout-fragile extra modifiers on shifted punctuation); `PlaybackCommands` uses `⌘[` (standard macOS Back). |
| KEY-07 | N/O | — | Page Up / Page Down / Home / End / Shift-Space scrolling were not exercised in round 29 (`LibraryPlaybackSpaceHost` claims plain `Space` on `NSTableView` for Play/Pause, documented in `PodListHelp`). |
| KEY-08 | pass | — | `PodListHelp` (`ConnectionViews.swift:136-164`, reachable from Help menu and Settings › Help) documents all shortcuts including bare-key `Space` and `Return` guards (`PlaybackKeyboardGuard` prevents intercepting text entry). |
| LIST-01 | pass | — | Hierarchical navigation uses `NSOutlineView` sidebar (`01`–`46b`); flat Episode/Entry/Timeline lists use multi-column `NSTableView` (`02`, `16`, `19`). |
| LIST-02 | pass | — | Multi-column headings (`Episode`, `Published`, `Length`, `State`; `Entry`, `Position`; `Date`) are title-case nouns without ending punctuation (`02`, `16`, `19`); single-column lists have clear contextual titles. |
| LIST-03 | pass | — | `light/02a-shortest.png`, `02b-longest`, `02c-order-restored` verify clicking `Length` sorts ascending, reverses descending, and restores `Published`; `NativeEpisodeTable` supports resizable columns (`"Episodes, resizable columns"`). |
| LIST-04 | pass | — | `NativeEpisodeTable` provides clear multi-column tracking with tabular figures and middle-ellipsis truncation (`NativeEpisodeCell.swift:529`, `03-episode-inspector.png`). |
| LIST-05 | N/O | — | `WindowContext.collapsedSidebarSections` persists disclosure state in code (`WindowRestoration.swift:38`), but disclosure toggle and Option-click descendant expansion were not exercised at runtime in round 29. |
| LIST-06 | pass | — | Sidebar keeps destination highlighted (`01`–`46b`); Playlist chooser (`25b-playlist-chooser.png`) marks chosen Playlist (`Default`) with a checkmark. |
| LIST-07 | pass | — | Clicking rows gives `NSTableView` focus, arrows move and open Inspector (`09-arrow`, `t08-arrow`, `m08-arrow`), single-click selects (`03`), double-click/Return activates (`NativeEpisodeTable.swift:208, 667`), and type-to-select is implemented in `NativeEpisodeTable` (type-to-select runtime test sits in unused `captureLibrary`, verified in source). |
| MENU-01 | pass | — | `menus.txt`: `PodList · File · Edit · View · Podcast · Saved Views · Episode · Playlist · Controls · Window · Help` follows exact macOS menu order and app hierarchy. |
| MENU-02 | pass | — | `menus.txt` + `MenuCommandActions.swift`: every toolbar, sidebar, Inspector, player, Podcast-page, and context-menu command has a menu-bar equivalent. |
| MENU-03 | pass | — | `menus.txt`: unavailable items stay visible and dimmed (`enabled=false`), empty submenus (`Resume in Playlist`, `Play Chapter`, `Go to Chapter`) remain openable, and toggles use stateful titles (`Play`/`Pause`, `Hide Sidebar`/`Show Sidebar`, `Show Inspector`/`Hide Inspector`, `Clear on Played`). |
| MENU-04 | pass | — | `menus.txt`: concise title-case verb phrases with true `…` ellipses on input-requiring commands (`Settings…`, `New View…`, `New Playlist…`, `Add Podcasts…`, `Import OPML…`, `Rewind to Here…`, `Go to Time…`). |
| MENU-05 | pass | — | `menus.txt`: at most one level of submenus throughout; no inconsistent decorative menu icon confetti. |
| MENU-06 | pass | — | `menus.txt`: standard Option alternates (`Close All`, `Minimize All`, `Zoom All`, `Arrange in Front`) require only Option and have standard equivalents. |
| PTR-01 | N/O | — | `EpisodeTableContextMenu.swift` and `PlaylistContentView.swift` build contextual menus omitting irrelevant items, but no open context menu was captured in round 29. |
| PTR-02 | N/O | — | Context menus are concise and omit shortcuts in code (`EpisodeTableContextMenu.swift:20`: `keyEquivalent: ""`), but no open context menu PNG was captured in round 29. |
| PTR-03 | N/O | — | `PodcastNameLinkButton` and `NativePodcastLinkButton` set `.pointingHand` on hover (`EpisodeInspector.swift:99`, `NativeEpisodeCell.swift:283`), but pointer cursor shapes are not visible in window captures. |
| PTR-04 | pass | — | Action-specific `.help(...)` / `toolTip` strings present across toolbar, row actions, Inspector, and player (`PlayerViews.swift`, `MacWindow.swift`, `NativeEpisodeCell.swift`, `EpisodeInspector.swift`); truncated titles get `.help(title)`. |
| PTR-05 | N/O | — | `NativeEpisodeTable.swift:698-705` computes clicked unselected row without altering `selectedRowIndexes`, but unselected-row secondary click was not captured at runtime in round 29. |
| RESP-01 | **fail** | **major** | `timings.csv`, `light/timings.txt`, `dark/timings.txt`: all 14 p75 values (7 actions × Light/Dark, 5/5 samples each in `VirtualMac2,1` VM) exceed 200 ms (`278.0–1344.8 ms`; `Shift-Cmd-N` Light reaches 1344.8 ms, exceeding 1 s). Hardware/VM limitations documented in § 2. |
| RESP-02 | N/O | — | No 120 fps keystroke latency measurement or drag/resize animation hitch rate (`ms/s`) was recorded (`Final e in rice` measures filtered-list result frame, not typed-character frame latency). |
| SET-01 | pass | — | App-wide preferences live in the 6-pane Settings window (`27`–`32`), per-podcast rules in Subscription Settings, per-playlist rules in Playlist Settings, and View criteria in Edit View. |
| SET-02 | pass | — | Does not duplicate accessibility/scrolling preferences; `Theme` (`AppearanceSettingsScreen`, `LibrarySettingsScreens.swift:169`) offers `System` (default), `Light`, and `Dark` — permitted under revised `SET-02`. |
| SET-03 | pass | — | `light/27`–`32`, `dark/27`–`32`: non-customizable 6-pane toolbar stays visible with selected pane highlighted, window resizes cleanly to each pane height (`262–664 pt`), and minimize/zoom traffic lights are dimmed (`enabled=false` in `measurements.csv`). |
| SET-04 | pass | — | Settings window title matches each pane (`Playback`, `Playlists and Podcasts`, `Appearance`, `Help`, `Server`, `Automation` in `measurements.csv`); SwiftUI `Settings` restores last pane on reopen (reopen after quit unobserved). |
| SET-05 | pass | — | `light/27`–`32`, `dark/27`–`32`, `LibrarySettingsScreens.swift`: ordinary preferences apply live without Save/Apply/OK buttons; sync scope/exceptions are stated beside controls. |
| SET-06 | pass | — | Fixed-size Settings window has disabled zoom (`_XCUI:ZoomWindow enabled=false` on all 6 panes); relaunch exclusion not observed at runtime (handled by macOS `Settings` scene). |
| SIDE-01 | pass | — | `light/01`, `dark/01`: navigation sidebar sits on the leading edge and is visible by default at 1180, 960, and 760 pt. |
| SIDE-02 | pass | — | `light/01`–`46b`: flat 2-level hierarchy (section header `Views`/`Playlists`/`Library` → items); deeper content lives in the adjacent table and Inspector. |
| SIDE-03 | pass | — | Hidden sidebar (`m03-click`) has toolbar toggle (`Show Sidebar`), `View › Show Sidebar` (`menus.txt`), and `⌃⌘S` (`LibrarySidebarCommands`); hidden Inspector (`04-hidden`) has toolbar toggle, `View › Show Inspector`, and `⌥⌘I`. |
| SIDE-04 | pass | — | `light/01`–`46b`, `dark/01`–`46b`: sidebar persistently highlights the active destination (accent fill when focused, gray fill when list/Inspector has focus). |
| SIDE-05 | pass | — | `light/03`, `dark/03`, `light/m03-click`: crisp 1 pt split dividers remain visible at all widths. |
| SIDE-06 | pass | — | `MacWindow.swift:343-345`: sidebar keeps `.environment(\.macTextScale, 1)` so it follows macOS sidebar size (documented in `light/29-appearance.png`), and `.safeAreaPadding(.bottom, playbackInset)` keeps bottom items scrollable above the player bar (runtime macOS sidebar-size switch unobserved). |
| START-01 | pass | — | Launches directly into usable Subscriptions list with bottom player ready (`light/01-subscriptions.png`, `PodListUITour.swift:82-84`). |
| START-02 | N/O | — | `GettingStartedWindow` (`LibrarySettingsScreens.swift:517`) is optional, dismissible via `Hide Getting Started`/Esc, and re-openable from `Help` and `Settings › Help`, but first-launch skip persistence was not captured in round 29. |
| START-03 | pass | — | `PodListHelp` and `GettingStartedScreen` explain PodList’s actual concepts/tasks (`Views`, `Playlists`, `Entries`, shortcuts) and dismiss cleanly (`Esc` / `Hide Getting Started`). |
| START-04 | N/O | — | No permission prompts triggered at launch in the tour; runtime permission timing for system features unobserved. |
| START-05 | N/O | — | No macOS permission prompt or purpose string was exercised in the round 29 evidence. |
| START-06 | pass | — | Standalone local Library mode (`Start on This Mac`) works without an account (`ServerSettingsScreen`, `menus.txt`), and demo server needs no forced sign-in gate. |
| START-07 | N/A | — | App does not offer in-app account creation (connects to a self-hosted PodList server or runs standalone). |
| SYS-01 | N/O | — | `PodListMac/AppIntents.swift` implements full `AppIntent` / `AppEntity` actions (`PlayIntent`, `PlayEpisodeIntent`, etc.; release-only donation per owner decision), but runtime Shortcuts.app listing was not captured. |
| SYS-02 | N/O | — | `PodListMac.swift:175` vends `addToPodList` Service, but cross-app runtime invocation was not captured. |
| SYS-03 | N/O | — | `PodListMac.swift:114-127` handles `podlist://` links and `menus.txt` exposes `Copy PodList Link` across Podcast/Views/Episode/Playlist, but runtime URL open was not captured. |
| SYS-04 | N/O | — | `ShareLink` / `NSSharingServicePicker` implemented for Episodes and Podcasts (`menus.txt`, `light/03`, `23`), but system sharing UI was not opened in round 29. |
| SYS-05 | N/O | — | `SpotlightIndex.swift` indexes Episodes/Subscriptions/Playlists in release builds only (owner decision); runtime Spotlight search unobserved. |
| SYS-06 | N/O | — | No Mac Share/Safari extension capture in round 29 (`Apps/PhoneShare` is iOS-only). |
| SYS-07 | N/O | — | Dock icon/badge and minimized-window preview were not captured in round 29. |
| TEXT-01 | N/O | — | `PlaybackKeyboardGuard` passes `interpretKeyEvents` to native `NSTextView` field editors, but `⌃A`/`⌃E`/`⌃K`/`⌥`-arrow and `DefaultKeyBinding.dict` were not exercised at runtime in round 29. |
| TEXT-02 | N/O | — | `menus.txt` includes native Spelling/Substitutions/Transformations/Speech submenus, but live replacements/smart quotes/spelling underlines were not tested at runtime in round 29. |
| TOOL-01 | pass | — | `light/02`, `16`, `23`: leading sidebar toggle/Back + title/subtitle, center/grouped action cluster, trailing scoped search + Inspector toggle follow HIG toolbar zones. |
| TOOL-02 | pass | — | `light/m02-view.png`, `light/m11-playlist.png`, `light/t11-playlist.png`: at 760 and 960 pt, trailing search and Inspector toggle stay visible without default-width overflow (`LibraryToolbarLayout`). |
| TOOL-03 | pass | — | `light/02`, `16`: at most 3 functional toolbar groups; text segmented tabs (`Entries | History | Listening Timeline`) sit in a separate glass capsule from symbol actions (`Play`/`Add`/`More`/`Settings`). |
| TOOL-04 | pass | — | Borderless standard SF Symbols in toolbar capsules, symbolic `<` Back on Podcast page (`23`), and no competing tinted toolbar buttons (`02`, `16`, `23`). |
| TOOL-05 | pass | — | Toolbar uses standard toolbar items (`MacWindow.swift:415-460`); switches, pop-ups, and push buttons reside in the body (`23`, `27`–`32`). |
| TOOL-06 | pass | — | Toolbar is non-customizable by owner decision (cannot be hidden); hideable Sidebar and Inspector each have toolbar toggle, `View` menu command, and keyboard shortcut (`⌃⌘S`, `⌥⌘I`), and all toolbar actions have tooltips and menu equivalents. |
| TYPE-01 | pass | — | Native macOS text styles (13 pt Body, 11 pt captions, bold titles; no text below 10 pt) across all 64 inspected PNGs. |
| TYPE-02 | pass | — | Regular, Medium, Semibold, and Bold weights of SF Pro only; no thin/hairline weights or mixed ad-hoc fonts. |
| TYPE-03 | pass | — | System SF Pro used for all body and caption text; scales cleanly via `MacTextSizePreference`. |
| TYPE-04 | pass | — | `measurements.csv`: all custom interactive controls are ≥ 20×20 pt (`MacIconLabel` 28×28, `NativePodcastLinkButton` ≥20×22, `PodcastNameLinkButton` ≥20×20, row buttons 29.5×26 / 30×25, player controls 28×28–46×46, hover steppers 32×20, `library.clearSearch` 20×24); smaller AX frames belong only to native AppKit controls (`toolbar.more` bezel 23×17 inside 52 pt toolbar item, `NSSwitch` 38×18, `NSSlider` 12 pt, `NSSearchField` inner text 18 pt, traffic lights 16×16). |
| TYPE-05 | pass | — | Multiline prose (`light/24-description.png` Podcast description, Settings helper text `27`–`32`, `PodListHelp`) keeps comfortable leading; `MacTextSize` reflows via `StoredReadingList`. |
| TYPE-06 | pass | — | `light/24-description.png` (Podcast description ~75–85 chars/line, ≤521 pt width, >120% leading, paragraph spacing) and `PodListHelp` (600 pt window) keep comfortable reading measures. |
| TYPE-07 | pass | — | No long all-caps runs, no bold+italic combinations, and underline appears only on hovered links (`PodcastNameLinkButton`, `NativePodcastLinkButton`). |
| TYPE-08 | pass | — | Full scan of all 85 Light `.txt` snapshots found **0** ASCII `...` strings and **0** straight apostrophes; `…`, `’`, `–`, `—`, and `›` used consistently (`28`, `29`, `32`, `menus.txt`, `PodListHelp`). |
| VIEW-01 | pass | — | `menus.txt`: `View` exposes `Show Tab Bar`, `Show All Tabs`, `Hide Sidebar`, `Bigger`/`Smaller`/`Actual Size`, `Show Inspector`, `Show Description`, `Listening Stats › Show Daily Table`, and `Enter Full Screen`. |
| VIEW-02 | pass | — | `menus.txt` & source: stateful `Hide Sidebar`/`Show Sidebar`, `Show Inspector`/`Hide Inspector`, `Show Description`/`Hide Description`; appearance/view toggles live in `View`, window management in `Window`. |
| WIN-01 | pass | — | `light/01`, `dark/01`, `measurements.csv`: standard working Close, Minimize, and Full Screen/Zoom controls on primary Library window (`enabled=true`). |
| WIN-02 | N/O | — | No inactive-window screenshot pair was captured in round 29 (native `NSTableView`/`NSOutlineView` and `@Environment(\.appearsActive)` in code, but runtime inactive appearance unobserved). |
| WIN-03 | **fail** | **major** | `measurements.csv` (`25-player`, `t16-player`, `m16-player`), `PlayerViews.swift:100-127`: `Close Now Playing` (`nowPlaying.close`, `x=1502..1530, y=256..284` at 1180 pt; `x=712..740, y=96..124` at 760 pt) **overlaps `Up Next` (`2 next`) by 4.0 × 4.5 pt** at all three widths and both appearances. Additionally, `NowPlayingSurface` (`topMargin = 8`) slices the underlying sidebar `Views` heading in half below the toolbar (`light/25-player.png`, `dark/25-player.png`, `light/t16-player.png`, `light/m16-player.png`). |
| WIN-04 | pass | — | Visible toolbar window titles (`Subscriptions`, `New this week`, `Default`, `Commute`, `Market Hours`, `Views`, `Search`, `Starred`) identify the current view concisely (all ≤13 chars; never just `"PodList"`). |
| WIN-05 | pass | — | Satisfies all 4 clauses of the macOS 27 playback-bar rule: (1) bottom bar holds only playback controls/now-playing info (`01`–`46b`); (2) every action is in `Controls` menu (`menus.txt`); (3) playback errors/device statuses surface in `Controls` menu and window subtitle (`MacWindow.swift:1311`, `PlaybackCommands.swift:45`); (4) sidebar (`.safeAreaPadding(.bottom, playbackInset)`), table (`scroll.contentInsets.bottom`), Inspector (`.padding(.bottom, playerInset)`), and empty states all scroll clear of the bar. |
| WIN-06 | N/O | — | `Enter Full Screen` (`toggleFullScreen:`) is in `menus.txt` and traffic light is enabled, but entering/exiting full screen was not captured in round 29. |
| WIN-07 | N/O | — | `File › Open in New Window` exists in `menus.txt` (`LibraryCommands.swift:140`), but opening a second window was not exercised in round 29. |
| WIN-08 | N/O | — | `File › New Window` (`⌥⇧⌘N`) exists in `menus.txt` and `WindowGroup(id: "library")` supports multiple windows, but multi-window comparison was not exercised in round 29. |
| WIN-09 | N/O | — | Standard AppKit title bar/toolbar used, but empty title-bar drag and double-click action were not tested in round 29. |
| WIN-10 | N/O | — | Live resize frame rate and edge/corner grab hit testing were not captured in round 29 (`t*` and `m*` capture settled tiled/minimum states only). |
| WMENU-01 | pass | — | `menus.txt`: `Window` menu includes separate `Minimize`, `Zoom`, `Fill`, `Center`, `Move & Resize`, `Full Screen Tile`, and `Bring All to Front`. |
| WMENU-02 | N/O | — | `Zoom` (`performZoom:`) is separate from `Enter Full Screen` in `menus.txt`, but toggling Zoom was not exercised at runtime in round 29. |
| WMENU-03 | pass | — | `menus.txt`: open Library window (`Commute (3 Entries)`) is listed in `Window` while modal sheets and panels stay out of the open-window list. |

---

## 4. Scores (All 10 Categories)

### Rendered WCAG 2 Contrast Measurement Ledger (2× PNG Pixels)

| Element | Light (`fg` / `bg` → Ratio) | Dark (`fg` / `bg` → Ratio) | Status |
|---|---|---|---|
| **Settings selected tab label (`Playback`)** (`27`) | `#2146BF` / `#FDFDFD` → **7.67:1** | `#435FDE` / `#484747` → **1.73:1** | **Fail Dark** (< 2.5:1 floor; owner-retained) |
| Settings unselected tab label (`Appearance`) (`27`) | `#737373` / `#FFFFFF` → **4.74:1** | `#959695` / `#2B2A2A` → **4.82:1** | Pass |
| Settings helper caption (`27`) | `#606060` / `#F7F7F7` → **5.87:1** | `#A0A0A0` / `#2A2929` → **5.55:1** | Pass |
| **Toolbar subtitle (`6 Episodes · 1 selected`)** (`03`) | `#808080` / `#FFFFFF` → **3.95:1** | `#959494` / `#2B2A2A` → **4.73:1** | System `.navigationSubtitle` (< 4.5:1 Light) |
| Sidebar section header (`Views`) (`03`) | `#606060` / `#EEEDEC` → **5.38:1** | `#A0A0A0` / `#2B2626` → **5.70:1** | Pass |
| Status row (`Up to date`) (`03`) | `#606060` / `#FFFFFF` → **6.29:1** | `#A0A0A0` / `#242222` → **6.05:1** | Pass |
| View summary (`Published in the last 7 days…`) (`03`) | `#606060` / `#FFFFFF` → **6.29:1** | `#A0A0A0` / `#242222` → **6.05:1** | Pass |
| Row subtitle (`Slow Build`) (`03`) | `#606060` / `#FFFFFF` → **6.29:1** | `#A0A0A0` / `#242222` → **6.05:1** | Pass |
| Selected row title & subtitle (on brand blue) (`03`) | `#FFFFFF` / `#193CAD` → **9.17:1** | `#FFFFFF` / `#1C35A6` → **9.96:1** | Pass |
| Sidebar selected item (`Default` on brand blue) (`16`) | `#FFFFFF` / `#2B50C8` → **6.81:1** | `#FFFFFF` / `#3652D0` → **6.41:1** | Pass |
| Inspector podcast link & metadata labels (`03`) | `#606060` / `#EDEDED` → **5.37:1** | `#A0A0A0` / `#2B2626` → **5.70:1** | Pass |
| Player title (`The long life…`) (`03`) | `#262626` / `#F6F6F8` → **14.02:1** | `#DFDFDF` / `#2A2A2F` → **10.71:1** | Pass |
| Player subtitle & timestamps (`12:34`) (`03`) | `#5F5F5F`–`#606060` / `#F6F6F8` → **5.83–5.92:1** | `#A0A0A0` / `#2A2A2F` → **5.46:1** | Pass |
| Player Sleep `Off` pill (`03`) | `#606060` / `#E7E7E9` → **5.09:1** | `#A0A0A0` / `#37373B` → **4.53:1** | Pass |
| Playlist `Current Entry` accent label (`16`) | `#2B50C8` / `#FFFFFF` → **6.81:1** | `#9DB1FF` / `#242222` → **7.66:1** | Pass |
| Now Playing `Open Active Playlist` link (`25`) | `#2B50C8` / `#F6F6F8` → **6.31:1** | `#9DB1FF` / `#2A2A2F` → **6.91:1** | Pass |

### Platform Fit Signals (`platform-fit.md § Mac`)

- **Looks (8.1):** L1 Native (`01`), L2 Native (`02`, `03`), L3 Native (`27`–`32`; blemish: `Up Next`/`Close` overlap in `25`), L4 Native (`menus.txt`), L5 Native (`PodListHelp`), L6 Adapted (`01`–`16`), L7 Native (`03`, `27`), L8 Native (`27`–`32`), L9 Native (`02`, `03`), L10 Adapted (`02`, `25`, `borders-*`; blemish: 8 pt Now Playing top-gap sidebar slice + 2 custom `.plain` buttons missing Show Borders), L11 Native (`29`, `MacAppearanceController`).
- **Behaves (8.6):** B1 Native (`menus.txt`), B2 Native (`27`, `PodListUITour`), B3 Native (`KeyboardShortcuts.swift`, `PlaybackKeyboardGuard`), B4 Adapted (`menus.txt`, `MacTextUndo`; runtime `DefaultKeyBinding`/Services N/O), B5 Native (`09-arrow`, `10-filter`, `NativeEpisodeTable`), B6 Native (`EpisodeTableContextMenu`, `NativeEpisodeTable`; runtime right-click N/O), B7 Native (`menus.txt`, `WindowRestoration.swift`; relaunch N/O), B8 Native in code (`EpisodeTransfer.swift`; runtime N/O), B9 Native in code (`AppIntents`, `SpotlightIndex`, `podlist://`, vended Service; runtime N/O), B10 Native (`41`–`45b`, `menus.txt`, `PodListHelp`), B11 N/O.
- **Formula:** `(8.1 + 2 × 8.6) ÷ 3 = 8.43` → **8.4 uncapped**, capped to **6.9** by **`WIN-03` (major)**.

### Category Scores Table

| Category | Score | Anchor & Caps | Evidence | Principles |
|---|---:|---|---|---|
| 1. Typography | **7.9** | Strong (no cap) | Consistent SF Pro Mac scale (13 pt Body, 11 pt captions, tabular digits), 0 ASCII `...` or straight quotes (`TYPE-08`), comfortable prose measure (`light/24-description.png`), and 100–200% reading scaling. Held below 8.5 by mid-word middle-ellipsis truncation on Episode titles (`light/03-episode-inspector.png`: `Inflation, explai…ith sandwiches`; `light/m03-click.png`: `The lon…ontainer`). | `hierarchy`, `craft`, `accessibility` |
| 2. Hierarchy | **8.0** | Strong (no cap) | Clear squint-test dominance of content over neutral chrome across all views; logical sidebar → table → Inspector flow; compact 32 pt status strip and restrained Settings groups (`light/02`, `03`, `16`, `27`). Held below 8.5 by expanded Now Playing leaving the underlying browsing toolbar active-looking above an 8 pt sliced sidebar gap (`light/25-player.png`, `dark/25-player.png`). | `content-first`, `hierarchy`, `simplicity-not-minimalism` |
| 3. Spacing & density | **8.1** | Strong (no cap) | Well-tuned personal-library Mac density (32 pt sidebar pitch, ~44 pt episode rows, ≥20×20 pt custom hit regions, dynamic Settings heights 262–664 pt). Held below 8.5 by `Close Now Playing` overlapping `Up Next` by 4.0×4.5 pt (`25-player`, `t16-player`, `m16-player`) and narrow 760 pt filter-clear leaving a 260 pt empty Inspector open (`light/m09-filter.png`). | `hierarchy`, `craft`, `conventions` |
| 4. Color & contrast | **6.9** *(uncapped 8.2)* | Competent (**capped by `APPEAR-03` major & owner-retained `APPEAR-04` major**) | Exceptional secondary-text discipline (`MacSecondaryPalette` / `MacBrandPalette`: all app-styled text measures **4.53:1–15.83:1** in Light and Dark; opaque player surface prevents backdrop contrast loss). Capped at 6.9 by missing Show Borders edges on `PodcastNameLinkButton` and `player.title` (`borders-light/03`, `borders-dark/03`) and Dark Settings selected tab label at **1.73:1** (< 2.5:1 floor, owner-retained). | `color-restraint`, `accessibility`, `conventions` |
| 5. Iconography | **8.5** | Strong (no cap) | Cohesive SF Symbols family aligned with adjacent text, standard meanings preserved, accent-tinted sidebar icons, and 100% explicit action names/tooltips (`AX-01`). Minor nit: `slider.horizontal.3` serves both `Edit View…` and `Playlist Settings…` while Podcast Settings uses `gearshape` (`16` vs `23`). | `conventions`, `craft`, `plain-language` |
| 6. Consistency & polish | **7.9** *(stability **8.2**; Light 8.2 / Dark 8.2)* | Strong (no cap; stability in Strong band) | Polished Light/Dark parity, crisp 1 pt dividers, designed empty/validation/hover-stepper states, and `0.0 pt` core anchor stability through delayed-entry undo (`40`–`45b`). Held below 8.5 by Now Playing’s 8 pt sliced-sidebar gap and 4.0×4.5 pt control overlap, `+32.0 pt` status-row drop on narrow/tiled Playlists (`t11`/`m11`), `m09-filter` empty Inspector persistence, and unobserved inactive-window state. | `craft`, `conventions`, `stability` |
| 7. Clarity | **8.4** | Strong (no cap) | Self-evident listening vocabulary, explicit search scope chips (`This list`, `Library`, `Search Episodes`), concrete verb buttons, helpful empty states (`11`, `18`), clear sync-scope captions in Settings (`27`–`32`), and complete in-app `PodListHelp`. Minor nits: `Search This List` / `Search this list` / `This list` / `List` drift, and stale underlying Playlist toolbar visible above expanded Now Playing (`25`). | `plain-language`, `feedback`, `discoverable-commands` |
| 8. Platform fit | **6.9** *(uncapped **8.4**: Looks 8.1, Behaves 8.6)* | Competent (**capped by `WIN-03` major**) | Uncapped 8.4 rivals leading Mac apps: complete 11-menu bar with full command parity (`menus.txt`), native AppKit tables/outlines, 6-pane live Settings window, guarded keyboard routing, App Intents, URL scheme, and vended Service. Capped at 6.9 by `WIN-03` (`Close Now Playing` overlapping `Up Next` 4.0×4.5 pt at all widths + sliced sidebar peeking behind Now Playing). | `conventions`, `discoverable-commands`, `stability` |
| 9. Interaction & feedback | **6.9** *(uncapped **8.5**)* | Competent (**capped by `RESP-01` major**) | Uncapped 8.5 reflects fluent keyboard operation, 168/168 named AX controls, screen-scoped labeled Undo surviving delayed completion without touching typed search (`42`–`45b`), and safe destructive design. Capped at 6.9 by `RESP-01`: all 14 VM p75 timings (7 actions × Light/Dark) exceed 200 ms (`278.0–1344.8 ms`; `RESP-02`/`FOOT-02` N/O). | `keyboard-efficiency`, `forgiveness`, `feedback`, `user-control` |
| 10. Overall | **7.8** | Strong (within 2.0-pt cap above 6.9 lowest category) | Serves podcast browsing, Playlist curation, and playback calmly and forgivably, and feels genuinely at home on macOS 27 alongside Things and BBEdit. Held out of the mid-8s by three fixable non-owner-decided majors — VM-measured interaction latency (`RESP-01`), expanded Now Playing’s `Close`/`Up Next` overlap and top-edge slice (`WIN-03`), and two custom buttons missing Show Borders (`APPEAR-03`) — plus the owner-retained Dark Settings accent conflict (`APPEAR-04`). | All principles (`content-first`, `conventions`, `craft`, `forgiveness`) |

### Separation of Evidence Types

- **Observed behavior (directly verified in captures, AX trees, timings, and menus):**
  - 14/14 p75 action timings exceed 200 ms in the VM (`278.0–1344.8 ms`; `timings.csv`).
  - `Close Now Playing` overlaps `Up Next` by `4.0 × 4.5 pt` at 1180, 960, and 760 pt (`measurements.csv`), and expanded Now Playing slices `Views` across an 8 pt top gap (`light/25-player.png`, `dark/25-player.png`, `light/t16-player.png`).
  - `PodcastNameLinkButton` (`Market Hours` in Inspector) and `player.title` show no edge under Show Borders (`borders-light/03`, `borders-dark/03`).
  - Dark Settings selected tab label measures `1.73:1` (`dark/27-settings-playback.png`, owner-retained); Light `.navigationSubtitle` measures `3.95:1`; all app-styled secondary text passes `4.53:1–15.83:1`.
  - Delayed-entry undo holds `0.0 pt` delta on all core anchors and preserves `"Inflation"` and keyboard focus (`40`–`45b`).
  - Narrow 760 pt filter-clear leaves empty Inspector open (`light/m09-filter.png`); Playlists shift `library.status` `+32.0 pt` at 960/760 pt (`t11`, `m11`).
- **Implementation risks (observed in frozen source, not yet proven at runtime on physical hardware):**
  - `MacWindow.swift:380, 405` attaches `.id(window.destination).id(podcastFeed)` to both `LibraryFeedback` and the main content `GeometryReader`, tearing down and recreating the AppKit `NativeEpisodeTable` on every sidebar destination switch — a likely contributor to the `874–972 ms` sidebar p75.
  - `PodListWindow.connected(library)` recomputes `StoreEpisodeRequest`, `LibraryToolbarLayout`, `LibraryEpisodeSelection`, and `LibraryCommandFocus` on selection/pane state updates, likely contributing to `149–293 ms` selection-handling and `301–345 ms` Inspector layout-to-frame times.
  - `ContentSizedPanel` (`ContentSizedPanel.swift:17-37`) runs multi-pass `onGeometryChange` + `PanelHeightReader` sizing on sheet open (`Shift-Cmd-N` p75 `864–1345 ms`).
  - `MacReadableAccentButtonStyle` (`MacAppearance.swift:175`) omits `MacButtonShape`, so `Show Description` and `Open Active Playlist` will also lack edges under Show Borders (not captured in `borders-*`).
  - Unobserved runtime areas (`N/O`): physical Mac latency & scroll hitches (`RESP-02`, `FOOT-02`), Increase Contrast / Reduce Transparency / Reduce Motion runtime renders, inactive-window styling (`WIN-02`), drag-and-drop (`DRAG-01..07`), relaunch state restoration (`DATA-06`), and cross-app Services/Shortcuts/Spotlight/URL links (`APP-03`, `SYS-01..07`).
- **Preferences (taste / craft nuances, not checklist failures):**
  - Tail ellipsis rather than middle ellipsis on Episode titles (`NativeEpisodeCell.swift:529`) would avoid mid-word splits like `Inflation, explai…ith sandwiches`.
  - Unifying `Playlist Settings…` (`slider.horizontal.3`) vs `Subscription Settings…` (`gearshape`) iconography and normalizing `Search This List` / `Search this list` / `This list` / `List` capitalization/brevity.

---

## 5. Next Step (Single Priority in Guide Order)

- **Target:** **Interaction & feedback (`6.9`) — `RESP-01` (major)** — Input-to-first-presented-frame latency on core browsing, Inspector, filtering, and sheet actions (`p75 = 368.8–1344.8 ms` across Light and Dark vs. `≤ 200 ms` target).
  - *Selection rationale (`CRITIQUE.md § Step 4`):* Zero blockers exist. Among the three categories tied at the lowest score (`6.9`: Interaction & feedback, Platform fit, Color & contrast — skipping owner-retained `APPEAR-04`), **`RESP-01` is closest to the primary task**, affecting every repeated action listeners perform (switching Views, selecting Episodes, filtering lists, and creating Playlists). *(Secondary non-owner-decided majors `WIN-03` and `APPEAR-03` remain next in queue after `RESP-01` is resolved.)*
- **Anti-pattern:** Main-thread update/teardown stall during routine navigation and selection (`research/ui-implementation.md § 2`, `research/swiftui-construction.md § Construction and update patterns`).
- **Likely root cause:**
  1. **VM measurement inflation vs. real app cost:** Measurements ran on a 4-CPU `VirtualMac2,1` VM under varying host load, measuring final result-frame `targetTimestamp` rather than physical Mac hardware or early highlight feedback.
  2. **App-owned SwiftUI/AppKit invalidation & teardown cost:** Even inside the VM, phase timings in `light/timings.txt` and `dark/timings.txt` isolate large app/layout phases — `Input → selection handled` (`149.4–293.0 ms`), `Inspector shell body → first frame` (`300.7–344.7 ms` when opening the pane), `Sidebar → New this week` (`874.1–971.7 ms`, where `.id(window.destination)` in `MacWindow.swift:405` destroys and recreates `NativeEpisodeTable`), `Final e in rice` (`556.0–572.9 ms` waiting on an async store query for 6 rows), and `Shift-Cmd-N` (`863.5–1344.8 ms`, where `ContentSizedPanel` performs multi-pass `onGeometryChange` + `PanelHeightReader` sizing).
- **Principle served:** `feedback` and `direct-manipulation` (paired with `stability` and `craft`).

### Candidate Changes (Minimal, Measurable, Character-Preserving)

1. **Candidate 1 (Recommended first step): Capture a quiet physical-Mac baseline with Instruments SwiftUI/Time Profiler (`OSSignposter` intervals)**
   - **What changes:** Zero UI or visual changes; run the existing 5-sample `TourResponseTiming` pass (plus `RESP-02` keystroke/scroll hitch capture) on a quiet physical Mac matching the audience, profiling the existing `ResponseTiming` / `NativeEpisodeSelectionChange` signposts to separate VM virtualization overhead from app main-thread work.
   - **Measurable outcome:** Establishes true physical-Mac p75 for all 7 steps (`≤ 200 ms` target for `RESP-01`) and identifies the exact call stacks responsible for any step remaining `> 100 ms`.
   - **Tradeoffs:** Does not fix any app-side bottleneck by itself; requires one physical-Mac profiling pass before code changes.
   - **Affected categories:** Improves `Interaction & feedback` (potentially lifting the 6.9 cap immediately if physical-Mac p75 passes ≤ 200 ms, and resolving `RESP-02`/`FOOT-02` N/O); zero risk of visual regression.
   - **Character preserved:** 100% untouched (all five signature elements intact).

2. **Candidate 2: Preserve the mounted `NativeEpisodeTable` across View switches and narrow `PodListWindow` observation scope**
   - **What changes:** In `MacWindow.swift:405`, remove `.id(window.destination)` from the Episode-list container (so switching between Views/Playlists/Search reuses the already-mounted `NativeEpisodeScrollView`/`NSTableView` via `Coordinator.apply`’s `rows !== next.rows` path rather than dismantling and rebuilding the AppKit scroll/table hierarchy), and isolate Inspector/selection presentation state from `PodListWindow.connected(library)` so row clicks do not re-evaluate unrelated sidebar/toolbar subtrees.
   - **Measurable outcome:** Target `Sidebar → New this week` p75 reduction by ≥ 40–50% and `Select Episode → Inspector` (`Input → selection handled` + `body → first frame`) to `≤ 200 ms` p75 on physical hardware (and materially lower in VM runs), with zero `FLOW-01` anchor regressions (`dx=0.0, dy=0.0`).
   - **Tradeoffs:** Reusing `NSTableView` across destinations requires verifying column-configuration reset (`Playlist` vs `View` vs `Timeline`), scroll-anchor restoration (`06-return`), and selection cleanup do not leak stale state between destinations.
   - **Affected categories:** Improves `Interaction & feedback` (lifts `RESP-01` cap toward uncapped `8.5`) and `Overall`; slight regression risk to `Consistency & polish` (scroll/column state between views) mitigated by existing `02a`–`09` and `40`–`45b` assertions.
   - **Character preserved:** Keeps the exact three-pane layout, native `NSTableView`, deferred Inspector details, and pane-swapping behavior unchanged.

3. **Candidate 3: Immediate in-memory `This list` filtering and static initial sheet geometry for `NewPlaylistSheet`**
   - **What changes:** For in-list filtering on already-loaded small views (`This list`), filter the committed row snapshot synchronously on the main actor (reconciling asynchronously only if the store has unloaded pages) so the `Final e in rice` result paints on the next display frame; and give `NewPlaylistSheet` (`PlaylistSettingsViews.swift:15`) a fixed initial height matching its single-field form so `ContentSizedPanel` does not wait on multi-pass `onGeometryChange`/`PanelHeightReader` feedback before first paint.
   - **Measurable outcome:** `Final e in rice → filtered Episode list` p75 drops from `556–573 ms` to `≤ 50–100 ms`; `Shift-Cmd-N → New Playlist sheet` and `Name field owns keyboard focus` drop well below `200 ms` p75.
   - **Tradeoffs:** Requires careful fallback to the store query for large/partially loaded lists so filter results remain exact; fixed initial sheet height must still expand cleanly at 200% `Text Size` and when inline validation text appears.
   - **Affected categories:** Improves `Interaction & feedback` and `Overall`; watch `Spacing & density` / `Typography` at 200% Text Size (`TYPE-05`).
   - **Character preserved:** Preserves scoped toolbar search, inline validation, and content-sized sheet proportions.

### Reasons to Leave the Design as It Is
- **The visual design, information architecture, and owner decisions are already strong:** Uncapped scores sit in the **Strong** band across all nine categories (`7.9–8.6`), with zero blockers, 100% accessible naming (`AX-01`), rock-solid delayed-entry undo stability (`8.2`), and exemplary secondary-text contrast (`4.53:1–15.83:1`).
- **Do not alter the layout or chrome to chase `RESP-01`:** Removing the trailing Inspector, simplifying the native toolbar, or replacing `NSTableView` would harm `Clarity`, `Platform fit`, and the app’s character without addressing the underlying VM/SwiftUI invalidation latency. If Candidate 1’s physical-Mac pass proves that the 4-CPU VM host contention accounts for the bulk of the `369–1345 ms` delay and real Mac hardware already clears `≤ 200 ms`, no structural change is needed for `RESP-01` at all (leaving only two small, surgical polish fixes afterward: increasing `PlayerBar`’s trailing/top clearance for `WIN-03` and adding `MacButtonShape` to the three remaining `.plain` buttons for `APPEAR-03`).
