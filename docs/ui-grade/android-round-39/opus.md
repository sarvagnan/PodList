# PodList Android — round 39 independent grade (Opus review sub-agent)

Reviewer: Claude Opus 5.5, acting as the review sub-agent. Method: UI_Guidelines at `0c0e8dd`, which I verified: `CRITIQUE.md`, `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md` (Android sections and "Reading fold transitions"), `guidelines/color.md`, `guidelines/principles.md`, `guidelines/exemplars.md`, and `research/android-platform.md`.

Evidence: frozen `podlist-grading/android-39`. All 22 evidence manifests pass `shasum -c`, the digest prefixes match the BRIEF, and all 280 files of `frozen/` and all entries of `retest/SHA256SUMS` verify.

**Prior exposure.** The session-start hook showed a ~2 KB preview of the `bd prime` output, which listed memory titles such as android-build-lulu and android-emulator-hang. A later hook preview showed further memory items. Neither contained any PodList score or grade. I did not open the full persisted hook output. I read no other review, past grade, UI-GRADE.md, issue or history. Nothing outside the BRIEF, the frozen evidence and UI_Guidelines informed these scores.

---

## Calibration (14 numbers)

The seven visual categories, scored before looking at PodList:

| Screenshot | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity |
|---|---|---|---|---|---|---|---|
| `examples/screenshots/things/02-project-headings.png` | 9.0 | 9.1 | 9.0 | 8.0 | 8.5 | 8.6 | 9.0 |
| `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png` | 7.6 | 7.0 | 7.2 | 7.4 | 5.8 | 6.6 | 7.6 |

The means are 8.74 for Things and 7.03 for BBEdit. Both fall within the gallery's bands for these two images.

---

## Frame

- **Task.** Find Episodes through Views and the Library, put them in Playlists, and listen through a persistent player that keeps your place across devices.
- **Target.** Three Android targets:
  - Phone: 1080×2400 at 420 dpi, which is 411 dp wide (compact).
  - Tablet: 2560×1600 at 320 dpi, which is 1280 dp wide (large).
  - Book-style foldable: inner display 2076×2152 at 390 dpi (852 dp, expanded) and cover display 1080×2424.
- **Era.**
  - Behaviour evidence: emulator on Android 16 / API 36 (Google APIs x86_64, SwiftShader).
  - Settled visuals: APKsim on Android 17 / API 37. In `comparison.tsv`, all 93 anchors have max_dp ≤ 0.41 and none is missing, so the APKsim visuals stand for settled states.
  - Build: compileSdk 37.2, targetSdk 37, minSdk 34, Compose BOM 2026.09.00, Material 3 1.4.0. Current build.
  - Debug APK 0.1.0, SHA-256 `4f9b6908…d39e`. The retest reinstalled the same APK.
  - Settings exercised: Light, Dark, 200% font, system contrast at High (`contrast 1.0`), rotation, fold postures (book, tabletop, closed, flat), and a freeform window on the tablet.
- **Posture.** Sovereign for browsing and queue management, with a transient player.
- **Audience.** Perpetual intermediates: people who already listen to podcasts.
- **Nearest exemplar.** Google's own Material 3 apps (Calendar, Keep) for the frame. Things, for calm list craft.
- **Character.** Five signature elements:
  - PodList blue `#2b50c8` (fixed by the owner).
  - Three destinations: Views, Playlists and Library (fixed by the owner).
  - "View" terminology (fixed by the owner).
  - An artwork-led player with no visible podcast or Episode name (fixed by the owner).
  - A current-Entry row marked by a tint, a leading bar and the label "Current Entry".
- **Owner decisions** (frozen `docs/design/android.md`, 9–10 Nov 2026):
  - No names in the players.
  - Delete without confirmation: it moves the item to Trash with Undo.
  - Unsubscribe needs two taps.
  - Undo and Redo share one top-bar position.
  - Audio effects are unavailable when the server needs an update.

  I score the effects of these decisions but don't propose undoing them.

## Flows

**Tasks run** (from the emulator matrix and batch logs):

| Flow | What it covers |
|---|---|
| F1 | Playlists → queue → play/pause → expanded player → Sleep → Entries → mini player; the Entry actions menu; History and Timeline |
| F2 | Library → Podcast → Episode → Add from the detail page; return, Add and dismiss; directory |
| F3 | Views → a View → New View → return |
| F4 | Player base → expanded → Sleep → Up next → Switch Playlist choices → mini player |
| F5 | Search ("quiet") → Save as a View |
| F6 | New Playlist draft → rotation (phone/tablet) or close to cover (fold) → restored. Background-and-reopen only, not a kill (extra.log: "after kill 4974/5181/5200") |
| F7 | Selection, Ctrl+A, Back |
| F8 | Playlist tabs: Entries, History, Listening Timeline |
| F9 | Real process death, then reopen. Phone PID 12177 → none → 12404; tablet 12292 → 12505; fold 14500 → 14734 |
| F10 | Duplicate-name validation → Enter → Ctrl+Z → Ctrl+Shift+Z → system contrast → Tab and Shift+Tab traversal in light, dark and 200% → Help and Shortcuts |

