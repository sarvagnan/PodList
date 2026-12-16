| Calibration image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings.png | 9.1 | 9.3 | 9.2 | 7.6 | 8.5 | 8.9 | 8.6 |
| BBEdit · 30-settings-menus-and-shortcuts.png | 7.7 | 7.4 | 7.8 | 6.6 | 5.9 | 7.0 | 7.2 |

I graded these first. Things makes a project readable through repeated heading intervals and subordinate metadata. Trial and auxiliary marks are faint. BBEdit keeps a remarkable number of commands scannable. Mixed icon detail, shortened rows and faint shortcut hints cost it precision.

# PodList for Android · Independent audit · 15 December 2026

## Frame

- **Task** Find an Episode in Views or Library, place it in a Playlist, play it and return to the same work after an interruption.
- **Targets** Pixel 7 phone (P), Pixel Tablet (T), Pixel 9 Pro Fold (F), graded separately.
- **Era** Current Android build, 0.1.0 debug, base f98800b0, compile 37.2, target 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0. API 37 APKsim for settled light and dark at 100%. API 36 Android 16 Google APIs x86_64 SwiftShader for system edges and behavior, English, light and dark at 100%, light at 200%, separate light contrast request. No evidence of other accessibility overrides. Expressive styling is optional.
- **Posture** Transient foreground control of background listening, with longer sessions arranging a queue. Reserve space for the next action and keep the list easy to rescan.
- **Audience** Perpetual intermediate, also a newcomer learning the difference between a saved filter and a queue.
- **Nearest exemplar** Things for calm, reversible personal organization. BBEdit for keeping work through interruption and exposing less frequent commands.
- **Character** Owner-fixed Views, Playlists and Library with independent paths, the term View, PodList blue (#2B50C8 seed), artwork-led players without visible show or Episode names. A fifth signature is the thin leading mark and explicit Current Entry in the queue. Keep all five.

The strongest evidence is recovery. All three restored a typed name after the process disappeared, rejected a duplicate in place, then correctly reversed and restored the new Playlist. The weakest part of listening is knowing exactly what will resume. Several Episodes share the same artwork, and the same paused Entry acquired a different total duration between tours.

## Flows

### Scope and reproducibility

I used UI_Guidelines at 05ce726 and the frozen Android design, implementation and assertions. All evidence paths below start at `podlist-grading/android-25/`. Kotlin references are under `frozen/apps/android/app/src/main/kotlin/app/podlist/` unless indicated. The owner baseline is `frozen/docs/design/android.md`. I checked the source manifest and the five evidence manifests and their files. APK identity from the brief is d01aa922089a62e5a4de2709996e01a0015af0ef7e526fcef6cec5005a4e1ce7. Silent fictional media and local replay limit the findings to the UI.

**681/681 indexed PNGs inspected** in labeled strips/contact sheets with enlarged individual views and original-pixel samples for measurements. Zero indexed states assessed by tree alone. I also inspected one unscored repeat, `control/player/02-f4-02-expanded.png`, for 682 images total. The other 43 repeat frames are outside this audit. I checked all indexed companion trees. A sheet overview is useful for comparing layouts, but cannot prove every word is legible. Measurements below use the originals.

| Device | APKsim visual + diagnostic | Emulator platform / fallback / reference / control | Indexed total | Actual window samples |
|---|---:|---:|---:|---|
| P | 53 + 6 | 91 / 15 / 10 / 48 | 223 | 1080×2400 at 420 dpi, 411×914 dp, rotated 2400×1080 |
| T | 59 + 0 | 95 / 0 / 12 / 59 | 225 | 2560×1600 at 320 dpi, 1280×800 dp, portrait 800×1280 dp, freeform 388×690 dp |
| F | 59 + 0 | 103 / 0 / 12 / 59 | 233 | 2076×2152 at 390 dpi, 852×883 dp, tabletop 2152×2076, cover 1080×2424 or 443×994 dp |

**Image key.** These are the inspected PNGs, identified compactly by directory and unique filename prefix in `inventory.tsv`. Ranges include both ends. Plain numbers mean the prefix followed by a hyphen. Use each of phone, tablet and fold for D. The same stem identifies the XML or JSON.

| Directory | Frames |
|---|---|
| sim/D/setup | 01-welcome, 02-server, 03-first |
| sim/D/light and sim/D/dark | 00, 10–20, 30–38, 40–44, 50–51, including 11-queue, 15-expanded, 16-sleep, 18-entries, 32-episode, 36-add, 41-view, 42-add and 50-settings |
| D/setup and D/light | setup 01–03. Light 00, 10–13, 12b, 15–23, 20b, 30–38, 40–44, 50–51 |
| D/player, D/dark and D/large | Each has 01–07 plus 05a-switch-choices and 05b-switch-dismissed. Dark and large add 10, 12–15, 20–28, 30–33. Phone dark adds 21a and 21b |
| D/behaviour | P 00–10. T adds 11-hover and 11-right. F uses 00–02, 03-0 through 03-3, 05–06, 07-0 through 07-3, 09–10, 11-hover and 11-right |
| D/editing | 00, 02–07, 10–15, 20–26 |
| D/probes | 00–10 and 20–24. T and F add 11–12. F adds 01b, 01c, 05a-tabletop and 05b-tabletop-scrolled |
| D/lifecycle and D/feedback | Lifecycle 00–03. Feedback 00–11 plus 04b-undo-settled |

**Reconciliation.** I checked all 93 named rectangles in `comparison.tsv` against label and bounds in the two trees. None missing. Four exceed 2 dp, all in P light player. In sim/phone/light/15 versus phone/player/02, Collapse starts at y211 versus 148 (24 dp difference), Position, Play and Sleep differ by 17 px (6.48 dp). The remaining P anchors differ by at most 0.381 dp, T by 0 and F by 0.410. I excluded all six P light simulated player diagnostics and used the complete emulator light/13,15–19 and player/01–07 including both 05 variants for that flow. No other discrepancy required substitution. Sim appearance Undo, clock and elapsed changes are expected. No double scoring. Simulated bars and flat hinge geometry carry no system credit.

**Method.** S denotes visible pixels, R a recorded emulator interaction with its input/output or test, B the exposed tree or manifest, C frozen code. I read each profile’s run-info.txt, tests.txt and action logs with input/{tour,capture,cap,connect,matrix,extras,probes,lifecycle,feedback}.py. The strips above and tables below supply the measurement record. Within a comparison I stayed on one runtime. R geometry below concerns transitions, even when S for the settled design comes from sim. Coordinates are physical pixels, top-left origin. Divide by 2.625, 2 or 2.4375 for P/T/F. I compared matching named fields, headings, nav and actions with a 2 dp tolerance. XML follows the PNG. A moving clock may advance between them.

No timed trials, refresh records, controlled delayed completion or continuous animations. Deliberate route, IME, selection and size changes are expected. A still pair cannot establish the 500 ms boundary for a late change. FLOW judgments cover the recorded steps only. No proven unprompted core displacement, lost keystroke or occluded required answer. No p75 estimate. Dark and enlarged tours cover fewer tasks.

### Task strips and measurements

| Flow and images | What actually happened |
|---|---|
| Setup 01→02→03 and probes/20–24 | Local start is first. Server address has an HTTPS example and explains the network and separate Libraries. Replay opens populated Views with a paused Market Hours Entry. The separate cleared profile starts with Getting started, an empty Library, Add podcasts, Back, then Default and Trash. The guide teaches Play next/last and can be hidden. |
| F1 · light/10–12b,20–23 and dark,large/10,12–15 | Default has four Entries. Play from here changes Current from the container Episode to The quiet edge of the solar system. Pause precedes expansion. Entry actions exposes Add, Remove, Move up/down. Later tours already show the queue at 10. Playback changes the transport, then pauses. No evidence of an actual reorder. |
| F2 · light/30–38, dark,large/20–28 | Deep Field → Episode → Download / Share Episode menu → Back → podcast → Add → dismiss → directory. Five Episodes. Play now dominates detail, with Add, Mark Played, Star and Download nearby. The two Download routes reach the same command. On P dark/21 Search Episodes already has focus, with no software keyboard. Only the deliberate 21a tap opens it. 21b clears the keyboard, 22 opens the Episode. matrix.log agrees. T/F arrivals also have no IME. |
| F3 · light/40–44, sim dark/40–44, emulator dark,large/30–33 | Under 30 minutes explains the rule, order and six results. Add opens the same radio choices and Play next/Play last as F2. Back restores list and Views. The emulator dark and large trips go to Settings without that F3 Add step. No Playlist insertion demonstrated. |
| F4 · player, dark, large/01–07 | Paused mini → expanded → Sleep with 30 minutes, End of Episode and Start timer → Back → Entries → Switch Playlist. All three show Commute (3) and Workshop (2) at 05a and Default again after dismissal at 05b. Back returns to player then mini. No evidence of selecting a different Playlist or starting the timer. |
| Settings · light/50–51, editing/00,02–07 | Global Playback settings explain overrides. Listening stats exposes periods and About buttons. Back restores Settings then Views. New View shows the kept-draft explanation, condition rows and 15 matches with a commit footer. No saved View demonstrated. |
| F5 · editing/10–15 | Search the Library, 15 results → “quiet”, one result → detail → same query and result → Views. Field focused while typing, unfocused on return. No empty-query history implied. |
| F6 · editing/20–26 | New Playlist retains “Weekend” through rotation or cover and back. On the short P landscape the editor drops chrome, with Name [601,85,1137,326] and Create [1576,143,1935,269] beside it above the keyboard. T portrait Name [320,208,1440,390], F closed [39,347,1041,570]. The after-kill readings in extra.log still show 4744 / 4996 / 5025. Only a warm return is established. |
| F7 · probes/00–05 | Long press the first Episode → “1 selected” → Ctrl+A → “5 selected” with checks and contextual actions → Back clears selection. Count origin stays [148,183] / [1316,84] / [1191,179]. No batch edit performed. |
| F8 · probes/06–10 | Default Entries → empty History with Show Entries → Listening Timeline explaining preview and cancellation → Entries with the same current Episode. No Rewind applied. Window and cover follow below. |
| F9 · lifecycle/00–03 | On each fresh local profile “Outdoors”, the editor, focused Name and keyboard return. lifecycle.log records before Home and before kill as the same PID, then none, then a different PID. P 11607→none→11837, T 11916→none→12126, F 13654→none→13870. This demonstrates process recovery for this draft only. |

| R anchors · x,y unless indicated | P | T | F |
|---|---|---|---|
| F1 first Play from here y · light/11→12→12b | 580→623→623 | 369→394→394 | 547→587→587 |
| F1 same button y · dark/14→15, large/14→15 | 623→623, 1064→1064 | 394→394, 594→594 | 587→587, 997→997 |
| F3 first Play now · light/41→43 unchanged | 912,539 | 2260,339 | 1920,511 |
| F4 Collapse / Play y · 02→04→06 unchanged, light then dark then large | 148/1434, 210/1451, 246/1417 | 104/713, 104/713, 104/716 | 204/1007, 204/1007, 204/1416 |
| F4 Switch Playlist · 05→05b unchanged, dark then large | 596,394 → same, 42,548 → same | 1226,244 → same, 1518,243 → same | 965,375 → same, 1328,374 → same |
| F5 field · editing/10,11,12,14 unchanged | 42,346 | 1236,208 | 1093,331 |
| F5 heading, also F9 New Playlist title before/after restart | 148,183 | 1316,84 | 1191,179 |
| F6 Name at 23,25,26 and F9 at 02,03 | 42,346 | 1236,208 | 1093,331 |

F1 first-row movement is 16.4 / 12.5 / 16.4 dp. The explicitly chosen row gains the current label and a progress track, while the Entries label stays at y442 / 281 / 419. The next pause holds. This is a genuine change of row geometry with an explicit selection, distinct from a later first tick. Its timing is unknown. The frozen first-progress assertion compares an already-current row at zero and positive progress. It cannot settle the instant of changing rows.


### F10 · follow the command, focus and pixels separately

| feedback strip | Result on P, T and F |
|---|---|
| 00-restored → 01-duplicate → 02-corrected | Name holds Outdoors → Default → Outdoors. Ctrl+A stays in the field. Create enabled → disabled → enabled. Inline “There’s already a Playlist called “Default”.” in red disappears on correction. Name stays focused, with a reserved validation line. |
| 03-enter | Enter alone commits once. Outdoors detail has 0 Entries, No current Entry, Switch Playlist and Find Episodes. “Created Playlist “Outdoors”” offers Undo. Default stays active. |
| 04-undo → 04b-undo-settled | Ctrl+Z leaves Default and Trash (1 Playlist). P returns to directory. T and F clear the removed detail and prompt “Choose a Playlist to see its Entries and History”. At **both** samples on **all three** displays the inverse is Redo only. No competing stale Undo. The intervening pause in feedback.py is two seconds. |
| 05-redo → 06-normal | Ctrl+Shift+Z returns to Outdoors, Trash 0 on wide layouts. “Restored Playlist “Outdoors”” with Undo, then toolbar “Undo: Created Playlist “Outdoors”” after the snackbar leaves. Same inverse, two successive placements. No duplicate object. |
| 07-contrast-requested → 08-normal-restored | System contrast null→1.0→original, with a rendered darkening and reversal below. Focus changes from Views to Back on T and F across 06→07. P retains Back. No text entry in progress. |
| 09-tab → 10-next → 11-reverse | All three go to Undo → Playlist settings → Undo, outlined with identifying help. On P the 03,04,04b,05,06 sequence was Back, New Playlist, New Playlist, Back, Back. On T and F it was Views throughout, while Playlists remained selected. This is keyboard focus, not a change of destination. |

| Fixed rectangles across steps | P | T | F |
|---|---|---|---|
| Name 00–02 | [42,346,1038,587] | [1236,208,2356,390] | [1093,331,2037,554] |
| Create Playlist 00–02 | [679,619,1038,745] | [2080,414,2356,510] | [1699,583,2037,700] |
| Undo or Redo 03,04,04b,05 | [865,1979,1017,2105] | [1852,1423,1968,1519] | [1735,1936,1876,2053] |
| Outdoors detail heading origin 03,05,06 | 148,183 | 1316,84 | 1191,179 |

The phone snackbar action ends 22 px before navigation y2127. T/F place it above the gesture area. Validation, snackbar expiry and toolbar inverse leave the measured heading and action anchors fixed. The material change on wide windows is that a keyboard user lands in the unrelated first rail item after working in the right pane. The focus outline and selected pill are distinct, and the user can still navigate.

### System frame, input and continuity

**Phone.** The lower edge of the clock and right-side symbols is sliced in the first series, including phone/setup/01,03, light/00,11,13 and player/01,02,07. In player/02 the right status ink stops at y73 with a hard edge at 74, versus y83 in dark/02 and the repeat. The original Collapse [933,148,1059,274] clears the visible ink. Repeat y210 and its reported 136 px inset at both endpoints are consistent with the later framing. The initial inset is unknown. PlayerPresentation.kt 133–146 sizes the expanded surface and applies status padding. An early system inset, system rendering or capture discrepancy remains possible. I score the visible initial finish once under L3 and leave attribution open. No proof of an obscured app control or a spontaneous 62 px jump within F4.

In behaviour/02→03→04 the phone rotates 0→1→0, shows Pause and advances 0:23→0:29→0:35. It uses a rail and side-by-side playback at landscape width, one podcast pane for the short height. Deep Field remains through 06→07→08 paused. Tab at 09→10 moves Back → Subscription settings. In large/10 the label shortens to Timeline with Listening Timeline in the tree. Stacked 126×126 px row actions survive. In large/31 only two complete action pairs fit before the mini player, compared with six at light/41.

**Tablet.** T behaviour/02–04 also rotates 0→1→0 with Pause, 0:23→0:29→0:36. At 800 dp portrait, 07 keeps the chosen podcast, a rail and one readable pane. Landscape restores both. In light/31 the 80 dp rail precedes a 412 dp directory ending at x984. The centered detail spans x1204–2388 (592 dp) and the text field x1236–2356 (560 dp). Good line limits, with 110 dp of empty separation on the directory side. At large/10 the rail grows to 110 dp and the queue still has space to pair the selected title and actions.

T probes/10→11-window-request→12-full actually enters freeform. probes.log reports mode=freeform, Rect(892,102–1668,1482), 320 dpi, w388dp h690dp. The screenshot shows Default, four Entries, 0:37, Back and bottom navigation within the window (nav y1322–1482). The full pair returns with the same content. No overlaid window buttons apparent. A desktop caption with its complete controls, split-screen drag-resize and external display transfer remain unverified.

**Foldable.** In F light/31 rail x0–195, directory x195–995 (328 dp), gap 59 px and detail x1054–2076. In large/31 the rail uses 268 px, the list x268–970 (288 dp), detail starts x1029. Both selection and the View rule stay visible. Large/02 stacks art over controls, keeping the final Episode and Entries actions visible. The flat default player uses two columns.

F behaviour/02→03-0 book→03-1 tabletop→03-2 closed→03-3 flat retains Pause and advances 0:24→0:36→1:01→1:12→1:30. Corresponding 06→07-0…3 keeps Deep Field paused. Rotation was 0,1,0,0 in the four transitions. matrix.log and probes.log record an initial tabletop rotation 3 warning, then verified rotation 1 before capture. Flat art x234–1097 contracts to x234–999 in book, seek begins x1093 across the x1038 seam. The book mini Play in 07-0 begins at x1077. Tabletop art y360–999 and seek starting y1237 clear y1038. Cover stacks playback and restores the bottom bar. Probes/10→11-closed→12-opened preserves Default, Current Entry and 1:32. Neither a physical hinge nor a real cover handoff was tested.

F probes/05 alone cannot show a successful scroll through a short list. In 05a-tabletop both columns now share x452–1895 above and below y1038. Search is an icon. In 05b-tabletop-scrolled the Deep Field title stays at y1081, Counting galaxies moves y1522→1354 (69 dp), A telescope made of ice appears, and the first title leaves the viewport. Lower content ends at y1822 above the mini at 1823. The upper list ends partway through Slow Build. This proves a lower-pane scroll. Reaching the last row and retaining a nonzero offset through another fold are N/O.

**Pointer.** T/F behaviour/09→10 focus Views → Playlists. At 11-hover the Play now button background changes from #FAF8FF to a state layer with #D8D7DE at [2260,697,2356,793] / [1920,927,2037,1044]. 11-right opens Play now, Add to a Playlist and Select Episode at the Episode, menu bounds [1497,704,1748,1024] / [1409,935,1713,1326]. These are separate pointer actions. No test of pointer shape, wheel, hardware attachment or full arrow traversal.

### Rendered contrast and accessibility

I sampled repeated solid interior foreground and adjacent background pixels from the original RGB PNGs, excluding antialiased edges, decoration and disabled controls. Ratios use linear sRGB relative luminance with the 0.05 offset. Thresholds are 4.5 for ordinary text, 3 for large text and necessary non-text detail. Ratios below are rounded after testing. No measured failures in these samples. This is a role sample, not a pixel guarantee over other artwork or untested states.

| Role and actual frame | Light foreground/background and ratio | Dark foreground/background and ratio |
|---|---|---|
| sim/D/{light,dark}/41, first result title and Play now glyph | #1B1B21 on #FAF8FF 16.27 | #E4E1E9 on #121318 14.35 |
| Same Market Hours metadata | #46464F on #FAF8FF 8.86 | #C7C5D0 on #121318 10.89 |
| sim/D/{light,dark}/32 filled Play now text | #FFFFFF on #2B50C8 6.81 | #002781 on #B8C4FF 7.70 |
| sim/D/{light,dark}/11 Entries | #2B50C8 on #FAF8FF 6.46 | #B8C4FF on #121318 10.93 |
| T selected View edge, light/41 and dark/31 | #2B50C8 on #DFE1F9 5.28 | #B8C4FF on #434659 5.48 |
| P light/50 and dark/33 Volume boost off thumb inside track | #777680 on #E3E1EB 3.46 | #918F9A on #33343D 3.88 |
| P player/02 and dark/02 inactive seek track against player | #777680 on #F4F3FC 4.07 | #918F9A on #1A1B23 5.39 |
| P light/36 and dark/26 selected radio against sheet | #2B50C8 on #F4F3FC 6.18 | #B8C4FF on #1A1B23 10.11 |

F10 all three profiles, 06→07→08. No current Entry foreground #46464F→#1B1B21→#46464F on #FAF8FF gives **8.86→16.27→8.86**. Entries #2B50C8→#002781→#2B50C8 gives **6.46→12.40→6.46**. The test boxes for the first line start [42,443], [1236,281], [1093,419]. Duplicate error #BA1A1A on #FAF8FF 6.13. In 03, confirmation #F2F0FA and Undo #B8C4FF on #303038 give 11.60 and 7.71. High contrast dark and combined system preferences were not recorded.

**Tree census.** Counted occurrences across all 504 emulator trees for app.podlist with clickable, long-clickable, checkable, EditText or SeekBar semantics, including disabled controls. Count once per matching node, retaining repeated frames. Used own text, description or hint and inspected descendant labels for Compose groups. Inspected classes, enabled, selected, checked, focused, values and nested role nodes separately. A descendant string is a screening heuristic, not proof of speech output.

| P / T / F in order | P | T | F |
|---|---:|---:|---:|
| XML candidates / enabled | 2383 / 2374 | 3001 / 2986 | 3218 / 3202 |
| Enabled clickable / no name even within group | 2250 / 1 | 2860 / 0 | 3068 / 5 |
| Of these, clipped empty fragments / confirmed fully visible unnamed actions | 1 / 0 | 0 / 0 | 5 / 0 |
| Sim clickable nodes screened / empty, including diagnostic | 1144 / 0 | 1370 / 0 | 1372 / 0 |
| Enabled XML candidates with one dimension below 48 dp | 57 | 69 | 35 |
| Of those, clipped rows or buttons / seek / inner handle | 34 / 15 / 8 | 46 / 15 / 8 | 10 / 17 / 8 |

P editing/06 has a 29 px unnamed slice y1256–1285 after Mentions. F light/50, dark/33 and editing/02,04 have a 35 px slice y1864–1899 below Check feeds. F editing/10 [1054,1174,2076,1291] intersects its scrolling viewport through y1196, just 22 px. These merit a scroll-and-focus test, separate from a missing name on a whole button. The last pair at P light/31 is 112 px high at the viewport edge, versus 126 px for the complete pair. T light/31 has the analogous 67 versus 96 px.

The inner long-click Drag handle is 32 dp wide inside a 48 dp clickable parent (P player/03 x498–582 inside x477–603). Position exposes a named SeekBar and nested View at the same bounds. P player/02 is 116 px high, T 88, F 107, around 44 dp each. PlayerPresentation.kt 395–404 requests 48 dp and sets a time stateDescription. The XML omits the numeric range/value and cannot measure the effective hit area. **47 short seek bounds, zero independently established touch misses.** Test the outer 2 dp at both edges before changing the track.

In P light/36 the Default group has checked=true, with RadioButton child. P probes/03 has checked row groups with CheckBox children. The child alone understates the state. Volume boost exposes a checkable off group. Name is an EditText with its value and separate label. The mini artwork is a Button named with show and Episode, the Playlist button says “Default” and how many follow, the expanded artwork exposes identity and transport changes Play/Pause. Repeated Play now controls lack the Episode in their own short name, making isolated traversal less specific. No confirmed fully visible missing button names in this census. Full AX-01 remains open for range values, group announcements and custom actions.

### Implementation evidence and limits

- Each tests.txt records six passes. UiStabilityTest inspects merged/unmerged button semantics, size, independent focus, native accessibility nodes, tooltips and transport variants, and checks first-progress geometry. EditorComponents.kt 244–290 supplies a 2 dp focus outline, 4 dp selection mark and explicit 48 dp named button semantics. These tests do not measure slider hits. SheetFeedbackTest exercises the appearance sheet and Undo with background feedback queued, at its tested light/default scale.
- The 12 reports in checks/ total 94 passing tests, including 45 AdaptiveLayoutTest cases. I used the assertions for retained Episode selection across resize, no invented root selection, 328/288 dp directory and 592 dp detail limits, off-center hinge separation, enlarged tabs, short draft and switch choices. These are constructed layout tests. AdaptiveFrame.kt 137–178 measures the horizontal partition from window coordinates and delegates a separating vertical boundary to the adaptive scaffold. That explains the emulator geometry. It supplies no physical or performance evidence.
- SearchScreen.kt 31–73 updates the text independently, debounces query changes 150 ms, keys evaluation to query/revision/submit and runs evaluation on IO. Previous rows remain available while a new query is pending. A rapid tap could target the older result. No captured stale selection or measured typing lag. PodcastPageScreen.kt 57–65 separates focus from IME activation, 245–294 moves reads and index work off the UI thread. Stable list keys and cached filtering help but give no frame-time result.
- PlaylistSettingsScreen.kt 75–115 reserves validation space, gates a second submit, snapshots the draft and clears it only if unchanged. FormDraftState.kt and BrowsingState.kt separate saved work from transient focus and restore scroll by key/index. HistoryActions.kt serializes reversal, exposes the next inverse and shields field shortcuts. The domain EditHistory.kt keeps past/future stacks and groups typing. F10 verifies one edit in both directions. Multiple reversals, failures during persistence and competing sync writes remain unobserved.
- EntryDragging.kt 111–197 and PlaybackActions.kt 98–100 provide stable Entry identity, drag state, edge scrolling, accessible moves and menu equivalents. AppModel.kt 245–277 checks the move against current data in a transaction, records an inverse, reveals the result and reports stale or failed moves. SettingsScreen.kt accepts OPML drops and shows destination feedback. Actual cross-app transfer, threshold feel and sustained autoscroll are unverified.


## Cross-screen inventory

Across P/T/F unless indicated. “—” means none shown. Ordinary text is neutral, secondary help muted, linked/filled actions blue, secondary actions tonal, and a snackbar is bottom-centered charcoal with light text and a pale blue trailing action. On P it sits above navigation. Wide screens center it in the space beside the rail. “Top” in a paired layout refers to the relevant pane. Only sampled states are inventoried.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | Populated Views replaces form | — | — | — | — | — | Filled Start on this device, then Check and connect below address | Muted server benefit and HTTPS example below field |
| Local Views / Library | — | — | — | — | Inline No Subscriptions yet + tonal Add podcasts | — | Add podcasts below guide or empty message | Numbered Getting started above Views with Hide |
| Add podcasts | — | — | — | — | Inline name/feed prompt | — | Find podcasts at field end | Example Deep Field or feed URL beneath field |
| View / podcast / search | Inline result count above rows, green subscription check | — | — | — | — | — | Trailing Add and Play now, below text on narrow large-type rows | Rule and sort below count, Show podcast details near title, Save as a View below query |
| Episode / menu | — | — | — | — | — | — | Filled Play now below summary, overflow top end | Show notes, Playlist membership and Resume below actions |
| Add sheet | — | — | Playlist radio list, Active Playlist first | — | — | — | Tonal Play next and Play last at foot | Episode title above choices |
| Playlist / History / Timeline | Current or Now playing at row start, progress beneath | — | — | — | No History yet + Show Entries, No Entries + Find Episodes. Wide directory prompts to choose when unselected | — | Play from here at row end | Review Rewind explanation above moments |
| Mini / Now Playing | Play becomes Pause, time line below | — | — | — | — | — | Center tonal or filled transport | Named artwork in tree, Episode and Entries actions below seek |
| Sleep / switcher | — | — | Minutes or End of Episode, named Playlist choices with counts | — | — | — | Start timer below field, switch by menu row | Duration unit in persistent label |
| Settings / stats | Values inline, appearance change can show sim Undo | — | — | Snackbar for theme change | — | — | Edit setting row, About icons at end | Playback inheritance and feed interval explanation under heading/value |
| New View / Playlist | Match count in View footer | Red duplicate name below Name | — | — | — | — | Create trailing by Discard draft, adjacent on short P | View retention line under heading |
| Playlist after commit / reversal | Created, Undone, Restored snackbars | — | — | Undo → Redo → Undo in same slot, later toolbar inverse | Cleared detail or entry guidance | — | Find Episodes in empty detail, New Playlist at directory top | Active status stays with Default |

**Mismatches.** The first Entry at editing/20 shows 37:20 total. On probes/07 the same title, position and Playlist show 45:12. This changes the meaning of the track even though elapsed time is intact. The common defect is charged once below, with a small deduction in light stability. F10’s distinct transient and persistent inverse placements preserve one action at a time. “Restored” describes the outcome and “Undo: Created…” the original command. No inconsistent status color, overlapping answers or competing Undo was observed. The enlarged Timeline abbreviation, rail versus bar, modal Sleep versus pop-up switcher and hidden landscape chrome are deliberate adaptations.

## Checklist

The 81 unique core checks apply once per target. No separate Android checklist or generation feature. S/R/B/C refer to the evidence above. A pass covers the tested path or an explicit implementation contract. Unrecorded end-to-end behavior stays open. N/A is excluded from the denominator. No dependent failure exclusions.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 45 | 1 | 24 | 11 | 46/70 = 65.7% |
| Tablet | 47 | 1 | 24 | 9 | 48/72 = 66.7% |
| Foldable | 47 | 1 | 24 | 9 | 48/72 = 66.7% |

### Pass · shared

| IDs | Evidence and scope |
|---|---|
| FLOW-01, FLOW-02 | F1–F5 and F9–F10 measurements. Titles, input and controls hold over the measured returns. Typing keeps focus through validation and results. The rail focus concern is after submission. |
| FLOW-04, FLOW-06, FLOW-07 | F10 error and inverse clear bars. F2 sheets show both choices at 200%. F8 empty explanation and recovery replace content. F2/F3 action pairs and create controls keep their regions within each layout. |
| KEY-04, KEY-08 | New name and search tasks receive focus. F10 forward and reverse traverse adjacent commands visibly. MainActivity.kt 78–102 supplies the Android app shortcut group for Ctrl+A, Ctrl+Z and Ctrl+Shift+Z. Credit the platform reference via code. Panel display and full traversal untested. |
| DLG-01, DLG-02, DLG-03 | Ordinary edits use reversible feedback. IncomingContent.kt 30–46 and strings.xml give “Show download progress?” with a specific benefit, Continue and Not now. No launch demand. |
| DLG-07, DLG-09 | Back dismisses the observed single-layer Add, Sleep and anchored menu states without losing context. Appearance Done is covered by the sheet test. No triple cancel controls. |
| CTRL-03, CTRL-04 | Name, server and duration keep labels. Widths bounded. F10 reports the exact colliding name. EditorComponents.kt speed formatter and PlaybackActions.kt time formatting use locale. |
| CTRL-06, CTRL-07 | Episode, Entry and switch menus have coherent scope. Primary transport is exposed. Search the Library versus Search Episodes under Deep Field. No recent-search list shown. |
| LIST-02, LIST-06 | Contextual counts, Download Rule headings, checked Add target, underlined tabs and visible destination/parent states in F1–F3 and F7. |
| DATA-01, DATA-04, DATA-05 | F6, F9 and F10 plus EditHistory stacks. Preserved draft, standard undo/redo keys, visible removal and restored detail. Deeper stack behavior supported by code. |
| DRAG-01, DRAG-03 | Queue reorder and menu/accessibility alternatives share the same reversible transaction. C plus light/20 menu. No claim of a completed physical drop. |
| PTR-04 | ActionTooltip and focus labels on Undo and settings, device icon tests, persistent actions without hover. No truncated field value in these samples. |
| APPEAR-04, APPEAR-09, APPEAR-10 | Pixel table, filled active symbols, distinct 15/30 direction, check marks, tonal and filled actions. No decorative motion apparent in recorded states. |
| TYPE-02, TYPE-03, TYPE-05 | MainActivity.kt 191–207 system Regular/Medium/Semibold, titles 17/24, metadata 14/21, annotations 12/18 sp. Multi-line 200% names, tabs and placement choices stay readable. |
| TYPE-07, TYPE-08 | Normal case, short art initials, underlined links in ShowNotes.kt, curly name quotes and apostrophes, en dash in Timeline ranges. |
| COPY-01, COPY-02, COPY-03, COPY-04 | Play from here, Move down and Find Episodes identify outcomes. Duplicate feedback names the conflict next to the editable value. History teaches the next move. Consistent domain nouns and action tooltips. |
| AX-02, AX-05 | Checked shapes, counts, Current Entry text, elapsed values and explicit error all supplement color. Playback starts on request and is stoppable. App status has visual equivalents. Publisher transcripts are outside this fixture. |
| START-02, START-03 | probes/20–22 guide explains the task with examples. GettingStarted hide persists to the database and Settings can reopen it through AppModel.showGettingStarted. |
| START-04, START-05, START-06 | Standalone works without an account. AndroidDownloads.kt 118 triggers the contextual notification explanation in IncomingContent.kt. It explains seeing progress and stopping a download. The capture helper pre-grants POST_NOTIFICATIONS on clear. Permission timing and copy receive code credit only. |
| WIN-03, SET-01 | F6 and behaviour reflow keep essential work available. T freeform and F cover provide extra evidence. Global options, Subscription overrides and Playlist settings have different, appropriate scopes. |

**Additional passes on T and F only** — FLOW-05 and SIDE-04. In feedback/03 both app-bar headings start at y84 T and y179 F. Adjacent source selection shows a filled row with a leading bar. It follows Outdoors, clears on 04 and returns on 05. In F tabletop the aligned stacked regions deliberately split at the fold.

**Fail · minor, all three** — APPEAR-11. Conflicting duration status across the restored queue, editing/20 versus probes/07, detailed in finding 1. The comparison is across recorded states. There is no evidence of a mid-animation flash. No major or blocker established.

**N/O · all three (24)** — FLOW-03, KEY-01, KEY-06, KEY-07, DLG-04, CTRL-05, CTRL-08, LIST-05, LIST-07, DATA-06, DRAG-05, DRAG-06, PTR-03, APPEAR-03, APPEAR-05, TYPE-06, AX-01, AX-04, START-01, EDIT-02, EDIT-05, RESP-01, RESP-02, FOOT-02.

**N/A · all three (9)** — DLG-05 (no unexpected destructive default in the scoped decision surfaces), CTRL-02 (no checkbox tree), LIST-01, LIST-03, LIST-04 (feeds without sortable table columns), COPY-05 (no generated content), START-07 (no account creation), TOOL-06 and SIDE-03 (no manually hidden toolbar or sidebar). **P also N/A** — FLOW-05 and SIDE-04, no simultaneous directory/detail peers on this phone.

Additional limits include Esc, pressed frames, operation cancellation, persistent disclosures, keyboard list movement, relaunch at a nonzero list offset, reduced motion, a three-full-line prose sample, startup latency, clipboard formats, physical accessibility input, actual scrolling hitches and release footprint. Share intent support is separate from clipboard evidence.

## Android comparison and signals

**Side by side before scoring.** I used the local published Android images and their linked grades. These are task and density comparisons, not an API-matched Google podcast reference. No imported iOS navigation, desktop menu strip or web styling stands out. The conspicuous departures are the identity burden on artwork, the spatial distance between the tablet’s source and detail, and wide keyboard focus returning to an unrelated rail item.

- **Phone** Niagara 02-home-plum keeps one fast vertical scan line. PodList’s 17 sp titles and 14 sp metadata need variable height but keep trailing actions aligned at default scale. BuzzKill 01-pick-action-top explains consequences within each choice. PodList’s Add sheet is shorter and uses concrete placement verbs, though the mini queue icon needs more interpretation. Toned backgrounds avoid variable wallpaper contrast.
- **Tablet** Google Calendar 02-week-with-month-pane gives roughly 69% to the primary view. PodList preserves both contexts too, with a bounded reading measure but extra distance between them. Solid Explorer 01-selection-context-menu uses check, fill and count together. F7 matches that hierarchy while keeping row typography quiet. An unrelated outlined Views item competes with the filled Playlists destination in F10.
- **Foldable** Google Calendar 01-month-with-event-detail keeps a useful near-even split on the open screen. PodList uses a more explicit source marker, shrinks the list to protect larger Episode type, then changes the pane axis at the seam. Repeated rule copy takes two blocks at large/31. Compact symbols and blue remain consistent through the switch to a bar.

| Signal | P | T | F | Evidence and depth |
|---|---|---|---|---|
| L1 navigation | Native | Native | Native | S/R. Three labeled peers, inner Up, context actions at top. Rail on wide/short windows as space permits, compact bar on freeform and cover. |
| L2 visual language | Adapted | Adapted | Adapted | S/C. Material tonal roles, paired symbols and shaped transports share a coherent blue system. Custom mini hierarchy and selection strokes preserve Android grammar. |
| L3 density, type and frame | Adapted | Adapted | Adapted | S/B/R. 12 sp minimum sampled text role, full 48 dp buttons, wrapping at 200%. P initial status cut lowers confidence in finish. Slider bounds caveat on each, no proven blocked command. |
| B1 navigation | Native | Native | Native | R/C. System Back unwinds menu, sheet, player page and detail separately, clears selection and dismisses IME. Manifest opts into invoked Back. Predictive preview and cancellation feel N/O. |
| B2 preferences and access | Adapted | Adapted | Adapted | S/B/R/C. System, light, dark, scaled text, actual contrast reversal, named independent controls. Locale-aware formatting, English observed only. Full TalkBack and non-English rendering N/O. |
| B3 surfaces and lifecycle | Native | Native | Native | R/B/C. F9 process restoration. Sharing.kt ACTION_SEND chooser, download channel, at-use permission, manifest shortcuts. Only Share Episode menu entry exercised, no system delivery claim. |
| L4 window use | — | Native | Native | S/R. T 592 dp bounded detail, F 328→288 dp list, bounded inputs and sheets. Both show active source and detail where appropriate. |
| B4 input parity | — | Adapted | Adapted | R/B. Focus, selection shortcut, undo/redo, pointer highlight and secondary menu work. Post-submit rail detour. Keyboard attachment N/O. No canvas calling for pen or zoom. |
| B5 windowing and transfer | — | Adapted | Adapted | R/C. T full→freeform→full. F size-class changes retain detail and draft. OPML drop path in code. F desktop windowing and actual transfers on either N/O. |
| B6 connected displays | — | N/O | N/O | No move to an external display. The cover tests B8. |
| L5 fold-aware layout | — | — | Adapted | S/R. Book margins and horizontal separation measured above. Independent lower list, artwork above tabletop transport. |
| B7 fold continuity | — | — | Native | R. Advancing player, podcast, Weekend draft and F8 current Entry survive. Exact scrolled position and physical transitions N/O. |
| B8 cover and inner | — | — | Native | R. 443 dp cover uses compact drill-in, stacked player and bottom bar. 852 dp inner regains the chosen pair. |

A dash in this table means outside the target’s signal set. Looks and Behaves are each holistic judgments of the observed signals. Behaves counts twice. No deductions solely for N/O.


## Scores

The tables use the Strong anchor (7.0–8.9) throughout. The controls serve the task deliberately, with specific remaining frictions. No Exemplary claim across untested states. Behavior is based on recorded interactions, trees and code with the limits above. Stability order is light 100% / dark 100% / light 200%. The lowest band caps Consistency & polish at 8.9 on each target. APPEAR-11 maps to Color & contrast but is minor, so it adds no numerical ceiling. No 4.9 blocker or 6.9 major cap applies. Overall is a separate judgment, bounded by the weakest category plus 2.0.

### Android phone

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.3 | 17/24 title versus 14/21 metadata, two-line Episode heading at 200%, long date/status strings wrap often | hierarchy |
| Hierarchy | 8.0 | Filled Play now wins against tonal mini Play. Current and next are easy to separate. DF alone identifies little | content-first |
| Spacing & density | 7.7 | Six normal View actions visible, two at 200%. Landscape field and actions fit in a very short strip | adaptability |
| Color & contrast | 8.5 | Dark metadata 10.89, error 6.13, switch thumb 3.46. Only selected states and appropriate actions get strong blue | color-restraint |
| Iconography | 7.8 | 15/30 arrows and filled destination symbols are unmistakable. Queue and Playlists are close cousins, and the art looks static | discoverable-commands |
| Consistency & polish | 7.8 | Stability **8.0 / 8.5 / 8.2**. Measured validation and player returns hold. Early system crop and duration discrepancy weaken finish | stability |
| Clarity | 7.5 | Helpful standalone route and placement verbs. Which Deep Field Episode is paused requires opening detail. History and Timeline need learning | plain-language |
| Platform fit | 8.3 | Looks 8.0, Behaves 8.5. (8.0 + 17.0) / 3. Strong Back and draft recovery, first status frame unresolved | conventions |
| Interaction & feedback | 8.4 | Field-specific recovery, stable inverse and IME behavior, first-row action moves on a new selection | forgiveness |
| **Overall** | **8.1** | Strong everyday listening and recovery. Fast identification limits the experience. Clarity 7.5 sets 9.5 ceiling, nonbinding | character |

### Android tablet

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.5 | Bounded detail and 560 dp text field, readable long names and scaled rail. Small metadata remains subordinate | hierarchy |
| Hierarchy | 8.2 | Source marker and detail title agree, even when an Episode is open. Wide post-submit focus competes with both | hierarchy |
| Spacing & density | 7.9 | Two useful panes and limited line length. 110 dp between source edge and detail, then extra space in an empty detail | content-first |
| Color & contrast | 8.6 | 5.28/5.48 selection stroke and strong primary contrast, discreet hover fill | accessibility |
| Iconography | 8.0 | Distinct pane commands and large horizontal transport. Similar pencil and queue commands rely on context | conventions |
| Consistency & polish | 8.1 | Stability **8.1 / 8.6 / 8.4**. Fixed inverse geometry, matching title tops, duration mismatch and rail focus change | stability |
| Clarity | 7.9 | Parent and detail remain legible together, named switch choices. Artwork loses Episode specificity even with room | plain-language |
| Platform fit | 8.5 | Looks 8.6, Behaves 8.5. (8.6 + 17.0) / 3. Actual desktop compact window and secondary menu preserve the task | adaptability |
| Interaction & feedback | 7.8 | Reliable keyboard reversal and bulk selection. Enter puts the next keyboard action on Views across the window | keyboard-efficiency |
| **Overall** | **8.3** | Strongest browsing workspace. Keyboard continuity limits fast repeated edits. Interaction 7.8 sets 9.8 ceiling, nonbinding | user-control |

### Android foldable

| Category | Score | Evidence | Principle |
|---|---:|---|---|
| Typography | 8.1 | Larger titles keep meaningful words, cover wraps well. Repeated rule and Entry state text consume several lines on enlarged inner display | accessibility |
| Hierarchy | 8.0 | Distinct selected source, fold-aware artwork then transport. Stacked tabletop leaves a partial source row immediately above the new heading | hierarchy |
| Spacing & density | 7.6 | 328→288 dp source protects detail. At tabletop only about 322 dp between seam and mini, and large/31 repeats the filter in adjacent panes | content-first |
| Color & contrast | 8.5 | Light-to-high-contrast shift verified, active rule has a leading stripe, blue carries across cover and inner | color-restraint |
| Iconography | 7.9 | Search icon buys room on tabletop, transport stays recognizable. Similar queue glyphs and artwork-only expansion take learning | discoverable-commands |
| Consistency & polish | 8.0 | Stability **8.0 / 8.5 / 8.1**. Same Playback controls on repeated returns and durable draft. Duration mismatch, wide focus detour | stability |
| Clarity | 7.7 | Cover keeps the selected task, header explains the short list. Same art ambiguity and repeated filter wording on the inner screen | plain-language |
| Platform fit | 8.6 | Looks 8.7, Behaves 8.6. (8.7 + 17.2) / 3. Real emulator posture changes move the controls to the useful half | adaptability |
| Interaction & feedback | 8.2 | Media elapsed advances across all poses, lower scroll works and Ctrl+A selects five. Keyboard focus detour remains on the inner rail | feedback |
| **Overall** | **8.2** | Very good continuity between listening and browsing. Constrained scanning is limiting. Spacing 7.6 sets 9.6 ceiling, nonbinding | character |

## Next step

### Ranked findings

1. **Minor failure · P/T/F · duration after reopening.** In D/editing/20-playlists versus D/probes/07-f8-01-entries, the same paused Entry goes from 0:37 / 37:20 to 0:37 / 45:12 on P and T, and 1:32 / 37:20 to 1:32 / 45:12 on F. That adds **7:52** to the denominator without moving the saved position. APPEAR-11, POLISH-06, feedback. The seed declares 2712 seconds. input/fixture.py serves one silent audio object for every Episode. PlaybackService.kt 229 prefers known media duration and PodListScreens.kt 585–586 falls back to the row duration when the live value is absent. The probe launcher force-stops before restoration. This explains how the two values can arise. It does not establish a production feed defect. First give the replay one matching duration and one deliberately mismatched case. For the mismatched case, retain the last measured total for the same media identity through reopen, invalidating on media replacement. Compare the same paused queue before and after, including the seek range. Guard against keeping an obsolete total for a changed enclosure.
2. **Minor observed finish issue · P · first status area.** phone/player/02-f4-02-expanded versus control/player/02-f4-02-expanded, plus setup/01-welcome. L3, craft. Right status ink loses about ten lower rows and Collapse differs by 62 px between launches. Plausible early inset or capture issue. Record the first frame’s system inset and app bounds together on a cold launch, then repeat after rotation. If app-owned, apply the actual top inset once to the expanded surface. Avoid a hard-coded offset. Success means complete status symbols and stable clearance without moving the lower transport unnecessarily.
3. **Minor usability friction · T/F · first keyboard target after commit.** D/feedback/02-corrected→03-enter and 04,04b,05,06. INTER-01, keyboard-efficiency. The blue focus rectangle is on Views for five samples while the work belongs to Playlists. It remains distinct from selection. Likely first-focusable fallback when the editor disappears. On a keyboard commit, direct focus to the revealed detail’s Back button, and on removal to New Playlist in its source. Keep the existing visible ring and avoid stealing touch or text focus. Verify next Tab advances in the work area and Shift+Tab can still reach the rail.
4. **Design cost · P/T/F · recognizing the player.** D/player/02 and 07, D/probes/01. Five Deep Field Episodes can share the same DF tile. The player has one visible artwork identity and zero visible Episode names by decision. Named artwork and explicit Episode access help, especially with speech, but sighted listeners cannot distinguish two such items from the mini at a glance. Discoverable-commands, ICON-03. Prefer available distinct episode/chapter art. For shared fallback art, give the existing artwork control a small expansion affordance and contextual help that explains how to reach Episode. Keep names out of the player. Test glyph legibility and avoid covering meaningful artwork.
5. **Design cost · F · scarce vertical space.** fold/large/31-f3-02-view shows “Length at most 30 min · Shortest first” in both the selected source and the adjacent detail above the first result. fold/probes/05a–05b shows how little room a second header can leave. SPACE-06, SPACE-07. Independent panes each render their own summary. When both are visible with the same rule, keep the meaningful constraint in the source and the count and order in detail. Restore the full summary when the source disappears. Preserve access to the rule when the source is scrolled away.

**Verification priorities, unscored.** Test TalkBack range speech and the 47 short seek rectangles, scroll the six unnamed fragments into view, and test repeated Play now actions with nonvisual navigation. Then delay a search and a save across further typing, record five timed runs on representative hardware, and cover a scrolled fold transition, external display, dark high contrast, reduced motion and release performance. These are open questions. The screenshots establish no timing, live assistance or physical hinge failures.

### Highest-impact comparison for each layout

| Target and first design experiment | What the better side-by-side should show | Guardrail |
|---|---|---|
| **P · Clarity**. Refine the existing mini artwork control as in finding 4. Things would make the common drill-in easy to recognize. The risk resembles mystery-meat navigation on that single control. | In phone/player/07 the route to identification reads as an action. In 02 a listener can find Episode without experimenting with transport. Compare two Entries of the same show and test identification, not just the changed glyph. | Preserve the 72 dp strip, five 48 dp targets, unprinted names, artwork and blue. Check for added icon noise. |
| **T · Interaction & feedback**. Keep keyboard continuation local as in finding 3. BBEdit’s useful lesson is a stable command target. | In tablet/feedback/03 and 05, Outdoors, the selected source and keyboard ring agree. In 04,04b only Redo remains and the ring is back at the source action. | Keep the rail, pointer access, independent stacks, existing inverse placement and undo order. Recheck keyboard escape and touch behavior. |
| **F · Spacing & density**. Remove one repeated constraint in paired large type as in finding 5. Preserve context with the current leading mark. | At fold/large/31 the count and sort take a shorter block, the first title rises by at least one text line, and more of result three fits. At cover width the rule is still complete. Tabletop retains its pinned heading and independent scrolling. | Keep View terminology, 48 dp targets, the two-pane selection cue, and both hinge clearances. Compare comprehension when the source is offscreen. |

If choosing a single shared first investigation, reproduce the total-duration conflict with controlled media. It directly affects trust in the queue and has the clearest before/after test. This audit ends at recommendations. No app changes or new captures.
