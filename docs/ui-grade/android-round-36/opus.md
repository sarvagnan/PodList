# PodList Android — round 36 independent grade (Opus)

Reviewer: Claude Opus 5.5, review sub-agent. Method: UI_Guidelines at commit `3c214b3`, full audit per CRITIQUE.md. Evidence: frozen `podlist-grading/android-36`. App and design sources were read from `podlist-grading/android-36/frozen/`.

## Calibration (scored before any PodList evidence was opened)

| Screenshot | Typography | Hierarchy | Spacing | Color | Iconography | Consistency | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things `02-project-headings.png` | 8.8 | 8.7 | 8.8 | 8.0 | 8.3 | 8.5 | 8.4 |
| BBEdit `30-settings-menus-and-shortcuts.png` | 7.2 | 6.4 | 6.6 | 6.4 | 5.8 | 6.7 | 7.0 |

Means are 8.50 for Things and 6.59 for BBEdit. The PodList visual scores below are set against these two anchors.

## Disclosures

**Prior score exposure:** none. No PodList score from any round was seen.

**Startup memory:** automatic startup memory was ignored. The session-start hook showed a bd-prime preview containing Android build and emulator notes. A later pre-compaction hook surfaced two memory titles, "grading outputs" and "grading UI implementation". The second says graders trace slow or stale flows through code. None of these contained scores or verdicts. The persisted full hook output was not opened.

**Files not read:**
- `BRIEF-draft.md` and `BRIEF-indexed.md` in the evidence folder.
- Any other review. `astra.md` sits beside this file and was not opened.
- Issues, history and past grades.

**Guidelines version:** the local UI_Guidelines HEAD is `0c0e8dd`, two commits past `3c214b3`. All guidance was read from a `git archive` export of `3c214b3`.
- The newer commits touch CRITIQUE, the grades README, platform-fit (+11 lines), fold-transition timing and agent tooling.
- I read `examples/grades/platform-fit/android.md` for anchors. It grades other apps (Google Calendar, Solid Explorer, Niagara, BuzzKill), not PodList.

**Images reviewed:** about 316 distinct frames, roughly 38% of the 832 inventory pairs.
- Most were viewed on labelled contact sheets 300–600 px wide per frame. About eight were viewed at full size: the phone and fold rotation frames, fold tabletop 07-1 and phone editing 24.
- The rest were judged from their UI Automator XML or APKsim JSON trees and the logs only, not from pixels. This applies to:
  - the phone and tablet emulator `light/` and `player/` folders
  - most of tablet `dark/`
  - the fold `light/`, `dark/`, `large/`, `editing/`, `feedback/` and `lifecycle/` folders
  - the tablet and fold `fallback/` folders, except fold 16
  - part of tablet behaviour 05–08

**Evidence integrity:**
- `inventory.tsv`, `source.sha256` and all 16 `SHA256SUMS` manifests verify against the brief's digests, with 0 bad files.
- In `comparison.tsv`, every anchor is within 2 dp; the maximum is 0.41 dp, on fold. So the APKsim `visual` rows are valid for all three targets and no `fallback` substitution was needed.

No builds, devices, delegation, commits or sync were used.

---

## Frame

| Field | Value |
|---|---|
| Task | Find podcast Episodes through saved Views, queue them into Playlists, and listen through a persistent player. |
| Targets | Phone 411×914 dp (1080×2400 @ 420). Tablet 1280×800 dp (2560×1600 @ 320). Foldable: inner ≈852×883 dp (2076×2152 @ 390) and cover 1080×2424, with the states CLOSED, HALF_OPENED, OPENED and REAR_DISPLAY. |
| Build | One debug APK 0.1.0 (`41d1d091…`): compile SDK 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. |
| Runs | Emulators on Android 16 (API 36). APKsim on Android 17 (API 37). Replay server on protocol 11; the settings and audio passes use a protocol-12 server. |
| Era | Current Material 3 with Roboto. Expressive is not used, which is a legitimate choice. |
| Posture | Utility or media app with a persistent mini player. |
| Audience | Podcast listeners who curate their listening. |
| Nearest exemplar | Google apps with list-detail (Calendar, Gmail) for adaptive layout. Media apps for the mini player. |
| Character | Calm, restrained M3, a single PodList blue `#2b50c8`, initials artwork tiles, and a domain vocabulary of View, Playlist, Entry and Episode. |
| Owner decisions respected | Three destinations (Views, Playlists, Library). The "View" term. PodList blue. Artwork-led players with no podcast or Episode names. None of these was scored down. |

