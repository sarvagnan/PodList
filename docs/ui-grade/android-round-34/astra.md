|Calibration|Typography|Hierarchy|Spacing & density|Color & contrast|Iconography|Consistency & polish|Clarity|
|---|---:|---:|---:|---:|---:|---:|---:|
|Things 02|9.1|9.3|9.2|8.1|8.6|8.9|8.8|
|BBEdit 30|7.4|7.7|8.1|6.8|5.9|6.9|7.6|

Things’ blue headings group the repeated roughly 56 px task rhythm without boxing it in. The pale trial label costs contrast. BBEdit fits two aligned command lists at roughly 38–40 px pitch with much more variation in symbol treatment and a faint assignment hint. These are visual calibration judgments only. I opened both specified calibration PNGs before PodList. I saw no prior PodList scores and used no startup memory, past grades, issues or history.

## Frame

- **Task** — Find an Episode by View or Library, decide where it belongs, then play and manage the queue without losing the current place.
- **Targets** — Android phone (Pixel 7), tablet (Pixel Tablet) and book foldable (Pixel 9 Pro Fold, both displays), graded separately.
- **Era** — Current 0.1.0 debug build based on f98800b0, identical APK 57688dda…80e31, compile 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. English, Android 16 API 36 Google APIs x86_64 SwiftShader emulators, Android 17 API 37 APKsim for flat visuals. Light and dark 100%, light 200%, system contrast 1.0 and reset where recorded. Other accessibility settings unknown. Expressive is optional.
- **Posture** — Sovereign while browsing and arranging, transient for transport, background while listening.
- **Audience** — Perpetual intermediates with frequent one-handed use, newcomers choosing between local and private server, some keyboard and pointer users.
- **Nearest exemplar** — Things for quiet grouping and visible next actions. BBEdit is useful for command reach. Android references below determine platform fit.
- **Character** — Preserve all four owner decisions in frozen/docs/design/android.md and the brief. Three equal destinations, Views as the filter vocabulary, PodList blue and art-led players with no visible podcast or Episode names. The current Entry marker and fraction are especially useful within that constraint.

## Flows

### Evidence and measurement rules

Local UI_Guidelines 05ce726 full audit through recommendations. Evidence paths below start at `podlist-grading/android-34/`. Kotlin file names resolve under `frozen/apps/android/app/src/main/kotlin/app/podlist/`, with tests under the corresponding frozen test and androidTest trees. S denotes pixels, R recorded emulator execution including XML and logs, C implementation or assertions. No live session or fresh capture.

I opened **794/794 indexed PNGs** in labeled sheets at reduced scale and examined selected frames and crops larger. I measured on native pixels and parsed all paired trees. No indexed screen was judged from its tree alone. Three extra phone diagnostics bring the PodList image count to **797**. Exact image key for this report follows. Each range includes every PNG named by the png column of `inventory.tsv`, counting data rows from 0 after the header. Numbers prefixed # refer to those rows, including where filenames sort out of sequence.

|Target|APKsim dark, light, setup|Emulator behaviour, dark, editing, feedback, large, lifecycle|Light, player, probes, setup|Supplement, no-cover fallback|Total|
|---|---|---|---|---|---:|
|Phone|0–27, 28–55, 56–58|59–69, 70–98, 99–118, 119–140, 141–167, 168–171|172–203, 204–212, 213–234, 235–237|727–729, 754–775|263|
|Tablet|238–265, 266–293, 294–296|297–309, 310–336, 337–356, 357–378, 379–405, 406–409|410–441, 442–450, 451–470, 471–473|730–732, 776–793|257|
|Fold|474–501, 502–529, 530–532|533–549, 550–576, 577–596, 597–618, 619–645, 646–649|650–681, 682–690, 691–720, 721–723|724–726, 733–753|274|

I used APKsim visual rows for settled default content. For each profile I compared setup/03-first, light/11-queue, 15-expanded, 16-sleep, 32-episode, 41-view, 50-settings and dark/12-actions, 15-expanded, 36-add, 41-view, 50-settings against the matching emulator reference images. Recomputing the maximum absolute edge difference from both rectangles on all 31 rows per device in `comparison.tsv` gave **1, 0, 1 px** respectively (0.381, 0, 0.410 dp). No anchor missing, no >2 dp or material layout discrepancy. Clock, time played, appearance Undo and fixture position can differ. No flow required visual replacement. Sim 18-entries → 19-player does not demonstrate a switcher. All transition comparisons below stay within emulator sequences, including actual popup and dismissal. No second visual vote for the references. I excluded simulated bars and inferred no hinge from APKsim.

Scripts in `input/` include capture, matrix, extras, probes, lifecycle, feedback, tour and connect, supplemented by `toolbar.py`, `fallback.py` and `diagnostics/connect.py`. I checked per-profile run-info, tests and action logs. Screens and trees are sequential. The table below gives reproducible samples from the trees, with scroll inferred from item anchors. The index and comparison file are not per-frame timing traces. I used 2 dp tolerance for unrequested top/left changes, separated input, IME and viewport changes from passive completion, and did not assume a 500 ms causal window where timestamps are absent. No five timed runs, delayed typing race or frame percentiles. F verdicts cover sampled settled steps only.

