# Astra · Android New View keyboard review

**All four displays returned to an editable draft in one tap.** Back hid the keyboard both times. No recording shows it opening by itself during a swipe, while reading conditions, or on the way back to Name. The recordings stop short of entering a new character after the tap. These grades cover **readiness to resume** in this interaction only.

**Supplementary cover check.** In a separate same-build run, `tests/resume-type.py` and `tests/resume-type.log` show “Travel” with the keyboard up, “Travel” after Back with it down, then “Travelogue” with it up after retapping, moving to the end and injecting “ogue”. The final Back assertion passes. This confirms resumed text input on the cover without the intervening scroll. The script explicitly positions the caret, so natural insertion position after retapping remains unverified.

| Phone | Tablet | Fold inner | Fold cover | Fold combined |
|---:|---:|---:|---:|---:|
| **8.3** | **8.4** | **8.4** | **8.0** | **8.2** |

## Frame and calibration

- **Task and posture.** A listener familiar with Views briefly edits a draft, dismisses the software keyboard, reads the conditions, returns to Name, taps it and dismisses the keyboard again. I treated this as a transient task for a returning listener.
- **Target and era.** Android API 36 Boat emulators, SwiftShader, English, light appearance at default size. Current build, Compose Material 3 in source. Library version and build SDK are unverified. APK SHA-256 from the supplied file is `b90ca7dce25394b9d0dcebc6958743264cecbcdfc9975acc284e1b316d0f3efc`.
- **Character.** Owner-fixed Views, Playlists and Library, View terminology, blue emphasis and artwork-led players. Players are outside this task. The blue Name outline and one filled Create View action make the editor identifiable.
- **Exposure.** I read UI_Guidelines `05ce726` critique, rubric, core checklist and platform rules and inspected the two reference images before looking at PodList. I knew the task, constraints, capture setup and sequence. I saw no previous PodList grades, fixes, issues or comparison builds. I used the supplied frozen source after inspecting captures. The evidence path itself names rotation.

My visual calibration, in rubric order through Clarity, was **8.9 / 9.0 / 9.0 / 7.3 / 8.1 / 8.4 / 8.6** for Things 02 and **6.8 / 7.1 / 7.0 / 6.5 / 5.9 / 6.6 / 6.9** for BBEdit 30. Things is closest. The title, blue headings and checkbox column share a clear reading edge, though secondary glyphs recede far. BBEdit's aligned commands make density useful, but large pane art competes with the table and menu names truncate beside spare width. I used those relationships to judge the draft. Neither still establishes behavior. A current matched Google editor capture was unavailable, so the Android side-by-side comparison is N/O.

## What moved and what stayed put

All paths below start at `podlist-grading/android-rotation-fix/keyboard/checked-input/evidence/`. I reviewed the six `sheets/*.jpg` strips with presentation timestamps, checked frames in the corresponding 1080-square recordings and inspected the 40 PNG/XML pairs, events and state logs. Frame counts were 179, 131, 172 and 208 for the four keyboard flows below, plus 97 each for the two rotation clips. That is 884 encoded frames, with uneven sampling. The first frame of each flow is the baseline.

For each `<display>/keyboard/`, the numbered checkpoints are **1-dismiss → 2-bottom → 3-top → 4-retap → 5-dismiss**. In all four sets the IME state was **off → off → off → on → off**. The table gives original XML pixels. Name has the same rectangle at 1, 3, 4 and 5. The Create View text top is constant at 1–3 and 5, rising only at 4. The heading and Back bounds do not change. The movement tolerance is 2 dp, or 5.25, 4 and 4.875 physical pixels respectively for phone, tablet and Fold.

| Window and evidence | Name rectangle at top | Published top, 1 → 2 → 3 | Create View top, off → on | Input focus, 1–5 |
|---|---|---|---|---|
| `phone` · 420 dpi · 411 × 914 dp | (42,346)–(1038,517) | 778 → 442 → 778 | 2227 → 1407 | Yes, offscreen, no, yes, yes |
| `tablet` · 320 dpi · 800 × 1280 dp | (320,208)–(1440,338) | 537 → 537 → 537 | 2412 → 1740 | Yes throughout |
| `fold` · 390 dpi · 852 × 883 dp | (1093,331)–(2037,490) | 733 → 328 → 733 | 1971 → 1269 | Yes, offscreen, no, yes, yes |
| `cover` · 390 dpi · 443 × 994 dp | (39,347)–(1041,506) | 749 → 619 → 749 | 2262 → 1502 | Yes throughout |

**Phone.** In `phone/keyboard/raw.mp4` the keyboard retreats at 2.012–2.199 s. Name scrolls out at 7.770–8.012 and returns with a neutral outline at 14.752. “Travel” survives. The handle appears at 21.905, the footer rises from 22.598 and comes down again at 27.530–27.675. At the bottom the app bar cuts through “Show Episodes where” but the rows and their values are readable.

