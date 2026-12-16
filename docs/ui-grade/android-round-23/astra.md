| Calibration, scored first | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things, project headings | 9.2 | 9.3 | 9.2 | 8.0 | 8.5 | 8.9 | 8.6 |
| BBEdit, menus and shortcuts | 7.7 | 7.7 | 8.2 | 6.6 | 6.5 | 7.3 | 7.5 |

I opened `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png` before PodList. Things' roughly 28 pt pitch, quiet sidebar and blue section starts make the list legible at a glance. Its trial cue recedes too far. BBEdit makes roughly 20 pt rows and two related panes easy to track, but several names end early, the small icons carry a lot of detail and the assignment hint is faint. These calibrate the scale. Android sets the conventions below.

# PodList Android · independent audit · Astra · round 23

## Frame

- **Task** Find an Episode, decide whether to play or queue it, then manage listening without losing the place or draft.
- **Targets** Pixel 7 phone (P), Pixel Tablet (T), Pixel 9 Pro Fold (F). In that order throughout. Android core checklist and target additions in UI_Guidelines `05ce726`. Mac and web extensions are N/A by target.
- **Era** Current Kotlin/Compose debug 0.1.0 based on `f98800b0`, min 34, compile 37.2, target 37, BOM 2026.09.00, Material 3 1.4.0. API 36 Android 16 Google APIs x86_64 SwiftShader emulators, English, light/dark 100%, light 200%, light contrast excursion. API 37 Android 17 APKsim for flat settled visuals. Expressive is optional.
- **Posture** Transient picking and transport, background listening, longer focused sessions for library and queue maintenance.
- **Audience** Perpetual intermediate listeners, plus a newcomer facing an empty Library. The frequent decision is which Episode plays next.
- **Nearest exemplar** Things for low-friction lists, context and reversible work. Niagara, BuzzKill, Google Calendar and Solid Explorer supply the Android visual comparisons below.
- **Character** Keep the owner's three equal destinations (Views, Playlists, Library), View terminology, PodList blue (#2B50C8 seed) and artwork-led players without visible podcast or Episode names. Keep the distinctive leading mark and explicit current/playing distinction. No category excluded.

## Flows

### Evidence key and scope

Root `podlist-grading/android-23/`. I inspected **658 distinct PNGs** with the corresponding inventory, using reduced contact sheets in sequence, then original pixels and native-size regions for detailed checks. No screen judged from a tree alone. This is not 658 full-resolution visual inspections. I checked the APK hash against the brief (dadc707f…9587c4), the four manifest digests and every listed file hash. All matched. Same APK, local fictional replay and silent media throughout. I used the frozen runs, no new execution of the app.

Exact image key below. Each token means the complete matching PNG stem in `inventory.tsv` under that folder, including the hyphen and descriptive suffix. Ranges include each integer, letter suffixes are explicit. S means `sim/{phone,tablet,fold}/` with Compose JSON. E means `{phone,tablet,fold}/` with UI Automator XML. Bare folder references below mean E unless marked S. All three targets unless qualified.

| Set | Images opened |
|---|---|
| S, 59 each | `setup/01–03`, both `light/` and `dark/` 00, 10–20, 30–38, 40–44, 50–51 |
| E totals 155 / 159 / 167 | `setup/01–03`, `light/00,10–13,12b,15–23,20b,30–38,40–44,50–51`, `player/01–07` |
| E appearances | Each of `dark/` and `large/` 01–07, 10, 12–15, 20–28, 30–33 |
| E transitions | `behaviour/00–10` on P and T. F uses 00–02, 05–06, 09–10 and both 03 and 07 with -0-book, -1-tabletop, -2-closed, -3-flat. T and F also 11-hover and 11-right |
| E forms and recovery | `editing/00,02–07,10–15,20–26`, `lifecycle/00–03`, `feedback/00–11` |
| E probes | `probes/00–10,20–24`, also 11–12 on T and F, 01b, 01c, 05a, 05b on F |

**Pairing.** 177 visual, 280 platform, 36 reference, 165 control, zero fallback or diagnostic frames. I compared each device's S → E pairs in order, setup 03→03, light 11→11, 15→player 02, 16→player 03, 32→32, 41→41, 50→50, dark 12→12, 15→02, 36→26, 41→31, 50→33. Re-found all 93 named bounds in the original trees and recomputed the maximum absolute edge difference divided by density. 31/31 per device, maxima **0.381 / 0 / 0.410 dp**, under 2 dp. The same actions and line breaks survived. Extra Undo in S after switching theme, clock, elapsed values and isolated state shading such as F dark Skip outro do not change the layout decision. No other material discrepancy warranted substitution. S supplies settled default-size content only. Each behavioural comparison stays within its E strip, including references as endpoints, without awarding a second visual score. I excluded S system edges and any inference about a hinge there.

### What the actions actually reached

