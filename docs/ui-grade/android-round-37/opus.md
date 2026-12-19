# PodList Android, round 37: independent grade (Opus)

## Calibration (scored before any PodList image was opened)

| Image | Typography | Hierarchy | Spacing | Color | Icons | Consistency | Clarity | Mean |
|---|---|---|---|---|---|---|---|---|
| Things 02 | 8.8 | 8.6 | 8.7 | 7.8 | 8.3 | 8.4 | 8.4 | 8.43 |
| BBEdit 30 | 6.6 | 6.4 | 6.3 | 6.3 | 5.2 | 6.2 | 6.8 | 6.26 |

These means are near the low end of the Opus reference range (Things 8.13–9.00, BBEdit 6.10–7.29) and below the model averages (8.64, 6.73). Read my PodList numbers as slightly strict.

## Disclosures

- **Guidelines.** The local UI_Guidelines checkout sits at `0c0e8dd`. I exported the brief's `3c214b3` with `git archive` and read only that copy: AGENTS, README, CRITIQUE, rubric, core-checklist, platform-fit (Android), research/android-platform, the grades README and the Android gallery and platform-fit examples.
- **Prior score exposure: none.** The session-start hook injected a `bd prime` memory preview with keys such as `android-build-lulu` and `android-emulator-hang`. It contained no Android round-37 scores, and I did not open the full persisted hook output.
- **Sources not read.** Other reviews, past grades, issues, beads, git history, `BRIEF-draft.md`, `BRIEF-indexed.md`, `audit.log` and the round's check scripts. The one exception is `fallback.py` lines 80–105, which I read only to learn how the fold collapse step was driven.
- **Integrity checks.**
  - All 19 manifests verify, with digest prefixes matching the brief.
  - `source.sha256` passes all 276 entries.
  - `comparison.tsv` has 93 anchor rows. None is missing, and the worst difference is 0.41 dp, below 2 dp. So APKsim `visual` rows stand for the light and dark visuals on all three targets, and no fallback switch was needed.
- **Images.** I opened about 350 distinct frames in contact sheets, roughly 130 phone, 110 tablet and 100 fold, plus the 2 calibration frames. For the other frames of the 857 pairs I relied on their XML or JSON trees and the logs:
  - an accessibility-name pass over every emulator XML (phone 226 files, tablet 218, fold 236);
  - focus-node extraction;
  - pixel contrast sampling with my own script.
  Where a verdict rests on a tree alone, the text says so.
- **Not observable (N/O), as the brief requires.** Physical hinge feel, live TalkBack, physical performance (RESP-01, RESP-02, FOOT-02), timed typing and release footprint.

---

## Frame