Further runs:
- Settings, audio and trim runs, including Undo/Redo of Trim silence "Gentle".
- Reveal: double toggles on Normalize and Mono with Undo/Redo; the Swipe-right picker.
- Fallback: a no-cover server; a 503 during Home/resume; Ctrl+P twice; Ctrl+F and then the R key; Play next; Commute switch; Back with the keyboard showing.
- The toolbar supplement (18–20).

**Widths:**
- Phone: 411 dp portrait and 914 dp landscape.
- Tablet: 1280 dp landscape, 800 dp portrait, and a freeform window of 388 dp (`tablet/probes/11-window-request`: `sw388dp w388dp`).
- Fold: inner 852 dp in flat, book and tabletop postures; cover 411 dp.

**Appearances:** light, dark, 200% font and system high contrast, on all three targets.

**Timed runs:** none valid. RESP-01, RESP-02 and FOOT-02 are N/O on emulators.

**Measurements:** `measurements.log` and `focus-measurements.log`. The editing bounds for "Weekend" and "Outdoors" match before and after rotation, fold and kill. For example, phone `editing/23` and `editing/25` are both `(42,346,1038,587)`.

**Flow failures:** none. In every frame strip, no core element moved except when the person caused it:
- The commit bar rides the keyboard by design: Discard/Create at y=1407 with the keyboard and y=2227 without.
- Undo or Redo icons appear in the top bar to the left of the existing actions. The trailing actions keep their places.

**Fold transitions** (`fold/behaviour/03-0…03-3` and `07-0…07-3`, read per the fold-transition rule):
- The final states are correct, and playback continued throughout: 0:35 (book) → 0:59 (tabletop) → 1:10 (closed) → 1:28 (flat).
- The emulator logged "display rotation is 3, wanted 1" twice for tabletop. That is rig noise; the final state was verified at (2152, 2076).

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Views (root) | none | sync error snackbar, bottom above the mini player, "The server couldn't sync. Showing local data." + **Try again** | none | top-bar Undo/Redo icon (trailing, before +) | "No Subscriptions yet. Subscribe to podcasts to fill Views with their Episodes." + tonal **Add podcasts** | none | row Play (trailing) | Getting started card: three numbered steps, **Hide** at top-trailing; later found in Settings › Help |
| View / Search | none | none seen | none | top-bar icon | "1 Episode" count; Save as a View (text button under the field) | none | row Play | field label "Search the Library" |
| Library / Podcast | none | none seen | none | top-bar icon | "No Subscriptions yet. Add podcasts to start your Library." + tonal **Add podcasts** | none | row Play; subscribed check (green) in the top bar | Show podcast details (link) |
| Episode detail | snackbar "Added 1 Entry to “Default”" + Undo | none seen | none | snackbar + top-bar icon | n/a | none | full-width filled **Resume** | Show notes |
| Playlists / Playlist | snackbar "Created Playlist “Outdoors”" + Undo; "Restored Playlist …" + Undo | none seen | none | snackbar Undo / Redo; top-bar icon | "This Playlist has no Entries yet." + tonal **Find Episodes**; History: "No History yet. Finish an Episode from Entries to build it." + tonal **Show Entries** | none | row Play from here; pencil = Playlist settings | Timeline explainer line: "Tap a listening moment to review what Rewind would change…" |
| Now Playing / Entries | none | none seen | Switch Playlist menu ("Switch and play") | top-bar icon in the sheet header | n/a | none | filled Play/Pause (centre) | artwork tooltip (designed); 1/4 badge |
| Add sheet | snackbar after commit | none | radio list; note "Already in this Playlist. Moving the Entry keeps your progress." | snackbar | n/a | none | tonal **Play next** / **Play last** (bottom-trailing) | inline note |
| New Playlist editor | navigates to the new Playlist + snackbar | inline under the field, red: "There’s already a Playlist called “Default”." Create is disabled | none | n/a (Discard draft) | n/a | none | filled **Create Playlist** (bottom-trailing, rides the keyboard) | field label "Name" |
| Settings | snackbar "Changed Volume boost to On" + Undo; "Changed Trim silence to Gentle" + Undo; "Restored Trim silence to Off" + Redo | APKsim only (protocol-11 server): "Audio effects unavailable – Update your PodList server…"; Trim silence "Off · Server update required" | none | snackbar + top-bar icon | n/a | the server-update notice above | none (changes apply live) | Help: Getting started, Keyboard shortcuts |
| Listening stats | none | none | none | top-bar icon | "No listening yet. Play an Episode and it’s counted here…" + tonal **Find something to play** | none | none | info button per stat (seeded run) |

