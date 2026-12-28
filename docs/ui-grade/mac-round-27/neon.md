# PodList Mac App — Frozen Round 27 Independent UI Grade

**Reviewer:** Neon (independent review sub-agent)\
**Target:** PodList Mac app — frozen round 27 evidence (`podlist-grading/mac-round-27/evidence/`)\
**Guide:** Local `UI_Guidelines` (commit `0c0e8dd`), full audit through `CRITIQUE.md` step 5\
**Advance exposure disclosure:** None. Calibration on Things and BBEdit was completed strictly before opening any PodList screenshot, measurement, menu capture, or frozen source file. No other PodList grades, history, issue records, other reviewers, or live checkout app files were consulted.

---

## Calibration (Blind, Completed Before Opening Any PodList Evidence)

Scored across the seven visual categories in `guidelines/rubric.md` from the real 2× reference PNGs in `UI_Guidelines/examples/screenshots/`:

| Category | Things `02-project-headings.png` | BBEdit `30-settings-menus-and-shortcuts.png` |
|---|---:|---:|
| Typography | 9.2 | 6.4 |
| Hierarchy | 9.1 | 6.8 |
| Spacing & density | 9.2 | 6.6 |
| Color & contrast | 8.3 | 6.5 |
| Iconography & visual craft | 8.7 | 4.4 |
| Consistency & polish | 8.9 | 6.5 |
| Clarity & content | 8.7 | 7.3 |
| **Visual mean (7 categories)** | **8.87** | **6.36** |

**Comparison with `UI_Guidelines` calibration:**
- **Things `02-project-headings.png`:** Visual mean **8.87** vs. guide `Sol` 8.64 / `Opus` 8.64 (**+0.23**). Tight alignment; slightly higher credit on typographic rhythm and spacing, tempered on muted secondary contrast (`8.3`).
- **BBEdit `30-settings-menus-and-shortcuts.png`:** Visual mean **6.36** vs. guide `Opus` 6.73 / `Sol` 7.81 (**−0.37** vs. Opus, **−1.45** vs. Sol). Tight alignment with Opus, penalizing dated low-resolution Settings sidebar icons (`4.4`) and dense cramped disclosure list spacing (`6.6`) while crediting clarity (`7.3`).
- **Anchor calibration check:** Also visually inspected four macOS 27 Apple reference PNGs (`apple-reference/23-podcasts-show-playing-scrolled.png`, `30-podcasts-show-playing-scrolled-dark.png`, `34-podcasts-settings-dark.png`, `12-font-book-show-borders.png`) to anchor macOS 27 edge-to-edge sidebars, floating playback bars, Dark Settings accent contrast, and Show Borders expectations.

### Frozen Evidence Examined
- **Real PodList PNGs visually inspected:** **71** real captures (out of 178 screen pairs across the bundle):
  - Light regular (**36**): `01-subscriptions`, `02-new-this-week`, `03-episode-inspector`, `04-hidden`, `06-return`, `07-reselect`, `09-arrow`, `11-empty`, `13-library-search`, `14-starred`, `15-views`, `16-playlist`, `17-entry`, `18-history`, `19-timeline`, `20-commute`, `21-new-playlist`, `23-podcast`, `24-description`, `25-player`, `25a-speed`, `25a-timer`, `25b-playlist-chooser`, `26-details`, `27-settings-playback`, `28-settings-playlists`, `29-appearance`, `30-help`, `31-server`, `32-automation`, `40-selected`, `41-removed`, `42-pending-query`, `44-delayed-entry-undo`, `45-revealed`, `46b-selected-podcast`.
  - Light tiled `960 × 1080 pt` (**6**): `t02-view`, `t03-click`, `t07-reselect`, `t09-filter`, `t11-playlist`, `t16-player`.
  - Light minimum `760 × 552 pt` (**8**): `m02-view`, `m02b-compact-filter`, `m02c-compact-clear`, `m03-click`, `m09-filter`, `m11-playlist`, `m16-player`, `m17-details`.
  - Dark regular (**11**): `02-new-this-week`, `03-episode-inspector`, `23-podcast`, `25-player`, `27-settings-playback`, `28-settings-playlists`, `29-appearance`, `30-help`, `31-server`, `32-automation`, `44-delayed-entry-undo`.
  - Dark minimum `760 × 552 pt` (**3**): `m02b-compact-filter`, `m16-player`, `m17-details`.
  - Show Borders Light (**3**): `borders-light/03-episode-inspector`, `13-new-playlist`, `27-settings-playback`.
  - Show Borders Dark (**4**): `borders-dark/03-episode-inspector`, `13-new-playlist`, `27-settings-playback`, `29-settings-server`.
- **Accessibility trees examined:** All **178** trees analyzed programmatically via `measurements.csv` (23,337 lines) and `anchors.csv` (2,864 rows), plus direct reads of `light/m02b-compact-filter.txt`, `dark/m02b-compact-filter.txt`, and focus state attachments.
- **Additional frozen artifacts:** `README.md`, `screens.csv`, `menus.txt`, `timings.csv`, `light/timings.txt`, `dark/timings.txt`, `xcuitest-results.txt`, `drivers/PodListUITour.swift`, direct pixel-sampled WCAG 2.1 contrast measurements on real PNGs, and frozen Swift sources under `evidence/apps/apple/` (`PodListMac`, `PodListUI`, `PodListShare`, `MacAssets.xcassets`, `Package.swift`).

---

## Frame

