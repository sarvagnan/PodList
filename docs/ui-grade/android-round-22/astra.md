| Calibration | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things | 9.1 | 9.4 | 9.2 | 7.9 | 8.6 | 8.9 | 8.6 |
| BBEdit | 7.7 | 7.6 | 8.0 | 6.7 | 6.0 | 7.1 | 7.6 |

Opened first in UI_Guidelines at `05ce726`. In `examples/screenshots/things/02-project-headings.png`, blue section names and a roughly 28 pt task rhythm make the project unusually easy to skim. The quietest marks are hard to pick out. In `bbedit/30-settings-menus-and-shortcuts.png`, the aligned bands and key equivalents carry a great deal of information. Some names run out of space, the icons compete in detail and the invitation to set a shortcut recedes too far. These calibrate visual judgment only.

## Frame

**Task.** Find an Episode through a View or the Library, understand its state, queue it in the right place, play it, and get back to the same work. Also search, edit, select, change window or posture and recover a draft.

**Targets and era.** Pixel 7 phone, Pixel Tablet and Pixel 9 Pro Fold, independently assessed. Current native Kotlin/Compose debug 0.1.0, working tree based on `4fd683e0`, same APK per brief (`6a9188fc…5b54e02b7888652751da291`), compile 37.2, target 37, minimum 34, BOM 2026.09.00, Material 3 1.4.0. Android 16 API 36 Google APIs x86_64, SwiftShader in separate regular Boat VMs for platform behavior. Android 17 API 37 APKsim on a shared small VM for matched flat visuals. English, light and dark at 100%, light at 200% system font scale on API 36. Contrast override, reduced motion and other languages unverified. No requirement for Expressive styling.

**Posture and audience.** A frequent listener scanning dense lists, often one-handed on the phone, comparing a directory with its detail or using a pointer on tablet, moving between cover, book and hands-free listening on Fold. The player deserves a quieter hierarchy than the queue. Nearest calibration exemplar is Things for the clear reading order. The relevant operating conventions are Android's.

**Character and owner decisions.** Keep the three independent Views, Playlists and Library stacks, the word View, PodList blue, initial tiles and the artwork-led, name-free players in `docs/design/android.md`. A named Playlist and an Episode action are useful landmarks. DF identifies the show poorly for newcomers and cannot distinguish two episodes of that show. A sighted user can open Episode for certainty. Accessibility gets much more specific identity. This costs some at-a-glance clarity without warranting an added title strip.

## Flows and evidence

I opened **607 distinct PodList PNGs** in labeled strips, with larger views and original-pixel crops for close calls. Phone 59 simulated + 141 emulator, tablet 59 + 145, Fold 50 + 153. No visual verdict rests on a tree alone. Tree-only work includes the exhaustive name scan, geometry, state/focus counts and checking the two excluded comparison rows. I excluded the nine diagnostic PNGs from review and scoring. I verified the four manifest digests and all 1,243 listed file checksums. No new runs.

**Image key.** All paths below are relative to `podlist-grading/android-22/`. These are the inspected filename prefixes in `inventory.tsv`, inclusive in each directory. P/T/F or an omitted target means phone/tablet/fold in that order. S means `sim/<target>/` and E means `<target>/`. Each numbered stem identifies its PNG and companion JSON or XML. Where two stems share a number I name both.

| Runtime and directory | Images inspected |
|---|---|
| S all | setup/01–03. Both light and dark 00, 10–20, 30–38, 40–44, 50–51, except Fold light 30–38 |
| E all | setup/01–03, light/00, 10–13 including 12b, 15–20, 30–38, 40–44, 50–51, 90. player/01–07. dark/01–07, 10–15, 20–28, 30–33. large/same as dark except 11 |
| E all | editing/00, 02–07, 10–15, 20–26. lifecycle/00–03. probes/00–10, 20–24, plus T/F 11–12 and F 01b, 01c, 05a, 05b |
| E behaviour | P 00–10. T adds 11-hover and 11-right. F 00–02, 03-0-book, 03-1-tabletop, 03-2-closed, 03-3-flat, 05–06, the same four suffixes on 07, 09–10, 11-hover and 11-right |

**Control and method.** I compared the reference pairs for setup/03, light/11, 32, 41, 50, player/02–03 against S light/15–16, and dark/02, 12, 26, 31, 33 against S dark/15, 12, 36, 41, 50. I checked named rectangles on both sides of `comparison.tsv` and recomputed maximum absolute edge deltas. P 11 exact and 20 at 1 px, T 31 exact, F 11 exact, 18 at 1 px and two at 38 px. In F light/32 the right edge of Mark Played is 1604 vs 1642 and Play Now starts at 1573 vs 1611. That is 15.59 dp on a changed width. **All of F light Library comes from E 30–38** at 2152 × 2076, rotation 1. No additional material mismatch in matched content. An Undo arrow after changing appearance inside S, unlike the E system switch, and moving media times are explicable state differences. I used S for the other settled 100% visuals and E for real system edges, input, 200%, recovery and posture. No duplicate credit.

