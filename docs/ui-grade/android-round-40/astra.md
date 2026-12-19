9.2 · 9.3 · 9.1 · 7.8 · 8.7 · 8.9 · 8.6\
7.6 · 7.4 · 8.2 · 6.6 · 6.1 · 7.3 · 7.2

Things `02-project-headings.png`, then BBEdit `30-settings-menus-and-shortcuts.png`. Order is Typography, Hierarchy, Spacing & density, Color & contrast, Iconography, Consistency & polish, Clarity. I scored the two open images before looking at PodList. Things has distinct blue headings and an even roughly 56 px task pitch, with a weaker gray trial treatment. BBEdit's aligned commands and roughly 40 px striped table pitch make a long list tractable. Its mixed sidebar illustrations and faint shortcut prompt cost it. I saw the calibration and Android examples' published grades. No prior PodList score exposure. I disregarded startup memory.

# PodList Android · round 40 · independent audit

## Frame

- **Task** — Find an Episode, decide where it belongs in a Playlist and play it without losing the current queue or the work in progress.
- **Target** — Android phone (P), tablet (T) and book foldable (F), including its phone-sized cover. All triples below are in that order.
- **Era** — Current 0.1.0 debug, compile SDK 37.2, target 37, min 34, Compose BOM 2026.09.00, Material 3 1.4.0. Android 16 API 36 emulator for interaction and Android 17 API 37 APKsim for designated stills. English, light and dark 100%, light 200% system font and a separate contrast probe. Expressive is optional.
- **Posture** — Sovereign while browsing and arranging, transient for transport, background while listening.
- **Audience** — Principally returning listeners, with a newcomer path for an empty local Library and a more technical private-server path.
- **Nearest exemplar** — Things for quiet personal organization. BBEdit for keeping selection, context and actions dependable through repeated edits. Android supplies the conventions.
- **Character and owner decisions** — Keep the three independent Views, Playlists and Library destinations, the term View, PodList blue and artwork-led mini and expanded players with no visible podcast or Episode names. The queue's slim current marker and elapsed line are worth preserving too. I score the identification cost below.

## Flows and measurements

### Corpus and attribution

All evidence paths below are relative to `podlist-grading/android-40/`. Source references mean **only** `frozen/`, including `docs/design/android.md`, `apps/android/app/src/main/kotlin/app/podlist/`, sibling resources and test sources. I checked all 280 source entries and the 22 evidence manifests and their contents, with no digest failures. The common APK digest starts `34de48c0a20bf43e` and ends `bb3532fa`. Local UI_Guidelines revision `0c0e8dd`. No fresh runs or changes to the baseline.

**932 PNGs inspected** in contact sheets, with selected native-pixel crops and pixel sampling. I used reduced-size views for the full set and full resolution for selected details. Exact image list by `inventory.tsv` data row (header excluded), using the literal PNG column, inclusive and with no omissions.

| Images | Data rows | Count |
|---|---|---:|
| sim/phone, phone | 1–59, 60–240 | 240 |
| sim/tablet, tablet | 241–299, 300–476 | 236 |
| sim/fold, fold | 477–535, 536–726 | 250 |
| supplement, fallback | 727–735, 736–799 | 73 |
| settings, audio, trim, reveal | 800–835, 836–854, 855–872, 873–932 | 133 |

Totals 311 / 302 / 319. Examples inspected closely include rows 3, 31, 55, 124, 135, 143, 206, 271, 311, 391, 465, 467, 479, 539, 551, 587, 614, 703, 783, 795, 815, 856, 858, 863, 886, 906 and 911. Below, a folder and number mean the PNG with that exact numeric prefix and its paired tree, repeated for each target unless qualified. For example, light/11 means `phone/light/11-f1-02-queue.png` and its tablet and fold equivalents. Sim stills use the corresponding names such as `sim/phone/light/11-queue.png`. Extra passes put the target **after** the pass name.

I compared all 36 paired groups in `comparison.tsv`. In P light expanded, Position, Play and Sleep differ by 6.476 dp and Collapse by 24 dp. I used the whole P light player emulator sequence, including Sleep even where it matches, covering light/13,15–19 and player/01–07 including 05a,b. I excluded sim/phone/light/15–20 from grading. The remaining comparisons differ at most 0.381 / 0 / 0.410 dp. No other material mismatch warranting substitution. Sim navigation through Appearance can leave a history action. The clocks, progress and bars are runtime-dependent. I scored settled 1× content from the 53 / 59 / 59 visual stills plus the designated fallback, never both copies. I used emulator pairs within each transition and for all edges, focus, IME, large text and device behavior. The flat sim fold has no hinge. I excluded simulated system bars. Trees alone supply exact accessibility names, classes, checked bits and focus flags. Screenshots establish what was visible. XML can lag a playing clock.

Profiles in the three `run-info.txt` files are English Google APIs x86_64 SwiftShader emulators in separate VMs. P Pixel 7 is 1080 × 2400 ÷ 2.625 ≈ 411 × 914 dp. T Pixel Tablet is 2560 × 1600 ÷ 2 = 1280 × 800 dp. F Pixel 9 Pro Fold is 2076 × 2152 ÷ 2.4375 ≈ 852 × 883 dp and cover 1080 × 2424 ≈ 443 × 994 dp. Reversing the short and long sides matters here. T portrait is medium at 800 dp, F tabletop is expanded at 883 dp and P landscape has only 411 dp height.

Scripts include `input/{capture,matrix,extras,probes,lifecycle,feedback,fixture}.py` and `{toolbar,fallback,settings,audio,trim,reveal}.py` at the evidence root. Measurements below use original px, top-left origin, with **2 dp** tolerance for unrequested movement. Zero timed runs. Home, orientation, deliberate scroll, keyboard opening, explicit navigation and requested reveal are different from a late insertion moving a control.

### Main strips