- **Primary task:** Browse and filter podcast Episodes across Saved Views, Playlists, and Subscriptions, inspect Episode details, manage Playlists with undoable edits, and control playback from one calm Mac library window.
- **Target platform:** Mac app (native SwiftUI + AppKit hybrid: `NSTableView` for Episode lists, `NSOutlineView` sidebar, `NSScrollView`/`NSHostingView` for Now Playing details, SwiftUI toolbar/Settings/Inspector/sheets).
- **Era:** Running **macOS 27.2** (Build 26B123) in a clean Tart VM (`VirtualMac2,1`, 4 CPUs, 8 GiB RAM); Xcode 27.2 SDK, SwiftPM debug build with `PODLIST_UI_TOUR` flag (**current build**, no compatibility opt-out). Captured in **Light**, **Dark**, **Show Borders Light**, and **Show Borders Dark**; **Increase Contrast** and **Reduce Transparency** were not captured (supported in code).
- **Posture:** *Sovereign* (primary library and playback workspace, kept open across a listening session, with a modeless `Add Podcasts` panel and standard `Settings` window).
- **Audience:** Perpetual intermediate to power podcast listeners (structured Saved Views, ordered Playlists with History/Timeline, per-subscription playback overrides, keyboard-driven navigation, optional CLI/MCP automation).
- **Nearest exemplar:** **Things** (calm, structured personal library with clear hierarchy, generous whitespace, and focused utility) paired with **Apple Podcasts on macOS 27** for native three-pane/playback-bar chrome and **BBEdit** for principled live-applying Settings panes and keyboard/automation depth.
- **Character (signature elements):**
  1. Calm three-column macOS 27 library layout (edge-to-edge leading sidebar, crisp inset `NSTableView` Episode list, opt-in trailing Episode Inspector) — *owner-fixed*.
  2. Floating bottom Liquid Glass (and opaque fallback) playback bar that expands smoothly into an in-window Now Playing overlay — *owner-fixed*.
  3. Brand cobalt accent under Multicolor (including Dark Settings pane accent) paired with restrained neutral chrome and colored monogram podcast artwork — *owner-fixed*.
  4. Reserved 24 pt inline status row carrying screen-scoped Undo/Redo and `Show Restored Entries` with zero layout shift — *owner-fixed*.
  5. Direct, non-modal safety patterns: two-click armed `Unsubscribe`, in-place Playlist deletion with `Restore`/`Close`, and selected-row `Rewind to Here…` — *owner-fixed*.
- **Owner decisions preserved (scored and capped per guide, never proposed for reversal):** Native non-customizable toolbar with grouped Playlist controls; leading sidebar; trailing Inspector; status row with screen-scoped Undo; bottom glass/opaque player; current terminology (`Episodes`, `Playlists`, `Views`, `Subscriptions`, `Entries`, `Timeline`); narrow windows swap panes rather than crushing three columns; explicit row clicks, reselection, and arrow-key selection open Inspector while returning to a list respects user-hidden Inspector; Undo preserves subsequent navigation and filter changes; brand accent under Multicolor including Dark Settings accent; System/Light/Dark appearance choices; glass treatments; two-click Unsubscribe; in-place Playlist deletion with Restore and Close; selected-row Rewind to Here; no Mark All Played in Subscription Settings; release-only Spotlight & donations; MCP off by default.

---

## Flows

- **Tasks run:**
  1. Library browse & Inspector lifecycle (`01-subscriptions` → `02-new-this-week` → `03-episode-inspector` → `04-hidden` → `05-subscriptions` → `06-return` → `07-reselect` → `09-arrow` → `10-reopen`).
  2. Empty states, library search, Starred, All Views (`11-empty` → `13-library-search` → `14-starred` → `15-views`).
  3. Playlist management, History, Timeline, and New Playlist sheet (`16-playlist` → `17-entry` → `18-history` → `19-timeline` → `20-commute` → `21-new-playlist`).
  4. Podcast page & expandable description (`23-podcast` → `24-description`).
  5. Playback bar, Now Playing overlay, speed/sleep-timer popovers, Playlist chooser sheet, Show Notes details (`25-player` → `25a-speed` → `25a-timer` → `25b-playlist-chooser` → `26-details`).
  6. All 6 Settings panes (`27-settings-playback` through `32-automation`).
  7. Asynchronous delayed entry undo while typing a filter query (`40-selected` → `41-removed` → `42-pending-query` → `44-delayed-entry-undo` → `45-revealed` → `45b-revealed` → `46b-selected-podcast`).
  8. Responsive narrow-width flows: tiled half-display (`t02`–`t17`) and minimum window size (`m02`–`m17`, including `m02b-compact-filter` and `m02c-compact-clear`).
- **Widths tested:** Typical opening `1180 × 760 pt`, tiled half-display `960 × 1080 pt`, minimum `760 × 552 pt` (code minimum `760 × 500 pt`), plus pane-sized Settings `640 × 262–664 pt`.
- **Appearances tested:** Light and Dark (full 78-step paired strips each), plus Show Borders Light (11 screens) and Show Borders Dark (11 screens).
- **Timed runs & device:** 5/5 samples per step in both Light and Dark on `VirtualMac2,1` (4 CPUs, 8 GiB RAM), macOS 27.2 (26B123), SwiftPM **debug** build, local demo Library, under heavy variable host CPU contention (`testLight` took 1,732 s vs. `testDark` 654 s; `testLight` also timed out a 5 s predicate wait at `m02b-compact-filter`).
- **Artifacts:** `drivers/PodListUITour.swift`, `measurements.csv`, `anchors.csv`, `timings.csv`, `light/timings.txt`, `dark/timings.txt`, `xcuitest-results.txt`, and paired strips `light/`, `dark/`, `borders-light/`, `borders-dark/`.

