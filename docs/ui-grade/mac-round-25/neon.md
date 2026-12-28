# PodList for Mac · Round 25 Independent UI Grade

**Reviewer:** Gemini Neon (independent review)
**Date:** 27 December 2026
**Evidence:** Frozen snapshot at `podlist-grading/mac-round-25/evidence/` (candidate built on `2cb8fe03`), audited against `~/Documents/UI_Guidelines` (`0c0e8dd`).
**Advance exposure disclosure:** None. No other PodList grades, other reviewers' reports, issue records, git history, or live checkout app code were consulted. All observations come strictly from the frozen evidence set and the local UI Guidelines project.

---

## Calibration (Scored Independently Before Viewing PodList)

Scored blind from the two shared 2× reference captures before inspecting the guide's calibration averages or any PodList evidence:

| Visual Category | Things (`02-project-headings.png`) | BBEdit (`30-settings-menus-and-shortcuts.png`) |
|---|---:|---:|
| 1. Typography | 9.3 | 7.1 |
| 2. Hierarchy | 9.4 | 6.9 |
| 3. Spacing & density | 9.2 | 7.0 |
| 4. Color & contrast | 8.4 | 7.3 |
| 5. Iconography | 8.8 | 6.2 |
| 6. Consistency & polish | 8.9 | 7.2 |
| 7. Clarity | 9.0 | 7.9 |
| **Mean (7 visual categories)** | **9.00** | **7.09** |

**Comparison with the guide's calibration (`examples/grades/README.md`):**
- **Things (`02-project-headings.png`):** Blind mean **9.00** vs. guide model averages **8.64** (Sol range 8.40–8.90; Opus range 8.13–9.00). My blind scores match the upper end of the calibration band (~0.36 higher than average, mostly because under the clarified `APPEAR-04` rule the isolated "Buy now!" trial pill no longer caps Color at 6.9). To avoid upward drift on PodList, visual scores below are anchored conservatively against the guide's Strong (7.0–8.9) and Competent (5.0–6.9) ceilings.
- **BBEdit (`30-settings-menus-and-shortcuts.png`):** Blind mean **7.09** vs. guide averages **7.81** (Sol) and **6.73** (Opus), sitting right between the two models and catching the same primary defects documented in `examples/gallery/settings.md` (truncated category labels `"FTP/SFTP Bro..."` / `"Preview Wind..."`, low-contrast `"click to set"` hint, mixed legacy 32×32 icons, and stale `"Preferences..."` / `"Side Bar Items"` copy).

---

## 1. Frame

- **Primary task:** Listeners use Subscriptions, saved Views, and Search to find Episodes, manage Playlists, and control playback while browsing.
- **Target platform:** Mac app (native SwiftUI + AppKit `NSTableView`/`NSOutlineView`/`NSMenu` desktop application).
- **Era:**
  - **Running release:** macOS 27.2 (Build `26B123`) in a clean Tart VM (`VirtualMac2,1`, 4 CPUs, 8 GiB RAM).
  - **Build:** SwiftPM debug build with `PODLIST_UI_TOUR` enabled, built with Xcode 27.2 SDK (`27.2`).
  - **Build kind:** **Current build** (no compatibility opt-out; current macOS 27 edge-to-edge sidebar, capsule toolbar groups, regular Liquid Glass chrome).
  - **Appearance & settings in effect:** Light and Dark set via app Settings (`-PodList.appearance Light|Dark`), Multicolor system accent (`AccentColor.colorset` Light `#2B50C8` / Dark `#3652D0`), Full Keyboard Access (`-AppleKeyboardUIMode 3`), plus dedicated `borders-light` and `borders-dark` runs with macOS 27 **Show Borders** enabled (`accessibilityDisplayShouldShowBorders = true`). Increase Contrast, Reduce Transparency, Reduce Motion, and non-Multicolor system accents have no direct runtime captures here.
- **Posture:** Sovereign personal listening and library-management tool (sustained browsing + persistent background audio playback), with a compact transient/overlay Now Playing surface and modeless `Add Podcasts` utility panel.
- **Audience:** Perpetual intermediate Mac listener (casual discovery through keyboard-fluent queue curation and optional Shortcuts/MCP/CLI automation).
- **Nearest exemplar:** **Things 3** for calm personal library calm, restraint, and selection-driven shortcuts, paired with **BBEdit**'s menu-bar-as-command-index discipline (`PodList · File · Edit · View · Podcast · Saved Views · Episode · Playlist · Controls · Window · Help`), plus **Apple Podcasts (macOS 27 reference captures 21–23, 28–30, 34)** for the floating bottom glass playback capsule and macOS 27 Settings treatment.
- **Character (signature elements):**
  1. **Three-pane Mac library shell** (owner-fixed): edge-to-edge leading source-list sidebar (`Views`, `Playlists`, `Library`), dense multi-column native Episode/Entry table, and trailing Episode Inspector (swapping sidebar/inspector at narrow widths).
  2. **Floating full-width bottom Liquid Glass player bar** (owner-fixed) that expands smoothly into an in-window two-column Now Playing surface (`Chapters`/`Details` + `Up Next`).
  3. **Cobalt brand blue accent under Multicolor** (owner-fixed: Light `#2B50C8`, Dark `#3652D0` fill + `#9DB1FF` text accent) over an otherwise monochrome canvas where show artwork supplies visual warmth.
  4. **Screen-scoped reserved status row** (owner-fixed) sharing sync status (`Up to date`) and persistent reversible Undo/Redo/Show Restored Entries actions without shifting the table below.
  5. **Explicit, consistent domain vocabulary** (owner-fixed: `Subscriptions`, `Views`, `Episodes`, `Playlists`, `Entries`, `Active Playlist`, `Listening Timeline`, `Rewind to Here`).
- **Owner decisions recorded (scored normally with caps intact, never proposed to reverse):**
  - Native, non-customizable toolbar with grouped Playlist controls; leading sidebar; trailing Inspector; status row with screen-scoped Undo; bottom glass player; current terminology.
  - Narrow windows swap panes; explicit row clicks, reselection, and arrow-key selection open the Inspector; returning to a list respects an Inspector the listener hid; Undo preserves subsequent navigation and filter changes.
  - Keep brand accent under Multicolor including Dark Settings accent; System/Light/Dark choices and glass treatments; two-click armed Unsubscribe; in-place Playlist deletion with Restore and Close; selected-row Rewind to Here; no Mark All Played in Subscription Settings; release-only Spotlight and donations; MCP off by default.
- **Evidence inspected & measured window dimensions (in points, from 2× PNGs and XCUI trees):**
  - **68 original 2× PNGs visually examined** (`light/`: 31 main + 6 tiled + 7 minimum = 44; `dark/`: 13 main + 3 minimum = 16; `borders-light/`: 4; `borders-dark/`: 4), plus 2 calibration PNGs and 4 macOS 27 Apple reference PNGs (`apple-reference/12`, `23`, `30`, `34`).
  - **All 164 XCUI accessibility trees programmatically audited** (plus full manual line-by-line inspection of key trees: `light/31-server.txt`, `light/45-revealed.txt`, `dark/45-revealed.txt`, `light/m11-playlist.txt`, `light/m12-entry.txt`), plus `README.md`, `screens.csv`, `anchors.csv`, `menus.txt`, `timings.csv`, `light/timings.txt`, `dark/timings.txt`, `xcuitest-results.txt`, `checklist-ids.txt`, `drivers/PodListUITour.swift`, and frozen `apps/apple` Swift sources (`MacWindow.swift`, `LibraryCommands.swift`, `PlaybackCommands.swift`, `SelectionCommands.swift`, `ConnectionViews.swift`, `NowPlayingDetails.swift`, `NowPlayingSheet.swift`, `PlayerViews.swift`, `MacAppearance.swift`, `MacGlass.swift`, `MacTextSize.swift`, `MacTextUndo.swift`, `WindowRestoration.swift`, `EpisodeInspector.swift`, `EpisodeTableLayout.swift`, `NativeEpisodeTable.swift`, `NativeEpisodeCell.swift`, `EpisodeTableContextMenu.swift`, `EpisodeTransfer.swift`, `PlaylistContentView.swift`, `PlaylistSettingsViews.swift`, `LibrarySettingsScreens.swift`, `LibraryModel.swift`, `EditingNotice.swift`, `KeyboardShortcuts.swift`, `ActionDonations.swift`, `TourResponseTiming.swift`, `TourMainThreadWatchdog.swift`, `UnsubscribeInteractionGuard.swift`, `PodListMac.swift`, `AppIntents.swift`, `SpotlightIndex.swift`, `AccentColor.colorset`).
  - **Measured window sizes (points):** Opening/default Library `1180.0 × 760.0 pt` (`2360 × 1520 px`); Tiled Library `960.0 × 1080.0 pt` (`1920 × 2160 px`); Minimum Library `760.0 × 552.0 pt` (`1520 × 1104 px`); Settings `640.0 pt` wide × pane-specific height (`Playback` `664.0`, `Playlists and Podcasts` `480.0`, `Appearance` `379.0`, `Help` `262.0`, `Server` `341.0`, `Automation` `573.0 pt`).
  - **Omissions in the frozen capture set:** No direct runtime captures of macOS Increase Contrast, Reduce Transparency, Reduce Motion, 200% enlarged text, inactive-app main window, native full screen, live resize frames, drag-and-drop visual frames (`testDragsLight` not executed in `xcuitest-results.txt`), keystroke 120 fps recordings / Instruments scroll-hitch traces, open `Share` popover, OPML file dialogs, non-Multicolor system accent, or VoiceOver speech output.

---

## 2. Recorded Flows, Response Timings, Stability & Cross-Screen Inventory