| Strip | Result across targets and specific limits |
|---|---|
| setup/01–03 | Direct local start or server. Server address stays labeled over the IME with HTTPS example, network advice and “Check and connect”. Populated Views has paused Market Hours, Entry 2 of 4. No forced account or spontaneous playback. |
| F1 light/10–23, sim light and dark/10–14, emulator dark and large/10–15 | Default has four Entries. Playing the first replaces the second as current. “Now Playing” and Pause become “Current Entry” and Play on pause **before** the expanded still. The first row's menu disables moving up, offers moving down, removal and Add. History explains how to fill it, Timeline has content, Entries returns. Retained detail sometimes skips a directory step. |
| F2 light/30–38, sim dark/30–38, dark and large/20–28 | Library groups by Download Rule. Stream → Deep Field (5 Episodes) → The quiet edge of the solar system → Resume, Add, mark, star, download and notes. Both detail and row open the same Add sheet. Default already contains it, moving preserves progress. Play next and Play last remain available. Back restores the parent. P dark/21 arrives **without** IME, 21a deliberately taps Search Episodes and shows it, 21b dismisses it. Confirmed against matrix.log. |
| F3 light/40–44,50–51, sim dark/40–44,50–51, dark and large/30–33 | Under 30 minutes gives six results, shortest first. Inflation, explained with sandwiches opens Add, with the existing-entry explanation at Commute. Dismissal and Settings return preserve context. Emulator dark and large/31→32 show a return, no Add there. Dark sim/42 does show Add. |
| F4 player/01–07 and dark, large/01–07, sim/15–20 per runtime rule | Paused expansion → Sleep → player → Entries → 05a “Switch and play” with Commute 3 and Workshop 2 → 05b dismissal → player → mini. No switch in this strip. 15/30/45/60-minute choices, End of Episode and Minutes (30) with Start timer. Presets wrap, no timer start proved. P keeps compact transport with Entries, T can show queue, artwork and transport together, F trades art for queue alongside controls. At 200% the inner F player stacks. |
| editing/02–07 | The optional Listening stats tap **succeeded on all three**. 03 shows less than a minute, zero finished, a one-day streak and the daily chart. 04 returns. 06 has selected “New View”, matches and a creation footer. No View saved here. |
| F5 editing/10–15 | Search the Library, 15 results → “quiet”, 1, Save as a View → detail → same query and result → Back. Field stays fixed during filtering. |
| F6 editing/20–26 | “Weekend” survives rotation on P/T and closing F, then restoration and reopen. P landscape fits actions beside Name above the keyboard. T portrait keeps the rail with a single working pane. F cover keeps the editor. The field retains the draft during the change. The kill attempt in extra.log left live PIDs 5014 / 5188 / 5212. This run proves reopen only. |
| F7 probes/00–05 | Long press selects one. Ctrl+A gives five selected with count, checks and fill. Back clears selection. The short list moves little on the scroll attempt. |
| F8 probes/06–10 | Entries → History (“No History yet”, Show Entries) → Listening Timeline → Entries. The active tab underline follows selection. See window probes below. |
| F9 lifecycle/00–03 | Independent local draft “Outdoors”. lifecycle.log gives 12235 → absent → 12457, 12285 → absent → 12507, 14542 → absent → 14757. Same draft and editor after process death. Reopened field unfocused, IME closed. No evidence of exact caret recovery. |
| F10 feedback/00–05 | Duplicate Default gives red ‘There’s already a Playlist called “Default”.’ under Name and disables Create Playlist. Correcting to Outdoors clears it. Enter creates, focuses Entries and offers Undo. Ctrl+Z moves it to Trash (1), focuses New Playlist. In 04 and 04b Redo lives in the snackbar alone. P shows directory, T/F show Default preview alongside. At 04c the bar is gone and toolbar ‘Redo: Restore Playlist “Outdoors”’ appears. Ctrl+Shift+Z restores Outdoors, Entries focus and Undo. No competing duplicate or opposite command for that single step. |
| F10 feedback/06–17 and supplement/18–20 | Entries stays focused through the contrast change. 09 History, 10 Timeline, 11 Shift+Tab back to History, 11a past Timeline to Find Episodes. Dark 12-tab Timeline → 12-next Find Episodes. Large 13-tab History → 13-next Timeline only. Focus outline and the still-selected Entries underline differ. 14 is another Undo with snackbar Redo and New Playlist focus. No proof of toolbar activation or frame 15 there. 16–17 reach Settings help and the five shortcuts. Supplement 18 shows toolbar Redo, directory alone on P, Settings still alongside on T/F. Tap → 19 restored Outdoors with Undo → 20 ‘Undo: Move Playlist “Outdoors” to Trash’ in the toolbar. |

### Core geometry

| Element and steps | P | T | F |
|---|---|---|---|
| light/11→12→12b first Play → Pause → Play, rect unchanged | 786,558–912,684 | 2164,369–2260,465 | 1803,527–1920,644 |
| Second Play y unchanged, then mini Play/Pause origin | 848 · 512,1967 | 541 · 1340,1414 | 796 · 1110,1926 |
| editing/10–12 Search rect, then IME top when shown | 42,346–1038,517 · 1517 | 1236,208–2356,338 · 864 | 1093,331–2037,490 · 1372 |
| editing/23→25 draft origin before and after return | 42,346 | 1236,208 | 1093,331 |
| feedback/01→02 Name rect, Create text bottom | 42,346–1038,587 · 1460 | 1236,208–2356,390 · 820 | 1093,331–2037,554 · 1318 |
| feedback/04→04c New Playlist rect through history handoff | 817,157–943,283 | 784,64–880,160 | 751,155–868,272 |

First Play measures exactly 48 dp square on each. Core deltas above are zero within each unchanged configuration. The enlarged P Add footer in large/23 ends its button text at y2274, above the gesture strip. T and F peer toolbar title tops in light/11 match at 84/84 and 179/179 respectively. No measured FLOW failure on the supplied transitions. The clips do not resolve every intermediate frame.

### Window, pointer and local startup probes

