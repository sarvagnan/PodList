| Calibration | Typography | Hierarchy | Spacing | Color | Icons | Polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things 02 | 9.1 | 9.2 | 9.0 | 8.1 | 8.5 | 8.8 | 8.6 |
| BBEdit 30 | 7.7 | 7.8 | 7.9 | 6.7 | 6.1 | 7.0 | 7.6 |

Things’ blue headings and indented tasks make a long list easy to scan, though the trial copy is faint. BBEdit aligns dense command columns well. Mixed pictorial icons, ellipses and the faint “click to set” weaken the result. I read the guideline calibration references and scored both images before opening PodList. I saw no prior PodList grade.

# Astra · PodList Android rotation supplement

**All 12 editing runs recover the right draft, focus and keyboard in landscape and on return. The clearest failure is a clipped Name label that stays clipped when the phone turns upright.** Every display also briefly reports zero Episodes for a podcast with five. The tablet and open Fold make the contradiction visible in adjacent panes.

## Frame

The task is to keep browsing Deep Field, following playback or naming a View or Playlist through a portrait → landscape → portrait turn. The audience is listeners doing short edits and glancing at a personal player. I value a calm, legible current action and enough context to resume. The fixed choices are Views, Playlists and Library as the three destinations, View terminology, PodList blue, and artwork-led players with no visible podcast or Episode titles. The large monogram, skip circles and numerical queue position give the player character. “MH” and a date still cost recognition when several Episodes share art. The accessibility tree gives much better identification.

I applied UI_Guidelines `05ce726` to these tasks only. Android 16 API 36 Google APIs x86_64, SwiftShader, isolated Boat VMs, English, Light, default text scale. Other accessibility settings unknown. Current Android debug build 0.1.0 based on `f98800b0`, compile 37.2, target 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. Expressive styling is optional. The supplied APK identity begins `017ff40aa135`. I did not build or install it.

For comparison I opened BuzzKill’s published Android picker 01 and Google Calendar’s tablet 02 and Fold 01 beside the audit material. The Sol examples are visual references, with no known density or transition evidence. BuzzKill pairs each action with its consequence. PodList’s quieter, evenly aligned condition names and values read faster, though “Any” gives less guidance. Calendar keeps about 69% for the week alongside the month and preserves the event beside the month on the inner display. PodList similarly keeps selection visible when it adds a pane. Its highlighted Deep Field row and dark metadata are particularly effective. Calendar’s tablet reference dates to 2024 and the Fold to 2025. A current Google podcast editor comparison is unavailable. I see no imported platform idiom. The phone’s clipped label breaks Android’s inset and sizing expectations.

## Flows and evidence

Verified `podlist-grading/android-35-rotation/PodList-Android-rotation.zip` SHA-256 `1ebf67b1511f872b907cb0087ac3f38a5abef8948aac6b90fea2329911c8bdd4` and all 240 SHA256SUMS entries in a fresh temporary directory. For each directory below, **P, L and R** mean `1-portrait`, `2-landscape`, `3-portrait` with PNG, XML and JSON. I inspected all 60 stills, parsed all trees and metadata, checked the 20 event pairs and visually reviewed intermediate frames in both directions for all 20 `raw.mp4` files. FFmpeg decoded 1,876 frames. I used timestamped change strips, then larger extracts around suspect steps, including low-change frames. FFmpeg’s raw output warned about duplicate time ticks. Decoded counts matched FFprobe presentation timestamp counts per file. I used the original timestamps. Stills bracket the video and can differ by a player tick. The phone Travel and inner Playlist runs have longer windows per the archive.

| Folder and device | Portrait in px | dpi | P → L width in dp | Layout |
|---|---|---:|---|---|
| phone · Pixel 7 | 1080 × 2400 | 420 | 411 → 914 | Bottom destinations to rail, except compact editors |
| tablet · Pixel Tablet | 1600 × 2560 | 320 | 800 → 1280 | Rail, bounded detail to paired panes |
| fold · Pixel 9 Pro Fold open | 2076 × 2152 | 390 | 852 → 883 | Paired panes in both |
| cover · same Fold closed | 1080 × 2424 | 390 | 443 → 994 | Compact to short wide layout |