## Flows

**Tasks run** (from the logs and frames):
- F1–F4: Playlist, queue, player, Sleep, Up next and switch Playlist.
- F5: Search with insets.
- F6: draft through rotation and reopen.
- F7: selection and Ctrl+A.
- F8: Entries, History and Timeline.
- F9: process death.
- F10: duplicate name, Enter, Ctrl+Z, Ctrl+Shift+Z, contrast change, Tab and Shift+Tab, Help and shortcuts.
- Also: setup, fallback 2a–2c (sync error and recovery), Ctrl+P ×2, Ctrl+F, the R key, Add sheet and Undo, Commute switch, Add podcasts Back, supplement 18–20, settings and audio passes.

**Widths and postures:**
- Phone: portrait, plus landscape at 914×411 dp.
- Tablet: landscape and portrait, plus a freeform window at 388×690 dp.
- Fold: inner flat, book (HALF_OPENED, vertical hinge), tabletop (2152×2076) and cover.

**Appearances:** light, dark, 200% font scale, and the platform contrast change.

**Timing:** no timed runs (N/O per the brief).

### Measurements

| What | Result |
|---|---|
| Mini player Play/Pause position | Identical across 23 light frames per target. Phone `[512,1967][638,2093]`, tablet `[1340,1414][1436,1510]`, fold `[1110,1926][1227,2043]`. |
| Expanded player Play position | Identical across the 13, 16 and player 02/04/06 frames on each target. |
| Mini player width at 200% | The Now Playing button grows from `[42..238]` to `[42..289]`. The transport buttons keep a 48 dp grid. |
| Touch targets | Row Add and Play are 126 px at 420 dpi on phone and 96 px at 320 dpi on tablet: 48 dp at both 100% and 200%. |
| Process death (F9) | Phone 12438 → none → 12655. Tablet 12834 → none → 13072. Fold 14385 → none → 14595. The "Outdoors" draft was restored on all three. |
| F6 | Not a kill: `extra.log` shows "after kill 5120 / 5288 / 5235", so the process survived. The "Weekend" draft kept through rotation and reopen. |
| Phone dark 21 / 21a / 21b (`matrix.log`) | Arrival IME False; 21a after tap True; 21b dismissed. The podcast filter field does not steal focus on arrival. |
| Back with the keyboard up | Fallback 15: the first Back hides the keyboard, the second returns to Views. Probes 20e–g and 22–23 behave the same. |
| Phone F5 IME | Frame `[0,1517][1080,2400]`; results stay above it. |
| Tablet F5 IME | `[0,864][2560,1600]`. |
| Contrast change | Pixels change on phone and tablet: `#46464F → #1B1B21` and `#2B50C8 → #002781`, then restore. Fold shows the same log lines. |

**Flow failures: none.**

## Cross-screen inventory

| Element | Phone | Tablet | Fold inner | Fold cover |
|---|---|---|---|---|
| Destinations | Bottom bar; rail in landscape | Rail | Rail (also in tabletop at ≥840 dp) | Bottom bar |
| Top app bar | Title + actions, Up on inner screens | Per pane | Per pane; detail bar pinned in tabletop | Same as phone |
| Mini player | Docked above the bar, 72 dp | Floating bar across content, controls centred | Same as tablet | Same as phone |
| Now Playing | Sheet; side-by-side in landscape | Side by side; stacked in portrait (720 dp < 760) | Book: split at the hinge. Tabletop: artwork above, controls below. | Phone sheet |
| Add to a Playlist | Bottom sheet, radio list + Play next / Play last | Sheet anchored to the detail pane | Same as tablet | Same as phone |
| Undo | Snackbar + top-bar Undo/Redo slot | Same | Same | Same |
| Draft forms | Discard draft / Create trailing above the IME | Same, in the detail pane | Same | Same |
| Errors | Field-specific red text; sync snackbar with Try again | Same | Same | n/a |
| Empty states | Text + tonal action | Two panes: list empty state + "Find podcasts" detail | Same as tablet | n/a |