**Tablet.** At 2.338 s the keyboard is away. The last option, “All that match”, already fits. Both down and up attempts leave the form stationary, as the three XML trees confirm. This run cannot establish an offscreen return. A handle is visible at 21.617, the footer rises at 22.377, and the second dismissal finishes by 27.616. The field stays focused on “Travel” even with the keyboard away.

**Inner.** At 2.312 s the split keyboard has withdrawn. The right pane alone scrolls at 7.571–7.948. Name returns neutral at 14.369, with “New ViewTravel” intact. The handle appears at 20.882, the footer lifts at 21.482 and is back down by 26.321. The Views list remains in place.

**Cover.** The keyboard is down by 2.113 s. At 7.448–13.558 and in `2-bottom.png/.xml`, only 68 of 159 px of Name remain visible, from y=308 to 376. The app bar cuts through the letters but the blue insertion handle hangs below them. This is the least polished resting state. The swipe caused the crop. The editor does not pull the list back to reveal the caret. The full name returns by 13.770, the keyboard rises at 20.432–20.694 and drops at 25.371–25.569.

**Interpretation.** Back dismisses the keyboard while retaining focus. Scrolling a dismissed field completely away ends focus on phone and inner. Neither gives it to another control or takes it back on return. This matches `frozen/main/kotlin/app/podlist/ViewEditor.kt` lines 222–235, which clear focus after scrolling settles past item zero, and `EditorComponents.kt` lines 246–281, which guard focus on remount. A partially visible field stays focused on the cover. There was no active typing during these swipes.

The 500 ms rule deserves explicit treatment. The handle precedes the first visible lift by about 693 ms on phone, 760 ms on tablet and 600 ms on inner. Those gaps exceed 500 ms even within each video. I classified the lift as the deliberately requested keyboard resize under FLOW-01. The footer follows the keyboard edge via `imePadding()` and makes no independent second move. I found no later message, result or unsolicited shift. The host timeline in `events.json` and video PTS have different origins, so subtracting them would give misleading input latency. These are single emulator passes, with no physical timing claim.

## Rotation and posture diagnostics

- **Phone** · `phone/custom-view/raw.mp4` at 3.697 → 3.757 → 4.264 s shows a brief navigation rail, a partially cut Name label and match count, then the settled inline layout without the rail. The left field edge moves from about x=283 to 175 to 80 in encoded pixels. At 11.065 the portrait form is back. This is a visible intermediate layout during requested rotation. The three XML/JSON checkpoints all retain “Travel”, focus and IME. The compact editor hides the title bar and puts the actions next to Name. See `AdaptiveFrame.kt` lines 62–95 and `PodListScreens.kt` lines 311–315 for the separate rail and editor visibility decisions.
- **Tablet** · `tablet/custom-view/raw.mp4` at 3.801–4.261 and 11.665–12.041 shows a brief full-height form as the keyboard surface disappears and returns. The 1280 dp landscape window adds Views beside the editor. Name remains 560 dp wide, moving from x=320 to 1124 and back in XML pixels. All three settled samples retain focus, “Travel” and the IME. Neither rotation clip proves uninterrupted input connection through every frame.
- **Fold** · `posture-verify.py`, `verify-pose.log` and all 14 `cross/` pairs show one process, PID 23878. The initial caret follows the default “New View”. Typing “Travel” appends it, producing “New ViewTravel” at all 13 later checkpoints. After dismissal, flat → book → tabletop keeps the keyboard closed. Name loses focus on tabletop, regains it on tap and moves beside the actions below the divider. Dismissal restores the stacked layout. The closed cover arrives unfocused with IME down. A tap opens it, and `cover-typing → cover-side → cover-upright` retains focus and keyboard. Back keeps it down on return to flat. The final tap and Back work again. These sampled endpoints cannot rule out intervening flashes, prove a live fold while typing, or establish physical hinge clearance.

## Inventory, checklist and limits

Across all four layouts the neutral match count sits in the action area, with text-only **Discard draft** and a single blue **Create View** trailing. The draft explanation sits below “Show Episodes where”. Compact landscape and tabletop move the same actions beside Name with the keyboard up. No conflicting wording, status color or same-size action placement appeared. No success, error, question, Undo, empty-state prompt or blocking notice appeared in this task.

**Keyboard task coverage per display and combined** is **19/40 = 47.5%** of applicable core checks, with 19 passes, zero verified failures, 21 N/O and 41 N/A to this slice. Rotation diagnostics are separate. Mac and web checks are outside the Android denominator.