The table gives **event seconds from events.json / observed video samples in seconds**. Within each half, the first time is the landscape leg and the second the return. Event and recording clocks are separate. Tablet rotations are 1 → 0 → 1, others 0 → 1 → 0. All P/L/R process IDs match within their own run. No inference about Activity identity follows.

| Directory under archive root | Events | Video samples | Observation |
|---|---|---|---|
| phone/library | 2.52 → 11.72 | 3.71 → 13.07 | Local loading, then zero on return, five at 13.53 |
| phone/player | 2.52 → 12.45 | 3.73 → 12.74 | Pale frames before restored transport at 4.39 and 13.80 |
| phone/playlist | 2.52 → 13.46 | 4.70 → 15.92 | Keyboard cuts into Weekend, then single row by 5.36. Footer comes back before keys |
| phone/view | 2.52 → 13.06 | 4.48 → 14.82 | Match count and Create precede visible field, then shifted portrait |
| phone/custom-view | 2.51 → 10.83 | 4.15 → 12.01 | Rail and Create before usable input, then same shifted form with Travel |
| tablet/library | 2.51 → 10.09 | 3.95 → 11.17 | Five beside zero, zero on return, five by 11.60 |
| tablet/player | 2.51 → 10.72 | 3.12 → 12.46 | Stacked player splits and recombines around a pale transition |
| tablet/playlist | 2.52 → 11.83 | 4.78 → 13.77 | Footer low before keys, rises at 4.92 and 13.80 |
| tablet/view | 2.52 → 10.86 | 4.25 → 12.20 | Conditions shorten then expand above keys |
| tablet/custom-view | 2.52 → 12.80 | 4.93 → 14.90 | Travel already present before landscape keyboard at 5.63 |
| fold/library | 2.51 → 10.36 | 3.74 → 11.64 | Five beside zero twice, reconciled at 4.32 and 12.12 |
| fold/player | 2.52 → 10.76 | 4.32 → 12.01 | Art stays left, transport right after redraw |
| fold/playlist | 2.51 → 10.61 | 4.79 → 12.45 | Split keyboard restored, footer moves with it |
| fold/view | 2.51 → 11.48 | 3.77 → 14.15 | Twin loading messages and mini-player, later keyboard disappears and returns |
| fold/custom-view | 2.53 → 11.67 | 4.45 → 13.97 | Travel and footer before split keys, correct return |
| cover/library | 2.53 → 10.76 | 3.53 → 11.29 | Zero before rows in both directions |
| cover/player | 2.51 → 10.42 | 3.15 → 10.98 | Transport moves right then below art |
| cover/playlist | 2.53 → 10.30 | 3.57 → 10.98 | Input reflows, local loading above keyboard on return |
| cover/view | 2.51 → 11.06 | 3.65 → 12.28 | Name above match count, returns closer to title |
| cover/custom-view | 2.51 → 10.49 | 3.61 → 11.34 | Travel and keyboard restored, small position difference |

### Measured continuity

* In all 36 editor JSON records the IME is shown and the named EditText is focused with New View, Travel or Weekend as appropriate. All 24 View checkpoints retain “15 Episodes match” at rest. This does not establish uninterrupted focus, selection or composing spans between samples.
* The four Library P/R app-node sequences match exactly, including bounds. So do all four Playlist sequences and all four tablet and inner View pairs. Native image differences include system indicators, the caret, keyboard suggestions and selection handles. I compared app nodes separately. The compact View exceptions are measured below.
* All 12 player trees expose “Market Hours · The long life of a shipping container · Entry 2 of 4” and Pause. Elapsed XML readings P/L/R are phone 12:39/12:50/13:02, tablet 12:39/12:47/12:58, inner 14:30/14:39/14:49 and cover 16:11/16:19/16:30. Pause returns to exactly its original bounds in each. On phone it changes from 112 × 88 dp to 112 × 64 dp. These observations support timeline continuity only. The single silent fixture cannot demonstrate uninterrupted sound.