I used the frozen scripts in `input/` including `capture.py`, `tour.py`, `replay_light.py`, `matrix.py`, `extras.py`, `probes.py` and `lifecycle.py`, each profile's run-info, tests and action logs. The connection form retried a moving layout. The stale Library lookup in light.log was replayed in library.log. Step 90 is outside F2. I never join steps across that reconnect. These are settled samples, with sequential tree and PNG capture. There is no frame-time series, delayed-completion run or five-run p75. Silent demo replay establishes neither audible continuity nor real sync, publisher behavior or release performance.

### Task outcomes and stability

Coordinates below are original screen px unless marked dp. Divide by 2.625, 2 or 2.4375 respectively. I compared top and left edges within a runtime, with 2 dp tolerance. Opening a sheet, scrolling, switching selection or changing window intentionally changes layout. The 500 ms timing exemption cannot be applied to an unexplained move from these samples.

- **Setup and Settings.** S setup/01–03 separates local use from connection, explains per-server storage, then shows starter Views. S light and dark/50–51 return to the browser. E editing/02–04 opens Listening stats and returns. The Speed label to value gap is 21/16/20 px, about 8 dp on all three. The one-minute chart is wrong on P/T, detailed below. E probes/20–24 gives local instructions, an empty Library with Add podcasts and a labeled name/feed input. At 23 Back has dismissed the keyboard and the form remains.
- **F1.** S light/10–14 opens Default, then Entry actions, returns and changes the cursor from the second to the first item. The media duration changes from the seeded 45 min to 37 min on playback. E light/12 → 12b explicitly pauses before expansion. The **mini transport** stays at (477,1967), (1312,1414), (1077,1926). Playlist settings stays at (943,157), (2284,64), (1949,155). The **first row's Play from here** moves down 607→651, 382→394, 572→613, or 16.8/6.0/16.8 dp, as progress text and track first appear. Second-row controls shift 89/24/82 px. This is a real displacement. A Pause input intervenes and the capture cannot isolate the first progress write. FLOW-01 is unobserved for causation. E dark and large/14→15 already have progress, change Now Playing to Current Entry, and show zero movement of these first-row actions or mini transport. At large size the latter starts at (477,1967), (1342,1414), (1114,1926).
- **F2.** S light/dark 30–38 with the stated F fallback, E large/20–28. Deep Field → Episode → anchored Download / Share Episode menu → return → podcast → Add → dismiss. The episode title, one filled Play Now, then four secondary actions form a clear order. Actions reflow two across at 200%. The podcast field returns in place. In S P dark/31→35 its floating label moves but the field remains [42,653,1038,824] and the first title stays at (42,973). E large/26 Play Next and Play Last end at y 2295/1504/2035, clear of system navigation. These are choices shown, not a recorded insertion.
- **F3.** S light and dark/40–44 show Under 30 minutes, six Episodes, the Inflation Episode Add sheet and return, with unchanged first title and pencil at 41→43. E dark and large/30–33 show the View, directory again and Settings. No Add result in those sequences. A retained destination can already be open at F1 large/10.
- **F4.** S light/dark/15→17→19 and E player, dark, large/02→04→06 restore the same Position, Play and Collapse rectangles after Sleep and Entries. E large/03 shows 30 minutes, End of Episode and Start timer. The latter ends at the same y as Play Last above. At E player, dark, large/05 the visible Commute-to-Switch horizontal gaps are 216/394/394 dp at 100% and 83/264/265 dp at 200%, respectively. The first large Play from here and Entry actions stack in 126/96/117 px squares, 48 dp each. The next row can leave the viewport. Back exits nested pages, then collapses, without restarting playback.
- **F5.** E editing/10–15. Search the Library goes from 15 results to one for “quiet”. A Save as a View action takes a row underneath. On P the count drops y580→706 while the input stays fixed. Field bounds P [42,346,1038,517], T [1236,208,2356,338], F [1171,331,2037,490] remain fixed and focused at 10–12. After detail, 14 retains the text and bounds with no editing focus. Back returns to Views. No timed typing or overlapping query was sampled.
- **F6 and F9.** E editing/22–26 keeps “Weekend” and focus across rotation or closing the Fold. At 23, 25 and 26 the name has the same boxes as F5. At P 24 the field [638,85,1310,256] and Create [1749,108,2108,234] share a row above the IME. T 24 retains 560 dp of field width. F 24 uses [39,347,1041,506] on the cover. extra.log still shows 4882/4901/5036 after kill. Credit background/reopen only. In the independent local lifecycle/02→03, lifecycle.log records **11306→none→11520, 11733→none→11951, 12888→none→13140** after Home, kill and reopen. “Outdoors” returns focused, unsaved, with actions at the same coordinates. F is in rotation 1 with field [1171,331,2113,490]. This tests a checkpointed draft, not arbitrary abrupt termination.
- **F7 and F8.** E probes/01–05 long press checks one Episode, Ctrl+A checks five and Back exits selection. Checkmarks, count and a separate action bar carry status. The rail remains on T/F. Scroll reaches Why the night sky is dark. E probes/07–10 keeps tab and pencil positions on Entries → empty History with Show Entries → Listening Timeline with Rewind explanation → Entries. No Rewind committed.