**Mismatches:**
1. **Tab name.** The same Playlist tab is "Listening Timeline" at default size and "Timeline" at 200% font and in narrow panes. Seen in `phone/feedback/13-large-tab`, `fold/large/12…`, and APKsim at 100%. One tab, two names.
2. **Sheet commit styles.** The Add sheet commits with tonal buttons (Play next / Play last). The Sleep sheet uses a filled **Start timer**, and the Trim, Swipe and Shortcuts sheets use a filled **Done**. This is defensible, because Add offers two equal choices, but it's a visible style split between sheets.

Otherwise each kind of message has one place and one wording. Confirmations and Undo always use the bottom snackbar with an `Undo`/`Redo` action, mirrored by the top-bar icon. Empty states always pair one sentence with one tonal button. The error colour appears only on field errors.

## Checklist

### Totals

| Target | Coverage | pass | fail | N/O | N/A |
|---|---|---|---|---|---|
| Phone | 73.6% | 52 | 1 | 19 | 9 |
| Tablet | 75.7% | 56 | 0 | 18 | 7 |
| Fold | 75.7% | 56 | 0 | 18 | 7 |

**How tablet and fold differ from the phone:**
- PTR-03 passes on both: right-click opens a context menu at the row (`tablet/behaviour/11-right`, `fold/behaviour/11-right` with Play now / Add to a Playlist / Select Episode), and hover is shown (`11-hover`). It is N/O on the phone, where no pointer was used.
- SIDE-03 and SIDE-04 pass on both. They are N/A on the phone, which has no panes.
- TYPE-05 fails only on the phone, in landscape.

**Failures by severity:**
- **major — TYPE-05 (phone only).** In landscape Now Playing, the utility label "Episode · Nov 5 · 37:20" is clipped at both edges: the "N" of "Nov" and the final "0" of "37:20" are cut off (`phone/behaviour/03-rotated.png`; node `[1886,737][2122,949]`, a 236 px = 90 dp cell). This is the default font size after rotation, so resizing loses part of a control label.
  - I count this once, under TYPE-05. I don't also fail WIN-03: the window as a whole adapts (rail plus side-by-side player), and the one defect is a text-layout problem inside one control.
  - Tablet (`tablet/behaviour/02-expanded`, `04-restored`), fold tabletop (`fold/behaviour/03-1-tabletop`) and all 200% frames wrap the same label onto two whole lines.

**Per-ID verdicts** (P = pass, F = fail, N/O, N/A). Where all three targets agree, one verdict is shown.

