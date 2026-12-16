# Astra · Android Fold live handoff

**Fold 7.1 · Unfold 6.4 · Combined 6.5 / 10.** The task survives every round trip. Opening the device at one reproducible reading point advances the list **45.5 dp without a scroll**. Closing can briefly squeeze two panes onto the cover. Both effects disappear from a review limited to polished, independently opened final screens.

## Frame and independence

- Resume the same listening, browsing or editing task after moving between displays, including the same place within a list.
- Android book foldable, Pixel 9 Pro Fold emulator, API 36, SwiftShader, English, light, default scale, 390 dpi. Logs give 852 × 883 dp inner (2076 × 2152 px), 443 × 994 dp cover (1080 × 2424 px). Current development build, Compose Material 3. Exact library and build SDK versions unverified.
- Foreground reader and editor with background listening, designed for a returning listener. Owner choices retained throughout are Views, Playlists and Library, the term View, brand blue and artwork-led players.
- Fresh review of this supplement only. No prior PodList grading exposure, other reports or scores consulted. I received the recording conditions and task description. I used UI_Guidelines at `05ce726`, CRITIQUE, core checklist, rubric and Android platform fit.
- Before inspecting PodList screens I opened Things 02 (Project Headings) and BBEdit 30 (Menus & Shortcuts). Things is the closer reference. Its selected project, quiet section breaks and aligned tasks let a reader recover their place quickly. BBEdit keeps the selected category, menu and command relationships legible at much higher density. I used those relationships as the craft bar. Neither still demonstrates live resizing. A contemporary Google reference capture was unavailable in scope.

## Evidence and coverage

All paths below are relative to `podlist-grading/android-35-handoff/evidence/`. Supplied `apk.sha256` identifies `f306a97744e3c34336b29d42dd8e9e4d20ae95f221dbaddd4ca758e39004d51b`. I reviewed the frozen source, scripts and recorded emulator flows. No rebuild or independent APK verification.

17 round trips, **17 folds and 17 unfolds**, 51 native PNG/XML/JSON checkpoints. Each of `runs/` and `direct/` has player, library, typing, dismissed, scroll and cover-scroll. Only cover-scroll starts outside. Three `anchors/runs/middle-*` and two `position/runs/workshop-*` add targeted scroll repeats. See `scripts/handoff.py`, `anchor.py`, `position.py`, the per-run `events.json`, logs, paired recordings and `sheets/`. I used XML for positions, native images for visibility, timestamped frame sequences and decoded video samples for order. Times below are local to each recording. Capture clocks and XML/PNG acquisition are not synchronous.

All 17 closing events encountered Android's swipe lock. The script dismissed keyguard. All 34 results returned to MainActivity, with the same PID within each trip. There was no scripted relaunch during recording. The raw mirror can show only the left part of the expanded surface. The emulator feed can stretch a portrait surface or temporarily show a narrow mirror. I excluded those crops, black borders, lock transitions and obscured intervals from app failures.

## What survives

| Task | Fold to cover | Unfold to inner |
|---|---|---|
| Player | Market Hours, shipping container episode, Default entry 2/4, Pause still offered. XML clocks 15:39 → 15:52 and 16:11 → 16:25. | Same episode, 16:03 and 16:36. Artwork beside transport again. The silent fixture proves displayed progression only. |
| Library | Deep Field, five episodes and the paused mini-player remain, with Library selected below. | Deep Field highlighted again, list and detail visible, Library in the rail. Search Episodes stays unfocused. |
| New View | Name stays focused with Travel in runs and TravelTravel in direct, already present before switching. Keyboard shown in typing, hidden in dismissed. | Both strings and both keyboard intentions preserved. In typing, Create View text returns to y=1269 px on both inner captures, versus 1502 on cover. With keyboard dismissed these are 1971 and 2262. |
| Search | All 15 results, focused empty field, keyboard hidden. No reset to the first episode. | Same scope, focus and hidden keyboard. Specific position loss below. |

