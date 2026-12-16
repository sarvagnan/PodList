# Astra · PodList Android Fold · Live display changes

**Strong overall, 8.2/10. Closing scores 8.4 and opening 8.0.** Ten round trips preserve the task at all 30 measured stops, on the same MainActivity window and PID 25958. Both near-end reading positions return exactly. On opening, the rows visibly shift a second time as the saved offset takes effect. The keyboard can also return after the editor is already visible.

## Frame and evidence

The task is to keep reading, listening or editing through a live change of display on a book-style Android Fold. This is a supplement limited to that task. I infer a frequent listener using a foreground browser and editor, with playback continuing in the background. Things is the closer personal-tool exemplar. BBEdit is useful for judging how a detail pane keeps context when there is room.

I calibrated before opening PodList using UI_Guidelines `05ce726` (CRITIQUE, rubric, core checklist and Android platform fit). My visual anchors are below. I saw the guideline repository’s reference grade excerpts while locating the calibration images. I had no prior PodList grade or app evidence in this review.

| Frame | Type | Hierarchy | Spacing | Color | Icons | Polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things 02 | 9.1 | 9.0 | 9.1 | 6.8 | 8.4 | 8.7 | 8.5 |
| BBEdit 30 | 7.6 | 7.5 | 7.4 | 6.7 | 5.9 | 6.8 | 6.8 |

Things’ shared leading edge, emphatic project title, section spacing and steady checklist beat earn exemplary structure. The pale trial text lowers color. BBEdit aligns a dense pair of lists and keeps the parent selection visible. Its faded shortcut hint, truncated categories and disparate sidebar illustrations weaken recognition. I used those relationships as craft references only. Neither still supports a behavior score. A current Google peer capture was unavailable for direct comparison.

Evidence is confined to `podlist-grading/android-35-handoff-position/evidence`. The recorded debug APK SHA-256 is `261d68f5d2ea788321030d31116bc3b37c8f389da252805a2ac877eaccd63017`. The current Compose Material 3 build uses adaptive navigation. Exact library and build SDK versions are unverified. The Pixel 9 Pro Fold emulator on Boat runs Android 16 API 36, SwiftShader, English, light, default font, 390 dpi. Inner is 2076 × 2152 (852 dp wide, expanded), cover 1080 × 2424 (443 dp, compact). I retain the owner’s Views, Playlists and Library, “View” vocabulary, blue emphasis and artwork-led players.

## Reading across displays

I compared title top minus the scrolling viewport’s top in each numbered PNG/XML/JSON set under `runs`. The following values are native pixels, in trip order. Divide by 2.4375 for dp. The tolerance for unexpected movement at a fixed size is 2 dp. The deliberate change of window and its system insets require reflow.

| Trip | First | After first switch | After return |
|---|---:|---:|---:|
| `workshop-1` · The workshop as a notebook | inner 147 | cover 147 | inner 147 |
| `middle` · What the Voyager records were for | inner 311 | cover 311 | inner 311 |
| `cover-scroll` · same Voyager title | cover 311 | inner 311 | cover 311 |
| `edge` · Repairing a chair, twice | inner 44 | cover 98 | inner 44 |
| `end` · same Repairing title | inner 77 | cover 98 | inner 77 |

**Closing.** The results viewport grows from y615–1898 to y631–1994, gaining 80 px. Near the end, the list fills the extra room with earlier content. “Lighthouses and public goods” moves from +1166 or +1199 to +1220, the same displacement as Repairing in each case. Its final metadata ends at +1318 of 1363 on the cover. Both trips expose the same tail without blank space or a jump to the start. The partially visible metadata in `end/1-inner.png` and `3-inner.png` is an existing scroll boundary. The two Voyager runs test opposite orders at one position.

**Opening.** Both distinct near-end offsets come back exactly, but a small second movement is visible. In `edge/raw.mp4` at 20.690 and 21.356 s the green Repairing tile moves from about y358 to y332 with “15 Episodes” stationary at y280. In `end/raw.mp4` at 20.119 and 20.825 s it moves from y358 to y348. Those are about 22 and 8 dp in the native window. The corresponding `display.webm` pairs at 21.068/21.866 and 20.524/21.391 show the same correction. This is distinct from the earlier common system-inset shift. I count the redraw once under APPEAR-11, minor. The field, heading and navigation stay put during this correction.

`frozen/main/kotlin/app/podlist/BrowsingState.kt` lines 22–55 and `PodListScreens.kt` around 586 explain the two stages. A taller list at its limit saves the old index and offset. Once the old viewport has been measured again, the observer issues `scrollToItem`. This permits the list to display the cover position briefly before restoring the inner one.

## What the recordings establish