### Flows Run
- **Script:** `podlist-grading/mac-round-25/evidence/drivers/PodListUITour.swift` (`testLight` 685.6 s, `testDark` 728.1 s, `testBordersLight` 55.1 s, `testBordersDark` 58.0 s — all 4 passed in `xcuitest-results.txt`).
- **Sequences:**
  - `01–09` (`1180 × 760`, Light & Dark): Subscriptions → New this week → click Episode (Inspector opens) → hide Inspector → navigate away & back (Inspector stays hidden, selection preserved) → reselect (Inspector opens) → `⌥⌘I` toggle → Down Arrow (Inspector opens on row 2).
  - `10–15`: In-list filter `"rice"` → empty `"ricezzz"` → `Esc` clear → `⌘F` Library Search `"rice"` → Starred → All Views.
  - `16–26`: Default Playlist (`Entries` → click row → `History` → `Listening Timeline`) → Commute → `⇧⌘N` New Playlist sheet (`"Weekend"` → Cancel) → Subscriptions → Market Hours podcast page → Show Description → Default → expanded Now Playing (`Chapters` → `Playlist › Switch Playlist…` chooser → `Details`).
  - `27–32`: All six Settings panes (`640 pt` width).
  - `40–45`: Delayed asynchronous Entry Undo probe — select Entry 3 (`When a currency disappears`) in Commute → `Delete` → select Entry 2 (`Inflation, explained with sandwiches`) → click `Undo Remove from Playlist` (held by `PODLIST_UI_DELAY_ENTRY_UNDO`) → type `"Inflation"` in Search while Undo is in flight (`42-pending-query`) → release Undo via distributed notification (`44-delayed-entry-undo`) → invoke `Edit › Show Restored Entries` (`45-revealed`).
  - `t01–t17` (`960 × 1080`) and `m01–m17` (`760 × 552`): Repeat navigation, Inspector hide/return/reselect/arrow, filter/clear, Playlist (`Default`), New Playlist sheet, and Now Playing at tiled and minimum widths.
  - `borders-light` & `borders-dark` (9 pairs each): `02-new-this-week`, `03-episode-inspector`, `13-new-playlist`, and all 6 Settings panes with macOS **Show Borders** enabled.

### Timed Response Measurements (`RESP-01`, target p75 ≤ 200 ms)
- **Hardware & environment:** Tart VM `VirtualMac2,1` (4 CPUs, 8 GiB RAM), macOS 27.2 (`26B123`), SwiftPM debug build with `PODLIST_UI_TOUR`, local demo Library, default `1180 × 760 pt` window.
- **Method:** In-app `TourResponseTiming` (`TourResponseTiming.swift`), measuring `NSEvent` input timestamp to `CADisplayLink.targetTimestamp` of the first presented frame after the result appears; nearest-rank p75 over 5/5 samples per step.
- **Limitations:** Debug build in a 4-CPU VM under variable concurrent host load (`README.md`); no controlled release-build or bare-metal baseline; `CADisplayLink.targetTimestamp` can err late by up to one frame; `RESP-02` (per-keystroke 2-frame latency & drag/resize hitches) and `FOOT-02` (scroll hitches & 250 ms hangs) were not measured.

| Timed Action | Samples | Light p75 (max) | Dark p75 (max) | Verdict vs. 200 ms |
|---|---:|---:|---:|---|
| Sidebar → New this week Episode list | 5/5 | **657.8 ms** (1380.2 ms) | **1517.6 ms** (2407.2 ms) | **fail** (Dark > 1 s) |
| Select Episode → Inspector (pane opens) | 5/5 | **445.6 ms** (515.1 ms) | **658.3 ms** (681.9 ms) | **fail** |
| ↳ *Input → selection handled* | 5/5 | *195.2 ms* (196.1 ms) | *162.7 ms* (223.4 ms) | — |
| ↳ *Selection → Inspector shell body* | 5/5 | *19.5 ms* (33.5 ms) | *23.3 ms* (65.8 ms) | — |
| ↳ *Shell body → first frame* | 5/5 | *230.1 ms* (295.7 ms) | *435.7 ms* (496.0 ms) | — |
| Select Episode → Inspector (pane stays open) | 5/5 | **236.0 ms** (1013.4 ms) | **699.3 ms** (856.5 ms) | **fail** |
| ↳ *Input → selection handled* | 5/5 | *125.5 ms* (134.8 ms) | *207.0 ms* (319.1 ms) | — |
| ↳ *Selection → Inspector shell body* | 5/5 | *39.8 ms* (353.9 ms) | *55.4 ms* (60.3 ms) | — |
| ↳ *Shell body → first frame* | 5/5 | *74.9 ms* (564.1 ms) | *479.4 ms* (482.1 ms) | — |
| ⇧⌘N → New Playlist sheet | 5/5 | **741.1 ms** (747.0 ms) | **1089.8 ms** (1384.1 ms) | **fail** (Dark > 1 s) |
| ⇧⌘N → Name field owns keyboard focus | 5/5 | **226.8 ms** (254.2 ms) | **344.2 ms** (357.8 ms) | **fail** |
| ⌘, → Settings window | 5/5 | **280.0 ms** (316.6 ms) | **614.7 ms** (695.3 ms) | **fail** |
| Final `e` in `rice` → filtered Episode list | 5/5 | **315.3 ms** (759.9 ms) | **574.4 ms** (1100.8 ms) | **fail** |

### Stability Findings (Citing `anchors.csv` & Paired Captures)
- **Delayed asynchronous Undo holds completely still (`FLOW-01`–`FLOW-04` pass):** Across `42-pending-query` → `44-delayed-entry-undo`, zero core elements moved by > 2 pt (`dx = 0.0, dy = 0.0` across toolbar, `library.search`, table, sidebar, `library.status`, and `library.player` in both Light and Dark in `anchors.csv`). The typed query `"Inflation"`, keyboard focus (`assertKeyboardFocus`), and selection on `Inflation, explained with sandwiches` survived intact while `Show Restored Entries` and `Redo Remove from Playlist` landed inside the reserved `library.status` row.
- **Playlist tab switching holds toolbar alignment (`17-entry` → `18-history` → `19-timeline`):** `playlist.section`, `toolbar.play`, `toolbar.add`, `toolbar.more`, and `playlist.settings` held at `dx = 0.0, dy = 0.0` across all three tabs because `LibraryToolbarSearch` reserves a matching clear spacer when Search is absent (`MacWindow.swift:447`).
- **Expected user-caused shifts in `anchors.csv`:** `library.search` shifts `dx = ±48.0 pt` when navigating between Inspectorless destinations (`01-subscriptions`, `15-views`) and Inspector-capable ones (`02-new-this-week`, `16-playlist`); inner `library.search` text field shifts `dx = ±15.0–16.0 pt` when typing reveals the inline scope caption and clear button (`10-filter`, `42-pending-query`); `library.status` shifts `dy = −4.5 pt` (`40-selected` → `41-removed`) as its text-only height (`15 pt`) expands to `24 pt` for the `Undo` button inside the fixed `32 pt` status row without moving the table (`dy = 0.0 pt`); narrow-width pane swaps (`m02` → `m03`, `m11` → `m12`) shift the table `dx = −225.0 pt` per the owner's narrow pane-swap rule.
- **Observed stability / state regressions:**
  1. **Light `45-revealed` Inspector collapse (`light/44-delayed-entry-undo.png` → `light/45-revealed.png` vs. `dark/45-revealed.png`; `light/45-revealed.txt` lines 89–90, 140):** Invoking `Edit › Show Restored Entries` in Light collapsed the Inspector split pane to `0` width (`splitter` value `1179.5`, `x = 1549.5`, no Inspector in tree) while leaving `library.inspector` labeled **`Hide Inspector`**. In Dark (`dark/45-revealed.txt` lines 113–115), the exact same step kept the Inspector open at `270 pt` showing `When a currency disappears`.
  2. **Minimum-width `Listening Timeline` empty-Inspector swap (`light/m11-playlist.png` → `light/m12-entry.png` and `dark/m12-entry.png` vs. `light/t11-playlist.png` → `light/t12-entry.png`):** Clicking row 1 of `Listening Timeline` at `760 × 552 pt` hides the Sidebar (`dx = −225.0 pt`) and opens an empty `"Select an Episode — Its details and Playlists appear here."` Inspector, whereas at `960 × 1080 pt` clicking the same row leaves the Inspector closed.
  3. **Show Borders assessment (`borders-light/*`, `borders-dark/*`):** Enabling macOS Show Borders cleanly adds crisp outlines to toolbar capsules, Search, sidebar `+ New View…`/`+ New Playlist…`/`+ Add Podcasts…` buttons, table row action icons, Inspector action buttons, bottom player bar/buttons (`15`, `30`, `Off`, `1×`, `2 next`, artwork), and Settings buttons/tabs — **except** `Server` Settings `Pairing code or link` (`borders-light/29-settings-server.png`, `borders-dark/29-settings-server.png`), which remains completely borderless and invisible (`APPEAR-03` fail).