Across these screens the recurring playback controls stay in the bottom strip when collapsed, transport leads in the expanded player, and the editor keeps Discard draft and Create View together at lower right. No success, error, waiting question, Undo, empty or blocking app message appeared. The editor's draft explanation stays beside its conditions. No mismatch of like messages observed.

### Nonzero reading points

Measured from each XML title's top minus its own scrollable viewport top (615 px inner, 631 px cover). Triplets are checkpoint 1 → 2 → 3 in native pixels. At this density 2 dp is 4.875 px.

| Runs | Tracked title | Relative y | Reading |
|---|---|---|---|
| runs/scroll, position/runs/workshop-1 and -2 | The workshop as a notebook | 147 → 147 → 36 each | Fold holds. Unfold loses 111 px in all three. |
| anchors/runs/middle-1 through -3 | What the Voyager records were for | 311 → 311 → 311 each | Exact at this other middle point. |
| runs/cover-scroll | Repairing a chair, twice | 155 → 155 → 155 | Exact in reverse order. |
| direct/cover-scroll | Repairing a chair, twice | 98 → 98 → 98 | Exact in reverse order. |
| direct/scroll | Repairing a chair, twice | 18 → 98 → 98 | Last page. Viewport grows by exactly 80 px from 1283 to 1363. Consistent with filling the larger viewport. Original bottom alignment does not return. |

**FLOW-02 major, unfold.** Compare `position/runs/workshop-2/{1-inner,2-cover,3-inner}.{xml,png}`. Workshop starts at absolute y=762, 778, 651. Counting galaxies moves 949 → 965 → 838. The preceding progress line disappears. Initial and final dimensions match, the same rows still fit and no hand scroll intervenes. The temporary wide detail column at 14.00 s in display.webm already lacks that progress line. This is a repeatable loss of part of a row, short of losing the episode or restarting the list. The end clamp above is not counted as a second failure.

### Transition quality

- **Fold.** At 15.80 and 16.12 s in `direct/cover-scroll/display.webm` the compact bottom bar is already present but the directory still takes half the width. Views collapses to a single letter and ellipsis, and “Repairing” breaks into fragments. By 16.40 s the single pane is readable. See raw.mp4 at 15.48–15.81 s and `position/runs/workshop-1/display.webm` at 8.42–8.69 s. Actual line breaks and two distinct app bars establish a transient compact layout error even after correcting aspect ratio. **APPEAR-11 minor** for the incoherent intermediate layout. No persistent obstruction.
- **Unfold.** In `position/runs/workshop-2/display.webm` at 14.00/14.33 s Search fills a centered column beside the rail. By 14.95 s the directory appears and the field moves right. Similarly `runs/library/display.webm` 13.72 → 14.25 s. The secondary adjustment is conspicuous. I treat pane placement as part of the requested resize, with FLOW-02 reserved for the unrequested vertical drift. In `direct/typing/display.webm` at 14.98–15.11 s Gboard briefly covers the footer before it returns above the keys at 15.17 s. Name stays visible. The corresponding system log records RESET_NEW_CONFIGURATION and onShown. **APPEAR-11 minor** for sampled visual discontinuity, with ownership of inset timing uncertain. No answer prompt was lost.
- **Attribution limits.** Both player folds show pale nearly empty frames between keyguard and transport (runs display 8.07–8.24 s, player back by 9.12 s, direct 8.42–8.67 s, fading in at 9.13 s). Runs/library shows an old player image at 6.98 s. Direct/typing shows Search around 7.00 s before the editor. These look like display or task snapshots. The videos do not isolate which layer supplied them. I did not assign an app blank, wrong route, stall or restart. Likewise the wallpaper or logo on opening hides part of the switch. Continuous input focus, exact caret selection, gapless audio and every intervening frame are unverified.

## Scoped checklist

**12 of 19 applicable checks observed (63%).** This denominator covers the handoff only. Ten pass, two fail, seven N/O. Mac, web and unrelated workflows excluded.

