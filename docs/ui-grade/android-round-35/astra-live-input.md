# PodList Android · live rotation and keyboard · Astra

**Phone 8.4 · Tablet 8.3 · Fold inner 7.8 · Fold cover 7.6 · Fold combined 7.7.** Every tested draft survived both turns. The strongest adaptation is the inner display's persistent list beside the editor. The main risk is aiming for Create View just as the Fold keyboard finally rises. These are grades for the recorded tasks only.


## Frame

- **Task.** Rotate while listening, reading a subscription or naming a Playlist or View. Return to portrait, dismiss the keyboard, inspect the conditions and resume editing without losing the draft.
- **Target.** Installed Android app on phone, tablet and a book Fold. The two Fold displays have independent runs.
- **Era.** Current project build, APK SHA-256 `0cfc6b28d772e2a858c2e818f1582923aaac02f07d9fb49b1d71257ec88d5434`. API 36 regular Boat VMs, Google APIs x86_64, SwiftShader, Light, English, default text scale, fictional content and silent audio. Compose Material 3 imports, exact dependency and build SDK unverified.
- **Posture.** Personal full-screen browsing, brief focused entry, playback continuing in the background.
- **Audience.** Returning listeners, including people making their first View.
- **Exemplar.** Things for keeping one task legible while its context changes. BBEdit for retaining what the user typed.
- **Character.** Keep all four owner decisions. Views, Playlists and Library are the three destinations. Keep View terminology, PodList blue and artwork-led playback without visible podcast or Episode names.


## Blind calibration

Before opening PodList, I used the two screenshot files in UI_Guidelines 05ce726 and scored only what was visible. No automatic exposure to earlier app grades or other reviewers’ findings. I received the scope, owner decisions, test setup and notice of a code change. The rubric itself names both exemplars.

|Visual category|Things 02 · project headings|BBEdit 30 · menus and shortcuts|
|---|---|---|
|Typography|9.4 · strong title, distinct sections even at row scale|8.1 · compact labels and aligned modifiers, two truncated menu names|
|Hierarchy|9.3 · project, group, task in one glance|8.5 · pane then menu then command, sidebar pulls hard|
|Spacing & density|9.4 · 56 px task pitch with much larger group breaks|8.8 · 38–40 px pitch suits scanning, spare command space beside clipped names|
|Color & contrast|7.6 · precise blue structure, pale check outlines and trial text|6.7 · clear blue selection, very faint “click to set”|
|Iconography|8.6 · destinations distinct, page marks tiny|7.3 · concrete sidebar pictures vary in detail and scale|
|Consistency & polish|9.0 · checkbox, heading and overflow axes repeat cleanly|8.2 · paired tables share edges, different row rhythms|
|Clarity|8.9 · tasks explain the next gesture, secondary toolbar less obvious|7.8 · key bindings explicit, locked vs editable takes study|


## Evidence and limits

Relative to `podlist-grading/android-35-input/`. Each row below covers `player`, `library`, `playlist`, `view`, `custom-view` and `keyboard`, in that order. For each rotation run I compared `1-portrait`, `2-landscape`, `3-portrait` PNGs, XML and JSON. For keyboard I compared `1-dismiss`, `2-bottom`, `3-top`, `4-retap`, `5-dismiss` against the preceding Travel return. I parsed the XML controls across all snapshots, checked raw.mp4 frame timestamps and screened the decoded `sheets/<display>-<run>.jpg` strips for changes, enlarging selected intervals. Times below in seconds. The input log (`events.json`) and video presentation timestamps (PTS) have separate origins. I did not subtract them to infer latency.

I scoped the audit to these scripted sequences. No device operation, app edits, comparison with older builds or iteration. The runner itself was outside the supplied paths. Core handles are Position/Pause, Deep Field/Search Episodes, New Playlist or New View, Name, Discard draft, Create and the selected destination. Raw bounds are physical pixels, with 2 dp tolerance on top and left. Compare like states. Deliberate rotation, swipes and keyboard insets account for the expected reflow. A second, unrelated shift after settling would count. The video's fixed frame sometimes crops a turning window or shows black margins. Those margins don't establish app letterboxing.