### Cross-Screen Inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Subscriptions** (`01`) | `library.status` top-leading (`Up to date`, secondary gray) | Inline `FailureFeedback` in `library.status` (`podListError` red + Retry) | None | Screen-scoped in `library.status` trailing | `PodListEmptyState` (`No Subscriptions` + `Add Podcasts…`) | None | `Edit Download Rules…` top-trailing above list; row chevron opens Podcast | `Grouped by Download Rule` header; tooltips |
| **Saved View** (`02–12`, `14`) | `library.status` top-leading (`Up to date` / 5 s notice) | Inline `FailureFeedback` in `library.status` | None | Screen-scoped in `library.status` trailing | Centered icon + `No Matching Episodes` + `Edit View…`, `Clear Search` (`11-empty`) | None | Toolbar capsule (`Play`, `Add`, `More`, `Edit View…`); row hover/selected icons; Inspector `Play` | Filter summary line (`Published in the last 7 days · Unplayed · Newest Published first`) |
| **Library Search** (`13`) | `library.status` top-leading | Inline `FailureFeedback` in `library.status` | None | Screen-scoped in `library.status` trailing | Centered `PodListEmptyState` (`Clear Search`) | None | Toolbar capsule (`Play`, `Add`, `More`) + `Create View…` above list | `Library` scope inside search field (at `w ≥ 180`), `1 result` count |
| **All Views** (`15`) | `library.status` top-leading | Inline `FailureFeedback` in `library.status` | None | Screen-scoped in `library.status` trailing | `No Views` + `New View…` / `No Matching Views` + `Clear Search` | None | Double-click / context `Open`; sidebar `+ New View…` | Row episode counts |
| **Playlist — Entries** (`16–17`, `20`, `40–45`) | `library.status` top-leading (`Undone: Remove from Playlist`, 5 s fade → `Up to date`) | Inline `FailureFeedback` in `library.status`; failed drop placeholder row with `Retry`/`Remove` | `Show Restored Entries` in `library.status` trailing when filter hides restored row (`44`) | `Undo Remove from Playlist` / `Redo Remove from Playlist` in `library.status` trailing + `Edit` menu | `No Entries` + `Find Episodes` | Trashed playlist preview dims body | Toolbar segmented control + `[Play, Add, More, Settings]`; row `Play from Here` | `Current Entry` accent badge + `4 Entries · Active Playlist` subtitle |
| **Playlist — History** (`18`) | `library.status` top-leading | Inline `FailureFeedback` in `library.status` | None | Screen-scoped in `library.status` trailing | Centered clock + `No History` + explanation + `Play This Playlist` | None | Toolbar `[Play, Add, More, Settings]` (Search absent) | Subtitle explains manual Played marks do not create History |
| **Playlist — Timeline** (`19`, `t11`, `m11–m12`) | `library.status` top-leading | Inline `FailureFeedback` in `library.status` | None | Screen-scoped in `library.status` trailing | `No Listening Timeline` + 30-day retention note | None | Selected-row `Rewind to Here…` icon (`timeline.rewind`) + `Playlist › Rewind to Here…` | Event subtitle (`Added to Playlist`, `Listened at 12:34`) |
| **Podcast Page** (`23–24`) | `library.status` top-leading | Inline `FailureFeedback` in `library.status` | Two-click armed `Unsubscribe` button in header | Screen-scoped in `library.status` trailing | Episode table empty state | None | Header `[Subscribed, Share Podcast, Copy Feed Address, Settings, Refresh]` + `Downloads on This Mac` pop-up + toolbar | `Show/Hide Description` link; `6 Episodes` count |
| **Now Playing** (`25`, `25b`, `26`, `m16`) | Live transport / playback state in header | Inline `FailureFeedback` in player bar (`Retry Playback`) + window subtitle `"Playback stopped"` | Inline `Switch Playlist` chooser with `✓` and `Done` (`25b`) | `Edit` menu Undo (`Undo Play Last`) | `No Chapters` + `"Choose Details for show notes."` (`25`) | Covers browsing panes (`accessibilityHidden`) | Header transport + `Chapters`/`Details` segmented + `Switch Playlist` + `Open Active Playlist` | `2 after current` count; `Show Notes` heading |
| **Modal Sheets** (`21–22`, `m13–m14`) | Sheet dismisses; target updates | Inline `podListError` caption below field / `EditingFeedback` in status slot | Inline validation message after edit/submit | Text field `⌘Z` | None | Blocks parent window only | Trailing accent default button (`Create Playlist`, `Add`, `Rewind`) paired with `Cancel` | Placeholder (`Playlist Name`); helper text (`Add places the Episodes…`) |
| **Settings** (`27–32`) | Live apply (no Save button) | Inline `FailureFeedback` in pane | None | Text field `⌘Z` | `NoLibrarySettings` when Library closed | None | Live pop-ups, switches, text fields, action buttons | Concise captions below controls explaining sync/Mac-only scope |

**Cross-screen mismatches identified:**
1. **Search scope visibility (`02`, `10`, `13` vs. `m02`):** Wide and tiled screens always show Search scope (`"Search This List"` / `"This list"`, `"Search Library"` / `"Library"`, `"Search Episodes"`), whereas `760 pt` with Sidebar open (`m02-view`) drops the placeholder to generic `"Search"` and hides the inline scope caption when `available < 180` (`CTRL-07`).
2. **Inspector toolbar availability & state (`01`, `15` vs. `19`, `m11–m12` vs. `light/45-revealed`):** `Subscriptions` and `All Views` omit the Inspector button; `Listening Timeline` keeps `Show Inspector` enabled even though no Episode can be inspected (causing `m12-entry` to swap out the Sidebar for a blank `"Select an Episode"` pane); and `light/45-revealed` displays `Hide Inspector` while the pane is collapsed to `0 pt`.
3. **Ellipsis consistency on sheet/chooser triggers (`25-player`, `26-details` vs. `menus.txt`):** `Add to a Playlist` in toolbar/Inspector/Now Playing Details omits `…` while `Episode › Add to a Playlist…` includes it; `Switch Playlist` in Now Playing (`25-player`) omits `…` (appropriate since it opens inline in `25b`) while `Playlist › Switch Playlist…` includes `…`.
4. **Transient Undo confirmation timing (`light/44-delayed-entry-undo` vs. `dark/44-delayed-entry-undo`):** Light shows `"Undone: Remove from Playlist"` in `library.status`, whereas Dark already reverted the left label to `"Up to date"` after the 5 s `EditingNotice` timeout while keeping `Show Restored Entries` and `Redo Remove from Playlist` active.
5. **Text field visual affordance (`21-new-playlist`, `27-settings-playback` vs. `31-server`):** `Playlist Name` and `Skip intro`/`Skip outro` render clear rounded-border text fields, whereas `Server` Settings `Pairing code or link` renders completely invisible with no border, fill, or placeholder (`31-server`, `borders-light/29-settings-server`).

---

## 3. Checklist Audit (All 169 Core + Mac IDs)

- **Artifacts examined:** **68** original 2× PodList PNGs visually reviewed; **164/164** XCUI accessibility trees audited programmatically (plus 5 inspected line-by-line); `menus.txt`, `screens.csv`, `anchors.csv`, `timings.csv`, `light/timings.txt`, `dark/timings.txt`, `xcuitest-results.txt`, and frozen `apps/apple` sources.
- **Totals (169 IDs):** **127 pass · 9 fail · 18 N/O · 15 N/A**
- **Coverage:** **88.3%** (`136 / 154` applicable items verified; `pass + fail + N/O = 154`).
- **Failures by severity:**
  - **Blocker (0):** None.
  - **Major (6):**
    - `APPEAR-03` — `Server` Settings `Pairing code or link` `SecureField` has no visible border/edge even with macOS Show Borders enabled (`borders-light/29-settings-server.png`, `borders-dark/29-settings-server.png`, `ConnectionViews.swift:10`).
    - `APPEAR-04` — Dark toolbar search scope label (`"This list"` in `dark/10-filter.png`, `"Library"` in `dark/13-library-search.png`) measures `3.60:1` (`#A0A0A0` on `#474646`, fails 4.5:1); Dark Settings selected tab label (`dark/27`, `dark/29`, `dark/31`) measures `1.71–1.76:1` (`#435FDD–#435FDE` on `#474646–#494845`, below 2.5:1 Dark Settings floor; owner-decided brand accent).
    - `CTRL-07` — At `760 pt` with Sidebar open (`light/m02-view.png`, `dark/m02-view.png`), Search drops scope to bare `"Search"` (`MacWindow.swift:1397–1400`) and hides inline scope when `available < 180`.
    - `RESP-01` — All 7 timed actions (5/5 samples) exceed 200 ms p75 in Light (`226.8–741.1 ms`) and Dark (`344.2–1517.6 ms`), with two Dark flows > 1 s (`timings.csv`, `light/dark timings.txt`; debug build / 4-CPU VM / concurrent load).
    - `TYPE-04` — Custom plain/borderless buttons expose AX hit regions < 20 pt tall: `Add 5 minutes` (`32 × 17 pt`, `m01-start.txt`), sidebar `New View…`/`New Playlist…`/`Add Podcasts…` (`18.5 pt`), `Open Active Playlist` (`18.5 pt`), `Show/Hide Description` (`18.5 pt`), and `25b-playlist-chooser` row buttons (`18.5 pt`).
    - `WIN-03` — At `760 × 552 pt`, Now Playing Details clips/truncates Show Notes to 1 line with ~160 pt blank space below (`m16-player.png`, `NowPlayingDetails.swift:107, 180`); clicking a `Listening Timeline` row hides the Sidebar to open an empty `"Select an Episode"` Inspector (`m12-entry.png`, `NativeEpisodeTable.swift:632, 788`); Episode titles squeeze to `"Who…f rice?"`/`"The l…tainer"` (`m03-click.png`); and `"Views"` clips behind expanded Now Playing (`25-player.png`).
  - **Minor (3):**
    - `APPEAR-10` — `Server` Settings `Pairing code or link` `SecureField` is visually indistinguishable from background (`31-server.png`).
    - `APPEAR-11` — `light/45-revealed.png` / `light/45-revealed.txt` shows contradictory state (`Hide Inspector` active while Inspector is collapsed to `0 pt`, diverging from `dark/45-revealed.png`).
    - `VIEW-02` — Toolbar toggle reads `Hide Inspector` when Inspector is hidden (`light/45-revealed.txt:140`), and `Show Inspector` stays enabled on `Listening Timeline` where no Episode can be inspected (`19-timeline`, `m11-playlist`).
- **N/O (18):** `APP-03`, `APPEAR-05`, `CTRL-05`, `DATA-07`, `DLG-09`, `DRAG-05`, `DRAG-07`, `FOOT-01`, `FOOT-02`, `KEY-01`, `KEY-07`, `RESP-02`, `TEXT-01`, `TEXT-02`, `WIN-06`, `WIN-09`, `WIN-10`, `WMENU-02`.
- **N/A (15):** `COPY-05`, `CTRL-02`, `DATA-02`, `DATA-03`, `DATA-08`, `EXTRA-01`, `EXTRA-02` (→ `EXTRA-01`), `EXTRA-03` (→ `EXTRA-01`), `EXTRA-04` (→ `EXTRA-01`), `FILE-02`, `FILE-05`, `FMT-01`, `FMT-02` (→ `FMT-01`), `START-07`, `SYS-07`.

### Complete Verdict Table (169 IDs)