| ID | Verdict | Evidence |
|---|---|---|
| FLOW-01 | P | Edit bounds match across rotation, fold and kill (`measurements.log`). Undo/Redo icons are added leading, and the trailing actions hold. |
| FLOW-02 | P | The draft caret stays at the end through fold-close (`fold/editing/24-f6-03-closed`). Search kept "quiet" while results arrived (`fold/probes/14–16`). |
| FLOW-03 | P | Cover search query kept through result load (`fold/probes/15-cover-query`, `16-cover-results`). Sync error arrives as a snackbar without touching fields (`fallback/phone/2b-error`). |
| FLOW-04 | P | Snackbars sit above the mini player and nav (`phone/feedback/03-enter`, `04-undo`). The inline field error is directly under the field. |
| FLOW-05 | P | Tablet and fold list and detail top bars share a row (`tablet/behaviour/05-library`). |
| FLOW-06 | P | Empty sections show an empty state with an action, never a bare heading (`phone/probes/08-f8-02-history`, `21-empty-library`). |
| FLOW-07 | P | Main actions sit consistently: filled pills in sheets and editors at bottom-trailing; row Play trailing. |
| KEY-01 | P | Tab reaches the rail, tabs, top-bar actions and buttons. Enter submits; Ctrl+P, Ctrl+F, Ctrl+A, Ctrl+Z and Ctrl+Shift+Z all work. No trap. |
| KEY-04 | P | Tab, then Tab, then Shift+Tab: History → Listening Timeline → History (`feedback.log` 09–11). The focus ring passes in light (outline 5.55:1 against the fill), dark (8.98:1) and high contrast (10.25:1) (`focus-measurements.log`). |
| KEY-06 | N/O | Not observed. |
| KEY-07 | N/O | Not observed. |
| KEY-08 | P | The Keyboard shortcuts sheet is under Settings › Help (`phone/feedback/17-shortcuts`). The bare R key typed into the search field ("Ctrl+F after typing [('r', True)]"). |
| DLG-01 | P | No alerts for routine actions. Delete moves to Trash with Undo (owner choice). |
| DLG-02 | N/O | No alert observed. |
| DLG-03 | N/O | No alert observed. |
| DLG-04 | N/O | No alert observed. |
| DLG-05 | N/O | No alert observed. |
| DLG-07 | P | Sheets have Done or a single commit plus the drag handle and Close sheet. Never Cancel + Done + Back. |
| DLG-09 | P | The overflow and Switch Playlist menus are anchored to their sources and form a single layer (`phone/large/12-f1-03-actions`, `05a-switch-choices`). |
| CTRL-02 | N/A | No checkbox hierarchies. |
| CTRL-03 | P | Outlined labels persist: "Name", "Minutes", "Server address", "Search the Library", "Podcast name or feed address". |
| CTRL-04 | P | Inline duplicate-name error with Create disabled. Minutes field sized for its input. |
| CTRL-05 | P | Hover and pressed states (`tablet/behaviour/11-hover`). Prominence comes from fill and tone. |
| CTRL-06 | P | Overflow menus hold related commands. Play, Add, Star and Download stay visible outside the menu. |
| CTRL-07 | P | Search names its scope: "Search the Library" versus "Search Episodes" on the Podcast page. No history kept. |
| CTRL-08 | N/O | No long operation observed. |
| LIST-01 | N/A | No tabular data. |
| LIST-02 | P | Lists carry contextual headings: "5 Episodes", "Latest Episodes", "Stream", "Now in “Default”". |
| LIST-03 | N/A | No column sorting. |
| LIST-04 | N/A | No dense multi-column rows. |
| LIST-05 | N/A | No disclosure rows. |
| LIST-06 | P | Nav, rail and list-pane selection keep a tint and leading bar. Radios mark the chosen option. |
| LIST-07 | N/O | Arrow keys in lists not exercised. |
| DATA-01 | P | The "Outdoors" draft survived a real process death on all three targets (F9). The "Weekend" draft survived rotation and fold. |
| DATA-04 | P | Ctrl+Z / Ctrl+Shift+Z and the top-bar icon reverse and reapply: create → Trash → restore (`phone/feedback/04`, `05`, `14`); Trim Gentle ↔ Off; Normalize and Mono doubles (`reveal/*`). |
| DATA-05 | P | Undo shows its result. Redo reopens the restored Playlist; Undo of Trim scrolls Settings to the changed row (`reveal/phone/02-undo`). |
| DATA-06 | P | After the kill, the app reopened on the same editor with the draft. |
| DRAG-01 | P | Drag handles on Entries, plus Move up / Move down in the Entry menu. |
| DRAG-03 | N/O | Drag not exercised. |
| DRAG-05 | N/O | Drag not exercised. |
| DRAG-06 | N/O | Drag not exercised. |
| PTR-03 | Phone N/O · Tablet P · Fold P | Right-click context menu at the clicked row; hover state on the row and Play. |
| PTR-04 | P | Tooltips on focus or hover: "Back", "Subscription settings", "New Playlist" (`phone/behaviour/09-tab`, `10-second-tab`; `phone/feedback/04-undo`). |
| APPEAR-03 | P | The app follows the system contrast level. Measured on `phone/feedback/06` → `07` → `08`: accent `#2b50c8` (6.46:1) → `#002781` (12.40:1); secondary `#46464f` (8.86:1) → `#1b1b21` (16.27:1); then it reverts. Source: `PodListTheme` in `frozen/.../MainActivity.kt:233–254` listens to `UiModeManager` contrast. Tablet and fold frames change in the same way. |
| APPEAR-04 | P | All measured pairs pass in light, dark and high contrast. See "Measured contrast" below. |
| APPEAR-05 | N/O | Remove animations not exercised. |
| APPEAR-09 | P | One Material Symbols set with outlined/filled nav pairs; 15/30 skip glyphs match the text weight. |
| APPEAR-10 | P | Controls are separated from content by tone (mini-player surface, tonal pills) and outlines. |
| APPEAR-11 | P | No partial or white frames among ~245 frames, including mid-posture captures. |
| TYPE-02 | P | Roboto, Regular and Medium only. |
| TYPE-03 | P | Body 14 sp; label sizes raised to 14 sp; scales with font size. |
| TYPE-05 | Phone **F** (major) · Tablet P · Fold P | See failures above. At 200%, all three keep hierarchy, with no clipping of fully visible text (`*/large/*`). |
| TYPE-06 | P | Prose (show notes, settings descriptions) stays within pane widths of ≤ 90 characters on the tablet. |
| TYPE-07 | P | No all-caps text. |
| TYPE-08 | P | Curly quotes and apostrophes throughout: “Default”, There’s, it’s. |
| COPY-01 | P | Specific verbs and consistent View, Playlist, Entry and Episode terms. Minor: Listening Timeline versus Timeline. |
| COPY-02 | P | "The server couldn't sync. Showing local data." + Try again; field-specific duplicate-name error. |
| COPY-03 | P | Every empty state has one next step. |
| COPY-04 | P | Sentence-case tooltips. Title Case is used consistently for product nouns. |
| COPY-05 | N/A | No generated content. |
| AX-01 | P | 549 emulator XML trees scanned, every clickable node checked. All have names, except slivers of rows clipped at a viewport or keyboard edge (1 on tablet, 9 on fold, 6–117 px tall). Their fully visible twins are named. Player tiles own their full name, e.g. "Episode · Nov 5 · 37:20". |
| AX-02 | P | The current row has a tint plus a leading bar plus "Current Entry" text. Errors are text. Selection uses checkboxes. |
| AX-04 | P | Non-gesture routes for drag (Move up/down) and swipe (menu actions). |
| AX-05 | P | No autoplay. Every playback state has visible controls. |
| START-01 | P | Views shows content immediately; welcome screen first (`*/setup/01-welcome`). |
| START-02 | P | Getting started can be hidden, stays hidden (`phone/probes/20b-hide`, `20g`), and is findable in Settings › Help. |
| START-03 | P | The guide steps lead to actions ("Add podcasts"); Timeline explainer. |
| START-04 | N/O | No permission prompt observed. |
| START-05 | N/O | No permission prompt observed. |
| START-06 | P | "Start on this device" needs no account. A server is optional. |
| START-07 | N/A | No account creation. |
| EDIT-02 | P | Ctrl+A selects all Episodes in selection mode ("5 selected"). Text fields keep their own editing. |
| EDIT-05 | N/O | Copy not exercised. "Share Episode" is present. |
| WIN-03 | P | Phone portrait/landscape, tablet landscape/portrait/388 dp freeform, and fold inner/cover all adapt. The one clipped label is counted under TYPE-05. |
| TOOL-06 | P | Hide Entries ↔ Entries; Getting started Hide → Settings › Help. |
| SIDE-03 | Phone N/A · Tablet P · Fold P | Hide Entries has a visible way back (the Entries tile) and is reachable with Tab. |
| SIDE-04 | Phone N/A · Tablet P · Fold P | The list pane keeps its selection, e.g. "Deep Field" tinted with a leading bar while the detail shows its Episodes. |
| SET-01 | P | One Settings place. Per-podcast options sit on the Podcast page (sliders icon). |
| RESP-01 | N/O | Emulator. |
| RESP-02 | N/O | Emulator. |
| FOOT-02 | N/O | Emulator. |