One light-mode run per task and display, no artificially delayed completions, no five-run timing series, no frame trace on physical hardware. No Dark, enlarged text, hardware keyboard, predictive gesture, process death, split-screen, connected display, hinge or live fold/unfold claim. The pause symbol and advancing counter establish visual playback continuity only.


### Rotation log

The command pair is the first turn and return in events.json. The adjacent PTS are sample frames during those two transitions, so rows can be checked against the matching sheet and its three settled snapshots.

|Display|Player|Library|Playlist|View|Custom View|
|---|---|---|---|---|---|
|Phone|2.515/10.464 → 3.334/11.031|2.513/10.383 → 3.160/11.018|2.517/10.719 → 4.381/12.109|2.511/9.588 → 3.467/10.391|2.507/9.568 → 3.447/10.241|
|Tablet|2.509/9.714 → 2.835/10.048|2.506/9.581 → 3.048/10.159|2.506/9.709 → 3.334/10.715|2.507/9.672 → 3.877/10.799|2.509/9.839 → 3.602/10.979|
|Inner|2.521/10.450 → 3.774/11.220|2.512/9.862 → 3.486/10.949|2.510/10.867 → 4.205/12.194|2.512/10.234 → 3.847/11.461|2.551/12.468 → 4.714/14.619|
|Cover|2.509/9.764 → 2.878/10.288|2.507/9.722 → 2.843/10.075|2.509/9.717 → 3.198/10.363|2.507/10.068 → 3.110/10.826|2.518/10.888 → 3.619/11.932|

- **Player.** All 12 settled XMLs show Pause. Elapsed XML times progress 12:39 → 12:48 → 13:03 phone, 12:39 → 12:48 → 13:01 tablet, 12:39 → 12:48 → 13:02 inner and 13:11 → 13:19 → 13:33 cover. Position returns to exactly its first top-left pixel on each, respectively (37,1219), (348,1353), (1191,793), (35,1258). Near-square inner maintains the side-by-side composition. Tablet return shows a single pale featureless frame at 10.048 between rotated controls at 10.027 and returning art at 10.068. This coincides with a change of recording viewport. I cannot assign it to app rendering without independent display evidence.
- **Library.** Deep Field remains current. Phone and cover replace the empty search box with a named Search Episodes action in short landscape, restoring the box at (42,652) and (39,629). The player bar limits the list to about two complete episodes there. Tablet opens the source list beside detail and returns to one column. Inner keeps both and grows the search field from 944 to 1020 px around fixed (1093,613), then reverses. No evidence of selection loss. No populated query or deep list offset tested.
- **Editors.** Across every turn, compare `edit`, `ime`, XML EditText and the PNG. Weekend, New View and Travel retain their strings, focused Name and visible keyboard at rest. Insets can rebuild during the turn. Tablet Travel at 3.678 briefly shows more rows and a low footer, then the keyboard and footer rise together through 3.740–3.888. Inner Weekend shows the same pattern at 4.333–4.623 and 12.430–12.599. Phone Weekend at 12.109–12.227 is still confined to the recorder's landscape band. Full portrait including action and keyboard appears at 12.282. No persistent obstruction.


### Travel and keyboard

|Profile and portrait → landscape width in dp|Decoded frames in the six runs|Name portrait = return → landscape bounds (px)|Create View text top with keyboard → without → retap → final Back (px)|
|---|---|---|---|
|Pixel 7, 420 dpi, 411 → 914|88 / 46 / 105 / 114 / 105 / 205|[42,346][1038,517] → [178,149][1602,320]|1407 → 2227 → 1407 → 2227|
|Pixel Tablet, 320 dpi, 800 → 1280|83 / 43 / 101 / 118 / 119 / 141|[320,208][1440,338] → [1124,208][2244,338]|1740 → 2412 → 1740 → 2412|
|Pixel 9 Pro Fold inner, 390 dpi, 852 → 883|86 / 45 / 96 / 106 / 96 / 155|[1093,331][2037,490] → [1093,331][2113,490]|1269 → 1971 → 1269 → 1971|
|Pixel 9 Pro Fold cover, 390 dpi, 443 → 994|81 / 51 / 113 / 110 / 110 / 191|[39,347][1041,506] → [255,206][1620,365]|1502 → 2262 → 1502 → 2262|