### Windows, input and posture

**Phone.** 411.4 × 914.3 dp at rotation 0. Mini controls end at 2093, progress ends at 2127, destinations end at 2337, leaving 63 px at the gesture edge. In behaviour/02–04, rotation 1 gives 914.3 × 411.4 dp, a side rail and two player regions. The library in 06–08 remains a single detail at this height. Position advances 0:28→0:35→0:43 with Pause available. Tab in 09–10 moves from Back to Subscription settings with visible feedback.

**Tablet.** 1280 × 800 dp, rail 80 dp normally, 110 dp enlarged. E light/11 detail spans x1204–2388, 592 dp. Large/10 directory and detail headings both start y77 and content starts y322. Behaviour/02–04 gives 0:26→0:33→0:40. Rotation 1 is 800 × 1280 dp, with rail, stacked player and a single podcast detail at 07. In probes/10–12, probes.log confirms freeform [892,102,1668,1482], **388 × 690 dp**, then full screen. Default, cursor and four Entries survive. The rail and directory give way to a bottom bar and return. No independent caption-button overlap test, live edge drag or connected display.

**Fold.** Inner 851.7 × 882.9 dp, reversed on quarter-turn, cover 443.1 × 994.5 dp. E behaviour/02, 03-0 through 03-3 show the same Deep Field Episode with Pause and times 0:32→0:45→1:06→1:21→1:41. In book, art ends x999 and Position starts x1093 either side of x1038. In tabletop, art ends y999 and Position starts y1139 either side of y1038. Cover stacks 320 dp art over transport, then the inner display recovers side by side. Actual rotations **0, 0, 3, 0, 2**. The 07-0 “book” and 07-1 podcast frames both show a horizontal split at rotation 1. Use probes/01b at rotation 0 for vertical separation. The selected directory ends at x1038, detail Back starts x1107 and mini Play x1077. Podcast survives cover and reopening. Probes/11–12 also keeps Default across 1080 × 2424 → 2152 × 2076. No proof of a particular nonzero scroll offset across every posture.

**Tabletop constraint.** In F probes/05a→05b the upper directory ends y1037. Search Episodes stays at [1320,1057,1437,1174] as an icon. The first Episode moves y1270→1210, the second y1488→1428. The latter's metadata becomes readable through y1560. Its Play box shows 82 then 106 of 117 px at the mini boundary around y1570. The bar and destinations together use 370 px, about 152 dp. This is one full actionable row and part of another. The swipe moved content 24.6 dp, insufficient to prove an unreachable action.

On T/F behaviour/09–10 Tab moves Views → Playlists with a blue outline independent of the selected Library. In 11-hover both row and Play Now respond. 11-right opens Play Now, Add to a Playlist and Select Episode at the pointer. No tooltip dwell or whole keyboard route was recorded.

### Rendered pixels, type and accessible controls

I sampled solid interiors and local backgrounds in the **original** PNGs inside the paired rectangles. Ratios use linearized sRGB relative luminance plus 0.05. Thresholds are 4.5 for ordinary text, 3 for large text and essential nontext. I excluded antialiasing fringes, disabled Move up and decorative rules.

| Probe on P/T/F | Light and enlarged | Dark |
|---|---|---|
| Episode title, metadata, action ink on page, S 32 with F light fallback and E large/22 | #1B1B21, #46464F, #2B50C8 on #FAF8FF give 16.27, 8.86, 6.46 | #E4E1E9, #C7C5D0, #B8C4FF on #121318 give 14.35, 10.89, 10.93 |
| Play Now text on fill, same frames | White on blue 6.81 | #002781 on #B8C4FF 7.70 |
| Position track and Sleep on player, S 15 and E large/02 | #777680 and blue on #F4F3FC give 4.07 and 6.18 | #918F9A and pale blue on #1A1B23 give 5.39 and 10.10 |
| E probes/02 selection | Metadata 7.24 and #666672 track on #DFE1F9 4.39. Chart bar E editing/03 6.46 | No matching selected-state probe |
| T/F E behaviour/11-hover | Metadata 7.97, track 4.03, Play glyph 11.99, blue focus edge against page 6.46 | N/O |