- **P and T** — behaviour/01–04 reads Pause through rotations 0→1→0, P 0:22→0:28→0:35, T 0:22→0:29→0:35. P turns to 2400 × 1080, T to 1600 × 2560. In 05–08 the same podcast returns. P short landscape moves the title and search action to the bar. T portrait collapses the directory, then restores the selected podcast on widening. T probes/11-window-request really is a freeform window, bounds (892,102)–(1668,1482), 388 × 690 dp. Default remains open in one pane with bottom destinations, title y138 and mini Play y1200–1296. 12-full restores the split and 0:36.
- **F** — behaviour/02→03-0-book→03-1-tabletop→03-2-closed→03-3-flat keeps Pause and advances 0:23→0:34→0:57→1:08→1:25. Book is half-open rotation 0, tabletop 2152 × 2076 rotation 1 after the rotation warning, closed and flat rotation 0. In book, art x234–999 and controls starting at 1078 flank x1038. In tabletop art ends y999 and Position starts y1212 across y1038. The 07-0 through 07-3 sequence keeps Deep Field. probes/01b,c check book and reset. In 05a→05b the top selection text ends y985, lower header y1052, search action y1048 and count y1121 stay put while Counting galaxies moves y1405→1257. Content scrolls in the lower pane. 11,11a,11b show closed Default at regular, dark and enlarged sizes. 12 returns open, 13 cover Views. In 14 the existing **quiet** is selected. 15 replaces it with **quiet** once and 16 still has one result with keyboard dismissed.
- **Input** — behaviour/09→10 focuses Back then Subscription settings on P, Views then Playlists on T/F. In T/F 11-hover the rail retains keyboard focus while Play now gains a gray disc. No tooltip visible in the PNG at the stated 550 ms offset. A later dump cannot settle tooltip timing. 11-right is a contextual menu with Play now, Add and Select Episode.
- **Fresh local** — probes/20,20a show the numbered guide at both scales, inline on P and beside the directory on T/F. P 20a1 reaches Add podcasts and 20a2 returns. 20b Hide exposes the empty View and Add path. P 20c,20e,20f,20g show the enlarged direct path, first Back dismissing IME and next returning to Views. fallback/phone/14,15-direct-add,15-1,15-2 repeats it with logged keyboard true then false. Probes/21–24 show empty Library, Add podcasts, keyboard dismissal and local Playlists with Default empty.

### No covers, interrupted sync and keyboard continuation

In `fallback/{phone,tablet,fold}/`, the second server on 8766 omits covers. This distinguishes generated art from the regular fixture's WebP initials. In 1-mini and 1-expanded the blue stepped-corner DF and 1/4 agree. In 2-mini and 2-expanded the rust diagonal MH and 2/4 agree. Both sizes expose the full identity and ordinal to accessibility. The shape and letters survive loss of hue.

In 2a→2b→2c the server logs include HTTP 503 on `/api/sync/pull?since=26` during Home/resume. “The server couldn’t sync. Showing local data.” and Try again appear above the mini player. All three logs say retry present. The marker is removed and the script tries the action with another resume as fallback. By 2c the notice clears and local data stays visible. No displacement of the queue actions or mini transport. This demonstrates recovery in the fixture, without isolating the cause of the successful retry.

3 and 4 Ctrl+P produce Pause then Play, still expanded. 5 Ctrl+F focuses Search the Library, 5a unmodified R enters “r” and 12 results, Delete in 6 leaves an empty query, 15 results and no IME. 7 Play next for Who sets the price of rice? → 8 ‘Added 1 Entry to “Default”’ and Undo. Current remains second of **five**. 9–10 show the rice Episode third, after the shipping container. 11→12→13 switches to Commute and **plays** rice, 1/3, Pause with advancing elapsed time. The two Episodes share MH. Entries and switch both log IME false. On F, 14 collapse exposes Search, 15 reopens the player and 16 reaches Commute Entries again without the IME. A single silent MP3 supplies the measured 37:20 even for different feed lengths. Neither audio fidelity nor a real metadata fault follows.

### Settings, including the two different histories

- **Replay** — light/50 and dark, large/33 show the protocol 11 limitation. Volume boost remains available. “Audio effects unavailable”, upgrade advice and “Off · Server update required” explain the gated rows. No upgrade was performed.
- **Standalone** — settings/01,02a,b,c-before and -after and settings.log show Volume boost, Normalize volume and Mono audio each enabled and checked false→true, with named On confirmation and Undo. The script taps each again. The next before frame and 03 show the preceding switch off and its Off message. These are independent toggles. 03→04 reaches empty Listening stats, “Find something to play”. 05–07 show Settings again, dark then enlarged. In the continued audio/01–08 and audio.log only P opens 02-trim, Off selected, Done visible. T/F resume already past Trim at Normalize. All reach the Listening row, empty stats in 05 and return to Settings for 06–08. A skipped tap is untested in that run.
- **Fresh trim** — trim/01–03 shows Off, then a sheet with “Trim silence”, the same “Shorten long pauses without changing speech speed.” as the row, and a concrete 2-second example becoming 1.5, 1.2 or 0.8 seconds. Off is checked above Gentle, Balanced and Aggressive. Done is available. Gentle applies and closes immediately. Row now says Gentle, message “Changed Trim silence to Gentle”, Undo. 04 scrolls the row completely away on P/T. On F only y292–312 of the heading remains, with value and explanation still in view. 05 Ctrl+Z and 06 Ctrl+Shift+Z return the full row, first Off with Redo, then Gentle with Undo. The shared heading, quieter value and explanation remain distinct.
- **Further reveal** — reveal/01 and 03 show **no** Trim row on any target. 02 and 04 respectively bring Off and Gentle fully back. Row tops 304 / 176 / 292, heading tops 346 / 208 / 331 and heading-to-value gaps 21 / 16 / 20 px. Each equals about 8 dp of separation. “Restored Trim silence to Off” and “Restored Trim silence to Gentle” agree with the result.
- **Two sequential taps** — reveal/05–09, XML bits in Normalize, Mono order, read **11 → 10 → 00 → 10 → 11** on every target. The last tap's visible feedback is Mono On. Undo names Mono Off then Normalize Off. Redo names Normalize On then Mono On. Redo appears with each Undo result and Undo with each Redo result. The toolbar can simultaneously offer another step, e.g. Undo Normalize at 06 or Redo Mono at 08. Row tops hold at 568 / 378 / 538 and 1073 / 726 / 1008. The original tree sufficed for both taps. No timing or concurrency inference.
- **Device settings** — reveal/10–12 Resume with context changes On → Off → On, tops 1265 / 872 / 1186. 13 right sheet has Play selected, 14–16 right becomes Star → Play → Star. 17 left starts on Star, 18–20 becomes Play → Star → Play. Right stays Star through the left edit. Both Star in 14 and 19 is a valid intermediate state. Right/left row tops stay 1579/1779, 782/935 and 1404/1590 within the returned lists. Messages name the direction and resulting value, “Changed” on edit and “Restored” on traversal with the inverse action. The deliberate scroll to the gestures group accounts for the new viewport. Logs and frames reach 20 for all three.

### Accessibility and contrast