Each keyboard log orders Back, two down swipes, two up swipes, Name, Back. Each corresponding checkpoint sequence reports IME off/off/off/on/off, without navigation or a surprise reopening during the swipes. The heading and action stay fixed during scrolling. Compare Published's XML text y at dismiss, bottom and top.

|Display|Seven event times|Published y, scroll and focus|Video PTS during dismissal, retap and final dismissal|
|---|---|---|---|
|Phone|2.005, 7.331, 8.664, 13.855, 15.215, 20.359, 25.512|778 → 442 → 778. Show reachable. Name offscreen then unfocused at top, Travel intact.|2.030–2.166, caret handle 20.402 → keys rising 20.830, 25.551–25.674|
|Tablet|2.006, 7.469, 8.755, 13.907, 15.191, 20.354, 25.582|537 throughout. All rows fit with IME hidden. No offscreen exercise, focus stays.|2.056–2.187, 20.417 → 20.834, 25.611–25.712|
|Inner|2.031, 9.061, 10.484, 16.778, 18.201, 24.628, 32.313|733 → 328 → 733. Only right pane moves. Name offscreen then unfocused at top.|2.115–2.706, 24.874 → 25.923, 32.302–32.405|
|Cover|2.013, 8.885, 10.393, 17.090, 18.550, 25.278, 32.270|749 → 619 → 749. Top edge scrolls under bar. Part of Travel remains in view and focused at bottom. Back at top it is fully visible.|2.034–2.199, 25.420 → 26.186, 32.450–32.536|

**FLOW-01 major on Fold keyboard.** In `fold/keyboard` compare 3-top and 4-retap. Create View's clickable top goes from 1937 to 1235 px (288 dp up). The field already has its blue handle at 24.874, yet the action remains low through 25.863. On cover, 2228 → 1468 px (312 dp), still low at 26.118 with handle present since 25.420. Both waits exceed 500 ms even measuring from visible acknowledgment to the last low frame on one video clock. I apply the tap window to this delayed displacement. The intentional turn itself is exempt. The footer must clear the IME, and one could classify the entire movement as deliberate window resizing. My concern is the long interval with an apparently settled, exposed target before it moves. No mistap was tested. This is a finding about the observed interaction, with no attribution to PodList versus the keyboard or VM.

**FLOW-02.** I count the deliberate departure from editing after Back and scrolling fully past Name as user-directed. No other control takes focus. `frozen/main/kotlin/app/podlist/ViewEditor.kt:226–236` explicitly clears focus once the first item leaves and movement ends. `EditorComponents.kt:237–260` guards against repeat autofocus. A partially visible field on cover does not take that path. An attached keyboard user's next keystroke after scrolling back remains untested.


## Cross-screen inventory

Success confirmation, error, waiting question, Undo, empty state and blocking notice are **none observed** in every row.

|Screen|Main action|Examples or help|
|---|---|---|
|Player|Blue central Pause between 15 and 30, beside art in the split composition|None|
|Library|Neutral Play now at row end, playback strip below|Show podcast details above search in tall detail|
|Playlist|Blue Create Playlist trailing, Discard draft before it|None|
|View and Travel|Blue Create View trailing after Discard draft, match count beside or above|“Your conditions are kept until you create the View.” under the conditions heading|
|Travel keyboard cycle|Same pair above keyboard or gesture area|Same help scrolls with the form|

No mismatch at equal window and keyboard conditions. Short phone and cover landscape put both action pairs next to Name, leaving no visible hint of the conditions below. The count helps explain what Create View will include. `EditorComponents.kt:52–56` reserves 288 dp for actions below 160 dp usable height at widths ≥520 dp and default scale. `ViewEditor.kt:237–259` grants the first item the entire remaining height. The missing title and lack of a scroll cue cost clarity while typing.

## Checklist

Core only, 81 IDs. Mac and web additions N/A by target. Verdicts cover the named actions and surfaces. Tablet **23 pass, 0 fail, 29 N/O, 29 N/A**. Inner, combined Fold and union each **22 pass, 1 major fail, 29 N/O, 29 N/A**. Coverage **23/52 = 44.2%**. On phone and cover FLOW-05 and SIDE-04 are N/A because no comparable list and detail panes coexist. Phone **21 pass, 0 fail**, cover **20 pass, 1 major fail**, each with 29 N/O and 31 N/A, **21/50 = 42%**.