| Strip | Observed result |
|---|---|
| Start, S setup 01–03, E setup and probes 20–24 | Start on this device leads the two choices. Connect opens an HTTPS address, example, private-network guidance and a disabled Check and connect. Populated Views has New this week, Under 30 minutes and Starred. Separate local profile has a dismissible three-step Getting started card, Add podcasts, empty Library and a name/feed field. Back at 23 leaves the field on screen with IME dismissed. Local Playlists has Default and Trash. No real server or subscription established. |
| F1, E light 10–23, dark/large 10,12–15 | Default has four Entries, initially the second (Market Hours) current. Play from here on the first changes the leading mark and label to Now Playing, artwork to DF and mini action to Pause. **12b is paused before 13 expands.** Sleep, return, Entries, return, collapse, Entry menu, close, History, Timeline and Entries follow. In dark and large the destination already holds Default. No new 11 needed. First-row menu offers Add, Remove, unavailable Move up and available Move down. Back returns, 14 plays, 15 pauses. S 11–20 supplies corresponding static menu, paused player and subpages. |
| F2, light 30–38, dark/large 20–28 | Library groups by Download Rule. Stream → Deep Field (five Episodes) → The quiet edge of the solar system. Filled Play Now, then Add, Mark Played, Star, Download, notes and Playlist context. Overflow repeats Download next to Share Episode. Dismiss → detail → podcast → Add to a Playlist. The sheet names the Episode, marks Default active, offers Commute, Workshop and New Playlist, then Play Next or Play Last. Dismiss returns to the podcast and Back to directory. No add or share completion demonstrated. |
| F3, light 40–44, dark/large 30–33 | Under 30 minutes shows six Episodes, rule and shortest-first order. Inflation, explained with sandwiches opens the same Add sheet in light, then returns to the View and directory. S dark also shows the sheet. E dark/large 31→32 returns directly. No evidence of a failed Add there. Settings opens at 33. Light 50→51 returns to Views. |
| F4, player, dark and large 01–07 | Paused mini → expanded Now Playing with Default, seek, 15/30 skips, Play, speed, Sleep, Episode and Entries → Sleep (30 minutes, End of Episode, Start timer) → Back → Entries (switcher first, then queue) → Back → collapse. State and positions return. No timer start or seek tested. |
| F5, editing 00–07,10–15 | Views → Settings → Listening stats → Back twice → New View with Name focused, conditions, match count and commit/discard → return. Search the Library starts at 15, typing “quiet” gives one Episode and Save as a View. Dismiss keyboard, open detail, Back returns to the same query and result without demanding more input. Back returns to Views. |
| F6, editing 20–26 | Back from the remembered Playlist, New Playlist, type Weekend. Rotation on P/T and closing F retain the focused draft. Restoring the window and reopening preserve it. **extra.log still reports a PID after kill**, 4765 / 4956 / 5373. This proves background/reopen only. |
| F7, probes 00–05 plus F variants | Long press checks one Episode. Ctrl+A gives “5 selected” and checkboxes with contextual Add, Mark Played, Star and Download. Back clears selection. P/T scrolls move the first title up 55/63 px and pin Deep Field. F flat first title stays at y911, so no flat scroll credit. 01b–01c exercise half-open/reset. See actual tabletop scroll below. |
| F8, probes 06–12 | Default Entries → empty History explaining how to populate it, Show Entries → Listening Timeline with a review-before-Rewind explanation and time ranges → Entries. T narrows and restores, F closes and opens with Default intact. No Rewind applied. |
| F9, lifecycle 00–03 | Independent local Outdoors draft. In each lifecycle.log the pre-Home and pre-kill PIDs agree, then **11429 → none → 11647**, **11489 → none → 11703**, **14038 → none → 14270**. Reopened editor retains Outdoors, focus, keyboard and commit controls. This is the process-death evidence. |
| F10, feedback 00–05 | Restored Outdoors → Ctrl+A and Default → inline *There’s already a Playlist called “Default”.* with Create disabled → corrected Outdoors enabled → Enter creates immediately, no 03b. Ctrl+Z shows Undone and Redo. T/F show Default, Trash 1 and a choose prompt. P shows the prompt alone and a detached Settings tooltip. Ctrl+Shift+Z restores Outdoors, Undo and detail everywhere, Trash 0 on T/F. |
| F10, feedback 06–11 | After five seconds Undo remains in the toolbar. Secure contrast null → 1.0 → restored, with an empty filtered UI Mode line. Pixels confirm the response below. P retains Back focus, T/F change from Views at 06 to Back at 07 and stay there at 08. No Tab logged during this change. Then Tab → named Undo, Tab → Playlist settings, Shift+Tab → Undo on all three. |

### Geometry, stability and input

All coordinate pairs below are physical pixels, from the labeled XML controls or text indicated. P/T/F divisors are 2.625, 2 and 2.4375 px/dp. Same-window core tolerance 2 dp. Deliberate navigation, scroll, keyboard and posture changes are separate steps. These automated runs sample states after inputs. They cannot resolve intermediate frames or the 500 ms timing exemption for an ambiguous shift.

| E comparison | P / T / F |
|---|---|
| light 11→12→12b→19 | Mini Play/Pause top left stays (477,1967) / (1312,1414) / (1077,1926). First Play from here y moves 580→607→651 / 369→382→394 / 547→572→613 as current status and then progress appear. The next title moves **33.9 / 12 / 33.6 dp** from 12 to 12b. The new positions hold at 19. Dark and large 13→15 already have progress and the mini stays fixed. |
| light 31→35→37, 32→34, 41→43 | First podcast Play Now returns to (912,990) / (2260,697) / (1920,927). Detail Play Now text returns to (507,948) / (1769,665) / (1534,888). First View title returns to (168,517) / (1332,347) / (1211,491). Large 21→25→27 restores the first Play Now at y1618 / 1013 / 1511. |
| player and dark 02→04→06, then large same steps | Expanded Play unchanged at (393,1451) / (1848,713) / (1470,1007). At 200% unchanged within the run at (393,1417) / (1863,716) / (1036,1416). |
| editing 10→11→12→14, 23→25→26, lifecycle 02→03 | Search and respective draft top left stay (42,346) / (1236,208) / (1093,331). Save as a View adds 48 dp below Search. The count moves, the input and app bar stay put. Weekend at 24 moves to (601,85) / (320,208) / (39,347). Short P landscape puts actions alongside. |
| feedback 00→01→02 | Field top left and input focus hold. Field grows 70 / 52 / 64 px. Create button y **549→619→549 / 362→414→362 / 519→583→519**. Discard moves too. That is **26.7 / 26.0 / 26.3 dp**. See timing qualification below. |
| feedback 03,05–08 | Playlist settings stays (943,157) / (2284,64) / (1949,155). Undo appears to its left. Find Episodes text holds at y993 / 652 / 929. Snackbar Undo/Redo stays above navigation. |

**Window evidence.** I checked run-info, action logs, XML rotation and PNG dimensions. P 1080×2400 (~411×914 dp) → 2400×1080 → original. T 2560×1600 (1280×800 dp) → 1600×2560 → original. Both use rotation 0→1→0. In behaviour 02–04 Pause remains, times advance 0:23→0:29→0:35 and 0:22→0:28→0:34. P replaces bottom navigation with a rail and splits art and controls in short landscape. T goes from paired panes to an 800 dp portrait rail with one reading pane and a stacked player. At 05–08 both retain the paused podcast. T probes 11 is a real freeform task over the launcher, Rect(892,102–1668,1482), **388×690 dp**, single Default, bottom destinations, Back inside at (900,118). No visible caption over the controls. 12 restores rail, directory and detail. No continuous resize trace.