I checked control subtrees including descendants, disabled states and clipping across the inventory. A blank wrapper with a named label in its own merged subtree differs from an unrelated label nearby. Counts below are **occurrences**, including repeat frames, excluding OS controls. They are not counts of unique widgets.

| Tree check | P | T | F |
|---|---:|---:|---:|
| Emulator app clickables including disabled | 3449 | 4832 | 5164 |
| Enabled | 3427 | 4813 | 5144 |
| Empty self and subtree, edge-clipped | 14 | 6 | 14 |
| Established fully exposed action missing its name | 0 | 0 | 0 |
| Sim shown clickable nodes examined, including diagnostic | 1249 | 1717 | 1680 |
| Sim empty including descendants | 0 | 0 | 0 |

P has 18 px slivers at the bottom in settings/01,02a,b pairs and trim/01,03, 23 px in reveal/01 and 25 px in 14–16,18–20. T has 6 px in large/21,25,27, 25 px in fallback/6,8 and a row starting y846 under an IME beginning y864 in 5a. F has y1341–1458 crossing the IME at 1372 in editing/10 and fallback/5, then bottom fragments y2072–2152 in trim/05–06 and reveal/02,04–12. The underlying text can drop out of a clipped tree. Whether an assistive user can focus an anonymous fragment is unresolved.

Play from here and Pause Episode are separate Android Buttons. Entry time lines expose Playback Position progress bars. The expanded SeekBar has a Position child and a time state description in source. Its reported height is 116 / 88 / 107 px, roughly **44 dp**, in P player/02 and T/F player/05. `PlayerPresentation.kt` around 557 requests at least 48 dp. The semantic rectangle alone cannot establish a touch miss. The mini player includes podcast, Episode and “Entry 1 of 4” in the name and the Playlist button names Default and the remaining count. Settings switches and option rows can export generic checkable Views with named children. Checked state tracks each change. Source gives switch, radio and selection roles and explicit separate icon semantics in `EditorComponents.kt` and `PodListScreens.kt`. Live TalkBack grouping, spoken value and order remain unverified.

I sampled solid foreground and adjacent backing pixels, using linearized sRGB relative luminance and (lighter + 0.05)/(darker + 0.05). Thresholds are 4.5 for ordinary text and 3 for large text and required graphics. Disabled and decorative pixels excluded. Representative values from sim light/dark/11, P player/02, settings/01, feedback/01,06–08,11a,12-dark-next, T/F behaviour/11-hover and fallback/1–2 are below.

| Use | Foreground / background | Ratio |
|---|---|---:|
| Light title, secondary on current, current label | 1b1b21/faf8ff · 46464f/efeffc · 2b50c8/efeffc | 16.27 · 8.19 · 5.97 |
| Dark equivalents | e4e1e9/121318 · c7c5d0/1a1c23 · b8c4ff/1a1c23 | 14.35 · 9.99 · 10.03 |
| Inactive seek track, Play, off thumb | 777680/f4f3fc · ffffff/2b50c8 · 777680/e3e1eb | 4.07 · 6.81 · 3.46 |
| Duplicate error, light and dark focused Find Episodes, hovered Play | ba1a1a/faf8ff · 171b2c/cacde4 · dfe1f9/535669 · 1b1b21/d8d7de | 6.13 · 10.87 · 5.61 · 11.99 |
| DF and MH generated initials | ffffff/274baa · ffffff/874021 | 7.86 · 7.54 |
| Blue on surface before and during contrast request | 2b50c8/faf8ff → 002781/faf8ff | 6.46 → 12.40 |

Excluding top 140 and bottom 120 px, feedback/06→07 changes 47,668 / 39,556 / 60,323 pixels. Comparing restored 08 with 06 gives **zero** changed pixels in that region on each. This is a rendered response. No sampled failure. This does not test every combination of contrast, theme, publisher art and system overlay.

### What the tests and implementation establish

Each profile's `tests.txt` reports 8 UiStabilityTest and 1 SheetFeedbackTest passed. In `UiStabilityTest.kt` roughly 79–94, 112–147, 165–211 and 351–432, assertions cover a partially visible Played condition retaining name/state and operating through Android, enlarged Add context and placement targets, invalid Sleep disabling submission, Play and next-row bounds across first progress at three sizes, separate clickable button names, roles and focus in merged/unmerged and Android trees at both scales. The Played condition has special semantics. It cannot clear the unrelated clipped-row question. `SheetFeedbackTest.kt` 91–113 checks an artificial light 1× Appearance sheet, excluding stale feedback, keeping the new action visible above Done and avoiding overlap. It does not prove every real modal combination.

The supplied `checks/TEST-*.xml` total 63 suites, 669 tests, zero failures, errors or skips. `AdaptiveLayoutTest.kt` includes 89. Around 1215, 1242, 1360 and 1711–49 it checks side bounds, off-centre folds, scrolling and split transport. Around 1458–99 it completes delayed work, checks replacement of stale actions and retention on same-revision refresh. Around 1615–44 a synthetic 360 × 220 viewport keeps a visible target still and scrolls clipped or absent items into view. These controlled assertions apply to the tested configurations.

- `PodListScreens.kt` 772–824 anchors Entry actions to the top and reserves 4 dp even before progress. `BrowsingState.kt` stores keys, offsets and tabs. These explain why wrapping, the first tick and Back preserve context.
- `SearchScreen.kt` 29–43,86–98 keys work to query/revision, debounces lookup 150 ms and uses IO. `FormDraftState.kt` 24–68 compares submitted snapshots and per-key versions before clearing or reloading. `MainActivity.kt` 94–124 and `HistoryActions.kt` 153–164 protect field editing shortcuts. This reduces stale writes. The lookup delay does not measure key echo. A deliberately delayed completion while editing again remains N/O.
- `AppModel.kt` around 239 serializes reversible changes with the edit lock and IO. `HistoryActions.kt` 72–112 rechecks the expected step inside the lock. `SettingsFeedback.kt` derives a single changed setting from the inverse. `SettingsRows.kt` 34–49 uses route, key, token and viewport to reveal it. The layout calculation could miss a floating obstruction if its insets change independently. No obscured target here. Queuing under sustained input needs measurement. No stall was established.
- `SheetFeedback.kt` 33–76 gives the active sheet its own feedback and edit messages priority over sync. `SubscriptionRefreshStatus.kt` 72–96 suppresses a duplicate history action. This explains the toolbar handoff and the wording discrepancy below.