No measured failure. The subdued fill alone is weak on hover. The glyph, outline or check and text carry the distinction. High contrast changes primary, outlines and secondary ink in MainActivity, unverified on a device. Body 16/24, metadata 14/21 and time 12/18 sp use the system family. Three full line lengths including spaces in setup/02 first and second explanations plus light/32 notes on P or probes/09 help on T/F are P 53, 57, 49, T 68, 78, 80, F 68, 78, 50. Means 53, 75 and 65 characters. This samples short prose. Long publisher notes remain untested.

**Name audit.** Across every E XML I counted app nodes clickable, long-clickable, checkable or class EditText/SeekBar, using own text, description, hint or spoken descendants. These are occurrences, including wrappers, not unique controls. S shown clickable virtual nodes were checked separately.

| Target | E candidates | E Button nodes missing own names | Empty at viewport edge | Confirmed unnamed complete actions | S empty / clickable |
|---|---:|---:|---:|---:|---:|
| P | 2,131 | 0 / 1,229 | 1 | 0 | 0 / 1,146 |
| T | 2,715 | 0 / 1,520 | 0 | 0 | 0 / 1,372 |
| F | 2,895 | 0 / 1,632 | 5 | 0 | 0 / 1,122 |

P editing/06 shows 29 px before the pinned footer. F light/50, dark/33 and editing/02,04 leave 35 px after Check feeds. F editing/10 reports a 117 px row starting y1174 inside a list ending y1196, only **22 px** in view. The crops show no complete unlabeled control there. Recheck these six fragments with live accessibility focus. The 32 dp sheet handle wrapper contains a 48 dp clickable target. Position's exported SeekBar is 43.9–44.2 dp tall in 47 instances. PlayerPresentation requests at least 48 dp and the P simulated thumb box is 126 px square. The exported track rectangle alone cannot establish the physical hit region.

Mini artwork is a named Button, e.g. “Now Playing: Deep Field · The quiet edge of the solar system”. Expanded artwork carries the same identity. Speed, Sleep Off, skip intervals and Entries count have separate names. Position has a labeled descendant, range from Slider and elapsed-of-total state in ChapterSeek. Row and mini progress supply duration state in code. Selection rows are checkable, Add has a checked active choice, Volume boost has switch semantics and the draft exposes its actual value. The 30-day canvas describes day controls and a table alternative. Its narrow day cells merit checking with assistive input. XML does not serialize every Compose state description. No confirmed role/value omission in the checked controls, no claim about actual speech order.

**Test weight.** Each tests.txt reports five passes. UiStabilityTest checks independent named focusable button leaves in merged/unmerged and platform trees, minimum sizes for the tested row/mini controls, play/pause/buffer/retry, tooltip and artwork activation at both scales. SheetFeedbackTest checks light 1× Appearance options, queued background feedback, no overlap, Undo above Done and its callback. The 33 passing AdaptiveLayoutTest cases in checks include synthetic selection across resize, root with no invented selection, 592 dp detail, 304–560 dp player controls, off-center hinge separation, scrolling to a last action with fixed artwork and editor reachability. I read these assertions. They do not establish a physical hinge, complete TalkBack traversal, production latency or every IME size.

## Cross-screen inventory

“None” means absent from the inspected state. Normal text is neutral on the current surface, blue includes its dark-theme tint, tonal means a low-emphasis container. Error and Undo paths known only from source or tests are marked C. An action opening a route is not counted as a success notice.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / server | none | C red field support, check server and retry | none | C discard snackbar by field | none | none | local filled first, server commit trailing below field | neutral scope and HTTPS example below label |
| Views / first local | none | none | none | S dark top curved arrow | none | none | Add podcasts in intro, then named rows | top numbered Getting started, Hide |
| Library / podcast | green checked subscription state in bar | none | none | S dark top arrow | centered No Subscriptions yet + tonal Add podcasts | none | row Add and Play trailing | Show podcast details above search |
| Episode / View results | none | none | none | S dark top arrow where available | none | none | blue Play Now under metadata, trailing Add/Play on results | Show notes or filter summary above list |
| Add from either route | none | none | sheet title and Episode, four radio choices | none | none | none | equal tonal Play Next / Play Last bottom trailing | active Playlist inline |
| Entries / History / Timeline | cursor label, tint and rule in row | none | none | C move snackbar above player, Undo | No History yet + tonal Show Entries | none | trailing play and overflow, timeline row | Rewind preview explanation above moments |
| Player / Sleep | play symbol and elapsed time update | C retry transport and snackbar | duration field in sheet | none | none | none | center blue transport, Start timer bottom trailing | minutes label, End of Episode |
| Library search | neutral count below query | none | none | none | none | none | trailing clear, Save as a View below query | scope in field |
| New View | live match count in footer | C red inline name error | none | none | none | none | blue Create View pinned trailing above IME | conditions explanation under heading |
| New Playlist | none | C red inline duplicate name | none | C discard feedback with Undo | none | none | blue Create Playlist trailing near Name | none |
| Settings / stats | C Updated Appearance in sheet | none | none | C Undo above Done | none | none | value rows or info buttons | neutral override and refresh guidance, chart units |

