# Astra · Android New View · draft keyboard interaction

**Scope.** Independent focused grade of the captured edit loop. Back hides the keyboard twice on each display. The editor stays where the user scrolls, and one tap brings the keyboard back for a mid-word correction. On both Fold displays, batched movement keys leave the caret at a different index than requested. Q follows the visible caret. Separate key commands reach the expected position consistently in the control runs.

## Frame and calibration

- **Task** · With a name in progress, dismiss the keyboard, inspect conditions, return to Name, resume editing, insert and remove Q, dismiss again. Rotation and posture changes are diagnostics.
- **Target** · Native Android phone, tablet, book-style Fold inner and cover. The combined Fold judgment also uses the cross-display run.
- **Era** · Current development build, Android API 36 Boat emulators, SwiftShader, English, light, default size. Compose Material 3 evident in the frozen Kotlin. SDK used to build and resolved Material library version unverified. No alternate appearance, enlarged text or assistive setting run.
- **Posture** · Transient form within a listening app.
- **Audience** · Inferred returning listener setting up a repeatable filter.
- **Reference** · Things for calm personal editing. BBEdit for keeping related options readable while context stays in place.
- **Character** · Fixed Views, Playlists and Library destinations, View vocabulary, blue accent and artwork-led players. Players outside this task. The count, Discard draft and Create View form a consistent action group.

I read UI_Guidelines `05ce726` (CRITIQUE, rubric, core checklist, Android platform fit) and inspected both calibration originals before the app. Visual anchors below are in rubric order from type through clarity. Neither still establishes any behavior.

| Calibration | Type | Hierarchy | Spacing | Color | Icons | Polish | Clarity | Reason |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Things 02, project headings | 9.1 | 9.0 | 9.0 | 6.9 | 8.3 | 8.5 | 8.5 | The left edge of the project circle, note, section and checkbox carries the whole structure. Quiet rows repeat every 56 image pixels. The pale trial copy limits contrast. |
| BBEdit 30, Menus & Shortcuts | 7.8 | 7.7 | 7.4 | 6.6 | 5.8 | 7.2 | 6.8 | Aligned command columns and visible shortcuts support dense comparison. Truncated category names, a faint “click to set” hint and uneven icon detail make scanning harder. |

**Exposure.** Only the supplied assignment, capture clarifications and `podlist-grading/android-35-polish/evidence/` informed the app grade. No prior PodList grade contents, issue history or comparison build. Existing report filenames were visible in a directory listing. The evidence identifies the APK as `e42c03a79fb8f906f058000b767b808eed9f9af41ed12d8ab8ddfafa3eca9df6` in `apk.sha256`. The APK itself was outside the evidence set. No independent installation or hash of that binary.

## Main flow measurements

Paths below are relative to evidence. I inspected all eight PTS sheets, checked the raw recordings and their frame counts, decoded the edit sequences and action motion, and measured the original PNGs and Android XML. `scripts/edited-view.py` drives two swipes in each direction, taps Name, sends End and three Lefts in one command, types Q, deletes once and sends Back. `scripts/rotate.py` supplies the preceding rotation. Each display has its own `keyboard/` and `custom-view/` with raw video, events, JSON, PNG and XML. I use XML for exact settled boxes. A 1080-square video is letterboxed and sampled irregularly. PTS is in seconds from that clip, distinct from command dispatch or system log time.

| Display, AVD, density | Portrait → rotated width in dp | Keyboard / rotation frames | Name bounds at top, device px | Published top at 1 → 2 → 3, px | Create View target x, y with IME → y without, px |
|---|---:|---:|---|---|---|
| Phone · api36 · 420 | 411 → 914 | 227 / 111 | (42,346)–(1038,517) | 778 → 442 → 778 | 719, 1370 → 2190 |
| Tablet · tab36 · 320 | 800 → 1280 | 180 / 111 | (320,208)–(1440,338) | 537 → 537 → 537 | 1194, 1712 → 2384 |
| Inner · fold36 · 390 | 852 → 883 | 186 / 96 | (1093,331)–(2037,490) | 733 → 328 → 733 | 1738, 1235 → 1937 |
| Cover · fold36 · 390 | 443 → 994 | 214 / 99 | (39,347)–(1041,506) | 749 → 619 → 749 | 742, 1468 → 2228 |