**Fold.** 2076×2152 (~852×883 dp) flat. Directory x195–995 is 328 dp after the 80 dp rail, 24 dp gap, detail x1054–2076. At 200% the rail reaches x268 and detail shrinks to ~359 dp. T's normal directory is 412 dp with a 592 dp detail column. On both, app-bar action tops match across panes (y64 T, 155 F). In F behaviour 02 and 03-0 through 03-3 the same art identity, Pause and elapsed 0:28→0:42→1:10→1:23→1:44 carry across flat → book → tabletop → closed → flat. Matrix logs include two rotation-3 warnings. Saved tabletop frames are rotation 1, 2152×2076 and HALF_OPENED. Book is rotation 0 HALF_OPENED. Closed is 1080×2424 at 390 dpi (~443×994 dp), bottom bar, single detail, stacked player. OPENED restores the original bounds. The 07 series retains Deep Field and paused transport. Book art ends x999, seek starts x1093 around x1038. Tabletop art ends y999, seek starts y1237 around y1038. In probes 05a→05b the upper source stays put, lower “5 Episodes” leaves, first Episode y1304→1208, Play Now y1320→1224 and a fourth title enters at y1802–1822. Search stays y1057–1174 and mini Play y1850–1967. This demonstrates **39.4 dp** lower-pane scroll. The last row and scrolled fold-through were not exercised.

**Input.** Behaviour 09→10 outlines Back then Subscription settings on P, Views then Playlists on T/F. Both 11-hover frames shade the row and add a stronger circle to Play Now. 11-right opens Play Now, Add to a Playlist and Select Episode beside the pointer. These are actual results, not a claim about every keyboard or mouse path. The selection checks and 3 dp leading source stripe are visible beyond tint. P bottom destinations end at y2337, leaving 63 px to the edge, cover at y2365 leaving 59 px. Large Add actions end at y2295 / 1504 / 2035, with 40 / 48 / 48 dp to the edge. The rail, modal and compact IME versions have separate inset treatment.

### Typography, contrast and accessibility checks

**Scale.** MainActivity.kt uses default system type, 17/24 sp row titles, 14/21 supporting text, 12/18 annotations, 14/20 medium commands, 20/28 app-bar and 22/30 Episode title. Measured three first full prose lines including spaces, E setup 02 HTTPS and Library explanations and probes 09 Rewind. P 53, 62, 58 (mean 58), T 68, 84, 80 (77), F 68, 84, 58 (70). The breaks end “If it / Return / change.” on P, “private / to / before” on T and “private / to / change.” on F. Body leading is 150%. No representative long publisher notes.

At 200% the action strip becomes two by two (large 22), app bars split and F player stacks. In large 10 first Entry title wraps to 2 / 1 / 3 lines. Listening Timeline has 362 / 465 / 207 visible pixels, about 138 / 233 / 85 dp. P shows “Listening T…” and F roughly “Listeni” at the viewport edge, with the complete name in XML. P/F report a scrollable parent and PlaybackActions.kt uses PrimaryScrollableTabRow. A discoverability cost, no demonstrated unreachable tab. The body continues below the viewport. Large 05 first Play from here and Entry actions use adjacent, independent 126² / 96² / 117² px boxes (48 dp), stacked. The last clipped control of a scrolling list is not a measured undersized target.

**Rendered color.** I sampled solid ink and actual local backgrounds within named rectangles, excluding antialias fringes, and used (lighter linear-sRGB luminance + .05)/(darker + .05). Text target 4.5, large type and actionable non-text 3. Each S pair below was checked on P/T/F. Ratios are light / dark.

| Sample | Light | Dark |
|---|---|---|
| S 41 first title | #1B1B21 on #FAF8FF, 16.27 | #E4E1E9 on #121318, 14.35 |
| S 11 Current Entry on tint | #46464F on #EFEFFC, 8.19 | #C7C5D0 on #1A1C23, 9.99 |
| S 32 Play Now, also E large 22 light | white on #2B50C8, 6.81 | #002781 on #B8C4FF, 7.70 |
| S 36 Play Last | #171B2C on #DFE1F9, 13.24 | #DFE1F9 on #434659, 7.20 |
| S 15 Sleep and seek thumb on player | #2B50C8 on #F4F3FC, 6.18 | #B8C4FF on #1A1B23, 10.10 |
| S 15 inactive seek track on player | #777680, 4.07 | #918F9A, 5.39 |