**Mismatches.** No conflicting success color, wording or Add-sheet placement in equivalent captured states. The intro and directory actions have different jobs. The long filtering form needs a persistent count and commit, while the one-field form keeps the commit next to its input. Both stay trailing and reachable. I treat these as separate form types under FLOW-07. Server discard, in-sheet feedback and ordinary app messages use different local hosts. The keyboard and sheet explain those differences, but a matched discard sequence was not captured. Mixed action capitalization is a real copy discrepancy. The duplicate chart zero is a local data-label defect.

## Checklist

There are 81 core checks. Coverage = (pass + fail) / (81 − N/A). Each verdict below applies to all three unless explicitly limited. Code can establish an implemented route or semantics, while the observed runs bound what I claim about the experience.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 48 | 3 | 24 | 6 | 51/75 = **68.0%** |
| Tablet | 49 | 3 | 24 | 5 | 52/76 = **68.4%** |
| Fold | 49 | 3 | 24 | 5 | 52/76 = **68.4%** |

### Pass

| IDs | Evidence and scope |
|---|---|
| FLOW-02 FLOW-04 FLOW-05 FLOW-06 FLOW-07 | F5/F6 field focus, F2/F4 visible answers, aligned expanded heads and deliberately centered unequal landscape player regions, real empty History and persistent help. Same-kind commits stay in their region. |
| DLG-01 DLG-02 DLG-03 DLG-05 DLG-07 DLG-09 | Routine moves are reversible, Delete Playlist explicitly styled for Trash. IncomingContent asks “Show download progress?” with Continue / Not now. Sleep and Add allow Back, menus are anchored, right-click stays one layer. |
| CTRL-03 CTRL-04 CTRL-05 CTRL-06 CTRL-07 | Persistent Name, Server address and scoped search labels. Sleep caps width at 280 dp and parses 1–1,440 with field support. EditorComponents uses NumberInput and Material button indications. Play is emphasized by fill, secondary actions and menu groupings remain accessible. |
| LIST-01 LIST-02 LIST-03 LIST-05 LIST-06 | Labeled Episode feeds, day/time table option in ListeningStatsScreen, ViewEditor sort choices in both directions. PodcastPageScreen saves disclosure per feed. Checked choices, cursor, highlighted parent and selected tabs are distinct. |
| DATA-01 DATA-04 DATA-05 | F6/F9 recovery. HistoryActions groups typing, reverses transactional inverses and gives Redo, with Ctrl+Z / Ctrl+Shift+Z after text input. ScreenActions.revealChanges targets restored content and EntryList scrolls to its key. Code credit for reversal, no recorded multi-step Undo run. |
| DRAG-01 DRAG-03 | EntryDragging and PlaybackActions share moveEntry for handle, accessible actions and menu Move up/down. AppModel records the previous neighbor for Undo. |
| APPEAR-04 APPEAR-09 APPEAR-10 | Pixel table for captured themes, filled/outline destinations, consistent skip pair, separated transport, focused outline and anchored overflow. |
| TYPE-02 TYPE-03 TYPE-05 TYPE-06 TYPE-07 TYPE-08 | System weights, leading and line counts above. Large titles wrap, Play/overflow stack. Initials and OPML are short marks. Smart Playlist quotes, true minus, en dash in Timeline. |
| COPY-01 COPY-02 COPY-03 | Play from here, Discard draft and Show Entries describe effects. ServerScreen and SleepDialog give specific field-level recovery in code. Empty Library explains how to fill Views. |
| AX-01 AX-02 AX-05 | Name/role/value audit above. Text plus checks, rule and cursor state, visual Pause, elapsed and remaining, no essential audio-only app alert observed. |
| START-02 START-03 START-04 START-05 START-06 | Local path works without account. GettingStarted persists Hide and Settings reopens it. Download asks once at use with “Allow notifications to see download progress and stop a download.” |
| WIN-03 SET-01 | Actual rotation, IME, compact freeform and cover transitions. Global Settings separate from podcast gear, Playlist pencil and player Sleep. |
| SIDE-04 on T/F | Deep Field stays highlighted beside Episode and Default beside Entries. The rail separately indicates the root. |