**N/O (phone):** KEY-06, KEY-07, DLG-02, DLG-03, DLG-04, DLG-05, CTRL-08, LIST-07, DRAG-03, DRAG-05, DRAG-06, PTR-03, APPEAR-05, START-04, START-05, EDIT-05, RESP-01, RESP-02, FOOT-02. Tablet and fold: the same list without PTR-03.

**N/A (phone):** CTRL-02, LIST-01, LIST-03, LIST-04, LIST-05, COPY-05, START-07, SIDE-03, SIDE-04. Tablet and fold: the same list without SIDE-03 and SIDE-04.

**Instrumentation tests.** The initial run on every target was 9 tests with 2 failures: `UiStabilityTest.playerIconNamesBelongToClickablePlatformNodes` and `enlargedPlayerIconNamesBelongToClickablePlatformNodes`. Both expected the name exactly "Episode", while the tile is named "Episode · date · duration". `retest/assertion.diff` updates the expectation to `episode_with_duration`, and the retest passed 9/9 on all three targets with the same APK digest. I treat this as a stale test assertion, not an app defect, and it caps nothing.

**Measured contrast (APKsim pixels, WCAG).**
- Light:
  - Text `#1b1b21` on `#faf8ff`: 16.27
  - Secondary `#46464f`: 8.86
  - Accent text `#2b50c8`: 6.46 on the page, 6.18 on `#f4f3fc`, 5.97 on the current-row tint `#efeffc`
  - White on the blue fill: 6.81
  - Remaining track `#777680`: 3.66 on the mini player, 4.07 on the seek track
  - Field outline: 4.25
  - Unchecked checkbox edge on the selected-row tint: 3.14 (phone) and 4.39 (tablet) (`measurements.log`)
- Dark:
  - Secondary `#c7c5d0`: 10.89
  - Accent `#b8c4ff`: 10.1–10.93
  - Icon on the accent fill: 8.43
  - Resume text `#002781` on `#b8c4ff`: 7.70
  - Remaining track `#918f9a`: 4.50 / 5.39

No failures. The 3.14 checkbox edge is the closest to its 3:1 threshold.

## Android signals