| ID | Verdict | Severity | Evidence / Dependency Reason |
|---|---|---|---|
| APP-01 | pass | — | `About PodList` (7 chars, no version) in its own top group (`menus.txt:7–8`). |
| APP-02 | pass | — | `Settings…` in `PodList` menu (`menus.txt:9`); `⌘,` opens movable 6-pane Settings window (`27–32`, `timings.csv`). |
| APP-03 | N/O | — | `Services` submenu absent from `menus.txt` snapshot (`y=154–178` gap); live Services consumption in text fields/context menus untested. |
| APP-04 | pass | — | `Hide PodList`, `Hide Others`, `Show All`, `Quit PodList` in standard order/selectors (`menus.txt:22–26`). |
| APPEAR-01 | pass | — | Light and Dark appearances coherent (`light/*`, `dark/*`); `Settings › Appearance` offers `System` (default), `Light`, `Dark` (`29-appearance.png`). |
| APPEAR-02 | pass | — | Selection, focus, buttons, and sidebar symbols follow accent (`AccentColor.colorset` under Multicolor, owner decision; `MacAppearance.swift:150`). |
| APPEAR-03 | fail | **major** | `Server` Settings `Pairing code or link` `SecureField` shows no visible edge even with macOS Show Borders on (`borders-light/29-settings-server.png`, `borders-dark/29-settings-server.png`, `ConnectionViews.swift:10`); Increase Contrast/Reduce Transparency uncaptured (code risk in `MacAppearance.swift:303–305`). |
| APPEAR-04 | fail | **major** | Dark search scope `"This list"`/`"Library"` measures `3.60:1` (`#A0A0A0` on `#474646`, `dark/10-filter.png`, `dark/13-library-search.png`, < 4.5:1); Dark Settings selected tab label measures `1.71–1.76:1` (`#435FDD–#435FDE` on `#474646–#494845`, `dark/27`, `dark/29`, `dark/31`, < 2.5:1 floor; owner-decided accent). Other app secondary text passes (`5.29–7.66:1`). |
| APPEAR-05 | N/O | — | Code checks `accessibilityReduceMotion` (`MacWindow.swift:1420`), but Reduce Motion was not captured at runtime. |
| APPEAR-06 | pass | — | Liquid Glass limited to functional chrome (toolbar capsules, search field, bottom player bar); tables/Inspector/Settings use standard surfaces (`02`, `03`, `27`, `MacGlass.swift`). |
| APPEAR-07 | pass | — | Regular glass (`.glassEffect(.regular, ...)`) used for text-bearing controls with no glass-on-glass stacking (`MacGlass.swift:35`, `MacWindow.swift:1417`). |
| APPEAR-08 | pass | — | Current Xcode 27.2 SDK build on macOS 27.2 retains native edge-to-edge sidebar, capsule toolbar groups, and legible scroll edges (`02`, `03`, `24-description`, `m11-playlist`). |
| APPEAR-09 | pass | — | Coherent SF Symbols matched to text weight with familiar meanings and clean optical alignment (`01–32`). |
| APPEAR-10 | fail | **minor** | `Server` Settings `Pairing code or link` `SecureField` has no border, fill, or placeholder, blending into the form background (`light/31-server.png`, `dark/31-server.png`). |
| APPEAR-11 | fail | **minor** | `light/45-revealed.png` / `light/45-revealed.txt` shows contradictory state: Inspector collapsed to `0 pt` while toolbar reads `Hide Inspector` (differs from `dark/45-revealed.png`). |
| AX-01 | pass | — | 0 enabled interactive controls with empty label/title across all 164 AX trees; icon-only controls and grouped-Form switches/SecureField have explicit action names (`nowPlaying.layout.*` probes are `#if PODLIST_UI_TOUR` only). |
| AX-02 | pass | — | Status, active playlist (`speaker.wave.2.fill`), playback state (text + half-circle glyph), and errors (`exclamationmark.circle` + text) never rely on color alone (`02`, `03`, `17`, `t02`). |
| AX-03 | pass | — | `MacTextSizePreference` scales content text `100–200%` in `10%` steps (`Settings › Appearance`, `View › Bigger/Smaller/Actual Size`), switching tables to `StoredReadingList` (`MacTextSize.swift`). |
| AX-04 | pass | — | All core actions (including swipes, drag reorder, seek, speed, sleep) have click, menu, and keyboard equivalents (`PlaybackCommands.swift`, `PlaylistContentView.swift`). |
| AX-05 | pass | — | Playback starts paused on launch (`01-subscriptions.png`); playback state, timecodes, and errors have visual/textual equivalents (`PlayerViews.swift`). |
| COPY-01 | pass | — | Specific verb labels (`Create Playlist`, `Play This Playlist`, `Clear Search`, `Disconnect`, `Rewind`), consistent domain vocabulary, Mac input verbs (`Click`, `window` in `PodListHelp`). |
| COPY-02 | pass | — | Errors appear inline near cause (`FailureFeedback`), state recovery steps, and offer direct retry without blame (`ConnectionViews.swift:41`, `PlayerViews.swift:84`). |
| COPY-03 | pass | — | Empty states (`11-empty`, `18-history`, `25-player`) explain absence and offer next steps (`Edit View…`, `Clear Search`, `Play This Playlist`, `"Choose Details for show notes."`). |
| COPY-04 | pass | — | Consistent capitalization per element type; concise sentence-case tooltips within 60–75 chars (`MacWindow.swift`, `EpisodeInspector.swift`). |
| COPY-05 | N/A | — | App generates no AI/model content (MCP is an external automation bridge, off by default). |
| CTRL-01 | pass | — | Native macOS pop-up buttons, grouped small switches, `NSSegmentedControl`, and push buttons match choice thresholds (`17`, `27–32`). |
| CTRL-02 | N/A | — | No hierarchical checkbox trees exist in the app. |
| CTRL-03 | pass | — | Every text field keeps a persistent visible label (`Name`, `Skip intro`/`Skip outro`, `Pairing code or link`), and pairing input uses `SecureField` (`21`, `27`, `31`). |
| CTRL-04 | pass | — | Field widths suit inputs (compact seconds fields in `27-settings-playback`), locale-aware dates/numbers, timely inline validation (`PlaylistSettingsViews.swift:21`). |
| CTRL-05 | N/O | — | Prominence comes from button style rather than oversized dimensions, but pressed-state frames of custom controls were not captured. |
| CTRL-06 | pass | — | `More` (`toolbar.more`) groups secondary episode commands while `Play` and `Add to a Playlist` stay directly visible outside (`03-episode-inspector.png`). |
| CTRL-07 | fail | **major** | At `760 pt` with Sidebar open (`light/m02-view.png`, `dark/m02-view.png`), Search placeholder drops scope to generic `"Search"` (`available < 140`) and hides inline scope caption when `available < 180` (`MacWindow.swift:1397–1400`). |
| CTRL-08 | pass | — | Long operations (feed refresh, OPML import, episode drops, rewind) expose progress (`OPMLImportProgress`, `EpisodeDropProgress`) and explicit cancellation (`Cancel Feed Refresh`, `Cancel Import`, `Cancel Download`). |
| DATA-01 | pass | — | Continuous SQLite persistence, playback `flush()` on resign/quit (`PodListMac.swift:190, 204`), and draft persistence in `editing.drafts` / `AppStorage`. |
| DATA-02 | N/A | — | Continuously persisted library app, not an explicit-save document app. |
| DATA-03 | N/A | — | Not a macOS document-versions app (Playlists provide domain-specific `Listening Timeline` / `Rewind to Here…`). |
| DATA-04 | pass | — | Multi-step Undo/Redo via `⌘Z`/`⇧⌘Z` reverses and reapplies edits (`MacTextUndo.swift`, verified in `41-removed` → `44-delayed-entry-undo`). |
| DATA-05 | pass | — | `Show Restored Entries` brings restored off-filter entries into view and selects them (`44-delayed-entry-undo` → `45-revealed`, `LibraryModel.swift:1635–1670`). |
| DATA-06 | pass | — | `WindowContext` + `PaneWidths` persist destination, search, selection, playlist tab, pane visibility/widths, collapsed sections, and scroll anchor (`WindowRestoration.swift:17–150`). |
| DATA-07 | N/O | — | OPML Import/Export file panels exist (`LibraryFileActions`), but file dialogs were not captured in Round 25. |
| DATA-08 | N/A | — | Library app, not a multi-document file editor (`PodListMac.swift:131` handles `.opml` import handoff). |
| DLG-01 | pass | — | Routine undoable actions use in-context feedback/Undo or two-click armed `Unsubscribe`; alerts reserved for link errors and shared-library recovery (`MacWindow.swift:70`). |
| DLG-02 | pass | — | Brief specific alert titles (`"Cannot Open PodList Link"`, `"Open this Library without its latest changes?"`) with informative recovery text. |
| DLG-03 | pass | — | Alerts use 1–2 concise verb buttons (`OK` only on informational link error, `Cancel` for cancellation). |
| DLG-04 | pass | — | `Cancel` exits safely, trailing default action on sheets (`21-new-playlist.png`), `Esc` and `⌘.` cancel (`PlaybackCommands.swift:127`, `PodListSheet.swift:214`). |
| DLG-05 | pass | — | Destructive choices use `.destructive` role and are never default; Playlist deletion uses reversible Trash + `Restore`/`Close` (owner decision). |
| DLG-06 | pass | — | Sheets open one at a time at usable widths (`420–600 pt`), blocking only parent window (`21-new-playlist.png`, `PodListSheet.swift`). |
| DLG-07 | pass | — | Sheets pair action (`Create Playlist`, `Add`, `Rewind`) with `Cancel` or `Close`, never `Cancel + Done + Back` (`PodListSheet.swift:210–230`). |
| DLG-08 | pass | — | Repeated discovery uses modeless `UtilityWindow("Add Podcasts")` (`PodListMac.swift:160`), noun title, disabled minimize/zoom, hides on app deactivation (`PodListUITour.swift:815–829`). |
| DLG-09 | N/O | — | Native `NSSharingServicePicker` popover exists (`EpisodeTableContextMenu.swift:32`), but no popover capture was included in Round 25. |
| DRAG-01 | pass | — | Episodes/Entries drag within/between Playlists and out as `.podListEpisode`/URL/text, with `Episode` menu equivalents (`EpisodeTransfer.swift`, `menus.txt`). |
| DRAG-02 | pass | — | Same-playlist reorder moves, cross-playlist copies, and Option forces copy (`PlaylistDragSession.operation`, `EpisodeTransfer.swift:81–84`, `NativeEpisodeTable.swift:762`). |
| DRAG-03 | pass | — | Committed drops form one undoable edit (`addDropped`, `EpisodeTransfer.swift:145`). |
| DRAG-04 | pass | — | Multi-item transfers supported with representations in fidelity order: `.podListEpisode`, `.URL`, plain text (`EpisodeTransfer.swift:56–63`). |
| DRAG-05 | N/O | — | Drag image onset (~3 pt), active-drag source highlight, and insertion cue were not captured (`testDragsLight` not run in Round 25). |
| DRAG-06 | pass | — | Slow drops reserve inline placeholder rows with progress/failure/Retry/Remove and select dropped entries (`EpisodeTransfer.swift:107–220`, `296`); native `NSTableView` autoscrolls. |
| DRAG-07 | N/O | — | One-motion select-and-drag and dragging from an inactive window were not exercised in Round 25. |
| EDIT-01 | pass | — | `Undo`/`Redo` head `Edit` (`menus.txt:49–50`) and name operations (`Undo Remove from Playlist`, `Undo Play Last`, `MacTextUndo.swift`). |
| EDIT-02 | pass | — | `Cut`, `Copy`, `Paste`, `Delete`, `Select All` present in `Edit` (`menus.txt:54–58`); `⌘A` selects all rows and `Delete` leaves clipboard intact (`NativeEpisodeTable.swift:753`). |
| EDIT-03 | pass | — | `Edit › Find ▸` retains all 6 standard Find commands (`menus.txt:61–67`); `Search Library` (`⌘F`) sits in `Edit` where document text Find is disabled/inapplicable (`LibraryCommands.swift:191`). |
| EDIT-04 | pass | — | `Edit` exposes Spelling & Grammar, Substitutions, Transformations, Speech, AutoFill, Start Dictation…, and Emoji & Symbols (`menus.txt:68–103`). |
| EDIT-05 | pass | — | `SelectionCopyContent` (`SelectionCommands.swift:190–217`) writes plain text + URL representations; displayed links are copyable via `Copy PodList Link`/`Copy Feed Address`/`Copy Link`. |
| EXTRA-01 | N/A | — | App has no menu bar extra by design. |
| EXTRA-02 | N/A | — | N/A → EXTRA-01 (no menu bar extra). |
| EXTRA-03 | N/A | — | N/A → EXTRA-01 (no menu bar extra). |
| EXTRA-04 | N/A | — | N/A → EXTRA-01 (no menu bar extra). |
| FILE-01 | pass | — | `File` exposes `New Window`, `New View…` (`⌘N`), `New Playlist…` (`⇧⌘N`), `Open in New Window`, `Add Podcasts…` (`⇧⌘A`), `Import OPML…` (`⌘O`), `Export OPML…`, `Close` (`⌘W`), `Close All` (`menus.txt:30–45`). |
| FILE-02 | N/A | — | Library app, not a file-based document app with recent documents. |
| FILE-03 | pass | — | `Close` (`performClose:`) and `Close All` (`closeAll:`) in `File` (`menus.txt:44–45`); `⌘W` closes Settings/panels (`PodListUITour.swift:244`). |
| FILE-04 | pass | — | `Export OPML…` exports without closing Library (`LibraryCommands.swift:146`); Duplicate inapplicable. |
| FILE-05 | N/A | — | Podcast player/library with no printable document surface. |
| FLOW-01 | pass | — | Unprompted delayed-undo completion (`42-pending-query` → `44-delayed-entry-undo`) held all core elements to `0.0 pt` (≤ 2 pt) in Light and Dark (`anchors.csv`). |
| FLOW-02 | pass | — | Focus stayed in `library.search` (`focus_search = true`, `assertKeyboardFocus`) and scroll held across delayed undo completion (`42` → `44`). |
| FLOW-03 | pass | — | Typed `"Inflation"` and selected matching row survived delayed undo untouched in Light and Dark (`42-pending-query` → `44-delayed-entry-undo`). |
| FLOW-04 | pass | — | `Show Restored Entries` and `Redo Remove from Playlist` appeared in full view in `library.status` (`y=246`, clear of `library.player` at `y=852`). |
| FLOW-05 | pass | — | Split panes and Now Playing side-by-side columns (`25-player`, `26-details`) share aligned top edges and heights within 2 pt. |
| FLOW-06 | pass | — | No empty section headings or vanishing help blocks; empty views show designed empty states (`11-empty`, `18-history`). |
| FLOW-07 | pass | — | Primary toolbar cluster and trailing sheet primary buttons stay in consistent regions across screens at each width (`02`, `13`, `17`, `21`, `m13`). |
| FMT-01 | N/A | — | No formatted-text editing; omitting `Format` menu is permitted. |
| FMT-02 | N/A | — | N/A → FMT-01 (no formatted-text editing). |
| FOOT-01 | N/O | — | Bundle size, launch time, and idle CPU/memory against a baseline were not recorded in Round 25. |
| FOOT-02 | N/O | — | Scroll hitch time (< 5 ms/s) and 250 ms main-thread hang measurements were not recorded (`TourMainThreadWatchdog` only samples stalls ≥ 5 s). |
| HELP-01 | pass | — | `Help` is trailing menu (`menus.txt:314`); `PodList Help` opens useful task documentation and shortcut reference (`ConnectionViews.swift:107–160`). |
| HELP-02 | pass | — | System Help search field (`_SC_SEARCH_FIELD`, `menus.txt:317`) preserved; supplementary `Getting Started` separated below `PodList Help`. |
| KEY-01 | N/O | — | Runs with `-AppleKeyboardUIMode 3` and tests key flows, but full keyboard-only operation of every view, bottom player control, and Settings tab was not exhaustively exercised. |
| KEY-02 | pass | — | Standard shortcuts keep their meanings; `PlaybackKeyboardGuard` preserves text-field `Space`/`Return`/`⌘←`/`⌘→` and sheet `⌘.` (`PlaybackCommands.swift:124–171`). |
| KEY-03 | pass | — | Frequent commands use `⌘`/`⇧⌘`/`⌥⌘` (`KeyboardShortcuts.swift`), zero custom Control bindings (`⌃⌘S` is system sidebar binding). |
| KEY-04 | pass | — | Visible focus indicators (`21-new-playlist`, `25b-playlist-chooser`, `27-settings-playback`, `m01-start`); `New Playlist` focuses `Name` field (`timings.csv`). |
| KEY-05 | pass | — | Standard modifier order (`⌥⇧⌘`) and upper-character glyphs (`⌘+`, `⌘−`) in `KeyboardShortcuts.swift:66` and `PodListHelp`. |
| KEY-06 | pass | — | Shortcuts use letters, arrows, comma, Return, and Space rather than layout-fragile punctuation combinations (`KeyboardShortcuts.swift`). |
| KEY-07 | N/O | — | Page Up/Down and Home/End scrolling were not tested (`Space` is a documented task-specific Play/Pause key in `PodListHelp`). |
| KEY-08 | pass | — | In-app shortcut reference in `PodList Help` (`ConnectionViews.swift:120–155`) documents bare-key `Space`/`Return` and guards text entry. |
| LIST-01 | pass | — | Sidebar uses `NSOutlineView` (`role=outline`); multi-column lists use `NSTableView` (`role=table`). |
| LIST-02 | pass | — | Title-case noun column headings without punctuation (`Episode`, `Published`, `Length`, `State`; `Entry`, `Position`, `Length`, `State`; `Episode`, `Date`); single-column views have headings. |
| LIST-03 | pass | — | Multi-column tables support resizable columns (`NativeEpisodeTable.swift:175`); column-click sorting is intentionally not offered (Views define sort; Playlists use manual order). |
| LIST-04 | pass | — | Two-line rows with artwork badges and tabular `Length` digits stay trackable; narrow names use middle ellipses (`NativeEpisodeCell.swift:512`). |
| LIST-05 | pass | — | Sidebar section disclosures expand/collapse individually and persist in `WindowContext.collapsedSidebarSections` (`MacWindow.swift:865`). |
| LIST-06 | pass | — | Navigation lists persistently highlight selection (`02`, `03`, `06`); `25b-playlist-chooser.png` marks active `Default` with `✓`. |
| LIST-07 | pass | — | Click focuses list, arrows move (`08`→`09`), `typeSelectingRows` provides type-to-select, single-click selects, Return/double-click plays (`NativeEpisodeTable.swift:198, 655`). |
| MENU-01 | pass | — | Standard menu bar order (`PodList · File · Edit · View · Podcast · Saved Views · Episode · Playlist · Controls · Window · Help`, `menus.txt`). |
| MENU-02 | pass | — | Toolbar, context-menu, and playback commands are discoverable in the menu bar (`menus.txt`, `LibraryCommands.swift`, `PlaybackCommands.swift`). |
| MENU-03 | pass | — | Unavailable items remain visible and dimmed (`menus.txt`); toggles update state (`Play`/`Pause`, `Hide Sidebar`, `Show/Hide Description`, `Clear on Played`). |
| MENU-04 | pass | — | Concise title-style verb phrases with trailing `…` where further input is required (`menus.txt`). |
| MENU-05 | pass | — | At most one level of submenus across all menus (`menus.txt`). |
| MENU-06 | pass | — | Option alternates (`Close All`, `Minimize All`, `Zoom All`, `Arrange in Front`) use one modifier and standard AppKit routes (`menus.txt`). |
| PTR-01 | pass | — | Secondary click exposes relevant native context menus on rows and sidebar items (`EpisodeTableContextMenu.swift`, `MacWindow.swift:678–750`). |
| PTR-02 | pass | — | Context menus omit shortcut displays (`keyEquivalent: ""`) and use concise separator groups (`EpisodeTableContextMenu.swift:84`). |
| PTR-03 | pass | — | Podcast links show `.pointingHand` cursor on hover (`NativeEpisodeCell.swift:271`, `EpisodeInspector.swift:104`); standard system gestures preserved. |
| PTR-04 | pass | — | Icon-only toolbar, sidebar, and row controls carry concise action-specific tooltips under 60–75 chars (`.help(...)`). |
| PTR-05 | pass | — | `NativeEpisodeTable.swift:679–684` targets clicked unselected row without replacing existing selection (`clickedRow` resolution). |
| RESP-01 | fail | **major** | All 7 timed main-task steps (5/5 samples) exceed 200 ms p75 in Light (`226.8–741.1 ms`) and Dark (`344.2–1517.6 ms`), with two Dark flows > 1 s (`timings.csv`, `light/dark timings.txt`; debug build / 4-CPU VM / variable host load). |
| RESP-02 | N/O | — | Per-keystroke 2-frame latency (120 fps capture) and drag/resize hitch time (< 5 ms/s) were not measured in Round 25. |
| SET-01 | pass | — | App-wide infrequent options live in the 6-pane Settings window (`27–32`); podcast/playlist/task options live with their objects. |
| SET-02 | pass | — | `Appearance` offers `System` (default), `Light`, and `Dark` without duplicating system accessibility/scrolling settings (`29-appearance.png`, `LibrarySettingsScreens.swift:175`). |
| SET-03 | pass | — | 6-pane Settings toolbar stays visible and selected, sizes window per pane (`640 × 262–664 pt`), and dims minimize/zoom (`31-server.txt:21–24`). |
| SET-04 | pass | — | Settings title matches active pane (`27–32`) and `@AppStorage("PodList.settingsPane")` restores last pane (`ConnectionViews.swift:71`). |
| SET-05 | pass | — | Settings changes apply live with no Save/Apply/OK commit step (`LibrarySettingsScreens.swift`). |
| SET-06 | pass | — | Settings stays closed on launch (`01-subscriptions.png`) and dims zoom (`enabled=false` in `31-server.txt:22`). |
| SIDE-01 | pass | — | Leading source-list sidebar visible by default (`01-subscriptions.png`, `t01-start.png`). |
| SIDE-02 | pass | — | Flat 2-level sidebar (`Views`, `Playlists`, `Library` sections + items; `01-subscriptions.png`). |
| SIDE-03 | pass | — | Hidden Sidebar and Inspector each have a toolbar toggle, `View` menu item, and `⌃⌘S`/`⌥⌘I` shortcut (`LibraryCommands.swift:120`, `MacWindow.swift:1525`). |
| SIDE-04 | pass | — | Sidebar and list persistently highlight active selection across focused and unfocused states (`02`, `03`, `06`, `10`). |
| SIDE-05 | pass | — | Thin `0.5 pt` native split dividers remain visible between panes (`03-episode-inspector.txt`, `m12-entry.txt`). |
| SIDE-06 | pass | — | Native `.listStyle(.sidebar)` with `.macTextScale = 1` follows macOS sidebar icon size (`MacWindow.swift:324`); actions sit in sections above bottom edge. |
| START-01 | pass | — | Launch presents usable `Subscriptions` list and paused player promptly (`01-subscriptions.png`); async loads don't block unrelated UI. |
| START-02 | pass | — | Optional `Getting Started` window dismisses cleanly and remains reachable from `Help` and `Settings › Help` (`menus.txt:322`, `30-help.png`). |
| START-03 | pass | — | `PodList Help` and `Getting Started` teach PodList's actual workflow and dismiss cleanly (`ConnectionViews.swift:107`). |
| START-04 | pass | — | No launch-time permission prompts; MCP and CLI are off by default (`32-automation.png`, owner decision). |
| START-05 | pass | — | `Automation` Settings explains exact access scope in plain sentences (`32-automation.png`). |
| START-06 | pass | — | No mandatory account (`WelcomeView` offers `"Start on This Mac"` standalone mode, `ConnectionViews.swift:52`). |
| START-07 | N/A | — | App does not offer in-app account creation. |
| SYS-01 | pass | — | Full `AppIntents` + Shortcuts suite (`AppIntents.swift`, 10 intents including undoable edits; donations release-only per owner decision). |
| SYS-02 | pass | — | Vends `Add to PodList` Service (`PodListMac.swift:193–203`) staging selected feed URLs in `Add Podcasts`. |
| SYS-03 | pass | — | Stable `podlist://` deep links for Episodes, Playlists, Views, Subscriptions, and `add-podcast` (`PodListMac.swift:124–130`). |
| SYS-04 | pass | — | Native `ShareLink` / `NSSharingServicePicker` from `Share Podcast…` and `Share Episode…` (`LibraryCommands.swift:165`, `EpisodeTableContextMenu.swift:32`). |
| SYS-05 | pass | — | Core Spotlight indexing (`SpotlightIndex.swift`) indexes Episodes, Subscriptions, and Playlists in release/UI-tour builds (owner decision). |
| SYS-06 | pass | — | `podlist://add-podcast` share handoff, OPML file opening (`PodListMac.swift:131`), `PodListShare`, and `Add to PodList` Service. |
| SYS-07 | N/A | — | No Dock badge or custom tile state needed for a podcast library/player. |
| TEXT-01 | N/O | — | Native AppKit field editors + `interpretKeyEvents` used in code (`PlaybackCommands.swift:145`), but `⌃A/E/K/Y/T`, `⌥`-arrow, and `DefaultKeyBinding.dict` untested live. |
| TEXT-02 | N/O | — | Text-editing submenus present (`menus.txt:68–95`), but live text replacements, smart quotes/dashes, and spelling underlines were not exercised. |
| TOOL-01 | pass | — | Leading sidebar toggle/Back/title, central Playlist tabs & Episode actions, trailing Search and Inspector toggle follow HIG zones (`02`, `17`, `23`). |
| TOOL-02 | pass | — | Zero overflow at `1180 pt`; `LibraryToolbarLayout` moves Playlist tabs below toolbar at `≤ 1100 pt` while keeping trailing essentials (`t11`, `m11`). |
| TOOL-03 | pass | — | At most 3 functional groups; segmented text tabs cleanly separated from symbol action capsule (`17-entry.png`). |
| TOOL-04 | pass | — | Borderless SF Symbols in toolbar groups, symbolic `<` Back (`23-podcast.png`), no competing tinted toolbar controls. |
| TOOL-05 | pass | — | Window-frame controls use `ToolbarItem`; switches, pop-ups, and forms stay in body/Settings. |
| TOOL-06 | pass | — | Non-customizable toolbar by owner decision; hideable Sidebar and Inspector each have toolbar toggle, `View` menu command, and shortcut. |
| TYPE-01 | pass | — | SF Pro at macOS sizes (13 pt body, 11 pt captions, tabular digits; nothing < 10 pt; `01–32`). |
| TYPE-02 | pass | — | Regular–Bold weights only, one proportional system font (+ monospaced for shortcuts/CLI config). |
| TYPE-03 | pass | — | System font for all body/caption text with `100–200%` text enlargement (`MacTextSize.swift`). |
| TYPE-04 | fail | **major** | Custom plain/borderless buttons expose AX hit regions < 20 pt tall: `Add 5 minutes` (`32 × 17 pt`, `m01-start.txt`), sidebar `New View…`/`New Playlist…`/`Add Podcasts…` (`18.5 pt`), `Open Active Playlist` (`18.5 pt`, `25-player.txt`), `Show/Hide Description` (`18.5 pt`), and `25b-playlist-chooser` rows (`18.5 pt`). |
| TYPE-05 | pass | — | Multiline passages keep legible leading (`24-description.png`, `lineSpacing(3)`) and `110–200%` text size reflows to `StoredReadingList` (`MacTextSize.swift:145`). *(760 pt Show Notes clipping recorded once under `WIN-03`.)* |
| TYPE-06 | pass | — | Reading prose (`24-description.png`) averages ~78 chars/line (45–90), ≥120% line spacing, clear paragraph spacing. |
| TYPE-07 | pass | — | No long all-caps, no bold+italic together, underline reserved for hovered links (`NativeEpisodeCell.swift:250`, `EpisodeInspector.swift:96`). |
| TYPE-08 | pass | — | All 164 AX trees use real `…` (`U+2026`, 0 ASCII `...`), curly apostrophes (`Playlist’s`, `There’s`), en-dashes (`–`), real minus (`−16:34`), and `×` (`1×`). |
| VIEW-01 | pass | — | `View` exposes Tab Bar, Sidebar, Text Size, Inspector, Description, Listening Stats, and `Enter Full Screen` (`menus.txt:105–121`). |
| VIEW-02 | fail | **minor** | `light/45-revealed.txt:140` shows `Hide Inspector` while Inspector is collapsed to `0 pt`; `Show Inspector` stays enabled on `Listening Timeline` where no Episode can be inspected (`19-timeline`, `m11-playlist`). |
| WIN-01 | pass | — | Working standard Close, Minimize, and Full Screen traffic lights on primary window (`01–46`). |
| WIN-02 | pass | — | Modal sheet dims parent window chrome (`21-new-playlist.png`, `borders-dark/13-new-playlist.png`); unfocused panes use unemphasized gray selection (`01`, `03`, `06`, `10`). |
| WIN-03 | fail | **major** | At `760 × 552 pt`, Now Playing Details truncates Show Notes to 1 line with ~160 pt empty space below (`m16-player.png`, `NowPlayingDetails.swift:107, 180`); clicking `Listening Timeline` hides Sidebar for an empty `"Select an Episode"` Inspector (`m12-entry.png`); Episode titles squeeze to `"Who…f rice?"`/`"The l…tainer"` (`m03-click.png`); `"Views"` clips behind expanded Now Playing (`25-player.png`). |
| WIN-04 | pass | — | Concise view/collection titles (`Subscriptions`, `New this week`, `Default`, `Commute`, `Market Hours`, `Search`), never simply `"PodList"`. |
| WIN-05 | pass | — | Bottom playback bar meets all four WIN-05 playback-bar clauses: playback-only controls, every command in `Controls` (`menus.txt:203–251`), errors surfaced in window subtitle (`MacWindow.swift:845`), and scroll clearance via `playbackBarScrollClearance()` / `.safeAreaPadding(.bottom, playbackInset)` (`light/m11-playlist.txt` `scrollBar=0.7757`). |
| WIN-06 | N/O | — | `Enter Full Screen` (`menus.txt:121`) and green traffic light present, but full-screen entry/exit was not captured. |
| WIN-07 | pass | — | `Open in New Window` discoverable in `File` (`menus.txt:33`) and sidebar context menus (`MacWindow.swift:684, 709`). |
| WIN-08 | pass | — | Multiple Library windows via `File › New Window` (`⌥⇧⌘N`); `Add Podcasts` opens as a modeless `UtilityWindow`; `Listening Stats`/`Help` open independent windows (`PodListMac.swift:160–167`). |
| WIN-09 | N/O | — | Standard title bar/toolbar frame (`WIN-01`), but empty-bar drag, system double-click action, and full-screen traffic-light clicks were not tested. |
| WIN-10 | N/O | — | Programmatic resize to tiled/minimum widths succeeded, but live-resize intermediate frames and resize-edge hit regions were not recorded. |
| WMENU-01 | pass | — | `Window` menu includes separate `Minimize`, `Zoom`, `Fill`, `Center`, `Move & Resize`, and `Bring All to Front` (`menus.txt:253–312`). |
| WMENU-02 | N/O | — | `Zoom` (`performZoom:`) present in `Window` (`menus.txt:257`), but toggling Zoom vs. full screen was not exercised. |
| WMENU-03 | pass | — | Open Library window (`Commute (3 Entries)`) listed in `Window` (`menus.txt:312`); sheets and Settings stay out. |