### Flow & Responsiveness Measurements

- **FLOW-01 through FLOW-07:** **0 failures** in both Light and Dark.
  - Across the asynchronous delayed entry undo (`42-pending-query` → `44-delayed-entry-undo`, Light & Dark `anchors.csv`): `table` `dx=0.0, dy=0.0` (`y=273.0`), `scrollView (Episode Inspector)` `dx=0.0, dy=0.0` (`y=242.0`), `library.player` `dx=0.0, dy=0.0` (`y=852.0`), `toolbar` `dx=0.0, dy=0.0` (`y=190.0`), `library.search` `dx=0.0, dy=0.0` (`x=1323.5, y=207.0`), `library.status` `dx=-1.0, dy=0.0` (within 2 pt tolerance). Typed `"Inflation"` remained intact (`FLOW-03 pass`), and `Show Restored Entries` (`x=911.5, y=246.0, w=161.0, h=24.0`) + `Redo` fit completely inside the reserved status row (`FLOW-04 pass`).
  - All observed `|dx| > 2 pt` or `|dy| > 2 pt` anchor changes in `anchors.csv` were user-caused within 500 ms (e.g., `library.search` `dx=+15.0` at `42-pending-query` when typing revealed `library.clearSearch`; `dx=-48.0` on `01→02` / `05→06` / `15→16` when switching from Subscriptions to an Episode list that shows the 40 pt `Show Inspector` toolbar button; `library.status` `dy=-4.5` at `40→41` as the 15 pt status text swapped to a 24 pt Undo row inside the fixed 24 pt reserved slot while `table.y` held at `273.0` with `dy=0.0`).
- **Failures:**
  - **`[RESP-01]` (major)** — 6 of 7 timed actions exceed the 200 ms p75 limit in both Light and Dark (`timings.csv`, `light/timings.txt`, `dark/timings.txt`):
    - `Sidebar → New this week Episode list`: Light **860.7 ms** p75 (max 2,972.2 ms) · Dark **1,072.7 ms** p75 (max 2,950.6 ms — >1 s without a busy indicator).
    - `Select Episode → Episode Inspector (pane opens)`: Light **435.0 ms** p75 (max 1,646.3 ms; `input→handled` 197.5 ms, `body` 26.6 ms, `body→frame` 258.7 ms) · Dark **386.5 ms** p75 (max 480.6 ms; `input→handled` 156.5 ms, `body` 20.0 ms, `body→frame` 237.4 ms).
    - `Select Episode → Episode Inspector (pane stays open)`: Light **227.0 ms** p75 (max 426.9 ms) · Dark **293.2 ms** p75 (max 340.7 ms).
    - `Shift-Cmd-N → New Playlist sheet`: Light **828.3 ms** p75 (max 1,512.3 ms) · Dark **586.1 ms** p75 (max 1,076.6 ms).
    - `Cmd-, → Settings window`: Light **462.8 ms** p75 (max 10,972.7 ms) · Dark **293.1 ms** p75 (max 1,141.7 ms).
    - `Final e in rice → filtered Episode list`: Light **492.7 ms** p75 (max 1,294.4 ms) · Dark **284.3 ms** p75 (max 734.4 ms); plus `testLight` timed out a 5 s predicate wait at `m02b-compact-filter` (`xcuitest-results.txt`).
    - *(Pass: `Shift-Cmd-N → editable Name field owns keyboard focus`: Light **199.2 ms** p75, Dark **128.5 ms** p75.)*
  - **`[WIN-03]` (major, width transition)** — `m16-player` / `m17-details` (Light & Dark, `760 × 552 pt`): `nowPlaying.episodeTitle` (`y=216.25 pt` Light / `216.47 pt` Dark, `h=23.0 pt`) sits **10.5–10.75 pt above** the top of its `nowPlaying.details` scroll clip (`y=227.0 pt`), slicing off the top half of `"The long life of a shipping container"` beneath `Chapters | Details` (`measurements.csv` + `light/m16-player.png`, `dark/m16-player.png`, `light/m17-details.png`, `dark/m17-details.png`).