## Cross-screen inventory

“None” means none seen in this flow. Plain text below means dark on light or light on dark. Secondary text is the quieter on-surface variant. **Bar** means an inverse snackbar with light text and contrasting trailing action in light mode, above transport/navigation or the available bottom edge. **History** means a named curved-arrow toolbar action when the same action isn't in the bar. **Blue** includes the lighter dark-theme primary. **Sheet** means modal surface with handle, right-aligned to the working pane where wide. These conventions supply the placement and color in each cell.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Start / connect | Populated Views replaces form | None | Local/server choices in body | None | Start explanation in body | None | Filled Start, then Check and connect below field | Secondary HTTPS example and per-server Library advice inline |
| Views / Library | Selected marker and fill in split view | None | None | History when available | Inline “No Subscriptions yet” and Add | None | Top trailing +, row opens detail | Numbered Getting started, Hide at top, OPML hint beside empty Library |
| Podcast / Episode / View | Progress line and time in row | None | Add sheet below | History | None | None | Row Add and Play trailing, detail filled Resume above actions | Count and filter summary near heading, notes under actions |
| Search / Add podcasts | Inline result count below query | None | None | History for edits | Find podcasts prompt below field | None | Top field, blue Save as a View or Find podcasts below | Podcast name and URL example below field |
| Add to a Playlist | Bar “Added 1 Entry to …” | None | Sheet radio list with Episode context | Bar Undo then History | None | None | Bottom trailing Play next / Play last | Secondary progress assurance beneath existing destination |
| New Playlist / View | Bar “Created Playlist …” | Red inline duplicate under Name | None | Bar Undo then History | None | None | Footer trailing Create, beside Name in short landscape | Live matches beneath View conditions |
| Playlist / History | Bar “Moved … to Trash” or “Restored …” | Inverse bar sync warning and Try again | None | Bar Redo or Undo then History | “No History yet” with Show Entries or empty queue with Find Episodes, in pane | None | Play at trailing side of Entry, pencil top trailing | Active, count and retention summary above tabs |
| Player / Entries | Play changes to Pause, fraction and time update | None | Switch and play sheet lists counts | History for queue changes | None | None | Filled central transport, Switch Playlist by queue heading | Skip seconds in glyphs, Episode date/duration and count below transport |
| Sleep | None | None observed in strip | Sheet presets and Minutes | None | None | None | Start timer by custom duration | Inline End of Episode alternative |
| Settings / Trim / swipe | Bar “Changed … to …” or “Restored … to …” | None | Sheet single choice, applies on tap | Inverse in bar, other step or later action in History | None | Inline gated audio group with update reason, no modal | Switch at trailing side or whole value row, Done below sheet choices | Secondary consequences below row, 2-second example above Trim choices |
| Stats / help | Period values above chart | None | None | None | “No listening yet” and Find something to play in pane | None | Chart day controls or empty-state action, Done on shortcut sheet | Chart help beside heading, shortcut meanings with key pairs |

**Mismatch** — Settings and Playlist history use different descriptions for a future reversal. See finding 1. The issue affects the action name and therefore discoverability even with correct bar feedback. Distinct remedies for inline validation and global sync are appropriate. “Now Playing” while active and “Current Entry” while paused describe different states. Right-pane sheets and a shared app-wide history slot serve different scopes. I found no sibling primary-action placement mismatch.

## Checklist

All 81 core IDs counted once per target. Mac and web extensions and generative-feature readings are outside this Android audit. Source passes cover the stated implementation only. Coverage divides passes plus failures by all applicable items, including N/O.

| Target | Pass | Fail | N/O | N/A | Coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 52 | 1 minor | 23 | 5 | 53/76 = **69.7%** |
| Tablet | 53 | 1 minor | 23 | 4 | 54/77 = **70.1%** |
| Foldable | 53 | 1 minor | 23 | 4 | 54/77 = **70.1%** |