**Mismatches:**
1. **Active-Playlist preview vs opened Playlist.** On tablet `sim/tablet/light/10-playlists` and fold `00-start`, the detail shows "“Default” · Active Playlist · Open Playlist". It lists Entries with only Play buttons, and the list row is not highlighted. Opening the row (11-queue) shows the same Playlist with drag handles, overflow menus and the Entries/History/Timeline tabs, and highlights the row. One Playlist has two renderings in the same pane.
2. **Binary audio settings use two different controls.** Volume boost and Resume with context are Switches. Mono audio is also on/off, but it is a value row that opens a sheet. See `audio/phone/04-listening-row`, `settings/phone/01-enabled`, and `AudioSettingsEditor.kt:55` (`onOff` through `field(...)`).
3. **Disabled rows look enabled.** On the protocol-11 server, Trim silence and Normalize volume are disabled but drawn at enabled colours. See `sim/phone/light/50-settings` and `EditorComponents.kt:48–62`: `clickable(enabled = enabled)` with fixed `onSurface`/`onSurfaceVariant` text.
4. **Tab label shortens at large text.** "Listening Timeline" becomes "Timeline" at 200% (`phone/large/10`, `tablet/feedback/13-large-tab`). This is acceptable abbreviation; it is noted only for terminology.
5. **Persistent top-bar Undo.** After an edit the top-bar Undo stays, so the dark-run Library bar carries five icons (`sim/phone/dark/30-library`). The brief says this is expected; it is noted for crowding only.

---

## Checklist

All 81 core IDs. Verdicts are shared across targets unless a row says otherwise.

**Coverage:**

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 49 | 0 | 22 | 10 | 69.0% |
| Tablet | 50 | 0 | 23 | 8 | 68.5% |
| Fold | 50 | 0 | 23 | 8 | 68.5% |

**Failures by severity: none.** Every finding below is minor or a design preference and maps to a principle rather than a failed check.

### Passes (grouped, with evidence)