---

## 4. Category Scores

| Category | Score | Uncapped / Sub-detail | Cap(s) | Anchor Matched | Principle(s) |
|---|---:|---|---|---|---|
| 1. Typography | **8.0** | — | None | Strong | `hierarchy`, `craft`, `accessibility` |
| 2. Hierarchy | **7.9** | — | None | Strong | `content-first`, `hierarchy`, `simplicity-not-minimalism` |
| 3. Spacing & density | **6.9** | ~7.6 uncapped | `TYPE-04` (major) | Competent (capped) | `hierarchy`, `craft`, `accessibility` |
| 4. Color & contrast | **6.9** | Light ~8.2 / Dark ~6.5 | `APPEAR-03`, `APPEAR-04` (major) | Competent (capped) | `color-restraint`, `accessibility`, `conventions` |
| 5. Iconography | **8.3** | — | None | Strong | `conventions`, `craft`, `plain-language` |
| 6. Consistency & polish | **6.9** | **Stability: Light 6.6, Dark 7.3** | `CTRL-07` (major) & Light stability band (6.9) | Competent (capped) | `craft`, `conventions`, `stability` |
| 7. Clarity | **7.4** | — | None | Strong | `plain-language`, `feedback`, `discoverable-commands` |
| 8. Platform fit | **6.9** | **8.5 uncapped** (Looks 8.4, Behaves 8.6) | `WIN-03` (major) | Competent (capped) | `conventions`, `discoverable-commands`, `stability` |
| 9. Interaction & feedback | **6.9** | ~8.3 uncapped | `RESP-01` (major) | Competent (capped) | `keyboard-efficiency`, `forgiveness`, `feedback` |
| 10. **Overall** | **7.4** | Cap ceiling ≤ 8.9 (`6.9 + 2.0`) | 5 categories at 6.9 | **Strong** | Holistic craft & platform fit |