All 315 entries in `SHA256SUMS` verified. I compared `index.csv`, `suite.log` and `verification.log` with the independent XML measurements and read the supplied `scripts/verify.py`, `tasks.py`, `handoff.py` and relevant `rotate.py` paths. I decoded both trip streams, inspected changed frames and checked transition samples against the timestamped `sheets`, per-trip `events.json`, recorder and system logs, and native endpoints. Times below are seconds on the named source’s own clock. The initial snapshot precedes recording. The Android timer starts separately. The scripts send no app input or relaunch during a trip. None of these intervals is a latency benchmark.

- On closing, Android takes focus for the swipe lock. For example, `player/events.json` records close at 2.636, NotificationShade and dismiss at 6.206, wake and retry at 8.864, PodList focus at 12.092. The light, content-free surface is real in the recordings. See `player/display.webm` 10.389–11.457 between faint and legible content, `player/raw.mp4` 9.841, `library/raw.mp4` 11.141 and `end/display.webm` 10.577–10.720. These coincide with the lock/window transition. The evidence cannot tell which layer supplied the blank, or show PodList underneath. App rendering in those intervals is N/O.
- On opening, `cover-scroll/raw.mp4` shows just the left part of the expanded window at 3.697–4.592. The companion stream shows both panes at 5.039 and the native middle image contains the whole screen. The Android recorder switches between 481 and 1041 px content widths on a 1080 square. Its crops are unsuitable for judging missing controls.
- The square emulator buffer repeats an old 11:26 search screen with a taskbar, including during `cover-scroll` at 3.086, `player` at 24.120 and `typing` at 22.784. The same stale clock and rows across unrelated tasks, absent as a route change from the companion Android stream, distinguish this from actual focus acquisition or navigation. How much of it reached a person’s display is unknown.

## Task and action inventory

| Task | Cover | Inner | State after return |
|---|---|---|---|
| Search the Library | Single results pane, search above the count | Same controls alongside Views | Same 15 Episodes and reading anchor. No IME summons at endpoints. |
| Library | Deep Field detail with Back and all five episodes | Deep Field checked in the master list, blue bar and tinted selection beside detail | Same podcast, search and five titles. Mini-player remains paused. |
| Now Playing | Artwork above timeline, Pause centered between skips | Artwork beside the same controls | Same expanded player, Default, entry 2 of 4, 1.0× and two next. |
| New View | Name above conditions, Discard draft and Create View above the keyboard when shown | Same order and trailing action beside Views | Same focused draft and 15 matches. |

There are no competing success, error, blocking, question, empty or undo notices in these trips. No same-width action or copy mismatch surfaced. The artwork and badge dominate the player. The “MH” fallback and 2/4 are less specific at a glance than the accessible episode identity.

In `player/{1-inner,2-cover,3-inner}.xml` the entry is Market Hours, “The long life of a shipping container.” Times advance 14:15 → 14:33 → 14:51, with Pause offered throughout. PNGs read 14:16 → 14:34 → 14:52. XML is captured first. The system media card also appears during lock. This shows advancing playback state on a silent fixture. Sound and continuity across every hidden instant are unverified.

## Editing and Back

Across all nine draft snapshots in `typing`, `keyboard-hidden` and `editor-repeat`, Name is focused and reads “Travel.” The field bounds are [1093,331]–[2037,490] on the inner screen and [39,347]–[1041,506] on the cover. With the IME up, both action targets end at y1352 inner and y1585 cover, clear of the keyboard in the native PNGs. Scrollable condition rows may cut off at the footer. The count, Name and Create View do not. The cover uses a single keyboard, the inner a split keyboard. Endpoint IME flags are true → true → true on both visible trips and false → false → false on the dismissed trip. The hidden run’s log has no new IME show event.

Opening with the IME up can show the focused editor with its footer low before the split keyboard returns. See `typing/display.webm` 24.921–27.889, then 27.984, and `editor-repeat/raw.mp4` 21.727 versus 22.203. The last encoded frame of `typing/raw.mp4` occurs at 26.459 before that return. In `typing/system.log`, switch-2 at 2769.047 is followed by Gboard’s RESET_NEW_CONFIGURATION at 2770.839 and onShown at 2774.354. This is a noticeable interval on the emulator. The footer tracks the usable area, the draft stays focused and the person need not tap to resume. I cannot infer uninterrupted input during the lock, selection ranges or composition survival.