## Priorities and implementation checks

1. **Keep the whole Name field visible and restore the reader’s place.** In `phone/view` L the scroll viewport y=74–226 is only 152 px (57.9 dp) tall for a 171 px field. Its label has 26 px of XML height available versus 48 at P. The actual blue ink at x=575–656 starts against the crop at y=74. Counting rows with red channel below 130 inside the PNG label bounds gives 12 rows in L and R versus 23 in P (x=84–165, y=346–393). Travel retains 15 rows. Both values and commands remain readable. The label itself is cut through, so I count WIN-03 against the phone even though the draft survives.

   At the same portrait size, “Show Episodes where” moves y=612→548 in `phone/view` and 612→551 in `phone/custom-view`, up 24.4 and 23.2 dp. The viewport top remains 304. On `cover/view` it moves 594→556 (15.6 dp), on `cover/custom-view` 556→552 (1.6 dp, within tolerance). The tablet stays at 410 and inner at 578 or 536. This is a changed scroll offset after a round trip, beyond the intended reflow. I charge FLOW-02 once for the offset, without duplicating it under FLOW-01.

   In the frozen `apps/android/app/src/main/kotlin/app/podlist/`, `ViewEditor.kt:111–123` puts the padded, focused field in a weighted LazyColumn above the footer. `BrowsingState.kt:22–49` saves the list offset and `EditorComponents.kt:232–256` requests focus. A focus adjustment becoming the restored offset is plausible. The evidence cannot isolate Compose’s role. Make room for the full outlined field with inset-aware compact spacing or share a row with actions as Playlist does. Preserve the pre-turn user anchor independently of any temporary IME reveal. Verify full glyphs, stable caret and ≤2 dp portrait drift in both name cases and with enlarged text.
2. **Stop announcing an empty list during loading.** See all four Library recordings above, especially `tablet/library/raw.mp4` at 3.946 s and `fold/library/raw.mp4` at 3.736 and 11.636 s. The source pane explicitly says five, detail zero. `PodcastPageScreen.kt:301–320,465–486,614–617` substitutes a zero count before the display model is ready and renders it in a polite live region alongside progress. A spurious announcement is possible, unheard here. Keep the last matching feed/query snapshot or say “Loading Episodes…” until ready. Only announce zero for a completed empty result. Test slow local reads and a real empty feed.
3. **Keep the editor present while the keyboard returns.** At `fold/view/raw.mp4` 13.42 s the form and keyboard are visible, at 14.15 the keyboard is absent and Create is near the screen bottom, and at 14.39 it is back. In `phone/view/raw.mp4` 4.48 s Create is present without a visible field, at 4.75 the field and rail are visible, at 5.05 the rail has gone. `PodListScreens.kt:79–91,235–285,320–325` waits on browsing and draft state, draws loading placeholders and switches the editor header on keyboard visibility. `AdaptiveFrame.kt:62,90` also keys visibility to IME insets. The manifest handles uiMode explicitly and uses adjustResize. Activity recreation and inset sequencing are plausible contributors. Retain ready screen data across configuration changes, reserve the editor geometry while restoring focus and verify on hardware before attributing pale frames or keyboard cycles to app code. Avoid a fixed delay.
4. **Improve short-window context.** In `phone/library` L, two full rows fit in the 219 dp scrolling region, with the third cut at the mini-player. Cover has 226 dp. The 48 dp Play targets on full rows become partial at the scroll boundary. These are ordinary viewport edges, with scrolling untested. Search becomes a named icon. Both compact View editors hide conditions behind a scroll with no visible hint while keys are up. Preserve the match count and add an accessible way to reveal conditions without submitting. Keep the player identity rule, but make Episode details easy to rediscover and test equivalent art with multiple entries on one date.

### Contrast and geometry