| Group | IDs | Evidence |
|---|---|---|
| Flow stability | FLOW-01, 02, 04, 05, 06, 07 | Play positions identical across frames. Ctrl+F focuses the field; tapping the podcast filter does not raise the IME on arrival. Snackbar and top-bar Undo stay visible above the mini player. Tablet and fold pane titles share a top edge. History has an empty state. Create/Discard sit trailing above the IME on every form. |
| Keyboard | KEY-01, 04, 08 | Tab, Tab, Shift+Tab traverse tabs, rail and toolbars with a visible ring in light, dark and 200% (`*/feedback/09–13`). New Playlist focuses Name. After Ctrl+Z, focus returns to the + button with its tooltip (04c). There is a Keyboard shortcuts sheet (16/17). |
| Dialogs and menus | DLG-01, 07, 09 | Routine actions use snackbars with Undo. Sheets show Done or one action, never Cancel + Done + Back. The overflow and "Switch and play" menus anchor to their source. |
| Controls | CTRL-03, 04, 05, 06, 07 | Outlined fields keep floating labels. The duplicate-name error is immediate and field-specific, and disables Create (`*/feedback/01`). Hover and pressed states show (`tablet/behaviour/11-hover`). Overflow menus hold related commands; Play and Add stay outside them. Search names its scope ("Search the Library", "Search Episodes"). |
| Lists | LIST-02, 06 | Lists have contextual headings ("5 Episodes", "Latest Episodes"). Selection stays highlighted in tablet and fold list panes (31, 32, 41). Option lists use radios and chips. |
| Data | DATA-01, 04, 05, 06 | F6 and F9 drafts survive. Ctrl+Z and Ctrl+Shift+Z work, with Undo again on tablet 14. Restore opens the restored Playlist. Browsing context and route survive process death. |
| Drag | DRAG-01 | Drag handles plus Move up / Move down in the Entry menu (`*/12-actions`). |
| Pointer | PTR-04 | Tooltips appear on keyboard focus and hover ("New Playlist", "Subscription settings"). |
| Appearance | APPEAR-03, 04, 09, 10 | Contrast change renders. All measured pairs pass (see below). Material Symbols are consistent. Controls are tonal or outlined and distinct from content. |
| Type | TYPE-02, 03, 05, 06, 07, 08 | Roboto Regular, Medium and Bold. At 200%, rows reflow so Add/Play move under the text, Episode actions become 2×2, and nothing clips (`phone/large/*`). The reading column is ≤592 dp. No all-caps. Curly quotes and apostrophes ("couldn’t", “Default”). |
| Copy | COPY-01, 02, 03, 04 | Verbs on buttons ("Create Playlist", "Start timer", "Play next"). "The server couldn’t sync. Showing local data." with Try again (fallback 2b). Empty states give a next step. |
| Accessibility | AX-01, 02, 04 | Trees carry names: the mini player says "Now Playing: Deep Field · … · Entry 1 of 4". Volume boost uses `toggleable(role = Role.Switch)` (`EditorComponents.kt:247`), so the `android.view.View` class in the tree is Compose's normal mapping. Disabled rows are exposed. State is shown with text ("Current Entry", "Played") as well as colour. Move up/down is the non-drag alternative. |
| Start | START-01, 02, 03, 06 | Welcome screen with "Start on this device". The Getting started guide can be hidden and is findable again in Settings › Help. Help sheets are present. No account is required. |
| Windows, toolbars, settings | WIN-03, TOOL-06, SET-01 | Freeform 388 dp window, rotation, and fold postures adapt without clipping. Hidden bars return when the IME closes. Settings live in one place. |

### Device differences

| Item | Phone | Tablet | Fold |
|---|---|---|---|
| SIDE-03 | N/A (no hideable pane) | N/O: no keyboard route to the collapsed pane was captured | Same as tablet |
| SIDE-04 | N/A | Pass (selected row stays highlighted) | Pass |
| WIN-03 | Pass (landscape; compact-height form hides the title bar and keeps the field and Create) | Pass (portrait single pane, freeform 388 dp) | Pass (flat, book, tabletop, cover) |

### N/O and N/A

**N/O (IDs only):** FLOW-03, KEY-06, KEY-07, DLG-02, DLG-03, DLG-04, DLG-05, CTRL-08, LIST-07, DRAG-03, DRAG-05, DRAG-06, PTR-03, APPEAR-05, APPEAR-11, START-04, START-05, EDIT-02, EDIT-05, RESP-01, RESP-02, FOOT-02. Tablet and fold add SIDE-03.

**N/A:** CTRL-02 (no checkbox hierarchies), LIST-01, LIST-03, LIST-04, LIST-05 (no columns or outlines), COPY-05 (no generated content), AX-05 (no autoplay or critical audio-only information), START-07 (no accounts). Phone adds SIDE-03 and SIDE-04.

### Contrast

Measured with `tools/contrast.py` from `3c214b3` on APKsim pixels.

| Pair | Where | Ratio |
|---|---|---:|
| `#46464F` on `#FAF8FF` | Secondary text, light | 8.86:1 |
| `#2B50C8` on `#FAF8FF` | Links and primary, light | 6.46:1 |
| `#2B50C8` on `#DFE1F9` | Mini player | 5.28:1 |
| `#46464F` on `#DFE1F9` | Mini player icons | 7.24:1 |
| `#777680` on `#F4F3FC` | Outline, track (non-text) | 4.07:1 |
| `#FFFFFF` on `#176B39` | Green Subscribed check | 6.57:1 |
| `#FFFFFF` on `#2B50C8` | Filled Play, artwork initials | 6.81:1 |
| `#F2F0FA` on `#303038` | "1/4" badge | ≈13:1 |
| `#C7C5D0` on `#121318` | Dark secondary | 10.89:1 |
| `#B8C4FF` on `#121318` | Dark primary | 10.93:1 |
| `#918F9A` on `#121318` | Dark outline | 5.83:1 |
| `#002781` on `#FAF8FF` | Contrast-change primary | 12.40:1 |