### Category Evidence & Rationale
1. **Typography (8.0 · Strong):** Crisp SF Pro Mac scale (`13 pt` body, `11 pt` secondary, tabular numerals in `Length` and sidebar counts), real typographic punctuation (`…`, curly apostrophes, `–`, `−`, `×`) across all 164 AX trees, comfortable reading measure (~78 chars/line in `24-description.png`), and 100–200% `MacTextSizePreference` scaling. Held out of Exemplary by middle-ellipsis truncation on prose episode titles (`Who sets…e of rice?` in `03-episode-inspector.png`, `The l…tainer` in `m03-click.png`; `NativeEpisodeCell.swift:512`) rather than tail truncation, and by 1-line Show Notes truncation at `760 pt` (`m16-player.png`).
2. **Hierarchy (7.9 · Strong):** Content leads immediately on the squint test; leading sidebar, grouped toolbar capsule (`[Play, Add, More, Settings]`), monochrome rows, and structured Inspector read cleanly from left to right. Held back by the wide empty trailing space in the `State` column squeezing `Episode` titles when the Inspector opens (`03-episode-inspector.png`), narrow-width crowding (`m03-click.png`, `m12-entry.png`), and the invisible `Pairing code or link` field in `Server` Settings (`31-server.png`).
3. **Spacing & density (6.9 · Competent, capped from ~7.6 by `TYPE-04`):** Deliberate Mac posture: `43 pt` two-line episode rows, `32 pt` sidebar rows, `28 × 28 pt` Inspector action buttons, aligned grouped Settings forms (`640 pt` width). Capped at **6.9** by `TYPE-04` (major): `Add 5 minutes` (`32 × 17 pt`, `m01-start.txt`), sidebar action buttons (`New View…`, `New Playlist…`, `Add Podcasts…`, `18.5 pt` tall), `Open Active Playlist` (`18.5 pt`), `Show/Hide Description` (`18.5 pt`), and `25b-playlist-chooser` row buttons (`18.5 pt`) fall below macOS's `20 × 20 pt` minimum hit region, contrasting with `PodcastNameLinkButton` (`EpisodeInspector.swift:99`), which explicitly enforces `minHeight: 20`.
4. **Color & contrast (6.9 · Competent, capped by `APPEAR-03` & `APPEAR-04`):** Restrained monochrome palette with role-separated brand accent (`#2B50C8` Light, `#9DB1FF` Dark links at `6.81–7.66:1`; selected rows `9.17–9.96:1`; secondary metadata `#606060`/`#A0A0A0` at `5.29–6.29:1` on content surfaces). Capped at **6.9** by: (a) **`APPEAR-04` (major, actionable):** Dark toolbar search scope `"This list"` / `"Library"` (`#A0A0A0` on `#474646`) measures **`3.60:1`** (`dark/10-filter.png`, `dark/13-library-search.png`); (b) **`APPEAR-04` (major, owner-decided):** Dark Settings selected tab label (`#435FDD–#435FDE` on `#474646–#494845`) measures **`1.71–1.76:1`** (`dark/27`, `dark/29`, `dark/31`), below APPEAR-04's `2.5:1` Dark Settings floor; (c) **`APPEAR-03` (major):** `Server` Settings `Pairing code or link` `SecureField` has no visible border even under Show Borders (`borders-light/29-settings-server.png`, `borders-dark/29-settings-server.png`).
5. **Iconography (8.3 · Strong):** Coherent SF Symbols matched to text weight, accent-colored sidebar glyphs, standard metaphors (`trash`, `magnifyingglass`, `square.and.arrow.up`, `sidebar.left`/`right`), tooltips and AX names on every icon button. Minor polish nits: decorative `play.circle.fill` beside `Current Entry` exposes bare `image(43) label="play"` in 16 AX trees (`light/45-revealed.txt:55`), and `…` (`More`) vs. `sliders` (`Edit View…`/`Playlist Settings…`) relies on tooltips at first visit.
6. **Consistency & polish (6.9 · Competent; stability: Light 6.6, Dark 7.3):** Polished native states, concentric rounded artwork/player geometry, crisp `0.5 pt` splitters, exemplary delayed-undo flow stability (`0.0 pt` core shift in `42` → `44` in both Light and Dark), and strong Show Borders support across almost every control. Capped at **6.9** by `CTRL-07` (major: Search drops scope to `"Search"` at `760 pt` with Sidebar open in `m02-view`) and by Light's Competent stability sub-score (**Light 6.6** due to `light/45-revealed` collapsing the Inspector to `0 pt` while displaying `Hide Inspector`, plus `m12-entry` opening a blank Inspector on `Listening Timeline` and cross-screen inventory mismatches; **Dark 7.3** kept the Inspector intact in `dark/45-revealed`).
7. **Clarity (7.4 · Strong):** Clear object model (`Views`, `Playlists`, `Entries`, `Active Playlist`), specific verb buttons, strong empty states (`11-empty`, `18-history`, `25-player`), and plain security/consequence copy (`32-automation`, `RewindSheet`). Pulled to lower Strong by the completely invisible `Pairing code or link` input (`31-server.png`), `m12-entry`'s `"Select an Episode"` Inspector while a Timeline row is selected, `light/45-revealed`'s `"Hide Inspector"` label on a collapsed pane, and `m02-view`'s scope-less `"Search"`.
8. **Platform fit (6.9 · Competent, capped from 8.5 uncapped by `WIN-03`):**
   - **Looks (8.4):** Native macOS 27 window frame (L1), SF Pro type (L2), native `NSMenu`s (L4), standard shortcut notation (L5), edge-to-edge sidebar & active/unfocused selection (L6), SF Symbols (L7), 6-pane live Settings window (L8), current macOS 27 Liquid Glass materials (L10), and System/Light/Dark appearance (L11); Adapted controls (L3) and density (L9) held back by invisible `SecureField`, sub-20 pt plain buttons, and `760 pt` crowding.
   - **Behaves (8.6):** Native menu bar (B1), Settings (`⌘,`, B2), keyboard/list navigation (B5), clicked-row context menus (B6), multi-window & state restoration (B7), rich undoable drag-and-drop (B8), App Intents/Spotlight/URL scheme/Share/Service integration (B9), and labeled Undo + real `PodList Help` (B10); Adapted shortcuts (B3) and text system (B4, partial); Footprint N/O (B11).
   - **Formula:** `(8.4 + 2 × 8.6) / 3 = 8.53 → 8.5` uncapped; **capped at 6.9** by `WIN-03` (major).