| Verdict | IDs | Basis and limits |
|---|---|---|
| Pass | FLOW-01 FLOW-02 FLOW-04 FLOW-05 FLOW-06 FLOW-07 | Geometry table, editing/10–12, feedback/01–05 and 09–13, fallback/2a–c, paired pane tops and stats tiles. No unrequested core movement over 2 dp, abandoned focus, hidden follow-up, empty shell or relocated primary action in the strips. The guide leaves by Hide. |
| N/O | FLOW-03 | Snapshot guards and synthetic races cover parts. No end-to-end late completion over new typing. |
| Pass | KEY-04 KEY-08 | Focus paths and Ctrl+F typing above, plus feedback/17 teaching Ctrl+F/P/A/Z/Shift+Z and field precedence. |
| N/O | KEY-01 KEY-06 KEY-07 | No full keyboard-only circuit, international layout or complete scrolling-key probe. |
| Pass | DLG-01 DLG-02 DLG-03 DLG-05 DLG-07 DLG-09 | Reversible creation avoids alert friction. IncomingContent notification explanation has specific title, Continue and Not now. Delete is a separate red action in PlaylistSettingsScreen and ViewEditor. Done with Android Back, contextual action menus, preserved queue on dismissal. |
| N/O | DLG-04 | Dismissal seen, destructive Esc path untested. |
| Pass | CTRL-02 CTRL-03 CTRL-06 CTRL-07 | Selection checkboxes, persistent Name, address and Minutes labels, scoped search without visible history, row menus beside direct Play/Add. |
| N/O | CTRL-04 CTRL-05 CTRL-08 | Duplicate handling and invalid Sleep covered, numeric locales untested. No press-frame pass. SettingsScreen 110–123 and AndroidDownloads 250–308 provide progress, Stop or Cancel, but no long live run to verify accuracy and cancellation. |
| Pass | LIST-01 LIST-02 LIST-03 LIST-04 LIST-06 | Feeds are Android lists. ListeningStatsScreen supplies a Day and Time listened table with separate aligned rows. ViewEditor 190,255 offers sorting as a panel. Directory marker, selected tabs, radio choices and selection checks persist. |
| N/A | LIST-05 | No persistent expanding outline. |
| N/O | LIST-07 | Tap and Ctrl+A seen. No attached-keyboard arrow circuit in the rows. |
| Pass | DATA-01 DATA-04 DATA-05 | F6 and genuine F9 preservation, F10, trim and reveal including two steps each way and scrolled-away recovery. |
| N/O | DATA-06 | Reopened editor and saved anchor implementation, no comparable nonzero scroll and pane selection across confirmed death. |
| Pass | DRAG-01 DRAG-03 | Source evidence. EntryDragging 94–215, AppModel 48–49,284 onward give reordering and inverse with separate Move commands. SettingsScreen 158 onward accepts OPML with file selection and review before applying. |
| N/O | DRAG-05 DRAG-06 PTR-03 PTR-04 | Autoscroll and tooltip code exist. No live drag, cursor-shape series, or established tooltip display. Larger-device hover and context menu counted separately. |
| Pass | APPEAR-03 APPEAR-04 APPEAR-09 APPEAR-10 | Tested Android theme and system contrast response, measured pairs above, consistent skip, overflow and transport symbols, outlined fields and filled actions. No evidence of a variable text background in these samples. |
| N/O | APPEAR-05 APPEAR-11 | No motion-off or frame sequence through loading. |
| Pass | TYPE-02 TYPE-03 TYPE-05 TYPE-06 TYPE-07 TYPE-08 | Regular through bold, sp and reflow. MainActivity around 224 uses 16/24, 14/21, 12/18. P/F reveal/14 import help has about 53–62 characters on full lines, T probes/20 guide about 65–73. Normal sentence emphasis and typographic quotes throughout. |
| Fail · minor | COPY-01 | Settings history labels describe the past change in both directions. The Playlist equivalent names the next action. See finding 1. |
| Pass | COPY-02 COPY-03 COPY-04 | Duplicate cause at field, sync status with remedy, empty paths to Add, search or playback, sentence-case controls with consistent domain nouns. |
| N/A | COPY-05 | No generated content. |
| Pass | AX-01 AX-02 AX-05 | Exposed controls in the tree census, checked and selected states, named icons, bar plus text and checks, visible time, paused launch and explicit transport. AX-01 is bounded to observed complete controls. |
| N/O | AX-04 | Move menu, selection and separate actions exist. Switch Access and Voice Access operation untested. |
| Pass | START-02 START-03 START-04 START-05 START-06 | Guide Hide, Settings re-entry and persistent database path in GettingStarted.kt 19–24. Inline examples. Download-specific permission via IncomingContent.kt 40–45, strings.xml 526 “Allow notifications to see download progress and stop a download.” Local start without sign-in. |
| N/O | START-01 | Useful initial screens, no timed launch or intervening load trace. |
| N/A | START-07 | No account creation. |
| N/O | EDIT-02 EDIT-05 | R/Delete, field handling and share source do not establish clipboard behavior or representations. |
| Pass | WIN-03 TOOL-06 SET-01 | Actual rotations and IME, collapsible player reopened from mini, guide recoverable, global Settings distinct from Playlist and Subscription options. |
| N/A | SIDE-03 | Adaptive panes switch with size. No user-hideable sidebar. |
| N/O | RESP-01 RESP-02 FOOT-02 | No five-run p75 input series for 200 ms, 1 s and 10 s thresholds, two-frame typing or continuous tracing for <5 ms hitch time/s. No representative physical long list. |
| P N/A · T/F Pass | SIDE-04 | No simultaneous navigation/detail in tested P windows. T/F light/11,31,41 keep the opened parent marked through drill-in. A root preview alone doesn't select a row. |

## Android comparison and platform signals

I opened the local examples below and used Sol's written Android grades for reported reference measurements. No matching current Google phone podcast screen is in this set, so that exact comparison is N/O. These are task and density comparisons, with no behavior inferred from reference stills.

- **Phone** — `android-phone/niagara/02-home-plum.jpg` uses a common leading edge and legible primary labels to make repeated selection effortless. PodList light/41 keeps art and title axes, but the date, progress and time line asks more of the eye. `android-phone/buzzkill/01-pick-action-top.jpg` puts a consequence with each choice at about 5.20:1. Trim's shared example is compact and readable but requires matching three numbers back to the rows. PodList's simpler radio marks and leading text keep four options and Done together.
- **Tablet** — `android-tablet/google-calendar/02-week-with-month-pane.jpg` (2024) gives about 69% to the week and 31% to context. PodList keeps its detail text column at 560 dp, making long lines manageable. A substantial field of blank space can separate targets from feedback. `android-tablet/solid-explorer/01-selection-context-menu.png` reinforces selection three ways, with metadata around 4.82:1. PodList probes/03 combines count, checks and fill with stronger secondary contrast and unobscured list commands.
- **Foldable** — `android-foldable/google-calendar/01-month-with-event-detail.jpg` (2025) gives month and detail roughly 46% each. PodList's expanded split is similarly balanced, with a better visible link from selected parent to detail through marker and fill. The cover trades that relationship for a full-width queue. Calendar's quiet low-contrast chips are a caution here. PodList's current label reads at 5.97:1 even on tint. Normal-size icons hold consistent weight, while enlarged Episode metadata wraps at a separator.

No observed imported platform idiom or Foreign signal. **N** = Native, **A** = Adapted, **N/O** = unobserved, dash = outside target. Evidence combines screenshots (S), supplied Android runs including trees/logs (R) and frozen code (C). Partial observations are named.

| Signal | P | T | F | Evidence |
|---|---|---|---|---|
| L1 navigation | N | N | N | S/R. Three equal bottom destinations on P, cover and compact T. Rail on large windows, Up on inner routes, actions in app bars. |
| L2 visual language | A | A | A | S. M3 sheets, tabs, icons and snackbar with PodList blue, custom skip numbers, progress and artwork. |
| L3 density, frame, text | A | A | A | S/R/C. 12 sp and up, 48 dp queue buttons, 200% wraps, IME-clearing footer, gesture clearance. Seek hit extent unresolved. |
| B1 system navigation | N | N | N | R/C. System Back peels IME, selection, sheet and detail. AdaptiveFrame and PlayerPresentation use BackHandler and predictive player handling. Full predictive gesture animation N/O. |
| B2 preferences and access | A | A | A | R/C. Light, dark, System default, scalable labels, contrast response and tree census. No locale switch or live TalkBack pass. |
| B3 surfaces and lifecycle | N | N | N | R/C. F9, Android chooser for sharing, download notification channel and contextual permission path. Real chooser targets, permission refusal and notification delivery N/O. |
| L4 use of window | — | N | N | S/R. T directory plus capped detail and T multi-region player. F narrows directory as text grows, divides queue and transport. Sheet follows working side. |
| B4 input parity | — | A | A | R. Visible Tab and reverse traversal, Ctrl commands, hover and right-click. Keyboard attachment and tooltip timing N/O. No zoom canvas or pen task here. |
| B5 windowing and transfer | — | N | A | R/C. T real freeform shrink and restore, caption clearance. F reflows through different bounds. Reordering and OPML targets in source. F independent desktop resize and real cross-app drops N/O. |
| B6 connected display | — | N/O | N/O | No transfer to a separate display. A fold transition cannot establish this. |
| L5 fold-aware layout | — | — | N | S/R. Book and tabletop geometry separates both player and Library at the fold. Lower list scroll checked. |
| B7 continuity | — | — | N | R. F6 draft, ongoing time and Pause, Deep Field and Default retained on the named Pixel 9 Pro Fold. Exact caret, deep scroll across closure and hardware feel N/O. |
| B8 cover and inner | — | — | N | R. 443 dp cover with bottom destinations and 852 dp inner with rail and directory. Dark, enlarged and retained-query cover probes. |