Player time labels are `#1B1B21` on `#F4F3FC`. `#2B50C8` on dark `#121318` is 2.72:1, but it appears only as owner-chosen artwork tiles, never as text or a sole indicator.

### Android signals (Looks and Behaves)

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | Three equal destinations in a bottom bar, or a rail at ≥600 dp. Top app bar with Up only on inner screens. |
| L2 Visual language | Native | Native | Native | Consistent M3 and Material Symbols. |
| L3 Density and frame | Native | Native | Native | 48 dp targets. Edge to edge; content clears the bars and IME. Body text 14 sp. Clean at 200%. |
| L4 Uses the window | — | Adapted | Adapted | Rail, list-detail and a 592 dp reading column, but the landscape detail leaves ≈200 dp unused at the right, and the floating mini player clusters its controls in a 1196 dp bar. |
| L5 Fold-aware layout | — | — | Native | The book hinge sets the pane split (01b). In tabletop the list is above and the detail below the hinge (07-1, 05a). Tabletop Now Playing puts artwork above, transport below. Nothing straddles the fold. |
| B1 System Back | Native | Native | Native | Keyboard dismisses first, then sheets, then the player collapses (`PredictiveBackHandler`, `PlayerPresentation.kt:209`), then the back stack (`AdaptiveFrame.kt:179–190`). |
| B2 Preferences and access | Native | Native | Native | TalkBack names and roles in trees. 200% scaling. Appearance "System default". |
| B3 System surfaces and lifecycle | Native (partial) | Native (partial) | Native (partial) | Process-death restore passes. A Share action exists, but the Sharesheet, notifications and permission prompts were not captured. |
| B4 Input parity | — | Native | Native | Visible focus, Ctrl shortcuts, right-click menu (Play now / Add to a Playlist / Select Episode), hover. |
| B5 Windowing | — | Native | Native | The freeform 388 dp window switches to the phone layout and keeps the Playlist route (`tablet/probes/11`, 12). |
| B6 Connected displays | — | N/O | N/O | Not captured. |
| B7 Fold continuity | — | — | Native | The Playlist route carries to the cover (11-closed) and back to inner (12-opened). Playback continues through book, tabletop, closed and flat (03-0…3-3: 0:27 → 1:19 → 1:39). |
| B8 Cover and inner | — | — | Native | The cover gets the phone layout with a bottom bar, dark and 200% (11a, 11b). |

The emulator profiles named above count as (R) for layout and transitions. The physical hinge is N/O.

**Platform fit:**

| Target | Looks | Behaves | Platform fit |
|---|---:|---:|---:|
| Phone | 8.4 | 8.2 | 8.3 |
| Tablet | 8.1 | 8.3 | 8.2 |
| Fold | 8.3 | 8.4 | 8.4 |

The formula is (Looks + 2 × Behaves) ÷ 3, rounded to 0.1.

**Tests credited:**
- The `checks/` JVM suites: 60 files, 645 tests, 0 failures, 0 errors.
- The device runs on each target: `UiStabilityTest` 8 + `SheetFeedbackTest` 1, "OK (9 tests)".
- Credit is limited to what the assertions check: independent row and mini-player buttons at 1× and 2×, clickable platform nodes for player icons, 48 dp actions in the enlarged Add sheet, Sleep validation, first progress keeping Current Entry controls in place, and a clipped condition keeping its accessible name and value.

---

## Scores