### Core handles and results

P, T, F always mean phone, tablet and unfolded Fold in that order. Coordinates are top-left x,y and width×height in physical px. Divide by 2.625, 2 and 2.4375 respectively. A square gives one dimension. Initial windows are 411×914, 1280×800 and 852×883 dp rounded, cover 443×994. Status insets are 136, 48 and 136 px. The narrow tablet task is measured separately.

|Flow and strip|P|T|F|Change and result|
|---|---|---|---|---|
|F1 first Play from here → Pause Episode → Play from here, light #174–176 / 412–414 / 652–654|786,558 126²|2052,369 96²|1803,527 117²|0 px. Second row y stays 848 / 541 / 796. The marker moves to the chosen Episode. Mini Play changes to Pause, then back before expansion.|
|F1 dark #79–83 / 319–323 / 559–563 and large #150–154 / 388–392 / 628–632|large 912,932 126²|2198,575 96²|1920,875 117²|Dark matches light. Large holds these new positions through menu, return and playback. Second button row y 1459 / 831 / 1288. Menu stacks below Play at large type.|
|F2 first Add from Podcast, #189→193→195 / 427→431→433 / 667→671→673|786,990 126²|2052,697 96²|1803,927 117²|0 px after detail, Add, dismissal and Back, then row Add and dismissal. Both entry points name the Episode and same destination choices. Large #156→160→162 / 394→398→400 / 634→638→640 hold at y 1515 / 1013 / 1415.|
|F3 Under 30 minutes first Add, #198→200 / 436→438 / 676→678|786,539 126²|2052,339 96²|1803,511 117²|0 px on return. View name remains distinct from its filter summary. Dark and large revisit the View and return. Settings → Back restores Views.|
|F4 paused Play, #205→207→211 / 443→445→449 / 683→685→689|393,1451 294×231|1848,713 224×176|1470,1007 273×215|0 px after Sleep or Entries. During Entries the phone deliberately changes to 477,1990 126². T/F retain the exact large transport and replace art. Switch menu appears #209/447/687, dismiss restores Entries, then artwork and mini.|
|F4 large, #142→145→148 / 380→383→386 / 620→623→626|393,1417 → 477,1990|1863,716 unchanged|1036,1416 → 1114,1947|On request F also stacks at 200%. All three return to the original Play. Dark #71/311/551 use the light geometry.|
|F5 Search the Library EditText, editing/10→12→14|42,346 996×171|1124,208 1120×130|1093,331 944×159|Focused on entry and through “quiet”, 15 → 1 result. Open Episode and Back restores “quiet” and result without refocusing. 0 px drift.|
|F10 Name, feedback/00→01→02|42,346 996×241|1124,208 1120×182|1093,331 944×223|Focused Outdoors → Default → Outdoors. Supporting error and disabled Create appear, then clear.|
|F10 Create Playlist, same steps|679,1370 359×126|1968,752 276×96|1699,1235 338×117|0 px. New View #104/342/582 ends at exactly the same right and bottom edges.|
|No-cover 2a→2b→2c mini Play|512,1967 126²|1340,1414 96²|1110,1926 117²|0 px during failure and recovery. Try again ends y 1916 / 1375 / 1878, above player starts 1938 / 1392 / 1899.|

**Frame and panels.** Phone Default #174 title 148,183 167×74, Back 11,157 126², Playlists 367,2127 346×210. The bar ends at 2337, 63 px clear of the bottom. #412 and #652 Playlists and Default heading tops agree at 84 and 179, heights 56 and 69. At 200% #388/628 both tops are 77 / 171, heights 96 / 117. Both regions extend from the shared status inset to the player (1344 / 1763 px usable at normal scale). Directory and content bounds on T are x160–984 and 1092–2276, F x195–995 and 1054–2076. The latter directory drops from 328 to 288 dp at 200%, rail grows 195→268 px. The F cover bar ends at 2365 of 2424. #191/429/669 Play last bottoms 2295 / 1504 / 2035 leave 105 / 96 / 117 px. These are real insets and hit regions, not glyph sizes.

**Setup and local help.** `diagnostics/first/setup/01-welcome.png`, `02-server.png` and `diagnostics/first/phone-block.png` show the initial path and the incomplete “http://10.” address. The validation fits that value. Why the rest was absent is unresolved. The repeat #235–237 and #471–473/721–723 reach populated Views and paused playback. Local probes/20,20a,20b show the guide, its enlarged reflow and the actual Hide result. Phone #225 shows steps 1–2 and part of 3 before navigation, with no Add podcasts button in that viewport. After Hide #227 exposes Add at 42,1596 545×140 at 200%. #228–230 and the independent fallback/phone/14-after-hide → 15-direct-add → 15-1-back → 15-2-back both show Add with keyboard, same form without it, then Views. On wider screens the directory survives and a preview takes the guide’s place. Empty Library → Add opens the labeled field with an example. A single Back with IME up can leave the form present (#233/469). No feed submission established.

