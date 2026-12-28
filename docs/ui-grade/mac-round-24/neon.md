# PodList for Mac · Independent UI Audit (Neon) · Round 24

- **Build audited:** Frozen archive of `2cb8fe03f62225a65b87a1b8893e0acaef330a69` (`main`) at [evidence/](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/README.md)
- **Date:** 27 December 2026
- **Grader:** Independent Neon reviewer (`gemini-4-neon`, high reasoning)
- **Advance exposure disclosure:** None. No other Round 24 reviewer reports, prior PodList grades, Beads issue records, git history, or live checkout app code were consulted. All findings rest exclusively on `podlist-grading/mac-round-24/evidence/` and the read-only guideline set at `~/Documents/UI_Guidelines` (`0c0e8dd`).

---

## Independent Calibration (Scored Before Viewing PodList)

Scored independently from the two shared reference captures before consulting `examples/grades/` or any PodList evidence:

| Visual Category | Things 3 ([02-project-headings.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/02-project-headings.png)) | BBEdit ([30-settings-menus-and-shortcuts.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png)) |
|---|---:|---:|
| 1. Typography | 9.2 | 7.2 |
| 2. Hierarchy | 9.1 | 7.6 |
| 3. Spacing & density | 9.2 | 7.5 |
| 4. Color & contrast | 8.5 | 7.4 |
| 5. Iconography | 9.0 | 6.8 |
| 6. Consistency & polish | 9.0 | 7.2 |
| 7. Clarity | 8.8 | 8.0 |
| **7-category mean** | **8.97** | **7.39** |