I sampled dominant solid ink and its local backing inside native PNG text bounds, assuming sRGB and using WCAG relative luminance. In `view` P on phone, fold and cover and L on tablet, Name #2B50C8 on #FAF8FF is 6.46:1, Discard draft on #E9EAFA 5.71:1 and white Create View on blue 6.81:1. Example phone P bounds are [84,346–166,394], [415,1407–624,1460] and [782,1407–975,1460]. In `phone/library` L the first title #1B1B21 and date #46464F on #FAF8FF give 16.27 and 8.86:1. Elapsed time at [1457,468–1533,505] in `phone/player` L gives 15.57:1 on #F4F3FC. These clear 4.5:1. Untested artwork, backgrounds, nontext controls and variants preclude a blanket contrast pass.

The tablet rail is 80 dp wide, the L Library source pane 412 dp and Search 560 dp across both widths. Both panes start at y=0 and end at 1392 px. The inner P pair runs x=195–995 and 1054–2076, both y=0–1898 above the mini-player. The Search field grows from 387 to 418 dp. Source and detail actions align at y=155 px. These measurements come from the Library XML. XML bounds are exposed geometry, not a hit test.

## Cross-screen inventory

Across P/L/R no success, error, waiting question, Undo, confirmed empty state or blocking notice appears on any of the five screens. “0 Episodes” is a loading defect. Those six columns are therefore uniformly absent.

| Screen | Main action | Help | Waiting feedback |
|---|---|---|---|
| Library | Dark trailing Play and Add per row | Show podcast details where space allows | Blue spinner, “Loading local Library…” and thin line under count |
| Player | Blue Pause between 15 and 30, below or right of art | None | Timeline and remaining time |
| Playlist | Blue Create Playlist trailing, Discard draft beside it | None | Local loading on cover return |
| View | Blue Create View trailing, Discard draft beside it | Conditions kept until creation, above rules | Counting… then 15 Episodes match |
| Custom View | Same as View | Same as View | Same match region |

Compact L breaks the sibling pattern. Phone Create Playlist text starts y=180 and Create View y=284, cover 224 and 341. One sits beside Name, one in a second band below. The portrait pairs align at y=1407 and 1502 respectively. Tablet and inner pairs align at both widths. The duplicate Library spinners at `tablet/library` 3.46 and `fold/view` 3.77 also obscure which pane is waiting.

## Checklist

All 81 core IDs have a verdict below. Mac and web extensions are N/A by target and excluded. A pass concerns the sampled task only. I count the supplied automated rotation steps and measurements as a limited flow run. I exclude deliberate resize, system rotation and keyboard accommodation from the 2 dp stability test. I leave FLOW-01 unverified because transient app movement cannot be separated reliably from inset changes. FLOW-02 tests the settled editor scroll and focus return only.

| Scope | Pass | Fail | N/O | N/A | Verified / applicable |
|---|---:|---:|---:|---:|---:|
| Phone | 13 | 4 | 46 | 18 | 17/63 · 27.0% |
| Tablet | 18 | 1 | 46 | 16 | 19/65 · 29.2% |
| Inner | 18 | 1 | 46 | 16 | 19/65 · 29.2% |
| Cover | 14 | 3 | 46 | 18 | 17/63 · 27.0% |
| Foldable combined | 16 | 3 | 46 | 16 | 19/65 · 29.2% |