---

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Views / Search (`02`, `11`, `13`, `14`)** | Reserved 24 pt status row (`library.status`, top-leading under toolbar); quiet text (`Up to date`), secondary gray | Reserved status row inline (`FailureFeedback`: message + `Retry`), semantic red | None | Reserved status row inline (`Undo` / `Redo` + `Show Restored Entries` when filtered) | Centered `PodListEmptyState` (SF Symbol + title + guidance + `Clear Search` / `New View…`), secondary gray | None | Toolbar grouped `Play` / `Add to a Playlist` + inline row hover/visible icons; `Search` trailing | Inline view filter summary under status row (`Published in the last 7 days · Unplayed · Newest Published first`) |
| **Playlists (`16`–`20`, `40`–`45`)** | Reserved 24 pt status row (`library.status`), secondary gray | Reserved status row inline (`FailureFeedback`), semantic red | None (in-place deleted playlist banner offers `Restore` & `Close`) | Reserved status row inline (`Removed…` + `Undo` / `Redo` + `Show Restored Entries`) | Centered `PodListEmptyState` (icon + message + next step), secondary gray | None | Toolbar grouped `Play` / `Add` / `Playlist Settings…` + `Playlist \| History \| Timeline` segmented switch (toolbar at 1180 pt, sub-bar at 960/760 pt) | Timeline contextual help text & selected-row `Rewind to Here…` |
| **Subscriptions (`01`, `46b`)** | Reserved 24 pt status row (`library.status`), secondary gray | Reserved status row inline (`FailureFeedback`), semantic red | Two-click armed `Unsubscribe` button on Podcast page (no alert) | Reserved status row inline | Centered `PodListEmptyState` with `Add Podcasts…` | None | Toolbar `Add Podcasts…` (`+`) / `Refresh` + row click opens Podcast page | None |
| **Podcast Page (`23`, `24`)** | Reserved status row + `Subscribed` checkmark label | Inline header `FailureFeedback` (`Retry Reading Episodes`), semantic red | Two-click armed `Subscribed → Unsubscribe` (red text, resets on hover/focus leave) | Reserved status row inline | Centered `PodListEmptyState` (`No Episodes Yet` / `No Matching Episodes`) | None | Header action row (`Subscribed`, `Share`, `Copy Feed Address`, `Settings`, `Refresh`) + Episode row actions | Collapsible `Show Description` / `Hide Description` prose block |
| **Now Playing (`25`–`26`)** | Immediate transport/pill update (`1×`, `Off`, `2 next`) | Toolbar subtitle `Playback stopped` + `Controls › Retry Playback` | `PlayingQuestionPanel` (`NSAlert` sheet when another device is playing) | None | Centered `PodListEmptyState` when no chapters/notes | None | Center transport (`15s`, `Play/Pause`, `30s`) + segmented `Chapters \| Details` | Inline chapter list & formatted show notes |
| **Sheets (`21`, `25b`, `ViewEditor`, `SubscriptionSettings`)** | Sheet dismisses + status row reflects change | Inline footer `EditingFeedback` + field-level red caption below invalid inputs | None | Footer `EditingFeedback` Undo/Redo where applicable | `PodListEmptyState` if no playlists | None | Trailing prominent primary button (`Create Playlist`, `Save`, `Create View`), leading `Cancel` | Inline live count (`Counting matching Episodes…`) and `(optional)` field markers |
| **Settings (`27`–`32`)** | Live apply (no confirmation toast/button needed) | Inline `FailureFeedback` where network/bridge fails | None | System text undo in fields | None | None | Live native pickers/switches/segmented controls inside inset grouped cards | Secondary gray explanatory captions beneath settings groups + `Help` pane links |

### Cross-screen Mismatches
1. **Capitalization inconsistency in Settings labels (`27-settings-playback`, `28-settings-playlists`, `31-server`, Light & Dark):** Same-level form labels mix Title Case (`Default Speed`, `Volume Boost`, `Server Address`, `Text Size`, `Enable MCP Server`) and Sentence case (`Play in a Library list`, `Add context when resuming`, `Swipe left`, `Keep deleted Playlists`, `Check feeds`, `Pairing code or link`) within the same pane (**COPY-04 minor**).
2. **Episode title truncation mode inconsistency (`NativeEpisodeCell.swift` L419 vs. `MacEpisodeRowTitle`):** Default-scale `NativeEpisodeTitleCell` uses `.byTruncatingMiddle` (creating jagged mid-word fragments at 1180+Inspector, 960, and 760 pt), whereas enlarged-text `MacEpisodeRowTitle` uses `.truncationMode(.tail)`.
3. **Duplicate discovery location for `Listening Stats` (`menus.txt`, `30-help.png`):** `Listening Stats` lives in both the `View` menu and `Settings › Help` (minor organizational quirk; neither breaks stability).

---

## Checklist

All **169** unique IDs from `core-checklist.md` (81) and `mac-checklist.md` (88) audited once each.

**Coverage:** **65.5%** (pass **92** · fail **5** · N/O **51** · N/A **21**)\
*(Formula: `(92 + 5) / (92 + 5 + 51) = 97 / 148 = 65.5%`)*

### Failures by Severity

- **Blockers (0):** None.
- **Majors (4):**
  - **[APPEAR-04]** *(owner-retained)* Contrast targets in every tested appearance — Dark Settings selected toolbar pane label (`Playback`, `Playlists and Podcasts`, `Appearance`, `Server`, `Automation`, `Help` in `dark/27–32`) measures `#4460dc` on `#484747` = **`1.74:1`**, below the macOS 27 Dark system-drawn accent floor of `2.5:1` (`mac-checklist.md § Reference tables`). System Light toolbar subtitle (`light/03`, `"6 Episodes · 1 selected"`) also measures `3.95:1` (`#808080` on `#ffffff`). All app-drawn text/accent pairs pass `4.53:1–9.96:1` in Light and Dark.
  - **[WIN-03]** Windows and content adapt without clipped essential content or overlapping controls — At minimum window size (`760 × 552 pt`), Now Playing `Details` (`light/m16-player.png`, `light/m17-details.png`, `dark/m16-player.png`, `dark/m17-details.png`; `measurements.csv`) places `nowPlaying.episodeTitle` at `y=216.25 pt` (Light) / `216.47 pt` (Dark), `h=23.0 pt` inside `nowPlaying.details` (`y=227.0 pt`), clipping the top **10.5–10.75 pt** off the episode title beneath `Chapters | Details`. Secondary defects: top-left sidebar `"Views"` header peeks above Now Playing overlay (`topMargin: 8` across `25-player`, `t16-player`, `m16-player`), and compact search collapses to `45.5 × 18.0 pt` at `m02b-compact-filter`.
  - **[EDIT-03]** Text Find commands keep standard names and shortcuts — `Edit` menu (`menus.txt`, `LibraryCommands.swift` L195) binds `Search Library` to `⌘F` directly above `Edit › Find › Find…` (which also displays `⌘F`, disabled), creating a duplicate `⌘F` shortcut in `Edit` and shadowing text Find inside show notes and descriptions.
  - **[RESP-01]** Every main-task action answers within 200 ms p75 (busy indicator by 1 s) — 6 of 7 timed actions exceed 200 ms p75 in both Light and Dark (`timings.csv`, 5/5 samples, debug build in 4-vCPU VM under heavy variable host load): `Sidebar → New this week` **860.7 ms** Light / **1,072.7 ms** Dark (>1 s without busy indicator in Dark), `Select Episode → Inspector (opens)` **435.0 ms** / **386.5 ms** (`input→handled` 156–198 ms, `body→frame` 237–259 ms), `Inspector (stays open)` **227.0 ms** / **293.2 ms**, `⇧⌘N New Playlist` **828.3 ms** / **586.1 ms**, `⌘, Settings` **462.8 ms** / **293.1 ms**, filter `rice` **492.7 ms** / **284.3 ms** (plus a 5 s timeout in `testLight` at `m02b-compact-filter`).