**Editing, selection and history.** Settings → Listening stats → Back and New View → Back in editing/02–07 exercise return paths, not View submission. Phone dark/21,21a,21b (#85–87) has IME false on arrival, true after explicit Search Episodes, then hidden with field still focused, per matrix.log and pixels. F7 long press changes one row to checked, Ctrl+A checks all five and contextual actions replace row commands. Back exits selection. The following scroll moves the Search field −55 px on P, −63 on T, 0 on flat F (#697→698), where the attempted scroll does not prove motion. F8 Entries → History → Listening Timeline → Entries preserves Default, with “Show Entries” for empty History and explanatory text before Rewind. No Rewind executed.

**F6 and F9.** Weekend survives rotation on P/T and close to cover on F, then restoration and reopening. At #116 landscape the field is 178,85 1424×241, both actions beside it above the IME. T portrait #354 and F cover #594 retain the actual value. extra.log still has PIDs 8023 / 5086 / 5076 after kill. Only the independent local F9 proves process death. lifecycle.log shows 14607 → none → 14845, 12036 → none → 12250 and 14581 → none → 14811. All three reopen the draft “Outdoors” on the right screen (#171/409/649).

**F10 feedback and focus.** feedback.log and #119–140/357–378/597–618 agree across targets. Enter creates Outdoors with Entries focused and `Created Playlist “Outdoors”` plus Undo. Ctrl+Z moves it to Trash and focuses New Playlist. At 04 and 04b there is one Redo in the snackbar. At 04c the snackbar area is clear on all three, the toolbar has `Redo: Created Playlist “Outdoors”`, and New Playlist has not moved (x817 / 784 / 751). Ctrl+Shift+Z restores Outdoors, Entries focus and Undo. 06–08 keep that focus. In 09→10→11→11a focus moves History → Listening Timeline → History → Find Episodes, including reverse and two forward presses. 12-dark-tab → next is Listening Timeline → Find Episodes. 13-large-tab → next is History → Listening Timeline. The enlarged screen says Timeline but exposes Listening Timeline. The focused tab has an outline distinct from the selected underline. Behaviour Tab twice gives Back → Subscription settings on P, Views → Playlists on T/F. Hover #308/548 tints the row and puts a disc behind Play now. Secondary click #309/549 yields Play now, Add and selection. A timed hover tooltip is unproved.

14 shows snackbar Redo again, so the conditional toolbar tap did not run there. 16–17 reach Settings help with all five shortcuts and field-editing guidance. Supplement 18 shows the toolbar Redo on the P directory and in the **Settings detail** beside Playlists on T/F. 19 restores Outdoors and snackbar Undo. 20 leaves toolbar Undo. There is no simultaneous contradictory action. The change of location does increase visual search.

### Rotation, folding, input and recovery

- **Phone** #61–63 rotation 0→1→0, 1080×2400 → 2400×1080 → original. The same named Entry advances 0:25→0:32→0:38 with Pause shown. The 804 px square becomes 659 px beside controls, then returns. #65–67 preserve Deep Field. Short landscape makes room for the editor by retiring chrome.
- **Tablet** #299–301 2560×1600 → 1600×2560 → original, rotation 0→1→0. Artwork 1024→640→1024 px, Pause retained, 0:23→0:30→0:37. #303–305 preserve Podcast. #461–463 and probes.log actually show mode freeform, bounds (892,102)–(1668,1482), **388×690 dp** inside the unchanged display. Default, current position 0:39 and all three tabs survive. Back starts y118, navigation ends at 1482. No overlaid close button is visible to test. Full size restores the rail and directory. No independent split-screen or monitor run.
- **Fold** #535–539 flat → book → tabletop → cover → flat, 0:27→0:40→1:05→1:17→1:36 with Pause and the same named Entry. Book art ends x999 and Position starts x1093 around x1038. Tabletop rotation 1 is 2152×2076, art ends y999, Position starts y1237 around y1038. Cover 1080×2424 uses a bar and 780 px art. Reopening restores the 863 px square. #541–545 preserve Deep Field. In #699→700 the upper directory ends at 1038 and lower Back starts 1057. Play now in row two moves 1477→1396, a real 81 px scroll confined below the seam. The partially visible first title has scrolled under a pinned header. #706–709 preserve Default on cover in light, dark and enlarged text, then reopen. #711 already contains “quiet”. #712–713 show **quietquiet**, zero matches and Clear search, consistent with appending input. No inference of failed search or a physical hinge test.

**No-cover replay.** In `fallback/{phone,tablet,fold}/` compare 1-mini and 1-expanded with 2-mini and 2-expanded. Blue patterned DF for the solar system, then brown diagonal MH for the shipping container, stable across sizes and distinct from the supplied plain WebP tiles. The mini control names give show, Episode and Entry 1 of 4 or 2 of 4. Expanded art gives the same identity. The 2a/2b/2c screens and both logs show the local queue kept in place, scoped sync error with Try again, then cleared. In no-cover-server.log the actual sync pull goes 503→200 at P 00:00:28→00:00:41, T 23:48:15→23:48:24, F 23:58:36→23:58:47. Separate library changes returning 200 do not invalidate that failure. The interval includes scripted waits.

Ctrl+P twice leaves Pause then Play on the same Episode. **Ctrl+F reveals Search but misses focus on all three.** At 5-ctrl-f and 6-search-list (#771–772, 789–790, 749–750) all six EditTexts have focused=false, neutral stroke, no caret, no other focused app control. Same rectangles as F5. This is a newly requested input task, unlike returning from detail. No typed character was attempted there. The absence of a soft keyboard alone would not establish failure.

7-insert names “Who sets the price of rice?” and warns about an existing copy in Commute. Play next in Default shows `Added 1 Entry to “Default”` and Undo. #775/793/753 show 2/5 with three next. 10-queue places rice immediately after the shipping container, 11-switch offers Commute and Workshop. 12–13 show Commute actually playing rice at 1/3 with two next, a different Episode behind the same MH art. Switching from paused starts playback. The menu describes a switch and counts, without predicting that side effect. All three fallback.log files say IME false at Entries and after switching. Fold 14–16 returns to Library Search with paused mini, reopens the same item and shows Commute Entries with IME still false. The shared silent MP3 explains duration disagreement with feed data. These runs cannot establish audio quality, publisher behavior or production sync reliability.

### Measured accessibility and implementation

I traversed shown app controls, taking a node's own name or visible descendant text when merged. I checked named sibling buttons independently, including row actions, mini, the player grid, checkable rows and radios. Counts below are **occurrences** across repeated frames. Generic clickable View nodes with no surviving text were checked against viewport boundaries, not automatically treated as missing labels.

|Target|Enabled clickable occurrences|No text after subtree scan|Clipped or covered among those|Confirmed fully visible unnamed actions|
|---|---:|---:|---:|---:|
|P|4,188|1|1|0|
|T|5,777|26|26|0|
|F|6,093|6|6|0|

Examples include #104 a 29 px filter sliver above the footer, #297 a 25 px row edge at the player, #789–792 one-pixel remnants in three frames, #543/699 five px at the lower list edge and #634/638/640 nineteen px. #584 has a 117 px semantic box at y1361–1478 but starts at the keyboard boundary in the PNG. It is an occluded candidate worth checking with TalkBack, not a visible blank command. Nonclickable RadioButton and CheckBox descendants are paired with labeled checked/unchecked parents (#191, #215–216). The first of four options in #191 is checked. #205 has a SeekBar with Position on its child. ChapterSeek supplies time state, range and 48 dp minimum. The XML SeekBar reports 116/88/107 px high (about 44 dp), so actual edge hit testing there remains N/O. Playback Position has progress semantics and duration state in code. I found no demonstrated wrong role or value in the sampled controls. XML does not expose all state descriptions or the spoken order. No live TalkBack claim.

**Contrast.** I sampled flat interior pixels and adjoining backgrounds in original PNGs, avoiding antialiased edges. Ratios use linearized sRGB relative luminance with 0.05 offset. Across the measured pairs there are **zero failures** against 4.5 for ordinary text, 3 for large text and required non-text. Inactive controls, arbitrary publisher art and decorative separators are outside this count.

|Examples|Rendered foreground/background hex and ratio|
|---|---|
|Sim light/dark starts and queue #28/0, 266/238, 502/474, 30/2, 268/240, 504/476|1B1B21, 46464F, 2B50C8 on FAF8FF give 16.27, 8.86, 6.46. E4E1E9, C7C5D0, B8C4FF on 121318 give 14.35, 10.89, 10.93. Current blue on EFEFFC 5.97.|
|Player #34/6 and mini lines|Inactive track 777680/F4F3FC 4.07 and 918F9A/1A1B23 5.39. Mini 777680/E9E7F1 3.66, 918F9A/282A32 4.50. Thick elapsed and thin remainder provide a second cue.|
|Validation #120, feedback #123 and art #754/764|BA1A1A/FAF8FF 6.13, F2F0FA and B8C4FF on 303038 11.60 and 7.71. White initials on 274BAA and 874021 7.86 and 7.54.|
|Focus #130–137 / 368–375 / 608–615|History/Timeline ring 2B50C8/E5E7F9 5.55, dark B8C4FF/232530 8.98. Find Episodes inset ring and label 171B2C/CACDE4 10.87 and DFE1F9/535669 5.61. Rail focus 2B50C8/E4E2E8 5.30.|
|Contrast 06→07→08 #127–129 / 365–367 / 605–607|Blue becomes 002781 on FAF8FF, 6.46→12.40. Secondary text becomes 1B1B21. Excluding the status inset and final 90 px, 51,167 / 43,645 / 62,538 pixels change, then **zero** differ from baseline on all three. MainActivity.kt listens to UiModeManager and interpolates roles.|

**Assertions and risk.** Each tests.txt records six successes. UiStabilityTest checks independent named, focusable, ≥48 dp Episode/Entry/mini buttons at both scales in merged and unmerged trees, platform clickable leaves and player states, and Play/Pause and container bounds through first progress at 411/436/592 dp. SheetFeedbackTest checks that light 1× sheet feedback clears the previous message, queues background feedback, stays above Done and leaves Undo usable. The 12 checks XML files report 113 tests with zero failures. AdaptiveLayoutTest’s 61 include left/right bounds across a separating fold, upper and lower limits around off-centre tabletop, queue replacing art while transport stays clear, enlarged navigation, editor actions above IME, and stable commit bounds across validation. Those are simulated constraints. UiPerfReviewFixesTest checks inverse moves, artwork eviction, changed chapter art and mismatched player ticks. It supplies no latency distribution.

PodListScreens.kt reads ScreenData on IO keyed by session, revision and route, with saved destinations and list anchors. SearchScreen.kt drops old actions on query change, retains them on same-query refresh, debounces 150 ms and conditionally displays loading after 350 ms. A transient empty region or out-of-date action during a refresh is plausible. No frame proves one. FormDraftState queues writes, save callbacks compare submitted values before clearing, and HistoryActions serializes reversal. The strongest observed risk is more specific. MainActivity.kt:104–106 sends a search Reveal. PodListScreens.kt:119–127 requests collapse and navigation together. PlayerPresentation.kt:95–103 counts current **or** target Expanded as covered until collapse finishes. EditorComponents.kt:227–243 records the one-time visit before requesting focus while canFocus may still be false. SearchScreen.kt:103 uses that one-time modifier. A missed request has no explicit retry on uncover. This is a plausible mechanism for the six unfocused frames, not a recorded scheduling trace.

## Cross-screen inventory

“None” means absent in the sampled state. S is a bottom inverse snackbar above persistent chrome with light text and a trailing accent action. H is a trailing toolbar history arrow with a named operation. E is red supporting text beside the field. Plain text uses surface foreground, supporting copy uses the quieter variant, and primary actions are blue or tonal.

|Screen|Success confirmation|Error|Waiting question|Undo|Empty state|Blocking notice|Main action|Examples or help|
|---|---|---|---|---|---|---|---|---|
|Welcome / server|Views replaces form|E address validation|None|None|None|None|Start on this device centered, Check and connect trailing|Server explanation and URL below field|
|Views / Library|Populated list or preview|None|None|H when applicable|Inline No Subscriptions yet + tonal Add podcasts|None|Top +, named Add in empty body|Getting started numbered panel, Hide at top|
|Podcast / Episode / View|Changed playback marker|None|None|H when available|View preview No matches + Edit this View|None|Row trailing Add and Play, detail filled Resume|Filter summary, show notes, podcast details|
|Search / Add podcasts|Result count below input|None|None|None|No matches + Clear search below field|None|Field clear or search icon, Save as View below|Example name and URL under Add field|
|Add sheet|S Added 1 Entry… on return|None|Playlist radio list in sheet|S then H|New Playlist last|None|Play next / Play last lower trailing|Existing Entry consequence under choice|
|Queue / tabs|Now playing or Current Entry in row|S server couldn’t sync + Try again|None|S then H|Inline Find Episodes / Show Entries|None|Play, overflow at row end|Rewind explanation atop Timeline|
|New Playlist / View|S Created Playlist… then detail|E duplicate under Name|None|S Undo or Redo then H|None|None|Trailing Create beside Discard draft|Name persists as label|
|Player / Entries|Fraction, Pause, time, new header|None|Switch menu with counts|H when available|None|None|Central transport, Switch Playlist above queue|Episode date, next count and Sleep status|
|Settings / help|Selected value inline|None|None|H where available|None|None|Grouped rows, Done lower trailing on help|Shortcut sheet and field exception|

**Mismatches and scope.** Immediate verb and result “Moved … to Trash” → later operation label “Redo: Created Playlist …” are logically consistent, but the person must reacquire the command at the opposite edge, sometimes over Settings. I charge that search cost to polish. The action still exists, and this is not a moving Create button. The enlarged guide delays the first visible Add while the empty state exposes it immediately. Work remains reachable. Compact “Timeline” versus full spoken “Listening Timeline”, local field errors versus global sync feedback, and inline landscape editor actions have task or width reasons. No unexplained change of primary commit alignment or contradictory status color emerged.

## Checklist

All **81** unique core IDs, using the group prefix and two-digit suffix in each cell. One verdict per ID per target. The phone is the base. Android has no additional checklist. Mac and Web checks are outside scope.

|Group|Pass|Fail|N/O|N/A|Basis and scope|
|---|---|---|---|---|---|
|FLOW|01 02 04 05 06 07|—|03|—|F1–F10 above. Stable transport and commit edges, no observed interruption while typing, follow-ups above chrome, aligned panes, content under headings. FLOW-05 on P concerns the paired landscape player regions with deliberately different contents. No induced late completion during new typing.|
|KEY|08|04 major|01 06 07|—|Five chords in Settings and MainActivity. Missed Search focus in fallback/5–6. Full keyboard-only completion, international layouts and scroll keys unverified.|
|DLG|01 02 03 07 09|—|04 05|—|Routine creation uses reversal. IncomingContent explains “Show download progress?” with Continue and Not now. Done and system Back on help, anchored Entry menu and Switch popup, no stacked warning. Esc and destructive defaults not exercised.|
|CTRL|02 03 04 06 07|—|05 08|—|Selection remains checkable, Name and scope persist, duplicate and malformed address identified locally, Play and Add remain outside menus. Press transitions and long-operation cancellation lack a run.|
|LIST|02 03 06|—|05 07|01 04|Single-column feeds have headings, ViewEditor offers Sort with ChoiceRows. Selected directory, radio and tab stay marked. No multi-column table. Disclosure persistence and keyboard arrows unverified.|
|DATA|01 04 05|—|06|—|F6/F9 draft, F10 visible inverse and redo plus history reversal code. Only one logical edit traversed on device. Relaunch at nonzero scroll with selection untested.|
|DRAG|01 03|—|05 06|—|EntryDragging handle and accessible actions, PlaybackActions Move up/down menu, AppModel.moveEntry records inverse and UiPerfReviewFixesTest round-trips moves. Edge scroll loop and retained highlight in code, no actual drag trace.|
|PTR|—|—|03 04|—|Pointer shape, gestures and complete tooltip behavior unverified even with T/F hover and secondary click.|
|APPEAR|04 09 10|—|03 05 11|—|Ratios above, familiar icon pairs, distinct tonal controls. Light contrast request only, motion settings and intermediate loading frames unobserved.|
|TYPE|02 03 05 07 08|—|06|—|System Regular/Medium/SemiBold, 16/24 body, 14/21 support, 12/18 annotations, 200% reflow. Short initials, typographic quotes, apostrophes and time ranges. Show notes too short for three typical full lines.|
|COPY|01 02 03 04|—|—|05|Consistent domain nouns, actionable sync and duplicate messages, empty-state routes, short action labels. No generated content.|
|AX|01 02 05|—|04|—|Tree and platform assertions above, check, bar, words and time supplement tint, playback state has visible transport. Live assistive switch/voice operation untested.|
|START|02 03 04 05 06|—|01|07|Hide and Settings → Getting started with stored reopen path. Download request in AndroidDownloads and reason in IncomingContent/strings. Local start works, no account creation. Cold-start time unknown.|
|EDIT|—|—|02 05|—|Field Ctrl+A alone cannot establish clipboard, deletion and useful URL representations.|
|WIN|03|—|—|—|Measured rotation, freeform or posture transitions above, according to target.|
|TOOL|06|—|—|—|Contextual and IME-driven chrome returns on Back, selection exit and resize.|
|SIDE|—|—|—|03 04|Phone has no persistent list-detail navigation pane. See T/F differences below.|
|SET|01|—|—|—|App preferences in Settings, subscription settings on Podcast, queue behavior in Playlist settings.|
|RESP|—|—|01 02|—|No input-to-frame, working-state percentile or typing/drag trace.|
|FOOT|—|—|02|—|No representative long-list hitch trace or release footprint.|

T and F change **SIDE-04 to pass** for selected parent, leading marker and checked semantics while detail is visible (#412/427/652/667, #542). **SIDE-03 is N/O** on both. Re-expanding or Back restores the list, but an independent keyboard path was not exercised. P landscape player regions are not navigation sidebars. No other verdict changes.

|Target|Pass|Fail|N/O|N/A|Observed / applicable|Coverage|
|---|---:|---:|---:|---:|---:|---:|
|Phone|48|1|26|6|49/75|65.3%|
|Tablet|49|1|27|4|50/77|64.9%|
|Foldable|49|1|27|4|50/77|64.9%|

### Android fit, side by side

I compared the local published Android images directly. The examples are dated references, with no same-release Google phone capture in the supplied set. I did not convert their unlabeled raster measurements to dp. Sol's BuzzKill 01 description measures 5.20:1. Its picker tells the consequence beside each choice. Compare PodList #43/#751, which does so for a duplicate, with #757, which says how many Entries but leaves automatic playback implicit. Niagara 02 keeps a roughly 140 px rhythm and constant icon-to-label edge (Sol). PodList #41 needs taller variable rows for dates and two actions, but maintains the title edge. No imported chrome stood out.

On tablet, Calendar 02 (May 2024) uses most of the width for the primary week alongside a compact month. Solid Explorer 02 keeps options attached to their source. PodList #268 preserves useful context and bounds the detail, but its 592 dp column leaves wide margins even for queue titles. On Fold, Calendar 01 (October 2025) puts nearly equal month and detail regions together. PodList #504 spends more space on the detail and keeps the source visibly selected. Physical separation needs the R evidence above. The main break from an Android user's expectations is the keyboard route that reveals a text field yet leaves it inactive.

|Signal|Phone|Tablet|Foldable|Evidence and limits|
|---|---|---|---|---|
|L1 Navigation|Native|Native|Native|S/R #172–174, 410–412, 650–652. Three peer roots, top-bar actions, Up in detail, rail or bar by space.|
|L2 Visual language|Adapted|Adapted|Adapted|S #0/28, 238/266, 474/502. M3 sheets, tonal choices and paired line/filled symbols around custom queue markers and art.|
|L3 Density, type, frame|Adapted|Adapted|Adapted|R/C F1 and F2 buttons 48 dp, 12 sp minimum text role, 200% reflow, IME and system clearance. Slider layout explicitly ≥48 dp with smaller reported semantics, physical edge N/O.|
|L4 Window use|—|Native|Adapted|S/R #412, 429, 462, 652, 669, 708. Two-pane to single, 560 dp T field cap, sheet option width 608 dp on T/F, F reallocates columns for large text.|
|L5 Hinge|—|—|Adapted|R/C #536–537, 542–543, 699–700. Actual book and tabletop geometry plus separating-feature assertions.|
|B1 System navigation|Native|Native|Native|R/C Add and Sleep dismissal, F5 return, Back clears selection, phone IME first. Manifest enables predictive Back, AdaptiveFrame uses task history and EpisodeSwipe protects system edges. Gesture animation not recorded.|
|B2 Preferences and access|Adapted|Adapted|Adapted|R/C F10 settings, focus, contrast, large type and named controls, resource strings, System default/light/dark. No spoken run or locale switch.|
|B3 Surfaces and lifecycle|Native|Native|Native|R F9 process death, C Sharing uses ACTION_SEND chooser, AndroidDownloads creates download channel and requests notifications when needed, media service in manifest. External UI and widgets not exercised.|
|B4 Input parity|—|Foreign|Foreign|R #308–309/548–549, feedback and fallback. Good right-click, hover, reverse traversal and Ctrl+A/P/Z. Explicit Ctrl+F loses keyboard entry on both, a material exception for keyboard users. No attachment test.|
|B5 Windowing and transfer|—|Adapted|Adapted|R #299–305, 461–463, 535–545, 594–595. T genuine freeform, F real window changes with continuity. C internal reorder, share and incoming feed/OPML handling. F desktop window, external drop and caption overlap N/O.|
|B6 Connected displays|—|N/O|N/O|No external display transfer.|
|B7 Fold continuity|—|—|Adapted|R same advancing Episode, Podcast and Weekend survive. Nonzero scroll across a fold unproved.|
|B8 Outer and inner|—|—|Native|R #538, 544, 594, 706–713. Full compact navigation and scaled text on cover, context restored within dual-pane layout inside.|

## Scores

Bands follow the local rubric. 7.0–8.9 is Strong, 9.0–10 Exemplary, 5.0–6.9 Competent. For each target **KEY-04 major** caps Interaction & feedback at 6.9, with no blocker or other checklist cap. Its effect on Android keyboard parity is reflected in Behaves without applying a second numerical cap to Platform fit. Stability is shown in light / dark / light 200% order. The lowest stability band sets a polish ceiling of 8.9 on each device. Evidence limits apply throughout. Unobserved checks neither pass nor impose caps.

### Android phone

|Category|Score|Evidence and anchor|Principle|
|---|---:|---|---|
|Typography|8.4|#41/42 and #156 keep title, count and metadata distinct even when they wrap. Guide at 200% becomes a long introductory read.|craft|
|Hierarchy|8.3|#30 current stripe and #34 central transport win quickly. Art alone makes two MH Episodes harder to tell apart.|hierarchy|
|Spacing & density|8.0|#174 fits four Entries and persistent transport. #150 fits two whole rows, with a large upper action tier.|content-first|
|Color & contrast|8.7|#28/0 restrained support text passes comfortably. Focus survives dark, but selected and focused states still share blue.|color-restraint|
|Iconography|8.1|Paired destinations and 15/30 arrows are direct. Queue, Add and switch rely on small variations of the list motif.|discoverable-commands|
|Consistency & polish|8.2|Stability **8.6 / 8.5 / 8.2**. #174–176, 79–83, 150–154 stay fixed. Recovery command changes edge in #124–125, large guide takes the first viewport.|stability|
|Clarity|7.8|#120 names the duplicate and #221 teaches recovery. #757 does not say choosing starts playback, #225 delays the direct action.|plain-language|
|Platform fit|8.5|Looks 8.6, Behaves 8.4 → 25.4/3. Clear bars, adaptive landscape and correct Back sequence. Search shortcut is the conspicuous exception.|conventions|
|Interaction & feedback|6.9|Uncapped 8.1 for retained drafts, visible Undo and sync retry. #771–772 miss initial focus, major cap applies.|keyboard-efficiency|
|**Overall**|**8.0**|Strong for repeated listening, less immediate on first local use. Interaction limits the ceiling to 6.9 + 2 = 8.9. It does not force this score lower.|user-control|

### Android tablet

|Category|Score|Evidence and anchor|Principle|
|---|---:|---|---|
|Typography|8.5|#268 keeps long Entry labels together and #388 preserves the hierarchy at double scale. Repeated secondary labels still compete with the title.|craft|
|Hierarchy|8.4|Directory selection and current Entry have distinguishable weights. #268 repeats Default and active status across two adjacent regions.|hierarchy|
|Spacing & density|8.1|#443–446 give transport and queue real working space. #412 leaves 284 px beyond the detail on the right and a sparse lower directory.|content-first|
|Color & contrast|8.7|#240/268 separate selection, playback and headings without depending on hue. Quiet gray surfaces are close in tone, with markers doing most of the work.|accessibility|
|Iconography|8.2|#308 gives precise hover feedback. Queue-related symbols still need context, especially against open space in the mini strip.|discoverable-commands|
|Consistency & polish|8.5|Stability **8.7 / 8.6 / 8.5**. #412–414, 319–323, 388–392 and #446 preserve transport. Redo appears over Settings in #730.|stability|
|Clarity|8.0|Parallel context helps identify selection. #779 gives counts but omits playback consequence, and the toolbar history scope is implicit.|plain-language|
|Platform fit|8.4|Looks 8.8, Behaves 8.2 → 25.2/3. #462 genuine compact task and right-click support are strong. B4 affects a likely input mode.|conventions|
|Interaction & feedback|6.9|Uncapped 8.2 for F9, stable F10 validation and contextual actions. #789–790 miss initial keyboard focus, major cap applies.|keyboard-efficiency|
|**Overall**|**8.2**|Strong simultaneous browsing and transport, with an avoidable interruption when moving from listening to keyboard search. Interaction sets an 8.9 ceiling.|user-control|

### Android foldable

|Category|Score|Evidence and anchor|Principle|
|---|---:|---|---|
|Typography|8.2|#634 and #708 keep enlarged titles readable and retain tab meaning. Tight rail labels and more metadata wraps slow scanning.|craft|
|Hierarchy|8.5|#536–537 keep art and primary action on opposite sides. Tabletop #699 has two strong headings and only a shallow lower list.|hierarchy|
|Spacing & density|8.0|#504 balances 328 dp directory and narrower queue. #634 benefits from 288 dp directory but fits little detail, #700 has partial rows at both edges.|adaptability|
|Color & contrast|8.7|#474/502 and #611–613 retain quiet surfaces, legible focus and strong text. Similar MH art is a recognition limit even with adequate contrast.|color-restraint|
|Iconography|8.1|#708 stacks the 48 dp row actions. Compact cover and nested queue still use similar list symbols.|discoverable-commands|
|Consistency & polish|8.3|Stability **8.7 / 8.5 / 8.3**. #652–654, 559–563 and 628–632 hold. At #620→623→626 a deliberate layout change costs reacquisition. #724 has the same history scope issue as tablet.|stability|
|Clarity|7.9|Current Entry survives the fold and cover Search correctly reports no match. Same-show artwork and unexplained start on switch at #736–738 reduce certainty.|plain-language|
|Platform fit|8.6|Looks 8.9, Behaves 8.4 → 25.7/3. Book and tabletop use the seam productively, cover works independently. Keyboard parity falls short.|conventions|
|Interaction & feedback|6.9|Uncapped 8.3 for F6/F9 and uninterrupted recorded playback across five states. #749–750 miss initial focus, major cap applies.|keyboard-efficiency|
|**Overall**|**8.2**|Strong continuity makes the second display useful. Keyboard handoff and lower-pane density limit speed. Interaction sets an 8.9 ceiling.|adaptability|

## Next step

Ranked by severity, then task frequency. Only the first finding is a demonstrated checklist failure. The others are design opportunities within the owner's constraints.

1. **Major · all targets · KEY-04, keyboard-efficiency.** In `fallback/{phone,tablet,fold}/5-ctrl-f.png` and `6-search-list.png` with matching XML, zero of three new Search fields has focus at either sample, versus three of three at editing/10. Carry an explicit keyboard search request through player collapse and consume it only when the visible field takes focus. Keep passive restoration separate so Entries and playlist switching do not reopen the IME. Compare each old strip with Ctrl+F followed immediately by one character, then Back, Entries and switch. Require one focused editor, the character in its query, no extra tap, no stolen focus on passive return. This is the **highest-impact tablet change** because pointing and typing currently give different starts to the same task.
2. **High-value clarity improvement · all targets · user-control.** `fallback/*/9-player → 11-switch → 12-switched → 13-confirm` goes from Play on paused 2/5 to Pause and advancing 1/3. Both choices show counts and neither mentions playback. The picker models a destination while the action also plays. Add a short “Switch and play” heading or action hint and align the accessible action name. Compare the two menus at 200% with both names and counts still readable. Preserve the existing switch behavior. Keep the Episode date and fraction because the two MH Episodes share artwork.
3. **Phone priority for newcomers · content-first.** `phone/probes/20a-guide-large.png` versus `20c-hide-large.png` goes from no visible direct Add to a 545×140 px target. The numbered introduction precedes its first useful action. Place the existing Add podcasts action directly after step one, retaining Hide and the remaining guidance. Side by side at 200%, a fresh listener should start Add without scrolling or dismissing instruction, and return via the same two Back steps. Avoid two adjacent copies of Add.
4. **Fold priority for sustained browsing · adaptability.** `fold/probes/05a-tabletop.png → 05b-tabletop.png` shows only three full Play targets below the seam and partial content after an 81 px scroll. A pinned two-line header and mini strip compete for the same lower half. Try collapsing only the count line once scrolling begins, keeping the title, active search access and row targets intact. Compare at the same anchor and font scale for more readable next-row content without shifting the touched row or crossing y1038. Ordinary scroll clipping itself is not a defect.
5. **Secondary polish · all targets · discoverable-commands.** In feedback/04b→04c and supplement/18–20, reversal leaves the bottom edge for the toolbar. On T/F the latter can be above Settings. Use an operation-specific label such as “Redo creating Outdoors” in the toolbar tooltip and spoken name. Compare after timeout and after visiting help for unambiguous scope without adding another active Undo.

Remaining gaps include complete keyboard traversal and assistive input, spoken names in actual TalkBack, physical hinge and gesture feel, pointer drag and external display transfer, a controlled late-result race, system permission and sharing UI, sustained scrolling, physical timing, release footprint and realistic media/network workloads. No implementation or new run was performed.