Caps: no checklist failure, so no category is capped. Stability sub-scores are all Strong, so the Consistency & polish band limit is 8.9 and does not bind.

### Phone

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.8 | M3 type roles used cleanly. Titles vs metadata are distinct. 200% reflow is exemplary (`phone/large/22, 31`). The "Current Entry" overline is small but legible. | hierarchy-by-type |
| Hierarchy | 7.5 | Now Playing and Episode detail lead clearly. The Views root opens with "New this week · No matches · Edit this View" as a status line that repeats a row name and leads into an unrelated "Latest Episodes" (`sim/phone/light/40-views`). | primary-first |
| Spacing & density | 7.6 | 16 dp gutters, 48 dp targets, a mini player that clears content. "Starred" has no summary line, so row heights are uneven. | rhythm |
| Color & contrast | 8.0 | One accent. Every measured pair passes. Dark theme is sound. Contrast change renders. | restraint |
| Iconography | 7.6 | One Material Symbols set. The queue-add glyph reads as Add. Initials tiles are consistent. The Views filter icon is slightly abstract. | familiar-symbols |
| Consistency & polish | 7.6 (stability 8.4 light, 8.4 dark, 8.3 at 200%) | Components repeat faithfully. Minor mismatches: disabled rows drawn as enabled, and a value row for binary Mono audio. | consistency |
| Clarity | 7.6 | Specific verbs and good error and empty copy. Small nits: "Subscribe to podcasts to fill Views…" shown on Library, and the Views-root status line. | plain-language |
| Platform fit | 8.3 | Looks 8.4, Behaves 8.2 (table above). | at-home |
| Interaction & feedback | 8.2 | Undo and Redo with focus restoration. Drafts survive process death. Sync error and recovery. Ctrl+F, Ctrl+P, Ctrl+A. Back order is right. | forgiveness |
| **Overall** | **7.9** | It serves the task well and feels at home on Android. The weakness holding it down most is the Views root's hierarchy. | — |

Lowest category is Hierarchy at 7.5, so Overall may be at most 9.5; the limit does not bind. Landscape (rail plus side-by-side player) holds the same scores.

### Tablet

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.7 | Same scale as phone. Panes read well at 1280 dp. 200% stays two-pane (`tablet/large/*`). | hierarchy-by-type |
| Hierarchy | 7.4 | List-detail is clear. The default detail mixes a landing preview ("Open Playlist", "From New this week") with real selections. | primary-first |
| Spacing & density | 7.3 | Reading column capped. In landscape, about 200 dp of detail width is left empty at the right. The floating mini-player bar is 1196 dp wide with controls centred. Portrait Now Playing stacks with large empty areas (`behaviour/03-rotated`). | use-the-space |
| Color & contrast | 8.0 | Same as phone. Contrast change verified on pixels. | restraint |
| Iconography | 7.6 | Same as phone. | familiar-symbols |
| Consistency & polish | 7.4 (stability 8.3) | Same component quality. Adds the preview-vs-opened Playlist mismatch. Sheets anchor to the detail pane consistently. | consistency |
| Clarity | 7.6 | As on phone. The two-pane empty Library gives two complementary next steps. | plain-language |
| Platform fit | 8.2 | Looks 8.1, Behaves 8.3. | at-home |
| Interaction & feedback | 8.3 | Adds hover, a right-click menu, tooltips on focus, and the freeform window. | discoverable-commands |
| **Overall** | **7.7** | Strong list-detail and pointer parity. The weakness holding it down most is unused landscape width. | — |

Lowest category is Spacing at 7.3, so Overall may be at most 9.3; the limit does not bind. Portrait (single pane with rail) is no weaker than landscape on behaviour, but is visually sparser.