Codes: (S) screenshot, (R) running app on an emulator profile named above.

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native (S) | Native (S) | Native (S) | Bottom bar with 3 equal destinations and pill indicator; rail at ≥600 dp. Up only on inner screens. Actions stay in the top bar, not mixed with destinations. |
| L2 Visual language | Native (S) | Native (S) | Native (S) | Consistent Material 3 with a fixed PodList blue seed. Plain M3; Expressive is not used and isn't needed. |
| L3 Density, text, frame | Adapted (S/R) | Native (S/R) | Native (S/R) | 48 dp targets (the tree scan found no fully visible control under 48 dp). Labels 14 sp. Edge to edge, with the mini player and commit bar clear of the gesture area and keyboard. 200% handled. Phone landscape clips one label at 100%, hence Adapted. |
| B1 System navigation | Native (R) | Native (R) | Native (R) | System Back hides the keyboard first, then leaves Add podcasts for Views (`fallback/phone/15-1`, `15-2`). Sheets, then player pages, then collapse, then the back stack, per the design. |
| B2 Preferences and access | Native (R) | Native (R) | Native (R) | TalkBack names everywhere (AX-01). Text scales to 200%. Appearance "System default" plus Light/Dark. Follows the system contrast level. |
| B3 System surfaces and lifecycle | Native (R) | Native (R) | Native (R) | Draft restored after a real process death. "Share Episode" is a system share. Notification channels and permissions not observed. |
| L4 Uses the window | — | Native (S) | Native (S) | Rail plus ListDetailPaneScaffold; bounded sheets of ~550 dp; text fields and editors with a max width; welcome screen in a centred ~528 dp column. |
| B4 Input parity | — | Native (R) | Native (R) | Visible focus, Ctrl shortcuts, right-click menu, hover. |
| B5 Windowing and transfer | — | Native (R) | Native (R) | The 388 dp freeform window switches to a compact layout with the bottom bar and keeps the Playlist (`tablet/probes/11-window-request`, `12-full`). Rotation and posture keep the task. |
| B6 Connected displays | — | N/O | N/O | Not exercised. |
| L5 Fold-aware layout | — | — | Native (R) | Book posture splits the player's artwork and controls at the hinge. Tabletop puts the list in the top half and detail below the fold (`07-1-tabletop`). In the player, artwork sits above the fold and seek bar and controls below, with the hinge at y≈1038 in the gap (artwork ends ≈1000, seek ≈1265 px; `03-1-tabletop`). |
| B7 Fold continuity | — | — | Native (R) | Draft and caret survived close/open (F6). Playback continued 0:35 → 1:28 across four postures. Podcast detail kept on the cover (`07-2-closed`). |
| B8 Cover and inner displays | — | — | Native (R) | The cover gets its own compact layout with the bottom bar, in light, dark and large (`fold/probes/11-closed`, `11a`, `11b`, `13–16`). |

| Target | Looks | Behaves | Platform fit = (L + 2B)/3 |
|---|---|---|---|
| Phone | 8.4 | 8.6 | **8.5** |
| Tablet | 8.6 | 8.7 | **8.7** |
| Fold | 8.7 | 8.8 | **8.8** |

No Platform-fit-mapped check (DLG, LIST, WIN, TOOL, SIDE, SET, EDIT) fails, so no cap applies.

**Side-by-side test** (against Gmail, Keep and Settings):
- Nothing imported from iOS: no iOS-style back chevron or iOS-style switches.
- The only deliberate departures are the owner's choices: no titles in the mini or expanded player, and Undo/Redo as a top-bar icon in addition to the snackbar. The second is uncommon on Android but adapted. It shares one slot and carries a labelled tooltip ("Undo: Move Playlist “Outdoors” to Trash").

## Scores

Stability sub-score by appearance: light 8.3, dark 8.3, 200% 8.1. The lowest (8.1) sets the band (Strong), so it doesn't limit Consistency & polish.

### Phone

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | **6.9** (capped from 7.8) | Roboto M3 scale with clear title/body/label steps. Label styles lifted to 14 sp. Curly punctuation. 200% keeps hierarchy. Capped by the major TYPE-05 failure: landscape "Episode · Nov 5 · 37:20" clipped at both edges. | legibility, craft |
| Visual hierarchy | 7.8 | The Episode page leads with a full-width filled Resume. Podcast rows put the title first. Now Playing makes the cover and the filled Play the anchors. The current Entry is marked three ways. The nameless player shifts identity onto artwork initials (owner choice). | hierarchy |
| Spacing & density | 7.3 | Consistent 16 dp margins and 48 dp rows. Landscape keeps only ~2.5 list rows visible, because the status bar, top app bar and mini player take ≈54% of the 411 dp height (the rail replaces the bottom bar) (`behaviour/07-rotated`). The Podcast page's first-row progress bar sits ≈20 dp below its metadata, looser than the Views rows. | rhythm |
| Color & contrast | 8.4 | Every measured pair passes in light, dark and high contrast. The contrast level is honoured live. PodList blue is used only for state and the primary action. Green check for subscribed. | contrast, restraint |
| Iconography | 8.0 | One Material Symbols set with outlined/filled nav pairs, legible 15/30 skip glyphs, a playlist-add glyph on rows, and a doc glyph for Episode. | familiarity |
| Consistency & polish | 7.6 (stability 8.3 light/dark, 8.1 at 200%) | One snackbar pattern for every confirmation. Empty states are uniform. Deductions: one clipped label; Listening Timeline vs Timeline; tonal versus filled sheet commits. | craft, stability |
| Clarity | 7.4 | Plain, specific copy (the explanation in the Add sheet, the sync error). The owner's no-names player costs clarity: the mini player shows "DF 2/4" and transport only, so a sighted person can't see what's playing without expanding it and opening Episode. The full name is spoken by TalkBack and shown in the tooltip, so the cost falls on sighted and low-vision people, not screen-reader users. | clarity |
| Platform fit | 8.5 | L 8.4 / B 8.6 as above. | conventions |
| Interaction & feedback | 8.3 | Undo/Redo with standard shortcuts; drafts survive process death; Back is layered correctly; keyboard focus visible in every appearance; recoverable sync error. N/O: drag, timing. | feedback, forgiveness |
| **Overall** | **7.8** | Serves the task well and looks at home beside Google's M3 apps. Held down by the landscape player's clipped label and the nameless player's clarity cost. Cap check: lowest 6.9 + 2.0 = 8.9; not binding. | — |

