# Astra · Android Fold live display changes

**Scope.** Resume the same search, subscription, player or unfinished View when closing and reopening a book-style Android foldable. This is a live-transition supplement for a listener who knows the app. Browsing and editing are foreground tasks, playback continues in the background.

**Evidence.** Pixel 9 Pro Fold emulator on Boat, Android 16 API 36, SwiftShader, English, light, default text and 390 dpi (2.4375 px/dp). Inner 2076 × 2152 (852 dp expanded), cover 1080 × 2424 (443 dp compact). Current debug build, Compose Material 3 with adaptive navigation. Exact library and build SDK versions unverified. APK SHA-256 from `apk.sha256` is `046c701510f9f5de32a33944937725164310f54a40442ed220b115839a7bebc2`. All PodList evidence below is relative to `podlist-grading/android-35-handoff-viewport/evidence`.

**Calibration and independence.** I used UI_Guidelines `05ce726` (CRITIQUE, rubric, core checklist and Android platform fit). Before seeing PodList screens I inspected Things 02, where a quiet selected project and repeated blue headings make a long list easy to re-enter, and BBEdit 30, where the selected settings pane, selected menu and aligned commands preserve context at much higher density. Things is the closer reference. I used both for craft, with Android conventions for behavior. No prior PodList screen, grade, score or issue exposure. I saw filenames in the destination directory and the assigned brief. No matched Google reference capture was available for a visual comparison.

Owner decisions retained throughout are Views, Playlists and Library, the term View, blue emphasis and artwork-led players.

**Overall 8.4/10 · Closing 8.6 · Opening 8.2.** All ten trips retained the task. A small but visible second scroll adjustment on reopening near the list end is the main weakness.

## Reading position

I used the scrollable results bounds in each numbered XML, checked against native PNGs. Values are title top minus viewport top in native pixels. The inner list runs from y=615 to 1898 and the cover from 631 to 1994. The cover gains 80 px. The 2 dp tolerance is about 4.9 native px. Deliberate changes in pane count, system insets or available height are expected reflow. I also checked movement *within* the results pane.

| Run | Landmark | Start → other display → return |
|---|---|---|
| `middle` | What the Voyager records were for | Inner 311 → cover 311 → inner 311 |
| `cover-scroll` | Same Voyager title | Cover 311 → inner 311 → cover 311 |
| `workshop-1` | The workshop as a notebook | Inner 147 → cover 147 → inner 147 |
| `edge` | Repairing a chair, twice / Lighthouses and public goods | Inner 44 / 1166 → cover 98 / 1220 → inner 44 / 1166 |
| `end` | Same two titles | Inner 77 / 1199 → cover 98 / 1220 → inner 77 / 1199 |

**Closing.** Both near-end positions reach the same bottom limit. The extra height reveals a sliver of the preceding row and all the last row's metadata. The 54 and 21 px changes keep the end filled. In `end/1-inner` and `3-inner`, that metadata is again partially visible at y=1872–1898, exactly as left. These are scroll boundaries. Neither the player nor the app bar covers a required action.

**Opening.** Exact endpoints conceal a visible adjustment on both near-end runs. In `edge/raw.mp4`, the gap between the top ink of “15 Episodes” and the green SB tile is 51 video px initially. It is 78 at 22.368 s, still 78 at 23.239 s and back to 51 at 23.616 s. Across the last step the count stays at y≈280, the tile moves 358 → 331 and the mini-player art moves 976 → 967. In `end/raw.mp4` the gap goes 78 → 67 at 19.756–19.817 s. The corresponding display recordings settle at about 24.17 and 20.43 s. The list corrections correspond to about 22 and 9 dp respectively. The control case `workshop-1/raw.mp4` keeps a 102 px gap through the same inset changes.

The difference from the control case matters. The whole frame is still changing size, but the result rows also move independently relative to the header. The code in `frozen/main/kotlin/app/podlist/BrowsingState.kt:25–75` saves the position before clamping and waits for the old width and a height at or below the saved height before requesting it during measure. A slightly taller interim layout can therefore show the cover position. I count this as a visible polish cost during a requested resize. There is no further observed jump after insets settle, no lost line of interest and no need to find the episode again.