## Scores

Scores are independent judgments. The anchors are Broken 0–2.9, Weak 3–4.9, Competent 5–6.9, Strong 7–8.9 and Exemplary 9–10. All scores below are **Strong**. The evidence explains what lifts each beyond a generic implementation and what keeps it short of a reference example. Behavioral conclusions are partial where the checks above remain N/O.

**Caps for each target** — No observed blocker or major failure triggers the 4.9 or 6.9 ceilings. COPY-01 affects Clarity without a numeric cap. No FLOW ceiling applies to stability. The lowest stability band limits Consistency & polish to **8.9** each. No other category is capped. Dark/13–15 keeps the same first and second Play origins as light. At 200%, large/13–15 keeps first Play at (912,772) / (2302,453) / (1920,726) with the next at y1299 / 709 / 1213, all unchanged. Stability includes the small history-language mismatch. Enlarged and dark strips do not repeat every light validation, reveal or failure transition.

### Android phone

| Category | Score | Evidence and limiting detail | Principle |
|---|---:|---|---|
| Typography | 8.2 | Queue titles and 14/21 supporting copy survive enlargement. At large/02 the Episode duration starts a second line with a stray separator. | Accessibility, craft |
| Hierarchy | 8.4 | Clear Resume and one dominant filled Play. In the mini bar the ordinal carries much of the identification burden with repeated art. | Visual hierarchy |
| Spacing & density | 8.0 | Stable 48 dp actions and 16 dp edge. At 200% only two whole queue items fit before part of the third, and the bottom player grid is uneven. | Adaptability |
| Color & contrast | 8.7 | Strong dark metadata and visible contrast response. Current and navigation fills are subtle, helped substantially by the stripe and text. | Accessibility |
| Iconography | 8.0 | Skip numerals, Play and overflow scan well. The small queue and Add-with-lines icons need context, especially next to art alone. | Conventions |
| Consistency & polish | 8.3 · stability 8.6 light / 8.5 dark / 8.2 large | Fixed rows, IME-safe error correction and clean snackbar handoff. History wording and uneven large metadata reduce finish. | Stability, craft |
| Clarity | 7.6 | Excellent guidance for duplicates and insertion. MH repeats across two different Episodes and the future Undo result takes interpretation. | Plain language, recognition |
| Platform fit | 8.5 | Looks 8.4, Behaves 8.6, weighted 25.6/3. Compact navigation, Back and process recovery are persuasive. Seek extent and assistive behavior unresolved. | Conventions |
| Interaction & feedback | 8.4 | Ctrl+F receives typing without a tap, two edits reverse independently and the toolbar remains useful. The next setting value isn't explicit before invocation. Latency unmeasured. | Feedback, forgiveness |
| **Overall** | **8.2** | Finding, inserting and resuming feel at home in a compact Android window. Distinguishing same-show Entries at a glance is the main constraint. Clarity 7.6 gives a 9.6 ceiling, nonbinding. | Task fit |

### Android tablet

| Category | Score | Evidence and limiting detail | Principle |
|---|---:|---|---|
| Typography | 8.5 | 560 dp field and reading width, clear paired headings and enlarged queue. Guide copy leaves short “ready.” and “your own.” endings. | Readability |
| Hierarchy | 8.6 | Open parent and current Entry remain distinguishable, queue and controls coexist. Both top bars and the shared history button compete slightly for attention. | Visual hierarchy |
| Spacing & density | 8.4 | Four normal Plays on an even 86 dp pitch, capped sheets and well-used landscape. Generous whitespace separates Settings from its global feedback. | Adaptability |
| Color & contrast | 8.7 | Contrast request changes actual strokes and text. Muted split selections rely on their additional edge mark. | Accessibility |
| Iconography | 8.2 | Sliders distinguish subscription scope from the app gear, and the pointer reveals Play. A curved arrow over the other pane needs its description. | Discoverability |
| Consistency & polish | 8.5 · stability 8.7 light / 8.6 dark / 8.4 large | Directory reappears correctly after 388 dp window and 800 dp portrait, stable queue and focus. Shared history wording is less predictable than the geometry. | Stability |
| Clarity | 7.9 | Adjacent context helps identify Episodes. Offscreen changes are revealed, but prospective setting values and the scope of an arrow above Views require reconstruction. | Plain language |
| Platform fit | 8.8 | Looks 8.8, Behaves 8.8, weighted 26.4/3. Real captioned resize, appropriate column widths, keyboard and secondary click. Tooltip and external-display experience remain open. | Conventions |
| Interaction & feedback | 8.6 | Select all, visible focus, toolbar recovery and two-step reversal work. Global history is spatially remote from the changed row. | User control, feedback |
| **Overall** | **8.5** | The strongest simultaneous browsing and listening layout. The distance and ambiguity between a local change and the shared reversal command hold it back. Clarity 7.9 gives a 9.9 ceiling, nonbinding. | Task fit |

### Android foldable