* **Pass across displays** — CTRL-03, CTRL-07, LIST-02, LIST-06, APPEAR-09, APPEAR-10, TYPE-02, TYPE-03, TYPE-07, TYPE-08, COPY-01, COPY-04, AX-02, plus a qualification on CTRL-03. Persistent Name and scoped Search labels are present in code and the tested states. The phone’s geometric crop is charged to WIN-03. The visible list headings, pill and check selection, coherent symbols, legible title and date weights, quoted Playlist, action verbs and casing ground these passes.
* **Minor fail across displays** — APPEAR-11, contradictory or premature zero during loading. No score cap.
* **Major fail** — FLOW-02 on phone, cover and combined foldable, for the scroll drift in priority 1. Pass on tablet and inner. WIN-03 fails on phone for clipping and passes elsewhere at the settled sizes.
* **Minor fail** — FLOW-07 on phone, cover and combined foldable for the two compact Create locations. Pass on tablet and inner.
* **Pass on tablet, inner and combined foldable** — FLOW-05 and SIDE-04 for the paired geometry and highlighted Deep Field source. N/A on phone and cover with no paired navigation pane.
* **N/O** — APPEAR-03,04,05 · AX-01,04,05 · COPY-02,03 · CTRL-04,05,06,08 · DATA-01,04,05,06 · DRAG-01,03,05,06 · EDIT-02,05 · FLOW-01,03,04,06 · FOOT-02 · KEY-01,04,06,07,08 · LIST-07 · PTR-03,04 · RESP-01,02 · SET-01 · START-01–07 · TYPE-05.
* **N/A** — CTRL-02, DLG-01–05,07,09, LIST-01,03,04,05, TYPE-06, COPY-05, TOOL-06 and SIDE-03. These samples have no checkbox hierarchy, dialog or popup, data table, disclosure tree, long reading passage, generated content or user-hidden toolbar or pane.


## Android fit

Native means conventional in the observed portion, Adapted means custom while retaining Android behavior. Judgments are partial. B3 covers same-process configuration continuity only. No credit for surviving process death. B5 concerns rotation only. B8 compares the two actual window layouts, without implying a live handoff.

| Signal | Phone | Tablet | Inner | Cover | Combined Fold | Basis |
|---|---|---|---|---|---|---|
| L1 | Adapted | Native | Native | Adapted | Adapted | Three clear selections, rail when wide, compact IME hides Up and title |
| L2 | Adapted | Adapted | Adapted | Adapted | Adapted | Material fields and icons around distinctive blue transport |
| L3 | Foreign | Native | Native | Adapted | Adapted | Clipped phone label. Other settled fields clear the IME. Sample Back targets 126/96/117/117 px equal 48 dp |
| L4 | — | Native | Native | Adapted | Adapted | Useful list and detail, bounded input, short cover keeps rail with one detail |
| L5 | — | — | N/O | N/O | N/O | No separating hinge trial |
| B1 | N/O | N/O | N/O | N/O | N/O | System Back untested |
| B2 | N/O | N/O | N/O | N/O | N/O | Useful names in XML, no actual TalkBack or preferences test |
| B3 | Adapted | Adapted | Adapted | Adapted | Adapted | Draft and player restored despite loading and variable scroll |
| B4 | — | N/O | N/O | N/O | N/O | No external input trial |
| B5 | — | Native | Native | Adapted | Adapted | Task retained on resize, with cover drift |
| B6 | — | N/O | N/O | N/O | N/O | No connected display |
| B7 | — | — | N/O | N/O | N/O | No fold or unfold during a task |
| B8 | — | — | Adapted | Adapted | Adapted | Same device, distinct treatments at actual sizes |

Looks / Behaves → (Looks + 2 × Behaves) ÷ 3, rounded to tenths. Phone 7.1 / 7.0 → 7.0 capped to **6.9** by WIN-03. Tablet 8.4 / 7.5 → **7.8**, inner 8.5 / 7.4 → **7.8**, cover 7.8 / 7.0 → **7.3**, combined 8.1 / 7.1 → **7.4**. The split layouts earn the higher Looks marks. Restoration earns Strong behavior at its lower edge where geometry drifts, higher where it holds. Repeated loading keeps all below exemplary.

## Scores

The following **supplemental** orientation marks use the rubric bands for the usability of each settled composition. Portrait includes the return. Rotation is the light-mode stability sub-score for the recorded turn, including transient feedback, input and anchor continuity. These three numbers are diagnostics, never averaged into Overall.