- **Minors (1):**
  - **[COPY-04]** Capitalization consistent by element type — Settings row labels mix Title Case (`Default Speed`, `Volume Boost`, `Server Address`, `Text Size`) and Sentence case (`Play in a Library list`, `Add context when resuming`, `Swipe left`, `Keep deleted Playlists`, `Check feeds`, `Pairing code or link`) within the same panes (`27-settings-playback`, `28-settings-playlists`, `31-server`, Light & Dark).

### Pass (92)
`FLOW-01`, `FLOW-02`, `FLOW-03`, `FLOW-04`, `FLOW-05`, `FLOW-06`, `FLOW-07`, `MENU-01`, `MENU-02`, `MENU-03`, `MENU-04`, `MENU-05`, `APP-01`, `APP-02`, `APP-04`, `FILE-01`, `FILE-03`, `EDIT-01`, `EDIT-02`, `EDIT-05`, `VIEW-01`, `VIEW-02`, `WMENU-01`, `HELP-01`, `KEY-02`, `KEY-03`, `KEY-04`, `KEY-05`, `KEY-08`, `WIN-01`, `WIN-04`, `WIN-05`, `WIN-07`, `WIN-08`, `TOOL-01`, `TOOL-02`, `TOOL-03`, `TOOL-04`, `TOOL-05`, `TOOL-06`, `SIDE-01`, `SIDE-02`, `SIDE-03`, `SIDE-04`, `SIDE-05`, `SET-01`, `SET-02`, `SET-03`, `SET-04`, `SET-05`, `DLG-01`, `DLG-04`, `DLG-05`, `DLG-06`, `DLG-07`, `DLG-09`, `CTRL-01`, `CTRL-03`, `CTRL-05`, `CTRL-06`, `CTRL-07`, `LIST-01`, `LIST-02`, `LIST-03`, `LIST-04`, `LIST-06`, `LIST-07`, `DATA-04`, `DATA-05`, `APPEAR-01`, `APPEAR-02`, `APPEAR-06`, `APPEAR-07`, `APPEAR-08`, `APPEAR-09`, `APPEAR-10`, `APPEAR-11`, `TYPE-01`, `TYPE-02`, `TYPE-03`, `TYPE-04`, `TYPE-05`, `TYPE-06`, `TYPE-07`, `TYPE-08`, `COPY-01`, `COPY-02`, `COPY-03`, `AX-01`, `AX-02`, `START-03`, `START-06`.

### N/O (51)
`APP-03`, `EDIT-04`, `WMENU-02`, `WMENU-03`, `HELP-02`, `KEY-01`, `KEY-06`, `KEY-07`, `TEXT-01`, `TEXT-02`, `WIN-02`, `WIN-06`, `WIN-09`, `WIN-10`, `SIDE-06`, `SET-06`, `DLG-02`, `DLG-03`, `DLG-08`, `CTRL-04`, `CTRL-08`, `DATA-01`, `DATA-06`, `DATA-07`, `DRAG-01`, `DRAG-02`, `DRAG-03`, `DRAG-04`, `DRAG-05`, `DRAG-06`, `DRAG-07`, `PTR-01`, `PTR-02`, `PTR-03`, `PTR-04`, `PTR-05`, `APPEAR-03`, `APPEAR-05`, `AX-03`, `AX-04`, `AX-05`, `START-01`, `START-02`, `SYS-01`, `SYS-03`, `SYS-04`, `SYS-05`, `SYS-06`, `RESP-02`, `FOOT-01`, `FOOT-02`.

### N/A (21)
`MENU-06` (no Option-alternate menu items), `FILE-02` (non-document library app), `FILE-04` (non-document library app), `FILE-05` (no printable documents), `FMT-01` (no formatted-text editing), `FMT-02` (→ FMT-01), `CTRL-02` (no hierarchical checkbox trees), `LIST-05` (flat single-level sidebar and episode tables; no disclosure hierarchy), `DATA-02` (non-document library app), `DATA-03` (non-document library app), `DATA-08` (non-document library app), `COPY-05` (app generates no AI/model content), `START-04` (no Mac privacy permission prompts), `START-05` (→ START-04), `START-07` (no account creation), `SYS-02` (no cross-app text/image Services vended), `SYS-07` (no numeric Dock badge needed), `EXTRA-01` (no menu bar extra), `EXTRA-02` (→ EXTRA-01), `EXTRA-03` (→ EXTRA-01), `EXTRA-04` (→ EXTRA-01).

