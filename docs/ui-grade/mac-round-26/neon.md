# PodList for Mac · Round 26 Independent UI Grade (`neon`)

**Date:** 27 December 2026\
**Reviewer:** `neon` (independent)\
**Target artifact:** Frozen Round 26 snapshot at [`podlist-grading/mac-round-26/evidence/`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/README.md) (candidate built on `2cb8fe03`), audited against local [`UI_Guidelines`](/Users/sarvagnan/Documents/UI_Guidelines/README.md) at `0c0e8dd`.\
**Independence disclosure:** Zero advance exposure. No other PodList grades, prior rounds, other reviewers’ reports, issue/Beads records, git history, or live checkout app code were consulted. No builds, code edits, network calls, delegation, commits, or pushes were performed.

---

## Independent Calibration (Scored Before Viewing PodList or Guide Grades)

Both calibration screenshots were opened and scored independently on the seven visual categories of [`rubric.md`](/Users/sarvagnan/Documents/UI_Guidelines/guidelines/rubric.md) before reading `examples/grades/` or any PodList evidence:

| Category | [`things/02-project-headings.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png) | [`bbedit/30-settings-menus-and-shortcuts.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png) |
|---|---:|---:|
| 1. Typography | 9.2 | 6.7 |
| 2. Hierarchy | 9.0 | 6.5 |
| 3. Spacing & density | 9.1 | 6.3 |
| 4. Color & contrast | 8.6 | 7.4 |
| 5. Iconography | 9.2 | 5.5 |
| 6. Consistency & polish | 8.8 | 6.2 |
| 7. Clarity | 9.0 | 7.2 |
| **7-category mean** | **8.99** | **6.54** |

### Comparison with the Guide’s Calibration & Apple macOS 27 References

- **Guide calibration ([`examples/grades/README.md`](/Users/sarvagnan/Documents/UI_Guidelines/examples/grades/README.md)):**
  - *Things (`02-project-headings.png`):* Guide model averages are **8.64** (Sol) and **8.64** (Opus), with individual graders reaching 8.90–9.00. My independent mean (**8.99**) sits **+0.35** above the guide average, primarily because I treated the isolated green trial badge as a minor defect rather than capping Color & contrast at 6.9 (aligning with the guide’s 2026-10-26 `APPEAR-04` isolated-badge clarification).
  - *BBEdit (`30-settings-menus-and-shortcuts.png`):* Guide model averages are **6.73** (Opus, graders 6.10–7.29) and **7.81** (Sol, graders 7.16–8.23). My independent mean (**6.54**) tracks the Opus calibration closely (my Iconography **5.5** vs. Opus **5.3** for the legacy bitmap Settings pane icons; Clarity **7.2** aligned).
  - *Calibration adjustment applied to PodList:* Keep strict checklist caps and anchor discipline; avoid any +0.3 upward drift on Strong screens.
- **Real Apple macOS 27 references visually inspected** (5 PNGs in [`UI_Guidelines/examples/screenshots/apple-reference/`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/README.md)):
  - [`23-podcasts-show-playing-scrolled.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/23-podcasts-show-playing-scrolled.png) & [`30-podcasts-show-playing-scrolled-dark.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/30-podcasts-show-playing-scrolled-dark.png): edge-to-edge macOS 27 sidebar, bottom floating glass playback capsule over scrolled episodes, hairline list separation.
  - [`07-mail.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/07-mail.png): three-column edge-to-edge sidebar + list + detail spacing and toolbar group restraint.
  - [`12-font-book-show-borders.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/12-font-book-show-borders.png): macOS 27 Show Borders behavior on circular/pill chrome vs. content controls.
  - [`34-podcasts-settings-dark.png`](/Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/34-podcasts-settings-dark.png): Dark Settings toolbar selected pane label contrast baseline (macOS 27.2 system floor **2.5:1** Dark / **3.8:1** Light).

---

## 1. Frame

- **Primary task:** Listeners use Subscriptions, saved Views, and Search to find Episodes, manage ordered Playlists, and control playback while browsing.
- **Target:** Native Mac app (SwiftUI + AppKit `NSTableView` + shared Rust Library engine).
- **Era:** macOS **27.2** (Build `26B123`), built with **Xcode 27.2** SDK (**current build**; SwiftPM debug build with UI tour flag on `VirtualMac2,1`, 4 CPUs / 8 GiB RAM).
- **Appearances & settings inspected:**
  - **Light** and **Dark** (app-level `Settings › Appearance` overrides; `Match System` is the default).
  - **Show Borders** enabled in both appearances (`borders-light` and `borders-dark`, 18 paired captures).
  - *Not directly recorded:* Increase Contrast, Reduce Transparency, Reduce Motion, non-Multicolor System Accent, VoiceOver speech, and 200% text-size screenshots (noted in [`evidence/README.md`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/README.md)).