### Foldable

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 7.7 | Same as tablet. The cover matches phone. | hierarchy-by-type |
| Hierarchy | 7.4 | Same default-detail issue as tablet. The tabletop detail bar is pinned with a tinted background on scroll (05b). | primary-first |
| Spacing & density | 7.5 | The 852 dp inner splits ≈360/420. Book and tabletop splits sit exactly on the hinge. Less dead space than the tablet. | use-the-space |
| Color & contrast | 8.0 | Same as phone. Cover dark verified (11a). | restraint |
| Iconography | 7.6 | Same as phone. | familiar-symbols |
| Consistency & polish | 7.5 (stability 8.2) | Postures keep state and the player keeps running. Cover search reopens with the old query and the caret at the end (finding 1). | consistency |
| Clarity | 7.6 | As on phone. The no-results copy is good ("No Episodes match this Search. Try another word or clear search."). | plain-language |
| Platform fit | 8.4 | Looks 8.3, Behaves 8.4. Strong posture handling. | at-home |
| Interaction & feedback | 8.2 | As tablet, minus the retained-query snag. | forgiveness |
| **Overall** | **7.8** | The best posture handling of the three. The default-detail hierarchy and the retained Search query hold it down. | — |

Lowest category is Hierarchy at 7.4, so Overall may be at most 9.4; the limit does not bind. For each layout:
- Flat and book: list-detail split at the hinge.
- Tabletop: list above the fold, detail below, rail kept at ≥840 dp per `AdaptiveFrame.kt:72–82`.
- Cover: the phone layout.
- Rotation 3: `probes.log` reports "display rotation is 3, wanted 1", then "verified rotation tabletop 1 (2152, 2076)". 05a and 05b are upright, with the horizontal hinge respected, so posture handling is judged correct at the rotation that was captured. Whether rotation 3 itself was ever displayed is an evidence gap.

---

## Findings, ranked

All findings are minor. None fails a checklist item.

1. **Search reopens with the old query, so typing appends to it.**
   - Target and evidence: fold cover, `fold/probes/14-cover-search` → `15-cover-query`. Code is shared, so all targets are affected.
   - Measured: the field opens FOCUSED with "quiet" and the caret at the end. Typing "quiet" gives "quietquiet" and 0 Episodes.
   - Principle: forgiveness and predictability. Not FLOW-02, since focus is where expected.
   - Likely cause: `SearchScreen.kt:57` seeds `text` from `browsing.context.searchText`, which is deliberate browsing-context persistence, but places the caret at the end.
   - Smallest fix: when restoring a non-empty query on entry, select all of it (`TextFieldValue(text, TextRange(0, text.length))`) so typing replaces it and the Clear button still works.
   - Note: this is partly a harness artifact (the probe assumed an empty field), but a person reproduces it the same way.

2. **Disabled audio-effect rows look enabled.**
   - Target and evidence: all targets, `sim/*/light/50-settings`, `settings/*/` on protocol 11.
   - Measured: Trim silence and Normalize volume render `#1B1B21`/`#46464F`, the same as enabled rows. Tapping does nothing. One explanatory note sits above them.
   - Principle: feedback (state visibility). AX-01 still passes, because the disabled state is exposed.
   - Likely cause: `ValueRow` (`EditorComponents.kt:48–62`) passes `enabled` only to `clickable`.
   - Smallest fix: apply M3 disabled colours (`onSurface` at 38%) to the label and value when `!enabled`, or show the value as "Needs a newer server".

3. **One Playlist, two renderings in the detail pane.**
   - Target and evidence: tablet and fold, `sim/tablet/light/10-playlists` vs `11-queue`, `fold/probes/24-local-playlists`.
   - Measured: the preview has no handles, menus or tabs, and the list row is unselected. The opened view has all three and highlights the row.
   - Principle: consistency. SIDE-04 is judged a pass because the preview is a landing summary, not a selection.
   - Likely cause: the default detail route renders a summary component.
   - Smallest fix: open the Active Playlist as the default detail, with its row selected, instead of a summary. Alternatively, title the summary as a dashboard ("Now in Default").