9. **Interaction & feedback (6.9 · Competent, capped from ~8.3 by `RESP-01`):** Strong keyboard efficiency, persistent selection, labeled multi-step screen-scoped Undo that preserves filters, two-click armed Unsubscribe, modeless `Add Podcasts` panel, complete AX names across all 164 trees, and inline drop progress/retry. Capped at **6.9** by `RESP-01` (major: all 7 timed flows > 200 ms p75 in both Light and Dark in the debug VM run).
10. **Overall (7.4 · Strong):** PodList for Mac looks and acts like a genuine, well-crafted native macOS 27 application right beside Apple Podcasts, Things, and BBEdit in menu architecture, keyboard fluency, data safety, and visual restraint. The weaknesses holding Overall back from upper Strong/Exemplary are the five major caps at `6.9` — led by main-task response latency (`RESP-01`, needing release-build profiling) and four concrete, deterministic UI defects (`WIN-03` narrow Show Notes clipping & Timeline empty Inspector, `APPEAR-04` Dark search-scope `3.60:1`, `APPEAR-03` invisible Server `SecureField`, and `TYPE-04` sub-20 pt plain buttons).

### Separation of Observed Behavior, Implementation Risks & Preferences
- **Observed behavior (directly evidenced in PNGs, AX trees, `anchors.csv`, `timings.csv`):**
  - All 7 timed main-task flows exceeded 200 ms p75 (`226.8–741.1 ms` Light, `344.2–1517.6 ms` Dark).
  - Dark search scope `"This list"` / `"Library"` measured `3.60:1` (`dark/10-filter.png`, `dark/13-library-search.png`); Dark Settings selected tab label measured `1.71–1.76:1` (owner-decided).
  - `Server` Settings `Pairing code or link` `SecureField` is visually invisible in Light, Dark, and Show Borders (`31-server.png`, `borders-*/29-settings-server.png`).
  - At `760 × 552 pt`: Show Notes truncates to 1 line (`m16-player.png`), clicking `Listening Timeline` hides Sidebar for an empty Inspector (`m12-entry.png`), Search drops scope to `"Search"` (`m02-view.png`), and Episode titles squeeze to `"The l…tainer"` (`m03-click.png`).
  - `light/45-revealed.png` / `light/45-revealed.txt` collapsed the Inspector to `0 pt` while showing `Hide Inspector`.
  - Custom plain buttons (`Add 5 minutes`, sidebar `+ New…` buttons, `Open Active Playlist`, `Show/Hide Description`, `25b-playlist-chooser` rows) expose `17–18.5 pt` tall AX frames.