Compare `custom-view/3-portrait` with `keyboard/1-dismiss`, `2-bottom`, `3-top`, `4-retap`, `4b-typed`, `5-dismiss`. Name at the top, the New View heading and Back target each return to their original x and y with **0 dp settled drift** against 2 dp tolerance. Comparing 1 and 5 directly, every pixel below y=170 outside the caret area matches for each device. Create View tracks the keyboard vertically, then keeps its x and y through scrolling and typing at fixed insets. That is deliberate usable-window resizing. During re-entry the keyboard can appear appreciably after the handle. The movement accompanies the keyboard itself, with no separate late adjustment from a result or notice. The scripts start the clock before the recorder and log before dispatch, so subtracting their timestamps from video PTS cannot establish an exact 500 ms input boundary.

| Keyboard clip | First lowering of action to rest | Action rises with IME | Q visible → deleted | Second lowering to rest |
|---|---|---|---|---|
| Phone | 2.040–2.261 | 21.260–21.524 | 26.519 `TraQvel` → 31.245 | 31.721–31.893 |
| Tablet | 2.073–2.254 | 21.862–22.078 | 27.630 `TraQvel` → 32.685 | 33.229–33.385 |
| Inner | 2.075–2.205 | 24.770–25.251 | 30.856 `TravQel` → 36.171 | 36.719–36.909 |
| Cover | 1.979–2.113 | 22.490–22.802 | 28.123 `TraveQl` → 33.356 | 33.868–34.042 |

These are sampled visual landmarks. The field stays focused immediately after either Back. In the six checkpoint JSONs the IME sequence is off, off, off, on, on, off. The three IME logs confirm a user hide, hidden, a tap marker followed by a client show request and shown, then another user hide and hidden. Marker to first request was 51, 66, 100 and 105 ms respectively in table order. Marker to shown was 882, 900, 1263 and 887 ms. This single emulator sequence cannot establish app speed. In particular, the longer wait on the inner screen does not by itself establish an app stall.

- **Phone.** The user moves the list 128 dp. Name leaves view and the top edge cuts through “Show Episodes where” at the lower limit. All conditions through Show are available. Returning shows the inactive outline without the keyboard. One tap restores focus and the handle. The edit leaves the heading, first condition and count in place.
- **Tablet.** The whole form through “All that match” fits at once after Back. Steps 1–3 have no scrollable list in XML and keep the caret. The scripted swipes exercise an already fitting layout. There is no evidence of offscreen field recovery on this display. Retapping a still focused field works.
- **Inner.** Published moves 166.2 dp in the right pane, clearing Name completely. Views stays alongside it. The list returns to the original top without refocusing, and the next tap opens the split keyboard. No left-pane movement from the edit.
- **Cover.** Only 53.3 dp of travel. At the lower limit the field is clipped to y=308–376, leaving part of the word under the header. Crucially, the outline is inactive. The list does not snap back to center a hidden caret. The neutral full field returns at step 3 and takes one tap to edit.

Focus clearing after deliberately scrolling a dismissed editor out of view is appropriate here. No other control takes the user's keystrokes. Frozen `ViewEditor.kt:227–255` separates a departed row from a partially clipped field after drag with the IME down. `EditorComponents.kt:246–290` gates initial focus and touch reactivation. `FormDraftState.kt:119–142` stores text selection separately. These explain the observed states without establishing behavior for all input devices.

## Rotation and fold diagnostics