**Comparison against the guide’s calibration ([examples/grades/README.md](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/grades/README.md#L76-L84)):**
- **Things `02-project-headings.png`:** Neon mean **8.97** vs. Sol model average **8.64** (range 8.40–8.90) and Opus model average **8.64** (range 8.13–9.00). Neon sits +0.33 above the model averages (within the 0.50 inter-grader noise band), primarily because Color & contrast was scored 8.5 without applying a 6.9 cap for the isolated trial badge—matching the guide’s post-clarification `APPEAR-04` rule.
- **BBEdit `30-settings-menus-and-shortcuts.png`:** Neon mean **7.39** vs. Sol model average **7.81** (range 7.16–8.23) and Opus model average **6.73** (range 6.10–7.29). Neon sits near the midpoint between Sol and Opus, deducting for truncated left-column menu labels (`FTP/SFTP Bro…`, `Preview Wind…`), clipped top sidebar row (`AI Chat Worksheets`), faint `click to set` hint, legacy `Preferences...` ASCII ellipsis/label mismatch, and dated full-color sidebar illustrations.
- **Calibration takeaway:** Guard against scoring calm, polished surfaces slightly high by enforcing measured pixel contrast ratios, accessibility tree facts, and checklist caps mechanically.

**Reference images consulted for side-by-side macOS 27 platform-fit comparison:**
[22-podcasts-show.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/22-podcasts-show.png), [23-podcasts-show-playing-scrolled.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/23-podcasts-show-playing-scrolled.png), [30-podcasts-show-playing-scrolled-dark.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/30-podcasts-show-playing-scrolled-dark.png), [12-font-book-show-borders.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/12-font-book-show-borders.png), and [34-podcasts-settings-dark.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/apple-reference/34-podcasts-settings-dark.png).

---

## 1. Frame

- **Primary task:** Listeners use Subscriptions, saved Views, and Search to find Episodes, organize Playlists, inspect episode details, and control audio playback while browsing.
- **Target platform:** **Mac app** (native SwiftUI + AppKit `NSTableView` desktop app; judged against `core-checklist.md` and `mac-checklist.md`).
- **Era & build:**
  - **Running release:** macOS 27.2 (Build `26B123`) on `VirtualMac2,1` (4 vCPUs, 8 GiB RAM).
  - **Build:** SwiftPM debug build (`--ui-tour` flag) built with Xcode 27.2 from frozen commit `2cb8fe03f62225a65b87a1b8893e0acaef330a69`; **current build** for the Mac target (no compatibility opt-out).
  - **Appearance & accessibility settings in effect:** App-selected **Light** and **Dark** (`Settings › Appearance › Theme`, with `System` as default in code), default Multicolor accent (`AccentColor.colorset`), default Liquid Glass tint, plus a dedicated **Show Borders** pair (`borders-light/`, `borders-dark/`). Increase Contrast, Reduce Transparency, Reduce Motion, non-Multicolor system accents, and VoiceOver runtime output were **not** captured and remain unobserved.
- **Posture:** Sovereign sustained library & listening tool (all-day background playback plus multi-pane desktop browsing).
- **Audience:** Perpetual intermediate podcast listeners growing into keyboard- and playlist-driven power use.
- **Nearest exemplar:** **Things 3** for calm personal-library posture, clean single-typeface hierarchy, and restrained semantic accents—paired with **BBEdit’s** command-index discipline in the menu bar (`menus.txt`) and live-applying Settings. (Side-by-side platform chrome reference: **Apple Podcasts** and **Font Book** on macOS 27.2.)
- **Signature elements (character to preserve):**
  1. **Floating bottom playback bar (`PlayerBar`)** expanding into an in-window **Now Playing** surface with Chapters/Details and Up Next queue. *(Owner-fixed)*
  2. **Native leading source-list sidebar + tabular Episode/Entry list + trailing Episode Inspector** three-pane layout. *(Owner-fixed)*
  3. **Deep cobalt-blue brand accent** (`#2B50C8` Light, `#3652D0` Dark fill, `#9DB1FF` Dark ink) paired with neutral monochrome chrome and high-contrast custom secondary ink (`#606060` Light / `#A0A0A0` Dark). *(Owner-fixed)*
  4. **Explicit domain vocabulary** (`Subscriptions`, `Views`, `Playlists`, `Entries`, `Episodes`, `Active Playlist`, `Current Entry`, `Clear on Played`). *(Owner-fixed)*
  5. **Choice of Light, Dark, or System appearance** (`Settings › Appearance › Theme`) with an in-app 100%–200% reading `Text Size` control. *(Owner-fixed)*
- **Owner decisions recorded:** Preserve the bottom player, native sidebar and Inspector, branded accent and appearance choice, and domain vocabulary; do not prescribe a new visual identity or layout; stop after diagnosis and recommendations.
- **Evidence actually inspected:**
  - **Screenshots visually examined via image tool:** **64 PodList PNGs** (31 Light 1180×760, 3 Light tiled 960×1080, 5 Light minimum 760×552, 13 Dark 1180×760, 1 Dark tiled 960×1080, 2 Dark minimum 760×552, 5 Show Borders Light, 4 Show Borders Dark) + **2 UI_Guidelines calibration PNGs** + **5 Apple macOS 27 reference PNGs** = **71 images inspected visually**.
  - **Accessibility trees & structured artifacts examined:** All **178 paired XCUI trees** programmatically audited across every interactive node, text string, and bounding box (plus line-by-line reading of [light/31-server.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/31-server.txt), [light/41b-removed.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/41b-removed.txt), [light/42b-pending-query.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/42b-pending-query.txt), [light/44-delayed-entry-undo.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/44-delayed-entry-undo.txt), and [light/45-revealed.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/45-revealed.txt)), [menus.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/menus.txt), [screens.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/screens.csv), [anchors.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/anchors.csv) (3,008 rows), [timings.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/timings.csv), [light/timings.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/timings.txt), [dark/timings.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/dark/timings.txt), the three driver scripts in `drivers/`, exact 2× sRGB pixel contrast measurements and Show Borders pixel diffs on the unscaled PNGs, and targeted frozen source files under `evidence/apps/apple/Sources/`.
- **Measured window widths (points, 2× native captures):**
  - **Opening / default Library window:** `1180.0 × 760.0 pt` (`2360 × 1520 px`)
  - **Middle / macOS Tile Left width:** `960.0 × 1080.0 pt` (`1920 × 2160 px`)
  - **Narrowest / minimum width:** `760.0 × 552.0 pt` (`1520 × 1104 px`)
  - **Settings window:** `640.0 pt` wide × auto-sized pane heights (`262.0 pt` Help, `341.0 pt` Server, `379.0 pt` Appearance, `480.0 pt` Playlists and Podcasts, `573.0 pt` Automation, `664.0 pt` Playback)

---

## 2. Recorded Flows, Timings, Stability, and Cross-Screen Inventory

### Recorded Flows

- **Scripts:** [PodListUITour.swift](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/drivers/PodListUITour.swift) (`grade`), [Supplement.swift](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/drivers/Supplement.swift) (`recordResponseTimings`, `checkDelayedEntryUndo`, minimum/tiled probes), [Widths.swift](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/drivers/Widths.swift) (`gradeWidth("t")` and `gradeWidth("m")`).
- **Artifacts:** [screens.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/screens.csv) (178 pairs), [anchors.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/anchors.csv), [measurements.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/measurements.csv), [timings.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/timings.csv).
- **Sequences covered in both Light and Dark:**
  1. **Browse, Inspector hide/return, click & arrow selection (`01–09`, `t01–t08`, `m01–m08`):** Subscriptions → New this week → click Episode (Inspector opens) → Hide Inspector → Subscriptions → return to New this week → reselect → `⌥⌘I` toggle → Down Arrow.
  2. **In-list filtering, empty state, Library Search, Starred, All Views (`10–15`, `t09–t10`, `m09–m10`):** `⌥⌘F` → type `rice` → type `zzz` (empty) → Esc clear → `⌘F` Library Search `rice` → Starred → All Views.
  3. **Playlists, tabs, and New Playlist sheet (`16–22`, `t11–t15`, `m11–m15`):** Default Entries → select Entry → History → Listening Timeline → Commute → `⇧⌘N` New Playlist → type `Weekend` → Cancel.
  4. **Podcast page & expanded Now Playing (`23–26`, `t16–t17`, `m16–m17`):** Subscriptions → Market Hours → Show Description → Default → open Now Playing → Details tab → close.
  5. **Settings tour (`27–32`):** `⌘,` → Playback → Playlists and Podcasts → Appearance → Help → Server → Automation → `⌘W`.
  6. **Delayed Entry Undo with concurrent Search (`40b–45`, repeating interrupted `40–42`):** Commute → select Row 3 (`When a currency disappears`) → Delete → select Row 2 (`Inflation, explained with sandwiches`) → click held `Undo Remove from Playlist` → click saved Search point & type `Inflation` → release delayed completion (`44-delayed-entry-undo`) → click `Show Restored Entries` (`45-revealed`).
  7. **Show Borders (`borders-light/`, `borders-dark/`):** New this week, Episode Inspector, New Playlist sheet, and all 6 Settings panes with macOS 27 Show Borders enabled.

### Response Timings (VM Debug Build)

- **Hardware & conditions:** `VirtualMac2,1` (4 vCPUs, 8 GiB RAM), macOS 27.2 (`26B123`), SwiftPM **debug** build, local demo Library, default `1180 × 760 pt` window, `n = 5/5` samples per task/appearance, in-app `TourResponseTiming` from `NSEvent` timestamp to first `CADisplayLink.targetTimestamp` after result appearance ([timings.csv](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/timings.csv), [light/timings.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/timings.txt), [dark/timings.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/dark/timings.txt)).
- **Limitations:** VM debug build results are **not** physical audience hardware (`RESP-01`, `RESP-02`, and `FOOT-02` therefore remain **N/O**). No 120 fps keystroke recording, drag/resize hitch trace, CPU/network throttling, or physical-device timing was recorded.

| Task | Samples | Light p75 (ms) | Light max (ms) | Dark p75 (ms) | Dark max (ms) | vs. 200 ms target (VM debug) |
|---|---:|---:|---:|---:|---:|---|
| Sidebar → New this week Episode list | 5/5 | **533.8** | 758.8 | **623.2** | 676.5 | 2.7×–3.1× above target |
| Select Episode → Episode Inspector (pane opens) | 5/5 | **323.4** | 341.8 | **289.9** | 377.5 | 1.4×–1.6× above target |
| ↳ *Input → selection handled* | 5/5 | 179.4 | 212.1 | 183.0 | 253.5 | Dominant phase |
| ↳ *Selection handled → Inspector shell body* | 5/5 | 10.7 | 14.9 | 9.5 | 11.5 | Fast |
| ↳ *Inspector shell body → first frame* | 5/5 | 143.0 | 188.7 | 95.4 | 116.4 | Heavy pane-mount cost |
| Select Episode → Episode Inspector (pane stays open) | 5/5 | **192.4** | 255.6 | **219.9** | 231.1 | Borderline (Light ≤200; Dark >200) |
| ↳ *Input → selection handled* | 5/5 | 126.9 | 190.8 | 125.8 | 166.1 | Still >125 ms before SwiftUI runs |
| ↳ *Selection handled → Inspector shell body* | 5/5 | 21.6 | 22.2 | 20.7 | 28.1 | Moderate |
| ↳ *Inspector shell body → first frame* | 5/5 | 52.4 | 62.0 | 60.4 | 81.6 | Moderate |
| `⇧⌘N` → New Playlist sheet | 5/5 | **567.9** | 592.1 | **653.4** | 659.1 | 2.8×–3.3× above target |
| `⇧⌘N` → editable Name field owns keyboard focus | 5/5 | **161.3** | 215.3 | **149.7** | 256.5 | Within 200 ms |
| `⌘,` → Settings window | 5/5 | **287.7** | 327.2 | **238.4** | 488.9 | 1.2×–1.4× above target |
| Final `e` in `rice` → filtered Episode list | 5/5 | **203.1** | 243.8 | **134.6** | 468.8 | Borderline Light; Dark within 200 ms |

*(Note: Even discounting VM/debug overhead, the 125.8–183.0 ms `Input → selection handled` latency inside `NativeEpisodeTable` and the 534–653 ms Sidebar/New Playlist sheet presentation times warrant physical-hardware release profiling with Instruments Time Profiler & SwiftUI Cause & Effect Graph.)*

### Stability Findings (Cited to `anchors.csv` and Paired Captures)

1. **`[FLOW-01]` Toolbar search expansion shifts core controls −60 pt and triggers default-width overflow into `>>`:**
   - Focusing `LibraryToolbarSearch` expands its frame from `200 pt` to `260 pt` (`MacWindow.swift:1395-1431`), shifting `toolbar.play`, `toolbar.add`, `toolbar.more`, and `library.search` left by **`dx = −60.0 pt`** in `09-arrow → 10-filter` (`anchors.csv`, Light & Dark, 1180 pt) and `t08-arrow → t09-filter` (Light & Dark, 960 pt), then **`dx = +60.0 pt`** on clear (`11-empty → 12-clear`, `t09-filter → t10-clear`).
   - In a Playlist at **default 1180 × 760 pt** (`41b-removed → 42b-pending-query`, Light & Dark), that +60 pt expansion exceeds toolbar capacity and pushes **both `Search this list` and `Hide/Show Inspector` into `more toolbar items` (`>>`)**, shifting `playlist.section` and `toolbar.*` by **`dx = −45.0 pt`** (`848 → 803`, `1122 → 1077`) and preventing `"Inflation"` from entering the search field ([light/41b-removed.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/41b-removed.png) vs. [light/42b-pending-query.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/42b-pending-query.png); same in Dark).
   - At **760 × 552 pt** (`m08-arrow → m09-filter`, Light & Dark), pressing `⌥⌘F` causes the exact same overflow (`dx = −32.0 pt` on `toolbar.*`), hiding `Search this list` inside `>>` so `rice` never filters the list ([light/m09-filter.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/m09-filter.png)).
2. **`[FLOW-01]` Unprompted Inspector reopen during delayed Undo completion (`42b → 44`) shifts table columns −270 pt:**
   - When the held Undo completes asynchronously (`42b-pending-query → 44-delayed-entry-undo`, Light & Dark), the Episode Inspector opens unprompted (`137 → 181` nodes Light; `138 → 183` Dark), shrinking the `table` width from `955.0 pt` to `685.0 pt` and shifting `Position` (`1156 → 886`), `Length` (`1263 → 993`), and `State` (`1355 → 1085`) by **`dx = −270.0 pt`** ([light/42b-pending-query.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/42b-pending-query.txt) vs. [light/44-delayed-entry-undo.txt](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/44-delayed-entry-undo.txt); [dark/42b-pending-query.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/dark/42b-pending-query.png) vs. [dark/44-delayed-entry-undo.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/dark/44-delayed-entry-undo.png)).
   - *(Positive vertical stability contrast)*: `library.status` stays vertically pinned at `y = 246.0 pt` (`dy = 0.0`, `dx = −1.0 pt` within 2 pt tolerance), keeping the table header at `y = 274.0 pt` (`dy = 0.0`) across `40b → 41b → 42b → 44 → 45`.
3. **Explicit `Hide Inspector` is overridden on navigation return and arrow movement (`04→06`, `08→09`, `t04→t06`, `m04→m06`):**
   - After hiding the Inspector (`04-hidden`, `Show Inspector`), returning from Subscriptions (`05-away → 06-return`) reopens the Inspector automatically ([light/06-return.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/06-return.png)); after `⌥⌘I` (`08-toggle`), pressing Down Arrow (`09-arrow`) immediately reopens it again ([light/08-toggle.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/08-toggle.png) vs. [light/09-arrow.png](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/light/09-arrow.png)). Root cause verified in [MacWindow.swift:138-145,306-310](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/apps/apple/Sources/PodListUI/MacWindow.swift#L138-L145): `.onChange(of: window.selection)` calls `openInspectorForSelection()`, unconditionally resetting `sceneInspectorEnabled = true` and `defaultInspectorVisible = true`.
4. **`[FLOW-01]` Playlist tab switch removes Search and shifts toolbar actions +228 pt:**
   - Switching `Entries → History` (`17-entry → 18-history`, Light & Dark) removes `Search This List` from the toolbar, shifting `toolbar.play`, `toolbar.add`, and `toolbar.more` right by **`dx = +228.0 pt`** (`1122 → 1350 pt`, `anchors.csv`), then **`dx = −228.0 pt`** returning to Commute Entries (`19-timeline → 20-commute`).

### Cross-Screen Inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| **Subscriptions** (`01`, `05`, `m05`) | Reserved top status strip `library.status` (`Up to date`, neutral secondary `#606060`/`#A0A0A0`) | Not observed (code: inline red `podListError`) | None | Reserved top status strip (same `library.status`) | Not observed empty (code: centered icon + `Add Podcasts…`) | None | Row chevron `Open` + top-trailing `Edit Download Rules…` (disabled until selected); toolbar `Search This List` | `Grouped by Download Rule` inline label |
| **Saved View (`New this week`, `Starred`)** (`02–12`, `14`, `t02–t10`, `m02–m10`) | Reserved top status strip `library.status` (`Up to date`, neutral) | Not observed | None | Reserved top status strip `library.status` | Centered magnifier + `No Matching Episodes` + `Edit View…` / `Clear Search` (`11-empty`) | None | Toolbar `.primaryAction` (`Play`, `Add to a Playlist`, `…`, `Edit View…`) + inline row Queue/Play + Inspector Play | Inline view filter summary (`Published in the last 7 days · Unplayed · Newest Published first`) |
| **Library Search** (`13`) | Reserved top status strip `library.status` (`Up to date`) | Not observed | None | Reserved top status strip | Not observed empty | None | Top-trailing `Create View…` button + toolbar Episode actions + `Search Library` | `1 result` count header |
| **All Views** (`15`) | Reserved top status strip `library.status` (`Up to date`) | Not observed | None | Reserved top status strip | Not observed empty (code: `New View…`) | None | Row click/double-click + sidebar `+ New View…` + toolbar `Search This List` | None |
| **Playlist: Entries (`Default`, `Commute`)** (`16–17`, `20`, `40b–45`, `t11–t12`, `m11–m12`) | Reserved top status strip (`Up to date`; `Undone: Remove from Playlist` + `Show Restored Entries` in `44`) | Not observed | None | Top-trailing push button in `library.status`: `Undo Remove from Playlist` (`41b`) / `Redo Remove from Playlist` (`44`, `45`) | Not observed empty (code: `Find Episodes`) | None | Toolbar segmented tabs (1180 pt) or inline tabs (960/760 pt) + toolbar Play/Add/More/Settings + row Play | None |
| **Playlist: History / Listening Timeline** (`18–19`) | Reserved top status strip `library.status` (`Up to date`) | Not observed | None | Reserved top status strip | History (`18`): centered clock + `No History` + explanatory paragraph + `Play This Playlist` | None | History: `Play This Playlist`; Timeline: row Rewind (on select). **Toolbar Search absent** | History empty explanation |
| **Podcast Page (`Market Hours`)** (`23–24`) | Reserved top status strip `library.status` (`Up to date`) | Not observed | None | Reserved top status strip | Not observed empty | None | Inline action row (`Subscribed`, `Share Podcast`, `Copy Feed Address`, Settings, Refresh) + `Downloads on This Mac` pop-up + toolbar `Search Episodes` | Expandable `Show Description` / `Hide Description` |
| **New Playlist Sheet** (`21–22`, `t13–t14`, `m13–m14`) | Closes sheet | Not observed | None | Native text Undo | Empty `Name` field with `Playlist Name` prompt (`Create Playlist` disabled) | Sheet dims parent window (`Cancel` leading, `Create Playlist` trailing) | Trailing `Create Playlist` default button | Field prompt `Playlist Name` |
| **Now Playing (Expanded)** (`25–26`, `t16–t17`, `m16–m17`) | Live playback bar | Not observed (code: inline `FailureFeedback` + `Retry Playback`) | None | None | Chapters (`25`): centered list icon + `No Chapters` (no action, publisher-supplied) | Covers browsing panes with Escape/chevron close | Top PlayerBar transport + `Switch Playlist` (top-trailing) + `Play`/`Add to a Playlist` in Details + `Open Active Playlist` (bottom-leading) | `2 after current` subtitle |
| **Settings (6 panes)** (`27–32`) | Live-applied (no toast/Save) | Not observed (code: inline `podListError`) | None | Standard field Undo | Empty `Pairing code or link` (`Pair This Mac` disabled in `31-server`) | None (independent non-modal window) | Pane-specific live pickers/toggles and push buttons | Inline caption explanations in Playback, Playlists, Appearance, Automation |

**Cross-screen inventory mismatches:**
1. **Toolbar search presence & horizontal stability (`Playlist: Entries` vs. `Playlist: History` / `Listening Timeline`):** Dropping `Search This List` on History and Listening Timeline shifts `toolbar.play`/`add`/`more` right by `+228 pt` (`17 → 18`), whereas Views, Subscriptions, All Views, and Podcast Pages retain the toolbar search slot.
2. **Playlist section control location & styling (`1180 pt` vs. `960 / 760 pt`):** At 1180 pt (`16-playlist`), `[Entries | History | Listening Timeline]` is a Liquid Glass capsule inside the toolbar; at 960 pt (`t11-playlist`) and 760 pt (`m11-playlist`), it jumps into the content column above `library.status` as a classic solid-accent segmented control (pushing `library.status` down `+32 pt`).
3. **Settings button & toggle capitalization (`Settings › Help` vs. `Settings › Playlists / Server / Automation` & `menus.txt`):** Help buttons (`30-help`) use sentence case (`Getting started`, `Listening stats`, `PodList Help and keyboard shortcuts`), while sibling Settings buttons (`Refresh Now`, `Pair This Mac`, `Open Shortcuts`) and the Window/Help menus (`Getting Started`, `Listening Stats`) use Title Case; Playback toggles use sentence case (`Volume boost`) while Automation toggles use Title Case (`Enable MCP Server`).
4. **Show Borders adherence (`PlayerPill` vs. every other custom & system button):** With Show Borders on (`borders-light/03`, `borders-dark/03`), toolbar, sidebar, row, Inspector, and transport buttons gain visible outlines, whereas `Sleep Timer` (`Off`), `Playback Speed` (`1×`), and `Up Next` (`2 next`) remain pixel-identical (`diff_px = 0`).
5. **Action button affordance (`Open Active Playlist` in Now Playing vs. all other action buttons):** `Open Active Playlist` (`25-player`, `26-details`) is rendered as muted gray borderless text (`3.92:1` Light) pinned to the bottom edge, looking like passive status text compared to bordered push buttons (`Switch Playlist`, `Play This Playlist`) or accented text links (`Show Description`, `6.81:1`).

---

## 3. Complete Checklist Verdict Table (All 169 Core + Mac IDs)

- **Totals:** **pass: 77 · fail: 11 · N/O: 64 · N/A: 17** (total = **169** unique IDs verified against `checklist-ids.txt`)
- **Applicable items (`pass + fail + N/O`):** **152**
- **Coverage (`(pass + fail) / applicable`):** **88 / 152 = 57.9%**
- **Failures by severity:** **1 blocker** (`AX-01`) · **7 major** (`APPEAR-03`, `APPEAR-04`, `EDIT-03`, `FLOW-01`, `KEY-02`, `TOOL-02`, `WIN-03`) · **3 minor** (`COPY-04`, `LIST-04`, `MENU-05`)
- **N/A summary (17):** `COPY-05`, `CTRL-02`, `DATA-02`, `DATA-03`, `DATA-08`, `EXTRA-01`, `EXTRA-02`, `EXTRA-03`, `EXTRA-04`, `FILE-02`, `FILE-04`, `FILE-05`, `FMT-01`, `FMT-02`, `START-05`, `START-07`, `SYS-07`

| ID | Verdict | Severity (if fail) | Evidence / Dependency Reason |
|---|---|---|---|
| `APP-01` | **pass** | — | `menus.txt`: `About PodList` (7 chars ≤ 16, no version, own top group). |
| `APP-02` | **pass** | — | `menus.txt`: `Settings…` in App menu; `⌘,` opens movable 6-pane Settings window (`27–32`). |
| `APP-03` | **N/O** | — | `AdditionalMenuCommands` places items before `.systemServices` (`y=154..178` reserved in `menus.txt`), but runtime Services invocation on a text selection was not captured. |
| `APP-04` | **pass** | — | `menus.txt`: `Hide PodList`, `Hide Others`, `Show All`, `Quit PodList` in standard order with standard AppKit selectors. |
| `APPEAR-01` | **pass** | — | Coherent Light and Dark captures (`light/`, `dark/`); `Settings › Appearance › Theme` offers `System` (default), `Light`, `Dark` (`29-appearance.png`, `MacAppearance.swift:300-310`). |
| `APPEAR-02` | **N/O** | — | Multicolor accent captured in Light & Dark (`#2B50C8`/`#3652D0`/`#9DB1FF`); `MacAppearance.swift:171` checks `AppleAccentColor`, but runtime non-Multicolor accent switch was not captured. |
| `APPEAR-03` | **fail** | **major** | Custom `PlayerPill` buttons (`Off`, `1×`, `2 next`; `PlayerViews.swift:277-296`) show `diff_px = 0, max_channel_diff = 0` under macOS 27 Show Borders in both Light and Dark (`borders-light/03`, `borders-dark/03`), retaining only a ~1.15:1 `0.08`-opacity stroke. (Increase Contrast & Reduce Transparency runtime captures absent.) |
| `APPEAR-04` | **fail** | **major** | Dark Settings selected toolbar tab labels measure **1.71:1–1.73:1** (`#435FDD` on `#484747`–`#494845` in `dark/27`, `29`, `31`), below the 2.5:1 Dark floor; Light Now Playing `Open Active Playlist` measures **3.92:1** (`#7B7B7C` on `#F6F6F8`, `light/25`); Light toolbar subtitle (`6 Episodes`) measures **3.95:1** (`#808080` on `#FFFFFF`, `light/02`). |
| `APPEAR-05` | **N/O** | — | Reduce Motion not captured; code handles it in `NowPlayingSheet.swift:335` but omits it on `LibraryToolbarSearch` (`MacWindow.swift:1429`). |
| `APPEAR-06` | **pass** | — | Liquid Glass used only on functional chrome (toolbar, sidebar, `MacGlassSurface` player/Now Playing); Episode rows, lists, and Show Notes stay on opaque content surfaces. |
| `APPEAR-07` | **pass** | — | `MacGlassSurface` uses `.glassEffect(.regular)` for text-heavy chrome, avoids glass-on-glass stacking, and uses `.primary` foregrounds (`MacGlass.swift`). |
| `APPEAR-08` | **pass** | — | Current Xcode 27.2 SDK build on macOS 27.2: edge-to-edge sidebar matches macOS 27 references, system toolbar capsules unpainted, scrolled sidebar legible under top bar (`m05-away.png`), no hard-coded control-height clipping. |
| `APPEAR-09` | **pass** | — | Coherent SF Symbols family across all views at optically matched weights and standard meanings (`play.fill`, `trash`, `star`, `magnifyingglass`, `gearshape`, `square.and.arrow.up`). |
| `APPEAR-10` | **pass** | — | Controls stay clearly separated from content by tone, capsules, and region boundaries in Light and Dark (`01–32`). |
| `APPEAR-11` | **N/O** | — | Captures are settled frames (`README.md`), not per-frame loading/transition traces. |
| `AX-01` | **fail** | **blocker** | Settings → Server `SecureField("Pairing code or link")` (`role=XCUIElementType(50)`, `LibrarySettingsScreens.swift:187,207`) has empty `label=""`, `title=""`, `value=""`, `identifier=""` in `light/31-server.txt:10`, `dark/31-server.txt:10`, `borders-light/29-settings-server.txt:10`, and `borders-dark/29-settings-server.txt:10`. Also `nowPlaying.section` announces doubled `"Now Playing Section, Now Playing Section"` (`NowPlayingSheet.swift:529-533`). |
| `AX-02` | **pass** | — | Active playlist (speaker icon + label), current entry (play icon + `Current Entry`), in-progress (half-circle + `In progress`), starred (`Starred`), and selections use shape/text alongside color (`02`, `14`, `16`, `t03`). |
| `AX-03` | **pass** | — | `Settings › Appearance › Text Size` (`100%–200%`, `29-appearance.png`) and `View › Bigger / Smaller / Actual Size` (`⌘+`/`⌘−`/`⌘0`, `MacTextSize.swift`) enlarge content to 200% and reflow lists (`StoredReadingList`). |
| `AX-04` | **N/O** | — | Voice Control and Switch Control were not exercised in the VM tour (non-gesture menu/toolbar routes exist for swipes and scroll gestures). |
| `AX-05` | **pass** | — | Playback starts paused (`01-subscriptions.png`), offers explicit Play/Pause/Stop controls (`PlayerBar`, `Controls` menu), and provides visual/textual time, state, and chapter status. |
| `COPY-01` | **pass** | — | Specific action verbs (`Create Playlist`, `Undo Remove from Playlist`, `Show Restored Entries`, `Pair This Mac`), Mac input verbs in `PodListHelp`, consistent domain vocabulary. |
| `COPY-02` | **N/O** | — | No runtime error state was triggered or captured in the 178 screenshots (code places inline recovery copy via `FailureFeedback.swift`). |
| `COPY-03` | **pass** | — | Empty states give clear next steps (`11-empty`: `Edit View…`, `Clear Search`; `18-history`: explanation + `Play This Playlist`; `25-player` `No Chapters` appropriately informational). |
| `COPY-04` | **fail** | **minor** | Mixed capitalization by element type: `Settings › Help` buttons use sentence case (`Getting started`, `Listening stats`, `PodList Help and keyboard shortcuts` in `30-help.png`) vs. Title Case in sibling Settings buttons (`Refresh Now`, `Pair This Mac`, `Open Shortcuts` in `28`/`31`/`32`) and `menus.txt` (`Getting Started`, `Listening Stats`); Settings toggles mix sentence case (`Volume boost`) and Title Case (`Enable MCP Server`). |
| `COPY-05` | **N/A** | — | Feature absent by design: PodList generates no AI/model content. |
| `CTRL-01` | **pass** | — | Native Mac pop-ups, segmented controls, grouped switches, push buttons, and tables match macOS choice-control semantics (`16`, `23`, `25`, `27–32`). |
| `CTRL-02` | **N/A** | — | Feature absent by design: no hierarchical parent/child checkbox trees. |
| `CTRL-03` | **pass** | — | Separate visible labels stay beside every text field (`Name` in `21`, `Skip intro`/`Skip outro` in `27`, `Pairing code or link` in `31`); sensitive pairing input uses `SecureField`. (Missing AX name counted once under `AX-01`.) |
| `CTRL-04` | **N/O** | — | Invalid-input field validation and locale numeric edge cases were not exercised in runtime captures. |
| `CTRL-05` | **N/O** | — | Pressed states of custom buttons (`PlayerPill`, Play circles) were not captured mid-press. |
| `CTRL-06` | **pass** | — | `toolbar.more` pull-down groups secondary Episode commands while primary Play/Add actions remain directly visible (`02`, `03`, `16`). |
| `CTRL-07` | **pass** | — | Search explicitly names scope (`Search This List`, `Search Library`, `Search Episodes` in `02`, `13`, `23`); no displayed search history; explicit Clear button & Esc. |
| `CTRL-08` | **N/O** | — | No long-running operation (>1 s progress/cancel) was captured; code implements `OPMLImportProgress` and Cancel menu items. |
| `DATA-01` | **N/O** | — | Quit/crash draft preservation was not exercised in the VM tour (Library edits persist via SQLite store). |
| `DATA-02` | **N/A** | — | Feature absent by design: autosaving Library database app, not an explicit-save document app with dirty close dots. |
| `DATA-03` | **N/A** | — | Feature absent by design: not an `NSDocument` app with macOS Revert To / Versions browser. |
| `DATA-04` | **pass** | — | Playlist removal reverses via `Undo Remove from Playlist` (`41b → 44`) and exposes `Redo Remove from Playlist` (`44`, `45`), wired to `⌘Z`/`⇧⌘Z` (`EpisodeEditingViews.swift:612,616`, `MacTextUndo.swift`). |
| `DATA-05` | **pass** | — | `44-delayed-entry-undo` visibly restores Row 3 and offers `Show Restored Entries`, which selects and reveals it in `45-revealed`. |
| `DATA-06` | **N/O** | — | App relaunch restoration was not executed in the tour (`WindowRestoration.swift` saves `@SceneStorage("PodList.windowContext.v1")`; within-session Inspector preference overwrite is tracked under `FLOW-01`). |
| `DATA-07` | **N/O** | — | OPML Import/Export system file dialogs were not opened in the tour. |
| `DATA-08` | **N/A** | — | Feature absent by design: Library database app, not a multi-document file editor. |
| `DLG-01` | **pass** | — | Routine playlist removal executes immediately with Undo (`41b-removed`), not a confirmation alert; code alerts are restricted to invalid links and destructive/recovery confirmations. |
| `DLG-02` | **N/O** | — | No runtime alert was triggered/captured in the tour. |
| `DLG-03` | **N/O** | — | No runtime alert was triggered/captured in the tour. |
| `DLG-04` | **pass** | — | `New Playlist` sheet (`21`, `22`, `m13–m15`, `t13–t15`) places default `Create Playlist` trailing, `Cancel` safe exit leading, and supports Esc and `⌘.` (`PodListSheet.swift`, `PlaybackKeyboardGuard`). |
| `DLG-05` | **N/O** | — | No destructive alert was triggered/captured in the tour. |
| `DLG-06` | **pass** | — | `New Playlist` sheet opens one at a time at a usable size across all widths (`21`, `t13`, `m13`), blocking only its parent window. |
| `DLG-07` | **pass** | — | `New Playlist` sheet pairs `Cancel` and `Create Playlist` (`21`, `PodListSheet.swift`), never showing Cancel + Done + Back together. |
| `DLG-08` | **N/O** | — | `Add Podcasts` utility panel was not opened/captured in the tour. |
| `DLG-09` | **N/O** | — | Sleep Timer and Playback Speed popovers were not captured open in the tour. |
| `DRAG-01` | **N/O** | — | Drag-and-drop flows were not captured in the round-24 tour (`NativeEpisodeTable.swift` and `LibraryDrops.swift` implement intra-list drag, OPML/URL drops, and menu equivalents). |
| `DRAG-02` | **N/O** | — | Runtime drag move vs. Option-copy semantics were not captured (`NativeEpisodeTable.swift:764` checks `.option`). |
| `DRAG-03` | **N/O** | — | Runtime undo of a completed drop was not captured. |
| `DRAG-04` | **N/O** | — | Multi-item drag representation fidelity was not captured at runtime. |
| `DRAG-05` | **N/O** | — | Drag image onset (~3 pt), insertion cues, and failed-drop feedback were not captured at runtime. |
| `DRAG-06` | **N/O** | — | Autoscroll during drag and post-drop destination selection were not captured at runtime. |
| `DRAG-07` | **N/O** | — | Single-motion select-and-drag and inactive-window drags were not captured at runtime. |
| `EDIT-01` | **pass** | — | `menus.txt` leads `Edit` with `Undo`/`Redo`; `MacTextUndo.swift` and `PlaylistEditingModel` name the operation (`Undo Remove from Playlist` / `Redo Remove from Playlist` in `41b`/`44`/`45`). |
| `EDIT-02` | **N/O** | — | `menus.txt` includes `Cut`, `Copy`, `Paste`, `Delete`, `Select All` in standard order and `Delete` removes an Entry (`41b`), but clipboard Cut/Copy/Paste/Select All were not exercised. |
| `EDIT-03` | **fail** | **major** | `Edit › Search Library` binds `⌘F` above `Edit › Find › Find…` (`menus.txt`, `LibraryCommands.swift:183-195`), shadowing standard text Find (`⌘F`). |
| `EDIT-04` | **pass** | — | `menus.txt` exposes `Spelling and Grammar`, `Substitutions`, `Transformations`, `Speech`, `AutoFill`, `Start Dictation…`, and `Emoji & Symbols`. |
| `EDIT-05` | **N/O** | — | Copied pasteboard representations (text + URL) were not inspected at runtime (`EpisodePasteboardProviders.swift` implements them in code). |
| `EXTRA-01` | **N/A** | — | Feature absent by design: PodList has no menu bar extra (`PodListMac.swift`). |
| `EXTRA-02` | **N/A** | — | Feature absent by design: no menu bar extra. |
| `EXTRA-03` | **N/A** | — | Feature absent by design: no menu bar extra. |
| `EXTRA-04` | **N/A** | — | Feature absent by design: no menu bar extra. |
| `FILE-01` | **pass** | — | `menus.txt` exposes `New Window`, `New View…` (`⌘N`), `New Playlist…` (`⇧⌘N`), `Open in New Window`, `Add Podcasts…` (`⇧⌘A`), `Import OPML…` (`⌘O`), `Export OPML…`, and `Close` (`⌘W`) in standard order. |
| `FILE-02` | **N/A** | — | Feature absent by design: Library database app without recent-document file list. |
| `FILE-03` | **pass** | — | `menus.txt` includes `Close` (`performClose:`) and `Close All` (`closeAll:`); `⌘W` closes Settings cleanly (`PodListUITour.swift:220`). |
| `FILE-04` | **N/A** | — | Feature absent by design: no `Duplicate` / document `Export As…` workflow. |
| `FILE-05` | **N/A** | — | Feature absent by design: podcast library/player with no printing workflow. |
| `FLOW-01` | **fail** | **major** | `LibraryToolbarSearch` +60 pt expansion shifts toolbar items `−60.0 pt` (`09 → 10`, `t08 → t09`) and overflows them (`−45.0 pt` in `41b → 42b` at 1180 pt; `−32.0 pt` in `m08 → m09` at 760 pt); unprompted delayed Undo completion (`42b → 44`) reopens Inspector shrinking table width by `270.0 pt` and shifting columns `−270.0 pt`; tab switch (`17 → 18`) shifts toolbar actions `+228.0 pt`. |
| `FLOW-02` | **N/O** | — | Full keyboard-focus trace was not recorded (`README.md`), and toolbar overflow in `42b` prevented live typing in Search during late completion. |
| `FLOW-03` | **N/O** | — | Toolbar overflow in `42b` prevented `"Inflation"` from entering the Search field before delayed Undo released, so late-completion preservation of active input was not directly observed. |
| `FLOW-04` | **N/O** | — | Follow-ups (`Undo Remove from Playlist`, `Show Restored Entries`, `Redo Remove from Playlist`) are fully visible in `library.status` at 1180 pt (`41b`, `44`, `45`), but no Undo/error follow-up was tested at minimum width `760 pt`. |
| `FLOW-05` | **pass** | — | Side-by-side panels (Sidebar/Detail/Inspector in `03`/`t03`/`m03`; Now Playing Chapters+Details/Up Next in `25`/`26`/`t16`/`m16`) align on shared top edges and heights within 1 pt. |
| `FLOW-06` | **pass** | — | No empty section shells or vanishing tips/examples blocks observed across all 178 captures. |
| `FLOW-07` | **pass** | — | Main actions maintain consistent placement across sibling screens at each tested width (`01–32`, `t01–t17`, `m01–m17`). |
| `FMT-01` | **N/A** | — | Feature absent by design: no formatted-text editing; `Format` menu properly omitted. |
| `FMT-02` | **N/A** | — | Feature absent by design: no formatted-text editing. |
| `FOOT-01` | **N/O** | — | No bundle size, launch time, or idle CPU/memory measurements recorded. |
| `FOOT-02` | **N/O** | — | No physical-hardware scroll hitch or hang trace recorded (`README.md`). |
| `HELP-01` | **pass** | — | `menus.txt` places `Help` trailing with `PodList Help`, which opens task documentation (`PodListHelp` in `ConnectionViews.swift:100-146`). |
| `HELP-02` | **pass** | — | `menus.txt` preserves system `_SC_SEARCH_FIELD` and `_SC_RESULTS_TABLE` above `PodList Help`, separator, and one supplementary item (`Getting Started`). |
| `KEY-01` | **N/O** | — | Full Keyboard Access end-to-end traversal across all controls was not exercised in the VM tour. |
| `KEY-02` | **fail** | **major** | `Edit › Search Library` claims `⌘F` (`LibraryCommands.swift:183-195`, `KeyboardShortcuts.swift:41`), shadowing standard `Edit › Find › Find…` (`⌘F`). |
| `KEY-03` | **pass** | — | Custom commands use `⌘`, `⇧⌘`, `⌥⌘` (`KeyboardShortcuts.swift`, `LibraryCommands.swift`, `PlaybackCommands.swift`); the only Control shortcut is system-supplied `⌃⌘S` (Show/Hide Sidebar), allowed under the 2026-11-17 KEY-03 rule. |
| `KEY-04` | **pass** | — | Visible focus rings confirmed (`Name` in `21`, `Play puts an Episode` in `27`, `Search This List` in `10`, player artwork in `m11`); `Shift-Cmd-N` focuses `Name` in 5/5 runs (p75 161.3 ms Light / 149.7 ms Dark). |
| `KEY-05` | **pass** | — | Shortcuts in `KeyboardShortcuts.swift` and `PodListHelp` use standard `⌃⌥⇧⌘` order and upper-character symbols (`⌘+`, `⌘−`, `↩`, `←`, `→`). |
| `KEY-06` | **N/O** | — | International keyboard layouts were not tested (note `⌘[` for `Back to Library` in `MenuCommandActions.swift:48` as an implementation risk on non-US layouts). |
| `KEY-07` | **N/O** | — | Page Up/Down, Home/End, and Space scrolling were not exercised in the tour (bare Space is documented for Play/Pause on Library lists). |
| `KEY-08` | **pass** | — | `PodListHelp` (`ConnectionViews.swift:114-142`) supplies an in-app Keyboard Shortcuts table, documents bare-key Space/Return accelerators, and `PlaybackKeyboardGuard` keeps them from intercepting text entry. |
| `LIST-01` | **pass** | — | Hierarchical sidebar uses `NSOutlineView` (`outline`); flat Episode, Entry, and Timeline lists use `NSTableView` (`table`). |
| `LIST-02` | **pass** | — | Multi-column headings (`Episode`, `Published`, `Length`, `State`, `Entry`, `Position`, `Date`) are concise Title Case nouns without punctuation; single-column `Upcoming Entries` has a contextual heading. |
| `LIST-03` | **N/O** | — | Column-header sorting is not offered; columns are configured resizable (`NativeEpisodeTable.swift:412`), but runtime divider dragging was not captured. |
| `LIST-04` | **fail** | **minor** | Every `Date` cell in `Listening Timeline` tail-truncates (`Dec 27, 2026 at 9:21 A...` in `light/19-timeline.png` & `dark/19-timeline.png`), hiding AM/PM because `NativeEpisodeTable.swift:422` uses `ideal: 150` while ~745 pt sits empty in the Episode column. |
| `LIST-05` | **N/O** | — | Sidebar disclosure collapse/persistence across sessions and Option-click descendant expansion were not tested in the tour. |
| `LIST-06` | **pass** | — | Sidebar and Episode/Entry lists persistently highlight the active selection with clear focused vs. unfocused distinction (`01–24`, `t01–t15`, `m01–m15`). |
| `LIST-07` | **N/O** | — | Click selection and Down Arrow navigation verified (`03`, `07`, `09`, `t03–t08`, `m03–m08`), and code implements type-select and double-click/Return activation (`NativeEpisodeTable.swift`), but runtime type-select and double-click opening were not captured in the round-24 runs. |
| `MENU-01` | **pass** | — | `menus.txt`: exact macOS menu bar order (`PodList · File · Edit · View · Podcast · Saved Views · Episode · Playlist · Controls · Window · Help`). |
| `MENU-02` | **pass** | — | Complete menu-bar parity for all toolbar, player-bar, sidebar, and object context commands verified across `menus.txt` and `MenuCommandActions.swift`. |
| `MENU-03` | **pass** | — | Unavailable commands remain visible and dimmed in `menus.txt`; toggles reflect state with checkmarks or action titles (`Hide Sidebar`, `Play`/`Pause`, `Show/Hide Inspector`). |
| `MENU-04` | **pass** | — | Concise Title Case verb phrases with proper `…` where further input is required (`Settings…`, `New View…`, `Go to Time…`, `Rewind to Here…`). |
| `MENU-05` | **fail** | **minor** | `Controls → Playback Speed → This Podcast` (`menus.txt`, `PlaybackSpeedItems.swift:22-30`) nests a second-level submenu inside a submenu, exceeding the one-level limit. |
| `MENU-06` | **N/O** | — | No custom Option-key menu alternates beyond standard macOS system alternates (`Close All`, `Minimize All`, `Zoom All`, `Arrange in Front`) were observed. |
| `PTR-01` | **N/O** | — | Context menus were not captured open in the round-24 tour (`EpisodeTableContextMenu.swift` implements object-specific menus). |
| `PTR-02` | **N/O** | — | No open context menu screenshot was captured. |
| `PTR-03` | **N/O** | — | Pointer cursor shapes and trackpad swipe gestures were not captured at runtime. |
| `PTR-04` | **N/O** | — | Hover tooltips were not captured at runtime (code supplies concise `.help(...)` tooltips across controls). |
| `PTR-05` | **N/O** | — | Secondary-clicking an unselected row was not captured in the tour. |
| `RESP-01` | **N/O** | — | Timed runs used a SwiftPM debug build in a 4-vCPU VM (`VirtualMac2,1`), not physical audience hardware (`README.md`). In that VM debug run, 10/14 p75 values exceeded 200 ms (up to 653.4 ms); physical-hardware release timing is required. |
| `RESP-02` | **N/O** | — | No 120 fps keystroke recording or Instruments drag/resize hitch trace was recorded (`README.md`). |
| `SET-01` | **pass** | — | App-wide options live in Settings (`27–32`); podcast/playlist options live on the Podcast page (`23`) or in `Subscription Settings…` / `Playlist Settings…`. |
| `SET-02` | **pass** | — | No duplicated accessibility/scrolling preferences; `Theme` offers `System` (default), `Light`, `Dark` per the 2026-11-15 rule (`29-appearance.png`, `LibrarySettingsScreens.swift:158`). |
| `SET-03` | **pass** | — | Multi-pane Settings window keeps its noncustomizable 6-pane toolbar visible and selected, sizes cleanly to each pane (`262–664 pt`), and dims minimize/zoom controls (`27–32`). |
| `SET-04` | **pass** | — | Settings titles match the active pane (`Playback`, `Playlists and Podcasts`, `Appearance`, `Help`, `Server`, `Automation` in `27–32`); last pane persists via `@AppStorage("PodList.settingsPane")`. |
| `SET-05` | **pass** | — | Ordinary Settings changes apply live with no Save/Apply/OK commit step (`27–32`). |
| `SET-06` | **N/O** | — | Settings remaining closed on relaunch was not tested in the tour (fixed-size zoom control is dimmed in `27–32`). |
| `SIDE-01` | **pass** | — | Leading source-list sidebar visible by default at 1180 pt (`01`) and 960 pt (`t01`). |
| `SIDE-02` | **pass** | — | Flat 1-level grouped source list (section header → destinations), within the 2-level limit. |
| `SIDE-03` | **pass** | — | Hidden sidebar (`m01`, `m03`) is restorable via toolbar `Show Sidebar` button, `View › Show/Hide Sidebar`, and `⌃⌘S` (`menus.txt`, `m02-view`). |
| `SIDE-04` | **pass** | — | Sidebar persistently highlights the active destination in all browse captures (`01–24`, `t01–t15`, `m01–m15`). |
| `SIDE-05` | **pass** | — | Crisp thin (0.5–1 pt) split dividers remain visible across all widths (`01–24`, `t01–t15`, `m01–m15`). |
| `SIDE-06` | **N/O** | — | Changing macOS system sidebar size was not tested in the VM (`MacWindow.swift:344` keeps `.macTextScale` at 1 on the sidebar so macOS owns it; creation buttons sit at section tops above the bottom edge). |
| `START-01` | **pass** | — | Opens directly into populated `Subscriptions` Library (`01-subscriptions.png`) with immediate usable content. |
| `START-02` | **N/O** | — | First-launch `Getting Started` skip/relaunch persistence was not exercised in the tour (`Getting Started` stays findable in `Help` menu and `Settings › Help`). |
| `START-03` | **N/O** | — | `Getting Started` and `PodList Help` windows were not captured as screenshots in the tour. |
| `START-04` | **pass** | — | Zero unsolicited permission prompts at launch or during browsing/playback/settings flows (`01–32`, `t01–t17`, `m01–m17`). |
| `START-05` | **N/A** | — | Feature absent by design: no system privacy permission prompts required by PodList’s Mac flows. |
| `START-06` | **pass** | — | No forced account wall; `WelcomeView` (`ConnectionViews.swift:38`) provides `Start on This Mac` standalone mode alongside optional server pairing. |
| `START-07` | **N/A** | — | Feature absent by design: no app-managed user account creation (local/self-hosted server pairing with `Disconnect`). |
| `SYS-01` | **N/O** | — | Runtime Shortcuts/Siri execution was not tested in the VM (`AppIntents.swift` implements full `PlayIntent`, `PauseIntent`, `PlaybackIntent`, `PlayEpisodeIntent`, `PlayInPlaylistIntent`, and entities). |
| `SYS-02` | **N/O** | — | Runtime vended Services execution was not tested (`PodListMac.swift:179` vends `addToPodList` Service). |
| `SYS-03` | **N/O** | — | Runtime `podlist://` deep-link opening was not tested (`PodListMac.swift:127` handles `podlist://` links). |
| `SYS-04` | **N/O** | — | Runtime system Share sheet was not captured in the round-24 tour (`ShareLink` and `NSSharingServicePicker` wired in code). |
| `SYS-05` | **N/O** | — | Runtime Spotlight search was not tested (`SpotlightIndex.swift` implements Core Spotlight indexing for release builds). |
| `SYS-06` | **N/O** | — | Share extension / browser handoff was not tested in the VM (`PodListShare` target present in `Package.swift`). |
| `SYS-07` | **N/A** | — | Feature absent by design: no Dock badge or live minimized preview required/claimed. |
| `TEXT-01` | **N/O** | — | Cocoa text bindings (`⌃A/E/K/Y/T`, `⌥`-arrow, `DefaultKeyBinding.dict`) were not exercised in the VM tour (`PlaybackKeyboardGuard` delegates editable text to `interpretKeyEvents`). |
| `TEXT-02` | **N/O** | — | Runtime system text replacements, smart quotes/dashes, and spelling corrections were not exercised in the tour. |
| `TOOL-01` | **pass** | — | Leading sidebar/Back + title/subtitle, central/trailing playlist tabs + Episode actions + Search + Inspector toggle follow macOS toolbar zones (`01–26`). |
| `TOOL-02` | **fail** | **major** | At **default `1180 × 760 pt`** width in a Playlist (`42b-pending-query`, `44-delayed-entry-undo`, `45-revealed`, Light & Dark), focusing `Search This List` overflows both trailing essentials (`Search This List` and `Hide/Show Inspector`) into `more toolbar items` (`>>`). Same overflow at `760 pt` (`m02-view`, `m09-filter`, `m11-playlist`) breaks `⌥⌘F` list filtering. |
| `TOOL-03` | **pass** | — | Toolbar groups remain compact (≤3–4 functional groups), cleanly separating segmented text tabs, icon actions, search, and inspector toggle with fixed spacers. |
| `TOOL-04` | **pass** | — | Common toolbar controls use borderless standard SF Symbols (including symbolic Back chevron), with no competing multi-tinted toolbar buttons. |
| `TOOL-05` | **pass** | — | Window frame uses toolbar items; switches, pop-ups, and body buttons reside cleanly inside content/Settings bodies. |
| `TOOL-06` | **N/O** | — | Toolbar is non-customizable and cannot be hidden via `View`; Sidebar and Inspector both have toolbar, menu, and keyboard routes back. |
| `TYPE-01` | **pass** | — | SF Pro at standard macOS text styles (`13 pt` default body, ≥10 pt minimum, deliberate role hierarchy, tabular digits). |
| `TYPE-02` | **pass** | — | Legible Regular–Bold weights throughout; no thin/ultralight UI labels. |
| `TYPE-03` | **pass** | — | System font (SF Pro) used consistently for body and captions, scaling via `MacTextSizePreference`. |
| `TYPE-04` | **N/O** | — | Standard controls meet Mac target sizes (`24–56 pt`), while custom `.plain`/`.borderless` text links (`PodcastNameLinkButton` `16.0 pt`, `Show Description` `18.5 pt`, `Open Active Playlist` `18.5 pt`) and transient `Add 5 minutes` (`17.0 pt`) have AX heights <20 pt; per `README.md` and `TYPE-04`, pointer hit regions remain unobserved without hit-offset tests. |
| `TYPE-05` | **pass** | — | Multiline text (`24-description`, `26-details`, `18-history`, `27-settings-playback`) uses comfortable leading (>120%). |
| `TYPE-06` | **pass** | — | Reading text (`24-description` ~68–76 chars/line; `26-details` Show Notes with `.lineSpacing(3)`) keeps comfortable measure and ≥120% line spacing. |
| `TYPE-07` | **pass** | — | No all-caps prose, no combined bold+italic, underline restricted to hovered/focused links (`m11-playlist.png`, `PodcastNameLinkButton`). |
| `TYPE-08` | **pass** | — | Typographic punctuation (`…` U+2026, `’`, `–`, `−`, `×`) verified across all 178 AX trees and frozen sources; zero ASCII `...` in UI strings. |
| `VIEW-01` | **pass** | — | `menus.txt` `View` exposes `Show Tab Bar`, `Show All Tabs`, `Hide Sidebar`, `Bigger`/`Smaller`/`Actual Size`, `Show Inspector`, `Show Description`, `Listening Stats`, and `Enter Full Screen`. |
| `VIEW-02` | **pass** | — | `Hide/Show Sidebar`, `Show/Hide Inspector`, and `Show/Hide Description` reflect current visibility; appearance/view controls live in `View` and window management in `Window`. |
| `WIN-01` | **pass** | — | Standard working close/minimize/full-screen traffic lights on Library windows; close active and minimize/zoom dimmed on Settings windows (`27–32`). |
| `WIN-02` | **N/O** | — | Inactive-window state (another app frontmost) was not captured; within-window unfocused lists properly use secondary gray selection highlights (`03`, `06`, `42b`). |
| `WIN-03` | **fail** | **major** | At minimum supported size **`760 × 552 pt`** (`m03-click`, `m11-playlist`, `m02-view`, `m16-player`, Light & Dark), the 2-row `162 pt` floating `PlayerBar` (29% of window height) slices through Inspector `Published`/`Length`, covers Inspector Play + 5 action buttons, leaves `Position`/`Not downloaded on this Mac` clipped below its bottom margin, and truncates `Market Hours` to `M...` (`m11-playlist`). At `1180 pt` (`03`, `17`), Inspector text peeks below the player bar’s 14 pt bottom gap; at `960 pt` (`t16-player`), Inspector digits peek beside expanded Now Playing. |
| `WIN-04` | **pass** | — | Window titles concisely identify the view/playlist/pane (`Subscriptions`, `New this week`, `Default`, `Commute`, `Market Hours`, `Playback`, `Server`), never just the app name. |
| `WIN-05` | **pass** | — | Floating `PlayerBar` satisfies all four macOS 27 playback-bar clauses: playback controls & now-playing info only; full `Controls` menu parity (`menus.txt`); playback errors mirrored in top subtitle (`Playback stopped`, `MacWindow.swift:879`); and scroll clearance via `playbackBarScrollClearance()` / `safeAreaPadding(.bottom)` verified on sidebar in `m05-away.png`. |
| `WIN-06` | **N/O** | — | Native full-screen entry/exit was not captured in the tour (`View › Enter Full Screen` is present in `menus.txt`). |
| `WIN-07` | **pass** | — | `File › Open in New Window` and sidebar context menu `Open in New Window` expose multi-window opening for Views and Playlists (`menus.txt`, `MacWindow.swift:698,722`). |
| `WIN-08` | **pass** | — | `File › New Window` (`⌥⇧⌘N`) and `WindowGroup("PodList", id: "library")` support simultaneous Library windows; secondary tasks use sheets, Settings, and a utility window. |
| `WIN-09` | **N/O** | — | Empty title-bar dragging, double-click zoom/minimize, and full-screen traffic-light reachability were not tested in the tour. |
| `WIN-10` | **N/O** | — | Live resize reflow latency and edge/corner hit-region reliability were not traced in the tour. |
| `WMENU-01` | **pass** | — | `menus.txt` `Window` menu includes separate `Minimize`, `Zoom`, `Fill`, `Center`, `Move & Resize`, and `Bring All to Front`. |
| `WMENU-02` | **N/O** | — | `Zoom` toggle between content-appropriate size and user size was not exercised in the tour. |
| `WMENU-03` | **pass** | — | `menus.txt` lists open Library window (`Commute (3 Entries)`) in the bottom document-window section, keeping modal sheets out of that list. |

---

## 4. Category Scores, Platform-Fit Breakdown, and Caps

### Platform-Fit Signal Summary (Side-by-Side vs. Apple Podcasts & Font Book on macOS 27.2)

- **Looks — 7.8:** `L1` Native, `L2` Native, `L3` Adapted (native controls + custom `PlayerPill` missing Show Borders & borderless Server `SecureField`), `L4` Native, `L5` Native, `L6` Native (non-Multicolor runtime N/O), `L7` Native, `L8` Native, `L9` Native (cramped under 2-row player at 760 pt), `L10` Adapted (current 27.2 edge-to-edge sidebar & `.regular` glass; `PlayerPill` ignores Show Borders; Reduce Transparency/Increase Contrast runtime N/O), `L11` Native.
- **Behaves — 8.2:** `B1` Adapted (complete 11-menu command index; minor 2-level submenu `MENU-05`, `⌘F` shadowing `EDIT-03`), `B2` Native, `B3` Adapted (`⌘F` overrides Find), `B4` Adapted (full text menus + `PlaybackKeyboardGuard`; runtime Cocoa bindings N/O), `B5` Adapted (arrow/shortcut nav observed; Full Keyboard Access N/O), `B6` Adapted (native `NSMenu` in code; runtime right-click N/O), `B7` Adapted (multi-window & `@SceneStorage`; relaunch N/O, `WIN-03` narrow-window clipping & `TOOL-02` default-width overflow), `B8` Adapted (code drag/Option-copy; runtime N/O), `B9` Native (App Intents, Spotlight, Services, `podlist://`, Share, MCP/CLI), `B10` Native (named Undo/Redo, `PodList Help` + Help search), `B11` N/O.
- **Uncapped Platform fit:** `(7.8 + 2 × 8.2) / 3 = 8.07 → 8.1` (Strong) → **capped at 6.9** by `EDIT-03`, `TOOL-02`, and `WIN-03` (all major).

### Ten Rubric Categories (Overall Scored Last)

| # | Category | Score | Cap / Band Limit | Anchor & Key Evidence | Principles |
|---:|---|---:|---|---|---|
| 1 | **Typography** | **7.9** | None | **Strong.** Crisp SF Pro Mac text styles, tabular digits, real typographic punctuation (`…`, `’`, `–`, `−`, `×`), comfortable Show Notes/description leading, and 100%–200% Text Size scaling (`02`, `24`, `26`, `29`). Kept below Exemplary by severe Episode-title tail-truncation whenever Inspector opens (`03`, `t03`, `m03`), universal AM/PM truncation in `Listening Timeline` `Date` (`19-timeline`, `Dec 27, 2026 at 9:21 A...`), and 1-line Show Notes clipping in narrow Now Playing (`dark/m16-player`). | `hierarchy`, `craft`, `accessibility` |
| 2 | **Hierarchy** | **7.4** | None | **Strong.** Clear Mac three-pane order (sidebar → list → Inspector), restrained single accent, quiet chrome, zero promotional banners (`01`, `02`, `16`). Pulled down from upper Strong by the 2-row `162 pt` floating player dominating 29% of `760 × 552 pt` and slicing through the Inspector (`m03`, `m11`), Inspector text peeking below the bottom player margin at `1180 pt` (`03`, `17`), and Inspector digits peeking behind expanded Now Playing at `960 pt` (`t16-player`). | `content-first`, `hierarchy`, `simplicity-not-minimalism` |
| 3 | **Spacing & density** | **7.1** | None | **Strong.** Calm personal-library Mac density (`43 pt` two-line Episode rows, `32 pt` sidebar rows, `225 pt` sidebar, auto-sized `640 pt` Settings panes). Kept near the bottom of Strong by unbalanced column allocation (`State` and `Episode` carry wide empty space while titles in `03`/`t03` and `Date` in `19-timeline` truncate), cramped vertical room above the 2-row player at `760 × 552 pt` (`m03`, `m11`), and `16–18.5 pt` AX heights on custom `.plain` inline text links. | `hierarchy`, `craft`, `conventions` |
| 4 | **Color & contrast** | **6.3** | **Capped at 6.9** (`APPEAR-03`, `APPEAR-04` major) | **Competent (capped).** Strong custom secondary ink (`5.33–6.29:1` Light, `5.46–6.05:1` Dark), dark readable brand text (`#9DB1FF`, `7.66:1`), and clean Light/Dark/System support (`02`, `16`, `23`, `29`). Capped and penalized by Dark Settings selected tab labels at **1.71:1–1.73:1** (`dark/27`, `29`, `31` — below the 2.5:1 Dark floor), Light Now Playing `Open Active Playlist` at **3.92:1** (`light/25`), Light toolbar subtitles at **3.95:1** (`light/02`), and `PlayerPill` controls showing `diff_px = 0` under Show Borders (`borders-light/03`, `borders-dark/03`). | `color-restraint`, `accessibility`, `conventions` |
| 5 | **Iconography** | **8.2** | None | **Strong.** Coherent SF Symbols throughout at optically matched weights, standard meanings, explicit accessible names on every icon-only button (`Subscription Settings…`, `Refresh Podcast`, `Edit View…`), and clear non-color playback marks (`02`, `03`, `16`, `t03`). Minor visual similarity between `Add to a Playlist` and `Up Next` glyphs keeps it below Exemplary. | `conventions`, `craft`, `plain-language` |
| 6 | **Consistency & polish** | **6.3** *(stability: **5.8 Light / 5.8 Dark**)* | **Band-limited to 6.9** (`FLOW-01` major → stability 5.8) | **Competent (band-limited).** Strong visual craft in hairline dividers, concentric corners, inactive-list gray recession (`03`, `06`), dimmed Settings min/zoom (`27–32`), and vertically stable `library.status` (`dy = 0.0` in `41b–45`). Stability sub-score sits at **5.8** in both Light and Dark due to `LibraryToolbarSearch` `−60 pt` shifts and default-width overflow (`42b`, `m09`), unprompted Inspector reopen (`−270 pt` columns in `42b → 44`), explicit Hide Inspector overridden on return/arrow (`04→06`, `08→09`), `+228 pt` tab-switch toolbar shift (`17→18`), and 5 cross-screen inventory mismatches. | `craft`, `conventions`, `stability` |
| 7 | **Clarity** | **8.0** | None | **Strong.** Self-evident domain vocabulary, specific action verbs, explicit search scopes (`Search This List`, `Search Library`, `Search Episodes`), helpful empty states (`11`, `18`), visible state summaries, and complete in-app `PodListHelp` shortcut reference. Held below Exemplary by `COPY-04` mixed Settings capitalization (`30-help`), passive-looking gray `Open Active Playlist` (`25`), and the invisible borderless `Pairing code or link` field box (`31-server`). | `plain-language`, `feedback`, `discoverable-commands` |
| 8 | **Platform fit** | **6.9** *(uncapped 8.1: Looks 7.8 / Behaves 8.2)* | **Capped at 6.9** (`EDIT-03`, `TOOL-02`, `WIN-03` major) | **Competent (capped from Strong 8.1).** Genuinely Mac-native menu bar, AppKit table, 6-pane live Settings window, multi-window support, and deep macOS integration (App Intents, Spotlight, Services, `podlist://`). Capped at 6.9 by `TOOL-02` default-width toolbar overflow (`42b`), `WIN-03` narrow-window overlap/slicing (`m03`, `m11`), and `EDIT-03` `⌘F` shadowing `Edit › Find › Find…`. | `conventions`, `discoverable-commands`, `stability` |
| 9 | **Interaction & feedback** | **4.9** *(uncapped ~7.0)* | **Capped at 4.9** (`AX-01` blocker; `KEY-02` major) | **Weak (capped by blocker).** Named Undo/Redo with `Show Restored Entries`, immediate `New Playlist` focus (`p75 150–161 ms`), and rich keyboard shortcuts. Capped at **4.9** by the `AX-01` blocker (`SecureField` in `Settings › Server` has empty AX name in all 4 captures) and hurt by Inspector overriding explicit Hide (`04→06`, `08→09`, `42b→44`), toolbar overflow eating `Search` clicks (`42b`, `m09`), `⌘F` shadowing Find (`KEY-02`), and 289–653 ms VM debug latencies needing physical-hardware verification. | `keyboard-efficiency`, `forgiveness`, `feedback`, `user-control`, `direct-manipulation` |
| 10 | **Overall** | **6.7** | **Capped at 6.9** (`4.9 + 2.0`) | **Competent.** Serves its podcast-library task with rare native Mac breadth and visual restraint, closely approaching Strong Mac apps in uncapped craft. Held down most by the **`AX-01` blocker** (capping Interaction & feedback at 4.9 and Overall at 6.9), followed by the default-width toolbar overflow (`TOOL-02`/`FLOW-01`), Inspector auto-reopening after dismissal, Dark Settings tab contrast (`1.71–1.73:1`), and narrow-window `PlayerBar` overlap (`WIN-03`). | All above |

### Separation of Observed Behavior, Implementation Risks, and Preferences

- **Observed behavior (verified in captures, AX trees, pixel measurements, and `menus.txt`):**
  - `AX-01` blocker: unnamed `SecureField` in `light/dark/borders-*` `31-server.txt:10` and doubled `nowPlaying.section` label.
  - `TOOL-02` / `FLOW-01`: `LibraryToolbarSearch` +60 pt expansion shifts toolbar items `−60 pt` (`09→10`, `t08→t09`) and overflows `Search` + `Inspector` into `>>` at default `1180 pt` (`42b`, `44`, `45`) and `760 pt` (`m09`).
  - `FLOW-01` / Inspector stability: explicit Hide Inspector overridden on return (`04→06`, `t04→t06`, `m04→m06`), Down Arrow (`08→09`), and unprompted delayed Undo completion (`42b→44`, `−270 pt` column shift).
  - `APPEAR-04`: Dark Settings selected tab labels `1.71–1.73:1`; Light `Open Active Playlist` `3.92:1`; Light toolbar subtitles `3.95:1`.
  - `APPEAR-03`: Custom `PlayerPill` buttons (`Off`, `1×`, `2 next`) have `diff_px = 0` under Show Borders (Light & Dark).
  - `WIN-03`: 2-row `162 pt` `PlayerBar` slices Inspector metadata and covers Inspector action buttons at `760 × 552 pt` (`m03`, `m11`); Inspector text peeks below bottom bar at `1180 pt` (`03`, `17`); Inspector digits peek behind expanded Now Playing at `960 pt` (`t16-player`).
  - `EDIT-03` / `KEY-02`: `Edit › Search Library` claims `⌘F` above `Edit › Find › Find…`.
  - `LIST-04` (`19-timeline` `Date` truncates AM/PM), `MENU-05` (2-level submenu `Controls → Playback Speed → This Podcast`), `COPY-04` (mixed Settings Help/toggle capitalization).
- **Implementation risks (from frozen source inspection & VM debug timings — not yet proven as physical-device failures):**
  - **Responsiveness (`RESP-01`/`FOOT-02`):** In the VM debug run, `Sidebar → New this week` (`533.8 / 623.2 ms`), `Shift-Cmd-N → New Playlist sheet` (`567.9 / 653.4 ms`), `Select Episode → Inspector opens` (`323.4 / 289.9 ms`), and even `Input → selection handled` (`125.8–183.0 ms`) exceed 200 ms. Needs Instruments release profiling on physical Mac hardware to separate debug/VM overhead from main-thread work.
  - **Reduce Motion (`APPEAR-05`):** `LibraryToolbarSearch` (`MacWindow.swift:1429`) animates width unconditionally (`.animation(.easeInOut(duration: 0.18), value: isExpanded)`) without reading `@Environment(\.accessibilityReduceMotion)`.
  - **International shortcuts (`KEY-06`):** `Back to Library` uses `⌘[` (`MenuCommandActions.swift:48`), which requires `Option` on many non-US keyboard layouts.
  - **Narrow-width follow-up wrapping (`FLOW-04`):** Three-part status rows (`Undone: Remove from Playlist` + `Show Restored Entries` + `Redo Remove from Playlist` = `~493 pt` in `44-delayed-entry-undo.txt`) were untested at `760 pt` with Inspector open (`490 pt` list width).
  - **Untested accessibility modes:** Increase Contrast, Reduce Transparency, non-Multicolor system accents, and VoiceOver output are implemented in code (`MacGlass.swift`, `MacAppearance.swift`) but unobserved at runtime.
- **Preferences (non-scoring taste notes, kept out of caps and verdicts):**
  - Whether `Play` vs. `Queue` row icons appear persistently vs. on hover only; whether `Podcast` / `Saved Views` / `Episode` / `Playlist` stay four separate menus vs. fewer menus; and keeping PodList’s cobalt blue accent and domain nouns capitalized (`Episodes`, `Playlists`, `Views`) are deliberate character choices.

---

## 5. Priority Diagnosis and Minimal Candidate Recommendations

### Single Priority Target (Ordered Strictly per `CRITIQUE.md` Step 4)

- **Target:** **`AX-01` (Blocker)** — Unlabeled `SecureField("Pairing code or link")` in `Settings › Server` (plus the trivial sibling `AX-01` doubled label `"Now Playing Section, Now Playing Section"` on `nowPlaying.section`).
  - *Why this target first:* Under `CRITIQUE.md` Step 4, a checklist **blocker** always takes priority over major failures. `AX-01` is the sole blocker in the entire 169-item audit; it alone caps **Interaction & feedback at 4.9** and **Overall at 6.9**.
- **Anti-pattern:** SwiftUI grouped-form accessibility split (closest catalog match: *Keyboard/accessibility afterthought* in a grouped `Form`; visually compounded by an unbordered empty input row in `31-server.png`).
- **Root cause:** In [LibrarySettingsScreens.swift:187,207](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/apps/apple/Sources/PodListUI/LibrarySettingsScreens.swift#L187-L207), `ServerSettingsScreen` renders `SecureField("Pairing code or link", text: $app.pairingInput)` inside `.formStyle(.grouped)` without `.accessibilityLabel("Pairing code or link")`. Just like SwiftUI’s grouped-form `Toggle` (already worked around at line 24 of `AutomationSettingsScreen`) and `Server Address` (worked around with `LabeledContent` + `.labelsHidden()` + `.accessibilityLabel("Server Address")` at lines 199–205), macOS splits `SecureField`'s title into an unassociated `staticText` and leaves the `XCUIElementType(50)` (`secureTextField`) with an empty accessible name (`label=""`, `title=""`, `value=""`, `identifier=""`) in all four Server captures (`light/31-server.txt:10`, `dark/31-server.txt:10`, `borders-light/29-settings-server.txt:10`, `borders-dark/29-settings-server.txt:10`). Meanwhile, [NowPlayingSheet.swift:529-533](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/apps/apple/Sources/PodListUI/NowPlayingSheet.swift#L529-L533) attaches `.accessibilityLabel("Now Playing Section")` to a `Picker("Now Playing Section", ...)` that already exposes its title as an accessible name, producing `"Now Playing Section, Now Playing Section"`.
- **Nearest exemplar & contrast:** `Things` General Settings ([20-settings-general.png](file:///Users/sarvagnan/Documents/UI_Guidelines/examples/screenshots/things/20-settings-general.png)) and `PodList`’s own `Server Address` field six lines above (`LibrarySettingsScreens.swift:199-205`), where every form control carries a single clear accessible name and an unmistakable input area (`CLAR-04` / `accessibility`).

### Minimal Candidate Changes (1–3 Options)

#### Candidate 1 (Recommended — Minimal Pattern Match)
- **What changes:** In `ServerSettingsScreen` ([LibrarySettingsScreens.swift:187,207](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/apps/apple/Sources/PodListUI/LibrarySettingsScreens.swift#L187-L207)), mirror the adjacent `Server Address` field: wrap `SecureField` in `LabeledContent("Pairing code or link")` with `SecureField("", text: $app.pairingInput, prompt: Text("Code or pairing link")).labelsHidden().accessibilityLabel("Pairing code or link").accessibilityIdentifier("settings.pairingInput")`. Remove the redundant `.accessibilityLabel("Now Playing Section")` on the `Picker("Now Playing Section", ...)` in [NowPlayingSheet.swift:532](file:///Users/sarvagnan/Documents/PodcastClient/podlist-grading/mac-round-24/evidence/apps/apple/Sources/PodListUI/NowPlayingSheet.swift#L532) (verify single-name output in XCUI snapshot).
- **Principle served:** `accessibility` (`AX-01`), `plain-language`.
- **Measurable outcome:** In `31-server.txt` and `29-settings-server.txt` (Light & Dark, default & Show Borders), `XCUIElementType(50)` reports `label="Pairing code or link"` (non-empty, single name) and `nowPlaying.section` reports `"Now Playing Section"` once; `AX-01` moves from **fail (blocker)** to **pass**, lifting the **4.9** Interaction & feedback ceiling (to 6.9 pending `KEY-02`, or ~7.0+ once `KEY-02` is resolved) and lifting the **6.9** Overall ceiling.
- **Tradeoffs & regression check:** Adding a visible prompt makes the empty input region discoverable for sighted users without adding a box, provided the prompt text meets contrast (or stays a clear placeholder beside the persistent `Pairing code or link` label); verify in Light, Dark, and Show Borders that `LabeledContent` keeps exact row height (`341 pt` pane height unchanged) and right-edge alignment with `Server Address`.
- **Character preserved:** Touches no signature elements; keeps the native grouped Settings pane, domain copy, and cobalt accent intact.

#### Candidate 2 (Strict 1-Line Accessibility Fix)
- **What changes:** Keep the existing `SecureField("Pairing code or link", text: $app.pairingInput)` declarations at `LibrarySettingsScreens.swift:187,207` and append only `.accessibilityLabel("Pairing code or link")` (matching the `Toggle` workaround in `AutomationSettingsScreen:24`), plus remove the doubled `.accessibilityLabel` at `NowPlayingSheet.swift:532`.
- **Principle served:** `accessibility` (`AX-01`).
- **Measurable outcome:** Same `AX-01` pass on `XCUIElementType(50)` (`label="Pairing code or link"`) and `nowPlaying.section`, lifting the 4.9 / 6.9 blocker caps with zero pixel changes in any screenshot.
- **Tradeoffs:** Smallest possible diff and zero visual layout risk, but leaves the empty `Pairing code or link` row visually blank on the right half (`31-server.png`, `borders-dark/29-settings-server.png`) so sighted and Show Borders users still see no field affordance until clicking into blank space. Also verify SwiftUI does not double the spoken label (`"Pairing code or link, Pairing code or link"`) as the comment on line 200 warns for `TextField`.
- **Character preserved:** Zero visual change; all five signature elements untouched.

#### Candidate 3 (Accessibility + Visible Input Boundary)
- **What changes:** Apply Candidate 1 **plus** `.textFieldStyle(.roundedBorder)` on the `SecureField` (matching `WelcomeView` at `ConnectionViews.swift:24` and `Skip intro`/`Skip outro` in `27-settings-playback.png`).
- **Principle served:** `accessibility` (`AX-01`), `feedback`, `conventions`.
- **Measurable outcome:** Fixes the `AX-01` blocker, gives `Pairing code or link` a visible control boundary in default and Show Borders captures (`31-server.png`, `29-settings-server.png`), and brings it into visual consistency with `Playback` Settings’ bordered text fields.
- **Tradeoffs:** Adds a bordered field inside a grouped macOS Settings card where `Server Address` is read-only static text when connected; slightly denser visually when paired, though clearly distinguishing editable input from read-only status.
- **Character preserved:** Keeps the native macOS Settings pane and all five signature elements untouched.

### Reasons to Leave the Surrounding Design As It Is

- **Do not redesign the Settings window or Server pane layout.** The 6-pane toolbar Settings window (`27–32`) is already a strong native Mac surface (`SET-01`–`SET-05` all pass, dimmed min/zoom, auto-sized panes, live application). Leaving the grouped `Form` structure intact avoids churn on an infrequent configuration surface.
- **Do not replace the core Mac layout or visual identity.** Once the `AX-01` blocker is repaired, the next highest-leverage small surgical fixes (for subsequent rounds, outside this single Step 4 target) are all local refinements inside PodList’s existing character:
  1. Remove the `+60 pt` search-field expansion or give `Search` a fixed width / higher overflow priority (`TOOL-02` / `FLOW-01`), and stop `openInspectorForSelection()` from overwriting an explicit `Hide Inspector` (`04→06`, `08→09`, `42b→44`).
  2. Lighten the Dark `AccentColor` fill slightly (within `#3652D0`’s cobalt hue per `color.md`) or keep white-on-fill ≥4.5:1 while bringing Dark Settings tab labels above the `2.5:1` floor, raise `Open Active Playlist` above `4.5:1`, and add `@Environment(\.accessibilityShowButtonShapes)` to `PlayerPill` (`APPEAR-04`, `APPEAR-03`).
  3. Keep `PlayerBar` single-row (or more compact) at `760 pt` and align its horizontal extent or Inspector bottom padding so content isn’t sliced at `760 × 552 pt` (`WIN-03`).
  4. Resolve `Edit › Search Library` (`⌘F`) vs. `Edit › Find › Find…` (`EDIT-03` / `KEY-02`), widen `Listening Timeline` `Date` column (`LIST-04`), flatten `Playback Speed → This Podcast` (`MENU-05`), and unify Settings Help button capitalization (`COPY-04`).