---

## Scores

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| **Typography** | **7.6** | Native SF Pro hierarchy, tabular numerals (`12:34` / `−16:34`, durations, sidebar counts), crisp Unicode punctuation (`’`, `…`, `—`, `×`, `−`; `TYPE-08` pass), comfortable show-notes/description measure (`24-description`, `26-details`; `TYPE-06` pass). Deducted for `.byTruncatingMiddle` on prose Episode titles (`NativeEpisodeCell.swift` L419), which mangles titles at 1180+Inspector (`03`), 960 (`t02`), and 760 (`m02c`) and contradicts enlarged-text `.truncationMode(.tail)`, plus vertical title clip at 760×552 (`m16`/`m17`). | typography, adaptability |
| **Hierarchy** | **8.1** | Clear three-pane reading order (`02`, `03`, `16`, `23`), scannable 43 pt rows with primary title, secondary podcast, and aligned metadata columns, clean grouped Settings cards (`27–32`). Minor deductions: at 760 pt (`m09-filter`), empty Inspector stays open consuming ~268 pt beside a single filtered row; sidebar `"Views"` header peeks above Now Playing's 8 pt top margin (`25`, `t16`, `m16`). | hierarchy, content-first |
| **Spacing & density** | **7.6** | Disciplined macOS 27 rhythm across 1180/960/760 pt (43 pt rows, 32 pt sidebar rows, 24 pt reserved status row preventing jitter, bottom scroll clearance above 86 pt player bar). Deducted for `WIN-03` vertical clip of `nowPlaying.episodeTitle` at 760×552 (`m16`/`m17`) and compact search shrinking to `45.5 × 18.0 pt` when typing at 760 pt (`m02b`). | craft, adaptability |
| **Color & contrast** | **6.8** *(cap ≤6.9)* | Restrained neutral macOS 27 palette; every app-drawn text/accent pair passes ≥4.5:1 in Light (`5.09:1–9.17:1`) and Dark (`4.53:1–9.96:1`) on real rendered pixels. **Capped at ≤6.9 by `APPEAR-04` major (owner-retained):** Dark Settings selected pane label measures `#4460dc` on `#484747` = **`1.74:1`** (`dark/27–32`, below 2.5:1 Dark floor); system Light toolbar subtitle measures `3.95:1` (`light/03`). *(Uncapped craft ~8.3.)* | accessibility, color-restraint |
| **Iconography & visual craft** | **8.2** | Uniform-weight SF Symbols optically aligned with text across sidebar, toolbar, inline row actions, Inspector, Player pills, and Settings (`01–32`); tasteful monogram artwork tiles; Show Borders Light/Dark (`borders-light/*`, `borders-dark/*`) outlines nearly every control cleanly (minor gap: `player.title` button lacks a border under Show Borders). | craft, conventions |
| **Consistency & polish** | **8.1** *(stability: Light 8.4, Dark 8.4)* | All 7 `FLOW` checks pass in Light and Dark with pixel-identical anchors (`0.0 pt` shift on `table`, `toolbar`, `player`, `Inspector`, `library.search` during delayed entry undo `42→44`; typed `"Inflation"` untouched; `Show Restored Entries` inside reserved status row). Minor deductions: mixed Title/Sentence case in Settings labels (`COPY-04`), middle vs. tail title truncation mismatch across text scales, dimmed `Show Window` menu artifact in `View`. | stability, craft |
| **Clarity & content** | **8.2** | Plain-spoken domain language, actionable empty states (`11`, `13`, `AddPodcastsWindow`), clear destructive safety (two-click armed Unsubscribe, in-place Playlist Restore/Close, selected-row Rewind), concise Settings guidance (`27–32`), and **0 unlabeled controls** across all 178 AX trees (`AX-01` pass). Minor deductions: middle-truncated titles reduce scan clarity at narrow widths; mixed Settings label case (`COPY-04`). | plain-language, discoverable-commands |
| **Interaction & feedback** | **6.4** *(cap ≤6.9)* | Thoughtful screen-scoped Undo/Redo, live-applying Settings, popover speed/timer controls (`25a-speed`, `25a-timer`), full keyboard selection-to-Inspector flow (`09-arrow`), and exemplary VoiceOver naming (`AX-01`). **Capped at ≤6.9 by `RESP-01` major:** 6/7 timed steps exceed 200 ms p75 in both Light and Dark (227–1,073 ms p75 in VM debug build, >1 s on Dark sidebar switch without busy indicator, plus 5 s filter timeout in `testLight` at `m02b`). `RESP-02` and `FOOT-02` are N/O. | feedback, forgiveness |
| **Platform fit** | **6.7** *(cap ≤6.9; Looks 8.4, Behaves 7.9 → uncapped 8.07)* | **Looks 8.4:** authentic macOS 27 chrome matching Apple Podcasts (`apple-reference/23`, `30`) — edge-to-edge sidebar, Liquid Glass toolbar capsules, inset `NSTableView`, pane-sized Settings, compliant floating playback bar (`WIN-05` pass). **Behaves 7.9:** full menu-bar parity (`MENU-02` pass), native `NSTableView`/`NSOutlineView`, live Settings, `PodListShare`, `MPNowPlayingInfoCenter`, `podlist://`, rich pasteboard. **Capped at ≤6.9 by `WIN-03` major** (10.5 pt title clip in Now Playing Details at 760×552) and **`EDIT-03` major** (duplicate `⌘F` in `Edit` menu). | conventions, adaptability |
| **Overall** | **7.1** *(≤ min 6.4 + 2.0 = 8.4)* | Strong, calm, unmistakably native macOS 27 app with standout flow stability (`8.4`), complete accessibility naming (`AX-01`), and crisp visual craft (`8.1–8.2`). Held just inside the Strong band by three fixable major issues (`RESP-01`, `WIN-03`, `EDIT-03`) and one owner-retained Dark Settings contrast cap (`APPEAR-04`). | craft, stability, conventions |