Each `custom-view/{1-portrait,2-landscape,3-portrait}` triplet keeps focused `Travel`, the same PID within that run and IME reported shown. The recordings show Android rotating and compositing layers. The tablet briefly shows the resized editor without the keys around 4.07–4.17 and 11.30–11.37, with keys visible again at 4.20 and 11.45. No evidence of a user dismissal in those intervals. Phone and cover settle into a short horizontal layout by about 3.41 and 3.44 and return around 10.31 and 11.05. Name shares one row with the count and actions, leaving no obvious cue for the hidden conditions. The compact layout trades visible context for keeping the edit and both actions above the keyboard. Inner remains split at about 5.62 and 14.30. The brief angled or faded frames during rotation do not establish a blank app screen.

`scripts/posture-verify.py`, `pose.log` and all 14 `cross/` pairs cover a separate continuous task in PID 8839. Typing without selecting the prefilled “New View” appends “Travel”, yielding **New ViewTravel**. This is a useful first-entry friction point and is exactly the value retained thereafter. Flat → book shifts the field right by 43 px for the pane split. Tabletop puts the editor below the horizontal boundary. With the keyboard active the field moves from (491,1233) to (234,1088) and actions move alongside it. Back restores the original box. Closed cover supports typing through both orientations. Returning flat restores the editor at (1093,331).

Focus was true when dismissed flat and in book, false on arrival at tabletop and on arrival at cover, true after each explicit tap and still true on return flat. Those two inactive arrivals follow posture changes with typing already dismissed. No unsolicited IME at any closed-keyboard checkpoint. `cover-typing` → `cover-side` → `cover-upright` preserves active editing. The 14 captures show settled states only. They cannot establish continuity through every intermediate frame, folding with a live composing span, a mid-list anchor across a fold, or physical hinge clearance.

## Insertion check

The intended split is `Tra|vel`. Phone and tablet reach it in the main clips. Each original Fold clip shows Q at the caret, with one Delete restoring exactly Travel. The **index reached by the movement keys** is less predictable. Compare `caret.py` and `inner-caret.py`, their logs and the three matching PNG/XML pairs per display. Each control revisits the field after one swipe each way, keeps it focused and deletes the inserted Q between trials.

| Fold display | Main clip, batched | Separate calls, 250 ms gaps | Batched again | Separate again |
|---|---|---|---|---|
| Cover | TraveQl | TraQvel | TravQel | TraQvel |
| Inner | TravQel | TraQvel | QTravel | TraQvel |

Four paced trials reached the intended index. Four batched trials missed it, including one at the very start. These trials vary both command grouping and timing. They do not isolate injection, device load, input method, toolkit or app. The caret positions warrant a targeted input check. There is no basis here for a specific attribution or a claim about ordinary touch typing. The four `*-tests.log` files each report six passing tests. They provide no per-key input trace. All 313 entries in the supplied SHA256SUMS verified.

## Inventory and checks

Across the editor variants the result count is the quiet leading status, Discard draft is text and Create View is the sole filled trailing action. The group sits at the bottom of the usable pane. It moves beside Name only in short windows. The count remains in view during a correction. No question, error, success, waiting state, undo, transient banner or blocking overlay appeared. No second editor was supplied for sibling comparison. Other destinations, condition pickers, submission and player behavior are outside this supplement.

Evidence keys are S for stills, C for frozen source and R for recorded emulator runs including XML, input scripts and logs. All passes below are confined to the named flow, sizes and appearance.