The three inner-screen diagnostics each use one KEYCODE_BACK outside the trips (`tasks.py` and `cap.py` line 250). In `diagnostics/after` and `again`, the keyboard retracts by 3.050 and 3.156 s in the respective sheets. Both logs report onHidden. The focused Travel field stays at the same bounds and the footer drops with the keyboard. With the keyboard already hidden, `second` leaves the editor, shows loading at 2.444 and the Views overview with Latest Episodes at 2.775. No second press was needed to hide the keyboard. Reopening the exited draft, a cover Back press and predictive gestures were untested. `AdaptiveFrame.kt` scopes an IME hide handler to the active navigator.

## Scoped checklist and scores

**Combined coverage is 70% of 20 applicable checks** (13 pass, one minor fail, six N/O). Opening has the same tally. Closing has 65% coverage (13 pass, seven N/O). This denominator covers this display-change task only.

- **Pass** FLOW-01, 02, 04, 05, 06, 07 for the sampled app states. The field and action follow the system keyboard inset. The two panes share their toolbar baseline, and the count, draft controls and playback actions remain available in the settled windows. I count expected viewport changes, including the IME resizing the window, as reflow. The separate list correction is scored once below.
- **Pass** DATA-01 for the live draft, WIN-03 for both windows, SIDE-04 for Deep Field, CTRL-03 for Name, CTRL-07 for Library versus podcast scope, AX-02 for the check, selection marker and Pause glyph, COPY-01 for Create View and Discard draft.
- **Minor fail on opening** APPEAR-11 for the visible near-end correction. On closing this item is N/O because of obscured frames. No blocker or major cap applies.
- **N/O** FLOW-03 (no late edit race), KEY-04 (complete keyboard traversal), AX-01 (partial names, states and roles in XML, no complete accessibility verification), RESP-01, RESP-02 and FOOT-02 (no representative hardware passes or hitch traces). Process death, relaunch, medium windows, other themes, scaling, assistive input, hinge geometry, half-folds and physical performance are outside the sample. Mac and web clauses are N/A.

For Android, L1 and L4 are Native for the three destinations moving between rail and bottom bar and for list-detail, with contextual editor chrome. L2 is Adapted for the blue action hierarchy, initials and player. L3 is Native where sampled, including 117 px toolbar buttons and protected lower insets. L5 is N/O. B1 is Native for the tested system Back path. B2 and B3 are partial for XML labels, system keyboard and media integration. B4–B6 are N/O. B7 is Adapted in both directions, with a visible restoration step when opening near the end. B8 is Native in both directions. No imported-platform idiom stood out. Platform fit weights behavior twice.

| Category | Close | Open | Both | Basis and principle |
|---|---:|---:|---:|---|
| Typography | 8.2 | 8.2 | 8.2 | Episode names wrap cleanly over quieter dates. Small times and metadata are less prominent. Hierarchy. |
| Hierarchy | 8.4 | 8.6 | 8.5 | One blue Create or Pause leads. The inner selection adds useful context. Fallback artwork draws more attention than identity. Content first. |
| Spacing and density | 8.3 | 8.6 | 8.4 | Steady 187 px pitch for one-line results, roomy dual-pane master, partial next row at a scroll edge. Craft. |
| Color and contrast | 8.4 | 8.4 | 8.4 | Sampled #2B50C8 on #F4F3FC gives 6.18∶1 and #46464F on #FAF8FF gives 8.86∶1. Restrained interactive blue, light only. Accessibility. |
| Iconography | 8.3 | 8.3 | 8.3 | Readable numbered skips and labeled destinations. Queue and add-to-playlist still need closer inspection. Conventions. |
| Consistency and polish | 8.2 | 7.6 | 7.8 | **Stability 8.4 / 7.5 / 7.8**. Matching endpoints and action regions. The second list movement and two-stage keyboard return keep opening lower. Craft and stability. |
| Clarity | 8.1 | 8.3 | 8.2 | Name, count, selection and actions carry meaning across widths. The full episode identity is clearer in XML than on the player. Plain language. |
| Platform fit | 8.6 | 8.3 | 8.4 | Looks 8.4 / 8.6 / 8.5 and behaves 8.7 / 8.1 / 8.4. The compact detail and expanded selection belong on Android. Adaptability. |
| Interaction and feedback | 8.4 | 8.0 | 8.2 | Draft, keyboard choice, Back, reading and media survive. A focused editor can be visible before its keyboard returns. User control. |
| **Overall** | **8.4** | **8.0** | **8.2** | Strong for continuation. The visible correction is the main limit on opening. All three judgments are within two points of the lowest category. |

**Next test.** Keep the saved anchor and apply it in the first measurement of the restored viewport, before drawing the old cover offset. Preserve cancellation for a user scroll or changed results. Replay both near-end starts. Require the first fully sized frame and the final frame to agree within 2 dp relative to the count, with the existing exact endpoint offsets and no blank spacer. This targets polish without changing PodList’s character.