- Pass at the tested sizes and appearance — FLOW-01 (no independent late core displacement established beyond resize and keyboard adjustment), FLOW-05, FLOW-06, FLOW-07, CTRL-03, DATA-01 for the live draft, SIDE-04, AX-02, APPEAR-09, WIN-03 for settled essential content and controls. List-edge fragments under scroll clipping remain distinguishable from a hidden focused field.
- Fail — FLOW-02 major on opening, APPEAR-11 minor on the sampled transitions above. FLOW-04 N/A, no follow-up question or error. No duplicate window or data loss penalty.
- N/O — FLOW-03, AX-01, APPEAR-03, APPEAR-05, RESP-01, RESP-02, FOOT-02. XML shows named controls including Pause, Position and Create View. A partially visible bottom row in the six middle inner dumps has a focusable 32 px strip without a name in the clipped tree. Full TalkBack exposure is unresolved. No delayed edit race, accessibility variants or five comparable device timings for latency and hitch tests.

## Scores

| Category | Fold | Unfold | Combined | Basis and principle |
|---|---:|---:|---:|---|
| Typography | 8.0 | 8.2 | 8.0 | Title, metadata and floating label clearly differentiated. Long titles wrap more than the exemplar. Hierarchy. |
| Hierarchy | 8.1 | 8.3 | 8.1 | Selected detail leads, blue transport stands out, initials alone give little episode identity. Content first. |
| Spacing and density | 7.6 | 8.0 | 7.7 | Comfortable rows and aligned actions, cover loses more reading space to fixed bars. Craft. |
| Color and contrast | 8.2 | 8.2 | 8.2 | MainActivity.kt light roles give 6.81:1 white on blue and 8.86:1 secondary on surface. Restrained emphasis, other modes untested. Accessibility. |
| Iconography | 8.0 | 8.0 | 8.0 | Skip intervals and transport read immediately, queue glyph needs familiarity. Conventions. |
| Consistency and polish | 7.0 | 6.0 | 6.1 | Stability **7.2 / 5.9 / 6.0**. Strong endpoint continuity on closing, competent overall given repeatable local displacement and staged reflow. FLOW-02 caps opening and combined at 6.9. Stability. |
| Clarity | 7.9 | 8.1 | 7.9 | Count, draft action and selected show clear. Player title relies on queue context. Feedback. |
| Platform fit | 7.6 | 6.7 | 6.9 | Looks 8.0 / 8.2 / 8.1, Behaves 7.4 / 6.0 / 6.3, behavior weighted twice. Adaptive conventions and continuity. |
| Interaction and feedback | 7.7 | 7.0 | 7.2 | Keyboard intent and playback survive, temporary footer occlusion interrupts immediate use. User control. |
| **Overall** | **7.1** | **6.4** | **6.5** | Strong closing recovery, competent round trip. The specific reading-position loss holds it below Strong. |

Android L1–L4 fit the platform in settled states, with native navigation, adapted artwork and bounded detail. B8 adapts to both windows with a rough intermediate frame. B7 is adapted on folding and breaks the Android continuity expectation on unfolding at Workshop. B1–B6 beyond the demonstrated live resize and field state, L5 physical hinge, other postures and real device behavior remain ungraded.

## First change to test

Keep the keyed reading anchor through the entire pane change. `AdaptiveFrame.kt` reconciles the pane count in a launched effect. `PodListScreens.kt` uses keyed EpisodeList rows, but `BrowsingState.kt` records idle positions even while the viewport changes. A temporary wide measurement can shorten the preceding row and normalize its offset before the final split. This mechanism is plausible, untraced. Compare the resize guard in `ViewEditor.kt`. Retain the pre-switch episode and offset until final measurement, cancel on a real scroll, and allow end clamping. Recheck Workshop at 147 ± 4 px, Voyager at 311 ± 4 px, the bottom page, both keyboard intentions and playback. Preserve all owner choices.