| Core checks | Verdict and evidence |
|---|---|
| FLOW-01, FLOW-02 | Pass R. The Name and action measurements above separate scroll, insets and posture changes from background movement. No dismissal reverses itself. The only focus losses follow a scroll or posture change with the IME closed. |
| FLOW-03 | N/O. No pressured late completion while a different edit was underway. |
| FLOW-04 | N/A. No follow-up requiring a response. |
| FLOW-05 | Pass S/R in paired layouts. Views and New View start at y=84 in tablet landscape and y=179 on the inner portrait display. N/A in single-pane windows. |
| FLOW-06, FLOW-07, WIN-03 | Pass S/R within this editor. Scroll edges crop moving content predictably. No empty section appears, actions stay grouped, and the compact row keeps the field and controls clear of the keys. |
| APPEAR-04 | Pass S at default light settings. Measured foreground to background ratios on the editor surface are 16.27 for primary text, 8.86 for secondary and 6.46 for focus blue. Neutral outline is at least 4.19. Discard draft on its footer is 5.71 and white on Create View blue is 6.81. |
| APPEAR-09, APPEAR-10, APPEAR-11 | Pass S/R. Familiar Up arrow, visible field boundary and action separation. The sampled transitions keep a coherent editor, subject to the recording limits above. |
| TYPE-02, TYPE-03, COPY-01, CTRL-03, AX-02 | Pass S/C for the presented state. Restrained regular and medium weights, readable secondary values, explicit verbs and consistent View terminology. The one text field keeps its Name label. A thicker stroke and caret reinforce focus. |
| AX-01 | N/O. Check the clipped Played row with TalkBack. Phone `4-retap.xml` and `4b-typed.xml` expose a focusable, clickable 11 dp strip at y=1256–1285 with no text subtree. At `1-dismiss.xml` the full row has Played and Any descendants. `EditorComponents.kt:47–59` supplies both. The clipped hierarchy cannot establish what TalkBack announces when this row enters focus. |
| KEY-01, KEY-04, KEY-07 | N/O for keyboard-only completion, traversal and page scrolling. Editing keys exercise part of that surface. |
| APPEAR-03, APPEAR-05, RESP-01, RESP-02, FOOT-02, DATA-01 | N/O for untested appearance or accessibility variants, performance budgets and durable restoration. No visible data loss during these runs. |
| CTRL-04, AX-04, EDIT-02 | N/O for invalid input, alternate assistive input and complete selection or clipboard semantics. |

**Focused coverage** · 14 pass / 0 fail / 14 N/O on phone and cover, 14 of 28 applicable checks (50%). Tablet, inner and combined Fold add FLOW-05 for 15 of 29 (52%). FLOW-04 excluded everywhere. All remaining core checks are outside the selected task. Mac and web checks are N/A by target. These fractions describe the stated subset only.

## Android fit

| Signal | Verdict for this flow |
|---|---|
| L1 | Native S. Up and New View identify a subordinate task. The rail separates destinations from form actions. Root on compact screens N/O. |
| L2 | Native S/C. Material outlined Name, integrated label, familiar icons and a single emphasized action. |
| L3 | Native S/R/C at the tested scale. The primary actions and Up use 48 dp targets, Name has a 16 dp pane inset on compact displays, and actions clear the keyboard and bars. Cropped list edges are documented above. 200% size N/O. |
| B1 | Native R for system Back closing the IME in place on both attempts. Predictive gesture preview and leaving the draft N/O. |
| B2, B3 | N/O. No preference matrix, TalkBack run, system sharing or process recreation. |
| L4 | Adapted S/R. Tablet caps Name at 560 dp in portrait and adds the list in landscape. The inner display gives the editor its own pane. The closed cover uses the available compact window. |
| B4 | Native R for the tablet's observed keyboard selection, edit and visible focus. Fold has visible focus and successful paced edits, but parity under rapid movement is unresolved, so N/O for full parity. Pointer, stylus and attachment N/O. |
| B5, B6 | Adapted R for rotation in B5. The task resizes on the same screen. Desktop windows, free resizing, transfer and B6 connected displays N/O. |
| L5 | Adapted S/R. Book shifts the pane boundary and tabletop keeps the editor in the lower half. Physical hinge N/O. |
| B7, B8 | Adapted R. The continuous fold36 run preserves the exact task and name, with a full compact editor outside and pane layout inside. Scroll continuity away from the top N/O. |

L4 and B4–B6 apply to tablet and the book-style Fold. L5 and B7–B8 apply to the Fold. No demonstrated Foreign signal. A current same-kind Google comparison capture was unavailable within the evidence boundary. Platform judgments are partial for that comparison and the unobserved behaviors. Fit = (Looks + 2 × Behaves) / 3 rounded to one decimal.

## Scores