E probes 02 on every target has **7.24** for selected metadata (#46464F on #DFE1F9). The **4.39** in measurements.log samples #666672, the inactive progress track. The blue segment is 5.28 against the same fill. Segment-to-track is only 1.20 (seek colors 1.52 light, 1.88 dark), so the gap, thumb, endpoint and printed times do useful work. Neither segment needs to be distinguished by hue alone. Check/radio and switch outlines pass (light 36 radio 6.18, light 50 outline 4.25). T/F hover Play glyph 11.99 on #D8D7DE. Focus outline at feedback 09 is 5.50 against #E8E6ED. Error text at 01 is 6.13 against the canvas. No measured required pair below threshold. Disabled controls and decorative dividers excluded.

All three feedback 06→07→08 show **Switch Playlist** #2B50C8 → #002781 → #2B50C8 on #FAF8FF (6.46→12.40→6.46), **No current Entry** #46464F → #1B1B21 → #46464F (8.86→16.27→8.86). Find Episodes stays 13.24. These are matched nonfocused text crops, independent of clock, tooltip and focus differences. MainActivity.kt reads UiModeManager.contrast and listens for changes. This confirms a light response only.

**Names, roles and states.** Across all 481 XML files I counted app clickable, long-clickable, checkable, EditText and SeekBar nodes, allowing visible descendant text or descriptions, including disabled controls. Counts are appearances, not unique actions. P **2,259** candidates, 1 raw blank. T **2,935**, 0. F **3,138**, 5. **Zero confirmed fully exposed unnamed actions**. P editing 06 has a 29 px fragment y1256–1285. F dark 33, light 50 and editing 02/04 each show a 35 px trailing fragment y1864–1899. F editing 10 needs care. A blank clickable at y1174–1291 appears 117 px high but its scroll parent ends at 1196. Only 22 px (~9 dp) intersect the viewport, below the second result and before any third title. These are six clipped exposures. Whether a service can stop on those slivers needs a live traversal. The separate S JSON sweep of virtual clickable/checkable and edit/seek entries yielded 1,154 / 1,380 / 1,382 appearances, zero blanks including descendants. JSON cannot establish Android accessibility focus.

In E player 07 the **mini artwork Button itself** names Now Playing, show and Episode. Expanded 02 has a described image and separate Episode route. Play, skip direction and seconds, Sleep Off, speed and Entries count are distinguishable. The SeekBar has a coextensive Position child. XML reports ~44 dp tall, while PlayerPresentation.kt sets minimum layout height 48 dp and time stateDescription. Test actual touch delegation and spoken time before certifying the seek target. The tiny Drag handle is the modal grip, separate from each 48 dp Drag to reorder Entry with custom Move actions. Add has checked row + RadioButton child, rail selected state, Volume boost a checkable row with child label, feedback 01 a focused EditText with error and disabled clickable commit parent. A TextView's enabled bit alone would give the wrong verdict.

**Test scope.** UiStabilityTest.kt checks distinct controls at 1× and 2×, merged/unmerged semantics and platform nodes, 48 dp action bounds, unique important, clickable, focusable labeled buttons, artwork activation, playback states including buffering/retry and action tiles. Fake playback cannot establish actual playback reliability. P and T tests.txt 5/5 each. F tests.txt **1/5**, four 10 s waits for platform controls. launcher-focus.txt shows a Pixel Launcher ANR dialog holding focus and system-dialogs.txt also records system interference. Plausible confound, causation unresolved. F tests-retry.txt **3/5** after F10. Both player methods stop at line 187, single-root printToLog sees two roots including a 272×59 secondary root, compatible with a tooltip. It stops before the control assertions. F tests-touch.txt **5/5** original after touch. F tests-keyboard.txt **5/5** with all-root logging only, same app and assertions. Keep both red runs in the record.

The 38 passing AdaptiveLayoutTest cases include tagged stand-in panes through wide→one→wide and root without fabricated selection, book separation, off-centre tabletop geometry (376/388 dp regions), bounded columns, large Entry buttons and scroll to a final control below the hinge with art fixed. These test layout contracts. The actual E strips determine which production states were reached.

### Implementation review

- SearchScreen.kt updates field value immediately, debounces nonempty searches by 150 ms, keys LaunchedEffect by query, revision and submission, and evaluates on Dispatchers.IO. Cancellation limits stale writes. Old rows and count stay actionable until replacement. A fast tap after a second query could still open an old result. No such tap appears in F5.
- PodListScreens.kt reads on IO by route and revision, retaining the directory. Stable IDs and content types in Episode and Entry lists, a separate progress collector and scoped media identity in PlayerPresentation reduce avoidable work. A fresh database result or a first nonzero progress value can still change row height. In light 11→12 the fixture duration changes 45→37 min. Later probes show 45:12 again. LocalMediaDuration and stored fallback are worth testing against disagreeing feed and media durations. No evidence of a real publisher error.
- PlaylistSettingsScreen.kt validates synchronously during composition, adds conditional supportingText and lays out the commands after it. The measured movement is real. There is no evidence of validation arriving late. During submission, busy makes the field read-only and clearIfUnchanged guards the draft snapshot. MainActivity and AppModel keep draft checkpoints. Check delayed rejection, repeated submit and return to a different session under injected latency.
- On unavailable detail, PodListScreens.kt around lines 164–175 pops the route. Its null-detail branch at 223–225 can render DirectoryPrompt while AnimatedPane is leaving. This fits P feedback 04. The strip has one intermediate sample, so duration and exact cause remain unknown. No inference of a permanent trap.

## Cross-screen inventory

Each row covers the named screens in the flow key, across appearances. **–** means none in the evidence. Unless qualified, text is on-surface, explanatory text muted, actions blue (light blue on dark), filled means primary with contrasting ink, tonal means secondary container. Bar actions are trailing, source is left on paired windows and the prior screen on compact. Snack is a bottom inverse-surface bar with contrasting action, above system and app navigation.

| Screen | Success | Error | Waiting question | Undo | Empty | Blocking | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / connect | Populated Views replaces setup | – | Centered local/server choice, then labeled address | – | Blank outlined field | – | Filled Start, then Check and connect below field | Muted HTTPS example and separate Library note below |
| Local Views / Library / Add | – | – | Name or feed field at top | – | Inline No Subscriptions yet + Add podcasts | – | Add podcasts in card or empty pane, Find podcasts under field | Three numbered steps with Hide, inline feed example |
| Views / results | Rule, count and sorted list under title | – | – | Bar arrow if history | Choose a View in spare pane | – | New View in bar, Add and play at row end | Rule and order under count |
| Library / podcast | Green subscribed check in bar | – | – | Bar when available | Choose a podcast in spare pane | – | Add podcasts in bar, Add and play at row end | Group label, Show podcast details and scoped Search |
| Episode / menu | Progress and elapsed under title | – | – | Bar if available | – | – | Filled Play Now below metadata, four labeled actions, overflow | Show notes and Playlist position below |
| Add from F2 or F3 | – | – | Bottom modal with named Episode and radio list | – | – | – | Paired tonal Play Next / Play Last at end | Active Playlist annotation |
| Playlists / Entries | Leading stripe, Current Entry or Now Playing | – | – | Bar when available | Choose a Playlist, or No current Entry and Find Episodes | – | New Playlist in bar, play and menu at row end | Active, entry count and retention line |
| History / Timeline | Dated moments in body | – | – | – | No History yet + Show Entries | – | Show Entries or tap a moment | Rewind explanation above list |
| Mini / expanded | Play↔Pause, track and times | – | – | – | – | – | Centered tonal mini, filled expanded | Artwork, 15/30, Episode, Entries count |
| Sleep / Entries | Active Playlist text at end | – | Minutes input or switch choices | – | – | – | Start timer at sheet end, Switch Playlist at row end | End of Episode, counts |
| Settings / stats | Current values and listening totals | – | – | Bar when available | – | – | Current value or switch at row end | Inheritance hint and metric info |
| New View / Search | Match count / result count | – | Named input at top | – | – | – | Create View at pinned end / Save as a View below query | Conditions retained note and field label |
| New Playlist | Snack Created Playlist “…” | Red below Name, duplicate identified | Name at top | Snack Undo | Blank Name | – | Filled Create Playlist trailing below or beside Name | Discard draft beside commit |
| Undo / Redo | Snack Undone / Restored Playlist | – | – | Snack Redo / Undo then bar | P prompt without list, T/F prompt beside list | – | Opposite command at snack end | Focus tooltip below bar |

**Mismatches.** Entries from the player leads with a Switch Playlist section and repeats that action on each alternative, while the same labeled tab in Default leads with the actual queue. Active Playlist and Current Entry are separate meaningful states, but “Entries, 3 next” does little to predict this switcher. Episode's Add is shorter than the sheet and row accessibility label Add to a Playlist. There's a duplicate Download in the menu. Play Now / Play Next / Play Last and Clear Search use a different case convention from Start timer and Find podcasts. The P choose prompt after Undo lacks the list that gives it meaning elsewhere. Success and reversal keep one snack region and palette. A persistent Undo after expiry is useful. No conflicting error colors or unexplained primary-action side changes found.

## Checklist

P / T / F in order. **P** pass, **F** fail, **O** N/O, **A** N/A. Each grouped ID receives that verdict individually. Passes are scoped to the sampled flows or specified implementation. A code pass does not assert a live assistive-technology or peripheral test.

| Core IDs | P / T / F | Basis |
|---|---|---|
| FLOW-01 | O / O / O | No proven late core shift. The first-play row and validation deltas exceed 2 dp but follow direct input and lack onset times. Do not award a timed pass. |
| FLOW-02 | P / P / P | Search, correction and Weekend keep input focus until explicit navigation. No late notice takes the editor. The contrast-step change outside editing is a separate focus caveat. |
| FLOW-03 | O / O / O | No interleaved late reply and second edit. Snapshot guards are encouraging. |
| FLOW-04 | P / P / P | Duplicate, correction, snackbar actions and Add choices fit above the relevant edges, including compact P and enlarged sheets. |
| FLOW-05 | P / P / P | Aligned two-part landscape transport regions and matching T/F pane tops. Art and controls deliberately differ in height. |
| FLOW-06 | P / P / P | Instructions survive typing, History and empty Library explain the blanks. No freestanding section header without content. |
| FLOW-07 | P / P / P | Commit actions trail each editor, menu actions remain in the bar, paired insertion choices stay at the sheet end. Different form lengths explain different y. |
| KEY-01 | O / O / O | Partial navigation and shortcuts cannot establish every path and Escape route. |
| KEY-04 | P / P / P | F5/F6 prompt focus, outlined navigation, F10 forward and reverse traversal. No field trap in the supplied steps. |
| KEY-06, KEY-07 | O / O / O | Only one keyboard locale, no paging, Home/End or Space-scroll exercise. |
| KEY-08 | P / P / P | MainActivity.onProvideKeyboardShortcuts supplies the app group for Android's system shortcut panel with Select all, Undo and Redo. Code credit, panel not opened. |
| DLG-01, DLG-02, DLG-03 | P / P / P | Edits use snackbars. IncomingContent.kt has a specific “Show download progress?” rationale and Continue / Not now to defer the system prompt. The short-pane search dialog is an editor. |
| DLG-04 | O / O / O | Back dismisses sheets. Hardware Esc and destructive cancellation untested. |
| DLG-05 | A / A / A | No unexpected destructive alert in these tasks. Explicit removal is reversible. |
| DLG-07, DLG-09 | P / P / P | Single Back/dismiss route, no three-way Cancel/Done/Back. Episode and Entry menus originate at their controls, Back preserves source and scroll. Modal Add is distinct from a popup. |
| CTRL-02 | A / A / A | Flat multi-selection, no checkbox tree. |
| CTRL-03, CTRL-04 | P / P / P | Persistent Name, Search and Duration labels. Required single fields, bounded text input and 280 dp minutes field where space permits. NumberInput parsing and local duplicate validation before commit. English only observed. |
| CTRL-05 | O / O / O | Material buttons and filled emphasis, no sampled pointer-down state for custom hit areas. |
| CTRL-06, CTRL-07, CTRL-08 | P / P / P | Actions outside relevant menus, explicit Library vs podcast scope, no search history displayed. SettingsScreen and OpmlActions switch from busy to processed/total with stop, retained partial result and resume. Last verdict by code. |
| LIST-01, LIST-04 | A / A / A | Content feeds, no columnar table or outline. |
| LIST-02, LIST-03 | P / P / P | Counts and named lists. ViewEditor.kt has Sort with ordered choices and the View explains Shortest first. |
| LIST-05 | P / P / P | Show podcast details toggles one feed. PodcastPageScreen.kt keys saved expansion by feed and writes it into browsing context. Code credit. |
| LIST-06 | P / P / P | Tab line, selected destination, checked Playlist radio and persistent source stripe where paired. |
| LIST-07 | O / O / O | Tap opens and long press selects. Attached-keyboard arrows and activation of a focused row unverified. |
| DATA-01, DATA-04, DATA-05 | P / P / P | F9 process restoration, F10 actual reversal, named feedback, visible restored item. EditHistory has past/future stacks, group boundaries and only advances after success. One step replayed. P's intermediate pane problem is under APPEAR-11. |
| DATA-06 | O / O / O | Route and draft restored. No post-death test at a nonzero list offset with an active selection. |
| DRAG-01, DRAG-03 | P / P / P | EntryDragging, Entry menu Move up/down, inverse move and OPML drop/picker with preview. UiPerfReviewFixesTest checks both directions, original order after inverse and invalid indices. Code and unit credit. |
| DRAG-05, DRAG-06 | O / O / O | Pinned translated source, insertion edge, cancellation, edge scrolling, reveal and transient target highlight in code. No captured drag, failure or persistent post-drop selection. |
| PTR-03 | O / O / O | T/F hover and secondary click succeed but cursor shapes and system gestures absent. |
| PTR-04 | P / P / P | ActionTooltip and focused Back, Undo and Playlist settings expose the action. One detached P tooltip during route loss counted under APPEAR-11. |
| APPEAR-03 | O / O / O | Light contrast demonstrated. No dark contrast combination or transparency probe. |
| APPEAR-04 | P / P / P | Measured text, state shapes, focus and required boundaries pass in sampled appearances. See ratios above. |
| APPEAR-05 | O / O / O | No reduced-motion sequence. |
| APPEAR-09, APPEAR-10 | P / P / P | Consistent skip glyphs, filled transport, outlined inputs and action tiles. No assessment of unsampled animation. |
| APPEAR-11 | F / P / P | **Minor P** feedback/04 shows a missing source and detached tooltip. T/F show coherent undo panes. Only sampled frames count. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-06, TYPE-07, TYPE-08 | P / P / P | System family and measured leading, short artwork initials, curly quotes in feedback and en dash in Timeline. Enlarged controls reflow. The partial tab is in a scrollable strip with a complete semantic name. No evidence of lost essential text. |
| COPY-01, COPY-02, COPY-03 | P / P / P | Explicit actions, local duplicate names the conflict directly beside editable Name, History and Library give a route out. Improvements to terms below. |
| COPY-04 | F / F / F | **Minor all** mixed verb casing, including Play Now and Clear Search beside Start timer and Find podcasts. Domain nouns alone do not explain this. |
| COPY-05 | A / A / A | No generated content. |
| AX-01, AX-02 | P / P / P | Named, stateful sampled controls, visible checkmarks, stripe, text, selection counts and error wording. Tree and assertion scope only, see clipped nodes above. |
| AX-04 | O / O / O | Move commands, custom actions and visible buttons give alternatives. Switch Access and voice input not exercised. |
| AX-05 | P / P / P | Play/Pause, elapsed and remaining times, progress and retry convey playback status without sound. User-requested playback has stop controls. No claim about transcripts or live audio. |
| START-01 | O / O / O | Usable first screen and loading code, no launch timing or slow-start capture. |
| START-02, START-03 | P / P / P | Optional inline steps, Hide, Add podcasts. GettingStarted.kt persists dismissal, Settings → Help and ScreenActions.showGettingStarted reopen it. |
| START-04, START-05, START-06 | P / P / P | AndroidDownloads.kt requests once on use via AppModel. “Allow notifications to see download progress and stop a download.” No launch wall. Fully local path works without sign-in. |
| START-07 | A / A / A | No account creation. |
| EDIT-02 | O / O / O | Select all works in field and list. Cut, paste and Delete/clipboard preservation not exercised. |
| EDIT-05 | P / P / P | PodcastPageScreen.kt copies the feed as plain ClipData. Sharing.kt supplies a text link and title to Android. Code scope only. |
| WIN-03 | P / P / P | Rotation, actual freeform T and F cover/book/tabletop keep core content and actions clear at observed windows. Partial scrolling rows are not overlaps. |
| TOOL-06 | P / P / P | Back restores normal chrome from selection. Mini and expanded transport have visible reciprocal controls. |
| SIDE-03 | A / A / A | No manually hidden sidebar. Automatic single-pane navigation is covered by Back and WIN-03. |
| SIDE-04 | A / P / P | No paired source on P. T/F keep checked Deep Field, Default and Under 30 minutes beside detail, including nested Episode. |
| SET-01 | P / P / P | Playback defaults and inheritance in Settings, Subscription and Playlist settings in context, Sleep in player. |
| RESP-01, RESP-02, FOOT-02 | O / O / O | No five-run p75 acknowledgements, key-to-pixel times, gesture or scrolling hitch traces, representative long list or physical hardware run. |

| Target | Pass | Fail | N/O | N/A | Applicable coverage |
|---|---:|---:|---:|---:|---:|
| Phone | 51 | 2 minor | 20 | 8 | 53/73 = **72.6%** |
| Tablet | 53 | 1 minor | 20 | 7 | 54/74 = **73.0%** |
| Foldable | 53 | 1 minor | 20 | 7 | 54/74 = **73.0%** |

81 unique core checks. Coverage is (pass + fail) / (pass + fail + N/O). The platform signals below do not inflate those counts.

### Android comparison and platform signals

I opened the following local Android screenshot examples under `examples/screenshots/published/` alongside the matching task types. The corpus lacks a same-release Google podcast client on these windows. The published Calendar examples are older, so this is a visual comparison with bounded confidence, no borrowed behaviour grades.

- **P** `android-phone/niagara/02-home-plum` makes a frequent pick easy with one aligned symbol and text lane. S light 41 adds metadata and two aligned 48 dp actions because playing and queuing differ. It stays scannable. `android-phone/buzzkill/01-pick-action-top` explains the consequence under each option. PodList's 36 has less container overhead but leaves more work in the words Next and Last. The partial tab at 200% and the chooser without a source after Undo are the conspicuous departures from useful Android context.
- **T** `android-tablet/google-calendar/02-week-with-month-pane` (2024) gives roughly 69% to the working week beside its navigator. In light 31 the 412 dp directory and 592 dp bounded detail keep controls near the content, though short labels sit far from actions in player 05. `android-tablet/solid-explorer/02-view-options-panel` also bounds the choice surface. PodList's Add radio span is 608 dp, with the main task still apparent behind it.
- **F** `android-foldable/google-calendar/01-month-with-event-detail` (2025) gives two roughly 46% regions but weak source persistence. PodList preserves a checked and marked source deep into the adjacent Episode. At 200% the near-even split works against long Entry titles. Book and tabletop rely on the actual emulator transitions above. No imported desktop or other mobile idiom evident.

S = pixels, R = recorded emulator action and tree, C = implementation. A verdict on observed components leaves the specified unobserved parts open.

| Signal | Phone | Tablet | Foldable | Evidence |
|---|---|---|---|---|
| L1 navigation | Native | Native | Native | S/E 10, 31, 41 and E probes 11. Three peers, contextual actions in bar, Up inside, rail when space permits. |
| L2 language | Native | Native | Native | S 11, 15, 32, 36. Coherent Material tonal/filled hierarchy, modal sheet, familiar transport, radii and consistent glyphs. |
| L3 density and frame | Adapted | Native | Adapted | S/R large 02,05,10,22,26 and editing 24. Scaling, system clearance and independent controls. P/F horizontal tab discovery cost. Seek hit area needs direct check on all. |
| B1 navigation | Native | Native | Adapted | R F2–5, F7. Back removes transient layers before their sources, no transport toggle. C NavigableListDetailPaneScaffold with PopLatest, explicit BackHandler on tabletop. Predictive gesture and cancellation unobserved. |
| B2 preferences and access | Adapted | Adapted | Adapted | R 1×/2×, keyboard, feedback 06–08, merged and platform assertions. C System default, Light/Dark and contrast listener. English only. Live speech order unresolved. |
| B3 surfaces and lifecycle | Native | Native | Native | R F9 and F10. C ACTION_SEND chooser, document contracts, download explanation and manifest shortcuts. No live external recipient, permission denial or notification interaction. |
| L4 window use | — | Native | Adapted | S light 31–32, R probes 11–12. Both bound details and sheets. F trades wide source for tight enlarged detail. |
| B4 input parity | — | Native | Native | R behaviour 09–11, probes 02–04 and F10. Keyboard and pointer have distinct paths. No keyboard hot-plug or full matrix. No zoom canvas or pen-specific task. |
| B5 windowing and transfer | — | Native | Adapted | R T survives freeform and rotation. F survives substantial window changes, no F desktop probe. C no orientation lock, OPML drop and document picker. Live cross-app transfer unverified. |
| B6 connected displays | — | N/O | N/O | No external display handoff. |
| L5 fold layout | — | — | Adapted | R 03-0/1, 07-0/1, 05a/b. Separating bounds divide book and stacked panes, art and controls clear the fold. |
| B7 continuity | — | — | Native | R advancing player times, podcast identity and focused Weekend retained across posture change. No test of nonzero scroll through closing. |
| B8 cover/inner | — | — | Native | R 03-2/3, 07-2/3, editing 24–25 and probes 11–12. Real change from bottom destinations to rail with a restored source. |

## Scores

Scale anchors used below are Strong (7.0–8.9), between Competent and reference quality, and Exemplary (9.0–10). Each row explains what promotes or limits the score. Behavioural evidence is partial, especially for timing and assistive use. Scores describe the observed build. Minor defects carry no numeric checklist ceiling. No confirmed major or blocker invokes 6.9 or 4.9. Lowest stability band applies to polish, and Overall is holistic with a ceiling two points above the weakest category, up to 10.

### Pixel 7 phone

Light stability **7.4** (feedback 03–05 loses coherent context, 00–02 shifts commands and light 12→12b grows the queue). Dark **8.4** (10→13→15 and 02→04→06 return precisely). Light 200% **8.0** (large 21→25→27 retains controls, short queue and scrollable tab). Strong band limits polish to 8.9. Weakest category is consistency 7.3, limiting Overall to 9.3.

| Category | /10 | Anchor, principle and evidence |
|---|---:|---|
| Typography | 8.4 | Strong · accessibility. 17/14 title and supporting contrast holds through F2. Large 10 breaks duration across lines. |
| Hierarchy | 8.2 | Strong · hierarchy. Filled Play Now beats four lighter tiles and the tonal mini. The three switch rows displace the requested queue. |
| Spacing & density | 7.9 | Strong · content-first. Aligned 16 dp edges and comfortable targets. Large 05 shows one full current item before the next title starts. |
| Color & contrast | 8.8 | Strong · color-restraint. Selected metadata, focus and error are legible. Progress relies on a small gap for separation. |
| Iconography | 8.1 | Strong · conventions. Skip numerals and playlist-plus communicate quickly. The two-line grip and the two Playlist-related routes need learning. |
| Consistency & polish | 7.3 | Strong · stability, craft. Stability 7.4 / 8.4 / 8.0. Incomplete Undo frame and double Deep Field after scroll weaken otherwise exact returns. |
| Clarity | 7.7 | Strong · plain-language. Useful duplicate and empty states. DF cannot distinguish Episodes of the same show, and the two Entries paths differ. |
| Platform fit | 8.5 | Strong · conventions. Looks 8.7, Behaves 8.4, (8.7 + 2×8.4)/3. Good compact Back, IME, landscape and recovery with a rough keyboard Undo transition. |
| Interaction & feedback | 8.0 | Strong · forgiveness. Enter, reverse, reapply and draft restoration work. Detached feedback and moving targets matter in rapid use. |
| **Overall** | **8.0** | **Strong** · character. An easy-to-scan listening surface with reliable recovery, held back chiefly by the compact transition and queue access. |

### Pixel Tablet

Light stability **8.1** (feedback 03–08 keeps both panes but changes focus during contrast, 00–02 shifts the command row). Dark **8.6** (02→04→06 and 10→13→15 hold). Light 200% **8.4** (large 10, 21→25→27 keep full tabs and source). Strong cap 8.9 on polish. Spacing 7.8 limits Overall to 9.8.

| Category | /10 | Anchor, principle and evidence |
|---|---:|---|
| Typography | 8.7 | Strong · accessibility. Bounded prose averages 77 characters, first large Entry stays on one line, caption weight remains readable. |
| Hierarchy | 8.6 | Strong · hierarchy. Deep Field stays visibly selected while its Episode owns the saturated action. Nested Entries starts with a competing task. |
| Spacing & density | 7.8 | Strong · content-first. Good 592 dp detail and calm 400 dp art, but Commute and its command separate by 394 dp in player 05. |
| Color & contrast | 8.8 | Strong · color-restraint. Persistent source marker, distinct tick and legible hover glyph. Adjacent progress tones are less differentiated. |
| Iconography | 8.3 | Strong · conventions. The rail's labels, action row and oversized transport read as one family. Switcher repetition adds little. |
| Consistency & polish | 8.1 | Strong · craft. Stability 8.1 / 8.6 / 8.4. Matched pane tops and compact return, with a clipped remainder of the old headline in probes 05. |
| Clarity | 8.0 | Strong · plain-language. Selection context and explicit History help. Repeated Switch Playlist labels are remote from their targets. |
| Platform fit | 9.0 | Exemplary on observed paths · adaptability. Looks 9.0, Behaves 9.0, (9.0 + 2×9.0)/3. Full, portrait and genuinely compact desktop arrangements preserve task identity, with real hover, right-click and keyboard actions. |
| Interaction & feedback | 8.5 | Strong · keyboard-efficiency, forgiveness. Five-item selection, visible Undo in context and process recovery. Focus relocates on contrast request. |
| **Overall** | **8.4** | **Strong** · content-first. The source remains useful while listening and editing, even as the window changes. The principal opportunity is connecting alternatives to actions. |

### Pixel 9 Pro Fold

Light stability **8.0** (03 and 07 posture series, probes 05a→05b, editing 23→25 and feedback 06→07). Dark **8.5** (02→04→06 and 10→13→15). Light 200% **7.8** (large 10→15 holds, but equal panes magnify wrapping and the header consumes a large share). Strong caps polish at 8.9. Spacing 7.4 limits Overall to 9.4.

| Category | /10 | Anchor, principle and evidence |
|---|---:|---|
| Typography | 8.0 | Strong · accessibility. Reflows to a complete three-line title in large 10. Metadata fragments and the Timeline edge impair scanning. |
| Hierarchy | 8.2 | Strong · hierarchy. Source remains clear in book and tabletop. At 200% its claim on width competes with the active detail. |
| Spacing & density | 7.4 | Strong · adaptability. Good flat 328 dp directory, clean fold gaps and compact cover. Large 10 leaves only 522 px of title width and 85 dp of the third tab. |
| Color & contrast | 8.8 | Strong · color-restraint. State stripe and check survive the denser split. Measured focus and high-contrast response are convincing. |
| Iconography | 8.2 | Strong · conventions. Familiar paired actions survive stacking and cover. Repeated initials are weak identifiers. |
| Consistency & polish | 7.9 | Strong · stability. Stability 8.0 / 8.5 / 7.8. Same control positions return after closing. Editor reflow and the contrast focus change remain visible. |
| Clarity | 7.8 | Strong · plain-language. Rule and count stay explicit. Partial Listening Timeline and a second Switch Playlist section delay identification. |
| Platform fit | 8.9 | Strong · adaptability. Looks 8.7, Behaves 9.0, (8.7 + 2×9.0)/3. Real book, tabletop, cover and reopened states do different useful work. Enlarged inner window is less convincing. |
| Interaction & feedback | 8.5 | Strong · user-control. Advancing media state, focused draft, pointer parity and independent lower scroll. Last-row access and physical handling remain unverified. |
| **Overall** | **8.2** | **Strong** · character. The fold changes where the work happens without losing it. Large-text allocation leaves less room for the Episode than the task merits. |

## Next step

Ranked by observed consequence, then design leverage. No confirmed blocker or major. Source filenames below are under `apps/android/app/src/main/kotlin/app/podlist/` unless otherwise indicated. The comparisons are proposed acceptance tests, not claims of changes.

1. **P · minor defect · APPEAR-11, stability.** `phone/feedback/03-enter.png` → `04-undo.png` → `05-redo.png`. At 04, zero source choices, zero app-bar actions or focused app nodes in XML, a centered “Choose a Playlist…” and Settings tooltip at x0 in the PNG. The only named actions left are navigation and Redo. Most likely a null route with an outgoing detail and stale tooltip. Keep DirectoryPrompt exclusive to a simultaneously visible list, settle compact navigation onto the directory and cancel outgoing tooltips. **Highest-impact P comparison** should show Default and Trash immediately usable with focus on a surviving control, the inverse snack still visible and Redo restoring Outdoors. Compare successive frames in touch and keyboard mode. Do not infer loss from this one sample.
2. **P/T · minor craft defect · hierarchy and craft.** `phone/probes/01-f7-01-podcast.png` → `05-scrolled.png`, same T pair. P shows two complete Deep Field titles at y183–257 and y315–364. T retains a 16 px fragment at y184–200 below its pinned title. CollapsingTitle.kt compares layout tops, so padding can cross the threshold before the ink. Use one measured title handoff, hiding the outgoing title's ink and heading semantics when the pinned copy appears while retaining space. Verify one legible title at each offset in both directions.
3. **All · minor copy defect · COPY-04.** S `light/32-episode.png`, `36-add.png`, E `editing/11-f5-02-query.xml`, `player/03-f4-03-sleep.png` and `probes/22-add-podcasts.png`. Three title-style play actions and Clear Search mix with Start timer and Find podcasts. Normalize ordinary verbs and modifiers in res/values/strings.xml (Play now, Play next, Play last, Clear search), retaining the owner’s named nouns. Check button and tooltip together.
4. **F and P · design opportunity · adaptability, TYPE-05 and WIN-03 watch.** `fold/large/10-f1-01-playlists.png` and P equivalent, versus T. F devotes essentially equal widths to a short directory and a long playing row. AdaptiveFrame.kt only prefers the narrower source at fontScale ≤1.1. **Highest-impact F comparison** should try a measured source minimum with more width for detail, falling back to a single pane when both cannot fit. Allow a two-line tab or a shorter visible Timeline with its full spoken name. Show all destinations understandable at 200%, preserve independent 48 dp actions, and reduce the three-line title without shrinking text. Keep book partitions and the cover return intact. P can share the tab change.
5. **T/F/P · design opportunity · content-first, discoverable-commands.** `{target}/player/05-f4-05-up-next.png`, dark and large equivalents. Three switch rows precede the queue. Commute-to-command gaps are 216 / 394 / 394 dp at default and 83 / 264 / 265 dp enlarged. PlayerPresentation.kt uses trailing ListItem actions ahead of the Entries section. **Highest-impact T comparison** should put the active queue first with a compact, named switch control at the header. Let that control disclose alternatives with adjacent actions. Show more upcoming Entries at both sizes and retain one clear route to switch, explicit active state and target-specific spoken names. Compare the extra switch tap against quicker queue review.
6. **All · measured movement, timing unresolved · FLOW-01 watch.** E `light/11-f1-02-queue` through 12b and `feedback/00-restored` through 02. Conditional progress in PodListScreens.kt and conditional supportingText in PlaylistSettingsScreen.kt change heights. First reserve the validation line or anchor commit independently. Then trial a fixed progress lane for the current item. Compare with delayed first progress and duplicate results, measuring target edges within 2 dp after the immediate action. Avoid paying for an empty lane on every row.
7. **All · design tradeoff · character and clarity.** S `light/15-expanded.png` and E `player/07-f4-07-mini.png`. One DF fallback represents multiple Deep Field Episodes. The spoken identity and Episode route help, but sighted listeners cannot identify which one from the two initials. Preserve name-free players. Prefer available chapter or Episode art, then a stable non-color cue such as queue position on fallback art. Compare two consecutive same-show Entries at mini size. Keep the accessible title and the art hit area.

**Verification gaps.** Prioritize a slow-result and repeated-keystroke run, continuous Undo and focus recordings including contrast changes, actual TalkBack traversal of clipped rows and seek value, keyboard-only and external drag paths, and nonzero scroll through fold and process death. Dark high contrast, reduced motion, other languages and RTL, predictive Back cancellation, connected displays, physical hinge ergonomics and peripheral attachment are unobserved. No p75 timing, long-list hitches, production sync, audible playback, live publisher content or release footprint can be inferred. The owner-fixed elements remain intact in every recommendation. No implementation or iteration performed.