---

## Findings: Observed Behavior, Implementation Risks, and Preferences

### 1. Observed Behavior (Directly Proven in Frozen Captures, Measurements, Menus, or Timings)
- **[RESP-01, major] Response times exceed 200 ms p75 on 6 of 7 timed tasks in both Light and Dark** (`timings.csv`, `light/timings.txt`, `dark/timings.txt`). Even accounting for the debug build and heavy variable host CPU load inside `VirtualMac2,1`, `Select Episode → Episode Inspector (pane opens)` spends 156–198 ms before selection is handled and 237–259 ms from SwiftUI `body` (`20–27 ms`) to first painted frame; `Sidebar → New this week` hits 860.7 ms Light / 1,072.7 ms Dark (>1 s with no busy indicator); and `testLight` hit a 5 s predicate timeout at `m02b-compact-filter` (`xcuitest-results.txt`).
- **[WIN-03, major] Clipped `nowPlaying.episodeTitle` at minimum window size (`760 × 552 pt`)** in `light/m16-player.png`, `light/m17-details.png`, `dark/m16-player.png`, `dark/m17-details.png`, confirmed by `measurements.csv`: title `y=216.25/216.47 pt` sits 10.5–10.75 pt above `nowPlaying.details` scroll clip `y=227.0 pt`.
- **[WIN-03, secondary observed] Sidebar `"Views"` header peeks above Now Playing overlay** (`topMargin: 8`) in `25-player`, `t16-player`, `m16-player` (Light & Dark), and **compact toolbar search shrinks to `45.5 × 18.0 pt`** (~6 characters) when filtering at 760 pt (`m02b-compact-filter`).
- **[EDIT-03, major] Duplicate `⌘F` shortcut in `Edit` menu** (`menus.txt`, `LibraryCommands.swift` L195): `Search Library` (`⌘F`) sits directly above disabled `Edit › Find › Find…` (`⌘F`), shadowing standard text Find in notes/descriptions.
- **[APPEAR-04, major — owner-retained] Dark Settings selected pane label below 2.5:1 floor**: `#4460dc` on `#484747` = **`1.74:1`** across all 6 Dark Settings panes (`dark/27–32`). System Light toolbar subtitle (`light/03`) also measures `3.95:1`. Every app-drawn pair passes `4.53:1–9.96:1`.
- **[COPY-04, minor] Mixed Title Case and Sentence case in Settings row labels** (`27-settings-playback`, `28-settings-playlists`, `31-server`, Light & Dark).
- **[Typography / Consistency, observed] Middle ellipsis on Episode titles** (`NativeEpisodeCell.swift` L419) produces fragmented titles at 1180+Inspector (`03`), 960 (`t02`), and 760 (`m02c`) (`"Who sets t...rice of rice?"`, `"The lon...ontainer"`) and disagrees with enlarged-text `.truncationMode(.tail)`.
- **[Show Borders, minor observed]** `player.title` button (`borders-light/03`, `borders-dark/03`) does not display a Show Borders edge, whereas adjacent artwork and `2 next` pill buttons do.
- **[Menus, minor observed]** `View` menu includes a dimmed `Show Window` item (`menus.txt`).

### 2. Implementation Risks (Found in Frozen Swift Code, Not Directly Runtime-Exercised in Tour)
- **`ShowNotesScroll` initial clip offset (`NowPlayingDetails.swift` L142–162):** Hosting a SwiftUI view with `sizingOptions = [.intrinsicContentSize]` constrained to `scroll.contentView.topAnchor` inside an `NSScrollView` (`automaticallyAdjustsContentInsets = false`) during `NowPlayingSurface`'s animated appearance is the direct mechanism behind the observed 10.5 pt `WIN-03` title clip at `760 × 552 pt`, and could recur on any window resize while Now Playing `Details` is open.
- **Unselected right-click target outline (`NativeEpisodeTable.swift` L869–884, `PTR-05` N/O):** `NativeEpisodeNSTableView.rightMouseDown(with:)` intercepts the event and calls `menu.popUp(positioning: nil, at: point, in: self)` directly without calling `super.rightMouseDown(with:)`. While command targeting preserves the existing selection (`menuIDs`), bypassing AppKit's standard `NSTableView` right-click path risks omitting the native focus-ring outline around an unselected right-clicked row.
- **Uncaptured accessibility & hardware modes (`APPEAR-03`, `AX-03`, `RESP-02`, `FOOT-02`, `DRAG-01..07`):** Code explicitly handles Increase Contrast, Reduce Transparency (`MacGlass.swift`, `MacAppearance.swift`), Reduce Motion, enlarged text scales (`MacTextSize.swift`), and drag-and-drop (`NativeEpisodeTable.swift`, `LibraryDrops.swift`), but none were verified with runtime captures or hitch traces in round 27.