Each step uses the Interaction anchors. A clean, predictable handoff with no recovery cost earns Exemplary (9.0–10). Successful work with a visible compromise earns Strong (7.0–8.9). The step scores describe the experience in the recordings. Timing budgets remain N/O.

| Display | First dismiss | Inspect and return | Resume and correct | Final dismiss | Basis |
|---|---:|---:|---:|---:|---|
| Phone | 9.3 | 9.0 | 8.9 | 9.3 | Stable endpoints, deliberate deactivation, correct index and deletion. |
| Tablet | 9.3 | 9.2 | 8.9 | 9.3 | All conditions visible without scrolling, focused retap and accurate edit. |
| Inner | 9.2 | 9.1 | 7.8 | 9.2 | Stable neighboring pane, one tap, widest spread in batched caret placement. |
| Cover | 9.2 | 8.6 | 8.0 | 9.2 | The partial word makes the lower edge of the scroll less tidy. Both paced trials work. |
| Fold combined | 9.2 | 8.8 | 7.9 | 9.2 | Both displays retain the draft. Rapid key placement remains uncertain across both. |

All scores below are specific to this light appearance and task. Fold is a joint judgment including the posture run. Each Strong or Exemplary anchor has the evidence and principle in the last column.

| Category | Phone | Tablet | Inner | Cover | Fold | Basis |
|---|---:|---:|---:|---:|---:|---|
| Typography | 8.8 | 8.8 | 8.8 | 8.8 | 8.8 | Strong craft. Name, body and secondary values read cleanly. Repeated Any lines make successive labels less distinctive. |
| Hierarchy | 9.0 | 8.9 | 8.9 | 9.0 | 8.9 | The compact field and single primary action give exemplary priority to creation. The rail and nearby Views list draw some attention on wider screens. |
| Spacing & density | 8.8 | 8.6 | 8.9 | 8.5 | 8.7 | Strong alignment. Regular row insets, some spare tablet depth and a clipped field at the cover limit. |
| Color & contrast | 9.1 | 9.1 | 9.1 | 9.1 | 9.1 | Exemplary restraint in this appearance. Blue differentiates focus and action, while the secondary text keeps ample contrast. |
| Iconography | 8.6 | 8.8 | 8.8 | 8.6 | 8.7 | Strong conventions. Clear Up and coherent rail symbols where present. Limited compact sample. |
| Consistency & polish (stability) | 8.9 (9.3) | 8.9 (9.2) | 8.8 (9.2) | 8.6 (9.0) | 8.7 (9.0) | Exemplary settled stability in 1/5 and 3/4b comparisons. Overall craft is Strong given short-window context loss and exposed scroll edges. |
| Clarity | 8.6 | 8.7 | 8.6 | 8.5 | 8.5 | Strong plain language in Discard draft and Create View. Condition rows look somewhat static. Appending to a generated name costs a correction in the cross run. |
| Platform fit (Looks / Behaves) | 8.9 (9.0 / 8.9) | 9.0 (9.2 / 8.9) | 8.7 (9.2 / 8.4) | 8.6 (9.0 / 8.4) | 8.7 (9.2 / 8.5) | Strong Android conventions and exemplary tablet adaptation. Fold continuity earns credit alongside the open input question. |
| Interaction & feedback | 8.9 | 8.9 | 8.3 | 8.4 | 8.4 | Strong user control and reversible inline correction. The batched input results constrain confidence in keyboard efficiency. |
| **Overall** | **8.9** | **8.9** | **8.7** | **8.6** | **8.7** | Strong. The person can inspect and resume without reorienting or reconstructing the draft. |

No verified major (6.9) or blocker (4.9) cap. Stability permits the Exemplary band on each display. All overall judgments stay within two points of the lowest scored category.

**Priority.** Recheck rapid End and Left on a physical Fold with one selection reading per delivered key and a stock field alongside. Reproduce the post-scroll tap and keep the paced control. This would separate lost movement from incorrect insertion. For the independent first-entry issue, select the generated default once on a fresh draft and preserve explicit placement on subsequent taps or posture changes. Keep the action group and existing scroll behavior.