| Category | Score | Evidence and limiting detail | Principle |
|---|---:|---|---|
| Typography | 8.2 | Enlarged cover preserves the long shipping title, inner type reflows. Enlarged player leaves a trailing dot before the duration wraps. | Accessibility, craft |
| Hierarchy | 8.4 | Logical art above controls in tabletop, stable parent in book. Removing art for Entries on the narrower split shifts reliance to the row marker. | Visual hierarchy |
| Spacing & density | 8.3 | Lower list scrolls independently and avoids hinge. The enlarged rail grows from 195 to 296 px and puts pressure on the two remaining columns. | Adaptability |
| Color & contrast | 8.7 | Same legible light and dark current markers and focus, generated art differentiated by shape. Pale fill alone would be weak. | Accessibility |
| Iconography | 8.1 | Cover transport remains familiar on opening. Document and queue glyphs rely heavily on supporting metadata in tight panes. | Conventions |
| Consistency & polish | 8.4 · stability 8.7 light / 8.5 dark / 8.3 large | Timelines, query and draft survive window changes. Offscreen and partly clipped Trim both return. The copy mismatch and enlarged wrap keep the finish uneven. | Stability |
| Clarity | 7.7 | Cover has the correct single query and count. On switching Playlists two MH Episodes share art, duration and next count. Date and ordinal matter disproportionately. | Recognition, plain language |
| Platform fit | 8.8 | Looks 8.7, Behaves 8.9, weighted 26.5/3. Real two-sided posture layouts and uninterrupted progress on the emulated profile. Physical transitions, attachment and desktop mode remain unverified. | Conventions |
| Interaction & feedback | 8.5 | Selection, IME dismissal, playback and explicit reveal cooperate across the observed states. Focus on clipped fragments and actual hinge interaction remain open. | Feedback, user control |
| **Overall** | **8.4** | An effective adaptive player and browser, particularly the two working halves in tabletop. Quick recognition through a switch to another Episode from the same podcast is weaker. Clarity 7.7 gives a 9.7 ceiling, nonbinding. | Task fit |

## Ranked findings and next step

**1. Minor copy defect · all targets · Settings history · COPY-01, plain language.** Compare `reveal/{phone,tablet,fold}/01-before-undo.png` and `03-before-redo.png` with their XML and `feedback/04c-after-snackbar` plus supplement/20. All three expose “Undo: Changed Trim silence to Gentle” and “Redo: Changed Trim silence to Gentle”. The prefix changes but the same value follows it in both directions. Undo actually restores Off. The action is named and works, so this is neither an AX blocker nor lost history. The Playlist label already describes the consequence. `HistoryActions.kt` 93 retains the original description for both directions and `SubscriptionRefreshStatus.kt` 88–96 special-cases Playlist creation. For a single-setting inverse, derive localized prospective labels from the state to be applied, e.g. “Undo: Restore Trim silence to Off” and “Redo: Set Trim silence to Gentle”. Keep the generic description for multi-setting edits. This is the first shared change I would test.

**2. Design constraint with a recognition cost · all players · clarity and accessibility.** Compare `fallback/<target>/2-expanded.png` and `12-switched.png`, plus 2-mini and 10-queue. MH, 37:20 and “2 next” are identical across shipping and rice. Date changes Nov 3→6, fraction 2/4→1/3, Playlist changes and the accessible description is specific. The feed-level art key correctly carries across the app. The trouble is distinguishing Episodes by that art alone. Keep the art and owner rule. Make the existing Episode date easier to scan alongside the ordinal, with an explicit route to the marked queue row. No artwork replacement or visible names.

**3. Minor visual polish · P/F enlarged player · craft, TYPE-05 still passes.** In `phone/large/02-f4-02-expanded.png` the duration starts “· 37:20”. In `fold/large/02-f4-02-expanded.png` the previous line ends “Nov 5 ·”. Episode and Entries start at the same y but their extents differ by 98 and 91 px respectively. A flat, centered metadata string breaks where space runs out. Give date and duration a deliberate second line when needed, keeping their separator inside that line. Preserve a single spoken action. No essential text is lost.

**4. Verification risk · all targets · AX-01 and L3.** The 14 / 6 / 14 clipped occurrences and approximately 44 dp SeekBar export described above warrant a targeted accessibility pass. Compare `settings/phone/01-enabled`, `fallback/tablet/5a-key-r`, `reveal/fold/02-undo` and the player rectangles. Lazy viewport clipping can remove descendants from ordinary merged rows. Test accessibility focus at the boundary, then the seek target at ±23 dp. Only if reachable without a name, move the action label and state to the interactive parent as for Played. Only if hit testing confirms a miss, enlarge the input area without thickening the track. The evidence establishes neither an unnamed fully visible action nor a failed touch.

### Highest-impact comparison for each target

These are proposals. The review ends at recommendations. The nearest contrasts are INTER-04 and INTER-09 for durable, named feedback, TYPO-07 for enlarged content and HIER-04 for preserving context. No exact anti-pattern is established. In particular “Toast-and-vanish” would misdescribe the working history handoff. Borrow Things' clear relation between state and next action and BBEdit's precise command naming.

| Target | One comparison to make | Better result and regression guard |
|---|---|---|
| P | Put the current 200% player beside one with “Episode” above “Nov 5 · 37:20” in the same action when wrapping is necessary. | Date remains recognizable across the two MH captures, no isolated separator, no third line or loss of Entries. Compare 100% too. Improve Clarity and Typography without shrinking hit areas or pushing transport below the fold. |
| T | Compare the history action over the directory at x592 with the edited Trim row beginning x1236 in reveal/01–04. Keep the slot fixed and make its tooltip and accessible label name the resulting value. | Someone looking at the opposite pane can predict Off versus Gentle before activation. Verify 06 and 08 still distinguish the two available history steps. Improve Clarity and Interaction without moving the toolbar or widening the reading column. |
| F | Compare the current MH switch with a version grouping publication date and ordinal within the existing expanded player metadata, leaving the compact ordinal on the cover and the current row in Entries. | Tell Nov 3, 2/4 from Nov 6, 1/3 through cover→book→tabletop and back, even with identical art. Expose the same identity once to TalkBack. Improve Clarity without duplicate badges, enlarged overflow, lost queue position or intrusion across the hinge. |

Keep all four owner choices. Verify changes with the same light, dark and enlarged steps and inventory before accepting them. Highest remaining evidence gaps are live assistive traversal, physical hinge and connected displays, predictive gesture animation, adverse sync while typing, keyboard-only completion, tooltip persistence, drag/drop, timed response and scrolling on hardware, actual playback and production sync, and release footprint. This debug fixture cannot establish those qualities.