### 3. Preferences (Non-Blocking Polish Ideas, Not Violations)
- At minimum width (`760 × 552 pt`), consider whether clearing selection via search filter (`m09-filter`) should keep the trailing Inspector placeholder visible or auto-yield width to the Episode list (noting the owner rule that returning to a list respects Inspector visibility; this is only a narrow-width ergonomics preference).
- Consider changing `NativeEpisodeTitleCell` from `.byTruncatingMiddle` to `.byTruncatingTail` so Episode prose titles match `MacEpisodeRowTitle` and `rubric.md §1` guidance (while keeping `LIST-04` satisfied).
- Consider placing `Listening Stats` in one canonical menu/settings home rather than duplicating it in both `View` and `Settings › Help`.

---

## Next step

- **Target:** **`RESP-01` (major)** — lowest-scoring category (**Interaction & feedback, `6.4`**), not owner-retained, directly on the primary task of switching Views, selecting Episodes into the Inspector, and filtering lists. *(Note: `APPEAR-04` is owner-retained and skipped; the next non-owner-retained majors after `RESP-01` are `WIN-03` and `EDIT-03` in Platform fit `6.7`.)*
- **Anti-pattern:** *Stuttering / late first-frame response on routine list navigation and inspector reveal* (violating the 200 ms instant-response threshold and 1 s busy-indicator rule in `core-checklist.md § Responsiveness`).
- **Root cause:** Two coupled contributors proven in `timings.txt` and `README.md`:
  1. **Measurement harness distortion:** Timed runs executed a SwiftPM **debug** build inside a 4-vCPU VM under heavy variable host CPU contention (`testLight` 1,732 s vs. `testDark` 654 s, with a 10.97 s Settings outlier and a 5 s search predicate timeout).
  2. **App-side first-frame work on main-task transitions:** Even on typical p75 samples, `Select Episode → Episode Inspector (pane opens)` spends **156–198 ms** from input to selection-handled and **237–259 ms** from SwiftUI `Inspector body` (`20–27 ms`) to first painted frame (caused by split-pane layout animation, synchronous `NativeEpisodeTable.updateColumns`/`fitColumns` recalculation during column width shrink, and synchronous show-notes preparation), while `Sidebar → New this week` takes **861–1,073 ms** p75 with no busy indicator after 1 s.
- **Candidate changes (1–3 minimal options; no implementation performed):**
  1. **Decouple Inspector reveal first frame from secondary content & table column churn, and measure on a release build (Recommended first):**
     - *Change:* In `EpisodeInspector.swift` and `NativeEpisodeTable.swift`, paint the Inspector shell (title, podcast, playback actions) immediately on the first frame while deferring HTML show-notes parsing/rendering to an async task after first frame, and coalesce `EpisodeTableViewport` / `updateColumns` resizing so opening the Inspector doesn't trigger redundant full-table relayouts. Re-run the 5-sample timing pass on a **`-c release`** build on quiet Apple Silicon hardware with phase signposts (`input→handled`, `body`, `body→frame`) on all 7 timed actions.
     - *Principle:* `feedback`, `stability`.
     - *Expected effect:* `Select Episode → Inspector` drops from 387–435 ms p75 to **≤200 ms p75**; lifts **Interaction & feedback** out of the 6.9 cap (`6.4 → ~7.8+`) and **Overall** (`7.1 → ~7.5+`). Potential regression: brief async fade-in of show notes in Inspector (must preserve zero layout shift so `FLOW-01` stays 0.0 pt).
     - *Character touched:* Trailing Inspector — preserved intact (same layout, faster first paint).
  2. **Immediate visual acknowledgment + >1 s status-row busy indicator for View/Sidebar switches:**
     - *Change:* On `Sidebar → View` selection (`MacWindow.swift` / `StoreEpisodeRows.swift`), update the toolbar title and sidebar highlight synchronously on frame 1 (≤50 ms) and, if `StoreEpisodeRows` reload exceeds 500–1,000 ms, show a compact indeterminate progress indicator inside the existing 24 pt reserved `library.status` row (zero vertical shift) rather than leaving the previous list stale past 1 s.
     - *Principle:* `feedback`, `stability`.
     - *Expected effect:* Eliminates the >1 s silent stall on `Sidebar → New this week` (Dark 1,072.7 ms p75) and improves **Interaction & feedback** without altering `FLOW-01` (`0.0 pt` shift). Tradeoff: adds a subtle loading state if disk/SQLite queries are slow; verify it never flashes on fast <200 ms switches.
     - *Character touched:* Reserved 24 pt status row — preserved and strengthened.
  3. **Incremental / cached search filtering on compact toolbar input:**
     - *Change:* Keep `StoreEpisodeRows` search filtering off the main actor with request coalescing and preserve immediate echo in `library.search` so typing `"rice"` at 760 pt (`m02b-compact-filter`) settles filtered rows in **≤200 ms p75** and never triggers a 5 s UI-test predicate timeout.
     - *Principle:* `feedback`, `direct-manipulation`.
     - *Expected effect:* Cuts filter p75 from 284–493 ms to ≤200 ms and eliminates the `testLight` `m02b` timeout. Tradeoff: none if cancellation handles rapid typing cleanly (`FLOW-03` unaffected).
     - *Character touched:* Toolbar search — preserved intact.
- **Reasons to leave as-is (or verify before editing code):** If re-running the exact same round 27 code as a **release build on quiet Apple Silicon hardware** already brings all 7 timed actions under 200 ms p75, the app-side changes above may be unnecessary (or reduced to a lightweight >1 s busy fallback), and engineering effort can immediately move to the two deterministic visual/menu majors in **Platform fit (`6.7`)**: fixing `ShowNotesScroll`'s 10.5 pt clip at `760 × 552 pt` (**`WIN-03`**) and resolving the duplicate `⌘F` binding in `Edit` (**`EDIT-03`**).