### Tablet

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.9 | Same scale. Every label wraps cleanly in the three-column player and at 200% (`tablet/large/*`). | legibility |
| Visual hierarchy | 7.9 | List-detail keeps context. The three-column player (queue · artwork · controls) reads left to right. | hierarchy |
| Spacing & density | 7.3 | Bounded sheets and editor. But the mini player spans the 1200 dp content width with its controls packed into a ~400 dp centre cluster, leaving two long empty bands (`tablet/behaviour/05-library`). At 200%, the Episode page's four actions shrink into a 2×2 grid in a wide pane. | rhythm, uses space |
| Color & contrast | 8.4 | Same tokens and measurements. | contrast |
| Iconography | 8.0 | As on the phone. | familiarity |
| Consistency & polish | 7.8 (stability 8.3 light/dark, 8.1 at 200%) | Same patterns, with no clipping. The tab-name and sheet-commit mismatches remain. | craft |
| Clarity | 7.5 | As on the phone, with list-detail adding context (the selected podcast is visible beside its Episodes). | clarity |
| Platform fit | 8.7 | L 8.6 / B 8.7. | conventions |
| Interaction & feedback | 8.4 | Adds right-click, hover and freeform windowing that keeps the task. | feedback |
| **Overall** | **8.1** | Strong M3 tablet app. Held down most by the underused full-width mini player. Cap: 7.3 + 2.0 = 9.3; not binding. | — |

### Fold

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.9 | As on the tablet. Cover and inner both wrap cleanly. | legibility |
| Visual hierarchy | 7.9 | Book and tabletop splits put the right content on each side of the fold. | hierarchy |
| Spacing & density | 7.3 | At 852 dp, the list pane is about ⅓ wide, so at 200% Playlist subtitles wrap to three lines (`fold/large/10-f1-01-playlists`). The mini player is as on the tablet. | rhythm |
| Color & contrast | 8.4 | Same tokens; cover dark verified (`fold/probes/11a-cover-dark`). | contrast |
| Iconography | 8.0 | As on the phone. | familiarity |
| Consistency & polish | 7.8 (stability 8.3 light/dark, 8.1 at 200%) | Postures settle into coherent final states. | craft, stability |
| Clarity | 7.5 | As on the tablet. | clarity |
| Platform fit | 8.8 | L 8.7 / B 8.8. Fold-aware layout and continuity are the strongest of the three. | conventions |
| Interaction & feedback | 8.4 | As on the tablet, plus draft and media continuity across folding. | forgiveness |
| **Overall** | **8.2** | The best-adapted target. Held down most by the pane widths at large text and the mini player. Cap: 7.3 + 2.0 = 9.3; not binding. | — |

## Ranked findings

1. **Major — Phone — Now Playing, landscape**
   - **Evidence:** `phone/behaviour/03-rotated.png`. The crop at x 1880–2400, y 820–1020 shows "Nov 5 · 37:2" with the "N" and the final "0" cut off. Node `[1886,737][2122,949]` is a 90 dp cell.
   - **Check:** TYPE-05 (`legibility`).
   - **Cause:** `LabelledAction` in `frozen/apps/android/app/src/main/kotlin/app/podlist/Selection.kt:94–105` sets `Text(label, textAlign = Center)` with no `maxLines`/`overflow`, inside `Modifier.weight(1f)` with only 4 dp of horizontal padding. `PlayerPresentation.kt:382` puts 4 tiles in a row whenever `compact` is false and the font scale is below 1.5. The date and duration use non-breaking spaces (`Nov\xa05`, `37:20`), so the second line can't wrap and overflows both sides of the centred cell.
   - **Smallest fix:** keep the 2×2 grid whenever a tile would be narrower than ~120 dp. Alternatively, put the duration on its own line (separator `\n` instead of `·`) and add `overflow = TextOverflow.Ellipsis`.
2. **Minor (owner choice; scored, not targeted) — all targets — mini and expanded players**
   - **Evidence:** `phone/behaviour/05-library` mini player "DF 1/4"; `fold/behaviour/03-1-tabletop` cover "DF" with "Episode · Nov 5 · 37:20".
   - **Principle:** clarity. A sighted person can't confirm what is playing without two more steps.
   - **Accessibility cost:** low for TalkBack users, who hear "Now Playing: Deep Field · The quiet edge of the solar system · Entry 1 of 4". Real for low-vision and cognitive users, who must rely on two-letter initials.
   - Not proposed for change, per owner decision.