| Display | Portrait | Landscape | Rotation | What changes the judgment |
|---|---:|---:|---:|---|
| Phone | 7.1 | 6.1 | 5.8 | Strong initial navigation and stacked play controls. Compact Playlist works, View loses part of its label and retains that cut on return |
| Tablet | 7.7 | 8.2 | 7.2 | Tall single-column Playlist leaves a large void. Landscape puts existing lists to work beside bounded forms. Exact return offsets outweigh loading churn |
| Inner | 8.1 | 7.9 | 7.0 | Persistent selection and player split. Landscape cuts into the scrolling Mentions row at y=1079. Keyboard cycles and repeated false counts lower rotation |
| Cover | 7.7 | 7.0 | 6.5 | More room for conditions upright. Landscape fits Name, count and Create but loses rule context. One drift beyond tolerance |
| Foldable together | 7.9 | 7.4 | 6.5 | Strong separate layouts. The weaker cover return sets the stability band |

| Category | Phone | Tablet | Inner | Cover | Foldable | Evidence and principle |
|---|---:|---:|---:|---:|---:|---|
| Typography | 6.3 | 8.1 | 8.0 | 7.8 | 7.9 | Clear title, date and value weights. Phone Name crop and compact player wraps limit craft |
| Hierarchy | 7.4 | 8.2 | 8.3 | 7.6 | 8.0 | Pause dominates skip and tools. Highlighted source beside detail adds context. Monogram takes precedence over identifying details by design |
| Spacing and density | 6.3 | 7.8 | 8.0 | 7.1 | 7.5 | Regular 78 dp phone Episode pitch, constrained editor height, bounded tablet fields and persistent inner panes. Adaptability |
| Color and contrast | 8.2 | 8.3 | 8.3 | 8.2 | 8.3 | Measured readable blue actions, check plus green and shape plus tint. Some secondary player tools share the accent. Color restraint |
| Iconography | 7.6 | 7.7 | 7.7 | 7.6 | 7.7 | Strong skip numerals, matching search and Up. Small queue and Add symbols need more interpretation. Conventions |
| Consistency and polish | 5.9 | 7.2 | 7.0 | 6.5 | 6.5 | Stability 5.8 / 7.2 / 7.0 / 6.5 / 6.5 respectively. Uniform editors at rest except compact action placement. Transient zero and keyboard shifts hurt craft |
| Clarity | 6.8 | 7.5 | 7.4 | 7.0 | 7.2 | Explicit Create and Discard verbs and match count help. Inconsistent counts, hidden conditions and similar art increase recall |
| Platform fit, partial | 6.9 | 7.8 | 7.8 | 7.3 | 7.4 | Weighted signals above. Adaptive layout and Android lifecycle |
| Interaction and feedback, partial | 6.6 | 7.3 | 7.1 | 6.9 | 7.0 | Position and drafts recover. Partial rendering and misleading count weaken trust. No evidence of save, undo or latency |
| **Overall for rotation samples** | **6.6** | **7.6** | **7.5** | **7.0** | **7.2** | Holistic task judgment. Phone editing loses legibility. Tablet and inner preserve context best but temporarily contradict it. Cover remains useful despite drift |

FLOW-02 caps stability and therefore polish at 6.9 for phone, cover and combined Fold. The two other stability scores permit up to 8.9. No blockers. Lowest category plus two gives respective Overall ceilings of 7.9, 9.2, 9.0, 8.5 and 8.5. The combined Fold judgment retains the cover failure and credits the paired inner layout. It does not estimate physical folding quality.

## Next check and limits

First repeat both compact View rotations after fixing field fit. Compare full label ink, original scroll anchor, unchanged text and both reachable commands. Repeat with a manual scroll and nonterminal caret so a fix cannot pass by resetting the entire list. Then compare all four Library turns frame by frame for an unearned zero. Preserve the blue hierarchy, vocabulary, three destinations and artwork-led player.

The square videos contain recording margins and sparse frames. Pale intervals, rotation snapshots, IME redraws and missing intermediate frames cannot establish app-owned stalls, physical frame rate or timing against RESP thresholds. No independent traces, generator script review, device operation, repeated timing runs or new builds. No dark or large-font evidence, split-screen or medium-width phone run, manual scroll recovery, hardware keyboard, actual submission, destructive recovery, production sync or audio validation. The archive supports these rotation grades only.