### Fail

All **minor**. No verified major or blocker. See ranked findings for fixes and scope.

- **DRAG-05** — stale drop has a silent failure branch even though the drag gives completion feedback. Source finding only.
- **COPY-04** — action tooltip strings mix sentence and title case.
- **KEY-08** — system reference only, an explicit owner decision. Android registration is good platform behavior. The literal shared in-app criterion remains unmet.

### N/O

FLOW-01 FLOW-03 KEY-01 KEY-04 KEY-06 KEY-07 DLG-04 CTRL-08 LIST-04 LIST-07 DATA-06 DRAG-06 PTR-03 PTR-04 APPEAR-03 APPEAR-05 APPEAR-11 AX-04 START-01 EDIT-02 EDIT-05 RESP-01 RESP-02 FOOT-02

### N/A

CTRL-02 no nested checkbox hierarchy. COPY-05 no generated content. START-07 no account creation. TOOL-06 no user-removable toolbar. SIDE-03 no user-hidden sidebar, the window selects the pane count. SIDE-04 on P only, no simultaneous directory and selected detail. No dependent failures.

**Coverage limits.** Two Tabs and Ctrl+A do not establish reverse traversal, international layouts, scrolling keys, Esc, clipboard fidelity or pointer shapes. The Episode menu contains Share and Download, not proof of copying. Full table browsing, actual error/loading transitions, nonzero scroll and selection after relaunch, live drag retention, TalkBack, Switch Access and contrast/motion variants remain open. No physical frame, hitch, startup, typing or release footprint measurements. The frozen tests and source do not substitute for these.

### Android platform fit

**Side by side first.** In the local published Android examples, Niagara `02-home-plum` demonstrates a repeated title start and pitch. PodList earns its extra lines with dates, state and immediate commands. BuzzKill `01-pick-action-top` explains consequences beside choices more clearly than Play Next / Play Last explains what happens to an existing Entry. Solid Explorer `01-selection-context-menu` and PodList use redundant selection cues. PodList's separate action space keeps the count legible. Google Calendar tablet `02-week-with-month-pane` gives its larger region to the working grid. PodList keeps a bounded reading column, sometimes leaving more space between a directory and a related action than is useful. Calendar Fold `01-month-with-event-detail` benefits from keeping source and result together, and the YouTube Fold split similarly gives media and actions distinct space. PodList's selected source rule helps connect the panes. The constrained tabletop list is its weakest use of that space. No imported desktop menu, iOS control grammar or forced orientation stood out. These published references have differing eras and unknown physical scale. No like-for-like current Google phone podcast capture was available.

S = inspected image, R = frozen running sequence, B = tree or bundle and C = source in `apps/android/app/src/main/kotlin/app/podlist/`. Native and Adapted both meet Android conventions. No Foreign signal established.

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S/R three peers, inner Up, no root Up. Side rail in wider windows, bottom on cover and tabletop. |
| L2 Visual language | Adapted | Adapted | Adapted | S Material components, blue actions, tonal player and paired vectors. Custom player still reads as transport. |
| L3 Density, text, edges | Adapted | Adapted | Adapted | S/B/C scaled roles, 48 dp controls, IME and gesture clearances above. Scroll edges and actual slider hit slop warrant follow-up. |
| B1 System navigation | Adapted | Adapted | Adapted | R/C Back dismisses overlays and selection, pops nested pages, then collapses. PredictiveBackHandler in PlayerPresentation and manifest opt-in. Gesture cancellation not filmed. |
| B2 Preferences and access | Adapted | Adapted | Adapted | S/B/C system default and explicit appearances, resource strings, contrast listener, separate named leaves and large layouts. No spoken or locale run. |
| B3 System surfaces and lifecycle | Native | Native | Native | R/B/C F9, Sharing.createChooser via ACTION_SEND, downloads channel and contextual permission, launcher shortcuts. External completion unobserved. |
| L4 Uses window | — | Native | Adapted | S/R bounded forms, 592 dp tablet detail, 640 dp outer Add sheet on wide windows, Fold preserves parent but detail can narrow to 359 dp. |
| B4 Input parity | — | Adapted | Adapted | R/C Tab outline, Ctrl+A, hover, pointer menu at press offset. No hot attachment test. Zoom and pen are peripheral here. |
| B5 Windowing and transfer | — | Adapted | N/O | R/B/C T actual freeform round trip. F live cover size changes, unrestricted activity and adaptive resize assertions. F desktop caption and cross-app transfer unverified. |
| B6 Connected displays | — | N/O | N/O | No external display move. Cover is assessed separately. |
| L5 Fold-aware layout | — | — | Adapted | S/R separating line clears artwork, seek and book controls. Short lower pane exposes limited content. |
| B7 Fold continuity | — | — | Adapted | R media time, draft and Deep Field survive. Physical hinge, uninterrupted audio and exact list offset N/O. |
| B8 Cover and inner | — | — | Native | R probes/11–12 and behaviour/03-2→03-3 restore full task, changing destinations and layout with actual bounds. |