- **Pass** · FLOW-01, 02, 06, 07 from the traces and inventory. CTRL-03, 05, LIST-02, SET-01 from the persistent label, standard Material buttons in `ButtonControls.kt`, named groups and local options. APPEAR-04, 09, 10, 11 from light captures, familiar Back, differentiated actions and coherent keyboard frames. TYPE-02, 03, 07, COPY-01, 04 from regular and bold labels, readable secondary values, restrained emphasis and consistent verbs. AX-02 and WIN-03 from the caret, outline weight, text and usable settled layouts.
- **N/O** · FLOW-03, KEY-01, 04, 07, CTRL-04, DATA-01, 04, 05, 06, PTR-03, 04, APPEAR-03, 05, TYPE-05, AX-01, 04, EDIT-02, 05, RESP-01, 02 and FOOT-02. No delayed completion probe, external keyboard, full lifecycle, accessibility service run, enlarged text, dark theme or five timed hardware passes. The XML shows EditText value/focus, child Name, Back description and button text. In `phone/keyboard/4-retap.xml` a focusable 29 px sliver after Mentions has no exposed text. The corresponding fully visible row at checkpoint 1 has Played and Any children. The clipped dump does not resolve what TalkBack announces when it reaches this row. Verify before granting AX-01.
- **N/A** · All other core IDs for this specific action sequence, including follow-ups, peer comparison panels, alerts, drag/drop, onboarding and generated content. No save, IME Done, discard or recovery was exercised.

Sampled light PNG colors at Name, the helper and footer give **16.27:1** for #1B1B21 and **8.86:1** for #46464F on #FAF8FF. Blue #2B50C8 gives **6.46:1** on the form, **5.71:1** on the footer and **6.81:1** against white. The neutral #777680 outline gives **4.25:1**, above 3:1 for non-text detail. Back and footer actions are 126, 96 and 117 px high respectively by density, or 48 dp.

## Scores for the observed task

All category grades are **Strong**. The reasons give the positive evidence and what keeps each below Exemplary. Fold combined is a judgment across both windows and the sampled posture sequence. Stability appears in parentheses and does not count as an extra category.

| Category | Phone | Tablet | Inner | Cover | Fold | Evidence and principle |
|---|---:|---:|---:|---:|---:|---|
| Typography | 8.3 | 8.4 | 8.3 | 8.1 | 8.2 | Bold headings and quieter values organize the sheet. Repeated Any lines and cropped scroll edges weaken scanning. Hierarchy |
| Hierarchy | 8.5 | 8.4 | 8.3 | 8.1 | 8.2 | Name leads, one action dominates. The adjacent list or lingering handle competes slightly. Content first |
| Spacing and density | 8.1 | 8.3 | 8.5 | 7.7 | 8.1 | Aligned field and rows, well-bounded tablet width, useful second pane. Tablet leaves a long gap above the footer and cover ends between lines. Craft |
| Color and contrast | 8.6 | 8.6 | 8.6 | 8.6 | 8.6 | Strong light ratios. Blue serves both persistent focus and action even after dismissal. Color restraint |
| Iconography | 8.2 | 8.4 | 8.4 | 8.2 | 8.3 | Familiar arrow and labeled rail where present. Little visual cue that value rows open editors. Conventions |
| Consistency and polish (stability) | 8.2 (8.6) | 8.5 (8.7) | 8.5 (8.7) | 7.8 (8.3) | 8.1 (8.4) | Identical return bounds and predictable footer. Focus clears at different scroll depths, leaving a cut-off handle context on cover. Stability |
| Clarity | 8.4 | 8.4 | 8.1 | 8.0 | 8.1 | Name and both outcome verbs persist. The default name can run into the first typed word. Plain language |
| Platform fit, partial | 8.4 | 8.6 | 8.6 | 8.2 | 8.4 | Android Back, native text affordances, width-specific layouts. Limited external-input and lifecycle evidence. Conventions |
| Interaction and feedback, partial | 8.4 | 8.4 | 8.4 | 8.1 | 8.2 | Each retap brings up the IME, both Back actions preserve work. Visible focus and keyboard arrival are separate. User control |
| **Overall** | **8.3** | **8.4** | **8.4** | **8.0** | **8.2** | Reliable return to a named draft. The main weakness is how the active edit is presented when only part of Name fits. |

**Android signals.** L1 and L2 Native for the app bar, Material field and actions. L3 Adapted for inset handling, especially inline controls in short layouts. B1 Native for tested system Back only. B2 and B3 N/O as complete signals. L4 Adapted on tablet and inner. B4 and B6 N/O. Tablet B5 Adapted for recorded rotation only. Fold L5 Adapted for the pictured pane division. B5 and B7 N/O on Fold for continuity between stills. B8 Adapted for the two separately recorded keyboard runs. No observed Foreign signal. Looks / Behaves are 8.4 / 8.4, 8.6 / 8.6, 8.6 / 8.6, 8.0 / 8.3 and 8.3 / 8.5 in table order. Fit uses (Looks + 2 × Behaves) ÷ 3.

**Caps.** No verified major or blocker in the scored task. Strong stability limits polish to 8.9. Lowest category plus 2, bounded by 10, gives Overall ceilings of 10.0, 10.0, 10.0, 9.7 and 10.0.

**First improvement.** On the cover, when Back has hidden the IME and scrolling settles with the text line cropped, hide the insertion handle without moving the list. Preserve selection and let the next explicit Name tap restore the handle and keyboard. Check that the field still accepts the next character at the intended position on both Fold displays. This targets the visible distraction while retaining the user's reading position.