- **Measured window dimensions (points, from [`screens.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/screens.csv) and 2× PNGs):**
  - Opening / default main window: **1,180 × 760 pt** (`2360 × 1520 px` @2×)
  - Tiled (middle) main window: **960 × 1,080 pt** (`1920 × 2160 px` @2×)
  - Minimum main window: **760 × 552 pt** (`1520 × 1104 px` @2×)
  - Settings window: **640 pt** wide × pane-specific heights (**664 pt** Playback, **480 pt** Playlists, **379 pt** Appearance, **262 pt** Help, **341 pt** Server, **573 pt** Automation)
- **Posture:** Sovereign listening and library-management workspace (all-day multi-pane Mac app).
- **Audience:** Perpetual intermediate (podcast listeners who organize subscriptions, saved views, and ordered playlists and rely on keyboard and menu fluency).
- **Nearest exemplar:** **Things 3** for calm visual craft, typographic restraint, and persistent selection clarity, paired with **BBEdit**’s complete menu bar command index and live-applying Settings.
- **Character (5 signature elements, owner-fixed elements marked):**
  1. **Royal-blue brand accent under Multicolor** *(owner-fixed)*: `#2B50C8` (Light) / `#3652D0` (Dark `AccentColor` asset) and `#9DB1FF` (Dark accent text) paired with crisp monogram podcast tiles (`DF`, `MH`, `SB`).
  2. **Opaque floating bottom playback bar & two-pane Now Playing sheet** *(owner-fixed)*: 86 pt floating glass/backed bottom bar (`#F6F6F8` Light / `#2A2A2F` Dark) expanding into a calm two-pane `Now Playing` view (`Chapters`/`Details` + `Up Next`) with hover-revealed `±` steppers on Speed and Sleep Timer.
  3. **Three-pane macOS 27 Library workspace with narrow-width pane swapping** *(owner-fixed)*: leading edge-to-edge sidebar, multi-column AppKit `NSTableView` episode list, and trailing Episode Inspector that swaps cleanly with the sidebar below 950 pt.
  4. **Reserved 32 pt top status row with screen-scoped Undo** *(owner-fixed)*: dedicated quiet strip (`Up to date` / `Undone: …` / `Show Restored Entries` / `Redo …`) that keeps table rows vertically motionless during asynchronous completions.
  5. **Domain-specific vocabulary** *(owner-fixed)*: `Subscriptions`, `Views`, `Playlists`, `Entries`, `Position`, `Current Entry`, `Clear on Played`, `Listening Timeline`, and `Rewind to Here…`.
- **Owner-retained decisions (scored honestly with caps preserved; not proposed to reverse):**
  - Native non-customizable toolbar with grouped Playlist controls (`TOOL-06` cap stands).
  - Brand accent under Multicolor including the Dark Settings toolbar accent (`APPEAR-04` cap stands).
  - Leading sidebar, trailing Inspector, narrow-window pane swapping; explicit click/reselection/arrow opens Inspector while returning to a list respects a hidden Inspector; Undo preserves subsequent navigation and filter changes.
  - Bottom glass player, System/Light/Dark appearance choices, glass treatments, current terminology, two-click Unsubscribe, in-place Playlist deletion with Restore and Close, selected-row Rewind to Here, no Mark All Played in Subscription Settings, release-only Spotlight and donations, and MCP off by default.
- **Evidence actually inspected:**
  - **Screenshots visually inspected:** **87 real PNGs total** — **80 PodList PNGs** across all four buckets (**34** Light wide, **5** Light tiled, **11** Light minimum `m`+`n`, **13** Dark wide, **9** Dark tiled/minimum `t`+`m`+`n`, **5** Show Borders Light, **3** Show Borders Dark), plus **2** calibration PNGs and **5** Apple macOS 27 reference PNGs.
  - **Accessibility trees examined:** All **178** paired XCUI trees programmatically audited via [`measurements.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/measurements.csv) (22,369 rows; 162 unique app controls) and [`anchors.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/anchors.csv) (2,846 rows), plus **8** raw `.txt` trees read verbatim (`light/{25a-speed, 25b-playlist-chooser, 27-settings-playback, 31-server, 32-automation, m12-entry, n05-away, n06-return}.txt`) and [`menus.txt`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/menus.txt) (complete 10-menu bar).
  - **Frozen code inspected** under [`evidence/apps/apple/`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/apps/apple): `PodListMac.swift`, `MacAppearance.swift`, `MacWindow.swift`, `MacGlass.swift`, `MacTextSize.swift`, `MacIconLabel.swift`, `NativeEpisodeTable.swift`, `NativeEpisodeCell.swift`, `EpisodeTableContextMenu.swift`, `NowPlayingSheet.swift`, `NowPlayingDetails.swift`, `EpisodeInspector.swift`, `PlaylistContentView.swift`, `LibraryBrowse.swift`, `LibraryCommands.swift`, `PlaybackCommands.swift`, `KeyboardShortcuts.swift`, `ConnectionViews.swift`, `PlayerViews.swift`, `LibrarySettingsScreens.swift`, `PlaylistSettingsViews.swift`, `PodcastScreens.swift`, `EpisodeEditingViews.swift`, `StoreEpisodeRows.swift`, `EpisodeTransfer.swift`, `WindowRestoration.swift`, `EditingNotice.swift`, `FailureFeedback.swift`, `TourResponseTiming.swift`, `TourMainThreadWatchdog.swift`, `PodListSheet.swift`, `AccentColor.colorset/Contents.json`, `Apps/project.yml`, and [`drivers/PodListUITour.swift`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/drivers/PodListUITour.swift).
- **Evidence omissions & capture limitations:**
  1. The regular minimum-width tour skipped `m05–m10` when one scroll did not reach `Subscriptions`; the supplemental `n01–n10` run (`drivers/Minimum.swift`) recovered all ten steps in both Light and Dark, and is included in this minimum-width evaluation.
  2. In Light tiled mode (`light/t06-return.png`–`t10-filter.png`), the driver’s click on `New this week` did not leave `Subscriptions`, so Light `t06–t10` stayed on `Subscriptions` while Dark `t06–t10` exercised `New this week` normally at 960 pt.
  3. No captures exist for an inactive/background main window (`WIN-02`), Increase Contrast / Reduce Transparency (`APPEAR-03`), Reduce Motion (`APPEAR-05`), non-Multicolor system accents (`APPEAR-02`), VoiceOver speech, 120 fps keystroke recordings or Instruments hitch traces (`RESP-02`, `FOOT-02`), cold relaunch restoration (`DATA-06`), live drag gestures (`DRAG-05`–`07`), or bare-metal release timings.

---

## 2. Recorded Flows, Response Timings & Cross-Screen Inventory

### Recorded Flows & Stability Evidence

- **Script & artifacts:** [`drivers/PodListUITour.swift`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/drivers/PodListUITour.swift) & `drivers/Minimum.swift`; [`screens.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/screens.csv) (178 frames); [`measurements.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/measurements.csv); [`anchors.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/anchors.csv); [`xcuitest-results.txt`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/xcuitest-results.txt).
- **Flows run across 3 widths (1,180 pt · 960 pt · 760 pt) and 2 appearances (Light · Dark) + Show Borders (1,180 pt):**
  1. *Library navigation & Inspector lifecycle* (`01–09`, `t01–t09`, `m01–m04`, `n01–n10`): Subscriptions → New this week → click row (Inspector opens) → hide Inspector → navigate away to Subscriptions → return (Inspector stays hidden) → reselect row (Inspector reopens) → Down Arrow moves selection & updates Inspector.
  2. *Filtering, Library Search, Starred, All Views* (`10–15`, `t10`, `n09–n10`): toolbar filter (`rice`), empty state (`No Matching Episodes` + `Clear Filter`), Library Search (`13-library-search`), Starred (`14-starred`), All Views (`15-views`).
  3. *Playlists, New Playlist sheet & Podcast page* (`16–24`, `t11–t15`, `m11–m15`): Playlist Entries (`16-playlist`), History (`18-history`), Listening Timeline (`19-timeline`), `⇧⌘N` New Playlist sheet (`21-new-playlist`), Podcast page (`23-podcast`) & expanded Show Description (`24-description`, verifying scrolled content behind bottom player).
  4. *Now Playing, hover steppers, Playlist chooser & Details* (`25`, `25a-speed`, `25a-timer`, `25b-playlist-chooser`, `26-details`, `t16–t17`, `m16–m17`).
  5. *Settings window* (`27-settings-playback` through `32-automation`, plus `borders-*/27–29`): all 6 panes.
  6. *Delayed asynchronous Entry Undo* (`40-selected` → `41-removed` → `42-pending-query` → `44-delayed-entry-undo` → `45-revealed` → `45b-settled`, Light & Dark): removes Commute entry, selects another, triggers Undo while held, types `"Inflation"` into `library.search`, releases completion asynchronously, then invokes `Show Restored Entries`.
- **Stability findings (paired captures & `anchors.csv`):**
  - **Delayed Undo arrival (`42-pending-query` → `44-delayed-entry-undo`, Light & Dark):** **0.0 pt** shift on every core element (`sidebar`, `library.search`, `episodeTable`, `library.player`); `"Inflation"` text and keyboard focus remain intact in `library.search` (`FLOW-01`, `FLOW-02`, `FLOW-03` pass). `"Undone: Remove from Playlist"`, `Show Restored Entries`, and `Redo Remove from Playlist` land inside the reserved 32 pt top status row (`y = 70.0` to `102.0`, fully above the bottom player and table, `FLOW-04` pass).
  - **Bottom player clearance (`light/n05-away.txt`, 760 × 552 pt):** With the sidebar scrolled to the bottom (`scrollBar value="1"`), the final sidebar row `sidebar.Search` ends at `y = 634.0` while `library.player` begins at `y = 644.0` (**10.0 pt clear**); the episode `NSScrollView` ends at `y = 644.0` and Inspector applies `.padding(.bottom, playerInset)`. All four `WIN-05` playback-bar conditions pass.
  - **Narrow-window pane swap (`light/n01–n10`, `dark/n01–n10`, 760 × 552 pt):** Sidebar swaps cleanly with Episode Inspector on row click (`n03-click`) and toggle (`n04-toggle`), stays hidden on return (`n06-return`), reopens on reselect (`n07-reselect`) and Down Arrow (`n08-arrow`), and keeps filter input reachable (`n09-filter`).
  - **Minor non-failing spatial note:** `library.search` shifts ±48 pt horizontally when navigating between views with an Inspector toggle (`New this week`, `Playlist`, `Search`) and views without (`Subscriptions`, `All Views`) because `Show Inspector` enters/leaves the trailing toolbar group (caused by user navigation, so within `FLOW-01`).
  - **Show Borders (`borders-light/*`, `borders-dark/*`):** System toolbar controls, sidebar items, and native Settings pickers/switches gain crisp borders cleanly. Two app-owned defects surface clearly with Show Borders on: `PairingCodeField` in `borders-light/29-settings-server.png` still shows no border at all (`APPEAR-10`), and `MacIconLabel` draws a `28 × 28 pt` rounded-square border *inside* circular `46 × 46 pt` Play and `38 × 38 pt` Skip buttons (`borders-light/03-episode-inspector.png`, `borders-dark/03-episode-inspector.png`).

### Response Timings (`RESP-01` Evidence)

- **Source:** [`timings.csv`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/timings.csv), [`light/timings.txt`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/light/timings.txt), [`dark/timings.txt`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/dark/timings.txt).
- **Hardware, build & method:** `VirtualMac2,1` (**4 CPUs, 8 GiB RAM**), **macOS 27.2 (Build 26B123)**, SwiftPM **debug build** with UI tour flag, **1,180 × 760 pt** default window, local synthetic demo Library, in-app `CADisplayLink` input-to-first-presented-frame timing (`TourResponseTiming.swift`), **5/5 samples** per task, p75 by nearest rank.
- **Limitations:** Recorded inside a 4-CPU VM using a debug build under variable host CPU contention (including periods of heavy contention); no bare-metal or release-build baseline exists in the evidence pack, and no 120 fps keystroke or Instruments hitch trace was recorded.

| Task (5/5 samples each; `RESP-01` limit: p75 ≤ 200 ms) | Light p75 (ms) | Light max (ms) | Dark p75 (ms) | Dark max (ms) | Verdict |
|---|---:|---:|---:|---:|---|
| Sidebar → `New this week` Episode list | **813.4** | 1,867.3 | **1,067.4** | 1,354.5 | Fail |
| Select Episode → Episode Inspector (pane opens) | **325.5** | 461.1 | **1,003.8** | 1,243.9 | Fail |
| ↳ *Phase: Input → selection handled* | *193.3* | *212.6* | *236.9* | *529.4* | — |
| ↳ *Phase: Selection → Inspector shell body* | *14.6* | *21.5* | *28.4* | *186.0* | — |
| ↳ *Phase: Inspector shell body → first frame* | *155.0* | *227.0* | *528.5* | *747.8* | — |
| Select Episode → Episode Inspector (pane stays open) | **264.8** | 417.9 | **767.3** | 985.3 | Fail |
| ↳ *Phase: Input → selection handled* | *141.8* | *199.8* | *369.8* | *662.0* | — |
| ↳ *Phase: Selection → Inspector shell body* | *34.0* | *39.9* | *73.7* | *229.5* | — |
| ↳ *Phase: Inspector shell body → first frame* | *73.2* | *255.7* | *332.7* | *364.6* | — |
| `⇧⌘N` → New Playlist sheet | **1,588.6** | 3,624.8 | **1,455.9** | 5,459.9 | Fail |
| `⇧⌘N` → editable Name field owns keyboard focus | **394.9** | 1,216.9 | **834.1** | 2,176.2 | Fail |
| `⌘,` → Settings window | **516.1** | 728.1 | **786.9** | 806.2 | Fail |
| Final `e` in `rice` → filtered Episode list | **358.2** | 381.2 | **751.5** | 1,250.9 | Fail |

All **14/14** appearance × task p75 values exceed **200 ms**, and **6/14** exceed **1,000 ms** without a busy indicator.

### Cross-Screen Inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Subscriptions** (`01-subscriptions`) | Top 32 pt status strip (`Up to date`, secondary `#606060`/`#A0A0A0`) | Inline status/banner in `podListError` red (`FailureFeedback.swift`) | None | Top 32 pt status strip (`Undone: …`, `Redo …`) + `Edit` menu | Centered title + secondary prompt + action (`Add Podcasts…`) | None | Toolbar primary / row open Podcast | Inline secondary subtitles |
| **Episode Views** (`02-new-this-week`, `14-starred`, `15-views`) | Top 32 pt status strip (`Up to date`) | Inline in status strip (`podListError` red); playback error in toolbar subtitle `"Playback stopped"` + `Retry Playback` | None | Top 32 pt status strip (`Undone: …`, `Undo`/`Redo`) + `Edit` menu | Centered `"No Matching Episodes"` + `"Clear Filter"` button (`11-empty`) | None | Row select → Inspector / Play; toolbar filter & Inspector toggle | Filter placeholder `"Filter <View>"` |
| **Library Search** (`13-library-search`) | Top 32 pt status strip (`Up to date`) | Inline in status strip (`podListError` red) | None | Top 32 pt status strip + `Edit` menu | Centered `"Search Library"` + concise helper text | None | Toolbar search field (`Search Library`) | Search prompt in empty view |
| **Playlist** (`16-playlist`, `18-history`, `19-timeline`, `40–45b`) | Top 32 pt status strip (`Up to date` / `Undone: Remove from Playlist`) | Inline in status strip (`podListError` red) | In-place deleted-playlist bar (`Restore Playlist` / `Close`) | Top 32 pt status strip (`Undo`/`Redo` + `Show Restored Entries` in `44-delayed-entry-undo`) | Centered empty message (`"No Entries"` / `"No Listening History"`) | None (modal confirmation avoided) | Toolbar Play + Entries/History/Timeline segmented control | Filter placeholder `"Filter Commute"` |
| **Podcast Page** (`23-podcast`, `24-description`) | Top 32 pt status strip (`Up to date`) | Inline `podListError` red banner | Two-click `Unsubscribe` confirmation (`Confirm Unsubscribe`) | Top 32 pt status strip + `Edit` menu | Episode list empty message when filtered | None | Header `Play` / `Subscribe` / `Unsubscribe` & `Show/Hide Description` | Collapsible show description |
| **New Playlist Sheet** (`21-new-playlist`) | Sheet dismisses & selects new Playlist | Inline field validation (`podListError` red) | Modal sheet (`Cancel` / `Create Playlist`) | None | Disabled `Create Playlist` until Name entered | Sheet blocks parent window only | Trailing prominent `Create Playlist` (`Return`), `Cancel` (`Esc`) | Field placeholder `"Playlist Name"` |
| **Now Playing & Details** (`25`, `25a-*`, `25b-*`, `26`, `m17`) | Immediate state update (Play/Pause, speed/timer value, active playlist check) | Toolbar/player `"Playback stopped"` + `Retry Playback` | Popovers for Speed, Sleep Timer, Playlist Chooser (`25b`) | `Edit` menu for queue edits | `"No Chapters"` / `"Loading Details…"` spinner | None | Play/Pause + Skip 15/30 + `Chapters`/`Details` segmented switch | Hover `±` steppers + tooltips |
| **Settings (6 panes)** (`27–32`) | Live immediate apply (`SET-05`); server connection status badge | Inline `podListError` red text under field (`ConnectionViews.swift`) | `Sign Out` / disconnect confirmation where applicable | Standard text undo in fields | Server unpaired helper text (`31-server`) | None | Live checkboxes, pickers, segmented `Appearance`; `Connect` in Server | Sentence-case caption helpers under controls (`Settings › Help` links docs & shortcuts) |

**Inventory mismatches found:**
1. **Empty-selection Inspector contradiction (`light/m12-entry.png`, `dark/m12-entry.png` vs. `light/03-episode-inspector.png`):** On `Playlist › Listening Timeline` at 760 pt, clicking a row highlights it and opens the Episode Inspector displaying `"Select an Episode"` (empty state) instead of either showing the episode or keeping the Inspector closed on Timeline (`APPEAR-11`).
2. **Unframed text input (`Settings › Server` `31-server.png` vs. `21-new-playlist.png` & `31-server` URL field):** `PairingCodeField` renders borderless and promptless (`321 × 18 pt`), unlike the rounded-bezel Server URL field directly above it and the New Playlist Name field (`APPEAR-10`).
3. **Custom plain-button vertical hit height (`16-playlist`, `23-podcast`, `25b-playlist-chooser`, sidebar vs. native buttons):** Plain accent text buttons (`Open Active Playlist`, `Show/Hide Description`, Playlist chooser rows, sidebar `+ New …`) render at `18.5 pt` tall instead of the `≥ 20 pt` hit height of surrounding native controls (`TYPE-04`).

---

## 3. Checklist Verdict Table (All 169 Core + Mac IDs)

Every ID from [`evidence/checklist-ids.txt`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/checklist-ids.txt) appears **exactly once** below.

- **Totals (169 IDs):** **112 `pass`** · **8 `fail`** (**0 blocker**, **6 major**, **2 minor**) · **34 `N/O`** · **15 `N/A`**
- **Coverage:** `(112 + 8) / (112 + 8 + 34) = 120 / 154 =` **77.9%** of applicable checks directly verified (`15` N/A excluded).
- **N/O (34):** `APP-03`, `APPEAR-02`, `APPEAR-03`, `APPEAR-05`, `DATA-06`, `DATA-07`, `DLG-08`, `DRAG-05`, `DRAG-06`, `DRAG-07`, `FOOT-01`, `FOOT-02`, `KEY-07`, `LIST-03`, `LIST-05`, `PTR-03`, `PTR-05`, `RESP-02`, `SIDE-06`, `START-05`, `SYS-01`, `SYS-02`, `SYS-03`, `SYS-04`, `SYS-05`, `SYS-06`, `SYS-07`, `TEXT-01`, `TEXT-02`, `WIN-02`, `WIN-06`, `WIN-09`, `WIN-10`, `WMENU-02`.
- **N/A (15):** `COPY-05`, `CTRL-02`, `DATA-02`, `DATA-03`, `DATA-08`, `EXTRA-01`, `EXTRA-02` (`→ EXTRA-01`), `EXTRA-03` (`→ EXTRA-01`), `EXTRA-04` (`→ EXTRA-01`), `FILE-02`, `FILE-04`, `FILE-05`, `FMT-01`, `FMT-02` (`→ FMT-01`), `START-07`.
- **Artifacts actually examined:** **80** PodList PNGs (+ **2** calibration + **5** Apple macOS 27 reference = **87** PNGs), **178** XCUI accessibility trees analyzed programmatically (**8** raw `.txt` trees + `menus.txt` read verbatim), and **34** frozen source/config/driver files under `evidence/`.

### Summary of Failures by Severity

- **Blockers (0):** None.
- **Majors (6):**
  - `[APPEAR-04]` Dark Settings selected pane label measures **1.71–1.73:1** (< 2.5:1 macOS 27 Dark floor; owner-retained Dark `AccentColor`), and Light `.navigationSubtitle` measures **3.95:1** (< 4.5:1).
  - `[RESP-01]` All 14/14 timed 5/5 p75 measurements exceed 200 ms (Light 264.8–1,588.6 ms; Dark 751.5–1,455.9 ms), with 6/14 > 1,000 ms without a busy indicator (debug build in contended 4-CPU VM).
  - `[TOOL-06]` `View` menu lacks `Show/Hide Toolbar` (`⌥⌘T`), `Customize Toolbar…`, and icon+text modes (owner-retained non-customizable toolbar).
  - `[TYPE-04]` Multiple custom plain text buttons measure **18.5 pt** tall (< 20 pt macOS minimum): `Open Active Playlist`, `Show/Hide Description`, Playlist chooser rows (`25b`), sidebar `+ New …` buttons.
  - `[TYPE-05]` Multiline `Show Notes` in `Now Playing › Details` collapses to a single clipped line at minimum width (`light/m17-details.png`, `dark/m17-details.png`; `NowPlayingDetails.swift:109`).
  - `[WIN-03]` Minimum-width `Now Playing › Details` clips Show Notes (`m17-details.png`) and opening-width `NowPlayingSurface` (`topMargin: 8`) slices the `"Views"` sidebar header beneath the traffic lights (`light/25-player.png`, `dark/25-player.png`).
- **Minors (2):**
  - `[APPEAR-10]` `PairingCodeField` in `Settings › Server` (`31-server.png`, `borders-light/29-settings-server.png`) renders `321 × 18 pt` completely borderless and promptless even with Show Borders on; `MacIconLabel` also draws square Show Borders boxes inside circular transport buttons (`borders-*/03`).
  - `[APPEAR-11]` Clicking a `Listening Timeline` row at 760 pt selects the row in blue, swaps out the sidebar, and shows an empty `"Select an Episode"` Inspector (`light/m12-entry.png`, `dark/m12-entry.png`).

### Complete 169-Item Verdict Table

| ID | Verdict | Severity (if fail) | Evidence / Dependency Reason |
|---|---|---|---|
| APP-01 | pass | — | `menus.txt` shows `About PodList` (7 chars, no version) in its own top group of the `PodList` menu. |
| APP-02 | pass | — | `menus.txt` has `Settings…` (`⌘,`); `light/27-settings-playback.png`–`32-automation.png` and `timings.csv` verify movable 640 pt Settings window. |
| APP-03 | N/O | — | `menus.txt` exposes `Services ▸`, and native text fields exist, but runtime Services invocation on a selection was not captured. |
| APP-04 | pass | — | `menus.txt` includes `Hide PodList`, `Hide Others`, `Show All`, `Quit PodList` in standard order with standard AppKit actions (`PodListMac.swift`). |
| APPEAR-01 | pass | — | `light/29-appearance.png` & `dark/29-appearance.png` provide `Match System` (default), `Light`, `Dark` (`MacAppearance.swift:300–308`); both themes coherent across 160 captures. |
| APPEAR-02 | N/O | — | Code (`MacAppearance.swift:169–185`, `AccentColor.colorset`) adapts to non-Multicolor accents while preserving brand accent under Multicolor, but non-Multicolor runtime switching was not captured. |
| APPEAR-03 | N/O | — | Show Borders tested in 18 `borders-*` captures, but Increase Contrast and Reduce Transparency have no recordings (`evidence/README.md`); code risk noted in `MacAppearance.swift:303–305`. |
| APPEAR-04 | fail | **major** | Dark Settings selected pane label `#435FDD`/`#484747` = **1.73:1** (`dark/27-settings-playback.png`, `borders-dark/27`) and **1.71:1** (`dark/31-server.png`; icon **1.44:1**), below 2.5:1 Dark floor (owner-retained); Light `.navigationSubtitle` `#808080`/`#FFFFFF` = **3.95:1** (`light/02-new-this-week.png`). All app-owned body/secondary (`5.38–6.29:1` Light, `5.46–6.05:1` Dark) and accent text (`6.31–7.66:1`) pass. |
| APPEAR-05 | N/O | — | Code checks `accessibilityReduceMotion`, but no Reduce Motion runtime capture exists. |
| APPEAR-06 | pass | — | Content areas use standard opaque/vibrant materials; glass stays strictly on toolbar controls and floating bottom player (`light/02`, `dark/02`, `24-description`, `MacGlass.swift`). |
| APPEAR-07 | pass | — | Regular/opaque backed player (`#F6F6F8` Light, `#2A2A2F` Dark) prevents clear-over-text and glass-on-glass stacking (`light/24-description.png`, `dark/24-description.png`, `25-player.png`). |
| APPEAR-08 | pass | — | Current macOS 27.2 build: edge-to-edge sidebar (`light/02`, `dark/02`), native toolbar material, scroll-edge legibility verified over scrolled rows (`24-description.png`, `n05-away.txt`). |
| APPEAR-09 | pass | — | Coherent SF Symbols throughout (`02`, `16`, `25`, `27` Light & Dark) with standard meanings and optical alignment beside labels. |
| APPEAR-10 | fail | **minor** | `PairingCodeField` (`ConnectionViews.swift:6–15`) in `light/31-server.png`, `dark/31-server.png`, and `borders-light/29-settings-server.png` renders `321 × 18 pt` borderless/promptless (invisible even under Show Borders); `MacIconLabel` also draws square Show Borders boxes inside circular transport buttons (`borders-*/03`). |
| APPEAR-11 | fail | **minor** | Contradictory state in `light/m12-entry.png` & `dark/m12-entry.png`: clicking a `Listening Timeline` row highlights it in blue, swaps out the sidebar, and opens an empty `"Select an Episode"` Inspector (`MacWindow.swift:1487–1493`). |
| AX-01 | pass | — | All 178 XCUI trees audited (`measurements.csv`: 22,369 rows, 162 unique controls; 8 raw `.txt` trees read): every interactive control and icon-only button has a meaningful task-specific name, role, and value. |
| AX-02 | pass | — | Selection, playback state, Starred/Playlist badges, status strip, and errors combine text/symbols/checkmarks with color (`light/03`, `16`, `25`, `44`, `dark/03`, `44`). |
| AX-03 | pass | — | `Settings › Appearance` (`29-appearance.png`) and `View › Bigger`/`Smaller`/`Actual Size` (`⌘+`/`⌘-`/`⌘0`, `MacTextSize.swift:6–80`) provide 100–200% content text scaling in 10% steps. |
| AX-04 | pass | — | All core actions have explicit labeled controls, menu items (`menus.txt`), and keyboard shortcuts with no gesture- or hover-only requirements (`NowPlayingSheet.swift`, `25a-speed.txt`). |
| AX-05 | pass | — | No autoplay on launch (`01-subscriptions.png` paused); visual/textual playback progress and `"Playback stopped"` error readouts; no auto-updating banners. |
| COPY-01 | pass | — | Specific action verbs (`Subscribe`, `Create Playlist`, `Restore Playlist`, `Rewind to Here…`, `Remove from Playlist`), consistent domain terms, and Mac input language (`click`, `window`). |
| COPY-02 | pass | — | Inline, blame-free errors near their cause with practical recovery (`FailureFeedback.swift`, `ConnectionViews.swift`, `"Playback stopped"` + `Retry Playback`). |
| COPY-03 | pass | — | Empty states give clear next steps (`light/11-empty.png` `"No Matching Episodes"` + `"Clear Filter"`, `13-library-search.png`), and links/buttons name destinations (`Open Active Playlist`, `Show Restored Entries`). |
| COPY-04 | pass | — | Consistent title case on menus/headers/buttons and sentence case on helper captions and concise `.help(...)` tooltips (< 60 chars across `PodListUI`). |
| COPY-05 | N/A | — | App generates no AI/model content (optional MCP server is a local automation interface, off by default). |
| CTRL-01 | pass | — | Native checkboxes, 3-segment pickers (`Appearance`, `Entries`/`History`/`Timeline`), pop-up menus (`Skip Back`/`Forward`, `Text Size`), and sliders match Mac choice thresholds (`27–32`, `16`, `25`). |
| CTRL-02 | N/A | — | No hierarchical parent/child checkbox trees exist in the app. |
| CTRL-03 | pass | — | Every text input (`New Playlist` Name, `Settings › Server` URL & Pairing Code, Search/Filter) keeps an external label or search icon after typing; tokens stored in Keychain (`ConnectionViews.swift`). |
| CTRL-04 | pass | — | Field widths match expected inputs; durations/dates use locale-aware formatting; empty/invalid input disables submit or shows inline validation (`21-new-playlist.png`, `ConnectionViews.swift`). |
| CTRL-05 | pass | — | Native and custom buttons (`MacDefaultButtonStyle`, `MacReadableAccentButtonStyle`, `MacIconLabel`) use style rather than inflated size for prominence and preserve pressed states. |
| CTRL-06 | pass | — | Pull-down/menu buttons group related actions while primary view actions (`Play`, `Search`, `New Playlist`, `Show Inspector`, `Star`) remain directly visible (`02`, `16`, `menus.txt`). |
| CTRL-07 | pass | — | Toolbar filter displays scope (`"Filter New this week"`, `"Filter Commute"` in `02`, `16`), and `Search` sidebar view shows Library scope (`13-library-search.png`); no search history list. |
| CTRL-08 | pass | — | Determinate playback scrubber and indeterminate `ProgressView` spinners (`NowPlayingDetails.swift:127`, `ConnectionViews.swift`) with cancellable sheets/tasks and no invented progress estimates. |
| DATA-01 | pass | — | Immediate persistence to local SQLite Library store (`StoreEpisodeRows.swift`, `EpisodeEditingViews.swift`); switching destinations and delayed undo (`40–45b`) lose no work. |
| DATA-02 | N/A | — | Library-based app with automatic SQLite persistence; no document dirty dots or manual Save mode. |
| DATA-03 | N/A | — | Not an `NSDocument` file app (`Revert To` / macOS Versions do not apply). |
| DATA-04 | pass | — | Multi-step Undo/Redo (`⌘Z` / `⇧⌘Z`) in `Edit` menu (`menus.txt`) and status bar; verified live in `40–45b` (`Undo`/`Redo Remove from Playlist`). |
| DATA-05 | pass | — | Verified in `44-delayed-entry-undo.png` → `45-revealed.png` → `45b-settled.png`: Undo surfaces `"Undone: Remove from Playlist"` and `"Show Restored Entries"` to reveal restored content. |
| DATA-06 | N/O | — | `WindowRestoration.swift` encodes destination, selection, scroll anchor, sidebar/pane widths, and Inspector state, but no cold relaunch capture exists in the evidence pack. |
| DATA-07 | N/O | — | OPML import/export (`File › Import OPML…` / `Export OPML…`) uses system panels in code, but no file dialog was opened in the captures. |
| DATA-08 | N/A | — | Library-based app rather than a multi-document `NSDocument` editor. |
| DLG-01 | pass | — | Routine actions (remove entry, delete playlist) use Undo or in-place Restore/Close instead of modal alerts; alerts reserved for actual failures (`PodListMac.swift:115`) and destructive confirmation (`PodcastScreens.swift`). |
| DLG-02 | pass | — | Alert titles are concise and specific (`"Cannot Open PodList Link"` in `PodListMac.swift:115`), with informative body text rather than button explanations (`PlaylistSettingsViews.swift`, `PodcastScreens.swift`). |
| DLG-03 | pass | — | Alerts stay within 1–2 concise result-oriented buttons (`OK` for info, `Cancel` + verb for destructive confirmation). |
| DLG-04 | pass | — | Sheets and alerts (`PodListSheet.swift`, `21-new-playlist.png`) place the default action trailing (`Create Playlist`, `Return`) and `Cancel` (`Esc` / `⌘.`) as safe exit. |
| DLG-05 | pass | — | Destructive confirmations use destructive button roles and never default to the destructive choice (`PodcastScreens.swift`, `ConnectionViews.swift`). |
| DLG-06 | pass | — | `21-new-playlist.png` opens one sheet at a usable size (`420 × 214 pt`), attached to and blocking only its parent window (`PodListSheet.swift`). |
| DLG-07 | pass | — | Sheets pair `Cancel` with a single commit action (`Create Playlist`, `Done`), never showing `Cancel`, `Done`, and `Back` together (`21-new-playlist.png`, `PodListSheet.swift`). |
| DLG-08 | N/O | — | `PodListMac.swift:158` declares `UtilityWindow("Add Podcasts")`, but it was not opened or captured at runtime (draggable title bar, hide on inactivity, Mission Control behavior unobserved). |
| DLG-09 | pass | — | Speed (`25a-speed`), Sleep Timer (`25a-timer`), and Playlist Chooser (`25b-playlist-chooser.png`) popovers remain single contextual layers anchored to their triggers (`PlayerViews.swift`, `NowPlayingSheet.swift`). |
| DRAG-01 | pass | — | `EpisodeTransfer.swift` + `NativeEpisodeTable.swift` implement Episode drag-and-drop to/within Playlists with full menu equivalents in `Episode` and `Playlist` menus (`menus.txt`). |
| DRAG-02 | pass | — | `PlaylistDragSession.operation` (`EpisodeTransfer.swift:87–89`) enforces same-playlist `.move`, cross-playlist `.copy`, and Option-at-drop `.copy`. |
| DRAG-03 | pass | — | Playlist reorder and drop-to-playlist mutations route through `LibraryEditingModel` undoable operations (`EpisodeTransfer.swift`, `EpisodeEditingViews.swift`). |
| DRAG-04 | pass | — | `EpisodeTransfer` (`EpisodeTransfer.swift:32–67`) supports multi-episode arrays and exports `app.podlist.episode`, `.url`, and `.string` in fidelity order. |
| DRAG-05 | N/O | — | Visual drag image onset (~3 pt threshold), active-source dimming, insertion indicator, and failed-drop feedback require a live drag capture. |
| DRAG-06 | N/O | — | Code reserves pending drop slots and progress (`EpisodeTransfer.swift:114–144`), but autoscroll and live drop selection were not exercised at runtime. |
| DRAG-07 | N/O | — | Single-motion select-and-drag and inactive-window direct drag require live pointer interaction not captured in the tour. |
| EDIT-01 | pass | — | `Edit` menu (`menus.txt`) leads with `Undo` (`⌘Z`) and `Redo` (`⇧⌘Z`) dynamically naming the action (e.g. `Undo Remove from Playlist`). |
| EDIT-02 | pass | — | `menus.txt` includes `Cut`, `Copy`, `Paste`, `Delete`, `Select All` with standard shortcuts; `TextEditingCommands()` and table/field responders honor standard semantics. |
| EDIT-03 | pass | — | `menus.txt` exposes standard Find commands (`Find…` `⌘F`, `Filter Current List` `⌥⌘F`, `Search Library` `⇧⌘F`) cleanly integrated in `Edit`/`Go` without clobbering `⌘F`. |
| EDIT-04 | pass | — | `menus.txt` preserves `Spelling and Grammar ▸`, `Substitutions ▸`, `Transformations ▸`, `Speech ▸`, `AutoFill ▸`, `Start Dictation`, and `Emoji & Symbols`. |
| EDIT-05 | pass | — | `EpisodeTransfer.swift:48–55` and `LibraryCommands.swift` copy plain text + URL representations (`Copy Link`, `Copy Episode Title`), and standard pasteboard applies to text fields. |
| EXTRA-01 | N/A | — | App has no menu bar extra by design (sovereign Dock app). |
| EXTRA-02 | N/A | — | → EXTRA-01 (no menu bar extra). |
| EXTRA-03 | N/A | — | → EXTRA-01 (no menu bar extra). |
| EXTRA-04 | N/A | — | → EXTRA-01 (no menu bar extra). |
| FILE-01 | pass | — | `File` menu (`menus.txt`) exposes `New Window` (`⌘N`), `New Playlist…` (`⇧⌘N`), `New View…`, `Add Podcasts…`, `Import OPML…`, `Export OPML…`, `Close Window` (`⌘W`) in sensible order. |
| FILE-02 | N/A | — | Library-based app; no recent document files (`Open Recent` not applicable). |
| FILE-03 | pass | — | `File › Close Window` (`⌘W`) closes active window while keeping app running (`PodListMac.swift:179`). |
| FILE-04 | N/A | — | Library-based app; no `NSDocument` Duplicate or Export As document session. |
| FILE-05 | N/A | — | Audio podcast client with no printable document output (`Print…` / `Page Setup…` absent by design). |
| FLOW-01 | pass | — | In `42-pending-query` → `44-delayed-entry-undo` (Light & Dark), unprompted completion moves every core element by **0.0 pt** (≤ 2 pt tolerance; `anchors.csv`). |
| FLOW-02 | pass | — | Focus remains on `library.search` (`search_focus=true` verified immediately before `44` per `evidence/README.md`) and table scroll holds steady during unprompted completion. |
| FLOW-03 | pass | — | Typed query `"Inflation"` in `library.search` survives unprompted delayed Undo completion untouched in both Light and Dark (`42` → `44`). |
| FLOW-04 | pass | — | Delayed Undo follow-up (`Undone: Remove from Playlist`, `Show Restored Entries`, `Redo`) renders fully visible in the reserved 32 pt top status row (`y = 70–102 pt`), never obscured by the bottom player (`44`, `n01–n10`). |
| FLOW-05 | pass | — | Side-by-side sidebar, episode list, and Inspector share aligned top edges beneath the toolbar (`02`, `03`, `t02`, `m11`); Now Playing left/right columns align cleanly (`25-player.png`). |
| FLOW-06 | pass | — | No empty section heading shells or vanishing help blocks observed across all 178 captures (`11-empty`, `13-library-search`, `21-new-playlist`, `27–32`). |
| FLOW-07 | pass | — | Primary actions stay in consistent regions across sibling screens: toolbar Play/Search/Inspector on Library lists, trailing bottom-right commit button in sheets (`21-new-playlist`), floating bottom bar for playback. |
| FMT-01 | N/A | — | No formatted/rich-text editing in PodList; `Format` menu properly omitted per HIG. |
| FMT-02 | N/A | — | → FMT-01 (no formatted-text editing). |
| FOOT-01 | N/O | — | Bundle size, cold launch time, and idle memory/CPU against a task-comparable baseline were not recorded in the evidence pack. |
| FOOT-02 | N/O | — | No long-list scrolling hitch-rate trace (< 5 ms/s) or Instruments hang profile (≥ 250 ms) was recorded (`TourMainThreadWatchdog` runs in tour debug build, not a substitute for hitch/hang telemetry). |
| HELP-01 | pass | — | `Help` is the trailing menu (`menus.txt`), `PodList Help` opens dedicated in-app help (`PodListMac.swift:154`, `30-help.png`), not a generic framework link. |
| HELP-02 | pass | — | `menus.txt` keeps the system Help search field plus a compact two-item Help menu (`PodList Help`, `Getting Started`); `Settings › Help` (`30-help.png`) summarizes shortcuts cleanly. |
| KEY-01 | pass | — | Complete menu bar (`menus.txt`), Full Keyboard Access-compatible native AppKit/SwiftUI views, Down Arrow & `⇧⌘N` & `⌘,` verified live (`09-arrow`, `n08-arrow`, `21-new-playlist`, `27-settings-playback`), no keyboard traps. |
| KEY-02 | pass | — | Standard macOS shortcuts (`⌘,`, `⌘Q`, `⌘H`, `⌘N`, `⌘W`, `⌘Z`, `⇧⌘Z`, `⌘X/C/V/A`, `⌘F`, `⌥⌘F`, `⌘M`, `⌃⌘F`, `⌘?`, `Esc`, `⌘.`) retain their standard meanings (`menus.txt`, `KeyboardShortcuts.swift`). |
| KEY-03 | pass | — | Frequent app commands have discoverable Command/Shift shortcuts (`⇧⌘N` New Playlist, `⌥⌘I` Inspector, `⌃⌘S` system Sidebar, `⌘[` Back, `Space` Play/Pause, `⌘←/→` Skip) without custom Control bindings (`KeyboardShortcuts.swift`, `menus.txt`). |
| KEY-04 | pass | — | Logical Tab order across forms/settings; `⇧⌘N` focuses the editable `Name` field (`timings.csv`, `21-new-playlist.png`); native focus indicators preserved. |
| KEY-05 | pass | — | `menus.txt` and `KeyboardShortcuts.swift` use standard modifier order (`⌃⌥⇧⌘`) and system localization/upper-character notation (`⌘+`, `⌘?`). |
| KEY-06 | pass | — | Custom shortcuts (`KeyboardShortcuts.swift`) stick to layout-safe letters, arrows, Space, and standard symbols (`[`, `+`, `-`, `0`) without fragile multi-modifier non-US glyphs. |
| KEY-07 | N/O | — | `NativeEpisodeTable` uses native `NSScrollView`/`NSTableView`, but Page Up/Down, Home/End, and Shift-Space scroll without beep were not tested at runtime. |
| KEY-08 | pass | — | `Settings › Help` (`light/30-help.png`) and `PodList Help` include an in-app keyboard shortcut reference; bare-key `Space` playback guard (`PlaybackKeyboardGuard` in `PlaybackCommands.swift`) avoids intercepting text fields. |
| LIST-01 | pass | — | Flat episode/subscription/view lists use a multi-column `NSTableView` (`NativeEpisodeTable.swift`); sidebar uses a native outline/source list (`light/02`, `16`). |
| LIST-02 | pass | — | Column headings (`Episode`, `Podcast`, `Published`, `Duration`, `Status`, `Position`, `Played`) are concise title-case nouns without ending punctuation (`light/02`, `16`, `18`, `19`). |
| LIST-03 | N/O | — | `NativeEpisodeTable.swift` supports column resizing and sorting where applicable, but clicking column headers to sort/reverse and dragging column dividers were not driven in the tour. |
| LIST-04 | pass | — | Dense multi-column rows stay visually trackable with clear typography, secondary metadata, row padding, and `.byTruncatingMiddle` on narrow episode titles (`NativeEpisodeCell.swift:512`, `light/n02-view.png`; see Preferences note on prose titles). |
| LIST-05 | N/O | — | `WindowRestoration.swift` persists `collapsedSidebarSections`, but clicking disclosure triangles, Option-click descendant expansion, and cross-session survival were not exercised at runtime. |
| LIST-06 | pass | — | Sidebar and episode table keep active selection clearly highlighted (`02`, `03`, `16`, `40`, `n03`), and option lists/popovers mark active choices with checkmarks (`25b-playlist-chooser.png`, `27-settings-playback.png`). |
| LIST-07 | pass | — | Clicking an episode row focuses the table, single click selects and opens Inspector (`03`, `n03`), Down Arrow advances selection (`09-arrow`, `n08-arrow`, `dark/n08-arrow`), and `NSTableView` type-select is enabled (`NativeEpisodeTable.swift`). |
| MENU-01 | pass | — | `menus.txt` follows exact macOS order: `PodList · File · Edit · View · Go · Episode · Playlist · Controls · Window · Help` (`Format` omitted appropriately). |
| MENU-02 | pass | — | Every toolbar, playback-bar, Inspector, and context-menu command (`Play`, `Skip`, `Speed`, `Sleep Timer`, `Star`, `Add to Playlist`, `Remove from Playlist`, `Rewind to Here…`, `Show Inspector`, `Undo/Redo`, `Text Size`) is present in `menus.txt`. |
| MENU-03 | pass | — | Unavailable commands stay visible and dimmed (`menus.txt` enabled/disabled flags); toggles reflect state via checkmarks or dynamic titles (`Show/Hide Sidebar`, `Show/Hide Episode Inspector`, `Play/Pause`). |
| MENU-04 | pass | — | Menu items use concise title-case verb phrases with trailing `…` when more input is required (`Settings…`, `New Playlist…`, `Add Podcasts…`, `Import OPML…`, `Rewind to Here…`). |
| MENU-05 | pass | — | `menus.txt` uses at most one submenu level, with consistent sparse macOS 27 icons and no checkmark/label collisions. |
| MENU-06 | pass | — | Modifier alternates (`Option` alternates in `File`/`Window`/`PodList`) use a single modifier and preserve discoverable routes (`menus.txt`). |
| PTR-01 | pass | — | `EpisodeTableContextMenu.swift` builds context-specific menus for Episodes, Playlist Entries, Subscriptions, and Views, omitting irrelevant actions. |
| PTR-02 | pass | — | Context menus stay concise (~3 grouped sections) without displayed keyboard shortcuts (`EpisodeTableContextMenu.swift`). |
| PTR-03 | N/O | — | Code sets `NSCursor.pointingHand` on podcast links (`MacTextSize.swift:115`) and relies on AppKit cursors elsewhere, but cursor shapes are not visible in screenshots. |
| PTR-04 | pass | — | Icon-only toolbar, player, and stepper buttons carry concise action-specific `.help(...)` tooltips (< 60 chars) and hover steppers (`25a-speed.png`, `25a-timer.png`) have keyboard/menu routes. |
| PTR-05 | N/O | — | Secondary-clicking an unselected row (`NativeEpisodeTable.swift` `clickedRow`) was not captured at runtime to verify outline and selection preservation. |
| RESP-01 | fail | **major** | All 14/14 timed 5/5 p75s in `timings.csv` exceed 200 ms (Light **264.8–1,588.6 ms**; Dark **751.5–1,455.9 ms**), and 6/14 exceed 1,000 ms without a busy indicator (debug build, 4-CPU `VirtualMac2,1` VM under variable host contention). |
| RESP-02 | N/O | — | No 120 fps keystroke latency recording or Instruments drag/resize hitch measurement (< 5 ms/s) exists in the evidence pack. |
| SET-01 | pass | — | App-wide preferences live in Settings (`27–32`: Playback, Playlists, Appearance, Help, Server, Automation); per-playlist and per-subscription options stay near their objects (`16`, `23`). |
| SET-02 | pass | — | `Settings › Appearance` (`29-appearance.png`) offers `Match System` (default), `Light`, `Dark` without duplicating system accessibility or scroll settings (`MacTextSizeControl` explicitly notes sidebar follows macOS sidebar size). |
| SET-03 | pass | — | Settings window (`27–32`) keeps a non-customizable 6-pane toolbar with visible selection, resizes smoothly to each pane’s height (262–664 pt), and dims zoom/minimize controls (`27-settings-playback.txt`). |
| SET-04 | pass | — | Window title matches every active pane (`Playback`, `Playlists`, `Appearance`, `Help`, `Server`, `Automation` in `27–32`), and native SwiftUI `Settings { TabView }` restores the last pane (`LibrarySettingsScreens.swift`). |
| SET-05 | pass | — | Ordinary Settings controls apply live with no `Save`/`Apply`/`OK` button (`27–32`, `LibrarySettingsScreens.swift`). |
| SET-06 | pass | — | Fixed-size Settings window disables zoom (`27-settings-playback.txt`), and native `Settings` scene stays closed on relaunch (`WindowRestoration.swift` excludes Settings). |
| SIDE-01 | pass | — | Leading edge-to-edge navigation sidebar visible by default across wide and tiled captures (`01`, `02`, `t02`, `dark/02`). |
| SIDE-02 | pass | — | Sidebar depth is strictly 2 levels (section headers `Library`, `Views`, `Playlists` + flat items; `01-subscriptions.png`, `02-new-this-week.png`). |
| SIDE-03 | pass | — | Hidden sidebar (and Inspector) have multiple routes back: visible toolbar button (`library.sidebar`), `View › Show Sidebar` (`⌃⌘S`), and `View › Show Episode Inspector` (`⌥⌘I`) (`menus.txt`, `n04-toggle.png`). |
| SIDE-04 | pass | — | Sidebar persistently highlights the active destination (`01–19`, `n01–n10`), and episode table persistently highlights the inspected row (`03`, `09`, `40`, `n03`). |
| SIDE-05 | pass | — | Native 1 pt split dividers remain crisp and visible at pane boundaries across wide, tiled, and minimum widths (`02`, `03`, `t02`, `n03`). |
| SIDE-06 | N/O | — | Bottom-edge reachability verified (`light/n05-away.txt`: `sidebar.Search` clears player by 10 pt), and code notes sidebar follows system sidebar size, but switching macOS Sidebar Icon Size (Small/Medium/Large) was not captured. |
| START-01 | pass | — | Opening state (`01-subscriptions.png`, `n01-start.png`) presents usable Library content immediately with non-blocking local loading (`StoreEpisodeRows.swift`). |
| START-02 | pass | — | Optional `Getting Started` window (`PodListMac.swift:162`, `menus.txt` Help menu) does not block launch and remains findable via Help. |
| START-03 | pass | — | `Settings › Help` (`30-help.png`), `PodList Help`, and contextual empty states teach PodList’s concepts concisely without intrusive popups. |
| START-04 | pass | — | App requests no unnecessary launch-time permissions; local Library works without network/account prompts (`PodListMac.swift`, `01-subscriptions.png`). |
| START-05 | N/O | — | No system privacy permission prompt is triggered in the tour or declared for macOS TCC resources in the frozen captures. |
| START-06 | pass | — | Local standalone Library operates fully without sign-in; server pairing (`31-server.png`) is strictly optional. |
| START-07 | N/A | — | App offers optional self-hosted server pairing, not in-app account registration/creation. |
| SYS-01 | N/O | — | `PodListAutomation` and `AppIntents.swift` define Shortcuts actions and `32-automation.png` documents Automation (MCP off by default), but Shortcuts listing/execution was not tested at runtime. |
| SYS-02 | N/O | — | `PodListMac.swift:189–215` registers `addToPodList` as an `NSServices` provider, but cross-app Service invocation was not captured. |
| SYS-03 | N/O | — | `PodListMac.swift:127–135` handles `podlist://` deep links and `Copy Link` exists in menus, but external URL launch was not exercised in the tour. |
| SYS-04 | N/O | — | System Share (`ShareLink` / `NSSharingServicePicker`) exists in Inspector/menus, but the sharing sheet was not opened in captures. |
| SYS-05 | N/O | — | `PodListMac.swift:31–46` wires CoreSpotlight indexing, intentionally release-only per owner decision and inactive in the debug tour build. |
| SYS-06 | N/O | — | `PodListMac.swift:84–106` handles Share extension handoff (`podlist://add-podcast?url=…`), but cross-app handoff was not captured. |
| SYS-07 | N/O | — | Dock icon tile / minimized window live preview was not captured in the tour screenshots. |
| TEXT-01 | N/O | — | Standard AppKit/SwiftUI text inputs inherit Cocoa bindings, but `⌃A/E/K/Y/T`, `⌥`-arrow, and `DefaultKeyBinding.dict` were not exercised at runtime. |
| TEXT-02 | N/O | — | `menus.txt` exposes Spelling, Substitutions, Transformations, and Speech, but `mac-checklist.md` notes menu presence alone is insufficient and runtime text-assistance execution was not captured. |
| TOOL-01 | pass | — | Leading sidebar/back + title/subtitle, central/grouped Playlist controls, and persistent trailing search + Inspector toggle follow HIG toolbar zones (`02`, `16`, `23`). |
| TOOL-02 | pass | — | Default 1,180 pt width avoids overflow (`02`, `16`); at 760 pt (`m11-playlist.png`, `n02-view.png`) Playlist sections adapt cleanly below the toolbar while trailing essentials remain reachable. |
| TOOL-03 | pass | — | Toolbar groups stay within ≤ 3 functional groups with clear separation between text/segmented controls and symbol buttons (`02`, `16`, `23`). |
| TOOL-04 | pass | — | Common actions use borderless standard SF Symbols (`sidebar.left`, `sidebar.right`, `chevron.left`, `ellipsis.circle`) with restrained emphasis (`02`, `16`, `23`). |
| TOOL-05 | pass | — | Window-frame actions use native toolbar items; checkboxes, pickers, steppers, and links remain in the window body (`02`, `16`, `27–32`). |
| TOOL-06 | fail | **major** | `View` menu (`menus.txt`) omits `Show/Hide Toolbar` (`⌥⌘T`), `Customize Toolbar…`, and icon+text toolbar modes (owner-retained non-customizable toolbar). |
| TYPE-01 | pass | — | Interface text uses SF Pro at macOS text-style sizes (13 pt body, 11–12 pt metadata/subtitles, 15–17 pt titles; ≥ 10 pt minimum across all inspected PNGs). |
| TYPE-02 | pass | — | Legible Regular–Bold weights in SF Pro only; no thin/ultralight UI text or mixed ad-hoc fonts (`01–32`, `dark/*`). |
| TYPE-03 | pass | — | System font used for all body and caption text; `MacTextSizePreference` (`MacTextSize.swift`) supports 100–200% content enlargement cleanly. |
| TYPE-04 | fail | **major** | Custom plain text buttons measure **18.5 pt** tall in XCUI trees (< 20 pt Mac minimum hit target): `Open Active Playlist` (`120.5 × 18.5`), `Show/Hide Description` (`106.5/101.0 × 18.5`), Playlist chooser rows `Default`/`Commute`/`Workshop` (`525.5 × 18.5` with 14 pt vertical gaps in `light/25b-playlist-chooser.txt`), and sidebar `+ New View…`/`+ New Playlist…`/`+ Add Podcasts…` (`h = 18.5`). |
| TYPE-05 | fail | **major** | At 760 × 552 pt (`light/m17-details.png`, `dark/m17-details.png`), multiline `Show Notes` in `Now Playing › Details` fails to wrap and clips to 1 line despite ~190 pt of empty space below (`NowPlayingDetails.swift:109` missing `.fixedSize(horizontal: false, vertical: true)` inside `NSHostingView`). |
| TYPE-06 | pass | — | Reading text in Podcast Show Description (`light/24-description.png`), Now Playing Show Notes at wide width (`light/26-details.png`), and Settings help keeps comfortable ~55–80 char measure, ≥ 120% leading (`lineSpacing(3)`), and clean paragraph spacing. |
| TYPE-07 | pass | — | No full-line all-caps passages, no simultaneous bold+italic, and underlines appear only on hovered links (`MacTextSize.swift:110`). |
| TYPE-08 | pass | — | Audited all 178 XCUI trees and `menus.txt`: zero ASCII `...`, `'`, `"`, or `--` in app-owned copy; proper `…` and curly apostrophes (`’`) used consistently. |
| VIEW-01 | pass | — | `View` menu (`menus.txt`) exposes `Show/Hide Sidebar` (`⌃⌘S`), `Show/Hide Episode Inspector` (`⌥⌘I`), `Bigger`/`Smaller`/`Actual Size`, and `Enter Full Screen` (`⌃⌘F`). |
| VIEW-02 | pass | — | `Show/Hide` titles reflect current visibility (`menus.txt`, `MacWindow.swift`); appearance/view items reside in `View` and window management in `Window`. |
| WIN-01 | pass | — | Main window provides standard working macOS traffic-light close, minimize, and zoom/full-screen controls (`01`, `02`, `27`, `measurements.csv`). |
| WIN-02 | N/O | — | No capture shows the main window inactive behind another app or main-but-not-key behind Settings (Settings captures crop to the Settings window alone). |
| WIN-03 | fail | **major** | Minimum-width `Now Playing › Details` clips essential Show Notes to 1 line (`light/m17-details.png`, `dark/m17-details.png`), and at opening width (`light/25-player.png`, `dark/25-player.png`) `NowPlayingSurface` (`topMargin: 8`) slices the `"Views"` sidebar header directly beneath the window traffic lights. |
| WIN-04 | pass | — | Window titles concisely identify the active view (`Subscriptions`, `New this week`, `Commute`, `Search`, `Playback`, etc.) rather than repeating `"PodList"` (`01–32`). |
| WIN-05 | pass | — | All 4 macOS 27 playback-bar conditions hold: contains only playback controls & now-playing info (`02`, `25`); every control exists in `Controls` menu (`menus.txt`); playback errors surface in toolbar subtitle `"Playback stopped"` + `Retry Playback`; last sidebar row (`sidebar.Search` ends `y = 634.0` vs. player `y = 644.0` in `light/n05-away.txt`) and episode rows scroll clear of it. |
| WIN-06 | N/O | — | `View › Enter Full Screen` (`⌃⌘F`) is present in `menus.txt`, but full-screen entry/exit and Dock reveal were not captured at runtime. |
| WIN-07 | pass | — | `File › New Window` (`⌘N`) and `Open in New Window` routes support multi-window comparison (`PodListMac.swift:109`, `LibraryCommands.swift`, `menus.txt`). |
| WIN-08 | pass | — | `WindowGroup("PodList", id: "library")` supports multiple simultaneous Library windows via `File › New Window` (`⌘N`), while secondary editing uses sheets (`21-new-playlist`) and Settings (`27–32`) without clobbering main context. |
| WIN-09 | N/O | — | Standard macOS titlebar/toolbar is used (`MacWindow.swift`), but window dragging, titlebar double-click action, and full-screen traffic-light clicking were not exercised at runtime. |
| WIN-10 | N/O | — | Discrete captures exist at 1,180, 960, and 760 pt (`01–32`, `t*`, `m*`, `n*`), but continuous live-resize frame cadence and edge/corner grab cursors were not recorded. |
| WMENU-01 | pass | — | `Window` menu (`menus.txt`) includes separate `Minimize` (`⌘M`), `Zoom`, tiling/move items, and `Bring All to Front`. |
| WMENU-02 | N/O | — | `Zoom` exists in `Window` (`menus.txt`), but runtime Zoom toggling between content-appropriate and user size was not captured. |
| WMENU-03 | pass | — | `menus.txt` lists open Library window cleanly in `Window` while keeping Settings/sheets out of the document list. |

---

## 4. Category Scores (Overall Scored Last)

### Platform Fit Signal Breakdown (Mac, macOS 27.2 Current Build)

- **Looks (8.2):** Edge-to-edge macOS 27 sidebar (`L1`), native toolbar chrome & symbol weight (`L2`, `L6`), crisp 1 pt split dividers & native `NSTableView` (`L3`, `L5`), native 6-pane Settings window (`L7`), macOS 27 floating playback bar (`L10`), SF Pro text scale (`L4`). Minor blemishes: `NowPlayingSurface` `topMargin: 8` slicing `"Views"` under traffic lights (`25-player.png`), `PairingCodeField` missing bezel (`31-server.png`), square Show Borders box inside circular transport buttons (`borders-*/03`), and Dark Settings accent contrast (`27`, `31`).
- **Behaves (8.6):** Complete 10-menu bar in standard order with every command reachable (`B1`, `B2`), live-applying Settings at `⌘,` (`B3`), multi-step Undo/Redo with preserved query & focus (`B5`), multi-window `WindowGroup` (`B4`), `NSTableView` keyboard selection/arrow navigation (`B6`), context menus (`B7`), drag-and-drop with Option copy (`B8`), App Intents / Services / `podlist://` / OPML integration (`B10`). Deducted for `TOOL-06` (owner-retained non-customizable toolbar), `WIN-03` (`m17-details` clipping & `25-player` top slice), and unverified runtime latency/integration gaps.
- **Uncapped Platform fit:** `(8.2 + 2 × 8.6) / 3 = 8.47` (**8.5**); **capped at 6.9** by `WIN-03` (major) and owner-retained `TOOL-06` (major).

### Ten-Category Rubric Table

| Category | Score | Uncapped / Cap | Evidence, Anchors & Principles |
|---|---:|---|---|
| **1. Typography** | **6.9** | Uncapped 8.1 · **capped 6.9** (`TYPE-05` major) | **Evidence:** Crisp SF Pro macOS hierarchy across `02-new-this-week`, `16-playlist`, `23-podcast`, `27–32`, clean `TYPE-08` typographic punctuation (`…`, `’`) across all 178 trees, comfortable reading measure in `24-description`/`26-details`. Capped because `NowPlayingDetails.swift:109` clips multiline Show Notes to 1 line at 760 pt (`light/m17-details.png`, `dark/m17-details.png`). **Anchor:** Top of Competent (Strong uncapped). **Principles:** `hierarchy`, `adaptability`, `craft`. |
| **2. Hierarchy** | **8.3** | Uncapped (no cap) | **Evidence:** Strong squint-test structure across 1,180 / 960 / 760 pt: edge-to-edge sidebar → episode list → trailing Inspector; quiet 32 pt status strip; single trailing prominent button in sheets (`21-new-playlist`); bottom floating player never crowds main reading column (`02`, `16`, `25`). Held below Exemplary by `25-player.png` `topMargin: 8` revealing sliced `"Views"` header under traffic lights and slight toolbar density on Playlist screens. **Anchor:** Strong. **Principles:** `content-first`, `hierarchy`. |
| **3. Spacing & density** | **6.9** | Uncapped 8.0 · **capped 6.9** (`TYPE-04` major) | **Evidence:** Calm, sovereign rhythm at 1,180, 960, and 760 pt; shared alignment lines across sidebar/list/Inspector and balanced Settings forms (`27–32`); verified 10 pt bottom player clearance (`n05-away.txt`). Capped because custom plain text buttons (`Open Active Playlist`, `Show/Hide Description`, Playlist chooser rows in `25b-playlist-chooser.txt`, sidebar `+ New …`) have **18.5 pt** hit heights (< 20 pt Mac minimum). **Anchor:** Top of Competent (Strong uncapped). **Principles:** `craft`, `accessibility`, `conventions`. |
| **4. Color & contrast** | **6.9** | Uncapped 8.4 Light / 7.2 Dark · **capped 6.9** (`APPEAR-04` major) | **Evidence:** App-owned text passes strongly in both themes: Light secondary `5.38–6.29:1`, Dark secondary `5.46–6.05:1` (including player bar over scrolled rows in `24-description`), brand accent text `6.31–7.66:1`, selected rows `9.17–9.96:1`, restrained semantic palette. Capped by Dark Settings selected pane label at **1.71–1.73:1** (`dark/27`, `dark/31`, below 2.5:1 floor; owner-retained `#3652D0`) and Light `.navigationSubtitle` at **3.95:1** (`light/02`); plus minor `APPEAR-10`/`APPEAR-11`. **Anchor:** Top of Competent. **Principles:** `accessibility`, `color-restraint`. |
| **5. Iconography** | **8.5** | Uncapped (no cap) | **Evidence:** Consistent SF Symbols at matched optical weight and scale across sidebar, toolbar, playback bar, Now Playing, Inspector, and Settings (`02`, `16`, `25`, `27`, `menus.txt`), with meaningful AX labels (`AX-01`) and concise tooltips (`PTR-04`). Minor polish deduction for Show Borders square box drawn inside circular transport buttons (`borders-*/03`). **Anchor:** Upper Strong. **Principles:** `conventions`, `craft`, `plain-language`. |
| **6. Consistency & polish** | **7.8 (stability 7.8 Light · 7.8 Dark)** | Uncapped (stability band Strong; no cap) | **Evidence:** **Stability sub-score 7.8 Light · 7.8 Dark** — all 7 `FLOW-01`–`07` checks pass in both appearances with **0.0 pt** core shift and preserved `"Inflation"` query/focus during delayed Undo (`42` → `44`), plus clean narrow-window pane swapping (`n01–n10`). Held in Strong (below Exemplary) by the 3 cross-screen inventory mismatches (`m12-entry` Timeline Inspector empty state, unframed `PairingCodeField`, `18.5 pt` plain buttons) and Show Borders circular transport boxes (`borders-*/03`). **Anchor:** Strong. **Principles:** `stability`, `craft`, `conventions`. |
| **7. Clarity** | **7.9** | Uncapped (no cap) | **Evidence:** Specific action verbs, self-evident domain vocabulary (`Views`, `Entries`, `Listening Timeline`, `Rewind to Here…`), clear empty states (`11-empty`, `13-library-search`), visible sync/undo state (`Up to date`, `Undone: Remove from Playlist`), and concise Settings helpers (`27–32`). Held back slightly by the contradictory `"Select an Episode"` Inspector on a selected `Listening Timeline` row (`m12-entry.png`) and invisible `PairingCodeField` (`31-server.png`). **Anchor:** Strong. **Principles:** `plain-language`, `feedback`, `discoverable-commands`. |
| **8. Platform fit** | **6.9** | Looks 8.2 · Behaves 8.6 (uncapped 8.5) · **capped 6.9** (`WIN-03` & owner-retained `TOOL-06` majors) | **Evidence:** Deeply Mac-native architecture: full 10-menu bar (`menus.txt`), native AppKit `NSTableView`, live 6-pane Settings at `⌘,`, multi-window `WindowGroup`, native edge-to-edge macOS 27 sidebar and bottom playback bar (`WIN-05` passes). Capped by `WIN-03` (`m17-details` Show Notes clipping & `25-player` `topMargin: 8` slicing `"Views"`) and owner-retained `TOOL-06` (non-customizable toolbar). **Anchor:** Top of Competent (Strong uncapped). **Principles:** `conventions`, `discoverable-commands`, `adaptability`. |
| **9. Interaction & feedback** | **6.4** | Uncapped 8.3 · **capped 6.9** (`RESP-01` major); placed at 6.4 | **Evidence:** Strong keyboard, menu, Undo/Redo (`40–45b`), non-modal recovery, and `AX-01` coverage, but **all 14/14 timed 5/5 p75s** exceed 200 ms (Light **264.8–1,588.6 ms**; Dark **751.5–1,455.9 ms**) with 6/14 past 1,000 ms and no busy indicator (`timings.csv`). Even accounting for debug-build and 4-CPU VM contention caveats, multi-hundred-millisecond input-to-selection and frame delays place Interaction & feedback in mid-Competent as the lowest-scoring category. **Anchor:** Competent. **Principles:** `feedback`, `keyboard-efficiency`, `forgiveness`. |
| **10. Overall** | **7.4** | Respects `6.4 + 2.0 = 8.4` ceiling | **Evidence:** PodList genuinely serves its primary listening and library-management task and looks/behaves like a serious, calm native Mac app on macOS 27.2 — with exemplary flow stability (`0.0 pt` shift on delayed Undo), complete menus, and clean `AX-01` accessibility. Held in mid-Strong (well below Exemplary) primarily by **`RESP-01` responsiveness** (lowest category, 6.4), alongside concrete fixable caps in minimum-width `Show Notes` clipping (`TYPE-05`/`WIN-03`), `18.5 pt` custom text buttons (`TYPE-04`), and owner-retained `APPEAR-04`/`TOOL-06` caps. **Anchor:** Strong. |

### Separation of Observed Behavior, Implementation Risks & Preferences

- **Observed behavior (scored above):**
  - 14/14 `RESP-01` p75 latency overruns (`timings.csv`, debug build / 4-CPU VM).
  - `m17-details.png` 1-line Show Notes clipping (`TYPE-05`, `WIN-03`) and `25-player.png` `topMargin: 8` slicing `"Views"` under traffic lights (`WIN-03`).
  - `18.5 pt` custom text buttons (`TYPE-04`: `Open Active Playlist`, `Show/Hide Description`, Playlist chooser rows `25b`, sidebar `+ New …`).
  - Dark Settings selected pane label at `1.71–1.73:1` (owner-retained) and Light `.navigationSubtitle` at `3.95:1` (`APPEAR-04`).
  - Non-customizable toolbar lacking `⌥⌘T` / `Customize Toolbar…` (`TOOL-06`, owner-retained).
  - Borderless/promptless `PairingCodeField` (`31-server.png`, `borders-light/29-settings-server.png`) and square Show Borders box inside circular transport buttons (`borders-*/03`) (`APPEAR-10`).
  - `Listening Timeline` click opening empty `"Select an Episode"` Inspector at 760 pt (`m12-entry.png`, `APPEAR-11`).
- **Implementation risks (from frozen code; not directly captured at runtime, so not failed):**
  - `MacAppearanceController.update()` (`MacAppearance.swift:302–306`) pins `NSAppearance(named: .aqua)` / `.darkAqua` when the user chooses explicit `Light` or `Dark` in Settings, bypassing `NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast` (which only applies automatically under `"System"`/`nil`). If Increase Contrast is turned on alongside an explicit Light/Dark override, `APPEAR-03` could regress.
  - `light/t06-return.png` stayed on `Subscriptions` in the tiled tour run (test-driver timing/click fragility on sidebar navigation at 960 pt).
- **Preferences & stylistic tensions (not scored as defects):**
  - `NativeEpisodeCell.swift:512` uses `.byTruncatingMiddle` on narrow episode titles (`"Inflation, expl…h sandwiches"` in `light/n02-view.png`). This satisfies `LIST-04`’s narrow-name rule, though [`rubric.md § 1`](/Users/sarvagnan/Documents/UI_Guidelines/guidelines/rubric.md#1-typography) prefers tail ellipsis for prose titles and middle ellipsis for filenames/paths; changing it is optional taste.
  - Owner-retained brand accent in Dark Settings (`APPEAR-04`), non-customizable toolbar (`TOOL-06`), and glass/bottom-player layout are recorded with their caps intact and are not challenged.

---

## 5. Next Step — Priority Diagnosis & Minimal Candidates (Steps 4–5)

### Priority Target (Selected Strictly in `CRITIQUE.md` Step 4 Order)

1. Checklist blockers: **0** (none).
2. Major failure in the lowest-scoring category (skipping owner-retained decisions): **`RESP-01`** in **Interaction & feedback (6.4)** — **selected as the single priority target**.

- **Anti-pattern / nearest contrast:** *Sluggish discrete response / main-thread stall on navigation & presentation* ([`anti-patterns.md`](/Users/sarvagnan/Documents/UI_Guidelines/guidelines/anti-patterns.md); [`contrasts.md`](/Users/sarvagnan/Documents/UI_Guidelines/examples/contrasts.md) Interaction & feedback — instant selection & sheet response in Things 3 and BBEdit vs. delayed UI handoff).
- **Root cause:** Compounded **measurement-environment overhead** (SwiftPM debug build + contended 4-CPU `VirtualMac2,1` VM) **and app-side main-thread / view-tree reconstruction work on discrete inputs**:
  1. `MacWindow.swift:396` attaches `.id(window.destination).id(podcastFeed)` to the main content group, forcing SwiftUI to tear down and rebuild `StoreEpisodeRows` + `NativeEpisodeTable` on every sidebar destination switch (`Sidebar → New this week`: **813.4 ms** Light / **1,067.4 ms** Dark).
  2. Phase telemetry in `light/timings.txt` & `dark/timings.txt` shows `Input → selection handled` alone consumes **141.8–193.3 ms** (Light) and **236.9–369.8 ms** (Dark), while `Inspector shell body → first frame` consumes **73.2–155.0 ms** (Light) and **332.7–528.5 ms** (Dark) — indicating heavy main-thread AppKit/SwiftUI layout or Dark-mode redraw work between click and first frame.
  3. `⇧⌘N → New Playlist sheet` takes **1,588.6 ms** (Light) / **1,455.9 ms** (Dark) to present its first frame even though the `Name` field already receives keyboard focus at **394.9 ms** / **834.1 ms**, pointing to heavyweight sheet-host invalidation or `TourWindowAppearance` / sheet animation wait before frame presentation.

### Minimal Candidate Changes (1–3)

#### Candidate 1 — Profile an Uncontended Release Build First to Isolate App Latency from Debug/VM Noise
- **Element & change:** Run the existing `recordResponseTimings` suite on an uncontended **release** build (bare-metal Apple silicon Mac, plus Instruments Time Profiler & SwiftUI View Body Updates / Cause & Effect Graph) and log phase breakdowns for all 7 tasks before restructuring views.
- **Principle:** `feedback`, `craft` (evidence-led optimization).
- **Measurable outcome:** Establish true audience-hardware p75s for all 7 tasks and pinpoint the exact main-thread symbols accounting for > 50 ms in `Input → selection handled`, `body → first frame`, `Sidebar → New this week`, and `⇧⌘N`.
- **Tradeoffs:** Zero user-facing risk; adds one diagnostic pass before code changes.
- **Affected categories:** Interaction & feedback (diagnostic prerequisite to lift `RESP-01` cap from 6.4 → ~8.3 and Overall 7.4 → ~8.1).
- **Character preserved:** 100% — touches no visual or behavioral signature element.

#### Candidate 2 — Remove `.id(window.destination)` Full Subtree Teardown and Keep `NativeEpisodeTable` Warm
- **Element & change:** In [`MacWindow.swift:390–397`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/apps/apple/Sources/PodListUI/MacWindow.swift#L390-L397), stop destroying and recreating the `NativeEpisodeTable` / `StoreEpisodeRows` subtree on every episode-list destination switch (`.view`, `.search`, `.playlist`); instead, swap the row-source input in place on the mounted `NSTableView`, and narrow `@Observable` reads in `EpisodeInspector` and `PlaylistSheetHost` so row clicks and `⇧⌘N` do not re-evaluate unrelated window chrome.
- **Principle:** `feedback`, `stability`, `keyboard-efficiency`.
- **Measurable outcome:** Bring `Sidebar → New this week`, `Select Episode → Inspector` (open & stays open), `⇧⌘N → New Playlist sheet`, `⌘, → Settings`, and `rice` filter p75s to **≤ 200 ms** on representative hardware while preserving `0.0 pt` `FLOW-01` stability.
- **Tradeoffs:** Reusing `NSTableView` across destinations requires careful state reset for scroll position, selection, and column configuration (`WindowRestoration.swift`) so stale rows from a previous destination never flash (`APPEAR-11`).
- **Affected categories:** **Improves** Interaction & feedback (`RESP-01` cap removed: 6.4 → 8.0+) and Overall (7.4 → 8.0+); **watch for regression** in Consistency & polish (`APPEAR-11`, `FLOW-01`).
- **Character preserved:** Preserves all 5 signature elements (edge-to-edge sidebar, multi-column `NSTableView`, trailing Inspector, 32 pt status row, bottom player).

#### Candidate 3 — Immediate Shell Presentation Within 200 ms + Local Busy Indicator by 1 s
- **Element & change:** For any navigation or sheet transition backed by an asynchronous SQLite query or sheet setup that can exceed 200 ms under load, present the destination header/empty table shell or sheet frame synchronously within one display frame, and surface a subtle local `ProgressView` inside the reserved 32 pt status strip if hydration exceeds 1,000 ms.
- **Principle:** `feedback`, `stability`.
- **Measurable outcome:** Guarantees visible acknowledgment ≤ 200 ms and explicit busy feedback by 1,000 ms even under heavy CPU load (`RESP-01`), with 0.0 pt layout shift (`FLOW-01`).
- **Tradeoffs:** Brief empty/loading shell can look like flicker if it flashes for < 150 ms; delay the spinner until ~300–500 ms so fast loads stay visually calm (`APPEAR-11`).
- **Affected categories:** **Improves** Interaction & feedback (`RESP-01`); **watch for regression** in Consistency & polish (`APPEAR-11`).
- **Character preserved:** Uses the existing reserved 32 pt status row without adding overlays or banners.

### Reasons to Leave the Current Design As It Is

- **No visual or architectural redesign is warranted.** PodList already adopts the right high-performance Mac primitives: a real AppKit `NSTableView` with manual cell layout (`NativeEpisodeCell`), off-main-actor `@concurrent` SQLite reads, a deferred 17 ms Inspector detail shell, and narrow `LibraryValue` observers.
- **Debug/VM confounding is substantial:** All 14 `RESP-01` failures came from a SwiftPM **debug** build inside a 4-CPU VM experiencing heavy host CPU contention (`evidence/README.md`). Aggressively rewriting SwiftUI state/view identity before verifying release-build timings on bare metal risks breaking the already-achieved **0.0 pt** flow stability (`FLOW-01`–`07`) and window state restoration (`WindowRestoration.swift`) to chase VM artifacts.

### Non-Priority Secondary Polish Items (Recorded Separately; Do Not Compete with Step 4)

Once `RESP-01` is resolved, five small, surgical, non-owner-conflicting fixes would remove all remaining non-owner checklist failures:
1. **`TYPE-05` / `WIN-03`:** Add `.fixedSize(horizontal: false, vertical: true)` to `Text(section.text)` in [`NowPlayingDetails.swift:109`](/Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-26/evidence/apps/apple/Sources/PodListUI/NowPlayingDetails.swift#L109) so Show Notes wraps cleanly at 760 pt (`m17-details.png`).
2. **`WIN-03`:** Increase `NowPlayingSurface` top inset above `topMargin: 8` (`NowPlayingSheet.swift`) so it clears the titlebar/traffic lights instead of slicing `"Views"` (`25-player.png`).
3. **`TYPE-04`:** Give custom plain accent buttons (`Open Active Playlist`, `Show/Hide Description`, Playlist chooser rows `25b`, sidebar `+ New …`) a `.frame(minHeight: 22)` hit region (≥ 20 pt) without enlarging their visible type.
4. **`APPEAR-10`:** Give `PairingCodeField` (`ConnectionViews.swift:6–15`) a standard `.textFieldStyle(.roundedBorder)` + prompt, and make `MacIconLabel` use `Circle()` shape on circular transport buttons under Show Borders (`borders-*/03`).
5. **`APPEAR-11`:** Return `false` from `supportsEpisodeInspector` (`MacWindow.swift:1487–1493`) when `playlistTab == .timeline` (or display the Timeline entry’s Episode) so clicking a Timeline row at 760 pt never opens an empty `"Select an Episode"` Inspector (`m12-entry.png`).