|Verdict|IDs and grounds|
|---|---|
|Pass except Fold failure above|FLOW-01 · like-state coordinates repeat and phone/tablet footer movement starts promptly on retap.|
|Pass|FLOW-02, 03, 05, 06, 07 · focus and scroll evidence above. Count completion writes only count (`ViewEditor.kt:75`). Paired pane headers align, no empty sections, same Create placement at like sizes.|
|Pass|CTRL-03, 07 · persistent floating Name, Search Episodes identifies scope. LIST-02, 06 and SIDE-04 · titles, destination indicators, selected Deep Field stripe with matching detail.|
|Pass|APPEAR-09, 10, 11 · conventional transport and search shapes, filled actions, coherent app content through reflow. The tablet viewport switch above is inconclusive as an app flash.|
|Pass|TYPE-02, 03, 05, 07, 08 · restrained regular and emphasized text, readable mixed case, curved quotes and no essential glyph loss on resize at default scale. COPY-01, 04 · consistent Create, Discard draft and View usage.|
|Pass|AX-02 · Pause glyph, selected shapes and text for Played and Starred. WIN-03 · fields and actions clear the settled keyboard, rows scroll within their bounds.|
|N/O|FLOW-04, KEY-01/04/06/07/08, CTRL-04/05/06, LIST-03/07, DATA-01/04/05/06, PTR-03/04, APPEAR-03/04/05, COPY-02, AX-01/04, EDIT-02/05, SET-01, RESP-01/02, FOOT-02.|
|N/A within task|DLG-01/02/03/04/05/07/09, CTRL-02/08, LIST-01/04/05, DRAG-01/03/05/06, TYPE-06, COPY-03/05, AX-05, START-01–07, TOOL-06, SIDE-03. No alerts, user-managed panes, transfers, reading passages, launch tasks or automatic audio cues in this exercise.|

Limits include unanswered follow-ups, relaunch and assistive operation. For AX-01, the XML includes Name's value and focus, Pause, Search Episodes, Add to a Playlist and a labeled mini-player. Compose button role nodes can share the bounds of a parent with a text child. The clipped clickable sliver at [0,1256][1080,1285] in phone/custom-view/1-portrait has no visible label node. The fully revealed Played row in keyboard/2-bottom has both texts. Verify merged TalkBack output before ruling on that clipped edge and the slider's spoken value. A 44 dp XML seek range on tablet contrasts with the 48 dp minimum in `PlayerPresentation.kt:494–510`. Actual touch extent is unresolved.


## Scores

All figures out of 10. Portrait includes the return. Landscape includes the focused short editor. Rotation stability covers both live turns. Keyboard stability covers the five-step continuation. These four columns are diagnostics. Overall is my judgment of returning to work across the complete sequence.

|Display|Portrait|Landscape|Rotation stability|Keyboard stability|Overall|
|---|---:|---:|---:|---:|---:|
|Phone|8.6|8.0|8.6|8.3|8.4|
|Tablet|8.0|8.7|8.0|8.7|8.3|
|Inner|8.8|8.7|7.8|6.6|7.8|
|Cover|8.5|7.9|8.5|6.5|7.6|
|Fold combined|8.6|8.2|8.0|6.5|7.7|

### Android fit

Side by side with UI_Guidelines' published Google Keep Fold 01 and Calendar tablet 02, PodList preserves the same useful relationship of a collection and an active detail at wide sizes. The inner display sustains this especially well. Tablet portrait gives up source context at 800 dp, but limits field width to 560 dp. No imported platform idiom stood out. These are published reference images, with no matching API 36 Google phone capture, so exact release comparison is unverified.