## Task continuity and visibility

* **Library.** `runs/library` has Deep Field selected in the inner list, the same five episodes and subscription status on the cover, then the highlight and detail side by side again. “What the Voyager records were for” goes from y=1287 to 1303 and back, matching the 16 px top inset difference. The paused player remains paused. A blue stripe and filled row distinguish selection as well as color.
* **Playback.** `runs/player` shows “Default”, MH artwork and entry 2/4, Pause, speed, Sleep, Episode and Entries throughout the settled layouts. XML identifies Market Hours, “The long life of a shipping container”. Elapsed time advances 14:59 → 15:18 → 15:32 in the trees, 15:00 → 15:19 → 15:33 in the slightly later PNGs. Pause moves below the artwork on the cover, next to it inside. The system lock screen also has media controls. The silent fixture verifies UI progress only. Initials and the date leave the precise episode harder to identify by sight after a switch.
* **Draft.** In `typing`, `keyboard-hidden` and `editor-repeat`, all nine trees and JSONs retain focused “Travel”. Name starts 39 px below the form viewport on either display. Match count, Discard draft and Create View remain visible above the keyboard. With the keyboard shown, the Create View label is at y=1269–1318 inside and 1502–1551 on the cover. With it hidden, the label sits at 1971–2020 and 2262–2311. All nine keyboard states match intent (on/on/on, off/off/off, on/on/on). The setup assertion about prefilled “New View” preceded these trips. `scripts/resume.py` changed that value before recording.
* **Keyboard transition.** The split keyboard takes time to return. In `editor-repeat/display.webm` a focused editor without keys at 24.217 s gains the split keyboard around 27.187 s. In `typing/raw.mp4` the old compact keyboard occupies the left side at 24.251 s, disappears, then the split layout appears at 28.338 s. The footer follows the available height. `system.log` records Gboard configuration resets and eventual `onShown` in both runs. These are stream observations, not measured app response times. The hidden run has no comparable unsolicited keyboard opening.
* **System Back.** Separate inner-display `diagnostics/after` and `again` each hide the keyboard with one KEYCODE_BACK. The IME logs confirm `onHidden`. Travel remains focused, and Create View remains available. In `second`, one Back with keys already hidden leaves the editor for Views and Latest Episodes, via a brief loading state at 2.517–2.884 s. This matches the keyboard-first handler in `AdaptiveFrame.kt:171–178`. Persistence after reopening the editor, gesture prediction and Back on the cover remain untested.

## What the recordings establish

All ten round trips have one transition each way, nine starting inside. I checked the manifest of 317 evidence files, `index.csv`, setup and suite logs, scripts, native PNG/XML/JSON, event and system logs, both video streams and timestamped sheets. PID 5337 and foreground activity window 829ee05 recur across all 30 checkpoints. No app relaunch or intervening app command is evident within a trip. The manifest handles size and layout changes in place. Recorder clocks differ, so the times above refer to the named stream.

* Every close involved Android swipe lock. Five needed the additional wake/dismiss step. In `edge/events.json` the commands are at 2.644 s and 20.133 s, with system dismissal at 6.706 and 9.750 s. The raw stream goes dark, shows the lock, then shows a pale blank surface at 9.578–11.273 s before the results at 11.474 s. The emulator also shows a pale interval at 10.040–11.816 s. A comparable interval occurs in `player/display.webm` at 10.996–12.263 s. These gaps are visible. The recordings do not establish which layer owned the empty surface or that PodList cleared its content.
* `workshop-1` briefly shows the preceding cover's near-end image on unlock, then blends to Workshop (raw 8.594–9.225 s). On opening, the same focused Workshop search with 14:55 / 29:08 appears in the emulator even during unrelated player, Library and draft trips. For example, compare `player/display.webm` 22.306–23.762 s with the direct player return in `player/raw.mp4` at 22.307 s. This is strong evidence for stale display buffers. I found no corroborating route change or new search focus. Raw's cropped left-only pane in `cover-scroll` and the emulator's square distortion do not persist in native captures. I excluded obscured intervals from app-level motion claims.