| | |
|---|---|
| **Task** | Find Episodes through Views and the Library. Build and play Playlists, with Now Playing as a persistent sheet. Edit Views and Playlists. |
| **Targets** | Phone: Pixel 7, 411 × 914 dp, compact. Tablet: 1280 × 800 dp, large, plus portrait at 800 dp and a 388 dp freeform window. Fold: 852 × 882 dp expanded inner display, a 1080 × 2424 px cover display, and book, tabletop, closed and flat states. |
| **Era** | Material 3 (not Expressive), API 36 emulator and APKsim-37. |
| **Posture** | Content app. Touch-first, with keyboard and pointer parity on the larger targets. |
| **Audience** | Podcast listeners who keep several Playlists. |
| **Nearest exemplar** | A Material 3 reference app (a Google Podcasts or Pocket Casts class of player), at Niagara or Google Calendar level for polish. |
| **Character** | Quiet, tonal Material 3 with one blue seed (#2b50c8). Text-first rows with initials tiles, and an artwork-led player. |
| **Owner decisions, respected** | Three destinations: Views · Playlists · Library. "View" terminology. PodList blue. Artwork-led players with no visible podcast or Episode names. Delete Playlist goes to Trash with Undo and no confirmation. Unsubscribe takes two taps and no dialog. A toolbar Undo slot. Predictive Back order: Add sheet → nested player pages → collapse player → back stack. |

---

## Flows

**Tasks run.** Settled visuals come from APKsim; behaviour comes from the emulator.
- F1 Playlist (Entries, actions menu, transport, pause).
- F2 Library → Podcast → Episode → Add (both placements) → Directory.
- F3 Views → View → Add.
- F4 player: mini → expanded → Sleep → Entries → Switch Playlist → collapse.
- F5 Search: "quiet" → Save as a View → detail → return.
- F6 New Playlist draft across rotation.
- F7 selection mode and Ctrl+A.
- F8 History and Timeline.
- F9 process-death draft.
- Keyboard and undo feedback run.
- Settings: audio, trim and toolbar supplements.
- Fallback run: cover-less artwork, server 503, Ctrl+P, Ctrl+F, Play next and Switch and play.

**Widths and postures.**
- Phone: portrait and landscape.
- Tablet: 1280 dp landscape, 800 dp portrait, and a 388 dp freeform window (`tablet/probes/11-window-request`).
- Fold: flat at 852 dp, book (`HALF_OPENED`, rotation 0), tabletop (`HALF_OPENED`, rotation 1), closed cover display, and reopened.

**Appearances.** Light, dark, 200% font scale, and the system contrast setting.

**Measurements.**
- `comparison.tsv`: 93 anchors, worst 0.41 dp.
- My contrast samples are listed under Color below.
- Target sizes come from the trees. Every transport and row icon button measures 48 dp: 126 px at 420 dpi and 96 px at 320 dpi, including at 200% on the tablet (`tablet/large/10-f1-01-playlists.xml`, Play from here and Entry actions at 96 × 96).

**Instrumented tests.** `UiStabilityTest` and `SheetFeedbackTest` pass on all three targets (9 tests each).
- The tests assert that the current Entry's Play → Pause control keeps its exact bounds through first progress, and that the next row does not move, at each pane width.
- Player icon names sit on clickable platform nodes at 1× and 2×.
- The 200% Add sheet keeps both placement actions at ≥ 48 dp.
- Sleep rejects invalid minutes inline.

**Flow-stability failures.** FLOW-05 on tablet and fold, minor. In the Views root, the detail pane's "Latest Episodes" heading starts 14 dp below the list title:
- tablet `sim/tablet/light/00-start.json`: `[1236,112]` against `[192,84]`, 28 px at 320 dpi;
- fold `sim/fold/light/00-start.json`: 215 against 180 px at 390 dpi.

The same pane in Library aligns within 2.5 dp (`38-directory.json`: 186 against 180).

**Behaviour highlights, verified on frames and trees.**
- **Back.** The first Back closes the IME and the second returns (B1). The Add sheet closes before the player collapses.
- **Rotation.** Playback continues through rotation: 0:23 → 0:29 → 0:34 on the phone.
- **Process death.** PID 12310 → 12533 on the phone (12064 → 12295 on tablet, 14316 → 14527 on fold). The "Outdoors" draft came back after reopening.
- **Undo and Redo, all targets.** Ctrl+Z gives "Moved Playlist “Outdoors” to Trash" with Redo. Ctrl+Shift+Z gives "Restored Playlist “Outdoors”" with Undo. The toolbar Redo works too.
- **Duplicate name.** Typing "Default" shows an inline error, "There’s already a Playlist called “Default”.", and disables Create.
- **System contrast.** Raising the system contrast is honoured in pixels: secondary text goes from 8.86 to 16.27, and the accent from 6.46 to 12.40 (#002781).
- **Focus.** Visible focus rings on all targets, in light, dark and 200%. Tab and Shift+Tab move through the tabs in order.
- **Pointer, tablet and fold.** Hover highlights the row and the Play now button (`behaviour/11-hover`). Right-click opens a row menu: Play now / Add to a Playlist / Select Episode (`11-right`).
- **Fold postures** (`fold/behaviour/03-*`, `07-*`).
  - Book: artwork stays left of the hinge and controls sit right; the gap straddles x = 1038 px.
  - Tabletop: artwork above the fold and transport below. In Library, the list sits above the fold and the Podcast page below, with its own app bar at the hinge.
  - Closed: the cover gets the compact layout with a bottom bar.
  - Playback keeps going: 0:37 → 1:01 → 1:12 → 1:30.
- **Cover continuity.** Folding with a Playlist open lands on the same Playlist on the cover (`probes/11-closed`). The cover search keeps "quiet" selected, so typing replaces it rather than duplicating it (`14`–`16`).
- **Fallback.**
  - A 503 shows the snackbar "The server couldn’t sync. Showing local data." with Try again, then recovers.
  - Ctrl+P toggles playback. Ctrl+F focuses search.
  - Play next shows "Added 1 Entry to “Default”" with Undo.
  - Switch and play moves to Commute.
  - The fold's pause before collapsing is the script's own `hit('^Pause$')`, not an app fault.

---

## Cross-screen inventory

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Views root / View | none | sync snackbar, bottom, above mini player | none | toolbar Undo slot | "No matches…" + Edit conditions; Getting started card | none | row Play (trailing), pencil for edit | Getting started guide with Hide |
| Playlist directory / Playlist | snackbar "Created Playlist “…”" + Undo | inline under field (red) | none | snackbar Undo, toolbar Undo/Redo, Ctrl+Z | "This Playlist has no Entries yet." + Find Episodes; "No History yet…" + Show Entries | none | Play from here (trailing) | Timeline helper sentence |
| New Playlist / New View editor | via Playlist/View snackbar | inline, field-specific | none | Discard draft (footer) | n/a | none | footer pinned above IME, trailing: Create Playlist / Create View | live "15 Episodes match" count |
| Library / Podcast page | "Updated …" snackbar | sync snackbar | none | snackbar Undo | "No Subscriptions yet…" + Add podcasts | none | row Play now; Subscribed status button (green check) | **tablet/fold spare pane: "Find podcasts" instructions with no field** |
| Episode detail | snackbar after Add | none seen | none | snackbar Undo | n/a | none | full-width filled Resume | Show notes |
| Add to a Playlist sheet | "Added 1 Entry to “…”" + Undo | none | none | snackbar Undo | n/a | none | Play next / Play last (tonal, bottom-trailing) | "Already in this Playlist. Moving the Entry keeps your progress." |
| Now Playing | none | Retry state (test) | none | toolbar Undo slot | n/a | none | centred filled Play/Pause | "Entries · 3 next", "Episode · Nov 5" |
| Search | none | none | none | n/a | result count line | none | row Play now | "Save as a View" |
| Settings | "Updated Playback settings" + Undo | "Audio effects unavailable — Update your PodList server…" (inline, protocol-11 server) | none | snackbar Undo | "No listening yet…" + Find something to play | disabled rows "Off · Server update required" | n/a | Help → Keyboard shortcuts sheet (Done) |

**Mismatches**

1. **"Latest Episodes" heading** (tablet, fold). In the Views spare pane it is a small `Section` label, 38 px tall, in onSurfaceVariant, and starts 14 dp low. In the Library spare pane it is a titleLarge heading, 47 px tall, in onSurface, aligned with the list title. Cause: in `DirectoryPreview.kt:183–186` the `suggestForView` branch skips the titleLarge header, and line 209 adds a `Section` label instead.
2. **Empty-Library spare pane** (tablet, fold). Under the heading "Find podcasts" it shows the search field's supporting text, "Enter a podcast name or feed address…", but no field (`tablet/probes/21-empty-library.xml`, `fold/probes/21-empty-library.xml`). The field appears only after tapping Add podcasts (`22-add-podcasts.xml`). Cause: `DirectoryPreview.kt:150` reuses `podcast_search_help` as body text.
3. **Library toolbar grouping** (all targets, clearest on tablet). Refresh all feeds sits apart from the action group: x 496–592 against 688–976, a 48 dp gap. On the other destinations all actions form one group.
4. **Undoing a creation leaves Trash residue** (all). The undo says "Moved Playlist “Outdoors” to Trash", and Trash then reads "1 Playlist". The person never deleted anything. It is consistent with the Trash model but reads oddly.
5. **Tab label changes at 200%.** "Listening Timeline" becomes "Timeline". This is an intentional short form and is accepted; noted for terminology only.

---

## Checklist

Verdicts are identical across targets except where a column differs. Severity is given only for failures.

| ID | Phone | Tablet | Fold | Evidence / note |
|---|---|---|---|---|
| FLOW-01 | pass | pass | pass | Bounds asserted by UiStabilityTest at each pane width. Mini player and navigation fixed across all strips. |
| FLOW-02 | pass | pass | pass | Search focus kept after IME dismiss (`phone/dark/21b`). F5 query kept after detail. Draft kept through rotation. |
| FLOW-03 | N/O | N/O | N/O | No late completion was staged during typing. |
| FLOW-04 | pass | pass | pass | Snackbars with Undo sit above the mini player. Errors sit inline under the field. |
| FLOW-05 | pass | **fail (minor)** | **fail (minor)** | Views spare-pane heading is 14 dp below the list title; Library aligns within 2.5 dp. |
| FLOW-06 | pass | **fail (minor)** | **fail (minor)** | "Find podcasts" pane promises a field it does not show. |
| FLOW-07 | pass | pass | pass | Editor footers are bottom-trailing everywhere. Sheet actions are bottom-trailing. |
| KEY-01 | pass | pass | pass | Tab, Shift+Tab, Enter and Ctrl shortcuts drive create, undo, search and play. Emulator evidence; partial. |
| KEY-04 | pass | pass | pass | Visible focus outline in light, dark and 200% (`feedback/12-dark-tab`, `13-large-tab`). |
| KEY-06 | N/O | N/O | N/O | |
| KEY-07 | N/O | N/O | N/O | |
| KEY-08 | pass | pass | pass | Settings → Help → Keyboard shortcuts sheet (`feedback/17-shortcuts`). |
| DLG-01 | pass | pass | pass | Deletion is undoable with no alert. Two `AlertDialog`s exist in source but were not captured. |
| DLG-02 | N/O | N/O | N/O | |
| DLG-03 | N/O | N/O | N/O | |
| DLG-04 | N/O | N/O | N/O | |
| DLG-05 | N/O | N/O | N/O | |
| DLG-07 | pass | pass | pass | Sleep (Start timer), Add (Play next/last), Shortcuts (Done), Trim (Done). Never Cancel, Done and Back together. |
| DLG-09 | pass | pass | pass | Row menus and the Switch Playlist menu are anchored to their source. |
| CTRL-02 | N/A | N/A | N/A | No checkbox hierarchy. |
| CTRL-03 | pass | pass | pass | Outlined fields keep floating labels: Name, Search the Library, Minutes, Server address. |
| CTRL-04 | pass | pass | pass | Duplicate name inline. Sleep minutes validated (test). |
| CTRL-05 | pass | pass | pass | Hover and selected states. Filled versus tonal versus text buttons. |
| CTRL-06 | pass | pass | pass | Overflow holds Add / Remove / Move up / Move down. Play stays outside the menu. |
| CTRL-07 | pass | pass | pass | "Search the Library" versus "Search Episodes" scope. No history list. |
| CTRL-08 | N/O | N/O | N/O | Downloads not exercised. |
| LIST-01 | N/A | N/A | N/A | No tabular or hierarchical data. |
| LIST-02 | N/A | N/A | N/A | |
| LIST-03 | N/A | N/A | N/A | |
| LIST-04 | N/A | N/A | N/A | |
| LIST-05 | N/O | N/O | N/O | "Show podcast details" persistence not exercised. |
| LIST-06 | pass | pass | pass | Rail and bottom-bar selection. List selection tint plus a leading bar. Radio marks the chosen Playlist. |
| LIST-07 | N/O | N/O | N/O | Arrow-key list navigation not captured. |
| DATA-01 | pass | pass | pass | Process-death draft restored on all three (lifecycle logs). |
| DATA-04 | pass | pass | pass | Ctrl+Z, Ctrl+Shift+Z and the toolbar Redo, several steps. |
| DATA-05 | pass | pass | pass | Restored Playlist re-selected and shown. |
| DATA-06 | pass | pass | pass | Reopen after process death lands on the same editor and draft. |
| DRAG-01 | pass | pass | pass | Drag handle ("Drag to reorder Entry") plus Move up / Move down. Drag itself not captured. |
| DRAG-03 | N/O | N/O | N/O | |
| DRAG-05 | N/O | N/O | N/O | |
| DRAG-06 | N/O | N/O | N/O | |
| PTR-03 | N/O | pass | pass | Hover feedback on row and button. Pointer shape not observable. |
| PTR-04 | pass | pass | pass | "Back" tooltip on keyboard focus. Tooltip case in UiStabilityTest on all targets. |
| APPEAR-03 | pass | pass | pass | Light, dark and system contrast all usable; contrast change honoured in pixels. |
| APPEAR-04 | pass | pass | pass | See Color: every sampled pair ≥ 4.5:1 text and ≥ 3:1 non-text. |
| APPEAR-05 | N/O | N/O | N/O | |
| APPEAR-09 | pass | pass | pass | One Material Symbols family. 15/30 skip glyphs. Subscribed shown as a check with a full description. |
| APPEAR-10 | pass | pass | pass | Tonal mini-player bar, outlined fields, filled primary actions. |
| APPEAR-11 | N/O | N/O | N/O | Only settled frames were captured. |
| TYPE-02 | pass | pass | pass | Roboto in Regular and Medium only. |
| TYPE-03 | pass | pass | pass | Secondary text ≈ 12–14 sp. Error text is the smallest and still legible. |
| TYPE-05 | pass | pass | pass | At 200%: wrap, stacked actions, 2 × 2 Episode actions, hierarchy kept. |
| TYPE-06 | pass | pass | pass | Show notes and settings descriptions stay under about 90 characters per line. |
| TYPE-07 | pass | pass | pass | No all caps. |
| TYPE-08 | pass | pass | pass | Curly “ ” and ’ throughout; the middle dot as separator. |
| COPY-01 | pass | pass | pass | Specific verbs (Play next, Start timer, Create Playlist) and a stable glossary. |
| COPY-02 | pass | pass | pass | 503 snackbar with cause and Try again. Audio effects card names the fix. |
| COPY-03 | pass | pass | pass | Every empty state has an action. |
| COPY-04 | pass | pass | pass | Sentence-case actions; domain nouns capitalised by glossary. |
| COPY-05 | N/A | N/A | N/A | No generated content. |
| AX-01 | pass | pass | pass | 16, 3 and 15 unnamed actionable nodes, all clipped row slivers at the viewport edge. One tablet row (`fallback/tablet/5a-key-r.xml` `[1204,862][2388,958]`) is a row cut off by the IME. Icon buttons carry their own descriptions (test). Tree evidence; live TalkBack N/O. |
| AX-02 | pass | pass | pass | "Current Entry" text plus bar; selection tint plus bar; error text. |
| AX-04 | pass | pass | pass | Row swipes duplicated by buttons. Reorder duplicated by Move up/down. |
| AX-05 | N/A | N/A | N/A | No critical audio cues; no autoplay. |
| START-01 | N/O | N/O | N/O | Launch timing not measured. |
| START-02 | pass | pass | pass | Getting started guide with Hide (`probes/20b-hide`). |
| START-03 | pass | pass | pass | Timeline helper, Getting started, Settings Help. |
| START-04 | N/O | N/O | N/O | POST_NOTIFICATIONS is declared; the request moment was not captured. |
| START-05 | N/O | N/O | N/O | |
| START-06 | pass | pass | pass | "Start on this device" needs no server. |
| START-07 | N/A | N/A | N/A | No accounts. |
| EDIT-02 | pass | pass | pass | Ctrl+A selected the field text before typing "Default". |
| EDIT-05 | N/O | N/O | N/O | Share action present; Sharesheet not captured. |
| WIN-03 | pass | pass | pass | Phone rotation and 200%. Tablet 388 dp freeform window. Fold cover, inner display and postures. |
| TOOL-06 | pass | pass | pass | Player collapses to the mini player and reopens; guide hides. |
| SIDE-03 | N/A | pass | pass | Single pane at 800 dp portrait returns by Back arrow and system Back. |
| SIDE-04 | N/A | pass | pass | List keeps the selected Podcast, Playlist or View tinted beside its detail. |
| SET-01 | pass | pass | pass | One Settings place; per-podcast Subscription settings on the Podcast page. |
| RESP-01 | N/O | N/O | N/O | |
| RESP-02 | N/O | N/O | N/O | |
| FOOT-02 | N/O | N/O | N/O | |

**Totals**

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---|---|---|---|---|
| Phone | 48 | 0 | 23 | 10 | **67.6%** (48 / 71) |
| Tablet | 49 | 2 (minor) | 22 | 8 | **69.9%** (51 / 73) |
| Fold | 49 | 2 (minor) | 22 | 8 | **69.9%** (51 / 73) |

Failures by severity: blocker none, major none. Minor: FLOW-05 and FLOW-06 on tablet and fold, with evidence as above.

### Android platform-fit signals

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | pass | pass | pass | Bottom bar with three equal destinations under 600 dp. Top app bar with title and Up on inner screens; none at the roots. |
| L2 Visual language | pass | pass | pass | Consistent Material 3 tonal system from one seed. |
| L3 Density, text, frame | pass | pass | pass | 48 dp targets. ≥ 12 sp. Edge to edge. Footers ride above the IME (insets `[0,1517]` on phone, `[0,864]` on tablet). No clipping at 200%. |
| L4 Uses the window | – | pass | pass | Rail. List-detail with a useful spare pane. Sheets capped at about 600–640 dp. Side-by-side player at ≥ 760 dp. |
| L5 Fold-aware layout | – | – | pass (R) | Book split at the hinge; tabletop artwork above it; tabletop list/detail divided at the fold. |
| B1 System Back | pass | pass | pass | Ordered dismissal (IME, then screen; sheet, then player). Predictive animation not captured. |
| B2 Preferences and access | pass (partial) | pass (partial) | pass (partial) | Text scales; Light/Dark/System default; names in the tree. Live TalkBack N/O. |
| B3 Surfaces and lifecycle | pass (partial) | pass (partial) | pass (partial) | Process death restored. Sharesheet only in code (`Sharing.kt`). Notifications not captured. |
| B4 Input parity | – | pass | pass | Focus rings, Ctrl shortcuts, hover, right-click menu. |
| B5 Windowing | – | pass (R) | N/O | 388 dp freeform window adapts (`probes/11-window-request`). |
| B6 Connected displays | – | N/O | – | |
| B7 Fold continuity | – | – | pass (R) | Playback, Playlist, Podcast page and search query carry across fold and unfold. Physical hinge N/O. |
| B8 Cover and inner displays | – | – | pass (R) | Cover display gets its own compact layout, including dark and 200%. |

**Looks and Behaves scores.**
- Phone: Looks 7.8, Behaves 7.5, so **Platform fit 7.6**.
- Tablet: Looks 7.9, Behaves 7.7, so **7.8**.
- Fold: Looks 8.0, Behaves 7.6, so **7.7**.

Gallery reference: Niagara has Platform fit 8.1 and Google Calendar tablet 8.1. Both are published apps graded from looks alone.

---

## Scores

Light and dark scored the same on every category for all three targets: same tokens, contrast passing in both, and the same flows. Stability is therefore one number per target.

### Phone

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.3 | Clean M3 scale. Title, metadata and progress lines separate well. Holds hierarchy at 200%. | accessibility, craft |
| Hierarchy | 7.0 | Lists read well. Now Playing is dominated by a 300 dp initials tile while the only visible text is "Now Playing · “Default”", which is small. Cost of the owner's no-names choice. | content-first |
| Spacing & density | 7.2 | Consistent 16 dp margins and 48 dp rows. The mini player plus bar take about 18% of the height, and about 25% at 200%. | craft |
| Color & contrast | 7.2 | Text 8.86–16.27 light and 10.89 dark; accent 6.46 and 10.93; switch and field outlines 4.25 and 5.83. Initials tiles are off-palette but legible (white on brown 5.94). | accessibility |
| Iconography | 7.0 | One consistent family. The 15/30 glyphs and playlist-add read clearly. The green Subscribed check is the only off-system colour. | conventions |
| Consistency & polish | 7.4 (stability 7.6) | No flow-stability failures; sim and emulator agree. Minor wording residue after undoing a creation. | craft, stability |
| Clarity | 7.0 | Precise glossary (View, Entry, Active Playlist, Clear on Played). Players show no names, so sighted recognition depends on artwork; the fallback tiles are two-letter initials. | plain-language |
| Platform fit | 7.6 | L1–L3 pass. B1 passes. B2 and B3 pass partly; TalkBack and Sharesheet not observed. | conventions |
| Interaction & feedback | 7.6 | Undo or Redo for every edit by snackbar, toolbar and keys. Inline errors. Draft survives process death. Shortcut reference. | forgiveness, feedback |
| **Overall** | **7.3** | Serves the task well and feels at home on Android. Generic rather than distinctive, with clarity costs from the owner's artwork-only player. | |

### Tablet

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.2 | Same scale. The Views spare pane uses a label where Library uses a title. | craft |
| Hierarchy | 7.1 | List-detail with a useful default spare pane. The player at 1280 dp gives a 512 dp tile a lot of area. | content-first |
| Spacing & density | 7.0 | Sheets capped at about 600–640 dp. The mini player is a 1120 dp bar with a 480 dp centred cluster, so the leftover space is unused. Detail rows end about 100 dp before the edge. | craft |
| Color & contrast | 7.2 | Same tokens as phone. | accessibility |
| Iconography | 7.0 | Same set. Refresh is split from its toolbar group. | conventions |
| Consistency & polish | 7.0 (stability 7.1) | FLOW-05 and FLOW-06 minor. Mismatches 1–3. | stability |
| Clarity | 6.9 | The "Find podcasts" pane asks for input it does not offer. The player shows no names. | plain-language |
| Platform fit | 7.8 | Rail. Panes. Hover, right-click and keyboard parity. Freeform window. | conventions |
| Interaction & feedback | 7.6 | Same as phone, plus pointer feedback and a row context menu. | feedback |
| **Overall** | **7.3** | The best use of space of the three, held back by small cross-pane inconsistencies. | |

### Fold

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | 7.1 | At 852 dp, the roughly 300 dp list pane and the detail pane both wrap titles to two or three lines. | craft |
| Hierarchy | 7.1 | Posture-aware player. Tabletop gives the detail its own app bar at the hinge. | content-first |
| Spacing & density | 6.9 | Two panes plus a rail at 852 dp leave the list pane cramped, with frequent two-line rows (`sim/fold/light/00-start`, `11-queue`). | craft |
| Color & contrast | 7.2 | Same tokens; the cover display is correct in dark. | accessibility |
| Iconography | 7.0 | Same set. | conventions |
| Consistency & polish | 7.0 (stability 7.1) | Same minor FLOW-05 and FLOW-06 failures and mismatches as the tablet. | stability |
| Clarity | 6.9 | As tablet. | plain-language |
| Platform fit | 7.7 | L5 pass; B7 and B8 pass on the emulator (R); physical hinge N/O. | conventions |
| Interaction & feedback | 7.5 | Continuity through fold and unfold. Cover search keeps the query and selects it. | stability, feedback |
| **Overall** | **7.2** | Fold behaviour is genuinely considered. The flat two-pane layout is dense. | |

**Caps.** None apply: no blocker or major failures. Overall stays within the lowest category + 2.0 (6.9 → 8.9).

---

## Findings (ranked; no blocker or major found)

1. **Views spare pane misaligned and restyled** (minor; tablet and fold).
   - Screen: Views root.
   - Evidence: `sim/tablet/light/00-start.json` (heading `[1236,112]` against title `[192,84]`, 14 dp); `sim/fold/light/00-start.json` (215 against 180 px, 14 dp); Library version `38-directory.json` aligned.
   - Checks: FLOW-05, stability.
   - Cause: `DirectoryPreview.kt:183` skips the titleLarge header when `suggestForView`, and line 209 adds a small `Section` label.
   - Smallest fix: render the same titleLarge header ("Latest Episodes") in the Views case and drop the `Section` label.
2. **Empty-Library pane promises a field it doesn't show** (minor; tablet and fold).
   - Evidence: `tablet/probes/21-empty-library.png/.xml`, `fold/probes/21-empty-library.xml`.
   - Checks: FLOW-06, plain-language.
   - Cause: `DirectoryPreview.kt:146–153` prints `podcast_search_help` as body text.
   - Smallest fix: put the Add podcasts search field in that pane, or change the copy to "Use Add podcasts to search by name or feed address."
3. **Undoing a creation leaves Trash residue** (minor; all targets).
   - Evidence: `*/feedback/04-undo` ("Moved Playlist “Outdoors” to Trash", Trash "1 Playlist").
   - Checks: COPY-01 terminology, forgiveness.
   - Cause: the creation's undo is implemented as a delete to Trash.
   - Smallest fix: make the undo of a creation remove the Playlist outright, with the snackbar "Undid creating Playlist “Outdoors”" and no Trash entry.
4. **Library toolbar grouping** (polish; all targets).
   - Evidence: `sim/tablet/light/30-library.json` (Refresh at 496–592, group at 688–976).
   - Checks: craft and consistency.
   - Smallest fix: place Refresh inside the trailing action group, or move it to the overflow.
5. **Owner choice, not a defect: no names in the players.**
   - Effect: Now Playing and the mini player identify the Episode only by artwork, the counter "1/4" and "Episode · Nov 5" (`phone/dark/02-f4-02-expanded`).
   - With fallback initials tiles, "DF" or "MH" is the only visible cue.
   - The names are in the accessibility tree ("Deep Field · The quiet edge of the solar system · Entry 1 of 4"), so TalkBack users are served. Sighted low-vision or cognitive users at 200% are not.
   - This lowers Clarity and Hierarchy by about 0.3. The fix opportunity is below.
6. **Preference, not a defect.** After the in-app appearance change, "Undo: Updated Appearance" stays in every toolbar, including Now Playing (`sim/*/dark/*`). This follows from the owner's toolbar Undo slot. Scoping that slot to the current surface would read more cleanly.

**Highest-impact design opportunity per target**

- **Phone.** Make the fallback artwork carry identity. When a feed has no cover art, render the podcast's name on the generated tile (still artwork, so the owner's artwork-led, no-names-in-chrome decision holds) instead of two initials. Expected effect: Clarity +0.3 and Hierarchy +0.2, with no change to the player layout.
- **Tablet.** Use the large width in the player. At ≥ 1200 dp, show artwork, transport and the Entries list as three columns by default, instead of swapping Entries for the artwork (`sim/tablet/light/18-entries`). Spread the mini player's cluster, or add the Entry count and the remaining time in the unused width. Expected effect: Spacing +0.3, Hierarchy +0.2.
- **Fold.** At 852 dp flat, let the list pane shrink to its content and give the detail more width, with a draggable pane divider (M3 adaptive pane expansion), or collapse rail labels. This removes most two-line titles. Expected effect: Spacing +0.3, Typography +0.2.

---

## Next step

| | |
|---|---|
| **Target** | Tablet and fold spare pane |
| **Anti-pattern** | Same element, two styles (cross-screen mismatch) |
| **Root cause** | The `suggestForView` branch in `DirectoryPreview` bypasses the shared pane header |
| **Change** | Use the shared titleLarge header for "Latest Episodes" in Views, and give the empty-Library pane a real search field |
| **Principle** | stability, plain-language |
| **Expected effect** | Clears FLOW-05 and FLOW-06; Consistency to about 7.3 and Clarity to about 7.1 on tablet and fold |

## Evidence gaps

- **Not observed at all:** live TalkBack, predictive-Back animation, reduced motion, timed launch and response, list scrolling performance, physical hinge feel, release footprint, the two in-source `AlertDialog`s, the Sharesheet, the notification-permission moment, drag-to-reorder itself, arrow-key list navigation and transition frames (APPEAR-11).
- **Coverage:** 67.6% on phone and 69.9% on tablet and fold. Claims about the N/O items above are unsupported.
- **Pixels unseen:** about 500 of the 857 pairs were judged from their trees and logs, not from opened pixels. Every frame cited above was opened.