- **L1 Native** for bar, rail and Up where shown, **Adapted** in short editors with the title bar suppressed. **L2 Adapted** for the blue artwork-led controls. **L3 Adapted** for safe insets, Android text styles and measured 48 dp Create buttons, subject to seek extent and scaling limits above.
- **L4 Adapted** for constrained tablet and dual-pane inner, compact cover adapts by actual height. **L5 N/O** for separating folds.
- **B1 Native** for Back dismissing the IME twice. **B2 Adapted** for labeled controls and standard text entry in the observed configuration only. **B3, B4, B6, B7 N/O**. **B5 Adapted** for rotation retaining selection, text and position on large windows. **B8 Adapted** for actual cover and inner layouts. No verified Foreign signal. The Fold score gives no credit for crossing displays mid-task.

|Display|Looks|Behaves|Fit = (L + 2B) / 3|
|---|---:|---:|---:|
|Phone|8.5|8.5|8.5|
|Tablet|8.5|8.3|8.4|
|Inner|8.9|8.0|8.3|
|Cover|8.4|7.8|8.0|
|Fold combined|8.6|7.9|8.1|

### Rubric for the complete recorded scenario

|Category|Phone|Tablet|Inner|Cover|Fold|Anchor evidence and principle|
|---|---:|---:|---:|---:|---:|---|
|Typography|8.4|8.4|8.5|8.3|8.4|Strong hierarchy. Title, option and value carry different weights. Compact player metadata wraps in short windows.|
|Hierarchy|8.4|8.1|8.7|8.3|8.5|Strong content-first ordering. Art and Pause lead, active detail stays beside context on inner. Tablet upright leaves the source list behind.|
|Spacing & density|8.2|7.9|8.7|8.1|8.3|Strong craft. Inner uses both axes well. Tablet portrait isolates a one-field draft from its action by a long empty reach. Short phone editor sacrifices row previews.|
|Color & contrast|8.3|8.3|8.3|8.3|8.3|Strong restraint and accessibility in sampled Light roles. MainActivity.kt:173–190 gives white on #2B50C8 6.81:1, blue on #FAF8FF 6.46:1 and #46464F on that surface 8.86:1. All backdrops unverified.|
|Iconography|8.2|8.2|8.3|8.2|8.2|Strong conventions. Recognizable seek intervals, clear collapse and search. Queue and add-to-Playlist marks need closer reading at small size.|
|Consistency & polish (stability)|8.3 (8.3)|8.0 (8.0)|6.9 (6.6)|6.8 (6.5)|6.8 (6.5)|Strong identical returns, tablet and inner keyboard rebuild visibly in stages. Fold falls to Competent for the late moving action, with FLOW-01 capping stability and its band limiting polish.|
|Clarity|8.0|8.5|8.6|7.9|8.2|Strong plain language in the paired draft actions. In short landscape the editor identity depends on the Create label and the options lack a cue.|
|Platform fit|8.5|8.4|8.3|8.0|8.1|Strong Android conventions on observed input, especially system Back and split keyboard clearance. Fold keyboard delay costs behavioral confidence.|
|Interaction & feedback|8.4|8.3|7.6|7.6|7.6|Strong user control. Data remains available with no forced navigation. Visible pause between focus and the keys on Fold prevents fluent resumption.|
|Overall|8.4|8.3|7.8|7.6|7.7|Strong on the primary task. Short-window orientation cues constrain phone, staged reflow constrains tablet, and delayed action motion constrains both Fold displays.|

No blocker measured. Overall ceilings in column order are 10.0, 9.9, 8.9, 8.8 and 8.8 after applying lowest scored category + 2 and the scale maximum. Stability is a sub-score. The combined Fold judgment reflects both the strong inner context and the shared timing risk.

## Priority

**Reduce the time that Create View appears settled before the keyboard moves it.** The nearest comparison is POLISH-07, keeping the same object recognizable through motion. Things would preserve the editing anchor. The action follows the bottom of the resized pane via `ViewEditor.kt:236–259` and `adjustResize` in AndroidManifest.xml:25. That explains the travel. The cause of the wait is unproven.

First repeat retap on physical Fold hardware with input, inset and frame timestamps. If reproduced, test reserving the last known IME height for that same window and orientation on an explicit Name retap, within 500 ms, reconciling to real insets with ≤2 dp unintended correction. Keep the trailing blue action and the draft, avoid any reservation with a hardware keyboard, and reject the experiment if Back leaves a gap, scrolling shifts or the real keyboard height causes a second jump. This could improve stability and interaction at the risk of usable space. No design change or retest is claimed here.