- **Implementation risks (from frozen code & uncaptured settings, not directly failed in a capture):**
  - `MacAppearanceController` (`MacAppearance.swift:303–305`) pins `NSApplication.shared.appearance` to `.aqua` / `.darkAqua` when a user picks explicit `Light` or `Dark`, which can suppress macOS `.accessibilityHighContrastAqua` / `.accessibilityHighContrastDarkAqua` under Increase Contrast.
  - `.id(window.destination).id(podcastFeed)` (`MacWindow.swift:380`) tears down and recreates `NativeEpisodeTable` on every sidebar destination switch, amplifying navigation latency.
  - `Show Restored Entries` clearing `window.search` restarts `StoreEpisodeRows.run` asynchronously while selecting the restored row, creating the timing window that likely caused `light/45-revealed`'s `.inspector(isPresented:)` 0-width collapse.
  - Untested runtime paths: Increase Contrast, Reduce Transparency, Reduce Motion, 200% enlarged text rendering, live resize hitches, drag visuals, Services menu consumption, and release-build bare-metal latency.
- **Preferences / non-blocking craft notes (not checklist failures):**
  - Using middle ellipsis (`Who sets…e of rice?`) on prose episode titles (`NativeEpisodeCell.swift:512`) reads less naturally than tail ellipsis; reallocating some of `State`'s `150 pt` ideal width to `Episode` when the Inspector is open would keep titles much more legible at `1180 pt`.
  - `Help` tab inside Settings (`30-help.png`) duplicates `Help`/`Window` menu commands (convenient, slightly atypical under `SET-01` spirit).
  - `Search Library` (`⌘F`) shadows disabled `Edit › Find › Find…`, and `⌥⌘F` is not bound to focus the current list's filter field.
  - Decorative `play.circle.fill` beside `Current Entry` exposes `image(43) label="play"` to AX (`light/45-revealed.txt:55`) and could be hidden from accessibility.

---

## 5. Single Priority & Minimal Candidate Recommendations

### Target (Chosen in Strict Guide Order)
- **Order check:** 0 blockers → 5 categories tied at lowest score (**6.9**) with major failures (`Spacing & density` `TYPE-04`, `Color & contrast` `APPEAR-03`/`APPEAR-04`, `Consistency & polish` `CTRL-07`, `Platform fit` `WIN-03`, `Interaction & feedback` `RESP-01`) → skipping owner-decided Dark Settings accent → tie-break by **closest to the primary task**.
- **Chosen Priority:** **`RESP-01` — Main-task response latency (`Interaction & feedback`, capped at 6.9)**, because it affects every single primary-task interaction at the default `1180 pt` window in both Light and Dark (Sidebar navigation, Episode selection → Inspector, filtering by typing, and creating a Playlist).
- **Anti-pattern:** None of the cataloged visual anti-patterns; this is an implementation responsiveness bottleneck (see `research/ui-implementation.md § 1–2` and `research/swiftui-construction.md`).

### Likely Root Cause
From `light/timings.txt`, `dark/timings.txt`, and the frozen source:
1. **View-switch teardown (`MacWindow.swift:380`):** Attaching `.id(window.destination).id(podcastFeed)` to the content container forces SwiftUI to destroy and rebuild the entire `NativeEpisodeTable` (`NSViewRepresentable`) + `StoreEpisodeRows` subscription on every sidebar click (`Sidebar → New this week`: `657.8 ms` Light / `1517.6 ms` Dark).
2. **Inspector presentation & main-actor selection commit (`MacWindow.swift:1218–1242`, `StoreEpisodeRows.swift`, `EpisodeInspector.swift:312`):** `Input → selection handled` already spends `125.5–207.0 ms`, and `Inspector shell body → first frame` spends `230.1–435.7 ms` when opening the split pane (`479.4 ms` Dark even when staying open) as `.inspector(isPresented:)` triggers a full split-view relayout, `NativeEpisodeTable` column recalculation, and `EpisodeInspector` shell mount.
3. **Environment multiplier:** The SwiftPM debug build running in a 4-CPU Tart VM under variable concurrent host load magnifies SwiftUI/AppKit layout and observation overhead (`Dark` ran ~1.5–2.9× slower than `Light`).

### Minimal Candidate Changes (1–3 Options; No Implementation)

1. **Candidate A (Smallest & highest leverage): Reuse `NativeEpisodeTable` across compatible Episode destinations instead of `.id(window.destination)` teardown.**
   - **Element & value changed:** In `MacWindow.swift:380`, remove `.id(window.destination)` from around `content(...)` when transitioning between Episode-table destinations (`.view`, `.search`, `.playlist`), letting `NativeEpisodeTable.Coordinator.apply(...)` swap rows in place (`NativeEpisodeTable.swift:208` already detects row-identity changes).
   - **Principle served:** `feedback`, `stability`.
   - **Measurable outcome:** Drop `Sidebar → New this week Episode list` p75 below `200 ms` on release hardware (and substantially below the current `657.8 ms` / `1517.6 ms` debug VM figures), and eliminate the transient tear-down window behind `light/45-revealed`'s collapsed Inspector.
   - **Tradeoffs:** Must ensure per-destination scroll position and selection state are cleanly reset/restored by `Coordinator.apply` without leaking stale rows from the prior list.
   - **Affected categories:** Improves **Interaction & feedback** (lifts `RESP-01` cap toward ~8.3) and **Consistency & polish** (stability); no expected regressions.
   - **Character preserved:** Touches zero signature visual elements — exact same three-pane shell, native table, toolbar, and vocabulary.

2. **Candidate B: Keep the Inspector column hosted cheaply and defer non-essential Inspector work past the first frame.**
   - **Element & value changed:** Profile `Input → selection handled` (`125–207 ms`) and `Inspector shell body → first frame` (`230–479 ms`) with Instruments SwiftUI/Time Profiler on a release build; decouple `NativeEpisodeTable` selection notification from async `StoreEpisodeRows` work so the pinned Inspector title/metadata commits on the immediate click transaction without triggering full `PodListWindow` / toolbar re-evaluation.
   - **Principle served:** `feedback`, `direct-manipulation`.
   - **Measurable outcome:** Both `Select Episode → Episode Inspector (pane opens)` and `(pane stays open)` reach p75 `≤ 200 ms` over ≥ 5 timed runs on representative Mac hardware.
   - **Tradeoffs:** Narrowing SwiftUI observation boundaries adds minor code complexity; must verify `LibraryCommandFocus` toolbar buttons stay accurately synchronized with selection.
   - **Affected categories:** Improves **Interaction & feedback** (`RESP-01`); neutral elsewhere.
   - **Character preserved:** Preserves the trailing native Inspector, explicit-click/arrow-key opening, and hidden-Inspector memory untouched.

3. **Candidate C (Measurement-first gate): Add a controlled release-build bare-metal timing pass (plus `RESP-02` keystroke/hitch metrics) before any structural refactor.**
   - **Element & value changed:** Run `testTimingsLight` / Dark on a release build (`swift build -c release`) on idle audience-representative Mac hardware with no concurrent VM contention, recording `RESP-01` p75s alongside `RESP-02` / `FOOT-02` Instruments hitch ratios.
   - **Principle served:** `feedback`, `craft`.
   - **Measurable outcome:** Separates true app-owned main-thread latency from debug-build/VM noise, giving an exact millisecond budget for each of the 7 steps.
   - **Tradeoffs:** Adds one profiling pass before code changes; does not itself fix any app-owned latency.
   - **Affected categories:** Establishes reliable `RESP-01`, `RESP-02`, and `FOOT-02` verdicts without risking premature churn.
   - **Character preserved:** Zero visual or behavioral change.

### Reasons to Leave the Design as It Is
- **No visual redesign is warranted for `RESP-01`:** The three-pane architecture, native `NSTableView`, trailing Inspector, and floating glass player bar are visually sound and honor every owner decision; changing the UI design to chase debug-VM numbers would introduce unnecessary churn (`stability`, `character`).
- **Measurement confounders are large:** `README.md` explicitly notes a SwiftPM debug build on a 4-CPU Tart VM under heavy, variable concurrent host load — evidenced by Dark running up to 2.9× slower than Light on identical Swift code (`236.0 ms` vs. `699.3 ms` when the Inspector pane stays open!). On a release build on bare-metal Apple Silicon, several of these steps may already pass 200 ms without touching the UI at all.

*(Secondary deterministic fixes queued after profiling `RESP-01` — each small and character-preserving: (1) raise Dark search-scope caption contrast on `#474646` from `3.60:1` to ≥ `4.5:1` for `APPEAR-04`; (2) add `.textFieldStyle(.roundedBorder)` + prompt to `PairingCodeField` in `ConnectionViews.swift:10` for `APPEAR-03`/`APPEAR-10`; (3) add `.fixedSize(horizontal: false, vertical: true)` to `NowPlayingDetails.swift:107` and guard `Listening Timeline` out of `supportsEpisodeInspector` / `rowClicked()` for `WIN-03`/`VIEW-02`; (4) enforce `minHeight: 20` on the `17–18.5 pt` plain buttons for `TYPE-04`; (5) keep a concise scope indicator in narrow `760 pt` Search for `CTRL-07`.)*