### Implementation risks distinct from observations

SearchScreen updates the field immediately, delays an ordinary nonblank query 150 ms, and evaluates on IO in a keyed LaunchedEffect. Cancellation protects publication from superseded jobs, but the previous rows and count remain interactive until replacement. Probe two quick queries across an artificially slow read and tag results with the query that produced them. Keep the field responsive and reserve its position. E editing/11 already has the right result. No stale tap was observed.

FormDraftState uses per-key versions around asynchronous reload and compares snapshots before clearing. NewPlaylistScreen makes the field read-only while busy but navigates on success even if clearIfUnchanged returns false. Test leaving and reopening a draft before a delayed save completes. Guard that navigation against a newer draft or route if reproduced. BrowsingState saves keyed anchors after scrolling stops. EntryDragging runs an edge loop with a 16 ms delay and requests focus on a retained move. Neither this delay nor the 150 ms search debounce measures display latency. No timing or data-loss conclusion follows from them.

## Scores

Each number is in the **Strong** band (7.0–8.9). Scores combine the tested appearances unless broken out. The repeated controls and task recovery are convincing. The density costs, feedback edge cases and evidence limits keep these out of Exemplary. Stability is partial on the sampled flows. In its row the order is light / dark / enlarged. Behavioral scores use frozen runs, source and trees.

| Category | Phone | Tablet | Fold | Evidence for the three judgments | Principle |
|---|---:|---:|---:|---|---|
| Typography | 8.5 | 8.7 | 8.2 | Phone keeps a complete two-line title. Tablet gives notes and settings an easy measure. Fold spends three title and four metadata lines on the enlarged first Entry. | hierarchy, accessibility |
| Hierarchy | 8.3 | 8.7 | 8.1 | Phone leads with Play and defers extras. Tablet couples a selected parent to a clear detail. Fold duplicates the full active summary across narrow adjacent panes. | content-first |
| Spacing & density | 7.9 | 8.4 | 7.5 | Phone shows one complete enlarged Entry, tablet two with full controls. Fold shows one plus part of a title and has a second tight case in tabletop. | adaptability |
| Color & contrast | 8.7 | 8.8 | 8.6 | Strong metadata and blue controls in both themes. Tablet focus stays distinct from selection. Fold has good track contrast but a large area of similar pale containers. | color-restraint, accessibility |
| Iconography | 8.1 | 8.2 | 8.0 | Skip numerals and action pairs work at phone scale, pointer feedback helps tablet. Compact Fold search and similar queue glyphs rely more on familiarity. | conventions |
| Consistency & polish | 8.0 (8.0/8.5/8.1) | 8.3 (8.2/8.6/8.4) | 8.0 (8.0/8.5/7.9) | Same transport and sheets return accurately. P/T chart and title handoff lose polish. F adapts repeatedly but the lower list runs into chrome. First-progress displacement limits light confidence. | stability, craft |
| Clarity | 7.8 | 8.1 | 7.9 | Good local instructions and verb labels. Initials give limited visual identity. Tablet retains source context. Shortened tab exposure hurts P/F, duplicate zero hurts P/T. | plain-language, character |
| Platform fit | **8.5** | **8.8** | **8.6** | Looks and Behaves respectively (8.6 + 2×8.4)/3, (8.9 + 2×8.7)/3, (8.4 + 2×8.7)/3. Back and recovery, freeform and pointer, then fold continuity carry most weight. | conventions, adaptability |
| Interaction & feedback | 8.0 | 8.4 | 8.2 | Search and drafting stay anchored, tablet supports pointer and keys, Fold keeps media and work across displays. Stale-drop handling and unverified input paths limit confidence. | feedback, forgiveness |
| **Overall** | **8.2** | **8.5** | **8.1** | Phone is quick to scan and operate at ordinary size. Tablet best combines context and control. Fold preserves the task through the most changes, with less useful room to choose the next item. | content-first, user-control |

No major or blocker ceiling. Each lowest stability band caps polish at 8.9. Minor findings impose no numeric ceiling. The lowest categories are phone Clarity 7.8, tablet Clarity 8.1 and Fold Spacing 7.5. Their Overall ceilings are **9.8, 10.0 and 9.5** after the two-point rule and scale maximum. None binds. Overall is a judgment of task success and Android fit, not a mean.

## Ranked findings and next step