3. **Minor — Tablet and fold — mini player**
   - **Evidence:** `tablet/behaviour/05-library`, `fold/behaviour/07-3-flat`. A 1200 dp bar with its controls in a centred ~400 dp cluster.
   - **Principle:** uses the window (L4 spirit). Spacing deduction only.
   - **Cause:** the phone layout is centred in a full-width surface.
   - **Smallest fix:** cap the bar at the detail-pane width, or use the space for the seek bar with elapsed and remaining time.
4. **Minor — Phone — landscape lists**
   - **Evidence:** `phone/behaviour/07-rotated`. Only rows 1–2 are fully visible.
   - **Principle:** density. Cause: a fixed top app bar plus the mini player on a 411 dp height.
   - **Smallest fix:** let the top app bar collapse on scroll (`exitUntilCollapsed`) in compact height.
5. **Minor — all targets — Playlist tabs**
   - **Evidence:** "Listening Timeline" versus "Timeline" (`phone/feedback/13-large-tab`, `fold/large/12…`).
   - **Check:** COPY-01 consistency; inventory mismatch.
   - **Smallest fix:** use one name, e.g. "Timeline" everywhere, with "Listening Timeline" as the tab's accessibility label.
6. **Minor — Phone — Podcast page first row**
   - **Evidence:** `phone/behaviour/07-rotated`: metadata ends at y≈462, progress bar at y≈515 (≈20 dp). Also in the APKsim Podcast page.
   - **Principle:** rhythm.
   - **Smallest fix:** align the in-progress bar with the Views rows' spacing.
7. **Watch item — Phone — selection mode**
   - The unchecked checkbox edge measures 3.14:1 on the selected-row tint (`measurements.log`). It passes, but sits close to the 3:1 floor.
   - Using `outline` rather than `outlineVariant` for the box would give room.
8. **Process — all targets — instrumentation**
   - Two stale assertions expected "Episode". They were fixed in the retest and 9/9 passed. Not an app defect.

## Highest-impact design opportunity per target

- **Phone.** Make the landscape player and lists use their height: a size-aware utility grid (which also fixes finding 1) and a collapsing top app bar. Landscape is where the phone currently looks least finished.
- **Tablet.** Turn the full-width mini player into a docked Now Playing bar that uses its width: a seek bar with elapsed and remaining time, plus speed and sleep. It keeps the owner's artwork-led, nameless design and removes the emptiest region on the screen.
- **Fold.** In book posture, offer Now Playing as a pane beside the list instead of a full-screen sheet, so browsing and listening sit on either side of the hinge. The split is already fold-aware.

## Next step

- **Target:** TYPE-05, the only checklist failure and the cause of the phone's lowest category.
- **Anti-pattern:** none named. It's a single overflow bug.
- **Root cause:** a fixed four-across tile row with unwrappable labels and no overflow handling.
- **Change:** a size-aware grid in `PlayerPresentation.kt:382` (two per row when a tile is under ~120 dp), plus `overflow = Ellipsis` in `Selection.kt:103`.
- **Principle:** legibility.
- **Expected effect:** phone Typography loses its 6.9 cap and returns to about 7.8. No regression elsewhere.

## Evidence disclosure and gaps

**Images reviewed.** About 245 distinct frames:
- About 30 at full resolution: the calibration pair, the tablet welcome screen, `fold/behaviour/03-1-tabletop`, `phone/behaviour/03-rotated` and `07-rotated`, plus earlier light, dark and player frames.
- The rest through contact sheets at 200–650 px per frame:
  - APKsim light and dark on all three targets.
  - Emulator behaviour, large, feedback, probes, editing and lifecycle frames.
  - Settings, audio, trim, reveal, fallback, setup and supplement frames.
- Plus 2 magnified crops for the clipping and an IME-edge node.

**Trees relied on.** Some conclusions rest on XML trees or logs rather than pixels alone:
- Process-death PIDs (logs).
- Tab/Shift+Tab focus order.
- Accessible names: a scan of 549 emulator trees.
- Touch-target sizes, from the same scan.
- Playback position across postures.
- Ctrl+F field focus.
- Keyboard visibility on Back.

The tablet and fold editing-log lines are truncated to their first 10 labels, so I confirmed Listening stats from the images.

**N/O gaps:**
- Drag and drop: DRAG-03, -05 and -06 were not exercised.
- No alerts appeared, so DLG-02 to DLG-05 are unobserved, including the owner's two-tap Unsubscribe.
- Remove animations, permission prompts, international layouts, Page Up/Down, list arrow keys, copy representations and connected displays were not exercised.
- All timing checks (RESP-01, RESP-02, FOOT-02) are N/O on emulators.
- F6 was a background-and-reopen, not a kill. F9 supplies the real process-death evidence.
- Notification channels were not observed (part of B3).

**Environment caveats:**
- In APKsim dark captures, every top bar shows an Undo icon, because the appearance was changed inside the app. The BRIEF expects this, and I did not count it.
- APKsim ran against a protocol-11 server ("Audio effects unavailable"). The emulator runs had the effects enabled. Both are owner-designed states.