4. **Views root status line.**
   - Target and evidence: all targets, `sim/phone/light/40-views`, `sim/tablet/light/40-views`.
   - Measured: "New this week · No matches · Edit this View" sits above "Latest Episodes". The View name appears twice on one screen, and the line reads as a heading with nothing under it.
   - Principle: primary-first and clarity.
   - Likely cause: the first View's empty result is surfaced inline as a fallback.
   - Smallest fix: make it a one-line notice under the "Latest Episodes" heading ("New this week has no matches yet · Edit"), or drop it when a fallback list is shown.

5. **Binary settings use mixed controls.**
   - Target and evidence: all targets, `audio/*/04-listening-row`, `AudioSettingsEditor.kt:55`.
   - Measured: Mono audio (on/off) opens a sheet. Volume boost and Resume with context are Switches.
   - Principle: consistency. This is a design preference; a per-podcast "Default" choice would justify the sheet there, but not in global Settings.
   - Smallest fix: use `SwitchRow` for Mono audio in global Settings.

6. **Unused landscape width on tablet.**
   - Target and evidence: tablet, `sim/tablet/light/30-library`, `41-view`, `00-start`.
   - Measured: detail content ends around x≈555/604 of the sheet, about 200 dp short of the edge. The mini-player bar spans 1196 dp with controls in the middle 600 dp.
   - Principle: use-the-space (L4 Adapted).
   - Smallest fix: centre the 592 dp reading column inside the detail pane, and align the mini player's transport with the detail column.

7. **Copy nit.**
   - Evidence: phone, `fallback/phone/14-after-hide`, `probes 21`.
   - Measured: the empty Library says "Subscribe to podcasts to fill Views with their Episodes." while the person is on Library.
   - Principle: plain-language.
   - Smallest fix: "No Subscriptions yet. Add podcasts to start your Library."

**Design preferences, not defects:**
- At 200%, the phone top bar moves actions to a second row (`phone/large/01`).
- Landscape phone forms hide the title bar while the IME is up (`phone/editing/24`).
- "Timeline" is abbreviated at large text.
- The persistent top-bar Undo crowds the Library bar.

**Fixture artifacts, not scored:**
- The silent MP3 makes rows say "45 min" while the player says 37:20.
- The dark APKsim Undo icon appears after the in-app theme change, as the brief expects.

### Highest-impact design opportunity per target

| Target | Opportunity |
|---|---|
| Phone | Make the Views root a real home. Lead with the first View that has matches, or a compact "Today" summary, and fold the no-match notice into it. This raises Hierarchy and Clarity together. |
| Tablet | Use landscape width with a supporting pane. Keep Now Playing / Entries docked as a third, supporting pane when expanded, instead of covering both panes, and centre the reading column. This lifts Spacing and Hierarchy. |
| Fold | In tabletop while playing, put the transport on the lower half and the current Playlist's Entries on the upper half automatically. The posture code already does the split for Now Playing; extending it to the playing state of list screens would make tabletop the natural listening pose. |

## Next step

| Field | Value |
|---|---|
| Target | Views root hierarchy, all targets |
| Anti-pattern | Status line posing as a heading |
| Root cause | Fallback content composed without its own heading model |
| Change | Finding 4's fix, plus finding 1's select-all |
| Principle | primary-first, forgiveness |
| Expected effect | Hierarchy +0.3 to +0.5 on every target; Consistency +0.1 to +0.2 on fold |

## Evidence gaps

**N/O per the brief:** physical hinge, live TalkBack, physical performance (RESP-01, RESP-02, FOOT-02), timed typing, release footprint.

**Not captured:**
- Page Up/Down and international layouts.
- Drag feedback, autoscroll and drop Undo.
- Pointer shapes.
- Reduced motion and mid-transition frames.
- Permission prompts and notifications.
- Sharesheet invocation.
- The two-tap Unsubscribe and any destructive confirmation.
- Download progress.
- Connected displays and drag-and-drop between apps.
- A keyboard route back to the collapsed pane (SIDE-03).
- Rotation 3 itself on fold (see the fold notes).

**Pixels not viewed:** about 62% of inventory frames were judged from trees and logs only (listed under Disclosures). Their trees showed no divergence from the frames that were viewed, but layout or colour defects visible only in pixels could be missed there.