No blocker or major supported. First address the observed mistakes and the repeated reading cost. A hypothesis about timing should not displace a reproducible defect.

1. **Minor, P/T, misleading minutes axis.** E `phone/editing/03-listening.png` and `tablet/editing/03-listening.png` label top/middle/bottom **1, 0, 0**. F's **2, 1, 0** is correct for that sample. ListeningStatsScreen.kt lines 94–96 truncates half a minute to Long for an integer resource. This makes a roughly three-quarter-height bar hard to read accurately. Format the half tick with a locale-aware decimal, or omit a nonintegral middle tick. Compare one- and two-minute maxima with the table. This is a clarity and craft defect, not evidence of lost listening data.
2. **Minor, all, DRAG-05, source-confirmed failure path.** E `dark/12-f1-03-actions` shows the non-drag alternatives. EntryDragging.kt lines 170–177 gives a completion haptic and retains the row before the write returns. AppModel.kt lines 232–253 returns an empty inverse when either the Playlist or Episode is gone, with zero failure messages on that path. Confirm success before announcing the move and show one contextual explanation on a stale destination. Test removal during a drop and preserve ordinary cancel behavior. No drag failure was induced in the captures.
3. **Minor, all, COPY-04.** E `editing/11-f5-02-query` and `probes/22-add-podcasts` expose “Clear Search” and “Find podcasts”. “Play Now” also flows straight into the tooltip through PodListScreens and EditorComponents.ActionIcon. Keep product nouns, use sentence case for action fragments such as “Clear search” and “Play now”. Verify actual focus and hover wording. **KEY-08**, also minor on all, is an accepted exception. The owner specifies the system panel in `docs/design/android.md` lines 81 and 91. MainActivity.kt lines 94–100 registers three commands in the Android panel only. Retain that decision and check panel accessibility with a hardware keyboard.
4. **Minor polish, P/T, title handoff.** E `probes/04-f7-04-back` → `05-scrolled` leaves 49 of 62 px of the phone headline or 16 of 47 px on tablet under a second Deep Field title. F's old detail title has cleared. CollapsingTitle.kt switches on the first pixel lost. Keep the immediate top title and fade the redundant inline ink as it crosses the edge, preserving layout space and one meaningful spoken heading. Compare the same resting scroll in both directions.
5. **Unresolved stability risk, all.** E `light/12-f1-03-playing` → `12b-f1-paused` shows the 6–16.8 dp first-row movement above. PodListScreens.EpisodeRow adds a conditional track and longer metadata inside a center-aligned row. Isolate the first progress update while playback continues, then pause separately. If the change is late, reserve progress space for the active Entry from the start and anchor its controls. Require ≤2 dp movement after settling without adding blank bands to every row.

### Highest-impact comparisons within the design

- **Phone — Clarity.** Compare E `large/10-f1-01-playlists` and S `light/11-queue` at matching content. At 200%, Listening Timeline has only 362 px of label visible and the second Entry menu only 78 of 126 px. PlaybackActions uses a nonwrapping scrollable tab row. Keep the full spoken name and scrolling. Try “Timeline” as the visible third label only when the full set cannot fit, with the full title on its page. A better pair reveals the destination at first glance and preserves the current title, action sizes and three roots. Check discoverability against the loss of the qualifier. Nearest contrast is TYPO-05.
- **Tablet — Clarity.** S `light/36-add` and `dark/42-add` give equal Play Next / Play Last choices even when the active Playlist already contains the Episode in the first case. Use the available sheet width for one short, state-specific line describing where an existing Entry will end up, after verifying the actual queue rule. Keep the same bottom buttons and focus order. Compare an existing Episode with a new one. A reader should predict the result without expanding another screen. Borrow BuzzKill's proximity of explanation to action, with no extra card.
- **Fold — Spacing & density, first layout priority.** E `large/10-f1-01-playlists` spends 809 of 1,043 list px on one row. A 359 dp detail repeats the selected directory's active count and policy, and only 207 px of the last tab label are visible. In flat two-pane mode try omitting the repeated summary when the same information is fully visible in the selected parent, keeping it on cover and whenever the directory scrolls away. In tabletop `probes/05a-tabletop` and `05b-tabletop-scrolled`, try moving the count into the short header. Compare at identical scroll offsets. Aim for a second complete actionable row below the hinge, with 48 dp controls, clear mini transport, full state still available and no hinge crossing. SPACE-04 and SPACE-06 are the relevant contrasts.

One additional intent discrepancy is worth resolving in the spec. PlayerPresentation.StackedPlayer applies the documented 320 dp / 45% cap, but ArtworkPane allows 400 dp. E player/02 measures 306/400/354 dp respectively. The wide layouts keep controls clear. Document the split-pane exception if intentional. No generic anti-pattern or wholesale restyle is needed.