## Scoped checklist and inventory

Of 21 applicable checks in this supplement, **15 pass, 0 fail and 6 are N/O (71%)**. This denominator covers the live task alone. Checks of relaunch, other layouts or themes and unrelated functions are outside it.

* **Pass** — FLOW-01/02/04/05/06/07, DATA-01, WIN-03, SIDE-04, CTRL-03/07, LIST-06, AX-02, APPEAR-09 and TYPE-05, limited to visible task states. I treat the correction during changing system insets as part of the requested resize. There is no independent late content arrival, sustained scroll displacement or lost focus in the observed app states.
* **N/O** — FLOW-03, APPEAR-11, AX-01, RESP-01/02, FOOT-02. No pending completion was deliberately raced against typing. Layer ownership during blank intervals is uncertain. XML names the key controls, but partial rows at the viewport edges and complete spoken output are unverified. These recordings cannot supply representative device latency percentiles or hitch rates.
* **Inventory** — Search and Library keep results under the field with Add and Play trailing. The player keeps the blue primary control between skips. New View keeps Create View trailing beside Discard draft with the count above, and the conditions hint under the field. No success, error, Undo, question or app blocking notice occurred on switching. No conflicting placement or wording across comparable states.

Android L1 and L4 are native (bar ↔ rail and single ↔ paired panes). L2 and observed L3 are adapted (blue controls, readable rows, system clearances). B1 is native for the tested inner Back path. B7 and B8 are adapted and strong in both directions. No foreign interaction was established. Physical hinge clearance, intermediate poses, external inputs and displays, system preference changes and process death remain N/O. Platform fit uses (Looks + 2 × Behaves) / 3.

## Scores out of 10

| Category | Close | Open | Combined | Basis |
|---|---:|---:|---:|---|
| Typography | 8.6 | 8.6 | 8.6 | Hierarchy through title weight, smaller metadata and clean two-line titles. Voyager leaves one short word alone. |
| Hierarchy | 8.7 | 8.9 | 8.8 | Content leads. The restored selected subscription gives especially good context inside. |
| Spacing & density | 8.4 | 8.6 | 8.5 | Consistent 187 px short rows and 117 px action targets. Some edge fragments, ample room in the inner player. |
| Color & contrast | 8.6 | 8.6 | 8.6 | Restrained blue and distinct focus. Light roles from MainActivity.kt give 6.46∶1 primary and 8.86∶1 secondary ink on surface. Other appearances untested. |
| Iconography | 8.4 | 8.4 | 8.4 | Familiar transport, explicit skip intervals and labeled destinations. Add to a Playlist is less immediate. |
| Consistency & polish | 8.4 | 7.7 | 8.0 | **Stability 8.5 / 7.6 / 8.0**. Strong final positions, visible two-stage return at the end of Search. |
| Clarity | 8.1 | 8.2 | 8.1 | Task labels and selection are specific. The artwork-led player offers limited visible episode identity. |
| Platform fit | 8.9 | 8.7 | 8.8 | Looks 8.7 / 8.9 / 8.8, Behaves 9.0 / 8.6 / 8.8. Window-specific layouts, durable state and appropriate Back. |
| Interaction & feedback | 8.7 | 8.4 | 8.5 | Draft and keyboard intent survive. Split keyboard restoration is visibly staged. Timing and sound remain ungraded. |
| **Overall** | **8.6** | **8.2** | **8.4** | **Strong.** All sampled tasks resume. The main weakness is having to follow the near-end rows twice on reopening. |

**Next target.** Test restoring the saved row and offset on the first feasible inner-width measure, including a slightly taller interim viewport. Keep the natural end clamp on the taller cover and stop restoring after a user scroll. Recheck both near-end positions against the Workshop control, aiming for no more than 2 dp of relative movement after the inner results first appear. This preserves the navigation, draft and player designs.
